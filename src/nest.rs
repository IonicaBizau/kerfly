//! Fitting pieces of any shape into each other. The pieces are drawn on a fine grid, rounded outwards, so whatever does not
//! share a cell is certain to keep its distance.
use crate::arrange;
use crate::geom::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    No,
    /// Upside down only: the grain keeps its direction.
    Half,
    Quarter,
    Any,
}

impl Turn {
    pub const ALL: [Turn; 4] = [Turn::No, Turn::Half, Turn::Quarter, Turn::Any];
    pub fn label(self) -> &'static str {
        match self {
            Turn::No => "Not at all",
            Turn::Half => "Half turns, keeps the grain",
            Turn::Quarter => "Quarter turns",
            Turn::Any => "Any angle",
        }
    }
}

/// The material one piece takes up, in mm at any place.
#[derive(Clone, Debug, Default)]
pub struct Part {
    /// Areas that must stay free of other pieces; within one entry, an outline inside another is a hole.
    pub areas: Vec<Vec<Path>>,
    pub lines: Vec<Path>,
}

impl Part {
    fn paths(&self) -> impl Iterator<Item = &Path> {
        self.areas.iter().flatten().chain(&self.lines)
    }
    pub fn bbox(&self) -> BBox {
        self.paths().fold(BBox::EMPTY, |b, q| b.union(&q.bbox()))
    }
}

/// Where a piece goes: move it by `xf`, and it covers `area` of that sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Put {
    pub sheet: u32,
    pub xf: Affine,
    pub area: BBox,
}

pub struct Ask {
    pub parts: Vec<Part>,
    pub sheet: (f64, f64),
    pub gap: f64,
    pub turn: Turn,
}

/// Outlines may be simplified by this much; the distance between pieces is enlarged to match.
const TOL: f64 = 0.02;

/// Number of sheets, then the rectangle used on the last one.
pub fn score(v: &[Put]) -> (u32, f64) {
    let last = v.iter().map(|q| q.sheet).max().unwrap_or(0);
    let b = v.iter().filter(|q| q.sheet == last).fold(BBox::new(p(0.0, 0.0), p(0.0, 0.0)), |b, q| b.union(&q.area));
    (last, b.w() * b.h() + (b.w() - b.h()).abs() * 1e-3)
}

fn better(a: &[Put], b: &[Put]) -> bool {
    let (a, b) = (score(a), score(b));
    a.0 < b.0 || (a.0 == b.0 && a.1 < b.1 * 0.9999)
}

fn turned(deg: f64) -> Affine {
    let t = |a, b| Affine { a, b, c: -b, d: a, e: 0.0, f: 0.0 };
    match deg {
        0.0 => t(1.0, 0.0),
        90.0 => t(0.0, 1.0),
        180.0 => t(-1.0, 0.0),
        270.0 => t(0.0, -1.0),
        _ => Affine::rotate(deg.to_radians()),
    }
}

/// Every piece as a plain rectangle, in rows. Quick, and hard to beat for things that are rectangles.
pub fn boxes(ask: &Ask) -> Option<Vec<Put>> {
    let b: Vec<BBox> = ask.parts.iter().map(Part::bbox).collect();
    let sizes: Vec<(f64, f64)> = b.iter().map(|b| (b.w(), b.h())).collect();
    let spots = arrange::pack_sheets(&sizes, ask.sheet, ask.gap, matches!(ask.turn, Turn::Quarter | Turn::Any))?;
    let put = |((n, s), b): ((u32, arrange::Spot), &BBox)| {
        // A quarter turn about the front left corner leaves the piece to the left of it.
        let (r, to, size) = if s.turned { (turned(90.0), s.at + p(b.h(), 0.0), p(b.h(), b.w())) } else { (turned(0.0), s.at, p(b.w(), b.h())) };
        Put { sheet: n, xf: Affine::translate(-b.min.x, -b.min.y).then(r).then(Affine::translate(to.x, to.y)), area: BBox::new(s.at, s.at + size) }
    };
    Some(spots.into_iter().zip(&b).map(put).collect())
}

/// Can looking at the real shapes save anything over plain rectangles?
pub fn worth(ask: &Ask) -> bool {
    let area = |q: &Path| (q.edges().map(|(a, b)| a.x * b.y - b.x * a.y).sum::<f64>() / 2.0).abs();
    let least = ask.parts.iter().map(|q| q.bbox()).map(|b| b.w().min(b.h())).fold(f64::INFINITY, f64::min) + 2.0 * ask.gap;
    ask.parts.len() > 1
        && ask.parts.iter().any(|q| {
            let b = q.bbox();
            let most = q.areas.iter().flatten().map(area).fold(0.0, f64::max);
            let hole = |v: &Vec<Path>| v.len() > 1 && v.iter().any(|h| h.bbox().w().min(h.bbox().h()) >= least && area(h) < most);
            (most > 0.0 && most < b.w() * b.h() * 0.97) || q.areas.iter().any(hole)
        })
}

// ---------------------------------------------------------------- pieces on the grid

/// Rows of cells as (first, count) runs. The first `pad` rows and columns lie before the piece.
#[derive(Clone, Debug, PartialEq)]
struct Mask(Vec<(usize, Vec<(usize, usize)>)>);

/// One piece at one angle, moved to the origin.
struct Form {
    xf: Affine,
    w: f64,
    h: f64,
    /// The piece itself, and the piece with the gap around it.
    body: Mask,
    wide: Mask,
}

fn draw(part: &Part, size: P, cell: f64, pad: usize, r: f64) -> Mask {
    let (nx, ny) = ((size.x / cell).ceil() as usize + 2 * pad + 1, (size.y / cell).ceil() as usize + 2 * pad + 1);
    let mut on = vec![false; nx * ny];
    let zero = pad as f64;
    let mut run = |y: usize, lo: f64, hi: f64| {
        let (a, b) = ((lo + zero).floor().max(0.0) as usize, ((hi + zero).ceil().max(0.0) as usize).min(nx));
        if a < b {
            on[y * nx + a..y * nx + b].fill(true);
        }
    };
    // Cells whose middle is inside; those the outline passes through follow below.
    for area in &part.areas {
        for y in 0..ny {
            let v = (y as f64 + 0.5 - zero) * cell;
            let mut x: Vec<f64> = area.iter().flat_map(|q| q.edges()).filter(|(a, b)| (a.y > v) != (b.y > v)).map(|(a, b)| (b.x - a.x) * (v - a.y) / (b.y - a.y) + a.x).collect();
            x.sort_by(f64::total_cmp);
            for q in x.chunks_exact(2) {
                let (a, b) = ((q[0] / cell - 0.5).ceil(), (q[1] / cell - 0.5).ceil());
                if a < b {
                    run(y, a, b);
                }
            }
        }
    }
    // All cells closer than `r` to an outline: a sixteen-sided pen around the circle is dragged along each edge.
    let pen: Vec<P> = (0..16).map(|k| (k as f64 + 0.5) * std::f64::consts::TAU / 16.0).map(|t| p(t.cos(), t.sin())).map(|q| p(q.x * r * 1.0197, q.y * r * 1.0197)).collect();
    for (a, b) in part.paths().flat_map(|q| q.edges()) {
        let hull = convex_hull(pen.iter().flat_map(|q| [a + *q, b + *q]).collect());
        let (lo, hi) = hull.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |m, q| (m.0.min(q.y), m.1.max(q.y)));
        let first = (lo / cell + zero).floor().max(0.0) as usize;
        let last = ((hi / cell + zero).floor().max(0.0) as usize).min(ny - 1);
        for y in first..=last {
            let (y0, y1) = ((y as f64 - zero) * cell, (y as f64 + 1.0 - zero) * cell);
            let (mut x0, mut x1) = (f64::INFINITY, f64::NEG_INFINITY);
            for i in 0..hull.len() {
                let (a, b) = (hull[i], hull[(i + 1) % hull.len()]);
                let (a, b) = if a.y <= b.y { (a, b) } else { (b, a) };
                if b.y < y0 || a.y > y1 {
                    continue;
                }
                let at = |v: f64| if b.y - a.y < 1e-12 { a.x } else { a.x + (b.x - a.x) * ((v - a.y) / (b.y - a.y)).clamp(0.0, 1.0) };
                let ends = if b.y - a.y < 1e-12 { [a.x, b.x] } else { [at(y0), at(y1)] };
                (x0, x1) = (x0.min(ends[0]).min(ends[1]), x1.max(ends[0]).max(ends[1]));
            }
            if x0 <= x1 {
                run(y, x0 / cell, x1 / cell);
            }
        }
    }
    let mut rows = vec![];
    for (y, row) in on.chunks(nx).enumerate() {
        let (mut runs, mut x) = (vec![], 0);
        while x < nx {
            let n = row[x..].iter().take_while(|c| **c).count();
            if n > 0 {
                runs.push((x, n));
            }
            x += n.max(1);
        }
        if !runs.is_empty() {
            rows.push((y, runs));
        }
    }
    // Long runs hit something soonest.
    rows.sort_by_key(|r| std::cmp::Reverse(r.1.iter().map(|q| q.1).max()));
    Mask(rows)
}

/// The angle that lays the piece into its smallest rectangle.
fn upright(pts: &[P]) -> f64 {
    let hull = convex_hull(pts.to_vec());
    let mut best = (f64::INFINITY, 0.0);
    for i in 0..hull.len() {
        let d = hull[(i + 1) % hull.len()] - hull[i];
        let deg = -d.y.atan2(d.x).to_degrees();
        let r = Affine::rotate(deg.to_radians());
        let b = BBox::of(hull.iter().map(|q| r.apply(*q)));
        if b.w() * b.h() < best.0 - 1e-6 {
            best = (b.w() * b.h(), deg);
        }
    }
    best.1.rem_euclid(90.0)
}

fn forms(part: &Part, ask: &Ask, cell: f64, pad: usize, few: bool) -> Vec<Form> {
    let slim = |v: &[Path]| v.iter().map(|q| q.simplified(TOL)).collect::<Vec<_>>();
    let part = Part { areas: part.areas.iter().map(|v| slim(v)).collect(), lines: slim(&part.lines) };
    let mut angles: Vec<f64> = match ask.turn {
        Turn::No => vec![0.0],
        Turn::Half => vec![0.0, 180.0],
        _ => vec![0.0, 90.0, 180.0, 270.0],
    };
    if ask.turn == Turn::Any && !few {
        angles.extend((1..24).filter(|k| k % 6 != 0).map(|k| k as f64 * 15.0));
        let a = upright(&part.paths().flat_map(|q| q.pts.iter().copied()).collect::<Vec<_>>());
        if (a / 15.0 - (a / 15.0).round()).abs() > 1e-3 {
            angles.extend((0..4).map(|k| a + k as f64 * 90.0));
        }
    }
    let mut out: Vec<Form> = vec![];
    for deg in angles {
        let r = turned(deg);
        let all = |r: &Affine| {
            let to = |v: &[Path]| v.iter().map(|q| q.transformed(r)).collect::<Vec<_>>();
            Part { areas: part.areas.iter().map(|v| to(v)).collect(), lines: to(&part.lines) }
        };
        let b = all(&r).bbox();
        let xf = r.then(Affine::translate(-b.min.x, -b.min.y));
        let q = all(&xf);
        let size = p(b.w(), b.h());
        let wide = draw(&q, size, cell, pad, ask.gap + TOL);
        // A round or square piece looks the same at several angles.
        if out.iter().all(|f| f.wide != wide) {
            out.push(Form { xf, w: b.w(), h: b.h(), body: draw(&q, size, cell, pad, TOL), wide });
        }
    }
    out
}

// ---------------------------------------------------------------- laying out

/// What is taken on one sheet, a bit per cell.
struct Grid {
    words: usize,
    bits: Vec<u64>,
    used: Vec<bool>,
}

impl Grid {
    fn new(nx: usize, ny: usize) -> Grid {
        let words = nx / 64 + 1;
        Grid { words, bits: vec![0; words * ny], used: vec![false; ny] }
    }

    fn fill(&mut self, m: &Mask, x: usize, y: usize) {
        for (r, runs) in &m.0 {
            let row = &mut self.bits[(y + r) * self.words..(y + r + 1) * self.words];
            self.used[y + r] = true;
            for (s, n) in runs {
                for c in x + s..x + s + n {
                    row[c / 64] |= 1 << (c % 64);
                }
            }
        }
    }

    /// The first free place in this row, no further right than `most`.
    fn free(&self, m: &Mask, y: usize, most: usize, hit: &mut Vec<u64>, t: &mut Vec<u64>) -> Option<usize> {
        let n = self.words;
        let need = most / 64 + 1;
        hit.clear();
        hit.resize(need, 0);
        let word = |v: &[u64], i: usize, r: usize| {
            let (a, b) = (v.get(i).copied().unwrap_or(0), v.get(i + 1).copied().unwrap_or(0));
            if r == 0 { a } else { a >> r | b << (64 - r) }
        };
        for (r, runs) in m.0.iter().filter(|r| self.used[y + r.0]) {
            let row = &self.bits[(y + r) * n..(y + r + 1) * n];
            for (s, len) in runs {
                t.clear();
                t.extend_from_slice(row);
                // Smear to the left, so that a bit tells whether any of the next `len` cells is taken.
                let mut have = 1;
                while have < *len {
                    let k = have.min(len - have);
                    for i in 0..n {
                        t[i] |= word(t, i + k / 64, k % 64);
                    }
                    have += k;
                }
                for (i, h) in hit.iter_mut().enumerate() {
                    *h |= word(t, i + s / 64, s % 64);
                }
            }
            let full = hit[..need - 1].iter().all(|h| *h == u64::MAX) && hit[need - 1] | !(u64::MAX >> (63 - most % 64)) == u64::MAX;
            if full {
                return None;
            }
        }
        let i = hit.iter().position(|h| *h != u64::MAX)?;
        Some(i * 64 + hit[i].trailing_ones() as usize).filter(|x| *x <= most)
    }
}

/// All pieces at one grid size. Equal pieces share their forms.
struct Set {
    cell: f64,
    pad: usize,
    sheet: (f64, f64),
    kind: Vec<usize>,
    /// Where each piece lies compared with the first of its kind.
    shift: Vec<P>,
    kinds: Vec<Vec<Form>>,
}

/// The order in which pieces are laid down, the angle some of them must have, and how wide the block may get.
#[derive(Clone, Debug)]
struct Plan {
    order: Vec<usize>,
    force: Vec<Option<usize>>,
    width: f64,
}

impl Set {
    fn new(ask: &Ask, cell: f64, stop: &dyn Fn() -> bool) -> Option<Set> {
        let pad = ((ask.gap + TOL) * 1.02 / cell).ceil() as usize + 1;
        let sketch = |q: &Part| {
            let m = q.bbox().min;
            let n = |v: f64| (v * 1000.0).round() as i64;
            q.paths().map(|q| q.pts.iter().map(|q| (n(q.x - m.x), n(q.y - m.y))).collect()).collect::<Vec<Vec<(i64, i64)>>>()
        };
        let mut known = std::collections::HashMap::new();
        let (mut firsts, mut kind, mut shift): (Vec<usize>, Vec<usize>, Vec<P>) = (vec![], vec![], vec![]);
        for (i, q) in ask.parts.iter().enumerate() {
            let k = *known.entry(sketch(q)).or_insert_with(|| {
                firsts.push(i);
                firsts.len() - 1
            });
            kind.push(k);
            shift.push(ask.parts[firsts[k]].bbox().min - q.bbox().min);
        }
        let few = firsts.len() > 120;
        let mut kinds = vec![];
        for i in firsts {
            if stop() {
                return None;
            }
            kinds.push(forms(&ask.parts[i], ask, cell, pad, few));
        }
        Some(Set { cell, pad, sheet: ask.sheet, kind, shift, kinds })
    }

    /// Put each piece as far to the front as it goes, in holes and corners too, and start a new sheet for what is left.
    fn lay(&self, plan: &Plan, stop: &dyn Fn() -> bool) -> Option<Vec<(usize, Put)>> {
        let cells = |v: f64| (v / self.cell).ceil() as usize + 2 * self.pad + 3;
        let steps = |v: f64| (v / self.cell + 1e-6).floor() as usize;
        let mut left = plan.order.clone();
        let mut out = vec![];
        let (mut hit, mut tmp) = (vec![], vec![]);
        for sheet in 0.. {
            if left.is_empty() {
                break;
            }
            let mut grid = Grid::new(cells(self.sheet.0), cells(self.sheet.1));
            // Below this row there is no room for this form any more: the sheet only fills up.
            let mut from: Vec<Vec<usize>> = self.kinds.iter().map(|f| vec![0; f.len()]).collect();
            let mut rest = vec![];
            let before = out.len();
            for i in left {
                if stop() {
                    return None;
                }
                let k = self.kind[i];
                let mut best: Option<(f64, f64, usize, usize, usize)> = None; // top, right, form, x, y
                for only in [plan.force[i], None] {
                    for (n, f) in self.kinds[k].iter().enumerate().filter(|q| only.is_none_or(|o| o == q.0)) {
                        if f.w > plan.width + 1e-6 || f.h > self.sheet.1 + 1e-6 {
                            continue;
                        }
                        let (most_x, most_y) = (steps(plan.width - f.w), steps(self.sheet.1 - f.h));
                        let mut y = from[k][n];
                        while y <= most_y {
                            let top = y as f64 * self.cell + f.h;
                            if best.is_some_and(|b| top > b.0 + 1e-9) {
                                break;
                            }
                            if let Some(x) = grid.free(&f.wide, y, most_x, &mut hit, &mut tmp) {
                                let right = x as f64 * self.cell + f.w;
                                if best.is_none_or(|b| top < b.0 - 1e-9 || right < b.1) {
                                    best = Some((top, right, n, x, y));
                                }
                                break;
                            }
                            y += 1;
                        }
                        from[k][n] = y;
                    }
                    if best.is_some() {
                        break;
                    }
                }
                let Some((_, _, n, x, y)) = best else {
                    rest.push(i);
                    continue;
                };
                let f = &self.kinds[k][n];
                grid.fill(&f.body, x, y);
                let (at, by) = (p(x as f64 * self.cell, y as f64 * self.cell), self.shift[i]);
                let xf = Affine::translate(by.x, by.y).then(f.xf).then(Affine::translate(at.x, at.y));
                out.push((i, Put { sheet, xf, area: BBox::new(at, at + p(f.w, f.h)) }));
            }
            if out.len() == before {
                return None;
            }
            left = rest;
        }
        Some(out)
    }

    /// Try many orders and widths, then small changes to the best one, for as long as there is time.
    fn search(&self, ids: &[usize], stop: &(dyn Fn() -> bool + Sync)) -> Option<(Plan, Vec<(usize, Put)>)> {
        let form = |i: usize| &self.kinds[self.kind[i]][0];
        let mass = |i: usize| form(i).body.0.iter().flat_map(|r| &r.1).map(|r| r.1).sum::<usize>() as f64;
        let keys: [&dyn Fn(usize) -> f64; 4] = [&mass, &|i| form(i).w * form(i).h, &|i| form(i).h, &|i| form(i).w.max(form(i).h)];
        let least = ids.iter().map(|i| self.kinds[self.kind[*i]].iter().map(|f| f.w).fold(f64::INFINITY, f64::min)).fold(0.0, f64::max);
        let mut plans = vec![];
        for key in keys {
            let size: Vec<f64> = (0..self.kind.len()).map(key).collect();
            let mut order = ids.to_vec();
            order.sort_by(|a, b| size[*b].total_cmp(&size[*a]).then(self.kind[*a].cmp(&self.kind[*b])));
            for k in (0..=10).rev() {
                plans.push(Plan { order: order.clone(), force: vec![None; self.kind.len()], width: least + (self.sheet.0 - least).max(0.0) * k as f64 / 10.0 });
            }
        }
        let mut best: Option<(Plan, Vec<(usize, Put)>)> = None;
        let workers = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4);
        for round in 0..40u64 {
            if stop() {
                break;
            }
            let (next, found) = (AtomicUsize::new(0), Mutex::new(vec![]));
            std::thread::scope(|s| {
                for _ in 0..workers {
                    s.spawn(|| {
                        loop {
                            let n = next.fetch_add(1, Relaxed);
                            let Some(q) = plans.get(n) else { break };
                            if let Some(v) = self.lay(q, stop) {
                                found.lock().unwrap_or_else(|e| e.into_inner()).push((n, q.clone(), v));
                            }
                        }
                    });
                }
            });
            let mut found = found.into_inner().unwrap_or_else(|e| e.into_inner());
            // The same answer every time, whichever thread was first.
            found.sort_by_key(|q| q.0);
            for (_, plan, v) in found {
                if best.as_ref().is_none_or(|b| better(&puts(&v), &puts(&b.1))) {
                    best = Some((plan, v));
                }
            }
            let (plan, v) = best.as_ref()?;
            let used = v.iter().map(|q| q.1.area.max.x).fold(0.0, f64::max);
            plans = (0..16).map(|n| self.vary(plan, used, round * 16 + n + 1)).collect();
        }
        best
    }

    fn vary(&self, plan: &Plan, used: f64, seed: u64) -> Plan {
        let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut r = move |n: usize| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 20) as usize % n.max(1)
        };
        let mut q = plan.clone();
        let n = q.order.len();
        for _ in 0..1 + r(3) {
            match r(3) {
                0 => q.order.swap(r(n), r(n)),
                1 => {
                    let i = q.order.remove(r(n));
                    q.order.insert(r(n), i);
                }
                _ => {
                    let i = q.order[r(n)];
                    let of = self.kinds[self.kind[i]].len();
                    q.force[i] = (r(4) > 0).then(|| r(of));
                }
            }
        }
        // A little narrower than what is used now, now and then a little wider.
        if r(2) == 0 {
            q.width = (used * (0.94 + r(100) as f64 * 0.001)).min(self.sheet.0);
        }
        q
    }
}

fn puts(v: &[(usize, Put)]) -> Vec<Put> {
    v.iter().map(|q| q.1).collect()
}

/// The best layout found within the time, never worse than plain rectangles in rows. None when a piece fits on no sheet.
pub fn nest(ask: &Ask, stop: &AtomicBool, time: Duration) -> Option<Vec<Put>> {
    let start = Instant::now();
    let mut best = boxes(ask);
    let until = |k: f64| move || stop.load(Relaxed) || start.elapsed() > time.mul_f64(k);
    let cell = ((ask.sheet.0 * ask.sheet.1).sqrt() / 800.0).clamp(0.25, 1.0);
    let all: Vec<usize> = (0..ask.parts.len()).collect();
    let mut keep = |v: &[(usize, Put)]| {
        let mut out = vec![Put { sheet: 0, xf: Affine::IDENTITY, area: BBox::EMPTY }; all.len()];
        v.iter().for_each(|(i, q)| out[*i] = *q);
        if v.len() == out.len() && best.as_ref().is_none_or(|b| better(&out, b)) {
            best = Some(out);
        }
    };
    if let Some(set) = Set::new(ask, cell, &until(0.6))
        && let Some((plan, mut v)) = set.search(&all, &until(0.6))
    {
        keep(&v);
        // Full sheets are full; what is on the last one can still be moved closer together.
        let last = v.iter().map(|q| q.1.sheet).max().unwrap_or(0);
        if last > 0 {
            let ids: Vec<usize> = v.iter().filter(|q| q.1.sheet == last).map(|q| q.0).collect();
            if let Some((_, w)) = set.search(&ids, &until(0.8)).filter(|w| w.1.iter().all(|q| q.1.sheet == 0)) {
                v.retain(|q| q.1.sheet != last);
                v.extend(w.into_iter().map(|(i, q)| (i, Put { sheet: last, ..q })));
                keep(&v);
            }
        } else if let Some(v) = Set::new(ask, cell / 2.0, &until(1.0)).and_then(|s| {
            // Forms can differ in number on the finer grid, so angles are chosen afresh where they do.
            let force = plan.force.iter().zip(&s.kind).map(|(f, k)| f.filter(|n| *n < s.kinds[*k].len())).collect();
            s.lay(&Plan { force, ..plan }, &until(1.0))
        }) {
            keep(&v);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poly(v: &[(f64, f64)]) -> Path {
        Path::new(v.iter().map(|q| p(q.0, q.1)).collect(), true)
    }
    fn part(v: Vec<Path>) -> Part {
        Part { areas: vec![v], lines: vec![] }
    }
    fn run(ask: &Ask) -> Vec<Put> {
        let v = nest(ask, &AtomicBool::new(false), Duration::from_secs(4)).unwrap();
        check(ask, &v);
        v
    }

    /// Measured on the exact outlines, not on the grid.
    fn check(ask: &Ask, v: &[Put]) {
        let at: Vec<Vec<Path>> = ask.parts.iter().zip(v).map(|(q, s)| q.areas[0].iter().map(|q| q.transformed(&s.xf)).collect()).collect();
        let solid = |v: &[Path], q: P| v.iter().filter(|o| o.contains(q)).count() % 2 == 1;
        for i in 0..v.len() {
            let b = at[i].iter().fold(BBox::EMPTY, |b, q| b.union(&q.bbox()));
            assert!(b.min.x > -1e-6 && b.min.y > -1e-6 && b.max.x < ask.sheet.0 + 1e-6 && b.max.y < ask.sheet.1 + 1e-6, "{i} is off the sheet: {b:?}");
            assert!((v[i].xf.det() - 1.0).abs() < 1e-9, "{i} was scaled or mirrored");
            assert!(v[i].area.min.dist(b.min) < 0.1 && v[i].area.max.dist(b.max) < 0.1);
            for j in (0..i).filter(|j| v[*j].sheet == v[i].sheet) {
                assert!(!arrange::cross(&at[i], &at[j]), "{i} crosses {j}");
                assert!(!solid(&at[i], at[j][0].pts[0]) && !solid(&at[j], at[i][0].pts[0]), "{i} lies on {j}");
                let near = |a: &[Path], b: &[Path]| {
                    a.iter().flat_map(|q| &q.pts).flat_map(|q| b.iter().flat_map(|o| o.edges()).map(|e| seg_dist(*q, e.0, e.1))).fold(f64::INFINITY, f64::min)
                };
                let d = near(&at[i], &at[j]).min(near(&at[j], &at[i]));
                assert!(d > ask.gap - 1e-6, "{i} and {j}: {d} mm");
            }
        }
    }

    #[test]
    fn triangles_fit_into_each_other() {
        let t = part(vec![poly(&[(0., 0.), (60., 0.), (0., 60.)])]);
        let ask = |turn| Ask { parts: vec![t.clone(); 8], sheet: (300., 300.), gap: 2.0, turn };
        let rows = score(&boxes(&ask(Turn::Half)).unwrap()).1;
        let half = score(&run(&ask(Turn::Half))).1;
        assert!(half < rows * 0.72, "{half} of {rows}");
        run(&ask(Turn::No));
        run(&ask(Turn::Quarter));
    }

    #[test]
    fn small_pieces_go_into_holes_of_large_ones() {
        let ring = part(vec![Path::ellipse(p(500., 80.), 80., 80.), Path::ellipse(p(500., 80.), 60., 60.)]);
        let mut parts = vec![ring];
        parts.extend((0..4).map(|k| part(vec![Path::rect(k as f64 * 50., 0., 30., 30.)])));
        let ask = Ask { parts, sheet: (400., 400.), gap: 2.0, turn: Turn::Half };
        assert!(worth(&ask));
        assert!(score(&run(&ask)).1 < 161. * 161., "the squares are not in the ring");
        // A hole that is not cut out is just part of the piece.
        let mut full = ask;
        full.parts[0].areas[0].pop();
        assert!(score(&run(&full)).1 > 170. * 160.);
    }

    #[test]
    fn a_crooked_piece_is_straightened_and_everything_keeps_its_distance() {
        let l = poly(&[(0., 0.), (90., 0.), (90., 25.), (25., 25.), (25., 90.), (0., 90.)]);
        let crooked = part(vec![l.transformed(&Affine::rotate(0.3))]);
        let star: Vec<(f64, f64)> = (0..10).map(|k| (k as f64 * 0.6283, if k % 2 == 0 { 30.0 } else { 13.0 })).map(|(t, r)| (r * t.cos(), r * t.sin())).collect();
        let mut parts = vec![crooked; 4];
        parts.extend(vec![part(vec![poly(&star)]); 5]);
        for gap in [0.0, 1.5, 6.0] {
            let ask = Ask { parts: parts.clone(), sheet: (300., 300.), gap, turn: Turn::Any };
            assert!(score(&run(&ask)).1 < score(&boxes(&ask).unwrap()).1 * 0.8);
        }
    }

    #[test]
    fn several_sheets_and_pieces_that_fit_nowhere() {
        let t = part(vec![poly(&[(0., 0.), (95., 0.), (0., 95.)])]);
        let ask = Ask { parts: vec![t; 7], sheet: (105., 105.), gap: 2.0, turn: Turn::Half };
        // Two on a sheet, where plain rectangles need a sheet each.
        assert_eq!((boxes(&ask).unwrap().iter().map(|q| q.sheet).max(), run(&ask).iter().map(|q| q.sheet).max()), (Some(6), Some(3)));
        let big = Ask { sheet: (90., 90.), ..ask };
        assert!(nest(&big, &AtomicBool::new(false), Duration::from_secs(2)).is_none());
    }

    #[test]
    fn a_long_piece_fits_across_the_sheet() {
        let ask = Ask { parts: vec![part(vec![Path::rect(0., 0., 120., 5.)]), part(vec![Path::rect(0., 0., 20., 20.)])], sheet: (100., 100.), gap: 1.0, turn: Turn::Any };
        assert!(boxes(&ask).is_none());
        run(&ask);
    }

    #[test]
    fn plain_rectangles_need_no_search_and_stopping_keeps_the_rows() {
        let r = part(vec![Path::rect(0., 0., 30., 20.), Path::rect(5., 5., 4., 4.)]);
        let mut ask = Ask { parts: vec![r; 6], sheet: (200., 200.), gap: 1.0, turn: Turn::Quarter };
        assert!(!worth(&ask));
        ask.parts.push(part(vec![poly(&[(0., 0.), (60., 0.), (0., 60.)])]));
        assert!(worth(&ask));
        assert_eq!(nest(&ask, &AtomicBool::new(true), Duration::from_secs(9)), boxes(&ask));
    }
}
