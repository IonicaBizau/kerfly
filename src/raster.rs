//! Turning shapes and pictures into rows of burn intensity.
use crate::doc::*;
use crate::geom::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis {
    H,
    V,
}

impl Axis {
    /// (along the sweep, across the sweep)
    pub fn uv(self, q: P) -> (f64, f64) {
        if self == Axis::H { (q.x, q.y) } else { (q.y, q.x) }
    }
    pub fn xy(self, u: f64, v: f64) -> P {
        if self == Axis::H { p(u, v) } else { p(v, u) }
    }
}

pub fn row_v(k: i64, pitch: f64) -> f64 {
    (k as f64 + 0.5) * pitch
}

pub type Span = (f64, f64);

pub struct SpanRows {
    pub first: i64,
    pub rows: Vec<Vec<Span>>,
}

/// Exact scanline fill of a painter's stack: dark shapes add, white shapes remove.
pub fn fill_spans<'a>(subs: impl Iterator<Item = (&'a Sub, &'a Affine)> + Clone, pitch: f64, axis: Axis) -> SpanRows {
    let mut b = BBox::EMPTY;
    for (s, t) in subs.clone() {
        for q in s.fill_paths().iter().flat_map(|q| &q.pts) {
            let (u, v) = axis.uv(t.apply(*q));
            b.add(p(u, v));
        }
    }
    if b.is_empty() {
        return SpanRows { first: 0, rows: vec![] };
    }
    let first = (b.min.y / pitch).floor() as i64;
    let last = (b.max.y / pitch).ceil() as i64;
    let mut rows: Vec<Vec<Span>> = vec![vec![]; (last - first + 1).clamp(0, 200_000) as usize];
    let mut hits: Vec<(u32, f64, i32)> = vec![];
    for (s, t) in subs {
        hits.clear();
        for q in s.fill_paths() {
            let n = q.pts.len();
            if n < 2 {
                continue;
            }
            let mut a = axis.uv(t.apply(q.pts[n - 1]));
            for i in 0..n {
                let c = axis.uv(t.apply(q.pts[i]));
                let (lo, hi, dir) = if a.1 < c.1 { (a, c, 1) } else { (c, a, -1) };
                // Rows whose centre lies in [lo, hi)
                let k0 = (lo.1 / pitch - 0.5).ceil() as i64;
                let k1 = (hi.1 / pitch - 0.5).ceil() as i64;
                for k in k0..k1 {
                    let f = (row_v(k, pitch) - lo.1) / (hi.1 - lo.1);
                    hits.push(((k - first) as u32, lo.0 + (hi.0 - lo.0) * f, dir));
                }
                a = c;
            }
        }
        hits.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut i = 0;
        while i < hits.len() {
            let r = hits[i].0;
            let (mut wind, mut start) = (0, 0.0);
            let mut spans: Vec<Span> = vec![];
            while i < hits.len() && hits[i].0 == r {
                let was = if s.even_odd { wind & 1 != 0 } else { wind != 0 };
                wind += hits[i].2;
                let is = if s.even_odd { wind & 1 != 0 } else { wind != 0 };
                if !was && is {
                    start = hits[i].1;
                } else if was && !is && hits[i].1 > start {
                    spans.push((start, hits[i].1));
                }
                i += 1;
            }
            if let Some(row) = rows.get_mut(r as usize) {
                if s.erase { subtract(row, &spans) } else { unite(row, spans) }
            }
        }
    }
    SpanRows { first, rows }
}

fn unite(row: &mut Vec<Span>, add: Vec<Span>) {
    if row.is_empty() {
        *row = add;
        return;
    }
    row.extend(add);
    row.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Span> = Vec::with_capacity(row.len());
    for s in row.drain(..) {
        match out.last_mut() {
            Some(l) if s.0 <= l.1 => l.1 = l.1.max(s.1),
            _ => out.push(s),
        }
    }
    *row = out;
}

fn subtract(row: &mut Vec<Span>, cut: &[Span]) {
    for c in cut {
        let mut out = Vec::with_capacity(row.len() + 1);
        for s in row.drain(..) {
            if c.1 <= s.0 || c.0 >= s.1 {
                out.push(s);
                continue;
            }
            if c.0 > s.0 {
                out.push((s.0, c.0));
            }
            if c.1 < s.1 {
                out.push((c.1, s.1));
            }
        }
        *row = out;
    }
}

/// Burn intensity per cell: 0 = untouched, 255 = darkest.
pub struct Grid {
    pub u0: f64,
    pub first: i64,
    pub nu: usize,
    pub nv: usize,
    pub data: Vec<u8>,
}

/// Brightness → brightness lookup for the picture controls.
pub fn tone_curve(pic: &Picture, a: &Adjust) -> [u8; 256] {
    let (mut lo, mut hi) = (0.0f32, 255.0f32);
    if a.auto_levels {
        let mut hist = [0usize; 256];
        let step = (pic.luma.len() / 200_000).max(1);
        pic.luma.iter().step_by(step).for_each(|v| hist[*v as usize] += 1);
        let total: usize = hist.iter().sum();
        let find = |mut it: Box<dyn Iterator<Item = usize>>| {
            let mut n = 0;
            it.find(|i| {
                n += hist[*i];
                n * 200 > total
            })
        };
        lo = find(Box::new(0..256)).unwrap_or(0) as f32;
        hi = find(Box::new((0..256).rev())).unwrap_or(255) as f32;
        if hi - lo < 16.0 {
            (lo, hi) = (0.0, 255.0);
        }
    }
    let k = if a.contrast >= 0.0 { 1.0 + a.contrast / 100.0 * 3.0 } else { 1.0 + a.contrast / 100.0 };
    std::array::from_fn(|i| {
        let mut v = ((i as f32 - lo) / (hi - lo)).clamp(0.0, 1.0);
        v = v.powf(1.0 / a.gamma.clamp(0.1, 10.0));
        v = (v - 0.5) * k + 0.5 + a.brightness / 100.0;
        if a.invert {
            v = 1.0 - v;
        }
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    })
}

/// Area-averaging reduction, so fine detail turns into the right grey instead of noise.
fn shrink(src: &[u8], w: usize, h: usize, nw: usize, nh: usize) -> Vec<u8> {
    let img: image::ImageBuffer<image::Luma<u8>, &[u8]> = image::ImageBuffer::from_raw(w as u32, h as u32, src).expect("size matches");
    image::imageops::resize(&img, nw as u32, nh as u32, image::imageops::FilterType::Triangle).into_raw()
}

fn sharpen(v: &mut Vec<u8>, w: usize, h: usize, amount: f32) {
    if amount <= 0.01 || w < 3 || h < 3 {
        return;
    }
    let src = v.clone();
    let k = (amount * 256.0) as i32;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let i = y * w + x;
            let s = |o: usize| src[o] as i32;
            let blur = (s(i - w - 1) + s(i - w + 1) + s(i + w - 1) + s(i + w + 1) + 2 * (s(i - w) + s(i + w) + s(i - 1) + s(i + 1)) + 4 * s(i)) / 16;
            v[i] = (s(i) + (((s(i) - blur) * k) >> 7)).clamp(0, 255) as u8;
        }
    }
}

/// Resample a placed picture onto the laser's own grid, then apply the chosen tone method.
pub fn render_picture(pic: &Picture, adj: &Adjust, xf: &Affine, pitch: f64, axis: Axis) -> Option<Grid> {
    let bx = BBox::of(BBox::new(p(0.0, 0.0), p(pic.w as f64, pic.h as f64)).corners().map(|c| {
        let (u, v) = axis.uv(xf.apply(c));
        p(u, v)
    }));
    let first = (bx.min.y / pitch).round() as i64;
    let (nu, nv) = ((bx.w() / pitch).round() as usize, (bx.h() / pitch).round() as usize);
    if nu == 0 || nv == 0 || nu.checked_mul(nv)? > 400_000_000 {
        return None;
    }
    let curve = tone_curve(pic, adj);
    let mut src: Vec<u8> = pic.luma.iter().map(|v| curve[*v as usize]).collect();
    let want = |n: usize, scale: f64| ((n as f64 * scale / pitch).round() as usize).clamp(1, n);
    let (w, h) = (want(pic.w, xf.scale_x()), want(pic.h, xf.scale_y()));
    if w < pic.w || h < pic.h {
        src = shrink(&src, pic.w, pic.h, w, h);
    }
    if adj.tone != Tone::LineArt {
        sharpen(&mut src, w, h, adj.sharpen);
    }
    // grid cell -> mm -> picture-local -> pixel (row 0 on top)
    let inv = xf.inverse()?.then(Affine { a: w as f64 / pic.w as f64, b: 0.0, c: 0.0, d: -(h as f64) / pic.h as f64, e: 0.0, f: h as f64 });
    let mut data = vec![0u8; nu * nv];
    let du = inv.apply(axis.xy(pitch, 0.0)) - inv.apply(p(0.0, 0.0));
    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(8);
    let chunk = nv.div_ceil(workers).max(1);
    let sample_rows = |j0: usize, rows: &mut [u8]| {
        for (j, row) in rows.chunks_mut(nu).enumerate() {
            let q0 = inv.apply(axis.xy(bx.min.x + pitch * 0.5, row_v(first + (j0 + j) as i64, pitch)));
            for (i, cell) in row.iter_mut().enumerate() {
                let (x, y) = (q0.x + du.x * i as f64 - 0.5, q0.y + du.y * i as f64 - 0.5);
                if x < -0.5 || y < -0.5 || x > w as f64 - 0.5 || y > h as f64 - 0.5 {
                    continue;
                }
                let (x, y) = (x.max(0.0), y.max(0.0));
                let (x0, y0) = (x as usize, y as usize);
                let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
                let (fx, fy) = ((x - x0 as f64) as f32, (y - y0 as f64) as f32);
                let g = |x: usize, y: usize| src[y * w + x] as f32;
                let a = g(x0, y0) + (g(x1, y0) - g(x0, y0)) * fx;
                let b = g(x0, y1) + (g(x1, y1) - g(x0, y1)) * fx;
                *cell = 255 - (a + (b - a) * fy).round() as u8;
            }
        }
    };
    std::thread::scope(|s| {
        for (n, part) in data.chunks_mut(chunk * nu).enumerate() {
            let f = &sample_rows;
            s.spawn(move || f(n * chunk, part));
        }
    });
    match adj.tone {
        Tone::Photo => diffuse(&mut data, nu, JARVIS, 48),
        Tone::Fine => diffuse(&mut data, nu, FLOYD, 16),
        Tone::Dots => dots(&mut data, nu),
        Tone::LineArt => data.iter_mut().for_each(|v| *v = if 255 - *v < adj.threshold { 255 } else { 0 }),
        Tone::Grayscale => data.iter_mut().filter(|v| **v < 5).for_each(|v| *v = 0),
    }
    Some(Grid { u0: bx.min.x, first, nu, nv, data })
}

type Kernel = &'static [(i32, usize, i32)];
const FLOYD: Kernel = &[(1, 0, 7), (-1, 1, 3), (0, 1, 5), (1, 1, 1)];
const JARVIS: Kernel =
    &[(1, 0, 7), (2, 0, 5), (-2, 1, 3), (-1, 1, 5), (0, 1, 7), (1, 1, 5), (2, 1, 3), (-2, 2, 1), (-1, 2, 3), (0, 2, 5), (1, 2, 3), (2, 2, 1)];

/// Serpentine error diffusion. Clean white stays perfectly clean: no stray specks, no wasted sweeps.
fn diffuse(data: &mut [u8], w: usize, kernel: Kernel, div: i32) {
    const PAD: usize = 2;
    let mut err = vec![vec![0i32; w + 2 * PAD]; 3];
    for (y, row) in data.chunks_mut(w).enumerate() {
        let rev = y % 2 == 1;
        for n in 0..w {
            let x = if rev { w - 1 - n } else { n };
            if row[x] < 4 {
                row[x] = 0;
                continue;
            }
            let v = row[x] as i32 + err[0][x + PAD] / div;
            let on = v >= 128;
            row[x] = if on { 255 } else { 0 };
            let e = v - if on { 255 } else { 0 };
            for (dx, dy, k) in kernel {
                let dx = if rev { -dx } else { *dx };
                err[*dy][(x as i32 + dx + PAD as i32) as usize] += e * k;
            }
        }
        err.rotate_left(1);
        err[2].fill(0);
    }
}

fn dots(data: &mut [u8], w: usize) {
    const N: usize = 1024;
    let f = std::f32::consts::TAU / 7.0;
    let wave = |a: f32, b: f32| 0.5 + 0.25 * (a.cos() + b.cos());
    // Even out the wave's own distribution so 40 % grey really covers 40 % of the area.
    let mut cdf = [0f32; N + 1];
    for i in 0..128 * 128 {
        let k = std::f32::consts::TAU / 128.0;
        cdf[(wave((i % 128) as f32 * k, (i / 128) as f32 * k) * (N as f32 - 1.0)) as usize + 1] += 1.0 / 16384.0;
    }
    for i in 0..N {
        cdf[i + 1] += cdf[i];
    }
    for (y, row) in data.chunks_mut(w).enumerate() {
        for (x, v) in row.iter_mut().enumerate() {
            let (a, b) = ((x as f32 + y as f32) * f * 0.7071, (x as f32 - y as f32) * f * 0.7071);
            let t = cdf[(wave(a, b) * (N as f32 - 1.0)) as usize + 1];
            *v = if *v > 3 && *v as f32 / 255.0 >= t { 255 } else { 0 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fill_respects_holes_and_white_paint() {
        let sq = |x: f64, s: f64, erase| Sub { paths: vec![Path::rect(x, x, s, s)], erase, ..Default::default() };
        let (subs, id) = ([sq(0.0, 10.0, false), sq(4.0, 2.0, true)], Affine::IDENTITY);
        let r = fill_spans(subs.iter().map(|s| (s, &id)), 0.1, Axis::H);
        let area: f64 = r.rows.iter().flatten().map(|s| (s.1 - s.0) * 0.1).sum();
        assert!((area - 96.0).abs() < 0.2, "{area}");
    }
    #[test]
    fn dithering_keeps_average_tone_and_clean_white() {
        for tone in [Tone::Photo, Tone::Fine, Tone::Dots] {
            for level in [64u8, 128, 192] {
                let pic = Picture { w: 200, h: 200, luma: vec![level; 40_000] };
                let adj = Adjust { tone, auto_levels: false, sharpen: 0.0, ..Default::default() };
                let g = render_picture(&pic, &adj, &Affine::scale(0.1, 0.1), 0.1, Axis::H).unwrap();
                let avg = g.data.iter().map(|v| *v as f64).sum::<f64>() / g.data.len() as f64;
                assert!((avg - (255 - level) as f64).abs() < 10.0, "{tone:?} {level} {avg}");
            }
        }
        let white = Picture { w: 50, h: 50, luma: vec![255; 2500] };
        let g = render_picture(&white, &Adjust::default(), &Affine::scale(0.1, 0.1), 0.1, Axis::V).unwrap();
        assert!(g.data.iter().all(|v| *v == 0));
    }
    #[test]
    fn picture_is_not_mirrored() {
        let mut luma = vec![255; 100];
        luma[0] = 0; // top-left pixel
        let pic = Picture { w: 10, h: 10, luma };
        let adj = Adjust { tone: Tone::LineArt, auto_levels: false, ..Default::default() };
        for ax in [Axis::H, Axis::V] {
            let g = render_picture(&pic, &adj, &Affine::IDENTITY, 1.0, ax).unwrap();
            let i = g.data.iter().position(|v| *v == 255).unwrap();
            let q = ax.xy(g.u0 + (i % g.nu) as f64 + 0.5, row_v(g.first + (i / g.nu) as i64, 1.0));
            assert_eq!((q.x, q.y), (0.5, 9.5));
        }
    }
}
