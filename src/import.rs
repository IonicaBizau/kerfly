//! Opening drawings and pictures. Everything here runs on a worker thread behind catch_unwind.
use crate::doc::*;
use crate::geom::*;
use std::sync::{Arc, LazyLock};
use usvg::fontdb;
use usvg::tiny_skia_path::{PathSegment, Transform};

pub struct Imported {
    /// Objects positioned with their lower-left corner at 0,0. `step` holds an OpKind order placeholder.
    pub objects: Vec<(OpKind, Object)>,
    pub notes: Vec<String>,
}

/// Pictures above this are scaled down; more pixels than the laser can resolve only waste memory.
const MAX_SIDE: u32 = 6000;
const MM_PER_PX: f64 = 25.4 / 96.0;

static FONTS: LazyLock<Arc<fontdb::Database>> = LazyLock::new(|| {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    Arc::new(db)
});

pub fn font_families() -> Vec<String> {
    let mut v: Vec<String> =
        FONTS.faces().filter_map(|f| f.families.first().map(|n| n.0.clone())).filter(|n| !n.starts_with('.')).collect();
    v.sort_by_key(|s| s.to_lowercase());
    v.dedup();
    v
}

pub fn default_font() -> String {
    let have = font_families();
    ["Arial", "Segoe UI", "Helvetica", "DejaVu Sans", "Liberation Sans", "Noto Sans"]
        .iter()
        .find(|n| have.iter().any(|h| h == *n))
        .map(|s| s.to_string())
        .or_else(|| have.first().cloned())
        .unwrap_or_default()
}

pub fn open(path: &std::path::Path) -> Result<Imported, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let name = path.file_stem().and_then(|e| e.to_str()).unwrap_or("Drawing").to_string();
    let size = std::fs::metadata(path).map_err(|e| format!("Could not open the file: {e}"))?.len();
    if size > 400_000_000 {
        return Err("This file is larger than 400 MB. Please make a smaller version first.".into());
    }
    let data = std::fs::read(path).map_err(|e| format!("Could not open the file: {e}"))?;
    match ext.as_str() {
        "svg" | "svgz" => svg(&data, &name, path.parent()),
        "dxf" => dxf(&String::from_utf8_lossy(&data), &name),
        "ai" | "pdf" | "eps" | "cdr" | "lbrn" | "lbrn2" => {
            Err(format!("Kerfly cannot read .{ext} files yet. Export the drawing as SVG and open that instead."))
        }
        _ => picture(&data, &name),
    }
}

pub fn picture(data: &[u8], name: &str) -> Result<Imported, String> {
    let pic = decode_picture(data)?;
    // A sensible starting size: 254 dpi (0.1 mm per pixel), kept between 20 and 150 mm.
    let long = pic.w.max(pic.h) as f64;
    let mm = (long * 0.1).clamp(20.0, 150.0) / long;
    let adjust = Adjust { tone: guess_tone(&pic), ..Default::default() };
    let kind = if adjust.tone == Tone::LineArt { OpKind::Engrave } else { OpKind::Photo };
    let o = Object::new(name, 0, Affine::scale(mm, mm), Shape::Picture(Arc::new(pic), adjust));
    Ok(Imported { objects: vec![(kind, o)], notes: vec![] })
}

/// Mostly pure black and white means a logo; anything else is treated as a photo.
fn guess_tone(q: &Picture) -> Tone {
    let step = (q.luma.len() / 50_000).max(1);
    let (mut n, mut mid) = (0usize, 0usize);
    for v in q.luma.iter().step_by(step) {
        n += 1;
        mid += (40..216).contains(v) as usize;
    }
    if mid * 100 < n * 8 { Tone::LineArt } else { Tone::Photo }
}

pub fn decode_picture(data: &[u8]) -> Result<Picture, String> {
    use image::ImageDecoder;
    let bad = |e: image::ImageError| format!("This picture could not be read ({e})");
    let mut rd = image::ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .map_err(|e| format!("This picture could not be read ({e})"))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(30_000);
    limits.max_image_height = Some(30_000);
    limits.max_alloc = Some(1 << 30);
    rd.limits(limits);
    let mut dec = rd.into_decoder().map_err(bad)?;
    let orient = dec.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = image::DynamicImage::from_decoder(dec).map_err(bad)?;
    img.apply_orientation(orient); // phone photos are usually stored sideways
    if img.width().max(img.height()) > MAX_SIDE {
        img = img.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Triangle);
    }
    if img.width() == 0 || img.height() == 0 {
        return Err("This picture is empty".into());
    }
    let (w, h) = (img.width() as usize, img.height() as usize);
    let luma = if img.color().has_alpha() {
        img.to_luma_alpha8().pixels().map(|q| ((q.0[0] as u32 * q.0[1] as u32 + 255 * (255 - q.0[1] as u32)) / 255) as u8).collect()
    } else {
        img.into_luma8().into_raw()
    };
    Ok(Picture { w, h, luma })
}

fn flatten(data: &usvg::tiny_skia_path::Path, t: Transform, flip_h: f64) -> Vec<Path> {
    let map = |q: usvg::tiny_skia_path::Point| {
        let mut q = q;
        t.map_point(&mut q);
        p(q.x as f64 * MM_PER_PX, flip_h - q.y as f64 * MM_PER_PX)
    };
    let mut out: Vec<Path> = vec![];
    let mut cur = Path::default();
    let push = |cur: &mut Path, out: &mut Vec<Path>| {
        let c = std::mem::take(cur);
        if c.pts.len() > 1 && c.pts.iter().all(|q| q.x.is_finite() && q.y.is_finite()) {
            out.push(c);
        }
    };
    const TOL: f64 = 0.01;
    for s in data.segments() {
        match s {
            PathSegment::MoveTo(a) => {
                push(&mut cur, &mut out);
                cur.pts.push(map(a));
            }
            PathSegment::LineTo(a) => cur.pts.push(map(a)),
            PathSegment::QuadTo(b, c) => {
                let a = *cur.pts.last().unwrap_or(&p(0.0, 0.0));
                let (b, c) = (map(b), map(c));
                cubic(&mut cur.pts, a, a.lerp(b, 2.0 / 3.0), c.lerp(b, 2.0 / 3.0), c, TOL);
            }
            PathSegment::CubicTo(b, c, d) => {
                let a = *cur.pts.last().unwrap_or(&p(0.0, 0.0));
                cubic(&mut cur.pts, a, map(b), map(c), map(d), TOL);
            }
            PathSegment::Close => {
                cur.closed = true;
                if cur.pts.len() > 2 && cur.pts[0].dist(*cur.pts.last().unwrap()) < 1e-6 {
                    cur.pts.pop();
                }
                let start = cur.pts.first().copied();
                push(&mut cur, &mut out);
                cur.pts.extend(start);
            }
        }
    }
    push(&mut cur, &mut out);
    out
}

#[derive(Default)]
struct SvgWalk {
    subs: [Vec<Sub>; 4], // indexed by OpKind::order
    pics: Vec<Object>,
    clipped: bool,
    h: f64,
}

fn luminance(paint: &usvg::Paint, opacity: f32) -> f32 {
    let l = |c: usvg::Color| (0.299 * c.red as f32 + 0.587 * c.green as f32 + 0.114 * c.blue as f32) / 255.0;
    let v = match paint {
        usvg::Paint::Color(c) => l(*c),
        _ => 0.4,
    };
    1.0 - (1.0 - v) * opacity
}

fn walk(g: &usvg::Group, w: &mut SvgWalk) {
    w.clipped |= g.clip_path().is_some() || g.mask().is_some();
    for n in g.children() {
        match n {
            usvg::Node::Group(g) => walk(g, w),
            usvg::Node::Path(q) if q.is_visible() => {
                let t = q.abs_transform();
                let paths = flatten(q.data(), t, w.h);
                if paths.is_empty() {
                    continue;
                }
                if let Some(f) = q.fill() {
                    let erase = luminance(f.paint(), f.opacity().get()) > 0.97;
                    let list = &mut w.subs[OpKind::Engrave.order() as usize];
                    let sub = Sub { paths: paths.clone(), even_odd: f.rule() == usvg::FillRule::EvenOdd, erase, ink: None };
                    // White paint only matters when it covers something.
                    if !erase || list.iter().any(|s| s.bbox().intersects(&sub.bbox())) {
                        list.push(sub);
                    }
                }
                if let Some(s) = q.stroke() {
                    if luminance(s.paint(), s.opacity().get()) > 0.97 || (q.fill().is_some() && s.width().get() < 0.01) {
                        continue;
                    }
                    let scale = (t.sx * t.sy - t.kx * t.ky).abs().sqrt();
                    let width = s.width().get() as f64 * scale as f64 * MM_PER_PX;
                    let ink = (width >= 0.3)
                        .then(|| q.data().stroke(&s.to_tiny_skia(), 2.0))
                        .flatten()
                        .map(|o| flatten(&o, t, w.h));
                    let kind = match (q.fill().is_some(), s.paint()) {
                        // An outline around a filled shape is part of the artwork.
                        (true, _) if ink.is_some() => OpKind::Engrave,
                        // Blue and green lines are a common convention for "mark, do not cut".
                        (_, usvg::Paint::Color(c)) if c.red < 100 && (c.blue > 150 || c.green > 150) => OpKind::Score,
                        _ => OpKind::Cut,
                    };
                    w.subs[kind.order() as usize].push(Sub { paths, even_odd: false, erase: false, ink });
                }
            }
            usvg::Node::Path(_) => {}
            usvg::Node::Image(im) if im.is_visible() => {
                let raw = match im.kind() {
                    usvg::ImageKind::JPEG(d) | usvg::ImageKind::PNG(d) | usvg::ImageKind::GIF(d) | usvg::ImageKind::WEBP(d) => d,
                    usvg::ImageKind::SVG(_) => continue,
                };
                let Ok(pic) = decode_picture(raw) else { continue };
                let t = im.abs_transform();
                let (sw, sh) = (im.size().width() as f64, im.size().height() as f64);
                // picture-local (y up) -> svg image pixels (y down) -> page -> mm (y up)
                let xf = Affine { a: sw / pic.w as f64, b: 0.0, c: 0.0, d: -sh / pic.h as f64, e: 0.0, f: sh }
                    .then(Affine { a: t.sx as f64, b: t.ky as f64, c: t.kx as f64, d: t.sy as f64, e: t.tx as f64, f: t.ty as f64 })
                    .then(Affine { a: MM_PER_PX, b: 0.0, c: 0.0, d: -MM_PER_PX, e: 0.0, f: w.h });
                let adj = Adjust { tone: guess_tone(&pic), ..Default::default() };
                w.pics.push(Object::new("Picture", 0, xf, Shape::Picture(Arc::new(pic), adj)));
            }
            usvg::Node::Image(_) => {}
            usvg::Node::Text(t) => walk(t.flattened(), w),
        }
    }
}

fn parse_svg(data: &[u8], dir: Option<&std::path::Path>) -> Result<SvgWalk, String> {
    let fonts = usvg::FontdbResolver::new(|| FONTS.clone());
    let opt = usvg::Options { resources_dir: dir.map(|d| d.to_path_buf()), font_family: default_font_cached(), ..Default::default() };
    let res = usvg::Resolvers { font: &fonts, ..Default::default() };
    let tree = usvg::Tree::from_data(data, &opt, &res).map_err(|e| format!("This SVG could not be read ({e})"))?;
    let mut w = SvgWalk { h: tree.size().height() as f64 * MM_PER_PX, ..Default::default() };
    walk(tree.root(), &mut w);
    Ok(w)
}

fn default_font_cached() -> String {
    static F: LazyLock<String> = LazyLock::new(default_font);
    F.clone()
}

pub fn svg(data: &[u8], name: &str, dir: Option<&std::path::Path>) -> Result<Imported, String> {
    let w = parse_svg(data, dir)?;
    let mut notes = vec![];
    if w.clipped {
        notes.push("This drawing uses clipping or masks, which are ignored. Check the preview before burning.".into());
    }
    let mut objects: Vec<(OpKind, Object)> = w.pics.into_iter().map(|o| (OpKind::Photo, o)).collect();
    for kind in [OpKind::Engrave, OpKind::Score, OpKind::Cut] {
        let mut subs = w.subs[kind.order() as usize].clone();
        if subs.is_empty() {
            continue;
        }
        if !kind.is_raster() {
            subs = merge_lines(subs);
        }
        let label = if kind == OpKind::Engrave { name.to_string() } else { format!("{name} ({})", kind.label().to_lowercase()) };
        objects.push((kind, Object::new(label, 0, Affine::IDENTITY, Shape::Vector(Arc::new(subs)))));
    }
    finish(objects, notes)
}

/// Stitch loose segments across a line drawing so boxes become closed shapes.
fn merge_lines(subs: Vec<Sub>) -> Vec<Sub> {
    let (thick, thin): (Vec<Sub>, Vec<Sub>) = subs.into_iter().partition(|s| s.ink.is_some());
    let mut out = thick;
    let joined = join_paths(thin.into_iter().flat_map(|s| s.paths).collect(), 0.02);
    out.extend(group_nested(joined));
    out
}

/// One Sub per outer contour together with everything inside it, so "break apart" gives usable parts.
fn group_nested(paths: Vec<Path>) -> Vec<Sub> {
    if paths.len() > 3000 {
        return vec![Sub { paths, even_odd: true, ..Default::default() }];
    }
    let boxes: Vec<BBox> = paths.iter().map(|q| q.bbox()).collect();
    let mut order: Vec<usize> = (0..paths.len()).collect();
    order.sort_by(|a, b| (boxes[*b].w() * boxes[*b].h()).total_cmp(&(boxes[*a].w() * boxes[*a].h())));
    let mut roots: Vec<(usize, Sub)> = vec![];
    for i in order {
        let hit = roots.iter_mut().find(|(r, _)| paths[*r].closed && boxes[*r].contains(&boxes[i]) && paths[*r].contains(paths[i].pts[0]));
        match hit {
            Some((_, s)) => s.paths.push(paths[i].clone()),
            None => roots.push((i, Sub { paths: vec![paths[i].clone()], even_odd: true, ..Default::default() })),
        }
    }
    roots.into_iter().map(|r| r.1).collect()
}

fn finish(mut objects: Vec<(OpKind, Object)>, notes: Vec<String>) -> Result<Imported, String> {
    let b = objects.iter().fold(BBox::EMPTY, |b, o| b.union(&o.1.bbox()));
    if b.is_empty() {
        return Err("Nothing to engrave or cut was found in this file.".into());
    }
    for (_, o) in &mut objects {
        o.xf = o.xf.then(Affine::translate(-b.min.x, -b.min.y));
    }
    Ok(Imported { objects, notes })
}

/// Turn text into outlines. Baseline of the first line sits at y = 0.
pub fn text(t: &TextSpec) -> Vec<Sub> {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let px = t.size / MM_PER_PX;
    let lines: String = t
        .text
        .lines()
        .enumerate()
        .map(|(i, l)| {
            let l: String = l.chars().filter(|c| !c.is_control()).collect();
            format!(r#"<text x="0" y="{}" xml:space="preserve">{}</text>"#, 1000.0 + i as f64 * px * 1.25, esc(&l))
        })
        .collect();
    let doc = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="1000"><g font-family="{}" font-size="{px}" font-weight="{}" font-style="{}">{lines}</g></svg>"#,
        esc(&t.font),
        if t.bold { "bold" } else { "normal" },
        if t.italic { "italic" } else { "normal" }
    );
    parse_svg(doc.as_bytes(), None).map(|w| w.subs.into_iter().flatten().collect()).unwrap_or_default()
}

// ---------------------------------------------------------------- DXF

/// Reads the entities laser drawings actually use. Unknown ones are counted and reported, never silently lost.
pub fn dxf(src: &str, name: &str) -> Result<Imported, String> {
    let mut it = src.lines();
    let mut tags: Vec<(i32, &str)> = vec![];
    while let (Some(c), Some(v)) = (it.next(), it.next()) {
        match c.trim().parse() {
            Ok(c) => tags.push((c, v.trim())),
            Err(_) => return Err("This DXF is damaged or in binary format. Save it again as ASCII DXF.".into()),
        }
    }
    let unit = tags
        .windows(2)
        .find(|w| w[0] == (9, "$INSUNITS"))
        .and_then(|w| w[1].1.parse::<i32>().ok())
        .map(|u| match u {
            1 => 25.4,
            2 => 304.8,
            5 => 10.0,
            6 => 1000.0,
            _ => 1.0,
        })
        .unwrap_or(1.0);
    // Split into entities, tracking whether we are inside BLOCKS or ENTITIES.
    let mut blocks: std::collections::HashMap<&str, (P, Vec<Vec<(i32, &str)>>)> = Default::default();
    let mut ents: Vec<Vec<(i32, &str)>> = vec![];
    let (mut section, mut block): (&str, Option<&str>) = ("", None);
    let mut i = 0;
    while i < tags.len() {
        if tags[i].0 != 0 {
            i += 1;
            continue;
        }
        let end = (i + 1..tags.len()).find(|j| tags[*j].0 == 0).unwrap_or(tags.len());
        let e = &tags[i..end];
        match e[0].1 {
            "SECTION" => section = e.get(1).map(|t| t.1).unwrap_or(""),
            "ENDSEC" => section = "",
            "BLOCK" => {
                let n = e.iter().find(|t| t.0 == 2).map(|t| t.1).unwrap_or("");
                blocks.insert(n, (p(num(e, 10), num(e, 20)), vec![]));
                block = Some(n);
            }
            "ENDBLK" => block = None,
            _ if section == "BLOCKS" => {
                if let Some(b) = block.and_then(|b| blocks.get_mut(b)) {
                    b.1.push(e.to_vec());
                }
            }
            _ if section == "ENTITIES" => ents.push(e.to_vec()),
            _ => {}
        }
        i = end;
    }
    let (mut paths, mut skipped) = (vec![], std::collections::BTreeMap::<String, usize>::new());
    entities(&ents, &blocks, Affine::scale(unit, unit), 0, &mut paths, &mut skipped);
    let mut notes = vec![];
    if !skipped.is_empty() {
        let l: Vec<String> = skipped.iter().map(|(k, n)| format!("{n} {}", k.to_lowercase())).collect();
        notes.push(format!("Some parts of this DXF are not supported and were left out: {}.", l.join(", ")));
    }
    let subs = group_nested(join_paths(paths, 0.02));
    if subs.is_empty() {
        return Err("No lines or shapes were found in this DXF.".into());
    }
    finish(vec![(OpKind::Cut, Object::new(name, 0, Affine::IDENTITY, Shape::Vector(Arc::new(subs))))], notes)
}

type Ent<'a> = Vec<(i32, &'a str)>;

fn num(e: &[(i32, &str)], code: i32) -> f64 {
    e.iter().find(|t| t.0 == code).and_then(|t| t.1.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0)
}

fn entities<'a>(
    ents: &[Ent<'a>],
    blocks: &std::collections::HashMap<&'a str, (P, Vec<Ent<'a>>)>,
    t: Affine,
    depth: usize,
    out: &mut Vec<Path>,
    skipped: &mut std::collections::BTreeMap<String, usize>,
) {
    use std::f64::consts::{PI, TAU};
    let scale = t.det().abs().sqrt().max(1e-9);
    let all = |e: &Ent, code: i32| -> Vec<f64> { e.iter().filter(|t| t.0 == code).filter_map(|t| t.1.parse().ok()).collect() };
    let mut i = 0;
    while i < ents.len() {
        let e = &ents[i];
        i += 1;
        // Objects drawn "from below" are mirrored in X.
        let t = if num(e, 230) < 0.0 { Affine::scale(-1.0, 1.0).then(t) } else { t };
        let mut push = |pts: Vec<P>, closed: bool| out.push(Path::new(pts.iter().map(|q| t.apply(*q)).collect(), closed));
        let c = p(num(e, 10), num(e, 20));
        match e[0].1 {
            "LINE" => push(vec![c, p(num(e, 11), num(e, 21))], false),
            "CIRCLE" => {
                let r = num(e, 40);
                push(arc_pts(c, r, 0.0, TAU, scale), true)
            }
            "ARC" => {
                let (a0, mut a1) = (num(e, 50) * PI / 180.0, num(e, 51) * PI / 180.0);
                if a1 <= a0 {
                    a1 += TAU;
                }
                push(arc_pts(c, num(e, 40), a0, a1 - a0, scale), false)
            }
            "ELLIPSE" => {
                let (m, k) = (p(num(e, 11), num(e, 21)), num(e, 40));
                let (a0, mut a1) = (num(e, 41), num(e, 42));
                if a1 <= a0 {
                    a1 += TAU;
                }
                let full = (a1 - a0 - TAU).abs() < 1e-6;
                let n = segments_for(m.x.hypot(m.y) * scale, a1 - a0, 0.01).max(12);
                let pts = (0..=n)
                    .take(if full { n } else { n + 1 })
                    .map(|j| {
                        let (s, co) = (a0 + (a1 - a0) * j as f64 / n as f64).sin_cos();
                        p(c.x + m.x * co - m.y * k * s, c.y + m.y * co + m.x * k * s)
                    })
                    .collect();
                push(pts, full)
            }
            "LWPOLYLINE" => {
                let mut v: Vec<(P, f64)> = vec![];
                for (code, val) in e {
                    let x: f64 = val.parse().unwrap_or(0.0);
                    match code {
                        10 => v.push((p(x, 0.0), 0.0)),
                        20 => v.iter_mut().last().into_iter().for_each(|q| q.0.y = x),
                        42 => v.iter_mut().last().into_iter().for_each(|q| q.1 = x),
                        _ => {}
                    }
                }
                let closed = num(e, 70) as i32 & 1 == 1;
                push(bulged(&v, closed, scale), closed)
            }
            "POLYLINE" => {
                let mut v = vec![];
                while i < ents.len() && ents[i][0].1 == "VERTEX" {
                    let q = &ents[i];
                    v.push((p(num(q, 10), num(q, 20)), num(q, 42)));
                    i += 1;
                }
                let closed = num(e, 70) as i32 & 1 == 1;
                push(bulged(&v, closed, scale), closed)
            }
            "SPLINE" => {
                let (deg, knots) = (num(e, 71) as usize, all(e, 40));
                let ctrl: Vec<P> = all(e, 10).into_iter().zip(all(e, 20)).map(|(x, y)| p(x, y)).collect();
                let w = all(e, 41);
                match nurbs(deg, &knots, &ctrl, &w, scale) {
                    Some(pts) => push(pts, false),
                    None => {
                        let fit: Vec<P> = all(e, 11).into_iter().zip(all(e, 21)).map(|(x, y)| p(x, y)).collect();
                        push(fit, false)
                    }
                }
            }
            "INSERT" if depth < 8 => {
                if let Some((base, sub)) = e.iter().find(|t| t.0 == 2).and_then(|t| blocks.get(t.1)) {
                    let s = |code| if e.iter().any(|t| t.0 == code) { num(e, code) } else { 1.0 };
                    let bt = Affine::translate(-base.x, -base.y)
                        .then(Affine::scale(s(41), s(42)))
                        .then(Affine::rotate(num(e, 50) * PI / 180.0))
                        .then(Affine::translate(c.x, c.y))
                        .then(t);
                    entities(sub, blocks, bt, depth + 1, out, skipped);
                }
            }
            "VERTEX" | "SEQEND" | "VIEWPORT" | "ATTRIB" | "ATTDEF" | "POINT" => {}
            other => *skipped.entry(other.to_string()).or_default() += 1,
        }
    }
}

fn arc_pts(c: P, r: f64, a0: f64, sweep: f64, scale: f64) -> Vec<P> {
    let full = (sweep.abs() - std::f64::consts::TAU).abs() < 1e-9;
    let n = segments_for(r * scale, sweep, 0.01).max(if full { 24 } else { 2 });
    (0..if full { n } else { n + 1 })
        .map(|i| {
            let (s, co) = (a0 + sweep * i as f64 / n as f64).sin_cos();
            p(c.x + r * co, c.y + r * s)
        })
        .collect()
}

fn bulged(v: &[(P, f64)], closed: bool, scale: f64) -> Vec<P> {
    let mut out = vec![];
    for i in 0..v.len() {
        let (a, bulge) = v[i];
        out.push(a);
        if bulge.abs() < 1e-9 || (i + 1 == v.len() && !closed) {
            continue;
        }
        let b = v[(i + 1) % v.len()].0;
        let sweep = 4.0 * bulge.atan();
        let chord = a.dist(b);
        if chord < 1e-9 {
            continue;
        }
        let k = (1.0 - bulge * bulge) / (4.0 * bulge); // centre offset from the chord middle, per chord length
        let m = a.lerp(b, 0.5);
        let c = p(m.x - (b.y - a.y) * k, m.y + (b.x - a.x) * k);
        let a0 = (a.y - c.y).atan2(a.x - c.x);
        let pts = arc_pts(c, a.dist(c), a0, sweep, scale);
        out.extend(&pts[1..pts.len().max(2) - 1]);
    }
    out
}

fn nurbs(deg: usize, knots: &[f64], ctrl: &[P], w: &[f64], scale: f64) -> Option<Vec<P>> {
    let n = ctrl.len();
    if deg == 0 || deg > 10 || n <= deg || knots.len() != n + deg + 1 || knots.windows(2).any(|k| k[1] < k[0]) {
        return None;
    }
    let (t0, t1) = (knots[deg], knots[n]);
    let len: f64 = ctrl.windows(2).map(|q| q[0].dist(q[1])).sum::<f64>() * scale;
    let steps = ((len / 0.1) as usize).clamp(n * 8, 20_000);
    let mut out = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = t0 + (t1 - t0) * i as f64 / steps as f64;
        let k = (deg..n).rev().find(|k| knots[*k] <= t && knots[*k] < knots[*k + 1]).unwrap_or(deg);
        let mut d: Vec<[f64; 3]> = (0..=deg)
            .map(|j| {
                let j = j + k - deg;
                let wt = w.get(j).copied().unwrap_or(1.0);
                [ctrl[j].x * wt, ctrl[j].y * wt, wt]
            })
            .collect();
        for r in 1..=deg {
            for j in (r..=deg).rev() {
                let lo = knots[j + k - deg];
                let den = knots[j + 1 + k - r] - lo;
                let a = if den > 0.0 { (t - lo) / den } else { 0.0 };
                for c in 0..3 {
                    d[j][c] = d[j - 1][c] * (1.0 - a) + d[j][c] * a;
                }
            }
        }
        let q = d[deg];
        out.push(p(q[0] / q[2], q[1] / q[2]));
    }
    Some(Path::new(out, false).simplified(0.005 / scale).pts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_fill_and_hairline_go_to_the_right_steps_at_real_size() {
        let s = br##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="50mm" viewBox="0 0 100 50">
            <rect width="100" height="50" fill="white"/>
            <circle cx="25" cy="25" r="10" fill="black"/><circle cx="25" cy="25" r="5" fill="#fff"/>
            <rect x="50" y="10" width="40" height="30" fill="none" stroke="red" stroke-width="0.1"/></svg>"##;
        let r = svg(s, "t", None).unwrap();
        let kinds: Vec<OpKind> = r.objects.iter().map(|o| o.0).collect();
        assert_eq!(kinds, [OpKind::Engrave, OpKind::Cut]);
        let e = r.objects[0].1.shape.subs().unwrap();
        assert_eq!(e.len(), 2, "white page dropped, white hole kept");
        assert!(!e[0].erase && e[1].erase);
        let b = r.objects[1].1.bbox();
        assert!((b.w() - 40.0).abs() < 0.01 && (b.h() - 30.0).abs() < 0.01, "{b:?}");
    }

    #[test]
    fn dxf_lines_arcs_and_bulges() {
        let d = "0\nSECTION\n2\nENTITIES\n0\nLINE\n10\n0\n20\n0\n11\n10\n21\n0\n0\nLINE\n10\n10\n20\n0\n11\n10\n21\n10\n0\nLINE\n10\n10\n20\n10\n11\n0\n21\n0\n\
                 0\nLWPOLYLINE\n70\n1\n10\n20\n20\n0\n42\n1\n10\n30\n20\n0\n42\n1\n0\nMTEXT\n1\nhi\n0\nENDSEC\n0\nEOF\n";
        let r = dxf(d, "t").unwrap();
        let s = r.objects[0].1.shape.subs().unwrap();
        assert_eq!(s.len(), 2);
        let circle = s.iter().find(|s| s.paths[0].bbox().min.x > 15.0).unwrap();
        assert!((circle.paths[0].len() - 31.416).abs() < 0.1, "two bulge-1 arcs make a circle");
        assert!(r.notes[0].contains("mtext"));
    }

    #[test]
    fn garbage_is_an_error_not_a_panic() {
        for junk in [&b""[..], b"\0\0\0", b"<svg", b"0\nSECTION\n"] {
            assert!(svg(junk, "x", None).is_err());
            assert!(picture(junk, "x").is_err());
            assert!(dxf(&String::from_utf8_lossy(junk), "x").is_err());
        }
    }
}
