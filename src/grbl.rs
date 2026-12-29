//! Talking to the laser. One worker thread owns the connection, so nothing the UI does can interrupt a burn.
use crate::doc::Machine;
use crate::geom::*;
use crate::job::Job;
use std::collections::{BTreeMap, VecDeque};
use std::io::{self, Read, Write};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// Try every USB serial port until a laser answers.
    Auto,
    Serial(String),
    /// host or host:port (FluidNC / ESP32 boards on Wi-Fi)
    Network(String),
    /// Built-in practice machine; the number is a speed-up factor.
    Practice(f64),
}

pub enum Cmd {
    Connect(Target, u32),
    Disconnect,
    Line(String),
    Jog { d: [f64; 3], feed: f64 },
    /// Move to a work position without burning.
    Goto { x: f64, y: f64, feed: f64 },
    CancelJog,
    Home,
    Unlock,
    /// Dim visible dot, switched off automatically after a while.
    Pointer(Option<f64>),
    Start(Box<Start>),
    Pause,
    Resume,
    Stop,
    /// GRBL real-time override byte: speed or power up, down or back to normal during a burn.
    Adjust(u8),
}

pub struct Start {
    pub job: Arc<Job>,
    pub machine: Machine,
    pub shift: P,
    pub from: usize,
    pub label: String,
    /// Position (machine work coordinates) to return to afterwards.
    pub park: Option<P>,
    /// Height of the head when the job was first started, to find the right depth again when continuing.
    pub z0: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Unknown,
    Idle,
    Run,
    Hold,
    Jog,
    Alarm,
    Home,
    Door,
    Other,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Conn {
    #[default]
    Off,
    Connecting(String),
    On(String),
    Lost(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    Running,
    Paused,
    Stopping,
    Done,
    Stopped,
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct Progress {
    pub label: String,
    pub phase: Phase,
    /// Next move that has not been accepted by the machine yet.
    pub index: usize,
    pub total: usize,
    pub started: Instant,
    pub finished: Option<Instant>,
    /// Time spent in pauses that are over, and since when it is paused now
    pub paused: (Duration, Option<Instant>),
    pub shift: P,
}

impl Progress {
    pub fn active(&self) -> bool {
        matches!(self.phase, Phase::Running | Phase::Paused | Phase::Stopping)
    }
    /// Time at work, without pauses
    pub fn worked(&self) -> Duration {
        let end = self.finished.unwrap_or_else(Instant::now);
        let now = self.paused.1.map_or(Duration::ZERO, |t| end.saturating_duration_since(t));
        end.saturating_duration_since(self.started).saturating_sub(self.paused.0 + now)
    }
    fn set(&mut self, ph: Phase) {
        match (ph == Phase::Paused, self.paused.1) {
            (true, None) => self.paused.1 = Some(Instant::now()),
            (false, Some(t)) => self.paused = (self.paused.0 + t.elapsed(), None),
            _ => {}
        }
        self.phase = ph;
    }
}

#[derive(Default, Clone)]
pub struct Shared {
    pub conn: Conn,
    pub state: State,
    pub mpos: [f64; 3],
    pub wco: [f64; 3],
    pub alarm: Option<u32>,
    pub settings: BTreeMap<u32, f64>,
    /// Grows each time a full settings report arrives.
    pub settings_rev: u32,
    pub version: String,
    pub progress: Option<Progress>,
    pub pointer: bool,
    /// Still slowing down after a pause; a reset now would lose steps.
    pub braking: bool,
    /// The controller may no longer know where the head really is.
    pub unsure: bool,
    /// Like `unsure`, but it lasts until the laser is homed or its zero point is set again.
    pub lost: bool,
    /// Homed since connecting.
    pub homed: bool,
    /// Moves the controller plans ahead.
    pub planner: usize,
    /// Speed and power overrides in percent; 0 while unknown.
    pub over: [u16; 2],
    /// Switches that are pressed right now, as GRBL letters: X, Y, Z, P(robe), D(oor), H(old), R(eset), S(tart).
    pub pins: String,
    pub log: VecDeque<String>,
    /// Friendly messages for the user, drained by the UI.
    pub notices: VecDeque<String>,
}

impl Shared {
    pub fn wpos(&self) -> P {
        p(self.mpos[0] - self.wco[0], self.mpos[1] - self.wco[1])
    }
    pub fn z(&self) -> f64 {
        self.mpos[2] - self.wco[2]
    }
    pub fn connected(&self) -> bool {
        matches!(self.conn, Conn::On(_))
    }
    pub fn busy(&self) -> bool {
        self.progress.as_ref().is_some_and(|q| q.active())
    }
    pub fn laser_mode_off(&self) -> bool {
        self.settings.get(&32).is_some_and(|v| *v == 0.0)
    }
}

pub struct Laser {
    tx: Sender<Cmd>,
    shared: Arc<Mutex<Shared>>,
}

fn lock(m: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Laser {
    pub fn new(repaint: impl Fn() + Send + 'static) -> Laser {
        let (tx, rx) = channel();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let s2 = shared.clone();
        std::thread::Builder::new()
            .name("laser".into())
            .spawn(move || {
                let mut w = Worker { rx, shared: s2, repaint: Box::new(repaint), link: None };
                // A bug in here must not leave the app without a working connection thread.
                while std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| w.run())).is_err() {
                    if let Some(l) = &mut w.link {
                        let _ = l.port.write_all(&[RESET]);
                    }
                    w.link = None;
                    let mut s = lock(&w.shared);
                    s.conn = Conn::Lost("Something went wrong inside Kerfly; the laser was switched off.".into());
                    fail(&mut s, "Internal error");
                }
            })
            .expect("can start a thread");
        Laser { tx, shared }
    }
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
    pub fn view(&self) -> MutexGuard<'_, Shared> {
        lock(&self.shared)
    }
}

fn fail(s: &mut Shared, why: &str) {
    if let Some(q) = s.progress.as_mut().filter(|q| q.active()) {
        q.phase = Phase::Failed(why.into());
        q.finished = Some(Instant::now());
    }
}

pub trait Port: Send {
    /// Bytes available now, or 0 after a short wait.
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize>;
    fn write_all(&mut self, data: &[u8]) -> io::Result<()>;
    /// Some boards with native USB stay silent until the computer says it is listening.
    fn wake(&mut self) {}
}

struct SerialLink(Box<dyn serialport::SerialPort>);
struct NetLink(std::net::TcpStream);

fn quiet(r: io::Result<usize>) -> io::Result<usize> {
    match r {
        Err(e) if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => Ok(0),
        r => r,
    }
}

impl Port for SerialLink {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        quiet(self.0.read(buf))
    }
    fn write_all(&mut self, mut data: &[u8]) -> io::Result<()> {
        // The short timeout that keeps reading responsive also applies to writing, where a full driver buffer
        // is normal: only give up when nothing moves for a good while.
        let mut moved = Instant::now();
        while !data.is_empty() {
            match quiet(self.0.write(&data[..data.len().min(64)]))? {
                0 if moved.elapsed() > Duration::from_secs(2) => return Err(io::ErrorKind::TimedOut.into()),
                0 => std::thread::sleep(Duration::from_millis(1)),
                n => {
                    data = &data[n..];
                    moved = Instant::now();
                }
            }
        }
        Ok(())
    }
    fn wake(&mut self) {
        let _ = self.0.write_data_terminal_ready(true);
    }
}
impl Port for NetLink {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self.0.read(buf) {
            Ok(0) => Err(io::ErrorKind::ConnectionAborted.into()),
            r => quiet(r),
        }
    }
    fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
        self.0.write_all(data)
    }
}

/// USB serial ports, most likely lasers first.
pub fn ports() -> Vec<(String, String)> {
    let mut v: Vec<(u8, String, String)> = serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|q| {
            let low = q.port_name.to_lowercase();
            // macOS lists each device twice; the "tty" twin blocks when opened.
            if low.contains("/tty.") || low.contains("bluetooth") || low.contains("debug-console") {
                return None;
            }
            let (rank, desc) = match &q.port_type {
                serialport::SerialPortType::UsbPort(u) => (0, u.product.clone().unwrap_or("USB device".into())),
                serialport::SerialPortType::BluetoothPort => return None,
                _ if low.contains("ttys") && cfg!(target_os = "linux") => return None,
                _ => (1, "Serial port".into()),
            };
            Some((rank, q.port_name, desc))
        })
        .collect();
    v.sort();
    v.into_iter().map(|q| (q.1, q.2)).collect()
}

const RESET: u8 = 0x18;
/// Room for bytes in the controller. 8-bit GRBL has 128; staying one short is the documented safe limit.
const RX_ROOM: usize = 127;
/// After the last command: how long the head may stand still without the laser reporting that it is done.
const SETTLE_LIMIT: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 15 });
const POINTER_LIMIT: Duration = Duration::from_secs(90);

struct Link {
    port: Box<dyn Port>,
    partial: Vec<u8>,
    room: usize,
    /// Commands sent but not acknowledged: (bytes, move index once accepted, text).
    flight: VecDeque<(usize, usize, String)>,
    manual: VecDeque<String>,
    last_heard: Instant,
    last_poll: Instant,
    last_paint: Instant,
    homing: bool,
    pointer_since: Option<Instant>,
    welcomed: bool,
    statuses: u64,
    /// Reports in a row saying "nothing to do" while replies are still missing.
    stuck: u32,
    /// A reset was asked for, so the greeting that follows is no surprise.
    resetting: bool,
    /// The board greeted us when the connection was opened: it has just started.
    booted: bool,
    /// Moving by hand: until this many reports have come in, or longer, anything but another such move is refused.
    jog_until: Option<u64>,
    /// Set by the reader when a running job must end.
    abort: Option<String>,
}

struct Worker {
    rx: Receiver<Cmd>,
    shared: Arc<Mutex<Shared>>,
    repaint: Box<dyn Fn() + Send>,
    link: Option<Link>,
}

impl Link {
    fn jogging(&self) -> bool {
        self.jog_until.is_some() || self.flight.iter().any(|f| f.2.starts_with("$J"))
    }
    /// Switch the dot off. During a move by hand the laser would refuse that, so the move ends first.
    fn dark(&mut self) {
        self.pointer_since = None;
        self.manual.retain(|m| !m.starts_with("$J"));
        if self.jogging() {
            let _ = self.port.write_all(&[0x85]);
        }
        self.manual.push_back("M5S0".into());
    }
}

impl Worker {
    fn run(&mut self) {
        loop {
            if self.link.is_none() {
                match self.rx.recv() {
                    Ok(Cmd::Connect(t, baud)) => self.connect(t, baud),
                    Ok(_) => {}
                    Err(_) => return,
                }
                continue;
            }
            loop {
                match self.rx.try_recv() {
                    Ok(Cmd::Start(s)) => self.run_job(*s),
                    Ok(c) => self.command(c),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.real_time(&[RESET]);
                        return;
                    }
                }
            }
            self.pump(None);
        }
    }

    fn set_conn(&self, c: Conn) {
        lock(&self.shared).conn = c;
        (self.repaint)();
    }

    fn connect(&mut self, t: Target, baud: u32) {
        let candidates: Vec<Target> = match t {
            Target::Auto => ports().into_iter().map(|q| Target::Serial(q.0)).collect(),
            t => vec![t],
        };
        if candidates.is_empty() {
            return self.set_conn(Conn::Lost(
                "No USB laser found. Check the cable and that the laser is switched on. On Windows you may also need the CH340 USB driver.".into(),
            ));
        }
        let mut why = String::new();
        for c in candidates {
            let name = match &c {
                Target::Serial(s) | Target::Network(s) => s.clone(),
                _ => "Practice laser".into(),
            };
            self.set_conn(Conn::Connecting(name.clone()));
            let port: Result<Box<dyn Port>, String> = match &c {
                Target::Serial(s) => serialport::new(s.as_str(), baud)
                    .timeout(Duration::from_millis(10))
                    .open()
                    .map(|q| Box::new(SerialLink(q)) as Box<dyn Port>)
                    .map_err(|e| port_error(&e.to_string())),
                Target::Network(s) => open_net(s),
                Target::Practice(k) => Ok(Box::new(crate::sim::SimPort::new(*k)) as Box<dyn Port>),
                Target::Auto => unreachable!(),
            };
            match port.and_then(|q| self.handshake(q)) {
                Ok(l) => {
                    self.link = Some(l);
                    {
                        let mut s = lock(&self.shared);
                        // A board that has just started takes the place where the head is for its old zero.
                        let moved = s.mpos.iter().any(|v| v.abs() > 0.5);
                        s.unsure |= s.progress.as_ref().is_some_and(|q| q.phase != Phase::Done);
                        s.lost |= s.unsure || (moved && self.link.as_ref().is_some_and(|l| l.booted));
                        s.pins.clear();
                        s.settings.clear();
                        s.alarm = None;
                        s.pointer = false;
                        s.homed = false;
                        s.planner = 15;
                        if !s.busy() && s.progress.as_ref().is_some_and(|q| q.phase == Phase::Done) {
                            s.progress = None;
                        }
                    }
                    self.set_conn(Conn::On(name));
                    let l = self.link.as_mut().unwrap();
                    // M5: after a crash or a pulled cable the beam may still be on.
                    l.manual.extend(["$I", "$$", "M5"].map(String::from));
                    return;
                }
                Err(e) => why = e,
            }
        }
        self.set_conn(Conn::Lost(why));
    }

    fn handshake(&mut self, port: Box<dyn Port>) -> Result<Link, String> {
        let now = Instant::now();
        let mut l = Link {
            port,
            partial: vec![],
            room: RX_ROOM,
            flight: Default::default(),
            manual: Default::default(),
            last_heard: now,
            last_poll: now,
            last_paint: now,
            homing: false,
            pointer_since: None,
            welcomed: false,
            statuses: 0,
            stuck: 0,
            resetting: false,
            booted: false,
            jog_until: None,
            abort: None,
        };
        let mut buf = [0u8; 256];
        let mut text = String::new();
        let mut asked = now;
        // Opening the port restarts many boards, which then need a second or two to boot.
        let mut woken = None;
        while now.elapsed() < Duration::from_millis(4000) || woken.is_some_and(|t: Instant| t.elapsed() < Duration::from_millis(3500)) {
            if text.is_empty() && woken.is_none() && now.elapsed() > Duration::from_millis(2500) {
                l.port.wake();
                woken = Some(Instant::now());
            }
            let n = l.port.read(&mut buf).map_err(|e| port_error(&e.to_string()))?;
            text.push_str(&String::from_utf8_lossy(&buf[..n]));
            let low = text.to_lowercase();
            if low.contains("grbl") && text.ends_with('\n') || (text.contains('<') && text.contains('>') && text.contains("Pos:")) {
                // Swallow late replies to the questions above, or they would be counted for the first real command.
                let mut quiet_since = Instant::now();
                let t = Instant::now();
                while quiet_since.elapsed() < Duration::from_millis(100) && t.elapsed() < Duration::from_millis(800) {
                    if l.port.read(&mut buf).map_err(|e| port_error(&e.to_string()))? > 0 {
                        quiet_since = Instant::now();
                    }
                }
                l.last_heard = Instant::now();
                l.booted = low.contains("grbl");
                return Ok(l);
            }
            if asked.elapsed() > Duration::from_millis(700) {
                asked = Instant::now();
                l.port.write_all(b"\r\n?").map_err(|e| port_error(&e.to_string()))?;
            }
        }
        Err(if text.is_empty() {
            "The device does not answer. Is the laser switched on, and is no other laser program using it?".into()
        } else {
            "Something answered, but it is not a GRBL laser (or it uses a different baud rate).".into()
        })
    }

    fn real_time(&mut self, b: &[u8]) {
        if let Some(l) = &mut self.link {
            if l.port.write_all(b).is_err() {
                self.lost("The connection to the laser was lost.");
            }
        }
    }

    fn lost(&mut self, why: &str) {
        // The controller may still be listening even if it cannot be heard: switch the beam off.
        if let Some(mut l) = self.link.take() {
            let _ = l.port.write_all(&[RESET]);
        }
        let mut s = lock(&self.shared);
        s.unsure |= s.busy();
        s.lost |= s.busy();
        s.state = State::Unknown;
        s.pointer = false;
        fail(&mut s, why);
        drop(s);
        self.set_conn(Conn::Lost(why.into()));
    }

    fn command(&mut self, c: Cmd) {
        use std::fmt::Write as _;
        let Some(l) = &mut self.link else { return };
        match c {
            Cmd::Disconnect => {
                let _ = l.port.write_all(&[RESET]);
                self.link = None;
                let mut s = lock(&self.shared);
                s.state = State::Unknown;
                s.pointer = false;
                drop(s);
                self.set_conn(Conn::Off);
            }
            Cmd::Line(t) => l.manual.extend(t.lines().map(|q| q.trim().to_string()).filter(|q| !q.is_empty() && q.len() < 100)),
            Cmd::Jog { d, feed } => {
                let mut g = "$J=G91G21".to_string();
                for (a, v) in ['X', 'Y', 'Z'].iter().zip(d) {
                    if v != 0.0 {
                        let _ = write!(g, "{a}{v:.3}");
                    }
                }
                l.manual.push_back(format!("{g}F{feed:.0}"));
            }
            Cmd::Goto { x, y, feed } => l.manual.push_back(format!("$J=G90G21X{x:.3}Y{y:.3}F{feed:.0}")),
            Cmd::CancelJog => self.real_time(&[0x85]),
            Cmd::Home => {
                l.homing = true;
                l.manual.push_back("$H".into());
            }
            Cmd::Unlock => l.manual.push_back("$X".into()),
            Cmd::Pointer(v) => {
                match v {
                    // G1 is needed: in laser mode GRBL keeps the beam off while the last motion was G0.
                    Some(s) => {
                        l.pointer_since = Some(Instant::now());
                        l.manual.push_back(format!("G1F1000M3S{s:.1}"));
                        lock(&self.shared).pointer = true;
                    }
                    // It counts as off once the laser has confirmed that.
                    None => l.dark(),
                }
            }
            Cmd::Stop => self.halt(),
            Cmd::Resume => self.real_time(b"~"),
            // A pause that comes just after the end would only lock the laser.
            Cmd::Connect(..) | Cmd::Start(_) | Cmd::Adjust(_) | Cmd::Pause => {}
        }
    }

    /// Stop everything and leave the machine ready for the next command.
    fn halt(&mut self) {
        let safe_hold = lock(&self.shared).settings.get(&32) == Some(&1.0);
        if safe_hold {
            // Brake first, then reset: the beam goes off at once and the position stays known.
            self.real_time(b"!");
            // A heavy, slow machine needs a while to stop. Resetting before it stands still would lose the position.
            let limit = {
                let s = lock(&self.shared);
                let get = |k: u32, d: f64| s.settings.get(&k).copied().filter(|v| *v > 0.0).unwrap_or(d);
                let t = (get(110, 6000.0) / 60.0 / get(120, 200.0)).max(get(111, 6000.0) / 60.0 / get(121, 200.0));
                Duration::from_secs_f64((t * 1.5 + 0.6).clamp(0.8, 6.0))
            };
            let t = Instant::now();
            // The first report may have been on its way already when the brake was pressed.
            let seen = self.link.as_ref().map_or(0, |l| l.statuses) + 2;
            let mut asked: Option<Instant> = None;
            while t.elapsed() < limit && self.link.is_some() {
                if asked.is_none_or(|a| a.elapsed() > Duration::from_millis(40)) {
                    asked = Some(Instant::now());
                    self.real_time(b"?");
                }
                self.pump(None);
                let s = lock(&self.shared);
                let still = matches!(s.state, State::Idle | State::Alarm) || (s.state == State::Hold && !s.braking);
                if still && self.link.as_ref().is_some_and(|l| l.statuses >= seen) {
                    break;
                }
            }
        }
        self.real_time(&[RESET]);
        let Some(l) = &mut self.link else { return };
        l.resetting = true;
        l.jog_until = None;
        l.flight.clear();
        l.manual.clear();
        l.welcomed = false;
        l.abort = None;
        l.pointer_since = None;
        lock(&self.shared).pointer = false;
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(2500) && self.link.as_ref().is_some_and(|l| !l.welcomed) {
            self.pump(None);
        }
        // Unlock only when the position is still good. Otherwise that is for the user to decide.
        let unsure = lock(&self.shared).unsure;
        if let (Some(l), false) = (&mut self.link, unsure) {
            l.manual.push_back("$X".into());
        }
    }

    /// A job that lowered the head was cut short: bring it back up, or the next one would start too low.
    fn lift(&mut self, st: &Start, z: f64) {
        let known = !lock(&self.shared).unsure;
        if let (Some(l), true) = (&mut self.link, known && st.job.events.iter().any(|e| matches!(e.1, crate::job::Event::Z(_)))) {
            l.manual.push_back(format!("G21G90G0Z{z:.3}"));
        }
    }

    fn run_job(&mut self, st: Start) {
        let total = st.job.moves.len();
        let z = st.z0.unwrap_or_else(|| lock(&self.shared).z());
        if self.link.is_none() || total == 0 {
            return;
        }
        {
            let mut s = lock(&self.shared);
            s.progress = Some(Progress {
                label: st.label.clone(),
                phase: Phase::Running,
                index: st.from,
                total,
                started: Instant::now(),
                finished: None,
                paused: (Duration::ZERO, None),
                shift: st.shift,
            });
            s.pointer = false;
            if st.from == 0 {
                s.unsure = false;
            }
        }
        self.real_time(&[0x90, 0x99]); // speed and power back to 100 %
        lock(&self.shared).over = [100, 100];
        if self.link.is_none() {
            return;
        }
        let _awake = crate::power::StayAwake::new();
        let l = self.link.as_mut().unwrap();
        l.pointer_since = None;
        l.abort = None;
        let mut code = st.job.gcode(&st.machine, st.shift, st.from);
        code.z0 = st.z0;
        let mut tail: VecDeque<String> = st.park.iter().flat_map(|q| [format!("G0X{:.3}Y{:.3}", q.x, q.y), "G4P0.1".into()]).collect();
        let mut next: Option<(String, usize)> = None;
        let mut settled: Option<u64> = None;
        let mut moved = (Instant::now(), [f64::NAN; 3]);
        let mut held = false;
        let mut hold_beam_off = false;
        loop {
            // Commands first: Stop must never wait behind the stream.
            loop {
                match self.rx.try_recv() {
                    Ok(Cmd::Stop) => {
                        self.phase(Phase::Stopping);
                        self.halt();
                        self.lift(&st, z);
                        self.end(Phase::Stopped);
                        return;
                    }
                    Ok(Cmd::Pause) => {
                        self.real_time(b"!");
                        self.phase(Phase::Paused);
                        hold_beam_off = lock(&self.shared).settings.get(&32) != Some(&1.0);
                    }
                    Ok(Cmd::Resume) => {
                        self.real_time(b"~");
                        self.phase(Phase::Running);
                    }
                    Ok(Cmd::Disconnect) | Err(TryRecvError::Disconnected) => {
                        self.halt();
                        self.end(Phase::Stopped);
                        self.command(Cmd::Disconnect);
                        return;
                    }
                    Ok(Cmd::Adjust(b)) => self.real_time(&[b]),
                    Ok(_) => {} // jogging etc. is ignored while burning
                    Err(TryRecvError::Empty) => break,
                }
            }
            if hold_beam_off && lock(&self.shared).state == State::Hold {
                self.real_time(&[0x9E]); // without laser mode the beam would stay on during a pause
                hold_beam_off = false;
            }
            let mut feed = || {
                if next.is_none() {
                    next = code.next().or_else(|| tail.pop_front()).map(|g| (g, code.i));
                }
                next.take()
            };
            let mut back = None;
            self.pump(Some((&mut feed, &mut back)));
            if back.is_some() {
                next = back;
            }
            let Some(l) = &mut self.link else { return };
            if let Some(why) = l.abort.take() {
                self.halt();
                self.lift(&st, z);
                let mut s = lock(&self.shared);
                fail(&mut s, &why);
                drop(s);
                (self.repaint)();
                return;
            }
            let l = self.link.as_mut().unwrap();
            if l.stuck >= 8 {
                l.stuck = 0;
                if next.is_none() {
                    l.flight.clear(); // everything was carried out, only a reply got lost
                } else {
                    l.abort = Some("Part of the data got lost on the way to the laser. A shorter USB cable, away from the laser's power cable, usually helps.".into());
                    continue;
                }
            }
            if next.is_none() && l.flight.is_empty() && l.manual.is_empty() {
                // Everything is accepted, which does not mean carried out: wait for fresh reports saying the head has
                // really stopped. Stop still works meanwhile, see the top of the loop.
                let since = *settled.get_or_insert_with(|| {
                    moved.0 = Instant::now();
                    l.statuses
                });
                if l.statuses < since + 2 {
                    continue;
                }
                let mut s = lock(&self.shared);
                let paused = s.progress.as_ref().is_some_and(|q| q.phase == Phase::Paused);
                let holding = matches!(s.state, State::Hold | State::Door);
                if holding || s.mpos != moved.1 {
                    moved = (Instant::now(), s.mpos);
                }
                if s.state == State::Idle {
                    drop(s);
                    self.end(Phase::Done);
                    return;
                } else if s.state == State::Alarm {
                    (s.unsure, s.lost) = (true, true);
                    l.abort = Some(alarm_text(s.alarm.unwrap_or(0)).into());
                } else if moved.0.elapsed() > SETTLE_LIMIT {
                    l.abort = Some("The laser did not report that it finished, although the head stands still. Check the end of the burn.".into());
                } else if holding && !paused {
                    // Paused on the machine itself, or by its lid: offer Continue.
                    held = true;
                    drop(s);
                    self.phase(Phase::Paused);
                } else if !holding && std::mem::take(&mut held) && paused {
                    drop(s);
                    self.phase(Phase::Running);
                }
            } else {
                settled = None;
            }
        }
    }

    fn phase(&self, ph: Phase) {
        if let Some(q) = &mut lock(&self.shared).progress {
            q.set(ph);
        }
        (self.repaint)();
    }
    fn end(&self, ph: Phase) {
        if let Some(q) = &mut lock(&self.shared).progress {
            if ph == Phase::Done {
                q.index = q.total;
            }
            q.set(ph);
            q.finished = Some(Instant::now());
        }
        (self.repaint)();
    }

    /// One round: read replies, poll status, top up the controller's buffer.
    #[allow(clippy::type_complexity)]
    fn pump(&mut self, source: Option<(&mut dyn FnMut() -> Option<(String, usize)>, &mut Option<(String, usize)>)>) {
        let Some(l) = &mut self.link else { return };
        let mut buf = [0u8; 1024];
        match l.port.read(&mut buf) {
            Ok(n) => {
                if n > 0 {
                    l.last_heard = Instant::now();
                    l.partial.extend_from_slice(&buf[..n]);
                }
            }
            Err(_) => return self.lost("The connection to the laser was lost. Check the USB cable."),
        }
        while let Some(i) = l.partial.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = l.partial.drain(..=i).collect();
            let line = String::from_utf8_lossy(&line).trim().to_string();
            if !line.is_empty() {
                handle_line(l, &mut lock(&self.shared), &line, source.is_some());
            }
        }
        if l.partial.len() > 4096 {
            l.partial.clear(); // line noise
        }
        // Homing keeps the controller silent for as long as it takes.
        let patience = if l.homing { 120 } else { 6 };
        if l.last_heard.elapsed() > Duration::from_secs(patience) {
            return self.lost("The laser stopped answering. Check its power and the USB cable.");
        }
        if l.last_poll.elapsed() > Duration::from_millis(if source.is_some() { 200 } else { 120 }) {
            l.last_poll = Instant::now();
            if l.port.write_all(b"?").is_err() {
                return self.lost("The connection to the laser was lost. Check the USB cable.");
            }
        }
        if l.pointer_since.is_some_and(|t| t.elapsed() > POINTER_LIMIT) {
            l.dark();
            let mut s = lock(&self.shared);
            s.notices.push_back("The pointer was switched off automatically.".into());
        }
        if source.is_none() && l.stuck >= 8 {
            l.stuck = 0;
            l.flight.clear();
        }
        let mut batch: Vec<u8> = vec![];
        // Settings go one at a time: while a board writes its memory it can miss incoming bytes.
        let mut wait = l.flight.back().is_some_and(|f| solo(&f.2));
        let mut used: usize = l.flight.iter().map(|q| q.0).sum();
        while let Some(m) = l.manual.front() {
            if (l.jogging() && !m.starts_with("$J")) || wait || (solo(m) && !l.flight.is_empty()) || (used + m.len() + 1 > l.room && used > 0) {
                break;
            }
            let m = l.manual.pop_front().unwrap();
            log(&mut lock(&self.shared), format!("> {m}"));
            used += m.len() + 1;
            batch.extend_from_slice(m.as_bytes());
            batch.push(b'\n');
            wait = solo(&m);
            l.homing |= m == "$H";
            l.flight.push_back((m.len() + 1, usize::MAX, m));
        }
        if let Some((feed, back)) = source {
            while l.manual.is_empty() && l.abort.is_none() && !wait && !l.jogging() {
                let Some((g, i)) = feed() else { break };
                if g.starts_with(';') {
                    continue;
                }
                if used + g.len() + 1 > l.room {
                    *back = Some((g, i));
                    break;
                }
                used += g.len() + 1;
                batch.extend_from_slice(g.as_bytes());
                batch.push(b'\n');
                l.flight.push_back((g.len() + 1, i, g));
            }
        }
        if !batch.is_empty() && l.port.write_all(&batch).is_err() {
            return self.lost("The connection to the laser was lost. Check the USB cable.");
        }
        if l.last_paint.elapsed() > Duration::from_millis(100) && l.last_heard.elapsed() < Duration::from_millis(100) {
            l.last_paint = Instant::now();
            (self.repaint)();
        }
    }
}

fn solo(line: &str) -> bool {
    line.starts_with('$') && !line.starts_with("$J")
}

fn log(s: &mut Shared, t: String) {
    s.log.push_back(t);
    if s.log.len() > 400 {
        s.log.pop_front();
    }
}

fn handle_line(l: &mut Link, s: &mut Shared, line: &str, in_job: bool) {
    if line.starts_with('<') {
        l.statuses += 1;
        return parse_status(l, s, line);
    }
    if line == "ok" {
        l.stuck = 0;
        if let Some((_, i, text)) = l.flight.pop_front() {
            if text == "$$" {
                s.settings_rev += 1;
            }
            if text == "$H" {
                l.homing = false;
                s.homed = true;
                s.unsure = false;
                s.lost = false;
                // The position we know is from before; the next report brings the new one.
                s.state = State::Home;
            }
            if text.starts_with("G10L20") {
                s.lost = false;
            }
            if text.starts_with("M5") {
                s.pointer = false;
            }
            if text.starts_with("$J") {
                // The next report may have been on its way already.
                l.jog_until = Some(l.statuses + 2);
            }
            if text == "$X" || text == "$H" {
                s.alarm = None;
            }
            if i != usize::MAX {
                if let Some(q) = &mut s.progress {
                    q.index = i.min(q.total);
                }
            }
        }
        return;
    }
    if let Some(code) = line.strip_prefix("error:") {
        l.stuck = 0;
        let (_, i, text) = l.flight.pop_front().unwrap_or_default();
        l.homing = false;
        let msg = error_text(code.trim());
        log(s, format!("{line}  ({text})"));
        // "$I" and friends are optional on some boards.
        if in_job && i != usize::MAX {
            l.abort = Some(format!("The laser rejected a command: {msg}"));
        } else if !text.starts_with("$I") && text != "M5" {
            s.notices.push_back(msg.to_string());
        }
        return;
    }
    log(s, line.to_string());
    if let Some(code) = line.strip_prefix("ALARM:") {
        let n = code.trim().parse().unwrap_or(0);
        s.alarm = Some(n);
        s.state = State::Alarm;
        // Hitting a switch, stopping dead or failing to home all lose steps. A soft limit (2) does not.
        if matches!(n, 1 | 3 | 6..=9) {
            s.unsure = true;
            s.lost = true;
            s.homed = false;
        }
        s.pointer = false;
        l.jog_until = None;
        l.homing = false;
        l.flight.clear();
        l.manual.clear();
        if in_job {
            l.abort = Some(alarm_text(n).into());
        } else if matches!(n, 1 | 2) {
            // Now the laser waits for a reset and answers nothing else. It stays locked afterwards.
            l.resetting = l.port.write_all(&[RESET]).is_ok();
        }
    } else if line.to_lowercase().starts_with("grbl") {
        // Also appears when the board restarts by itself.
        // Also when all commands were accepted: the moves that were still waiting are gone.
        if in_job && !(l.flight.is_empty() && l.resetting) {
            s.unsure = true;
            l.abort = Some("The laser restarted in the middle of the job. Common causes: a loose or long USB cable, or a weak power supply.".into());
        }
        if !std::mem::take(&mut l.resetting) {
            // It restarted by itself and counts from wherever the head is now.
            s.lost = true;
            s.homed = false;
            s.unsure |= s.progress.as_ref().is_some_and(|q| q.phase != Phase::Done);
        }
        s.pointer = false;
        l.jog_until = None;
        l.welcomed = true;
        l.flight.clear();
        s.version = line.to_string();
    } else if let Some((k, v)) = line.strip_prefix('$').and_then(|q| q.split_once('=')) {
        // Some firmwares append a comment: "$30=1000 (max power)"
        if let (Ok(k), Ok(v)) = (k.parse(), v.split_whitespace().next().unwrap_or("").parse()) {
            s.settings.insert(k, v);
        }
    } else if let Some(o) = line.strip_prefix("[OPT:") {
        let f: Vec<&str> = o.trim_end_matches(']').split(',').collect();
        if let Some(n) = f.get(1).and_then(|n| n.parse::<usize>().ok()) {
            s.planner = n.clamp(1, 2000);
        }
        if let Some(n) = f.get(2).and_then(|n| n.parse::<usize>().ok()) {
            l.room = n.saturating_sub(1).clamp(RX_ROOM, 1023);
        }
    }
}

fn parse_status(l: &mut Link, s: &mut Shared, line: &str) {
    let mut f = line.trim_matches(['<', '>']).split('|');
    let (state, detail) = f.next().map(|q| q.split_once(':').unwrap_or((q, ""))).unwrap_or_default();
    s.braking = state == "Hold" && detail == "1";
    s.state = match state {
        "Idle" => State::Idle,
        "Run" => State::Run,
        "Hold" => State::Hold,
        "Jog" => State::Jog,
        "Alarm" => State::Alarm,
        "Home" => State::Home,
        "Door" => State::Door,
        _ => State::Other,
    };
    if l.jog_until.is_some_and(|n| l.statuses >= n) && !matches!(s.state, State::Jog | State::Hold) {
        l.jog_until = None;
    }
    let resting = matches!(s.state, State::Idle | State::Alarm) && !l.homing;
    l.stuck = if resting && !l.flight.is_empty() { l.stuck + 1 } else { 0 };
    if s.state == State::Alarm && l.flight.is_empty() && s.alarm.is_none() {
        s.alarm = Some(0);
    }
    if !matches!(s.state, State::Alarm) && s.alarm == Some(0) {
        s.alarm = None;
    }
    let vec3 = |v: &str| -> Option<[f64; 3]> {
        let n: Vec<f64> = v.split(',').map_while(|q| q.parse().ok()).collect();
        (n.len() >= 2).then(|| [n[0], n[1], n.get(2).copied().unwrap_or(0.0)])
    };
    let mut wpos = None;
    s.pins.clear(); // only mentioned while something is pressed
    for q in f {
        let Some((k, v)) = q.split_once(':') else { continue };
        match k {
            "MPos" => s.mpos = vec3(v).unwrap_or(s.mpos),
            "WPos" => wpos = vec3(v),
            "Pn" => s.pins = v.chars().filter(|c| c.is_ascii_uppercase()).collect(),
            "Ov" => {
                let n: Vec<u16> = v.split(',').map_while(|q| q.parse().ok()).collect();
                if let [feed, _, power] = n[..] {
                    s.over = [feed, power];
                }
            }
            "WCO" => s.wco = vec3(v).unwrap_or(s.wco),
            _ => {}
        }
    }
    if let Some(w) = wpos {
        s.mpos = std::array::from_fn(|i| w[i] + s.wco[i]);
    }
}

fn open_net(addr: &str) -> Result<Box<dyn Port>, String> {
    use std::net::ToSocketAddrs;
    let full = if addr.contains(':') { addr.to_string() } else { format!("{addr}:23") };
    let bad = |e: String| format!("Could not reach {full} ({e}). Is the laser on the same network?");
    let ip = full.to_socket_addrs().map_err(|e| bad(e.to_string()))?.next().ok_or_else(|| bad("unknown address".into()))?;
    let s = std::net::TcpStream::connect_timeout(&ip, Duration::from_secs(4)).map_err(|e| bad(e.to_string()))?;
    let _ = s.set_nodelay(true);
    s.set_read_timeout(Some(Duration::from_millis(10))).map_err(|e| bad(e.to_string()))?;
    let _ = s.set_write_timeout(Some(Duration::from_secs(3)));
    Ok(Box::new(NetLink(s)))
}

fn port_error(e: &str) -> String {
    let low = e.to_lowercase();
    if low.contains("denied") || low.contains("permission") {
        if cfg!(target_os = "linux") {
            "Linux did not allow access to the USB port. Run  sudo usermod -aG dialout $USER  then log out and in again.".into()
        } else {
            "The USB port is in use. Close LightBurn, LaserGRBL or any other laser program and try again.".into()
        }
    } else if low.contains("busy") {
        "The USB port is in use. Close any other laser program and try again.".into()
    } else {
        format!("The USB port could not be opened ({e}).")
    }
}

pub fn error_text(code: &str) -> &'static str {
    match code {
        "5" => "Homing is switched off in the laser's settings.",
        "8" => "The laser is busy. Wait until it stops moving.",
        "9" => "The laser is locked. Press Unlock (or Home) first.",
        "15" => "That move would leave the work area.",
        "20" => "The laser's firmware does not know one of the commands.",
        "22" => "No speed was set for this move.",
        _ => "The laser did not understand a command.",
    }
}

pub fn alarm_text(code: u32) -> &'static str {
    match code {
        1 => "The laser hit an end switch. Move the head away from the edge, then unlock.",
        2 => "The job would have left the machine's work area, so it was stopped.",
        3 => "The laser was stopped while moving, so its position may be slightly off. Unlock and check the start position.",
        4 | 5 => "The probe did not work as expected.",
        6..=9 => "Homing did not finish. Check that nothing blocks the head and that the end switches work.",
        _ => "The laser is locked for safety. Home it, or unlock it if the head is where you expect.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::*;

    /// A cable that swallows one "ok".
    struct Lossy {
        sim: crate::sim::SimPort,
        text: Vec<u8>,
        oks: usize,
        lose: usize,
    }
    impl Port for Lossy {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let mut b = [0u8; 512];
            let n = self.sim.read(&mut b)?;
            for c in &b[..n] {
                self.text.push(*c);
                if self.text.ends_with(b"ok\r\n") {
                    self.oks += 1;
                    if self.oks == self.lose {
                        self.text.truncate(self.text.len() - 4);
                    }
                }
            }
            let n = self.text.len().min(buf.len());
            buf[..n].copy_from_slice(&self.text[..n]);
            self.text.drain(..n);
            Ok(n)
        }
        fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
            self.sim.write_all(data)
        }
    }

    fn burn_with_lost_ok(lose_from_end: usize) -> Phase {
        let mut q = Project::default();
        let sub = Sub { paths: vec![Path::rect(10., 10., 20., 20.)], ..Default::default() };
        q.add(Object::new("r", 4, Affine::IDENTITY, Shape::Vector(Arc::new(vec![sub; 40]))));
        let m = Machine::default();
        let job = Arc::new(crate::cam::build(&q, &m, true, &std::sync::atomic::AtomicBool::new(false)).ok().unwrap());
        let lines = job.gcode(&m, p(0., 0.), 0).filter(|l| !l.starts_with(';')).count();
        let (_tx, rx) = channel();
        let mut w = Worker { rx, shared: Default::default(), repaint: Box::new(|| {}), link: None };
        let port = Lossy { sim: crate::sim::SimPort::new(3000.0), text: vec![], oks: 0, lose: usize::MAX };
        w.link = Some(w.handshake(Box::new(port)).unwrap_or_else(|e| panic!("{e}")));
        // Count from here on.
        let port = Lossy { sim: crate::sim::SimPort::new(3000.0), text: vec![], oks: 0, lose: lines - lose_from_end };
        w.link.as_mut().unwrap().port = Box::new(port);
        w.link.as_mut().unwrap().port.read(&mut [0u8; 256]).unwrap();
        w.run_job(Start { job, machine: m, shift: p(0., 0.), from: 0, label: "t".into(), park: None, z0: None });
        let ph = lock(&w.shared).progress.as_ref().unwrap().phase.clone();
        ph
    }

    #[test]
    fn a_lost_reply_at_the_end_does_not_hang_the_job() {
        assert_eq!(burn_with_lost_ok(1), Phase::Done);
    }

    /// Accepts every line at once and reports whatever the test wants.
    #[derive(Default)]
    struct Script {
        state: &'static str,
        out: Vec<u8>,
        lines: Vec<String>,
        partial: String,
        resets: usize,
        gone: bool,
    }
    struct ScriptPort(Arc<Mutex<Script>>);
    impl Port for ScriptPort {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            std::thread::sleep(Duration::from_millis(1));
            let mut s = self.0.lock().unwrap();
            if s.gone {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            let n = s.out.len().min(buf.len());
            buf[..n].copy_from_slice(&s.out[..n]);
            s.out.drain(..n);
            Ok(n)
        }
        fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
            let mut s = self.0.lock().unwrap();
            for b in data {
                match b {
                    b'?' => {
                        let t = format!("<{}|MPos:1.000,1.000,0.000>\r\n", s.state);
                        s.out.extend(t.bytes());
                    }
                    0x18 => {
                        s.resets += 1;
                        s.out.extend(b"Grbl 1.1h\r\n");
                    }
                    b'\n' => {
                        let l = std::mem::take(&mut s.partial);
                        s.lines.push(l);
                        s.out.extend(b"ok\r\n");
                    }
                    b' '..=b'}' => s.partial.push(*b as char),
                    _ => {}
                }
            }
            Ok(())
        }
    }

    /// Runs a small job until every line is accepted while the head still moves, then lets `then` happen.
    fn after_last_ok(then: impl FnOnce(&Mutex<Script>, &Mutex<Shared>, &Sender<Cmd>)) -> (Phase, usize) {
        let script = Arc::new(Mutex::new(Script { state: "Run", out: b"Grbl 1.1h\r\n".to_vec(), ..Default::default() }));
        let mut q = Project::default();
        q.add(Object::new("r", 3, Affine::IDENTITY, Shape::Vector(Arc::new(vec![Sub { paths: vec![Path::rect(10., 10., 10., 6.)], ..Default::default() }]))));
        let machine = Machine::default();
        let job = Arc::new(crate::cam::build(&q, &machine, true, &std::sync::atomic::AtomicBool::new(false)).ok().unwrap());
        let (tx, rx) = channel();
        let shared: Arc<Mutex<Shared>> = Default::default();
        let mut w = Worker { rx, shared: shared.clone(), repaint: Box::new(|| {}), link: None };
        w.link = Some(w.handshake(Box::new(ScriptPort(script.clone()))).unwrap_or_else(|e| panic!("{e}")));
        let t = std::thread::spawn(move || w.run_job(Start { job, machine, shift: p(0., 0.), from: 0, label: "t".into(), park: None, z0: None }));
        until("last ok", || script.lock().unwrap().lines.last().is_some_and(|l| l == "M9") && script.lock().unwrap().lines.len() > 5);
        std::thread::sleep(Duration::from_millis(700));
        assert_eq!(phase_of(&shared), Phase::Running, "accepted is not finished");
        assert_eq!(script.lock().unwrap().resets, 0);
        then(&script, &shared, &tx);
        until("end", || !lock(&shared).busy());
        t.join().unwrap();
        let r = script.lock().unwrap().resets;
        (phase_of(&shared), r)
    }
    fn phase_of(s: &Mutex<Shared>) -> Phase {
        lock(s).progress.as_ref().unwrap().phase.clone()
    }
    fn until(what: &str, f: impl Fn() -> bool) {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < Duration::from_secs(10), "timed out: {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_job_is_finished_only_once_the_laser_is_idle() {
        assert_eq!(after_last_ok(|s, _, _| s.lock().unwrap().state = "Idle"), (Phase::Done, 0));
    }

    #[test]
    fn trouble_after_the_last_ok_is_not_success() {
        std::thread::scope(|t| {
            let failed = |r: (Phase, usize)| assert!(matches!(r.0, Phase::Failed(_)), "{r:?}");
            t.spawn(move || failed(after_last_ok(|s, _, _| s.lock().unwrap().state = "Alarm")));
            t.spawn(move || failed(after_last_ok(|s, _, _| s.lock().unwrap().gone = true)));
            // The board restarts by itself and then has nothing left to do.
            t.spawn(move || {
                failed(after_last_ok(|s, _, _| {
                    let mut s = s.lock().unwrap();
                    s.state = "Idle";
                    s.out.extend(b"Grbl 1.1h\r\n");
                }))
            });
            // Never idle, never moving: the time limit ends it.
            t.spawn(move || failed(after_last_ok(|_, _, _| {})));
        });
    }

    #[test]
    fn a_hold_after_the_last_ok_waits_for_the_user() {
        let r = after_last_ok(|s, shared, _| {
            s.lock().unwrap().state = "Hold:0";
            until("paused", || phase_of(shared) == Phase::Paused);
            // Longer than the time limit: a pause may take as long as it likes.
            std::thread::sleep(SETTLE_LIMIT + Duration::from_millis(300));
            assert_eq!(phase_of(shared), Phase::Paused);
            s.lock().unwrap().state = "Run";
            until("running", || phase_of(shared) == Phase::Running);
            s.lock().unwrap().state = "Idle";
        });
        assert_eq!(r, (Phase::Done, 0));
    }

    #[test]
    fn stop_does_not_wait_for_idle() {
        let r = after_last_ok(|s, shared, tx| {
            let t = Instant::now();
            tx.send(Cmd::Stop).unwrap();
            until("reset", || s.lock().unwrap().resets == 1);
            assert!(t.elapsed() < Duration::from_millis(200), "{:?}", t.elapsed());
            until("stopped", || phase_of(shared) == Phase::Stopped);
        });
        assert_eq!(r, (Phase::Stopped, 1));
    }

    #[test]
    fn pressed_switches_are_shown_only_while_pressed() {
        let (_tx, rx) = channel();
        let mut w = Worker { rx, shared: Default::default(), repaint: Box::new(|| {}), link: None };
        let mut l = w.handshake(Box::new(crate::sim::SimPort::new(100.0))).unwrap_or_else(|e| panic!("{e}"));
        let mut s = lock(&w.shared).clone();
        parse_status(&mut l, &mut s, "<Idle|MPos:0.000,0.000,0.000|FS:0,0|Pn:XD>");
        assert_eq!(s.pins, "XD");
        parse_status(&mut l, &mut s, "<Idle|MPos:0.000,0.000,0.000|FS:0,0>");
        assert_eq!(s.pins, "");
    }

    #[test]
    fn settings_travel_alone() {
        let (_tx, rx) = channel();
        let mut w = Worker { rx, shared: Default::default(), repaint: Box::new(|| {}), link: None };
        w.link = Some(w.handshake(Box::new(crate::sim::SimPort::new(100.0))).unwrap_or_else(|e| panic!("{e}")));
        w.command(Cmd::Line("$32=1\n$$\nG4P0".into()));
        let mut most = 0;
        for _ in 0..200 {
            w.pump(None);
            let f = &w.link.as_ref().unwrap().flight;
            most = most.max(f.len());
        }
        assert_eq!(most, 1);
        assert_eq!(lock(&w.shared).settings_rev, 1);
    }
}
