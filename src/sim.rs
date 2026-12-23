//! A practice laser that behaves like a real GRBL board: 128-byte buffer, 15-block planner, real motion times,
//! a head that needs time to brake, and an alarm when it is reset while moving.
use crate::geom::*;
use crate::grbl::Port;
use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default, Debug, Clone)]
pub struct Stats {
    pub overflow: bool,
    pub bad_lines: Vec<String>,
    pub burnt_mm: f64,
    /// Travel (G0) with a non-zero S.
    pub hot_travel: usize,
    pub lines: usize,
    pub max_x: f64,
}

struct Block {
    from: [f64; 3],
    to: [f64; 3],
    secs: f64,
    burn: bool,
    jog: bool,
}

pub struct SimPort {
    k: f64,
    rx: VecDeque<u8>,
    tx: VecDeque<u8>,
    plan: VecDeque<Block>,
    done: f64,
    last: Instant,
    pos: [f64; 3],
    target: [f64; 3],
    wco: [f64; 3],
    hold: bool,
    brake: Option<Instant>,
    alarm: bool,
    over: [i32; 2],
    abs: bool,
    motion: u8,
    feed: f64,
    s: f64,
    on: bool,
    bed: f64,
    settings: std::collections::BTreeMap<u32, f64>,
    /// Where the head is after homing, in machine coordinates.
    home: [f64; 2],
    pins: String,
    door: bool,
    /// After hitting a switch or a soft limit GRBL waits for a reset and says nothing.
    deaf: bool,
    reports: u32,
    pub stats: Arc<Mutex<Stats>>,
}

pub const BED: f64 = 400.0;

impl SimPort {
    pub fn new(k: f64) -> Self {
        let mut s = SimPort {
            k: k.max(0.01),
            rx: Default::default(),
            tx: Default::default(),
            plan: Default::default(),
            done: 0.0,
            last: Instant::now(),
            pos: [0.0; 3],
            target: [0.0; 3],
            wco: [0.0; 3],
            hold: false,
            brake: None,
            alarm: false,
            over: [100; 2],
            abs: true,
            motion: 0,
            feed: 0.0,
            s: 0.0,
            on: false,
            bed: BED,
            settings: [(0, 10.0), (20, 0.0), (21, 0.0), (22, 1.0), (30, 1000.0), (31, 0.0), (32, 1.0), (100, 80.0), (101, 80.0), (110, 10000.0), (111, 10000.0), (120, 1000.0), (121, 800.0), (130, BED), (131, BED)].into(),
            home: [0.0; 2],
            pins: String::new(),
            door: false,
            deaf: false,
            reports: 0,
            stats: Default::default(),
        };
        s.say("\r\nGrbl 1.1h ['$' for help]");
        s
    }
    fn say(&mut self, t: &str) {
        self.tx.extend(t.bytes());
        self.tx.extend(b"\r\n");
    }

    fn on_setting(&self, k: u32) -> bool {
        self.settings.get(&k).is_some_and(|v| *v != 0.0)
    }
    /// Machines that home to the back right count from there into negative numbers.
    fn range(&self, i: usize) -> (f64, f64) {
        if self.home[i] < 0.0 { (-self.bed, 0.0) } else { (0.0, self.bed) }
    }
    fn hard_alarm(&mut self, n: u32) {
        self.plan.clear();
        self.rx.clear();
        self.done = 0.0;
        self.target = self.pos;
        self.on = false;
        self.alarm = true;
        self.say(&format!("ALARM:{n}"));
        self.say("[MSG:Reset to continue]");
        self.deaf = true;
    }
    /// Things that happen to a machine, for tests: "$SIM=PIN X", "$SIM=PIN" (released), "$SIM=DOOR", "$SIM=HOME -1,-1"
    fn happen(&mut self, what: &str) {
        let (a, b) = what.split_once(' ').unwrap_or((what, ""));
        match a {
            "PIN" => {
                self.pins = b.into();
                if self.on_setting(21) && b.contains(['X', 'Y', 'Z']) {
                    self.hard_alarm(1);
                }
            }
            "DOOR" => {
                self.door = true;
                self.hold = true;
            }
            "HOME" => {
                let v: Vec<f64> = b.split(',').filter_map(|q| q.parse().ok()).collect();
                self.home = [v[0], v[1]];
            }
            _ => {}
        }
    }

    fn advance(&mut self) {
        let mut dt = self.last.elapsed().as_secs_f64() * self.k;
        self.last = Instant::now();
        loop {
            // The controller parses lines whenever the planner has room.
            while self.plan.len() < 15 && !self.deaf {
                let Some(i) = self.rx.iter().position(|b| *b == b'\n') else { break };
                let l: Vec<u8> = self.rx.drain(..=i).collect();
                let l = String::from_utf8_lossy(&l).trim().to_string();
                let r = self.exec(&l);
                if !self.deaf {
                    self.say(&r);
                }
            }
            if self.hold {
                return;
            }
            let Some(b) = self.plan.front() else { return };
            if self.done + dt < b.secs {
                self.done += dt;
                let f = self.done / b.secs;
                self.pos = std::array::from_fn(|i| b.from[i] + (b.to[i] - b.from[i]) * f);
                return;
            }
            dt -= b.secs - self.done;
            self.done = 0.0;
            self.pos = b.to;
            if b.burn {
                self.stats.lock().unwrap().burnt_mm += (b.to[0] - b.from[0]).hypot(b.to[1] - b.from[1]);
            }
            self.plan.pop_front();
        }
    }

    fn exec(&mut self, l: &str) -> String {
        self.stats.lock().unwrap().lines += 1;
        if l.is_empty() {
            return "ok".into();
        }
        let (body, jog) = match l.strip_prefix("$J=") {
            Some(b) => (b, true),
            None => (l, false),
        };
        let jogging = self.plan.front().is_some_and(|b| b.jog);
        if !jog && l.starts_with('$') {
            if let Some(what) = l.strip_prefix("$SIM=") {
                self.happen(what);
                return "ok".into();
            }
            let moving = !self.plan.is_empty() || self.hold;
            if (moving && l != "$X" && l != "$$") || (l == "$$" && moving && !jogging) {
                return "error:8".into();
            }
            if let Some((k, v)) = l[1..].split_once('=').and_then(|q| Some((q.0.parse().ok()?, q.1.parse().ok()?))) {
                self.settings.insert(k, v);
                return "ok".into();
            }
            match l {
                "$$" => {
                    for (k, v) in self.settings.clone() {
                        self.say(&format!("${k}={v:.3}"));
                    }
                }
                "$I" => {
                    self.say("[VER:1.1h.20190825:PRACTICE]");
                    self.say("[OPT:V,15,128]");
                }
                "$X" => self.alarm = false,
                "$H" => {
                    self.alarm = false;
                    self.pos = [self.home[0], self.home[1], 0.0];
                    self.target = self.pos;
                }
                _ => {}
            }
            return "ok".into();
        }
        if self.alarm || (jogging && !jog) {
            return "error:9".into();
        }
        let (mut abs, mut feed, mut moved) = (self.abs, self.feed, false);
        let mut ax: [Option<f64>; 3] = [None; 3];
        let mut set_origin = false;
        let mut it = body.char_indices().peekable();
        while let Some((i, c)) = it.next() {
            let mut j = i + 1;
            while let Some((k, _)) = it.next_if(|q| q.1.is_ascii_digit() || matches!(q.1, '.' | '-')) {
                j = k + 1;
            }
            let Ok(v) = body[i + 1..j].parse::<f64>() else {
                self.stats.lock().unwrap().bad_lines.push(l.into());
                return "error:2".into();
            };
            match (c, v as i32) {
                ('G', 0 | 1) => self.motion = v as u8,
                ('G', 90) => abs = true,
                ('G', 91) => abs = false,
                ('G', 10) => set_origin = true,
                ('G', _) | ('L', _) | ('P', _) => {}
                ('M', 3 | 4) => self.on = true,
                ('M', 5) => self.on = false,
                ('M', _) => {}
                ('X', _) => ax[0] = Some(v),
                ('Y', _) => ax[1] = Some(v),
                ('Z', _) => ax[2] = Some(v),
                ('F', _) => feed = v,
                ('S', _) => self.s = v,
                _ => {
                    self.stats.lock().unwrap().bad_lines.push(l.into());
                    return "error:20".into();
                }
            }
            moved |= matches!(c, 'X' | 'Y' | 'Z');
        }
        if !jog {
            self.abs = abs;
            self.feed = feed;
        }
        if set_origin {
            for i in 0..3 {
                if let Some(v) = ax[i] {
                    self.wco[i] = self.target[i] - v;
                }
            }
            self.reports = 0;
            return "ok".into();
        }
        if moved {
            let from = self.target;
            let to: [f64; 3] = std::array::from_fn(|i| match ax[i] {
                Some(v) if abs => v + self.wco[i],
                Some(v) => from[i] + v,
                None => from[i],
            });
            let outside = (0..2).any(|i| to[i] < self.range(i).0 - 0.001 || to[i] > self.range(i).1 + 0.001);
            if jog && outside {
                return "error:15".into();
            }
            if outside && self.on_setting(20) {
                self.hard_alarm(2);
                return String::new();
            }
            let rapid = self.motion == 0 && !jog;
            if !rapid && feed <= 0.0 {
                return "error:22".into();
            }
            {
                let mut s = self.stats.lock().unwrap();
                s.hot_travel += (rapid && self.on && self.s > 0.0) as usize;
                s.max_x = s.max_x.max(to[0]);
            }
            let d = p(to[0] - from[0], to[1] - from[1]);
            let l = d.x.hypot(d.y).max((to[2] - from[2]).abs());
            let v = if rapid { 10000.0 } else { feed.min(10000.0) } / 60.0;
            self.plan.push_back(Block { from, to, secs: l / v + 0.0002, burn: !rapid && !jog && self.on && self.s > 0.0, jog });
            self.target = to;
        }
        "ok".into()
    }

    fn status(&mut self) {
        if self.deaf {
            return;
        }
        let st = if self.door {
            "Door:0"
        } else if self.alarm {
            "Alarm"
        } else if self.brake.is_some_and(|t| t > Instant::now()) {
            "Hold:1"
        } else if self.hold {
            "Hold:0"
        } else if self.plan.front().is_some_and(|b| b.jog) {
            "Jog"
        } else if !self.plan.is_empty() || !self.rx.is_empty() {
            "Run"
        } else {
            "Idle"
        };
        let (q, w) = (self.pos, self.wco);
        let mut t = format!("<{st}|MPos:{:.3},{:.3},{:.3}|FS:0,0", q[0], q[1], q[2]);
        if !self.pins.is_empty() {
            t += &format!("|Pn:{}", self.pins);
        }
        // Like the real thing, the offset and the overrides are only mentioned now and then.
        match self.reports % 5 {
            0 => t += &format!("|WCO:{:.3},{:.3},{:.3}", w[0], w[1], w[2]),
            1 => t += &format!("|Ov:{},100,{}", self.over[0], self.over[1]),
            _ => {}
        }
        self.reports += 1;
        self.say(&(t + ">"));
    }
}

impl Port for SimPort {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.advance();
        if self.tx.is_empty() {
            std::thread::sleep(Duration::from_millis(if self.k > 50.0 { 1 } else { 5 }));
            self.advance();
        }
        let n = self.tx.len().min(buf.len());
        for (b, v) in buf.iter_mut().zip(self.tx.drain(..n)) {
            *b = v;
        }
        Ok(n)
    }
    fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
        self.advance();
        for &b in data {
            match b {
                b'?' => self.status(),
                b'!' if !self.alarm => {
                    if !self.hold && !self.plan.is_empty() {
                        self.brake = Some(Instant::now() + Duration::from_millis(250));
                    }
                    self.hold = true;
                }
                b'~' => (self.hold, self.door) = (false, false),
                0x90 => self.over[0] = 100,
                0x91 => self.over[0] = (self.over[0] + 10).min(200),
                0x92 => self.over[0] = (self.over[0] - 10).max(10),
                0x99 => self.over[1] = 100,
                0x9A => self.over[1] = (self.over[1] + 10).min(200),
                0x9B => self.over[1] = (self.over[1] - 10).max(10),
                0x18 => {
                    let moving = !self.deaf && !self.plan.is_empty() && (!self.hold || self.brake.is_some_and(|t| t > Instant::now()));
                    self.brake = None;
                    self.deaf = false;
                    self.door = false;
                    self.reports = 0;
                    self.rx.clear();
                    self.plan.clear();
                    self.done = 0.0;
                    self.target = self.pos;
                    self.hold = false;
                    self.on = false;
                    self.s = 0.0;
                    self.motion = 0;
                    self.abs = true;
                    if moving {
                        self.alarm = true;
                        self.say("ALARM:3");
                    }
                    self.say("\r\nGrbl 1.1h ['$' for help]");
                }
                0x85 => {
                    self.plan.clear();
                    self.done = 0.0;
                    self.target = self.pos;
                }
                0x80..=0xFF => {}
                b'\r' => {}
                _ => {
                    self.rx.push_back(b);
                    if self.rx.len() > 128 {
                        self.stats.lock().unwrap().overflow = true;
                    }
                }
            }
        }
        self.advance();
        Ok(())
    }
}
