//! Toolpath generation: from objects and steps to an efficient Job.
use crate::doc::*;
use crate::geom::*;
use crate::job::*;
use crate::raster::*;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug)]
pub struct Run {
    pub a: f64,
    pub b: f64,
    pub s: u16,
}

pub struct Row {
    pub v: f64,
    pub runs: Vec<Run>,
}

pub struct Cancelled;
type Res<T> = Result<T, Cancelled>;

/// `on_bed`: coordinates are real bed positions, so run-up moves must stay inside the machine.
pub fn build(prj: &Project, m: &Machine, on_bed: bool, cancel: &AtomicBool) -> Res<Job> {
    let mut job = Job::default();
    let mut steps: Vec<&Step> = prj.steps.iter().filter(|s| s.enabled).collect();
    steps.sort_by_key(|s| s.kind.order());
    for st in steps {
        let mut st = st.clone();
        st.sanitize();
        let objs: Vec<&Object> = prj.objects.iter().filter(|o| o.visible && o.step == st.id && o.xf.is_finite()).collect();
        if objs.is_empty() {
            continue;
        }
        job.event(Event::Step { name: st.name.clone(), kind: st.kind, dynamic: !prj.constant_power, air: st.air });
        if st.kind.is_raster() {
            engrave(&mut job, &objs, &st, m, on_bed, cancel)?;
        } else {
            if objs.iter().any(|o| o.is_picture()) {
                job.notes.push(format!("Pictures cannot be used with \"{}\". Switch them to Photo or Engrave.", st.name));
            }
            trace(&mut job, &objs, &st, m, cancel)?;
        }
    }
    job.finish(m);
    Ok(job)
}

pub fn power(pct: f64) -> u16 {
    (pct.clamp(0.0, 100.0) / 100.0 * FULL).round() as u16
}

/// Distance needed to reach engraving speed, so the burn itself happens at constant speed.
pub fn run_up(feed: f64, accel: f64) -> f64 {
    let v = feed / 60.0;
    (v * v / (2.0 * accel) * 1.05 + 0.2).min(15.0)
}

enum Item<'a> {
    Fill(Vec<(&'a Sub, &'a Affine)>),
    Pic(&'a Picture, &'a Adjust, &'a Affine),
}

fn engrave(job: &mut Job, objs: &[&Object], st: &Step, m: &Machine, on_bed: bool, cancel: &AtomicBool) -> Res<()> {
    let feed = st.speed.min(m.max_feed[0].max(m.max_feed[1]));
    // Two islands are swept together only when hopping the gap is quicker than turning around twice.
    let turn = 2.0 * (feed / 60.0) / m.accel[0];
    let gap = (turn * m.max_feed[0] / 60.0 * 0.7).clamp(2.0, 60.0);

    let mut items: Vec<(BBox, Item)> = vec![];
    let mut fills: Vec<(BBox, Vec<(&Sub, &Affine)>)> = vec![];
    for o in objs {
        match &o.shape {
            Shape::Picture(q, a) => items.push((o.bbox(), Item::Pic(q, a, &o.xf))),
            Shape::Vector(s) | Shape::Text(_, s) => {
                for sub in s.iter() {
                    let b = BBox::of(sub.fill_paths().iter().flat_map(|q| &q.pts).map(|q| o.xf.apply(*q)));
                    if !b.is_empty() {
                        fills.push((b, vec![(sub, &o.xf)]));
                    }
                }
            }
        }
    }
    for (b, v) in cluster(fills, gap) {
        items.push((b, Item::Fill(v)));
    }

    for _pass in 0..st.passes {
        let mut todo: Vec<&(BBox, Item)> = items.iter().collect();
        while !todo.is_empty() {
            let here = job.end();
            let (n, _) = todo
                .iter()
                .enumerate()
                .map(|(i, t)| (i, p(here.x.clamp(t.0.min.x, t.0.max.x), here.y.clamp(t.0.min.y, t.0.max.y)).dist(here)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            let (b, item) = todo.swap_remove(n);
            let axis = pick_axis(st, b, m, feed);
            let mut rows = match item {
                Item::Fill(v) => fill_rows(v, st, axis),
                Item::Pic(q, a, xf) => {
                    let Some(g) = render_picture(q, a, xf, st.interval, axis) else { continue };
                    if cancel.load(Ordering::Relaxed) {
                        return Err(Cancelled);
                    }
                    picture_rows(&g, a.tone, st, m, feed)
                }
            };
            trim_for_spot(&mut rows, m.spot, st.interval);
            sweep(job, rows, axis, feed, m, on_bed, cancel)?;
        }
        if st.z_step > 0.0 && m.has_z && _pass + 1 < st.passes {
            job.event(Event::Z(-st.z_step));
        }
    }
    if st.z_step > 0.0 && m.has_z && st.passes > 1 {
        job.event(Event::Z(st.z_step * (st.passes - 1) as f64));
    }
    Ok(())
}

/// Merge regions that overlap or sit within `gap` of each other sideways.
fn cluster<T>(mut v: Vec<(BBox, Vec<T>)>, gap: f64) -> Vec<(BBox, Vec<T>)> {
    if v.len() > 3000 {
        let b = v.iter().fold(BBox::EMPTY, |b, q| b.union(&q.0));
        return vec![(b, v.into_iter().flat_map(|q| q.1).collect())];
    }
    loop {
        let before = v.len();
        let mut out: Vec<(BBox, Vec<T>)> = vec![];
        for (b, items) in v {
            match out.iter_mut().find(|(o, _)| o.grow(gap, 0.2).intersects(&b)) {
                Some(o) => {
                    o.0 = o.0.union(&b);
                    o.1.extend(items);
                }
                None => out.push((b, items)),
            }
        }
        v = out;
        if v.len() == before {
            return v;
        }
    }
}

fn pick_axis(st: &Step, b: &BBox, m: &Machine, feed: f64) -> Axis {
    match st.scan {
        ScanDir::Horizontal => Axis::H,
        ScanDir::Vertical => Axis::V,
        ScanDir::Auto => {
            let t = |len: f64, across: f64, i: usize| {
                let v = feed.min(m.max_feed[i]) / 60.0;
                across / st.interval * (len / v + 2.0 * v / m.accel[i])
            };
            // Sideways sweeps move only the light laser head on most machines; prefer them unless clearly slower.
            if t(b.h(), b.w(), 1) * 1.2 < t(b.w(), b.h(), 0) { Axis::V } else { Axis::H }
        }
    }
}

fn fill_rows(subs: &[(&Sub, &Affine)], st: &Step, axis: Axis) -> Vec<Row> {
    let s = power(st.power);
    let r = fill_spans(subs.iter().copied(), st.interval, axis);
    r.rows
        .into_iter()
        .enumerate()
        .map(|(i, spans)| Row {
            v: row_v(r.first + i as i64, st.interval),
            runs: spans.into_iter().filter(|s| s.1 - s.0 > 0.01).map(|q| Run { a: q.0, b: q.1, s }).collect(),
        })
        .collect()
}

fn picture_rows(g: &Grid, tone: Tone, st: &Step, m: &Machine, feed: f64) -> Vec<Row> {
    let pitch = st.interval;
    let (lo, hi) = (st.power_min.min(st.power), st.power);
    let mut rows = Vec::with_capacity(g.nv);
    for (j, cells) in g.data.chunks(g.nu).enumerate() {
        let make = |tol: i32| {
            let mut runs: Vec<Run> = vec![];
            let mut i = 0;
            while i < cells.len() {
                let v = cells[i] as i32;
                let i0 = i;
                let (mut sum, mut mn, mut mx) = (0i64, v, v);
                while i < cells.len() && (cells[i] == 0) == (v == 0) {
                    let c = cells[i] as i32;
                    if c.max(mx) - c.min(mn) > tol {
                        break;
                    }
                    (mn, mx) = (mn.min(c), mx.max(c));
                    sum += c as i64;
                    i += 1;
                }
                if v > 0 {
                    let level = sum as f64 / (i - i0) as f64 / 255.0;
                    let s = power(if tone == Tone::Grayscale { lo + (hi - lo) * level } else { hi });
                    runs.push(Run { a: g.u0 + i0 as f64 * pitch, b: g.u0 + i as f64 * pitch, s });
                }
            }
            runs
        };
        let mut runs = make(3);
        if tone == Tone::Grayscale {
            // Merge almost-equal greys until the controller can keep up at full speed.
            for tol in [8, 16, 28] {
                if row_feed(&runs, feed, m) >= feed {
                    break;
                }
                runs = make(tol);
            }
        }
        rows.push(Row { v: row_v(g.first + j as i64, pitch), runs });
    }
    rows
}

/// The beam has a width: shorten each run a little so dark areas do not swallow the light gaps between dots.
fn trim_for_spot(rows: &mut [Row], spot: f64, pitch: f64) {
    let cut = ((spot - pitch * 0.5) * 0.5).clamp(0.0, pitch * 0.3);
    for run in rows.iter_mut().flat_map(|r| &mut r.runs) {
        if run.b - run.a > cut * 2.0 + 0.02 {
            run.a += cut;
            run.b -= cut;
        }
    }
}

/// Highest smooth speed for a row given how many commands per second the link and planner can take.
fn row_feed(runs: &[Run], feed: f64, m: &Machine) -> f64 {
    if runs.len() < 8 {
        return feed;
    }
    // About 11 bytes per command on the wire; an 8-bit GRBL plans roughly 1000 short moves per second.
    let rate = (m.baud as f64 / 10.0 / 11.0 * 0.92).min(if m.baud > 115200 { 3000.0 } else { 1000.0 });
    // Judge the busiest stretch, not the average: that is where stutter would show.
    let mut worst = f64::INFINITY;
    let n = 24.min(runs.len());
    for w in runs.windows(n) {
        let cmds: usize = 1 + w.windows(2).map(|q| if q[1].a - q[0].b > 0.005 { 2 } else { 1 }).sum::<usize>();
        worst = worst.min((w[n - 1].b - w[0].a) / cmds as f64);
    }
    feed.min(worst * rate * 60.0).max(feed * 0.1)
}

/// Emit rows back and forth: blank areas are skipped, long gaps are jumped at full travel speed.
pub fn sweep(job: &mut Job, mut rows: Vec<Row>, axis: Axis, feed: f64, m: &Machine, on_bed: bool, cancel: &AtomicBool) -> Res<()> {
    rows.retain(|r| !r.runs.is_empty());
    let ai = (axis == Axis::V) as usize;
    let feed = feed.min(m.max_feed[ai]);
    let over = run_up(feed, m.accel[ai]);
    let bed = if axis == Axis::H { m.bed_w } else { m.bed_h };
    let (_, v) = axis.uv(job.end());
    if let (Some(a), Some(b)) = (rows.first(), rows.last()) {
        if (a.v - v).abs() > (b.v - v).abs() {
            rows.reverse();
        }
    }
    for (n, row) in rows.into_iter().enumerate() {
        if n % 32 == 0 && cancel.load(Ordering::Relaxed) {
            return Err(Cancelled);
        }
        let f = row_feed(&row.runs, feed, m).floor();
        // Slower sweep, proportionally less power: the same energy lands on the material.
        let k = f / feed;
        let mut runs = row.runs;
        let (first, last) = (runs[0].a, runs[runs.len() - 1].b);
        let u = axis.uv(job.end()).0;
        let rev = !job.moves.is_empty() && (u - last).abs() < (u - first).abs();
        if rev {
            runs.reverse();
            runs.iter_mut().for_each(|r| std::mem::swap(&mut r.a, &mut r.b));
        }
        let shift = if rev { m.offset_at(f) } else { 0.0 };
        let sign = if rev { -1.0 } else { 1.0 };
        let clip = |edge: f64, want: f64| {
            if on_bed && (0.0..=bed).contains(&edge) { want.clamp(0.0, bed) } else { want }
        };
        // The correction for right-to-left sweeps must not push the head over the edge either.
        let at = |u: f64| {
            let v = u + shift;
            axis.xy(if on_bed && (0.0..=bed).contains(&u) { v.clamp(0.0, bed) } else { v }, row.v)
        };
        let mut pos: Option<f64> = None;
        for (i, r) in runs.iter().enumerate() {
            let jump = match pos {
                None => true,
                Some(q) => (r.a - q) * sign > 2.0 * over + 4.0,
            };
            if jump {
                if let Some(q) = pos {
                    job.push(at(clip(q, q + over * sign)), f, 0);
                }
                job.push(at(clip(r.a, r.a - over * sign)), f, RAPID);
                job.push(at(r.a), f, 0);
            } else if pos.is_some_and(|q| (r.a - q) * sign > 0.005) {
                job.push(at(r.a), f, 0);
            }
            job.push(at(r.b), f, (r.s as f64 * k).round() as u16);
            pos = Some(r.b);
            if i + 1 == runs.len() {
                job.push(at(clip(r.b, r.b + over * sign)), f, 0);
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- outlines

/// Grow parts and shrink holes by half the beam width. All outlines of a step are looked at together, because the hole
/// of a part may well be a separate object.
fn offset_kerf(paths: Vec<Path>, kerf: f64, cancel: &AtomicBool) -> Res<Vec<Path>> {
    use i_overlay::core::fill_rule::FillRule;
    use i_overlay::float::simplify::SimplifyShape;
    use i_overlay::mesh::float::outline::offset::OutlineOffset;
    use i_overlay::mesh::float::style::{LineJoin, OutlineStyle};
    let (closed, mut out): (Vec<Path>, Vec<Path>) = paths.into_iter().partition(|q| q.closed && q.pts.len() > 2);
    let boxes: Vec<BBox> = closed.iter().map(|q| q.bbox()).collect();
    for (i, q) in closed.iter().enumerate() {
        if i % 64 == 0 && cancel.load(Ordering::Relaxed) {
            return Err(Cancelled);
        }
        let around = match inner_point(q) {
            Some(c) => (0..closed.len()).filter(|j| *j != i && boxes[*j] != boxes[i] && boxes[*j].contains(&boxes[i]) && closed[*j].contains(c)).count(),
            None => 0,
        };
        // Inside an odd number of others: a hole.
        let d = if around % 2 == 1 { -kerf / 2.0 } else { kerf / 2.0 };
        let style = OutlineStyle::new(d).line_join(LineJoin::Miter(0.35));
        let shape: Vec<[f64; 2]> = q.pts.iter().map(|v| [v.x, v.y]).collect();
        for s in shape.simplify_shape(FillRule::NonZero) {
            for contour in s.outline(&style).into_iter().flatten() {
                out.push(Path::new(contour.into_iter().map(|c| p(c[0], c[1])).collect(), true));
            }
        }
    }
    Ok(out)
}

/// A point just inside a closed outline, beside the middle of its longest edge.
fn inner_point(q: &Path) -> Option<P> {
    let (a, b) = q.edges().max_by(|x, y| x.0.dist(x.1).total_cmp(&y.0.dist(y.1)))?;
    let l = a.dist(b);
    let n = p((a.y - b.y) / l * 1e-4, (b.x - a.x) / l * 1e-4);
    let c = a.lerp(b, 0.5);
    [c + n, c - n].into_iter().find(|c| q.contains(*c))
}

fn trace(job: &mut Job, objs: &[&Object], st: &Step, m: &Machine, cancel: &AtomicBool) -> Res<()> {
    let mut paths: Vec<Path> = vec![];
    for o in objs {
        let Some(subs) = o.shape.subs() else { continue };
        paths.extend(subs.iter().filter(|s| !s.erase || st.kind == OpKind::Cut).flat_map(|s| &s.paths).map(|q| q.transformed(&o.xf).simplified(0.01)));
    }
    if st.kerf > 0.005 {
        paths = offset_kerf(join_paths(paths, 0.01), st.kerf, cancel)?;
    }
    // Shared edges between objects are cut once.
    let paths = order_paths(join_paths(paths, 0.01), job.end(), cancel)?;
    let feed = st.speed.min(m.max_feed[0].max(m.max_feed[1]));
    let s = power(st.power);
    let lowers = st.z_step > 0.0 && m.has_z;
    for pass in 0..st.passes {
        // A single outline runs straight on into its next pass, which already covers the closing point.
        let flows = paths.len() == 1 && pass + 1 < st.passes && !lowers;
        for q in &paths {
            follow(job, q, feed, s, st.tabs, st.tab_width, if flows { 0.0 } else { st.overcut });
        }
        if st.z_step > 0.0 && m.has_z && pass + 1 < st.passes {
            job.event(Event::Z(-st.z_step));
        }
    }
    if st.z_step > 0.0 && m.has_z && st.passes > 1 {
        job.event(Event::Z(st.z_step * (st.passes - 1) as f64));
    }
    Ok(())
}

/// `over`: how far to go on past the closing point of a closed path, at most one more lap.
pub fn follow(job: &mut Job, q: &Path, feed: f64, s: u16, tabs: u32, tab_w: f64, over: f64) {
    let Some(start) = q.pts.first() else { return };
    if job.moves.is_empty() || job.end().dist(*start) > 0.002 {
        job.push(*start, feed, RAPID);
    }
    let total = q.len();
    let gaps: Vec<(f64, f64)> = if q.closed && tabs > 0 && total > tab_w * tabs as f64 * 4.0 {
        (0..tabs).map(|i| (i as f64 + 0.5) / tabs as f64 * total).map(|c| (c - tab_w / 2.0, c + tab_w / 2.0)).collect()
    } else {
        vec![]
    };
    // The whole path, back to its first point, and then the overcut. Holding tabs stay uncut in both.
    for until in [f64::INFINITY, if q.closed { over.min(total) } else { 0.0 }] {
        let mut at = 0.0;
        for (a, b) in q.edges() {
            if until - at < 0.001 {
                break;
            }
            let l = a.dist(b);
            let end = (at + l).min(until);
            let mut marks: Vec<f64> = gaps.iter().flat_map(|g| [g.0, g.1]).filter(|t| *t > at + 1e-6 && *t < end - 1e-6).collect();
            marks.push(end);
            let mut from = at;
            for t in marks {
                let mid = (from + t) / 2.0;
                let off = gaps.iter().any(|g| mid > g.0 && mid < g.1);
                job.push(a.lerp(b, if l > 0.0 { (t - at) / l } else { 1.0 }), feed, if off { 0 } else { s });
                from = t;
            }
            at += l;
        }
    }
}

/// Inside before outside, then always the nearest path, entering closed shapes at their nearest corner.
fn order_paths(mut paths: Vec<Path>, start: P, cancel: &AtomicBool) -> Res<Vec<Path>> {
    let n = paths.len();
    let boxes: Vec<BBox> = paths.iter().map(|q| q.bbox()).collect();
    let mut waiting = vec![0u32; n]; // shapes inside this one that are still to be cut
    let mut parents: Vec<Vec<u32>> = vec![vec![]; n];
    if n <= 20_000 {
        for o in 0..n {
            if !paths[o].closed {
                continue;
            }
            if o % 64 == 0 && cancel.load(Ordering::Relaxed) {
                return Err(Cancelled);
            }
            for i in 0..n {
                if i != o && boxes[o].contains(&boxes[i]) && boxes[o] != boxes[i] && paths[o].contains(paths[i].pts[0]) {
                    waiting[o] += 1;
                    parents[i].push(o as u32);
                }
            }
        }
    }
    let mut left: Vec<usize> = (0..n).collect();
    let mut out = Vec::with_capacity(n);
    let mut here = start;
    while !left.is_empty() {
        if out.len() % 64 == 0 && cancel.load(Ordering::Relaxed) {
            return Err(Cancelled);
        }
        let mut best = (f64::INFINITY, 0);
        for (k, &i) in left.iter().enumerate() {
            if waiting[i] > 0 {
                continue;
            }
            let q = &paths[i];
            let d = if q.closed {
                let b = &boxes[i];
                p(here.x.clamp(b.min.x, b.max.x), here.y.clamp(b.min.y, b.max.y)).dist(here)
            } else {
                q.pts[0].dist(here).min(q.pts[q.pts.len() - 1].dist(here))
            };
            if d < best.0 {
                best = (d, k);
            }
        }
        let i = left.swap_remove(best.1);
        for &o in &parents[i] {
            waiting[o as usize] = waiting[o as usize].saturating_sub(1);
        }
        let mut q = std::mem::take(&mut paths[i]);
        if q.closed {
            let k = (0..q.pts.len()).min_by(|a, b| q.pts[*a].dist(here).total_cmp(&q.pts[*b].dist(here))).unwrap_or(0);
            q.pts.rotate_left(k);
            here = q.pts[0];
        } else {
            if q.pts[q.pts.len() - 1].dist(here) < q.pts[0].dist(here) {
                q.pts.reverse();
            }
            here = q.pts[q.pts.len() - 1];
        }
        out.push(q);
    }
    Ok(out)
}
