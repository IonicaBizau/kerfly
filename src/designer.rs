//! The engraving designer: an artwork area of an exact size, its templates, and the helpers that keep things in place.
//! Templates and artwork come from the author's own Engraving Designer page (`scripts/import_designer.mjs`).
use crate::doc::*;
use crate::geom::*;
use crate::icons::icons;
use crate::import;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, LazyLock};

/// The outer edge of the artwork, which can be cut.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Edge {
    #[default]
    None,
    Square,
    Rounded,
    Oval,
    Arch,
}
impl Edge {
    pub const ALL: [Edge; 5] = [Edge::None, Edge::Square, Edge::Rounded, Edge::Oval, Edge::Arch];
    pub fn label(self) -> &'static str {
        match self {
            Edge::None => "Engrave only",
            Edge::Square => "Square corners",
            Edge::Rounded => "Rounded corners",
            Edge::Oval => "Oval or circle",
            Edge::Arch => "Arched top",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Border {
    #[default]
    None,
    Line,
    Double,
    Ornate,
    Dots,
}
impl Border {
    pub const ALL: [Border; 5] = [Border::None, Border::Line, Border::Double, Border::Ornate, Border::Dots];
    pub fn label(self) -> &'static str {
        match self {
            Border::None => "No border",
            Border::Line => "Single line",
            Border::Double => "Double line",
            Border::Ornate => "Lines with diamonds",
            Border::Dots => "Dots",
        }
    }
}

/// The artwork area on the bed, in mm.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Art {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub edge: Edge,
    pub radius: f64,
    pub border: Border,
    /// From the edge to the border
    pub inset: f64,
}

impl Default for Art {
    fn default() -> Self {
        Art { x: 0.0, y: 0.0, w: 160.0, h: 100.0, edge: Edge::None, radius: 5.0, border: Border::None, inset: 4.0 }
    }
}

/// How an object is held on the artwork, in one direction.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Pin {
    #[default]
    Free,
    Middle,
    /// This far from the left or front edge
    Low(f64),
    /// This far from the right or back edge
    High(f64),
}

/// A line that things snap to, in bed coordinates.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Guide {
    pub upright: bool,
    pub at: f64,
}

impl Art {
    pub fn bbox(&self) -> BBox {
        BBox::new(p(self.x, self.y), p(self.x + self.w, self.y + self.h))
    }
    pub fn sanitize(&mut self) {
        let d = Art::default();
        for (v, lo, hi, def) in [
            (&mut self.x, -5000.0, 5000.0, d.x),
            (&mut self.y, -5000.0, 5000.0, d.y),
            (&mut self.w, 5.0, 5000.0, d.w),
            (&mut self.h, 5.0, 5000.0, d.h),
            (&mut self.radius, 0.0, 2500.0, d.radius),
            (&mut self.inset, 0.0, 2500.0, d.inset),
        ] {
            *v = if v.is_finite() { v.clamp(lo, hi) } else { def };
        }
    }
    /// The edge as SVG path data (y down), moved inwards by `d`.
    fn outline(&self, edge: Edge, d: f64) -> String {
        let (x, y, w, h) = (d, d, self.w - 2.0 * d, self.h - 2.0 * d);
        let (r, b) = (x + w, y + h);
        match edge {
            Edge::Oval => {
                let (rx, ry) = (w / 2.0, h / 2.0);
                format!("M{x} {m}A{rx} {ry} 0 1 1 {r} {m}A{rx} {ry} 0 1 1 {x} {m}Z", m = y + ry)
            }
            Edge::Arch => {
                let ry = (w / 2.0).min(h);
                format!("M{x} {b}V{t}A{} {ry} 0 0 1 {r} {t}V{b}Z", w / 2.0, t = y + ry)
            }
            Edge::Rounded if self.radius - d > 0.01 => {
                let c = (self.radius - d).min(w / 2.0).min(h / 2.0);
                let a = format!("A{c} {c} 0 0 1");
                format!("M{} {y}H{}{a} {r} {}V{}{a} {} {b}H{}{a} {x} {}V{}{a} {} {y}Z", x + c, r - c, y + c, b - c, r - c, x + c, b - c, y + c, x + c)
            }
            _ => format!("M{x} {y}H{r}V{b}H{x}Z"),
        }
    }
    fn draw(&self, d: &str) -> Vec<Sub> {
        let (w, h) = (self.w, self.h);
        let at = Affine::translate(self.x, self.y);
        let mut v = import::filled(&format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}mm\" height=\"{h}mm\" viewBox=\"0 0 {w} {h}\">{d}</svg>"));
        v.iter_mut().flat_map(|s| &mut s.paths).for_each(|q| *q = q.transformed(&at));
        v
    }
    fn weight(&self) -> f64 {
        (self.w.min(self.h) * 0.0045).max(0.35)
    }
    /// The border needs this much room; a larger inset leaves nothing to draw.
    pub fn max_inset(&self) -> f64 {
        (self.w.min(self.h) / 2.0 - self.weight() * 8.0).max(0.0)
    }
    fn border(&self) -> Vec<Sub> {
        let edge = if self.edge == Edge::None { Edge::Square } else { self.edge };
        let (inset, k) = (self.inset.min(self.max_inset()), self.weight());
        let band = |at: f64, wide: f64| format!("<path fill-rule=\"evenodd\" d=\"{}{}\"/>", self.outline(edge, at), self.outline(edge, at + wide));
        let d = match self.border {
            Border::None => return vec![],
            Border::Line => band(inset, k),
            Border::Double => band(inset, k * 1.8) + &band(inset + k * 4.0, k * 0.8),
            Border::Ornate => {
                let (d, mid) = (k * 2.6, inset + k * 2.2);
                let low = if edge == Edge::Arch { self.h * 0.75 } else { self.h / 2.0 };
                let mut studs = vec![(self.w / 2.0, self.h - mid), (mid, low), (self.w - mid, low)];
                if edge != Edge::Arch {
                    studs.push((self.w / 2.0, mid));
                }
                let studs: String = studs.iter().map(|(x, y)| format!("M{x} {}L{} {y}L{x} {}L{} {y}Z", y - d, x + d, y + d, x - d)).collect();
                band(inset, k * 1.6) + &band(inset + k * 4.8, k * 0.6) + &format!("<path d=\"{studs}\"/>")
            }
            Border::Dots => {
                let line = self.draw(&format!("<path d=\"{}\"/>", self.outline(edge, inset)));
                let Some(q) = line.first().and_then(|s| s.paths.first()) else { return vec![] };
                let dot = k * 1.3;
                let count = (q.len() / (dot * 4.2)).round().max(8.0);
                let step = q.len() / count;
                let (mut paths, mut next, mut gone) = (vec![], 0.0, 0.0);
                for (a, b) in q.edges() {
                    let l = a.dist(b);
                    while next < gone + l && paths.len() < count as usize {
                        paths.push(Path::ellipse(a.lerp(b, (next - gone) / l), dot, dot));
                        next += step;
                    }
                    gone += l;
                }
                return vec![Sub { paths, ..Default::default() }];
            }
        };
        self.draw(&d)
    }
    /// The border and the edge as objects. They follow the artwork and cannot be moved by themselves.
    pub fn parts(&self) -> Vec<(OpKind, Object)> {
        let mut v = vec![];
        let mut add = |kind, name: &str, subs: Vec<Sub>| {
            if !subs.is_empty() {
                let o = Object::new(name, 0, Affine::IDENTITY, Shape::Vector(Arc::new(subs)));
                v.push((kind, Object { part: true, locked: true, ..o }));
            }
        };
        add(OpKind::Engrave, "Border", self.border());
        if self.edge != Edge::None {
            let line = self.draw(&format!("<path d=\"{}\"/>", self.outline(self.edge, 0.0)));
            add(OpKind::Cut, "Cut outline", line);
        }
        v
    }
}

// ---------------------------------------------------------------- templates

#[derive(Debug, Deserialize)]
pub struct Template {
    pub pane: String,
    pub heading: String,
    pub id: String,
    pub name: String,
    layers: Vec<Layer>,
}

/// Places are percentages of the artwork, sizes percentages of its shorter side. Angles turn clockwise.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Layer {
    Text {
        text: String,
        font: String,
        bold: bool,
        italic: bool,
        align: String,
        spacing: f64,
        leading: f64,
        arc: f64,
        x: f64,
        y: f64,
        size: f64,
        angle: f64,
    },
    Icon {
        icon: String,
        x: f64,
        y: f64,
        size: f64,
        angle: f64,
    },
}

/// The first one is empty.
pub fn templates() -> &'static [Template] {
    static ALL: LazyLock<Vec<Template>> = LazyLock::new(|| {
        let mut v: Vec<Template> = serde_json::from_str(include_str!("../clipart/designer.json")).unwrap_or_default();
        v.insert(0, Template { pane: "templates".into(), heading: "Start".into(), id: "blank".into(), name: "Blank design".into(), layers: vec![] });
        v
    });
    &ALL
}

impl Template {
    pub fn matches(&self, search: &str) -> bool {
        let mut all = format!("{} {}", self.name, self.heading);
        for l in &self.layers {
            if let Layer::Text { text, .. } = l {
                all = format!("{all} {text}");
            }
        }
        let all = all.to_lowercase();
        search.to_lowercase().split_whitespace().all(|w| all.contains(w))
    }

    /// The objects on this artwork, with its border and edge.
    pub fn build(&self, art: &Art) -> Vec<(OpKind, Object)> {
        let short = art.w.min(art.h) / 100.0;
        let place = |x: f64, y: f64, angle: f64| Affine::rotate(-angle.to_radians()).then(Affine::translate(art.x + art.w * x / 100.0, art.y + art.h * (1.0 - y / 100.0)));
        let mut v: Vec<(OpKind, Object)> = vec![];
        for l in &self.layers {
            let o = match l {
                Layer::Icon { icon, x, y, size, angle } => {
                    let id = format!("studio/{icon}");
                    let Some(q) = icons().iter().find(|q| q.id == id) else { continue };
                    let k = size * short / 100.0;
                    let t = Affine::translate(-50.0, -50.0).then(Affine::scale(k, k)).then(place(*x, *y, *angle));
                    Object::new(q.name, 0, t, Shape::Vector(Arc::new(import::filled(&q.svg("", 100.0)))))
                }
                Layer::Text { text, font, bold, italic, align, spacing, leading, arc, x, y, size, angle } => {
                    let align = match align.as_str() {
                        "start" => TextAlign::Left,
                        "end" => TextAlign::Right,
                        _ => TextAlign::Middle,
                    };
                    let size = size * short;
                    let t = TextSpec { text: text.clone(), font: font.clone(), size, bold: *bold, italic: *italic, align, spacing: *spacing, leading: *leading, arc: *arc };
                    // The block of lines has its middle at x, y.
                    let first = size * (text.lines().count() as f64 * leading / 2.0 - 0.96);
                    let subs = Arc::new(import::text(&t));
                    Object::new("Text", 0, Affine::translate(0.0, first).then(place(*x, *y, *angle)), Shape::Text(t, subs))
                }
            };
            v.push((OpKind::Engrave, o));
        }
        v.extend(art.parts());
        v
    }
}

// ---------------------------------------------------------------- the artwork of a project

impl Project {
    /// What the artwork holds, without its border and edge.
    pub fn on_art(&self) -> Vec<u64> {
        let Some(b) = self.art.map(|a| a.bbox()) else { return vec![] };
        self.objects.iter().filter(|o| o.visible && !o.part && b.contains_pt(o.bbox().center())).map(|o| o.id).collect()
    }

    /// Draw the border and the edge again after a change.
    pub fn refresh_art(&mut self) {
        let sheet = self.objects.iter().find(|o| o.part).map(|o| (o.sheet, o.visible));
        self.objects.retain(|o| !o.part);
        for (kind, mut o) in self.art.map(|a| a.parts()).unwrap_or_default() {
            o.step = self.step_for(kind);
            (o.sheet, o.visible) = sheet.unwrap_or((0, true));
            self.add(o);
        }
    }

    /// Move and resize the artwork with everything on it. Things keep their shape.
    pub fn set_art(&mut self, new: Art) {
        if let Some(old) = self.art {
            let (ids, k) = (self.on_art(), new.w.min(new.h) / old.w.min(old.h));
            let (a, b) = (old.bbox(), new.bbox());
            let to = |c: P| p(b.min.x + (c.x - a.min.x) * new.w / old.w, b.min.y + (c.y - a.min.y) * new.h / old.h);
            if a != b {
                for o in self.objects.iter_mut().filter(|o| ids.contains(&o.id)) {
                    let c = o.tight_bbox().center();
                    let d = to(c) - c;
                    o.xf = o.xf.then(Affine::scale(k, k).around(c)).then(Affine::translate(d.x, d.y));
                    for q in &mut o.pin {
                        if let Pin::Low(v) | Pin::High(v) = q {
                            *v *= k;
                        }
                    }
                }
                for g in &mut self.guides {
                    let (lo, hi) = if g.upright { (a.min.x, a.max.x) } else { (a.min.y, a.max.y) };
                    if (lo..=hi).contains(&g.at) {
                        g.at = if g.upright { to(p(g.at, 0.0)).x } else { to(p(0.0, g.at)).y };
                    }
                }
            }
        }
        // Only moved: the border can come along as it is.
        let moved = self.art.filter(|old| Art { x: new.x, y: new.y, ..*old } == new).map(|old| Affine::translate(new.x - old.x, new.y - old.y));
        self.art = Some(new);
        match moved {
            Some(t) => self.objects.iter_mut().filter(|o| o.part).for_each(|o| o.xf = o.xf.then(t)),
            None => self.refresh_art(),
        }
    }

    /// Put held objects back where they belong, whatever was done to them.
    pub fn hold(&mut self) {
        let Some(a) = self.art.map(|a| a.bbox()) else { return };
        for o in self.objects.iter_mut().filter(|o| o.pin != [Pin::Free; 2]) {
            let b = o.tight_bbox();
            if b.is_empty() {
                continue;
            }
            let off = |q: Pin, lo: f64, hi: f64, a: f64, b: f64| match q {
                Pin::Free => 0.0,
                Pin::Middle => (a + b - lo - hi) / 2.0,
                Pin::Low(d) => a + d - lo,
                Pin::High(d) => b - d - hi,
            };
            let d = p(off(o.pin[0], b.min.x, b.max.x, a.min.x, a.max.x), off(o.pin[1], b.min.y, b.max.y, a.min.y, a.max.y));
            if d.x.abs() > 1e-6 || d.y.abs() > 1e-6 {
                o.xf = o.xf.then(Affine::translate(d.x, d.y));
            }
        }
    }

    /// Hold these objects in one direction (0: across, 1: front to back), at the distance they have now.
    pub fn pin(&mut self, ids: &[u64], axis: usize, to: Pin) {
        let Some(a) = self.art.map(|a| a.bbox()) else { return };
        for o in self.objects.iter_mut().filter(|o| ids.contains(&o.id)) {
            let b = o.tight_bbox();
            let (lo, hi) = if axis == 0 { (b.min.x - a.min.x, a.max.x - b.max.x) } else { (b.min.y - a.min.y, a.max.y - b.max.y) };
            o.pin[axis] = match to {
                Pin::Low(_) => Pin::Low(lo),
                Pin::High(_) => Pin::High(hi),
                q => q,
            };
        }
        self.hold();
    }

    /// Does something reach over the edge of the artwork?
    pub fn sticks_out(&self) -> bool {
        let Some(a) = self.art else { return false };
        let ids = self.on_art();
        self.objects.iter().any(|o| ids.contains(&o.id) && !a.bbox().grow(0.01, 0.01).contains(&o.tight_bbox()))
    }

    /// Shrink what is on the artwork until it fits inside, and put it in the middle.
    pub fn fit_inside(&mut self) {
        let Some(a) = self.art else { return };
        let ids = self.on_art();
        let all = self.objects.iter().filter(|o| ids.contains(&o.id)).fold(BBox::EMPTY, |b, o| b.union(&o.tight_bbox()));
        if all.is_empty() || all.w().max(all.h()) < 1e-6 {
            return;
        }
        let edge = if a.border == Border::None { 0.04 * a.w.min(a.h) } else { a.inset.min(a.max_inset()) + a.weight() * 6.0 };
        let room = a.bbox().grow(-edge, -edge);
        let k = (room.w() / all.w().max(1e-6)).min(room.h() / all.h().max(1e-6)).min(1.0);
        let (c, d) = (all.center(), a.bbox().center() - all.center());
        for o in self.objects.iter_mut().filter(|o| ids.contains(&o.id)) {
            o.xf = o.xf.then(Affine::scale(k, k).around(c)).then(Affine::translate(d.x, d.y));
        }
        self.hold();
    }

    /// The artwork as an SVG file: black is engraved, blue drawn and red cut. Pictures are left out.
    pub fn art_svg(&self) -> Option<String> {
        use std::fmt::Write;
        let a = self.art?;
        let mut ids = self.on_art();
        ids.extend(self.objects.iter().filter(|o| o.part && o.visible).map(|o| o.id));
        let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0:.3}mm\" height=\"{1:.3}mm\" viewBox=\"0 0 {0:.3} {1:.3}\">\n", a.w, a.h);
        for o in self.objects.iter().filter(|o| ids.contains(&o.id)) {
            let kind = self.step(o.step).map_or(OpKind::Engrave, |s| s.kind);
            for q in o.shape.subs().into_iter().flat_map(|s| s.iter()) {
                let _ = match kind {
                    OpKind::Cut => write!(s, "<path fill=\"none\" stroke=\"#ff0000\" stroke-width=\"0.1\" d=\""),
                    OpKind::Score => write!(s, "<path fill=\"none\" stroke=\"#0000ff\" stroke-width=\"0.1\" d=\""),
                    _ => write!(s, "<path fill=\"{}\" fill-rule=\"{}\" d=\"", if q.erase { "#ffffff" } else { "#000000" }, if q.even_odd { "evenodd" } else { "nonzero" }),
                };
                for l in if kind.is_raster() { q.fill_paths() } else { &q.paths } {
                    for (i, v) in l.pts.iter().map(|v| o.xf.apply(*v)).enumerate() {
                        let _ = write!(s, "{}{:.3} {:.3}", if i == 0 { "M" } else { "L" }, v.x - a.x, a.y + a.h - v.y);
                    }
                    s.push_str(if l.closed { "Z" } else { "" });
                }
                s.push_str("\"/>\n");
            }
        }
        Some(s + "</svg>\n")
    }
}

// ---------------------------------------------------------------- snapping

/// Where something being moved would snap to, in one direction.
#[derive(Clone, Debug, PartialEq)]
pub struct Snap {
    pub by: f64,
    /// The line it meets
    pub at: f64,
    pub label: &'static str,
    /// Equal gaps, from and to
    pub gaps: Vec<(f64, f64)>,
}

/// Lines to snap to in one direction, and the neighbours for equal gaps.
#[derive(Default)]
pub struct Targets {
    pub lines: Vec<(f64, &'static str)>,
    /// Neighbours in this direction, from and to, sorted
    pub others: Vec<(f64, f64)>,
}

impl Targets {
    /// `mine`: the places of the moving thing that may meet a line.
    pub fn snap(&self, mine: &[f64], tol: f64) -> Option<Snap> {
        let hits = mine.iter().flat_map(|a| self.lines.iter().map(move |(t, label)| Snap { by: t - a, at: *t, label, gaps: vec![] }));
        hits.filter(|s| s.by.abs() < tol).min_by(|a, b| a.by.abs().total_cmp(&b.by.abs()))
    }
    /// Like `snap`, and also where the gaps to the neighbours are equal.
    pub fn snap_box(&self, lo: f64, hi: f64, tol: f64) -> Option<Snap> {
        let mut best = self.snap(&[lo, (lo + hi) / 2.0, hi], tol);
        let mut offer = |by: f64, gaps: Vec<(f64, f64)>| {
            if by.abs() < tol && best.as_ref().is_none_or(|b| by.abs() < b.by.abs() - 1e-9) {
                best = Some(Snap { by, at: (lo + hi) / 2.0 + by, label: "Equal gaps", gaps });
            }
        };
        let size = hi - lo;
        for w in self.others.windows(2) {
            let (a, b) = (w[0], w[1]);
            let gap = b.0 - a.1;
            if gap <= 0.01 {
                continue;
            }
            if gap > size {
                let g = (gap - size) / 2.0;
                offer(a.1 + g - lo, vec![(a.1, a.1 + g), (b.0 - g, b.0)]);
            }
            offer(b.1 + gap - lo, vec![(a.1, b.0), (b.1, b.1 + gap)]);
            offer(a.0 - gap - hi, vec![(a.0 - gap, a.0), (a.1, b.0)]);
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ink(o: &Object) -> BBox {
        o.tight_bbox()
    }

    #[test]
    fn templates_fill_their_artwork_and_stay_inside() {
        assert_eq!(templates().len(), 98);
        std::thread::scope(|t| {
            for part in templates().chunks(25) {
                t.spawn(move || {
                    for q in part {
                        let art = Art { x: 30.0, y: 20.0, ..Default::default() };
                        let v = q.build(&art);
                        assert_eq!(v.len(), q.layers.len(), "{}", q.id);
                        let b = v.iter().fold(BBox::EMPTY, |b, o| b.union(&ink(&o.1)));
                        assert!(v.iter().all(|o| o.1.local_box().w() > 0.0), "{} has something empty", q.id);
                        assert!(art.bbox().grow(1.0, 1.0).contains(&b) || v.is_empty(), "{} {b:?}", q.id);
                        assert!(v.is_empty() || b.h() > 35.0, "{} {b:?}", q.id);
                    }
                });
            }
        });
    }

    #[test]
    fn borders_and_edges_follow_the_size() {
        for edge in Edge::ALL {
            for border in Border::ALL {
                let a = Art { x: 10.0, y: 5.0, w: 120.0, h: 80.0, edge, radius: 9.0, border, inset: 4.0 };
                let v = a.parts();
                assert_eq!(v.len(), (edge != Edge::None) as usize + (border != Border::None) as usize);
                for (kind, o) in v {
                    let b = o.bbox();
                    if kind == OpKind::Cut {
                        assert!((b.w() - 120.0).abs() < 0.02 && (b.h() - 80.0).abs() < 0.02 && b.min.dist(p(10.0, 5.0)) < 0.03, "{edge:?} {b:?}");
                    } else {
                        let reach = if border == Border::Dots { 3.5 } else { 4.0 };
                        assert!((b.min.x - 10.0 - reach).abs() < 0.6 && a.bbox().contains(&b), "{edge:?} {border:?} {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn held_objects_stay_put_when_the_artwork_changes() {
        let mut q = Project { art: Some(Art { edge: Edge::Oval, ..Default::default() }), ..Default::default() };
        q.refresh_art();
        let id = q.add(Object::new("Box", 1, Affine::translate(20.0, 30.0), Shape::Vector(Arc::new(vec![Sub { paths: vec![Path::rect(0.0, 0.0, 10.0, 10.0)], ..Default::default() }]))));
        q.pin(&[id], 0, Pin::High(0.0));
        q.pin(&[id], 1, Pin::Middle);
        assert_eq!(q.get(id).unwrap().pin, [Pin::High(130.0), Pin::Middle]);
        q.get_mut(id).unwrap().xf = Affine::scale(2.0, 2.0);
        q.hold();
        let b = q.get(id).unwrap().bbox();
        assert!((b.max.x - 30.0).abs() < 1e-9 && (b.center().y - 50.0).abs() < 1e-9, "{b:?}");
        // Twice the size: everything doubles, distances too.
        q.set_art(Art { x: 40.0, w: 320.0, h: 200.0, ..q.art.unwrap() });
        q.hold();
        let b = q.get(id).unwrap().bbox();
        assert!((b.w() - 40.0).abs() < 1e-9 && (b.max.x - 100.0).abs() < 1e-9 && (b.center().y - 100.0).abs() < 1e-9, "{b:?}");
        assert_eq!(q.objects.iter().filter(|o| o.part).count(), 1);
        // Moving it takes the outline along.
        q.set_art(Art { x: 50.0, y: 9.0, ..q.art.unwrap() });
        let b = q.objects.iter().find(|o| o.part).unwrap().bbox();
        assert!(b.min.dist(p(50.0, 9.0)) < 0.05, "{b:?}");
        // A project file keeps it all.
        let f = std::env::temp_dir().join(format!("kerfly-art-{}.kerfly", std::process::id()));
        q.save(&f).unwrap();
        let r = Project::load(&f).unwrap();
        let _ = std::fs::remove_file(f);
        assert_eq!((r.art, r.objects.iter().map(|o| (o.pin, o.part, o.locked)).collect::<Vec<_>>()), (q.art, q.objects.iter().map(|o| (o.pin, o.part, o.locked)).collect()));
    }

    #[test]
    fn exported_drawings_come_back_the_same() {
        let art = Art { x: 12.0, y: 7.0, edge: Edge::Rounded, border: Border::Double, ..Default::default() };
        let mut q = Project { art: Some(art), ..Default::default() };
        for (kind, mut o) in templates().iter().find(|t| t.id == "coffee").unwrap().build(&art) {
            o.step = q.step_for(kind);
            q.add(o);
        }
        let got = import::svg(q.art_svg().unwrap().as_bytes(), "x", None).unwrap();
        let b = got.objects.iter().fold(BBox::EMPTY, |b, o| b.union(&o.1.bbox()));
        assert!((b.w() - 160.0).abs() < 0.05 && (b.h() - 100.0).abs() < 0.05, "{b:?}");
        assert_eq!(got.objects.iter().map(|o| o.0).collect::<Vec<_>>(), [OpKind::Engrave, OpKind::Cut]);
    }

    #[test]
    fn curved_text_bends_the_right_way() {
        let make = |arc: f64| {
            let t = TextSpec { text: "ADVENTURE AWAITS".into(), size: 10.0, font: import::default_font(), align: TextAlign::Middle, arc, ..Default::default() };
            import::text(&t)
        };
        let whole = |v: &[Sub]| v.iter().fold(BBox::EMPTY, |b, s| b.union(&s.bbox()));
        let straight = whole(&make(0.0));
        assert!(straight.center().x.abs() < 1.0);
        for arc in [90.0, -90.0, 360.0] {
            let v = make(arc);
            let b = whole(&v);
            assert!(b.w() < straight.w() && b.h() > straight.h() * 2.0 && b.center().x.abs() < 1.5, "{arc}: {b:?}");
            // The middle letters are high when the text bends up, low when it bends down.
            let pts: Vec<P> = v.iter().flat_map(|s| &s.paths).flat_map(|q| q.pts.iter().copied()).filter(|q| q.x.abs() < b.w() * 0.08).collect();
            let mid = BBox::of(pts);
            assert!(arc.abs() > 180.0 || (mid.center().y > b.center().y) == (arc > 0.0), "{arc}: {mid:?} in {b:?}");
        }
    }

    #[test]
    fn things_snap_to_lines_and_equal_gaps() {
        let t = Targets { lines: vec![(50.0, "Centre")], others: vec![(0.0, 10.0), (20.0, 30.0)] };
        let s = t.snap_box(39.0, 60.0, 2.0).unwrap();
        assert_eq!((s.by, s.at, s.label), (0.5, 50.0, "Centre"));
        // The gap between the others is 10, so the third one starts at 40.
        let s = t.snap_box(41.0, 44.0, 2.0).unwrap();
        assert_eq!((s.by, s.gaps.clone()), (-1.0, vec![(10.0, 20.0), (30.0, 40.0)]));
        // In between, with the same room on both sides
        let s = t.snap_box(12.5, 16.5, 2.0).unwrap();
        assert_eq!((s.by, s.gaps.clone()), (0.5, vec![(10.0, 13.0), (17.0, 20.0)]));
        assert!(t.snap_box(70.0, 75.0, 2.0).is_none());
    }
}
