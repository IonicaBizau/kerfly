//! A finished toolpath: compact moves, timing that mirrors GRBL's own planner, and G-code on demand.
use crate::doc::*;
use crate::geom::*;

pub const RAPID: u16 = u16::MAX;
/// Power is stored in 1/10000 of full power.
pub const FULL: f64 = 10000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub x: f32,
    pub y: f32,
    pub feed: u16,
    pub s: u16,
}

impl Move {
    pub fn p(&self) -> P {
        p(self.x as f64, self.y as f64)
    }
    pub fn is_rapid(&self) -> bool {
        self.s == RAPID
    }
    pub fn power(&self) -> f64 {
        if self.is_rapid() { 0.0 } else { self.s as f64 / FULL }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Step { name: String, kind: OpKind, dynamic: bool, air: bool },
    /// Relative Z move, positive is up.
    Z(f64),
}

#[derive(Clone, Debug, Default)]
pub struct Job {
    pub moves: Vec<Move>,
    /// Applied before the move with this index.
    pub events: Vec<(usize, Event)>,
    /// Area touched by the beam.
    pub burn: BoxOpt,
    /// Area travelled by the head, including run-up beside engravings.
    pub travel: BoxOpt,
    pub seconds: f64,
    /// Seconds of engraving, and of outlines
    pub parts: [f64; 2],
    /// Elapsed time after every 64th move.
    pub(crate) ticks: Vec<f32>,
    pub hull: Vec<P>,
    pub notes: Vec<String>,
}

pub type BoxOpt = Option<BBox>;
const TICK: usize = 64;

impl Job {
    pub fn is_empty(&self) -> bool {
        self.burn.is_none()
    }
    pub fn push(&mut self, q: P, feed: f64, s: u16) {
        self.moves.push(Move { x: q.x as f32, y: q.y as f32, feed: feed.clamp(1.0, 65000.0) as u16, s });
    }
    pub fn event(&mut self, e: Event) {
        self.events.push((self.moves.len(), e));
    }
    pub fn end(&self) -> P {
        self.moves.last().map(|m| m.p()).unwrap_or_default()
    }

    /// Compute bounds, outline and timing. Call once after the moves are complete.
    pub fn finish(&mut self, m: &Machine) {
        let (mut burn, mut travel) = (BBox::EMPTY, BBox::EMPTY);
        let mut hull: Vec<P> = vec![];
        let mut prev = self.moves.first().map(|m| m.p()).unwrap_or_default();
        for mv in &self.moves {
            let q = mv.p();
            travel.add(q);
            if !mv.is_rapid() && mv.s > 0 {
                for v in [prev, q] {
                    burn.add(v);
                    hull.push(v);
                }
                if hull.len() > 50_000 {
                    hull = convex_hull(hull);
                }
            }
            prev = q;
        }
        self.hull = convex_hull(hull);
        self.burn = (!burn.is_empty()).then_some(burn);
        self.travel = (!travel.is_empty()).then_some(travel);
        self.time(m);
    }

    /// Trapezoidal motion with GRBL's junction rule, its 15-block look-ahead and the serial link speed.
    fn time(&mut self, m: &Machine) {
        const LOOKAHEAD: usize = 15;
        const JD: f64 = 0.01;
        let link = (m.baud as f64 / 10.0).max(100.0);
        self.ticks.clear();
        let mut total = 0.0;
        let (mut parts, mut ev, mut kind) = ([0.0; 2], 0, 1);
        let mut pos = self.moves.first().map(|m| m.p()).unwrap_or_default();
        let mut done = 0usize;
        // Chunks keep memory flat on multi-million-move photos; stopping at a chunk edge costs nothing noticeable.
        for chunk in self.moves.chunks(1 << 15) {
            let n = chunk.len();
            let (mut len, mut v2, mut acc, mut entry) = (vec![0.0f64; n], vec![0.0; n], vec![0.0; n], vec![0.0; n + 1]);
            let mut dist = vec![0.0; n + 1];
            let mut pu = p(0.0, 0.0);
            for (i, mv) in chunk.iter().enumerate() {
                let q = mv.p();
                let d = q - pos;
                let l = d.x.hypot(d.y);
                len[i] = l;
                dist[i + 1] = dist[i] + l;
                let u = if l > 0.0 { p(d.x / l, d.y / l) } else { pu };
                let lim = |v: &[f64; 2]| (v[0] / u.x.abs().max(1e-9)).min(v[1] / u.y.abs().max(1e-9));
                let vmax = lim(&m.max_feed);
                let v = if mv.is_rapid() { vmax } else { vmax.min(mv.feed as f64) } / 60.0;
                v2[i] = v * v;
                acc[i] = lim(&m.accel);
                if i > 0 {
                    let cos = -(pu.x * u.x + pu.y * u.y);
                    let j = if cos > 0.999999 {
                        0.0
                    } else if cos < -0.999999 {
                        f64::INFINITY
                    } else {
                        let s = (0.5 * (1.0 - cos)).sqrt();
                        acc[i].min(acc[i - 1]) * JD * s / (1.0 - s)
                    };
                    entry[i] = j.min(v2[i]).min(v2[i - 1]);
                }
                pu = u;
                pos = q;
            }
            for i in (0..n).rev() {
                let ahead = dist[(i + LOOKAHEAD).min(n)] - dist[i];
                entry[i] = entry[i].min(entry[i + 1] + 2.0 * acc[i] * len[i]).min(2.0 * acc[i] * ahead);
            }
            for i in 0..n {
                entry[i + 1] = entry[i + 1].min(entry[i] + 2.0 * acc[i] * len[i]);
                let (a, l) = (acc[i], len[i]);
                let (v0, v1) = (entry[i].sqrt(), entry[i + 1].sqrt());
                let peak2 = v2[i].min((2.0 * a * l + entry[i] + entry[i + 1]) / 2.0).max(1e-12);
                let peak = peak2.sqrt();
                let ramps = ((peak2 - entry[i]) + (peak2 - entry[i + 1])) / (2.0 * a);
                let t = (2.0 * peak - v0 - v1).max(0.0) / a + (l - ramps).max(0.0) / peak;
                let mut t = if l > 0.0 { t.max(11.0 / link) } else { 0.0 };
                while let Some((_, e)) = self.events.get(ev).filter(|e| e.0 <= done + i) {
                    match e {
                        Event::Step { kind: k, .. } => kind = if k.is_raster() { 0 } else { 1 },
                        // Heads move up and down slowly.
                        Event::Z(d) => t += d.abs() / 8.0,
                    }
                    ev += 1;
                }
                total += t;
                parts[kind] += t;
                if (done + i) % TICK == 0 {
                    self.ticks.push(total as f32);
                }
            }
            done += n;
        }
        (self.seconds, self.parts) = (total, parts);
    }

    pub fn time_at(&self, index: usize) -> f64 {
        if index >= self.moves.len() { self.seconds } else { self.ticks.get(index / TICK).copied().unwrap_or(0.0) as f64 }
    }
    pub fn index_at(&self, seconds: f64) -> usize {
        if seconds >= self.seconds {
            return self.moves.len();
        }
        (self.ticks.partition_point(|t| (*t as f64) < seconds) * TICK).min(self.moves.len())
    }

    /// Lines of G-code, generated lazily. `shift` moves the job on the bed; `from` resumes part-way.
    pub fn gcode<'a>(&'a self, m: &'a Machine, shift: P, from: usize) -> Gcode<'a> {
        Gcode { job: self, m, shift, i: from, resume: from > 0, ev: 0, stage: 0, last: None, feed: 0, s: -1, rapid: None, z0: None, z: 0.0, out: Default::default() }
    }
}

pub struct Gcode<'a> {
    job: &'a Job,
    m: &'a Machine,
    shift: P,
    pub i: usize,
    resume: bool,
    ev: usize,
    stage: u8,
    last: Option<(i64, i64)>,
    feed: u16,
    s: i64,
    rapid: Option<bool>,
    /// Height at the very start of the job, if known. Needed to continue a job that lowers the head between passes.
    pub z0: Option<f64>,
    z: f64,
    out: std::collections::VecDeque<String>,
}

fn coord(out: &mut String, axis: char, v: i64) {
    use std::fmt::Write;
    out.push(axis);
    if v < 0 {
        out.push('-');
    }
    let v = v.unsigned_abs();
    let _ = write!(out, "{}", v / 1000);
    let mut f = v % 1000;
    if f > 0 {
        let mut w = 3;
        while f % 10 == 0 {
            f /= 10;
            w -= 1;
        }
        let _ = write!(out, ".{f:0w$}");
    }
}

impl Gcode<'_> {
    fn apply_event(&mut self, e: &Event, replay: bool) {
        match e {
            Event::Step { name, dynamic, air, .. } => {
                let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == ' ').take(40).collect();
                self.out.push_back(format!("; {name}"));
                self.out.push_back("M5".into());
                self.out.push_back(if *air { "M8" } else { "M9" }.into());
                self.out.push_back(if *dynamic && self.m.dynamic_power { "M4S0" } else { "M3S0" }.into());
                self.s = 0;
            }
            Event::Z(d) => {
                self.z += d;
                if !replay {
                    // S0: without GRBL's laser mode the beam would otherwise stay on while the head moves.
                    self.s = 0;
                    let mut l = "S0G91G0".to_string();
                    coord(&mut l, 'Z', (d * 1000.0).round() as i64);
                    self.out.push_back(l);
                    self.out.push_back("G90".into());
                    self.rapid = None;
                }
            }
        }
    }

    fn line(&mut self, mv: &Move) {
        use std::fmt::Write;
        let q = self.m.to_machine(mv.p() + self.shift);
        let q = ((q.x * 1000.0).round() as i64, (q.y * 1000.0).round() as i64);
        let same = self.last == Some(q);
        if same && (mv.is_rapid() || mv.s == 0) {
            return;
        }
        let mut l = String::with_capacity(24);
        let rapid = mv.is_rapid();
        if self.rapid != Some(rapid) {
            l.push_str(if rapid { "G0" } else { "G1" });
            self.rapid = Some(rapid);
        }
        let last = self.last.unwrap_or((i64::MIN, i64::MIN));
        if last.0 != q.0 {
            coord(&mut l, 'X', q.0);
        }
        if last.1 != q.1 {
            coord(&mut l, 'Y', q.1);
        }
        // S0 on every travel: even with GRBL's laser mode switched off, nothing burns between shapes.
        let s = if rapid { 0 } else { (mv.power() * self.m.s_max).round() as i64 };
        if s != self.s {
            let _ = write!(l, "S{s}");
            self.s = s;
        }
        if !rapid && mv.feed != self.feed {
            let _ = write!(l, "F{}", mv.feed);
            self.feed = mv.feed;
        }
        self.last = Some(q);
        self.out.push_back(l);
    }
}

impl Iterator for Gcode<'_> {
    type Item = String;
    fn next(&mut self) -> Option<String> {
        loop {
            if let Some(l) = self.out.pop_front() {
                return Some(l);
            }
            match self.stage {
                0 => {
                    self.stage = 1;
                    self.out.extend(["G21", "G90", "M5"].map(String::from));
                    if self.resume {
                        // Re-create the state just before the interrupted move.
                        let job = self.job;
                        while self.ev < job.events.len() && job.events[self.ev].0 < self.i {
                            self.apply_event(&job.events[self.ev].1, true);
                            self.ev += 1;
                        }
                        if let (Some(z), true) = (self.z0, job.events.iter().any(|e| matches!(e.1, Event::Z(_)))) {
                            let mut l = "S0G0".to_string();
                            coord(&mut l, 'Z', ((z + self.z) * 1000.0).round() as i64);
                            self.out.push_back(l);
                            self.rapid = None;
                        }
                        let at = job.moves[self.i.min(job.moves.len()) - 1];
                        self.line(&Move { s: RAPID, ..at });
                    }
                }
                1 => {
                    let job = self.job;
                    while self.ev < job.events.len() && job.events[self.ev].0 <= self.i {
                        self.apply_event(&job.events[self.ev].1, false);
                        self.ev += 1;
                    }
                    match job.moves.get(self.i) {
                        Some(mv) => {
                            self.i += 1;
                            self.line(mv);
                        }
                        None => self.stage = 2,
                    }
                }
                2 => {
                    self.stage = 3;
                    // The dwell is answered only after every move before it has been carried out.
                    self.out.extend(["S0", "M5", "G4P0.1", "M9"].map(String::from));
                }
                _ => return None,
            }
        }
    }
}
