//! Focus, bed-map, material and alignment tests. Each produces a ready-to-burn Job.
use crate::cam::{follow, power, run_up};
use crate::doc::*;
use crate::geom::*;
use crate::job::*;
use crate::raster::Axis;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------- tiny single-line font

fn glyph(c: char) -> &'static str {
    match c.to_ascii_uppercase() {
        '0' | 'O' => "0006464000",
        '1' => "152620",
        '2' => "064643030040",
        '3' => "06464000 0343",
        '4' => "060343 4640",
        '5' | 'S' => "460603434000",
        '6' => "460600404303",
        '7' => "064610",
        '8' => "0006464000 0343",
        '9' => "430306464000",
        '.' => "2021",
        '-' => "1333",
        '+' => "0343 2125",
        '/' => "0046",
        '%' => "0046 05061605 30414030",
        'A' => "0004264440 0242",
        'B' => "00063645443303 3342413000",
        'C' => "46060040",
        'D' => "00062644422000",
        'E' => "46060040 0333",
        'F' => "460600 0333",
        'G' => "460600404323",
        'H' => "0006 4640 0343",
        'I' => "2026",
        'J' => "46400002",
        'K' => "0006 460340",
        'L' => "060040",
        'M' => "0006234640",
        'N' => "00064046",
        'P' => "0006464303",
        'Q' => "0006464000 2240",
        'R' => "000646430340",
        'T' => "0646 2620",
        'U' => "06004046",
        'V' => "062046",
        'W' => "0600234046",
        'X' => "0046 0640",
        'Y' => "062346 2320",
        'Z' => "06460040",
        _ => "",
    }
}

pub fn text_width(t: &str, h: f64) -> f64 {
    (t.chars().count() as f64 * 6.0 - 2.0).max(0.0) * h / 6.0
}

pub fn write(job: &mut Job, t: &str, at: P, h: f64, feed: f64, s: u16) {
    let k = h / 6.0;
    for (i, c) in t.chars().enumerate() {
        for stroke in glyph(c).split(' ').filter(|s| !s.is_empty()) {
            let d: Vec<f64> = stroke.bytes().map(|b| (b - b'0') as f64).collect();
            let pts = d.chunks(2).map(|q| p(at.x + (i as f64 * 6.0 + q[0]) * k, at.y + q[1] * k)).collect();
            follow(job, &Path::new(pts, false), feed, s, 0, 0.0, 0.0);
        }
    }
}

fn begin(job: &mut Job, name: &str, kind: OpKind, air: bool) {
    job.event(Event::Step { name: name.into(), kind, dynamic: true, air });
}

fn seg(job: &mut Job, a: P, b: P, feed: f64, s: u16) {
    follow(job, &Path::new(vec![a, b], false), feed, s, 0, 0.0, 0.0);
}

/// Power and speed for a crisp, thin mark. The user can override both.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub speed: f64,
    pub power: f64,
}

impl Mark {
    pub fn for_machine(m: &Machine) -> Mark {
        // Roughly the energy that marks plywood or card without cutting: 60 J per metre.
        let power = 25.0f64;
        Mark { speed: (m.watts * power / 100.0 / 0.06 * 60.0).clamp(400.0, 5000.0).round(), power }
    }
}

// ---------------------------------------------------------------- focus at one spot

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FocusTest {
    /// Height change between lines, mm.
    pub step: f64,
    pub count: usize,
    pub mark: Mark,
}

impl FocusTest {
    pub fn height(&self, i: usize) -> f64 {
        (i as f64 - (self.count - 1) as f64 / 2.0) * self.step
    }
    pub fn size(&self) -> (f64, f64) {
        (self.count as f64 * 8.0, 26.0)
    }
    fn line(&self, job: &mut Job, i: usize) {
        let x = i as f64 * 8.0 + 3.0;
        let s = power(self.mark.power);
        seg(job, p(x, 0.0), p(x, 20.0), self.mark.speed, s);
        let h = self.height(i);
        let t = if h.abs() < 1e-9 { "0".into() } else { format!("{h:+}") };
        write(job, &t, p(x - text_width(&t, 2.0) / 2.0, 22.0), 2.0, self.mark.speed, s);
    }
    /// All lines in one go; needs a motorised Z axis. Ends at the starting height.
    pub fn automatic(&self, m: &Machine) -> Job {
        let mut j = Job::default();
        begin(&mut j, "Focus test", OpKind::Score, false);
        let mut z = 0.0;
        for i in 0..self.count {
            j.event(Event::Z(self.height(i) - z));
            z = self.height(i);
            self.line(&mut j, i);
        }
        j.event(Event::Z(-z));
        // The return move needs a following move to hang on to.
        let e = j.end();
        j.push(e, 1000.0, RAPID);
        j.finish(m);
        j
    }
    /// One line, for machines focused by hand.
    pub fn single(&self, i: usize, m: &Machine) -> Job {
        let mut j = Job::default();
        begin(&mut j, "Focus test", OpKind::Score, false);
        self.line(&mut j, i);
        j.finish(m);
        j
    }
}

/// Five bars from weak to full power, to see whether the laser obeys.
pub struct PowerTest {
    pub mark: Mark,
}

impl PowerTest {
    pub const SIZE: (f64, f64) = (50.0, 20.0);
    pub fn job(&self, m: &Machine) -> Job {
        let mut j = Job::default();
        begin(&mut j, "Laser power", OpKind::Score, false);
        // At full power about twice the energy of a normal mark: dark, but not through.
        let feed = (m.watts * 500.0).clamp(400.0, m.max_feed[0].min(m.max_feed[1]).max(400.0));
        for i in 0..5 {
            let (x, pct) = (i as f64 * 10.0, (i + 1) as f64 * 20.0);
            for k in 0..12 {
                let y = 5.0 + k as f64 * 0.15;
                let (a, b) = if k % 2 == 0 { (x, x + 8.0) } else { (x + 8.0, x) };
                seg(&mut j, p(a, y), p(b, y), feed, power(pct));
            }
            write(&mut j, &format!("{pct:.0}"), p(x, 0.0), 2.5, self.mark.speed, power(self.mark.power));
        }
        j.finish(m);
        j
    }
}

/// Two lines of a known length with end marks, to compare with a ruler.
pub struct SizeTest {
    pub size: f64,
    mark: Mark,
}

impl SizeTest {
    pub fn new(m: &Machine) -> SizeTest {
        let room = m.bed_w.min(m.bed_h) - 12.0;
        SizeTest { size: ((room / 10.0).floor() * 10.0).clamp(10.0, 100.0), mark: Mark::for_machine(m) }
    }
    pub fn job(&self, m: &Machine) -> Job {
        let mut j = Job::default();
        begin(&mut j, "Exact size", OpKind::Score, false);
        let (l, s, f) = (self.size, power(self.mark.power), self.mark.speed);
        for (a, b) in [((3.0, 0.0), (3.0, 6.0)), ((3.0, 3.0), (3.0 + l, 3.0)), ((3.0 + l, 0.0), (3.0 + l, 6.0)), ((0.0, 3.0 + l), (6.0, 3.0 + l)), ((3.0, 3.0 + l), (3.0, 3.0)), ((0.0, 3.0), (3.0, 3.0))] {
            seg(&mut j, p(a.0, a.1), p(b.0, b.1), f, s);
        }
        j.finish(m);
        j
    }
}

/// A long line across a tilted board: the thinnest spot is where the focus is right.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RampTest {
    pub length: f64,
    /// How much higher the right end lies, mm.
    pub rise: f64,
    pub mark: Mark,
}

impl RampTest {
    pub fn job(&self, m: &Machine) -> Job {
        let mut j = Job::default();
        begin(&mut j, "Focus ramp", OpKind::Score, false);
        let s = power(self.mark.power);
        seg(&mut j, p(0.0, 0.0), p(self.length, 0.0), self.mark.speed, s);
        for i in (0..=10).rev() {
            let x = self.length * i as f64 / 10.0;
            seg(&mut j, p(x, 2.0), p(x, if i % 5 == 0 { 6.0 } else { 4.0 }), self.mark.speed, s);
            let t = i.to_string();
            write(&mut j, &t, p(x - text_width(&t, 2.5) / 2.0, 7.5), 2.5, self.mark.speed, s);
        }
        j.finish(m);
        j
    }
    /// Height of the board above its low end at mark 0..10.
    pub fn height(&self, mark: f64) -> f64 {
        self.rise * mark / 10.0
    }
}

// ---------------------------------------------------------------- focus map of the whole bed

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BedMap {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub nx: usize,
    pub ny: usize,
    /// Head heights to try, relative to now. One entry finds blurry spots; three or more measure their height.
    pub heights: Vec<f64>,
    pub mark: Mark,
}

const PASS_DX: f64 = 8.0;

impl BedMap {
    pub fn covering(m: &Machine, n: usize) -> BedMap {
        let edge = 12.0;
        BedMap {
            x: edge,
            y: edge,
            w: m.bed_w - 2.0 * edge,
            h: m.bed_h - 2.0 * edge,
            nx: n,
            ny: n,
            heights: vec![0.0],
            mark: Mark::for_machine(m),
        }
    }
    pub fn mark_size(&self) -> (f64, f64) {
        (6.0 + PASS_DX * (self.heights.len().max(1) - 1) as f64, 6.0)
    }
    /// Lower-left corner of one mark.
    pub fn at(&self, i: usize, j: usize, pass: usize) -> P {
        let (mw, mh) = self.mark_size();
        let f = |k: usize, n: usize| if n > 1 { k as f64 / (n - 1) as f64 } else { 0.5 };
        p(self.x + (self.w - mw) * f(i, self.nx) + pass as f64 * PASS_DX, self.y + (self.h - mh) * f(j, self.ny))
    }
    pub fn center(&self, i: usize, j: usize) -> P {
        let (mw, mh) = self.mark_size();
        self.at(i, j, 0) + p(mw / 2.0, mh / 2.0)
    }
    /// Crosses the user clicks in the photo: front-left, front-right, back-right, back-left.
    pub fn targets(&self) -> [P; 4] {
        BBox::new(p(self.x, self.y), p(self.x + self.w, self.y + self.h)).grow(5.0, 5.0).corners()
    }
    fn marks(&self, job: &mut Job, pass: usize) {
        let (f, s) = (self.mark.speed, power(self.mark.power));
        if pass == 0 {
            for t in self.targets() {
                seg(job, t - p(3.0, 0.0), t + p(3.0, 0.0), f, s);
                seg(job, t + p(0.0, 3.0), t - p(0.0, 3.0), f, s);
            }
        }
        for j in 0..self.ny {
            for i in 0..self.nx {
                let i = if j % 2 == 0 { i } else { self.nx - 1 - i };
                let o = self.at(i, j, pass);
                seg(job, o, o + p(0.0, 6.0), f, s);
                // Gaps of 0.4, 0.3, 0.2 and 0.15 mm: the blurrier the beam, the fewer survive.
                for (n, x) in [1.5, 1.9, 2.2, 2.4, 2.55].into_iter().enumerate() {
                    let (a, b) = (o + p(x, 6.0), o + p(x, 2.0));
                    if n % 2 == 0 { seg(job, a, b, f, s) } else { seg(job, b, a, f, s) }
                }
                seg(job, o + p(1.2, 0.0), o + p(5.2, 0.0), f, s);
            }
        }
    }
    pub fn pass(&self, pass: usize, m: &Machine) -> Job {
        let mut j = Job::default();
        begin(&mut j, "Focus map", OpKind::Score, false);
        self.marks(&mut j, pass);
        j.finish(m);
        j
    }
    /// All heights in one job (motorised Z).
    pub fn automatic(&self, m: &Machine) -> Job {
        let mut j = Job::default();
        begin(&mut j, "Focus map", OpKind::Score, false);
        let mut z = 0.0;
        for (k, h) in self.heights.iter().enumerate() {
            j.event(Event::Z(h - z));
            z = *h;
            self.marks(&mut j, k);
        }
        j.event(Event::Z(-z));
        let e = j.end();
        j.push(e, 1000.0, RAPID);
        j.finish(m);
        j
    }
}

/// What was found at one grid position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    /// 0 = perfectly sharp, 1 = clearly blurry.
    pub blur: Option<f64>,
    /// Height of the surface relative to where the laser is focused now, mm.
    pub height: Option<f64>,
}

/// Least-squares plane z = a·x + b·y + c.
pub fn fit_plane(pts: &[(f64, f64, f64)]) -> Option<[f64; 3]> {
    let n = pts.len() as f64;
    if pts.len() < 3 {
        return None;
    }
    let mean = |f: fn(&(f64, f64, f64)) -> f64| pts.iter().map(f).sum::<f64>() / n;
    let (mx, my, mz) = (mean(|q| q.0), mean(|q| q.1), mean(|q| q.2));
    let sum = |f: &dyn Fn(f64, f64, f64) -> f64| pts.iter().map(|q| f(q.0 - mx, q.1 - my, q.2 - mz)).sum::<f64>();
    let (xx, yy, xy) = (sum(&|x, _, _| x * x), sum(&|_, y, _| y * y), sum(&|x, y, _| x * y));
    let (xz, yz) = (sum(&|x, _, z| x * z), sum(&|_, y, z| y * z));
    let det = xx * yy - xy * xy;
    if det < 1e-6 {
        return None;
    }
    let (a, b) = ((xz * yy - yz * xy) / det, (yz * xx - xz * xy) / det);
    Some([a, b, mz - a * mx - b * my])
}

fn side(a: f64, b: f64) -> &'static str {
    match (a.abs() > 2.0 * b.abs(), b.abs() > 2.0 * a.abs(), a > 0.0, b > 0.0) {
        (true, _, true, _) => "right side",
        (true, _, false, _) => "left side",
        (_, true, _, true) => "back",
        (_, true, _, false) => "front",
        (_, _, true, true) => "back right corner",
        (_, _, true, false) => "front right corner",
        (_, _, false, true) => "back left corner",
        _ => "front left corner",
    }
}

/// Plain-language result: a headline and what to do about it.
pub fn diagnose(map: &BedMap, r: &[Reading]) -> Option<(String, String)> {
    let get = |f: &dyn Fn(&Reading) -> Option<f64>| -> Vec<(f64, f64, f64)> {
        (0..map.ny)
            .flat_map(|j| (0..map.nx).map(move |i| (i, j)))
            .filter_map(|(i, j)| f(r.get(j * map.nx + i)?).map(|v| (map.center(i, j).x, map.center(i, j).y, v)))
            .collect()
    };
    let (heights, blurs) = (get(&|q| q.height), get(&|q| q.blur));
    let by_height = heights.len() >= 4;
    let pts = if by_height { heights } else { blurs };
    if pts.len() < 4 {
        return None;
    }
    let range = |v: &mut dyn Iterator<Item = f64>| v.fold((f64::MAX, f64::MIN), |a, z| (a.0.min(z), a.1.max(z)));
    let (lo, hi) = range(&mut pts.iter().map(|q| q.2));
    let spread = hi - lo;
    if spread < if by_height { 0.3 } else { 0.25 } {
        let level = pts.iter().map(|q| q.2).sum::<f64>() / pts.len() as f64;
        return Some(if by_height && level.abs() > 0.3 {
            (
                "The bed is level, but the focus is off everywhere".into(),
                format!("{} the laser head by {:.1} mm and the whole area will be sharp.", if level > 0.0 { "Raise" } else { "Lower" }, level.abs()),
            )
        } else if !by_height && level > 0.6 {
            ("Blurry everywhere".into(), "Set the focus with the Focus finder first, then repeat this test.".into())
        } else {
            ("The focus is even across the whole area".into(), "Nothing to adjust. Happy burning!".into())
        });
    }
    let plane = fit_plane(&pts)?;
    let mean = pts.iter().map(|q| q.2).sum::<f64>() / pts.len() as f64;
    let total: f64 = pts.iter().map(|q| (q.2 - mean).powi(2)).sum();
    let rest: f64 = pts.iter().map(|q| (q.2 - plane[0] * q.0 - plane[1] * q.1 - plane[2]).powi(2)).sum();
    let explained = 1.0 - rest / total.max(1e-9);
    let (dx, dy) = (plane[0] * map.w, plane[1] * map.h);
    let mid = |edge: bool| {
        let v: Vec<f64> = pts
            .iter()
            .filter(|q| {
                let e = ((q.0 - map.x) / map.w - 0.5).abs().max(((q.1 - map.y) / map.h - 0.5).abs());
                (e > 0.35) == edge
            })
            .map(|q| q.2)
            .collect();
        v.iter().sum::<f64>() / v.len().max(1) as f64
    };
    let bow = mid(false) - mid(true);
    Some(if explained > 0.6 {
        let s = side(dx, dy);
        if by_height {
            let d = dx.abs().max(dy.abs()).max(if dx.abs().min(dy.abs()) * 2.0 > dx.abs().max(dy.abs()) { dx.abs() + dy.abs() } else { 0.0 });
            (
                format!("The bed is tilted: the {s} is about {d:.1} mm too high"),
                format!("Lower the {s} by {d:.1} mm, or put shims of that thickness under the opposite side. Then run the test again."),
            )
        } else {
            (
                format!("It gets blurrier towards the {s}"),
                format!("The bed or the rails are not parallel there. To learn whether the {s} is too high or too low, repeat the test with 3 heights."),
            )
        }
    } else if by_height && bow.abs() > spread * 0.4 {
        if bow > 0.0 {
            (format!("The middle bulges up by about {:.1} mm", bow.abs()), "The material is probably warped. Hold the edges and middle down with magnets or pins.".into())
        } else {
            (format!("The middle sags by about {:.1} mm", bow.abs()), "Support the middle of the material or press the edges flat.".into())
        }
    } else {
        let limit = if by_height { mean } else { lo };
        let bad = pts.iter().filter(|q| (q.2 - limit).abs() > spread * 0.5).count();
        (
            format!("{bad} separate spot{} out of focus", if bad == 1 { " is" } else { "s are" }),
            "The red spots do not form a slope, so look for warped material, crumbs or a bent bed slat right there.".into(),
        )
    })
}

// ---------------------------------------------------------------- material test

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialTest {
    pub kind: OpKind,
    pub speed: (f64, f64),
    pub power: (f64, f64),
    pub cols: usize,
    pub rows: usize,
    pub cell: f64,
    pub interval: f64,
}

impl MaterialTest {
    pub fn new(kind: OpKind, m: &Machine) -> Self {
        let k = m.watts / 10.0;
        match kind {
            OpKind::Cut => MaterialTest { kind, speed: ((100.0 * k).round(), (600.0 * k).round()), power: (60.0, 100.0), cols: 5, rows: 6, cell: 8.0, interval: 0.1 },
            _ => MaterialTest { kind, speed: (2000.0, m.max_feed[0].min(6000.0)), power: (10.0, 80.0), cols: 8, rows: 5, cell: 6.0, interval: 0.1 },
        }
    }
    pub fn power_at(&self, col: usize) -> f64 {
        lerp(self.power, col, self.cols).round()
    }
    pub fn speed_at(&self, row: usize) -> f64 {
        (lerp(self.speed, row, self.rows) / 10.0).round() * 10.0
    }
    pub fn cell_at(&self, col: usize, row: usize) -> P {
        p(14.0 + col as f64 * (self.cell + 3.0), 6.0 + row as f64 * (self.cell + 3.0))
    }
    pub fn job(&self, m: &Machine) -> Job {
        let mut j = Job::default();
        let mark = Mark::for_machine(m);
        begin(&mut j, "Labels", OpKind::Score, false);
        let s = power(mark.power);
        for c in 0..self.cols {
            let t = format!("{}", self.power_at(c));
            let o = self.cell_at(c, 0);
            write(&mut j, &t, p(o.x + (self.cell - text_width(&t, 2.5)) / 2.0, 1.0), 2.5, mark.speed, s);
        }
        for r in 0..self.rows {
            let t = format!("{}", self.speed_at(r));
            let o = self.cell_at(0, r);
            write(&mut j, &t, p(12.0 - text_width(&t, 2.2), o.y + self.cell / 2.0 - 1.1), 2.2, mark.speed, s);
        }
        begin(&mut j, "Samples", self.kind, self.kind == OpKind::Cut);
        // Fast and weak first: if the material flares up, it happens at the very end.
        for r in (0..self.rows).rev() {
            let f = self.speed_at(r).min(m.max_feed[0]);
            if self.kind.is_raster() {
                // One sweep covers the whole row of samples: far fewer turnarounds.
                let n = (self.cell / self.interval) as i64;
                let runs: Vec<_> = (0..self.cols)
                    .map(|c| (self.cell_at(c, r).x, power(self.power_at(c))))
                    .map(|(x, s)| crate::cam::Run { a: x, b: x + self.cell, s })
                    .collect();
                let y = self.cell_at(0, r).y;
                let rows = (0..n).map(|k| crate::cam::Row { v: y + (k as f64 + 0.5) * self.interval, runs: runs.clone() }).collect();
                let _ = crate::cam::sweep(&mut j, rows, Axis::H, f, m, false, &std::sync::atomic::AtomicBool::new(false));
            } else {
                for c in 0..self.cols {
                    let o = self.cell_at(c, r);
                    follow(&mut j, &Path::rect(o.x, o.y, self.cell, self.cell), f, power(self.power_at(c)), 0, 0.0, OVERCUT);
                }
            }
        }
        j.finish(m);
        j
    }
}

fn lerp(r: (f64, f64), i: usize, n: usize) -> f64 {
    if n < 2 { r.0 } else { r.0 + (r.1 - r.0) * i as f64 / (n - 1) as f64 }
}

// ---------------------------------------------------------------- left/right sweep alignment

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlignTest {
    pub speeds: Vec<f64>,
    pub range: f64,
    pub power: f64,
}

impl AlignTest {
    pub const N: usize = 13;
    pub fn new(m: &Machine) -> Self {
        let top = m.max_feed[0].min(12000.0);
        AlignTest { speeds: [0.25, 0.5, 0.75, 1.0].iter().map(|k| (top * k / 100.0).round() * 100.0).collect(), range: 0.3, power: 50.0 }
    }
    pub fn offset(&self, i: usize) -> f64 {
        let half = (Self::N / 2) as f64;
        ((i as f64 - half) / half * self.range * 1000.0).round() / 1000.0
    }
    pub fn at(&self, i: usize, row: usize) -> P {
        p(i as f64 * 6.0 + 3.0, row as f64 * 11.0 + 5.0)
    }
    /// Upper halves are burnt left to right, lower halves right to left with a trial shift.
    pub fn job(&self, m: &Machine) -> Job {
        let mut j = Job::default();
        begin(&mut j, "Alignment test", OpKind::Engrave, false);
        for (r, f) in self.speeds.iter().enumerate() {
            let f = f.min(m.max_feed[0]);
            // Same darkness at every speed.
            let s = power(self.power * f / self.speeds.iter().copied().fold(1.0, f64::max));
            let over = run_up(f, m.accel[0]);
            for k in 0..40 {
                let back = k < 20;
                let y = self.at(0, r).y + k as f64 * 0.15;
                let mut order: Vec<usize> = (0..Self::N).collect();
                if back {
                    order.reverse();
                }
                let sign = if back { -1.0 } else { 1.0 };
                for (n, i) in order.iter().enumerate() {
                    let c = self.at(*i, r).x + if back { self.offset(*i) } else { 0.0 };
                    let (a, b) = (c - 0.4 * sign, c + 0.4 * sign);
                    if n == 0 {
                        j.push(p(a - over * sign, y), f, RAPID);
                    }
                    j.push(p(a, y), f, 0);
                    j.push(p(b, y), f, s);
                    if n + 1 == Self::N {
                        j.push(p(b + over * sign, y), f, 0);
                    }
                }
            }
        }
        begin(&mut j, "Labels", OpKind::Score, false);
        let mk = Mark::for_machine(m);
        for i in (0..Self::N).step_by(2) {
            let t = format!("{}", (self.offset(i) * 100.0).round());
            write(&mut j, &t, p(self.at(i, 0).x - text_width(&t, 2.0) / 2.0, 0.0), 2.0, mk.speed, power(mk.power));
        }
        j.finish(m);
        j
    }
}

// ---------------------------------------------------------------- reading a photo of the burnt map

/// Perspective transform taking four bed points to four photo points.
#[derive(Clone, Copy, Debug)]
pub struct Homography([f64; 9]);

impl Homography {
    pub fn new(from: [P; 4], to: [P; 4]) -> Option<Homography> {
        let mut a = [[0.0f64; 9]; 8];
        for i in 0..4 {
            let (s, d) = (from[i], to[i]);
            a[2 * i] = [s.x, s.y, 1.0, 0.0, 0.0, 0.0, -d.x * s.x, -d.x * s.y, d.x];
            a[2 * i + 1] = [0.0, 0.0, 0.0, s.x, s.y, 1.0, -d.y * s.x, -d.y * s.y, d.y];
        }
        for c in 0..8 {
            let best = (c..8).max_by(|x, y| a[*x][c].abs().total_cmp(&a[*y][c].abs()))?;
            a.swap(c, best);
            if a[c][c].abs() < 1e-10 {
                return None;
            }
            for r in 0..8 {
                if r != c {
                    let k = a[r][c] / a[c][c];
                    for q in c..9 {
                        a[r][q] -= k * a[c][q];
                    }
                }
            }
        }
        let mut h = [1.0; 9];
        for i in 0..8 {
            h[i] = a[i][8] / a[i][i];
        }
        Some(Homography(h))
    }
    pub fn apply(&self, q: P) -> P {
        let h = &self.0;
        let w = h[6] * q.x + h[7] * q.y + h[8];
        p((h[0] * q.x + h[1] * q.y + h[2]) / w, (h[3] * q.x + h[4] * q.y + h[5]) / w)
    }
}

fn sample(pic: &Picture, q: P) -> Option<f64> {
    let (x, y) = (q.x - 0.5, q.y - 0.5);
    if !(x >= 0.0 && y >= 0.0 && x < pic.w as f64 - 1.0 && y < pic.h as f64 - 1.0) {
        return None;
    }
    let (i, j) = (x as usize, y as usize);
    let (fx, fy) = (x - i as f64, y - j as f64);
    let g = |i: usize, j: usize| pic.luma[j * pic.w + i] as f64;
    Some((g(i, j) * (1.0 - fx) + g(i + 1, j) * fx) * (1.0 - fy) + (g(i, j + 1) * (1.0 - fx) + g(i + 1, j + 1) * fx) * fy)
}

/// Apparent width (mm) of an isolated burnt line from `a` to `b`, tolerant of slightly wrong corner clicks.
fn line_width(pic: &Picture, h: &Homography, a: P, b: P) -> Option<f64> {
    const N: usize = 121;
    const REACH: f64 = 1.1;
    let l = a.dist(b);
    let (u, n) = (p((b.x - a.x) / l, (b.y - a.y) / l), p(-(b.y - a.y) / l, (b.x - a.x) / l));
    let mut sum = [0.0f64; N];
    let mut used = 0;
    for piece in 0..8 {
        let mut prof = [0.0f64; N];
        for (i, v) in prof.iter_mut().enumerate() {
            let t = (i as f64 / (N - 1) as f64 - 0.5) * 2.0 * REACH;
            for s in 0..6 {
                let d = 0.12 * l + 0.76 * l * (piece as f64 + s as f64 / 6.0) / 8.0;
                *v += sample(pic, h.apply(a + p(u.x * d + n.x * t, u.y * d + n.y * t)))? / 6.0;
            }
        }
        let mut sorted = prof;
        sorted.sort_by(f64::total_cmp);
        let bg = sorted[N * 3 / 4];
        let dark = prof.map(|v| (bg - v).max(0.0));
        let peak = dark.iter().copied().fold(0.0, f64::max);
        if peak < 10.0 {
            continue;
        }
        // Centre on the line so that a small misalignment does not smear the average.
        let core = |i: usize| if dark[i] > peak * 0.4 { dark[i] } else { 0.0 };
        let mass: f64 = (0..N).map(core).sum();
        let c = (0..N).map(|i| core(i) * i as f64).sum::<f64>() / mass;
        let d = c.round() as i64 - (N / 2) as i64;
        for (i, v) in sum.iter_mut().enumerate() {
            let k = i as i64 + d;
            if (0..N as i64).contains(&k) {
                *v += dark[k as usize];
            }
        }
        used += 1;
    }
    if used < 4 {
        return None;
    }
    let peak = sum.iter().copied().fold(0.0, f64::max);
    let area: f64 = sum.iter().filter(|v| **v > peak * 0.12).sum();
    Some(area / peak * 2.0 * REACH / (N - 1) as f64)
}

/// Judge every mark in a photo. `corners` are the clicked crosses in the order of `BedMap::targets`.
pub fn read_photo(map: &BedMap, pic: &Picture, corners: [P; 4]) -> Result<Vec<Reading>, String> {
    let h = Homography::new(map.targets(), corners).ok_or("The four corner points do not form a rectangle. Please set them again.")?;
    let k = map.heights.len();
    let mut widths: Vec<Vec<Option<f64>>> = vec![];
    for j in 0..map.ny {
        for i in 0..map.nx {
            widths.push(
                (0..k)
                    .map(|q| {
                        let o = map.at(i, j, q);
                        let v = line_width(pic, &h, o, o + p(0.0, 6.0));
                        let w = line_width(pic, &h, o + p(1.2, 0.0), o + p(5.2, 0.0));
                        match (v, w) {
                            (Some(a), Some(b)) => Some((a + b) / 2.0),
                            (a, b) => a.or(b),
                        }
                    })
                    .collect(),
            );
        }
    }
    let mut all: Vec<f64> = widths.iter().flatten().flatten().copied().collect();
    if all.len() < widths.len() * k / 3 || all.is_empty() {
        return Err("Most marks could not be found in this photo. Use even light, hold the phone straight above, and check the corner points.".into());
    }
    all.sort_by(f64::total_cmp);
    let best = all[all.len() / 10].max(0.02);
    Ok(widths
        .iter()
        .map(|w| {
            let now = (0..k).min_by(|a, b| map.heights[*a].abs().total_cmp(&map.heights[*b].abs())).and_then(|i| w[i]);
            Reading { blur: now.map(|v| ((v / best - 1.15) / 0.85).clamp(0.0, 1.0)), height: if k >= 3 { best_height(&map.heights, w) } else { None } }
        })
        .collect())
}

/// Lowest point of a parabola through the widths, limited to the tested range.
pub fn best_height(h: &[f64], w: &[Option<f64>]) -> Option<f64> {
    let v: Vec<(f64, f64)> = h.iter().zip(w).filter_map(|(h, w)| w.map(|w| (*h, w * w))).collect();
    let (i, _) = v.iter().enumerate().min_by(|a, b| a.1.1.total_cmp(&b.1.1))?;
    if v.len() < 3 || i == 0 || i + 1 == v.len() {
        return Some(v[i].0);
    }
    let ((x0, y0), (x1, y1), (x2, y2)) = (v[i - 1], v[i], v[i + 1]);
    let den = (x0 - x1) * (x0 - x2) * (x1 - x2);
    let a = (x2 * (y1 - y0) + x1 * (y0 - y2) + x0 * (y2 - y1)) / den;
    let b = (x2 * x2 * (y0 - y1) + x1 * x1 * (y2 - y0) + x0 * x0 * (y1 - y2)) / den;
    Some(if a > 1e-12 { (-b / (2.0 * a)).clamp(x0.min(x2), x0.max(x2)) } else { x1 })
}
