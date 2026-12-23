//! Fitting pieces closely together on the bed, so that as little material as possible is used.
use crate::geom::*;

/// Where one piece goes: its front-left corner, and whether it is turned by 90 degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: P,
    pub turned: bool,
}

/// Pack boxes of the given sizes into the bed with at least `gap` between them. None when they do not fit.
pub fn pack(sizes: &[(f64, f64)], bed: (f64, f64), gap: f64, turn: bool) -> Option<Vec<Spot>> {
    if sizes.is_empty() {
        return Some(vec![]);
    }
    let mut orders: Vec<Vec<usize>> = vec![];
    let keys: [fn((f64, f64)) -> f64; 3] = [|s| s.1, |s| s.0.max(s.1), |s| s.0 * s.1];
    for key in keys {
        let mut o: Vec<usize> = (0..sizes.len()).collect();
        o.sort_by(|a, b| key(sizes[*b]).total_cmp(&key(sizes[*a])));
        orders.push(o);
    }
    // The narrowest block that could work, up to the whole bed; many pieces need fewer tries to pack well.
    let least = sizes.iter().map(|s| if turn { s.0.min(s.1) } else { s.0 }).fold(0.0, f64::max);
    if least > bed.0 + 1e-6 {
        return None;
    }
    let tries = if sizes.len() > 200 { 8 } else { 40 };
    let mut best: Option<(f64, Vec<Spot>)> = None;
    for k in 0..=tries {
        let width = least + (bed.0 - least) * k as f64 / tries as f64;
        for o in &orders {
            let (w, h, spots) = skyline(sizes, o, (width, bed.1), gap, turn);
            let Some(spots) = spots.into_iter().collect::<Option<Vec<Spot>>>() else { continue };
            // Smallest rectangle of material; of equals, the least lanky one.
            let score = w * h + (w - h).abs() * 1e-3;
            if best.as_ref().is_none_or(|b| score < b.0 - 1e-9) {
                best = Some((score, spots));
            }
        }
    }
    best.map(|b| b.1)
}

/// Spread the boxes over as few sheets as possible: (sheet, spot) for each. None when one is larger than a sheet.
pub fn pack_sheets(sizes: &[(f64, f64)], sheet: (f64, f64), gap: f64, turn: bool) -> Option<Vec<(u32, Spot)>> {
    if let Some(v) = pack(sizes, sheet, gap, turn) {
        return Some(v.into_iter().map(|s| (0, s)).collect());
    }
    let keys: [fn((f64, f64)) -> f64; 3] = [|s| s.1, |s| s.0.max(s.1), |s| s.0 * s.1];
    let mut best: Option<Vec<Vec<usize>>> = None;
    for key in keys {
        let mut left: Vec<usize> = (0..sizes.len()).collect();
        left.sort_by(|a, b| key(sizes[*b]).total_cmp(&key(sizes[*a])));
        let mut sheets: Vec<Vec<usize>> = vec![];
        while !left.is_empty() {
            let spots = skyline(sizes, &left, sheet, gap, turn).2;
            let (on, off): (Vec<usize>, Vec<usize>) = left.iter().partition(|i| spots[**i].is_some());
            if on.is_empty() {
                return None;
            }
            sheets.push(on);
            left = off;
        }
        if best.as_ref().is_none_or(|b| sheets.len() < b.len()) {
            best = Some(sheets);
        }
    }
    let mut out = vec![(0, Spot { at: p(0.0, 0.0), turned: false }); sizes.len()];
    for (n, ids) in best?.into_iter().enumerate() {
        let part: Vec<(f64, f64)> = ids.iter().map(|i| sizes[*i]).collect();
        for (i, s) in ids.into_iter().zip(pack(&part, sheet, gap, turn)?) {
            out[i] = (n as u32, s);
        }
    }
    Some(out)
}

/// Put each box as far to the front as it goes, on top of what is already there. Boxes without room get no spot.
fn skyline(sizes: &[(f64, f64)], order: &[usize], (width, height): (f64, f64), gap: f64, turn: bool) -> (f64, f64, Vec<Option<Spot>>) {
    let room = width + gap;
    // (start, height) of each step in the outline; the last one reaches to `room`.
    let mut line: Vec<(f64, f64)> = vec![(0.0, 0.0)];
    let mut spots = vec![None; sizes.len()];
    let (mut used_w, mut used_h) = (0.0f64, 0.0f64);
    for &i in order {
        let mut best: Option<(f64, f64, f64, bool)> = None; // top, x, y, turned
        for turned in [false, true].into_iter().take(1 + turn as usize) {
            let (w, h) = if turned { (sizes[i].1, sizes[i].0) } else { sizes[i] };
            let (w, h) = (w + gap, h + gap);
            for s in &line {
                if s.0 + w > room + 1e-6 {
                    break;
                }
                let y = (0..line.len())
                    .filter(|j| line[*j].0 < s.0 + w - 1e-9 && line.get(j + 1).map_or(room, |n| n.0) > s.0 + 1e-9)
                    .map(|j| line[j].1)
                    .fold(0.0, f64::max);
                if y + h <= height + gap + 1e-6 && best.is_none_or(|b| (y + h, s.0) < (b.0 - 1e-9, b.1)) {
                    best = Some((y + h, s.0, y, turned));
                }
            }
        }
        let Some((top, x, y, turned)) = best else { continue };
        let w = gap + if turned { sizes[i].1 } else { sizes[i].0 };
        spots[i] = Some(Spot { at: p(x, y), turned });
        used_w = used_w.max(x + w - gap);
        used_h = used_h.max(top - gap);
        // Replace the covered part of the outline by the top of this box.
        let end = x + w;
        let after = line.iter().rev().find(|s| s.0 <= end + 1e-9).map_or(0.0, |s| s.1);
        let next = line.iter().any(|s| (s.0 - end).abs() < 1e-9);
        line.retain(|s| s.0 < x - 1e-9 || s.0 > end - 1e-9);
        line.push((x, top));
        if !next && end < room - 1e-9 {
            line.push((end, after));
        }
        line.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    (used_w, used_h, spots)
}

/// Do two outlines really cross? Touching or running along each other does not count.
pub fn cross(a: &[Path], b: &[Path]) -> bool {
    let side = |a: P, b: P, c: P| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let area = |v: &[Path]| v.iter().fold(BBox::EMPTY, |x, q| x.union(&q.bbox()));
    let (ba, bb) = (area(a), area(b));
    if !ba.intersects(&bb) {
        return false;
    }
    // Only edges near the shared area can meet.
    let near = |v: &[Path], o: &BBox| -> Vec<(P, P)> { v.iter().flat_map(|q| q.edges().collect::<Vec<_>>()).filter(|e| BBox::new(e.0, e.1).intersects(o)).collect() };
    let (ea, mut eb) = (near(a, &bb), near(b, &ba));
    eb.sort_by(|x, y| x.0.x.min(x.1.x).total_cmp(&y.0.x.min(y.1.x)));
    let longest = eb.iter().map(|e| (e.0.x - e.1.x).abs()).fold(0.0, f64::max);
    const EPS: f64 = 1e-6;
    ea.iter().any(|(p0, p1)| {
        let (lo, hi) = (p0.x.min(p1.x), p0.x.max(p1.x));
        let from = eb.partition_point(|e| e.0.x.min(e.1.x) < lo - longest);
        eb[from..].iter().take_while(|e| e.0.x.min(e.1.x) <= hi).any(|(q0, q1)| {
            let (a, b, c, d) = (side(*p0, *p1, *q0), side(*p0, *p1, *q1), side(*q0, *q1, *p0), side(*q0, *q1, *p1));
            a.min(b) < -EPS && a.max(b) > EPS && c.min(d) < -EPS && c.max(d) > EPS
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(sizes: &[(f64, f64)], bed: (f64, f64), gap: f64, turn: bool) -> f64 {
        let s = pack(sizes, bed, gap, turn).unwrap();
        let b: Vec<BBox> = s
            .iter()
            .zip(sizes)
            .map(|(s, z)| {
                assert!(turn || !s.turned);
                BBox::new(s.at, s.at + if s.turned { p(z.1, z.0) } else { p(z.0, z.1) })
            })
            .collect();
        for i in 0..b.len() {
            assert!(b[i].min.x >= 0.0 && b[i].min.y >= 0.0 && b[i].max.x <= bed.0 + 1e-6 && b[i].max.y <= bed.1 + 1e-6);
            for j in 0..i {
                let (dx, dy) = ((b[i].min.x - b[j].max.x).max(b[j].min.x - b[i].max.x), (b[i].min.y - b[j].max.y).max(b[j].min.y - b[i].max.y));
                assert!(dx.max(dy) > gap - 1e-6, "pieces {i} and {j} are too close");
            }
        }
        let all = b.iter().fold(BBox::EMPTY, |a, b| a.union(b));
        all.w() * all.h()
    }

    #[test]
    fn pieces_never_overlap_and_waste_little() {
        assert!((check(&[(50., 50.); 4], (400., 400.), 0.0, false) - 10_000.0).abs() < 1.0);
        let mut seed = 7u32;
        let mut r = |n: u32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 16) % n
        };
        for turn in [false, true] {
            for n in [2, 5, 13, 40] {
                let v: Vec<(f64, f64)> = (0..n).map(|_| (5.0 + r(50) as f64, 5.0 + r(50) as f64)).collect();
                let need: f64 = v.iter().map(|s| (s.0 + 2.0) * (s.1 + 2.0)).sum();
                let got = check(&v, (400., 400.), 2.0, turn);
                assert!(n < 13 || got < need * 1.35, "{n}: {got} for {need}");
            }
        }
    }

    #[test]
    fn several_sheets_when_one_is_not_enough() {
        let v = [(100., 70.); 9];
        let s = pack_sheets(&v, (210., 150.), 2.0, false).unwrap();
        assert_eq!(s.iter().map(|q| q.0).max(), Some(2), "four fit on a sheet");
        for n in 0..3 {
            let on: Vec<BBox> = s.iter().filter(|q| q.0 == n).map(|q| BBox::new(q.1.at, q.1.at + p(100., 70.))).collect();
            assert!(on.iter().all(|b| b.max.x <= 210.001 && b.max.y <= 150.001));
            assert!(on.iter().enumerate().all(|(i, a)| on[..i].iter().all(|b| !a.grow(0.9, 0.9).intersects(&b.grow(0.9, 0.9)))));
        }
        assert!(pack_sheets(&v, (90., 150.), 2.0, false).is_none(), "one piece is wider than the sheet");
        assert!(pack_sheets(&v, (90., 150.), 2.0, true).is_some());
    }

    #[test]
    fn a_piece_wider_than_the_sheet_never_fits() {
        assert!(pack(&[(100., 70.)], (90., 150.), 2.0, false).is_none());
        assert!(pack(&[(100., 95.)], (90., 150.), 2.0, true).is_none());
    }

    #[test]
    fn too_much_is_refused_and_turning_helps() {
        assert!(pack(&[(300., 300.), (300., 300.)], (400., 400.), 1.0, true).is_none());
        assert!(pack(&[(100., 390.); 1], (400., 200.), 1.0, false).is_none());
        assert!(pack(&[(100., 390.); 1], (400., 200.), 1.0, true).unwrap()[0].turned);
    }

    #[test]
    fn only_real_crossings_count() {
        let a = [Path::rect(0., 0., 10., 10.)];
        assert!(cross(&a, &[Path::rect(5., 5., 10., 10.)]));
        assert!(!cross(&a, &[Path::rect(10., 0., 10., 10.)]), "a shared edge is fine");
        assert!(!cross(&a, &[Path::rect(20., 0., 10., 10.)]));
    }
}
