//! Small 2D geometry toolkit. Everything is millimetres, X to the right, Y away from you.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct P {
    pub x: f64,
    pub y: f64,
}

pub const fn p(x: f64, y: f64) -> P {
    P { x, y }
}

impl P {
    pub fn dist(self, o: P) -> f64 {
        (self.x - o.x).hypot(self.y - o.y)
    }
    pub fn lerp(self, o: P, t: f64) -> P {
        p(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t)
    }
}
impl std::ops::Add for P {
    type Output = P;
    fn add(self, o: P) -> P {
        p(self.x + o.x, self.y + o.y)
    }
}
impl std::ops::Sub for P {
    type Output = P;
    fn sub(self, o: P) -> P {
        p(self.x - o.x, self.y - o.y)
    }
}

/// x' = a·x + c·y + e,  y' = b·x + d·y + f
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Affine {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Default for Affine {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Affine {
    pub const IDENTITY: Affine = Affine { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };
    pub fn translate(x: f64, y: f64) -> Self {
        Affine { e: x, f: y, ..Self::IDENTITY }
    }
    pub fn scale(x: f64, y: f64) -> Self {
        Affine { a: x, d: y, ..Self::IDENTITY }
    }
    pub fn rotate(rad: f64) -> Self {
        let (s, c) = rad.sin_cos();
        Affine { a: c, b: s, c: -s, d: c, e: 0.0, f: 0.0 }
    }
    /// Apply `self` first, then `next`.
    pub fn then(self, n: Affine) -> Affine {
        Affine {
            a: n.a * self.a + n.c * self.b,
            b: n.b * self.a + n.d * self.b,
            c: n.a * self.c + n.c * self.d,
            d: n.b * self.c + n.d * self.d,
            e: n.a * self.e + n.c * self.f + n.e,
            f: n.b * self.e + n.d * self.f + n.f,
        }
    }
    /// The same transform, but performed around a fixed point.
    pub fn around(self, c: P) -> Affine {
        Affine::translate(-c.x, -c.y).then(self).then(Affine::translate(c.x, c.y))
    }
    pub fn apply(&self, q: P) -> P {
        p(self.a * q.x + self.c * q.y + self.e, self.b * q.x + self.d * q.y + self.f)
    }
    pub fn det(&self) -> f64 {
        self.a * self.d - self.b * self.c
    }
    pub fn inverse(&self) -> Option<Affine> {
        let det = self.det();
        if !det.is_finite() || det.abs() < 1e-12 {
            return None;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Some(Affine { a, b, c, d, e: -(a * self.e + c * self.f), f: -(b * self.e + d * self.f) })
    }
    pub fn scale_x(&self) -> f64 {
        self.a.hypot(self.b)
    }
    pub fn scale_y(&self) -> f64 {
        self.c.hypot(self.d)
    }
    pub fn is_finite(&self) -> bool {
        [self.a, self.b, self.c, self.d, self.e, self.f].iter().all(|v| v.is_finite())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BBox {
    pub min: P,
    pub max: P,
}

impl BBox {
    pub const EMPTY: BBox = BBox { min: p(f64::INFINITY, f64::INFINITY), max: p(f64::NEG_INFINITY, f64::NEG_INFINITY) };
    pub fn new(a: P, b: P) -> Self {
        let mut s = Self::EMPTY;
        s.add(a);
        s.add(b);
        s
    }
    pub fn of(pts: impl IntoIterator<Item = P>) -> Self {
        let mut s = Self::EMPTY;
        pts.into_iter().for_each(|q| s.add(q));
        s
    }
    pub fn add(&mut self, q: P) {
        self.min = p(self.min.x.min(q.x), self.min.y.min(q.y));
        self.max = p(self.max.x.max(q.x), self.max.y.max(q.y));
    }
    pub fn union(&self, o: &BBox) -> BBox {
        BBox {
            min: p(self.min.x.min(o.min.x), self.min.y.min(o.min.y)),
            max: p(self.max.x.max(o.max.x), self.max.y.max(o.max.y)),
        }
    }
    pub fn is_empty(&self) -> bool {
        !(self.min.x <= self.max.x && self.min.y <= self.max.y)
    }
    pub fn w(&self) -> f64 {
        if self.is_empty() { 0.0 } else { self.max.x - self.min.x }
    }
    pub fn h(&self) -> f64 {
        if self.is_empty() { 0.0 } else { self.max.y - self.min.y }
    }
    pub fn center(&self) -> P {
        self.min.lerp(self.max, 0.5)
    }
    pub fn corners(&self) -> [P; 4] {
        [self.min, p(self.max.x, self.min.y), self.max, p(self.min.x, self.max.y)]
    }
    pub fn grow(&self, x: f64, y: f64) -> BBox {
        BBox { min: p(self.min.x - x, self.min.y - y), max: p(self.max.x + x, self.max.y + y) }
    }
    pub fn intersects(&self, o: &BBox) -> bool {
        self.min.x <= o.max.x && o.min.x <= self.max.x && self.min.y <= o.max.y && o.min.y <= self.max.y
    }
    pub fn contains(&self, o: &BBox) -> bool {
        self.min.x <= o.min.x && self.min.y <= o.min.y && self.max.x >= o.max.x && self.max.y >= o.max.y
    }
    pub fn contains_pt(&self, q: P) -> bool {
        q.x >= self.min.x && q.x <= self.max.x && q.y >= self.min.y && q.y <= self.max.y
    }
    pub fn translated(&self, d: P) -> BBox {
        BBox { min: self.min + d, max: self.max + d }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Path {
    pub pts: Vec<P>,
    pub closed: bool,
}

impl Path {
    pub fn new(pts: Vec<P>, closed: bool) -> Self {
        Path { pts, closed }
    }
    pub fn rect(x: f64, y: f64, w: f64, h: f64) -> Self {
        Path::new(vec![p(x, y), p(x + w, y), p(x + w, y + h), p(x, y + h)], true)
    }
    pub fn ellipse(c: P, rx: f64, ry: f64) -> Self {
        let n = segments_for(rx.abs().max(ry.abs()), std::f64::consts::TAU, 0.01).max(24);
        let pts = (0..n)
            .map(|i| {
                let t = i as f64 / n as f64 * std::f64::consts::TAU;
                p(c.x + rx * t.cos(), c.y + ry * t.sin())
            })
            .collect();
        Path::new(pts, true)
    }
    pub fn transformed(&self, t: &Affine) -> Path {
        Path { pts: self.pts.iter().map(|q| t.apply(*q)).collect(), closed: self.closed }
    }
    pub fn bbox(&self) -> BBox {
        BBox::of(self.pts.iter().copied())
    }
    pub fn len(&self) -> f64 {
        self.edges().map(|(a, b)| a.dist(b)).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.pts.is_empty()
    }
    pub fn edges(&self) -> impl Iterator<Item = (P, P)> + '_ {
        let n = self.pts.len();
        let count = if n < 2 { 0 } else if self.closed { n } else { n - 1 };
        (0..count).map(move |i| (self.pts[i], self.pts[(i + 1) % n]))
    }
    pub fn contains(&self, q: P) -> bool {
        let mut inside = false;
        let n = self.pts.len();
        for i in 0..n {
            let (a, b) = (self.pts[i], self.pts[(i + 1) % n]);
            if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside;
            }
        }
        inside
    }
    /// Drop points that do not change the shape by more than `tol` (Douglas-Peucker, iterative).
    pub fn simplified(&self, tol: f64) -> Path {
        let n = self.pts.len();
        if n < 3 {
            return self.clone();
        }
        let mut pts = self.pts.clone();
        if self.closed {
            pts.push(self.pts[0]);
        }
        let last = pts.len() - 1;
        let mut keep = vec![false; pts.len()];
        keep[0] = true;
        keep[last] = true;
        let mut stack = vec![(0usize, last)];
        while let Some((i, j)) = stack.pop() {
            let (mut worst, mut at) = (tol, 0);
            for k in i + 1..j {
                let d = seg_dist(pts[k], pts[i], pts[j]);
                if d > worst {
                    worst = d;
                    at = k;
                }
            }
            if at > 0 {
                keep[at] = true;
                stack.push((i, at));
                stack.push((at, j));
            }
        }
        let mut out: Vec<P> = pts.iter().zip(&keep).filter(|(_, k)| **k).map(|(q, _)| *q).collect();
        if self.closed {
            out.pop();
            if out.len() < 3 {
                return self.clone();
            }
        }
        Path::new(out, self.closed)
    }
}

pub fn seg_dist(q: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    q.dist(p(a.x + dx * t, a.y + dy * t))
}

pub fn segments_for(r: f64, sweep: f64, tol: f64) -> usize {
    if r <= tol {
        return 4;
    }
    let step = 2.0 * (1.0 - tol / r).acos();
    ((sweep.abs() / step).ceil() as usize).clamp(2, 2000)
}

pub fn cubic(out: &mut Vec<P>, a: P, b: P, c: P, d: P, tol: f64) {
    // Bound on the deviation of a uniformly subdivided cubic.
    let dd = |u: P, v: P, w: P| (u.x - 2.0 * v.x + w.x).hypot(u.y - 2.0 * v.y + w.y);
    let m = dd(a, b, c).max(dd(b, c, d));
    let n = ((0.75 * m / tol).sqrt().ceil() as usize).clamp(1, 500);
    for i in 1..=n {
        let t = i as f64 / n as f64;
        let s = 1.0 - t;
        let (k0, k1, k2, k3) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
        out.push(p(k0 * a.x + k1 * b.x + k2 * c.x + k3 * d.x, k0 * a.y + k1 * b.y + k2 * c.y + k3 * d.y));
    }
}

/// Join open paths whose ends touch, and drop exact duplicates (a classic cause of double cuts).
pub fn join_paths(paths: Vec<Path>, tol: f64) -> Vec<Path> {
    use std::collections::{HashMap, HashSet};
    let cell = |q: P| ((q.x / tol).round() as i64, (q.y / tol).round() as i64);
    let mut seen = HashSet::new();
    let (mut done, mut open): (Vec<Path>, Vec<Option<Path>>) = (vec![], vec![]);
    for mut q in paths {
        q.pts.dedup_by(|a, b| a.dist(*b) < 1e-6);
        if q.pts.len() < 2 {
            continue;
        }
        let mut sig: Vec<_> = q.pts.iter().map(|v| cell(*v)).collect();
        sig.sort_unstable();
        if !seen.insert((q.closed, sig)) {
            continue;
        }
        if q.closed { done.push(q) } else { open.push(Some(q)) }
    }
    let mut ends: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, q) in open.iter().enumerate() {
        let q = q.as_ref().unwrap();
        ends.entry(cell(q.pts[0])).or_default().push(i);
        ends.entry(cell(*q.pts.last().unwrap())).or_default().push(i);
    }
    for i in 0..open.len() {
        let Some(mut cur) = open[i].take() else { continue };
        for _side in 0..2 {
            loop {
                let end = *cur.pts.last().unwrap();
                if cur.pts.len() > 2 && end.dist(cur.pts[0]) <= tol {
                    break;
                }
                let (cx, cy) = cell(end);
                let mut found = None;
                'search: for dx in -1..=1 {
                    for dy in -1..=1 {
                        for &j in ends.get(&(cx + dx, cy + dy)).map(|v| v.as_slice()).unwrap_or(&[]) {
                            if let Some(o) = &open[j] {
                                if o.pts[0].dist(end) <= tol || o.pts.last().unwrap().dist(end) <= tol {
                                    found = Some(j);
                                    break 'search;
                                }
                            }
                        }
                    }
                }
                let Some(j) = found else { break };
                let mut o = open[j].take().unwrap();
                if o.pts[0].dist(end) > tol {
                    o.pts.reverse();
                }
                cur.pts.extend_from_slice(&o.pts[1..]);
            }
            cur.pts.reverse();
        }
        if cur.pts.len() > 3 && cur.pts[0].dist(*cur.pts.last().unwrap()) <= tol {
            cur.pts.pop();
            cur.closed = true;
        }
        done.push(cur);
    }
    done
}

pub fn convex_hull(mut pts: Vec<P>) -> Vec<P> {
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    pts.dedup();
    if pts.len() < 3 {
        return pts;
    }
    let cross = |o: P, a: P, b: P| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let mut h: Vec<P> = vec![];
    for pass in 0..2 {
        let base = h.len();
        for i in 0..pts.len() {
            let q = if pass == 0 { pts[i] } else { pts[pts.len() - 1 - i] };
            while h.len() >= base + 2 && cross(h[h.len() - 2], h[h.len() - 1], q) <= 0.0 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn joins_loose_lines_into_a_closed_box_and_drops_duplicates() {
        let l = |a, b| Path::new(vec![a, b], false);
        let (a, b, c, d) = (p(0., 0.), p(10., 0.), p(10., 5.), p(0., 5.));
        let out = join_paths(vec![l(a, b), l(d, c), l(b, c), l(a, d), l(b, a)], 0.02);
        assert_eq!(out.len(), 1);
        assert!(out[0].closed);
        assert_eq!(out[0].pts.len(), 4);
        assert!((out[0].len() - 30.0).abs() < 1e-9);
    }
    #[test]
    fn affine_inverse_roundtrip() {
        let t = Affine::rotate(0.7).then(Affine::scale(2.0, 3.0)).then(Affine::translate(5.0, -2.0));
        let q = t.inverse().unwrap().apply(t.apply(p(3.0, 4.0)));
        assert!(q.dist(p(3.0, 4.0)) < 1e-9);
    }
}
