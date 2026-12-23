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
            stats: Default::default(),
        };
        s.say("\r\nGrbl 1.1h ['$' for help]");
        s
    }
    fn say(&mut self, t: &str) {
        self.tx.extend(t.bytes());
        self.tx.extend(b"\r\n");
    }

    fn advance(&mut self) {
        let mut dt = self.last.elapsed().as_secs_f64() * self.k;
        self.last = Instant::now();
        loop {
            // The controller parses lines whenever the planner has room.
            while self.plan.len() < 15 {
                let Some(i) = self.rx.iter().position(|b| *b == b'\n') else { break };
                let l: Vec<u8> = self.rx.drain(..=i).collect();
                let l = String::from_utf8_lossy(&l).trim().to_string();
                let r = self.exec(&l);
                self.say(&r);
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
        if !jog && l.starts_with('$') {
            match l {
                "$$" => {
                    for q in ["$0=10", "$22=1", "$30=1000", "$31=0", "$32=1", "$110=10000.000", "$111=10000.000", "$120=1000.000", "$121=800.000", "$130=400.000", "$131=400.000"] {
                        self.say(q);
                    }
                }
                "$I" => {
                    self.say("[VER:1.1h.20190825:PRACTICE]");
                    self.say("[OPT:V,15,128]");
                }
                "$X" => self.alarm = false,
                "$H" => {
                    self.alarm = false;
                    self.pos = [0.0; 3];
                    self.target = [0.0; 3];
                }
                _ => {}
            }
            return "ok".into();
        }
        if self.alarm {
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
            return "ok".into();
        }
        if moved {
            let from = self.target;
            let to: [f64; 3] = std::array::from_fn(|i| match ax[i] {
                Some(v) if abs => v + self.wco[i],
                Some(v) => from[i] + v,
                None => from[i],
            });
            if jog && (0..2).any(|i| to[i] < -0.001 || to[i] > self.bed + 0.001) {
                return "error:15".into();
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
        let st = if self.alarm {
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
        self.say(&format!("<{st}|MPos:{:.3},{:.3},{:.3}|FS:0,0|WCO:{:.3},{:.3},{:.3}|Ov:{},100,{}>", q[0], q[1], q[2], w[0], w[1], w[2], self.over[0], self.over[1]));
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
                b'!' => {
                    if !self.hold && !self.plan.is_empty() {
                        self.hold = true;
                        self.brake = Some(Instant::now() + Duration::from_millis(250));
                    }
                }
                b'~' => self.hold = false,
                0x90 => self.over[0] = 100,
                0x91 => self.over[0] = (self.over[0] + 10).min(200),
                0x92 => self.over[0] = (self.over[0] - 10).max(10),
                0x99 => self.over[1] = 100,
                0x9A => self.over[1] = (self.over[1] + 10).min(200),
                0x9B => self.over[1] = (self.over[1] - 10).max(10),
                0x18 => {
                    let moving = !self.plan.is_empty() && (!self.hold || self.brake.is_some_and(|t| t > Instant::now()));
                    self.brake = None;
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
