//! Grey pictures with soft gradients. The parts of a line drawing become rounded shapes, lit from the upper left; and a few
//! landscapes are painted from scratch. The result is an ordinary picture, burnt like a photo.
use super::draw::*;
use super::figures::at_polar;
use kerfly::geom::*;
use std::f64::consts::PI;

/// Longest side in pixels
pub const SIDE: usize = 560;
/// Painted twice as large, for smooth edges
const BIG: usize = SIDE * 2;
const MARGIN: f64 = 6.0;

pub struct Gray {
    pub w: usize,
    pub h: usize,
    pub luma: Vec<u8>,
}

struct Canvas {
    w: usize,
    h: usize,
    /// 0 black, 1 white
    v: Vec<f32>,
    /// Is there something already?
    on: Vec<f32>,
}

/// Part of the canvas
#[derive(Clone, Copy)]
struct Area {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

fn area(b: &BBox, grow: f64, w: usize, h: usize) -> Area {
    let x = (b.min.x - grow).floor().clamp(0.0, w as f64 - 1.0) as usize;
    let y = (b.min.y - grow).floor().clamp(0.0, h as f64 - 1.0) as usize;
    let x1 = (b.max.x + grow).ceil().clamp(1.0, w as f64) as usize;
    let y1 = (b.max.y + grow).ceil().clamp(1.0, h as f64) as usize;
    Area { x, y, w: x1.saturating_sub(x).max(1), h: y1.saturating_sub(y).max(1) }
}

/// Which pixels of the area lie in the outline
fn fill(v: &[P], a: Area) -> Vec<bool> {
    let mut out = vec![false; a.w * a.h];
    let mut xs: Vec<(f64, i32)> = vec![];
    for r in 0..a.h {
        let y = (a.y + r) as f64 + 0.5;
        xs.clear();
        for i in 0..v.len() {
            let (p0, p1) = (v[i], v[(i + 1) % v.len()]);
            if (p0.y <= y) != (p1.y <= y) {
                xs.push((p0.x + (y - p0.y) / (p1.y - p0.y) * (p1.x - p0.x), if p1.y > p0.y { 1 } else { -1 }));
            }
        }
        xs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut turn = 0;
        for k in 0..xs.len().saturating_sub(1) {
            turn += xs[k].1;
            if turn != 0 {
                let from = (xs[k].0 - 0.5 - a.x as f64).ceil().max(0.0) as usize;
                let to = (xs[k + 1].0 - 0.5 - a.x as f64).ceil().max(0.0) as usize;
                for q in &mut out[r * a.w + from.min(a.w)..r * a.w + to.min(a.w)] {
                    *q = true;
                }
            }
        }
    }
    out
}

/// Three box filters are nearly a Gaussian.
fn blur(v: &mut Vec<f32>, w: usize, h: usize, r: usize) {
    if r == 0 {
        return;
    }
    let mut t = vec![0.0f32; v.len()];
    for _ in 0..3 {
        for (n, m, step, line) in [(w, h, 1, w), (h, w, w, 1)] {
            for j in 0..m {
                let at = |i: usize| j * line + i * step;
                let mut sum = 0.0;
                for i in 0..n + r {
                    if i < n {
                        sum += v[at(i)];
                    }
                    if i > 2 * r {
                        sum -= v[at(i - 2 * r - 1)];
                    }
                    if i >= r {
                        t[at(i - r)] = sum / (2 * r + 1) as f32;
                    }
                }
            }
            std::mem::swap(v, &mut t);
        }
    }
}

/// A smooth hill over the mask: zero at its edge, nearly flat further than `reach` pixels inside.
struct Hill {
    n: (usize, usize),
    cell: f64,
    u: Vec<f64>,
}
impl Hill {
    fn new(m: &[bool], a: Area, reach: f64) -> Hill {
        let cell = (a.w.max(a.h) as f64 / 110.0).max(1.0);
        let n = ((a.w as f64 / cell) as usize + 3, (a.h as f64 / cell) as usize + 3);
        let inside: Vec<bool> = (0..n.0 * n.1).map(|i| ((i % n.0) as f64 - 1.0, (i / n.0) as f64 - 1.0)).map(|(x, y)| {
            let (x, y) = ((x + 0.5) * cell, (y + 0.5) * cell);
            x >= 0.0 && y >= 0.0 && (x as usize) < a.w && (y as usize) < a.h && m[y as usize * a.w + x as usize]
        }).collect();
        let mut u = vec![0.0f64; inside.len()];
        let c2 = cell * cell;
        let d = 4.0 + c2 / (reach * reach);
        for _ in 0..90 {
            for odd in 0..2 {
                for y in 1..n.1 - 1 {
                    for x in (1 + (y + odd) % 2..n.0 - 1).step_by(2) {
                        let i = y * n.0 + x;
                        if inside[i] {
                            let v = (u[i - 1] + u[i + 1] + u[i - n.0] + u[i + n.0] + c2) / d;
                            u[i] += 1.8 * (v - u[i]);
                        }
                    }
                }
            }
        }
        Hill { n, cell, u }
    }
    fn at(&self, x: f64, y: f64) -> f64 {
        let (x, y) = ((x / self.cell + 0.5).clamp(0.0, self.n.0 as f64 - 1.001), (y / self.cell + 0.5).clamp(0.0, self.n.1 as f64 - 1.001));
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = (x - i as f64, y - j as f64);
        let g = |i: usize, j: usize| self.u[j * self.n.0 + i];
        (g(i, j) * (1.0 - fx) + g(i + 1, j) * fx) * (1.0 - fy) + (g(i, j + 1) * (1.0 - fx) + g(i + 1, j + 1) * fx) * fy
    }
    /// Direction the surface faces: x, y (up), towards the viewer
    fn normal(&self, x: f64, y: f64) -> (f64, f64, f64) {
        let e = self.cell;
        let (dx, dy) = ((self.at(x + e, y) - self.at(x - e, y)) / (2.0 * e), (self.at(x, y + e) - self.at(x, y - e)) / (2.0 * e));
        // The square root turns the hill into a round one.
        let h = (3.0 * self.at(x, y)).sqrt().max(0.8);
        let (nx, ny) = (-dx * 1.5 / h, dy * 1.5 / h);
        let l = (nx * nx + ny * ny + 1.0).sqrt();
        (nx / l, ny / l, 1.0 / l)
    }
}

/// How light the material is
fn tone(l: Look) -> f64 {
    match l {
        Look::Dark | Look::Seeds => 0.42,
        Look::Leaf | Look::Palm(_) | Look::Lobed(_) => 0.72,
        Look::Stem => 0.62,
        Look::Barbs | Look::Cap => 0.7,
        Look::Shaded | Look::Shaded2 | Look::Shaded3 | Look::Cross | Look::Upright | Look::Ribs => 0.82,
        Look::Round | Look::Grain | Look::Bell => 0.88,
        _ => 0.98,
    }
}

impl Canvas {
    fn new(w: usize, h: usize) -> Canvas {
        Canvas { w, h, v: vec![1.0; w * h], on: vec![0.0; w * h] }
    }
    /// Darkens what is already there, below and to the right of a new part.
    fn shadow(&mut self, m: &[bool], a: Area, px: f64) {
        let r = (px * 0.6).max(1.0) as usize;
        let (dx, dy) = ((px * 0.55) as usize, (px * 0.7) as usize);
        let pad = 3 * r + 2;
        let b = Area { x: a.x.saturating_sub(pad), y: a.y.saturating_sub(pad), w: 0, h: 0 };
        let b = Area { w: (a.x + a.w + pad + dx).min(self.w) - b.x, h: (a.y + a.h + pad + dy).min(self.h) - b.y, ..b };
        let mut s = vec![0.0f32; b.w * b.h];
        for y in 0..a.h {
            for x in 0..a.w {
                let (i, j) = (x + a.x + dx - b.x, y + a.y + dy - b.y);
                if m[y * a.w + x] && i < b.w && j < b.h {
                    s[j * b.w + i] = 1.0;
                }
            }
        }
        blur(&mut s, b.w, b.h, r);
        for y in 0..b.h {
            for x in 0..b.w {
                let i = (y + b.y) * self.w + x + b.x;
                self.v[i] *= 1.0 - 0.55 * s[y * b.w + x] * self.on[i];
            }
        }
    }
    fn part(&mut self, o: &Obj, px: f64) {
        let b = BBox::of(o.out.iter().copied());
        let a = area(&b, 2.0, self.w, self.h);
        let m = fill(&o.out, a);
        self.shadow(&m, a, px);
        let hill = Hill::new(&m, a, 5.5 * px);
        let (c, half) = (b.center(), (b.w() + b.h()) / 2.0);
        let base = tone(o.look);
        for y in 0..a.h {
            for x in 0..a.w {
                if !m[y * a.w + x] {
                    continue;
                }
                let n = hill.normal(x as f64 + 0.5, y as f64 + 0.5);
                let lit = (n.0 * -0.48 + n.1 * 0.55 + n.2 * 0.68).max(0.0);
                let shine = lit.powi(22) * 0.16;
                // Large flat parts get a gradient, too: darker towards the lower right.
                let t = ((a.x + x) as f64 - c.x + (a.y + y) as f64 - c.y) / half.max(1.0);
                let v = base * (0.16 + 0.98 * lit) * (0.72 + 0.28 * n.2) * (1.0 - 0.2 * t.clamp(-0.6, 1.0)) + shine;
                let i = (a.y + y) * self.w + a.x + x;
                self.v[i] = v.clamp(0.04, 0.96) as f32;
                self.on[i] = 1.0;
            }
        }
        // Veins, seeds and weaves; plain hatching is not needed, as there are real shades.
        let lines = details(o);
        let keep = match o.look {
            Look::Leaf | Look::Petal => 1,
            Look::Lobed(k) | Look::Palm(k) => 1 + k as usize,
            Look::Barbs | Look::Vein | Look::Seeds | Look::Cross | Look::Ribs | Look::Grain | Look::Bell | Look::Upright => usize::MAX,
            _ => 0,
        };
        for q in lines.iter().take(keep) {
            // Many lines close together have to stay fine, or they become one dark spot.
            let (r, dark) = if keep == usize::MAX && lines.len() > 6 { (0.1, 0.4) } else { (0.3, 0.45) };
            self.stroke(&q.pts, q.closed, r * px, dark);
        }
    }
    /// A soft line, `r` wide to each side. `dark` 1: black.
    fn stroke(&mut self, v: &[P], closed: bool, r: f64, dark: f64) {
        let b = BBox::of(v.iter().copied());
        let a = area(&b, r + 2.0, self.w, self.h);
        let mut s = vec![0.0f32; a.w * a.h];
        for i in 0..v.len() - if closed { 0 } else { 1 } {
            let (p0, p1) = (v[i], v[(i + 1) % v.len()]);
            let c = area(&BBox::of([p0, p1]), r + 1.5, self.w, self.h);
            for y in c.y..c.y + c.h {
                for x in c.x..c.x + c.w {
                    let d = seg_dist(p(x as f64 + 0.5, y as f64 + 0.5), p0, p1);
                    let q = (((r + 0.7 - d) / (0.45 * r + 0.7)).clamp(0.0, 1.0) * dark) as f32;
                    let i = (y - a.y) * a.w + x - a.x;
                    s[i] = s[i].max(q);
                }
            }
        }
        for y in 0..a.h {
            for x in 0..a.w {
                let q = s[y * a.w + x];
                if q > 0.0 {
                    let i = (a.y + y) * self.w + a.x + x;
                    self.v[i] *= 1.0 - q;
                }
            }
        }
    }
    fn done(self) -> Gray {
        let (w, h) = (self.w / 2, self.h / 2);
        let luma = (0..w * h).map(|i| (i % w * 2, i / w * 2)).map(|(x, y)| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(a, b)| self.v[(y + b) * self.w + x + a]).sum::<f32>() / 4.0).map(|v| (v * 255.0).round() as u8).collect();
        Gray { w, h, luma }
    }
}

/// A line drawing as a grey picture
pub fn relief(spec: &Spec) -> Gray {
    let (mut objs, (w, h)) = fitted(spec);
    let k = (BIG as f64 - 2.0 * MARGIN) / w.max(h);
    let size = |v: f64| ((v * k + 2.0 * MARGIN) / 2.0).ceil() as usize * 2;
    let mut c = Canvas::new(size(w), size(h));
    let top = c.h as f64 - MARGIN;
    for q in objs.iter_mut().flat_map(|o| o.out.iter_mut().chain(&mut o.spine)) {
        *q = p(q.x * k + MARGIN, top - q.y * k);
    }
    for o in objs.iter().rev() {
        if o.out.is_empty() {
            c.stroke(&o.spine, false, 0.42 * k, 0.72);
        } else {
            c.part(o, k);
        }
    }
    c.done()
}

// ---------------------------------------------------------------- landscapes

pub const SCENES: &[&str] = &["Mountain sunrise", "Misty pine forest", "Moon over a lake", "Desert dunes", "Sunset at sea", "Northern lights", "Snowy hills", "Planet and stars"];

fn noise(x: f64, seed: f64) -> f64 {
    let r = |i: f64| ((i * 127.1 + seed * 311.7).sin() * 43758.547).fract().abs();
    let (i, f) = (x.floor(), x - x.floor());
    let f = f * f * (3.0 - 2.0 * f);
    r(i) * (1.0 - f) + r(i + 1.0) * f
}
fn rough(x: f64, seed: f64, fine: usize) -> f64 {
    (0..fine).map(|k| 2f64.powi(k as i32)).map(|k| noise(x * k, seed + k) / k).sum::<f64>() / 2.0
}
fn noise2(x: f64, y: f64, seed: f64) -> f64 {
    let (j, f) = (y.floor(), y - y.floor());
    let f = f * f * (3.0 - 2.0 * f);
    noise(x, seed + j * 17.3) * (1.0 - f) + noise(x, seed + (j + 1.0) * 17.3) * f
}
fn cloud(x: f64, y: f64, seed: f64) -> f64 {
    (0..5).map(|k| 2f64.powi(k)).map(|k| noise2(x * k, y * k, seed + k) / k).sum::<f64>() / 1.94
}
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// `round`: in a circle instead of a rectangle
pub fn scene(n: usize, round: bool) -> Gray {
    let (w, h) = (BIG, if round { BIG } else { BIG * 5 / 8 / 2 * 2 });
    let mut c = Canvas::new(w, h);
    let wide = w as f64 / h as f64;
    let mut dice = Dice(n as u64 * 977 + 5);
    let stars: Vec<(f64, f64, f64)> = (0..90).map(|_| (dice.next() * wide, dice.next() * 0.75, 0.0012 + 0.0032 * dice.next().powi(3))).collect();
    // Heights of a ridge: from the top 0 to the bottom 1
    let ridge = |x: f64, base: f64, high: f64, rate: f64, seed: f64, fine: usize| base - high * (rough(x * rate, seed, fine) - 0.3);
    let peak = |x: f64, base: f64, high: f64, rate: f64, seed: f64| base - high * (1.0 - (2.0 * rough(x * rate, seed, 6) - 1.0).abs() * 1.6).max(-0.3);
    let glow = |x: f64, y: f64, cx: f64, cy: f64, r: f64| {
        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
        (d, (-(d / r).powi(2)).exp())
    };
    // Columns first: what depends on x only
    let cols: Vec<Vec<f64>> = (0..w).map(|i| i as f64 / h as f64).map(|x| match n {
        0 => vec![peak(x, 0.62, 0.3, 1.1, 3.0), peak(x, 0.76, 0.24, 1.5, 11.0), ridge(x, 0.9, 0.2, 2.0, 7.0, 6)],
        1 => (0..5).map(|k| 0.42 + 0.14 * k as f64).enumerate().map(|(k, b)| {
            let cell = 0.035 + 0.016 * k as f64;
            let ground = ridge(x, b + 0.08, 0.12, 1.6, k as f64 * 5.0, 3);
            // Firs: jagged triangles of different heights
            let i = (x / cell).floor();
            (-1..=1).map(|d| i + d as f64).map(|i| {
                let r = noise(i * 1.7, 40.0 + k as f64);
                let (cx, tall) = ((i + 0.3 + 0.4 * r) * cell, cell * (2.6 + 2.0 * noise(i * 2.3, 80.0 + k as f64)));
                let d = (x - cx).abs() / (cell * 0.62);
                let steps = (d * 6.0).fract() * 0.13;
                ground - tall * (1.0 - d - steps).max(0.0)
            }).fold(ground, f64::min)
        }).collect(),
        2 => vec![peak(x, 0.55, 0.18, 1.6, 21.0), ridge(x, 0.6, 0.08, 4.0, 5.0, 6)],
        3 => (0..4).map(|k| k as f64).map(|k| 0.5 + 0.13 * k + 0.05 * (x * (3.4 - 0.5 * k) + k * 2.1).sin() + 0.03 * (x * 6.1 + k).sin()).collect(),
        5 => vec![peak(x, 0.86, 0.14, 1.7, 9.0), ridge(x, 0.97, 0.12, 3.0, 2.0, 5)],
        6 => (0..4).map(|k| k as f64).map(|k| 0.5 + 0.14 * k + 0.055 * (x * (2.6 + 0.4 * k) + 1.7 * k).sin()).collect(),
        _ => vec![],
    }).collect();
    for j in 0..h {
        let y = j as f64 / h as f64;
        for i in 0..w {
            let x = i as f64 / h as f64;
            let l = &cols[i];
            // The last layer that begins above this place
            let layer = l.iter().rposition(|t| y > *t);
            let star = || stars.iter().any(|s| (x - s.0).powi(2) + (y - s.1).powi(2) < s.2 * s.2);
            let v = match n {
                0 => {
                    let (d, g) = glow(x, y, wide * 0.55, 0.44, 0.34);
                    match layer {
                        None if d < 0.085 => 1.0,
                        None => mix(0.5, 0.86, y / 0.6) + 0.35 * g,
                        Some(k) => { let t = (y - l[k]) / 0.3; mix([0.5, 0.34, 0.1][k], [0.82, 0.62, 0.2][k], t) + 0.12 * (cloud(x * 9.0, y * 5.0, k as f64) - 0.5) }
                    }
                }
                1 => layer.map_or(mix(0.9, 0.98, y), |k| mix([0.76, 0.6, 0.42, 0.25, 0.08][k], [0.95, 0.88, 0.78, 0.6, 0.12][k], (y - l[k]) / 0.24)),
                2 | 4 => {
                    let (cx, cy, r) = if n == 2 { (wide * 0.6, 0.24, 0.1) } else { (wide * 0.5, 0.5, 0.17) };
                    let shore = 0.6;
                    let (d, g) = glow(x, y, cx, cy, if n == 2 { 0.3 } else { 0.5 });
                    if y < shore || (n == 2 && layer == Some(1) && y < shore + 0.012) {
                        match layer {
                            Some(k) => mix([0.3, 0.1][k], [0.5, 0.12][k], (y - l[k]) / 0.1),
                            None if d < r => if n == 2 { 0.86 + 0.14 * cloud(x * 14.0, y * 14.0, 3.0) } else { 1.0 },
                            None if n == 2 && star() => 0.95,
                            None => if n == 2 { mix(0.08, 0.38, y / 0.6) + 0.45 * g } else { mix(0.35, 0.72, y / 0.6) + 0.4 * g - 0.22 * (cloud(x * 2.0, y * 12.0, 8.0) - 0.45).max(0.0) * 3.0 },
                        }
                    } else {
                        // Water: ripples that get longer towards the viewer, and a path of light
                        let t = (y - shore) / (1.0 - shore);
                        let wave = (noise2(x * mix(30.0, 7.0, t), y * mix(190.0, 60.0, t), 4.0) - 0.5) * 2.0;
                        let path = (-((x - cx) / (0.05 + 0.2 * t)).powi(2)).exp();
                        mix(if n == 2 { 0.3 } else { 0.55 }, if n == 2 { 0.08 } else { 0.18 }, t) + 0.1 * wave + path * (0.4 + 0.45 * wave)
                    }
                }
                3 => {
                    let (d, g) = glow(x, y, wide * 0.7, 0.2, 0.35);
                    match layer {
                        None if d < 0.07 => 1.0,
                        None => mix(0.62, 0.95, y / 0.5) + 0.25 * g,
                        Some(k) => {
                            // One side of the crest lies in the shade.
                            let e = (y - l[k]) / 0.2;
                            let s = (x * (3.4 - 0.5 * k as f64) + k as f64 * 2.1 + 0.6 + e * 0.9).cos();
                            let ripple = 0.05 * ((y * 90.0 + 5.0 * (x * 5.0).sin() + 3.0 * noise(x * 9.0, 2.0)) * 2.0).sin() * e.min(1.0);
                            mix(0.42 - 0.07 * k as f64, 0.92 - 0.1 * k as f64, 0.5 + 0.9 * s * (1.0 - 0.5 * e)) + ripple
                        }
                    }
                }
                5 => match layer {
                    Some(k) => mix([0.22, 0.04][k], [0.32, 0.05][k], (y - l[k]) / 0.12),
                    None => {
                        let mut v = mix(0.05, 0.2, y);
                        for (b, s, a) in [(0.44, 1.0, 0.75), (0.32, 6.0, 0.5), (0.56, 11.0, 0.4)] {
                            let e = b + 0.1 * (x * 3.1 + s).sin() + 0.05 * (x * 7.3 + s * 2.0).sin();
                            let up = e - y;
                            let ray = 0.55 + 0.45 * noise(x * 42.0 + 3.0 * noise(x * 5.0, s), s);
                            v += a * ray * if up < 0.0 { (up / 0.018).exp() } else { (-up / 0.2).exp() };
                        }
                        if star() { v.max(0.9) } else { v }
                    }
                },
                6 => {
                    let (d, g) = glow(x, y, wide * 0.3, 0.2, 0.3);
                    match layer {
                        None if d < 0.06 => 1.0,
                        None => mix(0.45, 0.85, y / 0.55) + 0.25 * g,
                        Some(k) => mix(0.98, [0.72, 0.66, 0.6, 0.55][k], (y - l[k]) / 0.2) - 0.1 * (x * (2.6 + 0.4 * k as f64) + 1.7 * k as f64).cos().max(0.0),
                    }
                }
                _ => {
                    let (cx, cy, r) = (wide * 0.48, 0.5, 0.25);
                    let (dx, dy) = (x - cx, y - cy);
                    // The ring is a tilted ellipse.
                    let (u, q) = (dx * 0.95 + dy * 0.31, (dy * 0.95 - dx * 0.31) / 0.27);
                    let ring = (u * u + q * q).sqrt();
                    let d = (dx * dx + dy * dy).sqrt();
                    let front = q > 0.0;
                    if (0.33..0.47).contains(&ring) && (front || d > r) {
                        let t = (ring - 0.33) / 0.14;
                        let gap = if (0.6..0.66).contains(&t) { 0.4 } else { 1.0 };
                        (0.55 + 0.35 * noise(t * 16.0, 3.0)) * gap * if !front && u > 0.05 { 0.55 } else { 1.0 }
                    } else if d < r {
                        let z = (1.0 - (d / r).powi(2)).sqrt();
                        let lit = (-dx / r * 0.6 - dy / r * 0.45 + z * 0.66).max(0.0);
                        let band = 0.8 + 0.2 * noise((dy * 0.95 - dx * 0.31) * 38.0 + noise(x * 6.0, 2.0) * 0.8, 6.0);
                        let shade = if (0.31..0.49).contains(&((u * u + ((dy * 0.95 - dx * 0.31 + 0.05) / 0.27).powi(2)).sqrt())) && dy < 0.12 { 0.6 } else { 1.0 };
                        (0.05 + lit * band * 0.98) * shade
                    } else if star() || stars.iter().any(|s| (x - s.0).powi(2) + (y - 1.0 + s.1 * 0.6).powi(2) < s.2 * s.2) {
                        0.97
                    } else {
                        0.07 + 0.2 * (cloud(x * 2.2, y * 2.2, 12.0) - 0.4).max(0.0) * 2.0
                    }
                }
            };
            let out = round && (x - 0.5).powi(2) + (y - 0.5).powi(2) > 0.4985f64.powi(2);
            c.v[j * w + i] = if out { 1.0 } else { v.clamp(0.03, 1.0) as f32 };
        }
    }
    // Birds
    if [0, 3, 4].contains(&n) {
        let hf = h as f64;
        for (x, y, s) in [(0.3, 0.26, 0.03), (0.36, 0.21, 0.022), (0.25, 0.19, 0.018)] {
            let o = p(x * w as f64, y * hf);
            for f in [1.0, -1.0] {
                let v: Vec<P> = (0..=12).map(|i| i as f64 / 12.0).map(|t| o + mul(at_polar(p(0.0, 0.0), -PI / 2.0, (t * PI).sin() * 0.45 + t * 0.15), s * hf) + p(f * t * s * hf, 0.0)).collect();
                c.stroke(&v, false, s * hf * 0.07, 0.9);
            }
        }
    }
    c.done()
}
