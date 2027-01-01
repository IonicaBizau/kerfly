//! Ready-made designs to start from. All of them are drawn by code, so names, sizes and the thickness of the material can
//! be changed before they are used.
use crate::arrange;
use crate::clipart;
use crate::doc::*;
use crate::geom::*;
use crate::import;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use std::f64::consts::{PI, TAU};
use std::sync::{Arc, LazyLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cat {
    Engrave,
    Cut,
    Both,
    /// Engraved on a cutting board or something else for the kitchen
    Board,
}

/// A number the user can change.
pub struct Field {
    pub label: &'static str,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    /// A count instead of millimetres.
    pub whole: bool,
}

pub const THICKNESS: &str = "Material thickness";

const fn mm(label: &'static str, value: f64, min: f64, max: f64) -> Field {
    Field { label, value, min, max, whole: false }
}
const fn count(label: &'static str, value: f64, min: f64, max: f64) -> Field {
    Field { label, value, min, max, whole: true }
}

pub struct Template {
    pub name: &'static str,
    pub about: &'static str,
    pub cat: Cat,
    /// Suggested when no material is chosen yet.
    pub material: &'static str,
    /// Label and first value. Empty: it can be left out.
    pub text: Option<(&'static str, &'static str)>,
    /// A smaller second line
    pub second: Option<(&'static str, &'static str)>,
    pub fields: &'static [Field],
    draw: How,
}

enum How {
    Code(fn(&mut Draw, &Opts)),
    /// An arrangement of a piece of clipart and two texts
    Board(fn(&mut Draw, &Opts, &str), &'static str),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Opts {
    pub text: String,
    pub second: String,
    pub n: Vec<f64>,
}

impl Template {
    pub fn opts(&self) -> Opts {
        Opts { text: self.text.map_or(String::new(), |t| t.1.into()), second: self.second.map_or(String::new(), |t| t.1.into()), n: self.fields.iter().map(|f| f.value).collect() }
    }
    /// Its parts slot together, so it must never be scaled.
    pub fn exact(&self) -> bool {
        self.fields.iter().any(|f| f.label == THICKNESS)
    }
    /// The finished objects. Everything belonging to one piece has the same group number.
    pub fn build(&self, o: &Opts, bed: (f64, f64)) -> Vec<(OpKind, Object)> {
        let mut o = o.clone();
        o.n.resize(self.fields.len(), 0.0);
        for (v, f) in o.n.iter_mut().zip(self.fields) {
            *v = if v.is_finite() { v.clamp(f.min, f.max) } else { f.value };
            if f.whole {
                *v = v.round();
            }
        }
        let mut d = Draw::default();
        match self.draw {
            How::Code(f) => f(&mut d, &o),
            How::Board(f, clip) => f(&mut d, &o, clip),
        }
        d.finish(bed)
    }
}

/// Everything in the gallery: the designs below, then every board layout with every motif.
pub static TEMPLATES: LazyLock<Vec<Template>> = LazyLock::new(|| {
    let boards = BOARD_MOTIFS.iter().flat_map(|(name, clip, text, second)| {
        BOARD_LAYOUTS.iter().map(move |l| Template {
            name: format!("{name}, {}", l.name).leak(),
            about: l.about,
            cat: Cat::Board,
            material: "Solid wood",
            text: Some(("Text", text)),
            second: Some(("Second line", second)),
            fields: l.fields,
            draw: How::Board(l.draw, clip),
        })
    });
    DESIGNS.into_iter().chain(boards).collect()
});

const DESIGNS: [Template; 19] = [
    Template {
        name: "First burn",
        about: "A small piece that engraves, draws and cuts in a few minutes. The best first burn on a new material.",
        cat: Cat::Both,
        material: "Plywood 3 mm",
        text: Some(("Name", "")),
        second: None,
        fields: &[],
        draw: How::Code(first_burn),
    },
    Template {
        name: "Keyring",
        about: "Put any name on it. Good in wood, dark acrylic or leather.",
        cat: Cat::Both,
        material: "Plywood 3 mm",
        text: Some(("Name", "Alex")),
        second: None,
        fields: &[mm("Length", 65.0, 40.0, 120.0), mm("Height", 25.0, 15.0, 50.0)],
        draw: How::Code(keyring),
    },
    Template {
        name: "Door sign",
        about: "A sign with two holes for a cord.",
        cat: Cat::Both,
        material: "Plywood 3 mm",
        text: Some(("Text", "Welcome")),
        second: None,
        fields: &[mm("Width", 200.0, 100.0, 380.0), mm("Height", 85.0, 50.0, 200.0)],
        draw: How::Code(door_sign),
    },
    Template {
        name: "Four coasters",
        about: "A set with four patterns: mandala, waves, honeycomb and wreath. Cork and plywood work well. Names with commas between them each get a coaster.",
        cat: Cat::Both,
        material: "Plywood 3 mm",
        text: Some(("Name", "")),
        second: None,
        fields: &[mm("Diameter", 95.0, 60.0, 120.0)],
        draw: How::Code(coasters),
    },
    Template {
        name: "Box with lid",
        about: "Finger joints hold it together with a little wood glue. Measure your material: the joints depend on its exact thickness.",
        cat: Cat::Both,
        material: "Plywood 3 mm",
        text: Some(("Text on the lid", "Treasures")),
        second: None,
        fields: &[mm("Width", 120.0, 40.0, 400.0), mm("Depth", 80.0, 40.0, 400.0), mm("Height", 50.0, 25.0, 300.0), mm(THICKNESS, 3.0, 1.5, 10.0)],
        draw: How::Code(lid_box),
    },
    Template {
        name: "Pen holder",
        about: "An open box with hearts cut into its sides. Measure your material: the joints depend on its exact thickness.",
        cat: Cat::Both,
        material: "Plywood 3 mm",
        text: Some(("Text on the front", "Pens")),
        second: None,
        fields: &[mm("Width", 75.0, 50.0, 200.0), mm("Depth", 75.0, 50.0, 200.0), mm("Height", 100.0, 60.0, 200.0), mm(THICKNESS, 3.0, 1.5, 6.0)],
        draw: How::Code(pen_holder),
    },
    Template {
        name: "Desk name plate",
        about: "Stands up by itself: the plate slots into two feet, without glue.",
        cat: Cat::Both,
        material: "Plywood 3 mm",
        text: Some(("Name", "Alex Smith")),
        second: None,
        fields: &[mm("Width", 180.0, 100.0, 380.0), mm("Height", 50.0, 35.0, 120.0), mm(THICKNESS, 3.0, 1.5, 10.0)],
        draw: How::Code(name_plate),
    },
    Template {
        name: "Tic-tac-toe",
        about: "A board with five crosses and five rings.",
        cat: Cat::Both,
        material: "Plywood 3 mm",
        text: Some(("Name", "")),
        second: None,
        fields: &[mm("Board size", 110.0, 80.0, 200.0)],
        draw: How::Code(tic_tac_toe),
    },
    Template {
        name: "Gift tags",
        about: "Six tags with your words. Names with commas between them each get a tag. Made for card, thin wood or leather.",
        cat: Cat::Both,
        material: "Paper / card",
        text: Some(("Text", "For you")),
        second: None,
        fields: &[mm("Width", 42.0, 30.0, 80.0), mm("Height", 72.0, 50.0, 120.0)],
        draw: How::Code(gift_tags),
    },
    Template {
        name: "Bookmark",
        about: "A leafy branch with a hole for a ribbon. Made for card, leather or thin wood.",
        cat: Cat::Both,
        material: "Paper / card",
        text: Some(("Name", "")),
        second: None,
        fields: &[mm("Length", 150.0, 100.0, 200.0)],
        draw: How::Code(bookmark),
    },
    Template {
        name: "Ruler",
        about: "Also shows whether your laser moves the right distance: compare it with a real ruler.",
        cat: Cat::Both,
        material: "Plywood 3 mm",
        text: Some(("Name", "")),
        second: None,
        fields: &[count("Length in cm", 15.0, 5.0, 30.0)],
        draw: How::Code(ruler),
    },
    Template {
        name: "Christmas ornaments",
        about: "A star, a tree, a bauble and a snowflake to hang up.",
        cat: Cat::Both,
        material: "Plywood 3 mm",
        text: Some(("Name on the bauble", "")),
        second: None,
        fields: &[mm("Size", 75.0, 50.0, 120.0)],
        draw: How::Code(ornaments),
    },
    Template {
        name: "Jigsaw puzzle",
        about: "Every line is cut once. Put a photo on top of it first, and it is engraved before the pieces are cut.",
        cat: Cat::Cut,
        material: "Plywood 3 mm",
        text: Some(("Name", "")),
        second: None,
        fields: &[mm("Width", 150.0, 60.0, 380.0), mm("Height", 100.0, 60.0, 380.0), count("Pieces across", 5.0, 2.0, 15.0), count("Pieces down", 4.0, 2.0, 15.0)],
        draw: How::Code(jigsaw),
    },
    Template {
        name: "Leaf earrings",
        about: "A light pair with lightly drawn veins. Good in thin wood or leather.",
        cat: Cat::Cut,
        material: "Plywood 3 mm",
        text: None,
        second: None,
        fields: &[mm("Length", 50.0, 30.0, 80.0)],
        draw: How::Code(earrings),
    },
    Template {
        name: "Mandala",
        about: "For a box lid, a notebook or a cutting board.",
        cat: Cat::Engrave,
        material: "Plywood 3 mm",
        text: Some(("Name below", "")),
        second: None,
        fields: &[mm("Diameter", 100.0, 40.0, 300.0)],
        draw: How::Code(|d, o| {
            d.engrave("Mandala", mandala(p(0.0, 0.0), o.n[0] / 2.0));
            name_below(d, o);
        }),
    },
    Template {
        name: "Mountains",
        about: "Peaks, a forest and the sun in a round frame.",
        cat: Cat::Engrave,
        material: "Plywood 3 mm",
        text: Some(("Name below", "")),
        second: None,
        fields: &[mm("Diameter", 110.0, 60.0, 300.0)],
        draw: How::Code(|d, o| {
            d.engrave("Mountains", mountains(o.n[0] / 2.0));
            name_below(d, o);
        }),
    },
    Template {
        name: "Compass rose",
        about: "A classic for travel boxes and maps.",
        cat: Cat::Engrave,
        material: "Plywood 3 mm",
        text: Some(("Name below", "")),
        second: None,
        fields: &[mm("Diameter", 100.0, 50.0, 300.0)],
        draw: How::Code(|d, o| {
            d.engrave("Compass rose", compass(o.n[0] / 2.0));
            name_below(d, o);
        }),
    },
    Template {
        name: "Initial in a wreath",
        about: "One or two letters in a ring of leaves.",
        cat: Cat::Engrave,
        material: "Plywood 3 mm",
        text: Some(("Letters", "K")),
        second: None,
        fields: &[mm("Diameter", 90.0, 40.0, 300.0)],
        draw: How::Code(|d, o| {
            let r = o.n[0] / 2.0;
            d.engrave("Wreath", wreath(p(0.0, 0.0), r));
            d.text(&o.text, BBox::new(p(-r * 0.46, -r * 0.46), p(r * 0.46, r * 0.46)), true);
        }),
    },
    Template {
        name: "Kitchen motto",
        about: "For a cutting board or a wooden spoon rack. Choose any words.",
        cat: Cat::Engrave,
        material: "Solid wood",
        text: Some(("Text", "Made with love")),
        second: None,
        fields: &[mm("Width", 140.0, 60.0, 380.0)],
        draw: How::Code(motto),
    },
];

// ---------------------------------------------------------------- collecting pieces

#[derive(Default)]
struct Draw {
    /// Name and contents of each piece. Engravings without an outline are not pieces and have no name.
    pieces: Vec<(String, Vec<(OpKind, Object)>)>,
}

impl Draw {
    /// Begin a piece: an outline with its holes. What is drawn next lies on it.
    fn piece(&mut self, name: impl Into<String>, paths: Vec<Path>) {
        self.pieces.push((name.into(), vec![]));
        let s = Sub { paths, even_odd: true, ..Default::default() };
        self.add(OpKind::Cut, "outline", Affine::IDENTITY, Shape::Vector(Arc::new(vec![s])));
    }
    fn add(&mut self, kind: OpKind, what: &str, xf: Affine, shape: Shape) {
        if self.pieces.is_empty() {
            self.pieces.push((String::new(), vec![]));
        }
        let (name, v) = self.pieces.last_mut().expect("just added");
        let name = if name.is_empty() { what.to_string() } else { format!("{name} ({what})") };
        let o = Object::new(name, 0, xf, shape);
        if !o.local_box().is_empty() {
            v.push((kind, o));
        }
    }
    fn engrave(&mut self, what: &str, subs: Vec<Sub>) {
        self.add(OpKind::Engrave, what, Affine::IDENTITY, Shape::Vector(Arc::new(subs)));
    }
    fn lines(&mut self, what: &str, paths: Vec<Path>) {
        let subs = paths.into_iter().map(|q| Sub { paths: vec![q], even_odd: true, ..Default::default() }).collect();
        self.add(OpKind::Score, what, Affine::IDENTITY, Shape::Vector(Arc::new(subs)));
    }
    /// Text as large as the area allows. It stays text, so it can still be edited.
    fn text(&mut self, t: &str, area: BBox, bold: bool) {
        self.text_in(t, area, import::default_font(), bold, false);
    }
    /// The same in a serif font, for boards.
    fn serif(&mut self, t: &str, area: BBox, bold: bool) {
        static FONT: LazyLock<String> = LazyLock::new(|| {
            let have = import::font_families();
            ["Georgia", "Palatino Linotype", "Times New Roman", "DejaVu Serif", "Liberation Serif", "Noto Serif"].iter().find(|n| have.iter().any(|h| h == *n)).map_or_else(import::default_font, |n| n.to_string())
        });
        self.text_in(t, area, FONT.clone(), bold, !bold);
    }
    /// A piece of clipart, as large as the area allows and in the middle of it. Gives back the space it takes.
    fn clip(&mut self, id: &str, area: BBox, flip: bool) -> BBox {
        let Some(q) = clipart::find(id) else { return area };
        let fit = |d: &clipart::Drawing| (area.w() / d.area.0).min(area.h() / d.area.1);
        let first = &q.sizes[0];
        let d = q.at(first.size * fit(first));
        let (k, c) = (fit(d), area.center());
        let xf = Affine::translate(-d.area.0 / 2.0, -d.area.1 / 2.0).then(Affine::scale(if flip { -k } else { k }, k)).then(Affine::translate(c.x, c.y));
        self.add(OpKind::Score, &q.name, xf, Shape::Vector(Arc::new(vec![Sub { paths: d.paths(), ..Default::default() }])));
        if let Some(o) = self.pieces.last_mut().and_then(|q| q.1.last_mut()) {
            o.1.clip = id.into();
        }
        let half = p(d.area.0 * k / 2.0, d.area.1 * k / 2.0);
        BBox::new(c - half, c + half)
    }
    fn text_in(&mut self, t: &str, area: BBox, font: String, bold: bool, italic: bool) {
        if t.trim().is_empty() {
            return;
        }
        let mut spec = TextSpec { text: t.trim().into(), font, size: 10.0, bold, italic, ..Default::default() };
        let size = |s: &TextSpec| import::text(s).iter().fold(BBox::EMPTY, |b, s| b.union(&s.bbox()));
        let b = size(&spec);
        if b.is_empty() || b.w() <= 0.0 || b.h() <= 0.0 {
            return;
        }
        spec.size = ((area.w() / b.w()).min(area.h() / b.h()) * 100.0).floor().max(10.0) / 10.0;
        let subs = import::text(&spec);
        let at = area.center() - subs.iter().fold(BBox::EMPTY, |b, s| b.union(&s.bbox())).center();
        self.add(OpKind::Engrave, "text", Affine::translate(at.x, at.y), Shape::Text(spec, Arc::new(subs)));
    }
    /// Lay the pieces out next to each other and number them.
    fn finish(self, bed: (f64, f64)) -> Vec<(OpKind, Object)> {
        const GAP: f64 = 3.0;
        let boxes: Vec<BBox> = self.pieces.iter().map(|q| q.1.iter().fold(BBox::EMPTY, |b, o| b.union(&o.1.bbox()))).collect();
        let sizes: Vec<(f64, f64)> = boxes.iter().map(|b| (b.w().max(0.0), b.h().max(0.0))).collect();
        // When the bed is too small they still get laid out: the gallery shows it and says so.
        // A compact block, rather than a long strip, leaves room for other things.
        let need = sizes.iter().map(|s| (s.0 + GAP) * (s.1 + GAP)).sum::<f64>().sqrt();
        let square = (0..12).map(|k| need * 1.08f64.powi(k)).find_map(|q| arrange::pack(&sizes, (q.min(bed.0), q.min(bed.1)), GAP, false));
        let spots = square
            .or_else(|| arrange::pack(&sizes, bed, GAP, false))
            .or_else(|| arrange::pack(&sizes, (1e4, 1e4), GAP, false))
            .unwrap_or_default();
        let mut out = vec![];
        for (n, (((name, v), b), s)) in self.pieces.into_iter().zip(boxes).zip(spots).enumerate() {
            for (kind, mut o) in v {
                o.xf = o.xf.then(Affine::translate(s.at.x - b.min.x, s.at.y - b.min.y));
                o.group = if name.is_empty() { 0 } else { n as u64 + 1 };
                out.push((kind, o));
            }
        }
        out
    }
}

// ---------------------------------------------------------------- shapes

fn ccw(mut q: Path) -> Path {
    if q.edges().map(|(a, b)| a.x * b.y - b.x * a.y).sum::<f64>() < 0.0 {
        q.pts.reverse();
    }
    q
}

fn combine(a: &[Path], b: &[Path], rule: OverlayRule) -> Vec<Path> {
    let raw = |v: &[Path]| -> Vec<Vec<[f64; 2]>> { v.iter().map(|q| q.pts.iter().map(|v| [v.x, v.y]).collect()).collect() };
    let shapes = raw(a).overlay(&raw(b), rule, FillRule::NonZero);
    shapes.into_iter().flatten().map(|c| Path::new(c.into_iter().map(|v| p(v[0], v[1])).collect(), true)).collect()
}
fn union(v: &[Path]) -> Vec<Path> {
    combine(v, &[], OverlayRule::Union)
}
fn minus(a: &[Path], b: &[Path]) -> Vec<Path> {
    combine(a, b, OverlayRule::Difference)
}
fn within(a: &[Path], b: &[Path]) -> Vec<Path> {
    combine(a, b, OverlayRule::Intersect)
}

fn dark(paths: Vec<Path>) -> Sub {
    Sub { paths, ..Default::default() }
}
fn blank(paths: Vec<Path>) -> Sub {
    Sub { paths, erase: true, ..Default::default() }
}
fn polar(c: P, a: f64, r: f64) -> P {
    p(c.x + r * a.cos(), c.y + r * a.sin())
}
fn disc(c: P, r: f64) -> Path {
    Path::ellipse(c, r, r)
}
fn ring(c: P, r: f64, width: f64) -> Sub {
    Sub { paths: vec![disc(c, r), disc(c, r - width)], even_odd: true, ..Default::default() }
}

fn rounded(x: f64, y: f64, w: f64, h: f64, r: f64) -> Path {
    let r = r.min(w / 2.0).min(h / 2.0);
    let n = segments_for(r, PI / 2.0, 0.01).max(6);
    let mut pts = vec![];
    for (k, c) in [p(x + w - r, y + r), p(x + w - r, y + h - r), p(x + r, y + h - r), p(x + r, y + r)].into_iter().enumerate() {
        for i in 0..=n {
            pts.push(polar(c, (k as f64 - 1.0 + i as f64 / n as f64) * PI / 2.0, r));
        }
    }
    Path::new(pts, true)
}

/// A rectangle with corners scooped out, like an old ticket.
fn plaque(x: f64, y: f64, w: f64, h: f64, r: f64) -> Path {
    let mut pts = vec![];
    for (k, c) in [p(x + w, y), p(x + w, y + h), p(x, y + h), p(x, y)].into_iter().enumerate() {
        for i in 0..=16 {
            pts.push(polar(c, PI * (1.0 + k as f64 / 2.0) - i as f64 / 16.0 * PI / 2.0, r));
        }
    }
    Path::new(pts, true)
}

fn star(c: P, points: usize, r1: f64, r2: f64) -> Path {
    let n = points * 2;
    Path::new((0..n).map(|i| polar(c, PI / 2.0 + i as f64 / n as f64 * TAU, if i % 2 == 0 { r1 } else { r2 })).collect(), true)
}

fn heart(c: P, w: f64) -> Path {
    let k = w / 32.0;
    let at = |t: f64| p(c.x + 16.0 * t.sin().powi(3) * k, c.y + (13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos() + 2.5) * k);
    ccw(Path::new((0..72).map(|i| at(i as f64 / 72.0 * TAU)).collect(), true))
}

/// A leaf pointing away from `c`, from radius r0 to r1.
fn petal(c: P, angle: f64, r0: f64, r1: f64, half: f64) -> Path {
    const N: usize = 18;
    let (dir, side) = (polar(p(0.0, 0.0), angle, 1.0), polar(p(0.0, 0.0), angle + PI / 2.0, 1.0));
    let at = |t: f64, s: f64| {
        let (r, w) = (r0 + (r1 - r0) * t, half * (PI * t).sin() * s);
        p(c.x + dir.x * r + side.x * w, c.y + dir.y * r + side.y * w)
    };
    let up = (0..=N).map(|i| at(i as f64 / N as f64, -1.0));
    let down = (1..N).rev().map(|i| at(i as f64 / N as f64, 1.0));
    Path::new(up.chain(down).collect(), true)
}

/// A pen line of some width, with round ends.
fn pen(pts: &[P], width: f64) -> Vec<Path> {
    let r = width / 2.0;
    let mut v: Vec<Path> = pts.iter().map(|q| disc(*q, r)).collect();
    for w in pts.windows(2) {
        let l = w[0].dist(w[1]);
        if l > 1e-9 {
            let n = p((w[1].y - w[0].y) / l * r, (w[0].x - w[1].x) / l * r);
            v.push(ccw(Path::new(vec![w[0] + n, w[1] + n, w[1] - n, w[0] - n], true)));
        }
    }
    v
}

/// A flat bar between two points, square at the ends.
fn bar(a: P, b: P, width: f64) -> Path {
    let l = a.dist(b).max(1e-9);
    let n = p((b.y - a.y) / l * width / 2.0, (a.x - b.x) / l * width / 2.0);
    ccw(Path::new(vec![a + n, b + n, b - n, a - n], true))
}

/// Letters that are part of a drawing.
fn letters(t: &str, c: P, height: f64) -> Vec<Sub> {
    let mut v = import::text(&TextSpec { text: t.into(), font: import::default_font(), size: height * 1.4, ..Default::default() });
    let m = v.iter().fold(BBox::EMPTY, |b, s| b.union(&s.bbox())).center();
    let xf = Affine::translate(c.x - m.x, c.y - m.y);
    for q in v.iter_mut().flat_map(|s| s.paths.iter_mut().chain(s.ink.iter_mut().flatten())) {
        *q = q.transformed(&xf);
    }
    v
}

// ---------------------------------------------------------------- patterns

fn petals(out: &mut Vec<Sub>, c: P, n: usize, (r0, r1): (f64, f64), half: f64, line: f64) {
    for i in 0..n {
        let a = i as f64 / n as f64 * TAU + PI / 2.0;
        out.push(dark(vec![petal(c, a, r0, r1, half)]));
        let slim = half - line * 1.2;
        if slim > line {
            out.push(blank(vec![petal(c, a, r0 + line * 2.5, r1 - line * 2.5, slim)]));
            out.push(dark(vec![petal(c, a, r0 + (r1 - r0) * 0.22, r1 - (r1 - r0) * 0.22, slim * 0.45)]));
        }
    }
}

fn mandala(c: P, r: f64) -> Vec<Sub> {
    let line = r * 0.014;
    let mut v = vec![];
    petals(&mut v, c, 24, (r * 0.62, r), r * 0.105, line);
    v.extend((0..24).map(|i| dark(vec![disc(polar(c, (i as f64 + 0.5) / 24.0 * TAU + PI / 2.0, r * 0.95), r * 0.02)])));
    v.push(blank(vec![disc(c, r * 0.68)]));
    v.push(ring(c, r * 0.67, line * 1.5));
    petals(&mut v, c, 16, (r * 0.30, r * 0.63), r * 0.085, line);
    v.extend((0..16).map(|i| dark(vec![disc(polar(c, (i as f64 + 0.5) / 16.0 * TAU + PI / 2.0, r * 0.59), r * 0.018)])));
    v.push(blank(vec![disc(c, r * 0.35)]));
    v.push(ring(c, r * 0.34, line * 1.5));
    petals(&mut v, c, 8, (r * 0.05, r * 0.31), r * 0.075, line);
    v.push(dark(vec![disc(c, r * 0.045)]));
    v
}

fn waves(c: P, r: f64) -> Vec<Sub> {
    let round = [disc(c, r)];
    let step = r * 0.2;
    (-5..=5)
        .map(|k| {
            let y = |x: f64| c.y + k as f64 * step + (x / r * PI * 2.0 + k as f64 * 0.9).sin() * step * 0.42;
            let xs = |i: i32| c.x + r * 1.05 * (i as f64 / 40.0 - 1.0);
            let half = step * (0.16 + 0.03 * k as f64);
            let low = (0..=80).map(|i| p(xs(i), y(xs(i) - c.x) - half));
            let high = (0..=80).rev().map(|i| p(xs(i), y(xs(i) - c.x) + half));
            dark(within(&[Path::new(low.chain(high).collect(), true)], &round))
        })
        .filter(|s| !s.paths.is_empty())
        .collect()
}

fn honeycomb(c: P, r: f64) -> Vec<Sub> {
    let size = r * 0.17;
    let hex = |q: P, s: f64| Path::new((0..6).map(|i| polar(q, PI / 6.0 + i as f64 / 6.0 * TAU, s)).collect(), true);
    let mut v = vec![];
    for row in -7i32..=7 {
        for col in -7i32..=7 {
            let q = p(c.x + (col as f64 + (row.rem_euclid(2)) as f64 * 0.5) * size * 3f64.sqrt(), c.y + row as f64 * size * 1.5);
            if q.dist(c) + size > r {
                continue;
            }
            // Some cells are filled with honey.
            let full = (row * 5 + col * 3).rem_euclid(7) < 2;
            v.push(dark(vec![hex(q, size * 0.9)]));
            if !full {
                v.push(blank(vec![hex(q, size * 0.72)]));
            }
        }
    }
    v
}

fn wreath(c: P, r: f64) -> Vec<Sub> {
    let (stem, len) = (r * 0.8, r * 0.25);
    let mut v = vec![ring(c, stem + r * 0.009, r * 0.018)];
    const N: usize = 26;
    for i in 0..N {
        let a = i as f64 / N as f64 * TAU;
        let (at, along) = (polar(c, a, stem), a + PI / 2.0);
        v.push(dark(vec![petal(at, along - 0.62, 0.0, len, r * 0.05)]));
        v.push(dark(vec![petal(at, along + 0.62, 0.0, len, r * 0.05)]));
        if i % 2 == 0 {
            v.push(dark(vec![disc(polar(c, a + 0.05, r * 0.965), r * 0.022)]));
        }
    }
    v
}

/// A stem from `a` to `b` with leaves on both sides.
fn branch(a: P, b: P, bend: f64, leaf: f64, n: usize) -> Vec<Sub> {
    let l = a.dist(b);
    let (dir, side) = (p((b.x - a.x) / l, (b.y - a.y) / l), p((a.y - b.y) / l, (b.x - a.x) / l));
    let at = |t: f64| {
        let w = (t * PI * 1.5).sin() * bend;
        p(a.x + dir.x * l * t + side.x * w, a.y + dir.y * l * t + side.y * w)
    };
    let stem: Vec<P> = (0..=40).map(|i| at(i as f64 / 40.0)).collect();
    let mut v = vec![dark(pen(&stem, leaf * 0.06))];
    let heading = dir.y.atan2(dir.x);
    for i in 0..n {
        let t = 0.1 + 0.86 * i as f64 / n as f64;
        let turn = if i % 2 == 0 { 0.75 } else { -0.75 };
        let size = leaf * (1.0 - 0.4 * t);
        v.push(dark(vec![petal(at(t), heading + turn, 0.0, size, size * 0.2)]));
        v.push(blank(vec![bar(polar(at(t), heading + turn, size * 0.25), polar(at(t), heading + turn, size * 0.8), size * 0.03)]));
    }
    v.push(dark(vec![petal(at(1.0), heading, 0.0, leaf * 0.6, leaf * 0.12)]));
    v
}

fn mountains(r: f64) -> Vec<Sub> {
    let o = p(0.0, 0.0);
    let clip = [disc(o, r * 0.94)];
    let poly = |v: &[(f64, f64)]| ccw(Path::new(v.iter().map(|q| p(q.0 * r, q.1 * r)).collect(), true));
    let cut = |v: Vec<Path>| dark(within(&v, &clip));
    let mut v = vec![];
    // Sun with rays, behind everything else.
    let sun = p(r * 0.30, r * 0.50);
    v.push(dark(vec![disc(sun, r * 0.15)]));
    v.push(dark((0..16).map(|i| i as f64 / 16.0 * TAU).map(|a| bar(polar(sun, a, r * 0.19), polar(sun, a, r * if a % 0.7 < 0.35 { 0.25 } else { 0.29 }), r * 0.018)).collect()));
    // Each peak hides what is behind it, then shows a dark side and a snowy one.
    for (x, top, half) in [(0.52, 0.22, 0.62), (-0.50, 0.36, 0.60), (0.02, 0.60, 0.72)] {
        let base = -0.45;
        let whole = [(x - half, base), (x + half, base), (x, top)];
        v.push(blank(vec![poly(&whole)]));
        let ridge = [(x, top), (x + 0.05, top - 0.20), (x - 0.03, top - 0.38), (x + 0.07, top - 0.58), (x, base)];
        let mut shade = ridge.to_vec();
        shade.push((x + half, base));
        v.push(cut(vec![poly(&shade)]));
        v.push(cut(pen(&[p((x - half) * r, base * r), p(x * r, top * r)], r * 0.02)));
        for k in 0..4 {
            let t = 0.30 + 0.16 * k as f64;
            let from = p((x - half * t) * r, (top - (top - base) * t) * r);
            v.push(cut(pen(&[from, p(from.x + r * 0.05, from.y - r * 0.08), p(from.x + r * 0.06, from.y - r * 0.15)], r * 0.012)));
        }
    }
    // Forest.
    let mut hill: Vec<(f64, f64)> = (0..=40).map(|i| i as f64 / 20.0 - 1.0).map(|x| (x, -0.42 + 0.05 * (x * 5.0).sin())).collect();
    let edge = hill.clone();
    hill.extend([(1.0, -1.0), (-1.0, -1.0)]);
    v.push(blank(vec![poly(&hill)]));
    let mut woods = vec![];
    for i in 0..23 {
        let q = edge[(i * 40 / 22).min(40)];
        let h = r * (0.20 + 0.09 * ((i * 7 % 5) as f64 / 4.0));
        woods.extend(pine(p(q.0 * r, (q.1 - 0.10) * r), h));
    }
    let low: Vec<(f64, f64)> = hill.iter().map(|q| (q.0, if q.1 > -0.9 { q.1 - 0.07 } else { q.1 })).collect();
    woods.push(poly(&low));
    v.push(cut(union(&woods)));
    // A winding river.
    let bank = |w: f64| (0..=20).map(|i| i as f64 / 20.0).map(move |t| p(r * (0.05 + 0.16 * (t * 6.0).sin() * t + w * (0.01 + 0.11 * t)), r * (-0.50 - 0.5 * t)));
    v.push(blank(vec![ccw(Path::new(bank(-1.0).chain(bank(1.0).collect::<Vec<_>>().into_iter().rev()).collect(), true))]));
    v.push(ring(o, r, r * 0.03));
    v
}

fn pine(at: P, h: f64) -> Vec<Path> {
    let tri = |y: f64, w: f64, t: f64| Path::new(vec![p(at.x - w * h, at.y + y * h), p(at.x + w * h, at.y + y * h), p(at.x, at.y + (y + t) * h)], true);
    vec![Path::rect(at.x - 0.04 * h, at.y, 0.08 * h, 0.2 * h), tri(0.15, 0.27, 0.42), tri(0.38, 0.21, 0.38), tri(0.60, 0.15, 0.40)]
}

fn compass(r: f64) -> Vec<Sub> {
    let o = p(0.0, 0.0);
    let line = r * 0.014;
    let mut v = vec![ring(o, r * 0.76, line * 1.6), ring(o, r * 0.70, line)];
    v.push(dark((0..72).map(|i| i as f64 / 72.0 * TAU).map(|a| bar(polar(o, a, r * 0.70), polar(o, a, r * 0.745), line * 0.8)).collect()));
    let points = |v: &mut Vec<Sub>, turn: f64, long: f64, waist: f64| {
        let star: Vec<P> = (0..8).map(|i| polar(o, turn + i as f64 / 8.0 * TAU, if i % 2 == 0 { long } else { waist })).collect();
        v.push(blank(vec![Path::new(star.clone(), true)]));
        for i in (0..8).step_by(2) {
            // One half of every point is dark, the other only outlined.
            v.push(dark(vec![ccw(Path::new(vec![o, star[i], star[(i + 7) % 8]], true))]));
            v.push(dark(pen(&[o, star[i], star[i + 1], o], line)));
        }
    };
    points(&mut v, PI / 4.0, r * 0.52, r * 0.13);
    points(&mut v, 0.0, r * 0.80, r * 0.15);
    v.push(blank(vec![disc(o, r * 0.06)]));
    v.push(ring(o, r * 0.05, line));
    for (t, a) in [("N", 1.0), ("W", 2.0), ("S", 3.0), ("E", 0.0)] {
        v.extend(letters(t, polar(o, a * PI / 2.0, r * 0.91), r * 0.13));
    }
    v
}

fn motto(d: &mut Draw, o: &Opts) {
    let w = o.n[0];
    let (leaf, y) = (w * 0.09, w * 0.19);
    d.engrave("Heart", vec![dark(vec![heart(p(0.0, y), w * 0.09)])]);
    let mut v = branch(p(w * 0.09, y), p(w * 0.36, y), w * 0.012, leaf, 9);
    v.extend(branch(p(-w * 0.09, y), p(-w * 0.36, y), -w * 0.012, leaf, 9));
    d.engrave("Branches", v);
    d.text(&o.text, BBox::new(p(-w / 2.0, -w * 0.09), p(w / 2.0, w * 0.09)), true);
    let line = |a: f64, b: f64| pen(&[p(a * w, -w * 0.15), p(b * w, -w * 0.15)], w * 0.006);
    d.engrave("Line", vec![dark(line(-0.3, -0.04)), dark(line(0.04, 0.3)), dark(vec![heart(p(0.0, -w * 0.15), w * 0.035)])]);
}

/// One name for all, or the next of several with commas between them.
fn name_of(t: &str, i: usize) -> &str {
    let v: Vec<&str> = t.split(',').map(str::trim).filter(|q| !q.is_empty()).collect();
    if v.is_empty() { "" } else { v[i % v.len()] }
}

/// A name under a round picture.
fn name_below(d: &mut Draw, o: &Opts) {
    let r = o.n[0] / 2.0;
    d.text(&o.text, around(0.0, -r * 1.22, r * 1.8, r * 0.28), true);
}

// ---------------------------------------------------------------- things to cut

fn first_burn(d: &mut Draw, o: &Opts) {
    d.piece("Test piece", vec![rounded(0.0, 0.0, 60.0, 40.0, 5.0), disc(p(7.0, 33.0), 2.0)]);
    d.lines("border", vec![rounded(2.5, 2.5, 55.0, 35.0, 3.0)]);
    d.engrave("heart", vec![dark(vec![heart(p(22.0, 20.0), 18.0)])]);
    d.engrave("star", vec![dark(vec![star(p(44.0, 20.0), 5, 9.5, 3.9)])]);
    d.text(&o.text, BBox::new(p(8.0, 4.5), p(52.0, 9.5)), true);
}

fn keyring(d: &mut Draw, o: &Opts) {
    let (w, h) = (o.n[0], o.n[1]);
    let r = (h * 0.1).clamp(2.0, 3.5);
    let hole = h * 0.22 + r;
    d.piece("Keyring", vec![rounded(0.0, 0.0, w, h, h / 2.0), disc(p(hole, h / 2.0), r)]);
    d.lines("border", vec![rounded(1.5, 1.5, w - 3.0, h - 3.0, h / 2.0 - 1.5)]);
    d.text(&o.text, BBox::new(p(hole + r + 2.0, h * 0.24), p(w - h * 0.28, h * 0.76)), true);
}

fn door_sign(d: &mut Draw, o: &Opts) {
    let (w, h) = (o.n[0], o.n[1]);
    let r = h * 0.12;
    let holes = [r * 2.2, w - r * 2.2].map(|x| disc(p(x, h - r * 1.45), 2.5));
    d.piece("Sign", vec![plaque(0.0, 0.0, w, h, r)].into_iter().chain(holes).collect());
    d.lines("border", vec![plaque(3.0, 3.0, w - 6.0, h - 6.0, r)]);
    d.text(&o.text, BBox::new(p(w * 0.12, h * 0.36), p(w * 0.88, h * 0.72)), true);
    let y = h * 0.19;
    let mut v = branch(p(w * 0.5 + h * 0.10, y), p(w * 0.5 + h * 0.55, y), h * 0.02, h * 0.15, 7);
    v.extend(branch(p(w * 0.5 - h * 0.10, y), p(w * 0.5 - h * 0.55, y), -h * 0.02, h * 0.15, 7));
    v.push(dark(vec![heart(p(w * 0.5, y), h * 0.13)]));
    d.engrave("branches", v);
}

fn coasters(d: &mut Draw, o: &Opts) {
    let r = o.n[0] / 2.0;
    let c = p(r, r);
    let middle = |mut v: Vec<Sub>| {
        v.push(dark(vec![star(c, 8, r * 0.38, r * 0.16)]));
        v.push(blank(vec![disc(c, r * 0.07)]));
        v
    };
    for (i, mut v) in [mandala(c, r * 0.9), waves(c, r * 0.88), honeycomb(c, r * 0.95), middle(wreath(c, r * 0.92))].into_iter().enumerate() {
        d.piece(format!("Coaster {}", i + 1), vec![disc(c, r)]);
        let name = name_of(&o.text, i);
        if !name.is_empty() {
            // A label across the pattern
            let label = |k: f64| rounded(c.x - r * (0.76 + k), c.y - r * (0.2 + k), r * 2.0 * (0.76 + k), r * 2.0 * (0.2 + k), r * 0.2);
            v.extend([blank(vec![label(0.06)]), dark(vec![label(0.025)]), blank(vec![label(0.0)])]);
        }
        d.engrave("pattern", v);
        d.text(name, around(c.x, c.y, r * 1.3, r * 0.24), true);
    }
}

fn tic_tac_toe(d: &mut Draw, o: &Opts) {
    let w = o.n[0];
    let cell = (w - 10.0) / 3.0;
    // A name gets a strip of its own in front of the squares.
    let strip = if o.text.trim().is_empty() { 0.0 } else { w * 0.14 };
    d.piece("Board", vec![rounded(0.0, -strip, w, w + strip, 6.0)]);
    d.text(&o.text, BBox::new(p(8.0, 5.0 - strip), p(w - 8.0, 3.0)), true);
    let bars: Vec<Path> = [5.0 + cell, 5.0 + cell * 2.0].into_iter().flat_map(|k| [bar(p(k, 6.0), p(k, w - 6.0), 1.2), bar(p(6.0, k), p(w - 6.0, k), 1.2)]).collect();
    d.engrave("grid", vec![dark(bars)]);
    let r = cell * 0.36;
    let k = r * 0.72;
    for i in 1..=5 {
        d.piece(format!("Cross {i}"), union(&[bar(p(-k, -k), p(k, k), r * 0.5), bar(p(-k, k), p(k, -k), r * 0.5)]));
    }
    for i in 1..=5 {
        d.piece(format!("Ring {i}"), vec![disc(p(0.0, 0.0), r), disc(p(0.0, 0.0), r * 0.5)]);
    }
}

fn gift_tags(d: &mut Draw, o: &Opts) {
    let (w, h) = (o.n[0], o.n[1]);
    let c = w * 0.25;
    for i in 1..=6 {
        let edge = Path::new(vec![p(0.0, 0.0), p(w, 0.0), p(w, h - c), p(w - c, h), p(c, h), p(0.0, h - c)], true);
        d.piece(format!("Tag {i}"), vec![edge, disc(p(w / 2.0, h - 7.0), 2.2)]);
        d.text(name_of(&o.text, i - 1), BBox::new(p(w * 0.12, h * 0.42), p(w * 0.88, h * 0.62)), true);
        let line = |y: f64| dark(vec![bar(p(w * 0.15, h * y), p(w * 0.85, h * y), 0.35)]);
        match i % 3 {
            1 => d.engrave("heart", vec![dark(vec![heart(p(w / 2.0, h * 0.23), w * 0.3)])]),
            2 => d.engrave("star", vec![dark(vec![star(p(w / 2.0, h * 0.22), 5, w * 0.19, w * 0.08)])]),
            _ => d.engrave("lines", vec![line(0.30), line(0.20), line(0.10)]),
        }
    }
}

fn bookmark(d: &mut Draw, o: &Opts) {
    let (w, h) = (40.0, o.n[0]);
    d.piece("Bookmark", vec![rounded(0.0, 0.0, w, h, 5.0), disc(p(w / 2.0, h - 9.0), 2.5)]);
    d.lines("border", vec![rounded(2.5, 2.5, w - 5.0, h - 5.0, 3.0)]);
    d.text(&o.text, BBox::new(p(6.0, 7.0), p(w - 6.0, 16.0)), true);
    let low = if o.text.trim().is_empty() { 9.0 } else { 20.0 };
    d.engrave("branch", branch(p(w / 2.0, low), p(w / 2.0, h - 28.0), 3.5, 17.0, ((h - 31.0 - low) / 7.0) as usize));
}

/// The marks are on the far edge: with the numbers upright it counts from left to right along the line to draw.
fn ruler(d: &mut Draw, o: &Opts) {
    let cm = o.n[0].round() as usize;
    let (w, h) = (cm as f64 * 10.0 + 20.0, 34.0);
    d.piece("Ruler", vec![rounded(0.0, 0.0, w, h, 4.0), disc(p(w - 9.0, 8.0), 2.5)]);
    let tick = |i: usize| {
        let x = 10.0 + i as f64;
        let l = if i % 10 == 0 { 9.0 } else if i % 5 == 0 { 6.5 } else { 4.0 };
        // Clear of the edge, so the lines are not cut off.
        Path::new(vec![p(x, h - 0.6), p(x, h - l)], false)
    };
    d.lines("marks", (0..=cm * 10).map(tick).collect());
    d.engrave("numbers", (0..=cm).flat_map(|i| letters(&i.to_string(), p(10.0 + i as f64 * 10.0, h - 13.0), 4.6)).collect());
    d.engrave("cm", letters("cm", p(11.5, 8.0), 3.4));
    // A leafy branch fills the front, or what the name leaves free on both sides of it.
    let (l, r) = (20.0, w - 18.0);
    d.text(&o.text, BBox::new(p(l, 3.8), p(r, 12.2)), true);
    let name = d.pieces.last().and_then(|q| q.1.last()).filter(|q| matches!(q.1.shape, Shape::Text(..))).map(|q| q.1.bbox());
    let free = name.map_or(vec![(l, r)], |b| vec![(b.min.x - 4.0, l), (b.max.x + 4.0, r)]);
    let leaves = free.into_iter().filter(|q| (q.1 - q.0).abs() > 12.0).flat_map(|(a, b)| branch(p(a, 8.0), p(b, 8.0), 1.6, 6.0, ((b - a).abs() / 5.5) as usize)).collect::<Vec<_>>();
    if !leaves.is_empty() {
        d.engrave("branch", leaves);
    }
}

fn ornaments(d: &mut Draw, o: &Opts) {
    let s = o.n[0];
    let r = s / 2.0;
    let z = p(0.0, 0.0);
    // A loop at the top for the thread.
    let hang = |shape: Vec<Path>, top: f64| {
        let c = p(0.0, top);
        minus(&union(&shape.into_iter().chain([disc(c, 4.0)]).collect::<Vec<_>>()), &[disc(c, 1.8)])
    };

    d.piece("Star", hang(vec![star(z, 5, r, r * 0.48)], r));
    let mut v = vec![dark(vec![star(z, 5, r * 0.72, r * 0.34)]), blank(vec![star(z, 5, r * 0.64, r * 0.30)])];
    v.push(dark(vec![star(z, 5, r * 0.42, r * 0.17)]));
    d.engrave("pattern", v);

    let y = |v: f64| -r + v * s;
    let layer = |a: f64, w: f64, b: f64| Path::new(vec![p(-w * s, y(a)), p(w * s, y(a)), p(0.0, y(b))], true);
    d.piece("Tree", hang(vec![Path::rect(-0.07 * s, y(0.0), 0.14 * s, 0.2 * s), layer(0.13, 0.38, 0.62), layer(0.36, 0.30, 0.82), layer(0.58, 0.22, 1.0)], y(1.0)));
    let balls = [(-0.20, 0.20), (0.02, 0.24), (0.22, 0.19), (-0.12, 0.43), (0.12, 0.45), (0.0, 0.64)];
    d.engrave("baubles", balls.iter().map(|q| dark(vec![disc(p(q.0 * s, y(q.1)), 0.03 * s)])).collect());
    let swag = |a: f64, w: f64| dark(pen(&(0..=16).map(|i| i as f64 / 8.0 - 1.0).map(|t| p(t * w * s, y(a + 0.05 * t * t + 0.02 * t))).collect::<Vec<_>>(), 0.012 * s));
    d.engrave("garlands", vec![swag(0.30, 0.17), swag(0.52, 0.11)]);

    let c = p(0.0, -r * 0.08);
    let b = r * 0.88;
    d.piece("Bauble", hang(vec![disc(c, b)], c.y + b + 2.0));
    let band = |at: f64| dark(within(&[Path::rect(-b, c.y + at * b, 2.0 * b, b * 0.06)], &[disc(c, b * 0.9)]));
    let mut v = vec![band(0.30), band(-0.36)];
    if o.text.trim().is_empty() {
        v.extend((-3..=3).map(|i| dark(vec![star(p(i as f64 * b * 0.24, c.y), 6, b * 0.11, b * 0.045)])));
    }
    v.push(dark(vec![star(p(0.0, c.y + b * 0.62), 5, b * 0.15, b * 0.06)]));
    v.push(dark(vec![heart(p(0.0, c.y - b * 0.64), b * 0.26)]));
    d.engrave("pattern", v);
    d.text(&o.text, around(0.0, c.y, b * 1.6, b * 0.36), true);

    let mut arms = vec![disc(z, r * 0.22)];
    for i in 0..6 {
        let a = PI / 2.0 + i as f64 / 6.0 * TAU;
        arms.push(bar(z, polar(z, a, r * 0.97), r * 0.13));
        for (at, len) in [(0.42, 0.30), (0.68, 0.24)] {
            for turn in [-PI / 3.0, PI / 3.0] {
                let from = polar(z, a, r * at);
                arms.push(bar(from, polar(from, a + turn, r * len), r * 0.11));
            }
        }
    }
    d.piece("Snowflake", minus(&hang(arms, r), &[star(z, 6, r * 0.13, r * 0.07)]));
}

fn jigsaw(d: &mut Draw, o: &Opts) {
    let (w, h, nx, ny) = (o.n[0], o.n[1], o.n[2] as usize, o.n[3] as usize);
    let (cw, ch) = (w / nx as f64, h / ny as f64);
    // The size of the knobs follows the shorter side, so they never meet.
    let s = cw.min(ch);
    let mut seed = 5u32;
    let mut rnd = |k: f64| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((seed >> 16) as f64 / 65535.0 * 2.0 - 1.0) * k
    };
    let mut side = |cells: usize, len: f64, map: &dyn Fn(f64, f64) -> P| {
        let mut pts = vec![map(0.0, 0.0)];
        for i in 0..cells {
            let (up, b, c, e) = (if rnd(1.0) > 0.0 { 1.0 } else { -1.0 }, rnd(0.03), rnd(0.03), rnd(0.02));
            let t = 0.1;
            let q = |u: f64, v: f64| map(i as f64 * len + len / 2.0 + (u - 0.5) * s, v * s * up);
            let ends = [map(i as f64 * len, 0.0), map((i + 1) as f64 * len, 0.0)];
            let k = [
                ends[0], q(0.2, 0.0), q(0.5 + b + e, -t + c), q(0.5 - t + b, t + c),
                q(0.5 - 2.0 * t + b - e, 3.0 * t + c), q(0.5 + 2.0 * t + b - e, 3.0 * t + c), q(0.5 + t + b, t + c),
                q(0.5 + b + e, -t + c), q(0.8, 0.0), ends[1],
            ];
            for j in [0, 3, 6] {
                cubic(&mut pts, k[j], k[j + 1], k[j + 2], k[j + 3], 0.02);
            }
        }
        Path::new(pts, false)
    };
    let mut paths = vec![rounded(0.0, 0.0, w, h, 3.0)];
    for j in 1..ny {
        paths.push(side(nx, cw, &|u, v| p(u, j as f64 * ch + v)));
    }
    for i in 1..nx {
        paths.push(side(ny, ch, &|u, v| p(i as f64 * cw + v, u)));
    }
    d.piece("Puzzle", paths);
    // Engraved before the pieces are cut
    d.text(&o.text, around(w / 2.0, h / 2.0, w * 0.84, h * 0.4), true);
}

fn earrings(d: &mut Draw, o: &Opts) {
    let l = o.n[0];
    for i in 1..=2 {
        let (z, down) = (p(0.0, 0.0), -PI / 2.0);
        d.piece(format!("Earring {i}"), vec![petal(z, down, 0.0, l, l * 0.22), disc(p(0.0, -l * 0.13), 0.9)]);
        let mut v = vec![Path::new(vec![p(0.0, -l * 0.20), p(0.0, -l * 0.93)], false)];
        for k in 0..5 {
            let y = -l * (0.36 + 0.11 * k as f64);
            let x = l * 0.15 * (PI * (0.30 + 0.11 * k as f64)).sin();
            v.push(Path::new(vec![p(-x, y + l * 0.07), p(0.0, y), p(x, y + l * 0.07)], false));
        }
        d.lines("veins", v);
    }
}

fn name_plate(d: &mut Draw, o: &Opts) {
    let (w, h, t) = (o.n[0], o.n[1], o.n[2]);
    let slot = 10.0;
    let slots = [w * 0.2, w * 0.8].map(|x| Path::rect(x - t / 2.0, -1.0, t, slot + 1.0));
    d.piece("Plate", minus(&[rounded(0.0, 0.0, w, h, 5.0)], &slots));
    d.text(&o.text, BBox::new(p(w * 0.08, slot + 4.0), p(w * 0.92, h - 6.0)), true);
    for i in 1..=2 {
        let foot = Path::new(vec![p(0.0, 0.0), p(60.0, 0.0), p(60.0, 6.0), p(42.0, 20.0), p(18.0, 20.0), p(0.0, 6.0)], true);
        d.piece(format!("Foot {i}"), minus(&[foot], &[Path::rect(30.0 - t / 2.0, slot, t, 20.0)]));
    }
}

// ---------------------------------------------------------------- boxes

#[derive(Clone, Copy)]
enum Edge {
    Plain,
    /// Keeps the first, third, … finger.
    Even,
    /// Keeps the second, fourth, …
    Odd,
}

/// An odd number of fingers, so both ends of an edge look the same.
fn fingers(len: f64, t: f64) -> usize {
    ((len / (3.0 * t).max(8.0)) as usize | 1).max(3)
}

/// Edges in the order bottom, right, top, left.
fn panel(w: f64, h: f64, t: f64, edges: [Edge; 4]) -> Vec<Path> {
    let mut gone = vec![];
    for (k, e) in edges.into_iter().enumerate() {
        let skip = match e {
            Edge::Plain => continue,
            Edge::Even => 1,
            Edge::Odd => 0,
        };
        let len = if k % 2 == 0 { w } else { h };
        let n = fingers(len, t);
        let f = len / n as f64;
        for i in (skip..n).step_by(2) {
            // Reach a little past the outside, so nothing thin is left standing there.
            let (a, l) = (i as f64 * f, f);
            let (a, l) = (if i == 0 { a - 1.0 } else { a }, l + if i == 0 { 1.0 } else { 0.0 } + if i + 1 == n { 1.0 } else { 0.0 });
            gone.push(match k {
                0 => Path::rect(a, -1.0, l, t + 1.0),
                1 => Path::rect(w - t, a, t + 1.0, l),
                2 => Path::rect(a, h - t, l, t + 1.0),
                _ => Path::rect(-1.0, a, t + 1.0, l),
            });
        }
    }
    minus(&[Path::rect(0.0, 0.0, w, h)], &gone)
}

/// Bottom, front, back, left and right of an open box, measured outside.
fn box_panels(w: f64, d: f64, h: f64, t: f64) -> [(&'static str, Vec<Path>); 5] {
    use Edge::*;
    [
        ("Bottom", panel(w, d, t, [Odd; 4])),
        ("Front", panel(w, h, t, [Even, Even, Plain, Even])),
        ("Back", panel(w, h, t, [Even, Even, Plain, Even])),
        ("Left", panel(d, h, t, [Even, Odd, Plain, Odd])),
        ("Right", panel(d, h, t, [Even, Odd, Plain, Odd])),
    ]
}

fn lid_box(d: &mut Draw, o: &Opts) {
    let (w, dep, h, t) = (o.n[0], o.n[1], o.n[2], o.n[3]);
    for (n, v) in box_panels(w, dep, h, t) {
        d.piece(n, v);
    }
    d.piece("Lid", vec![rounded(0.0, 0.0, w, dep, 2.0)]);
    d.lines("border", vec![rounded(4.0, 4.0, w - 8.0, dep - 8.0, 3.0)]);
    d.text(&o.text, BBox::new(p(w * 0.12, dep * 0.32), p(w * 0.88, dep * 0.68)), true);
    // Glued below the lid, it keeps the lid in place. Half a millimetre of play all in all.
    let (iw, id) = (w - 2.0 * t - 0.5, dep - 2.0 * t - 0.5);
    d.piece("Lid, inner part", vec![rounded(0.0, 0.0, iw, id, 1.0)]);
}

fn pen_holder(d: &mut Draw, o: &Opts) {
    let (w, dep, h, t) = (o.n[0], o.n[1], o.n[2], o.n[3]);
    for (n, mut v) in box_panels(w, dep, h, t) {
        if n == "Left" || n == "Right" {
            let s = dep * 0.24;
            v.extend([0.3, 0.52, 0.74].map(|k| heart(p(dep / 2.0, h * k), s.min(h * 0.17))));
        }
        d.piece(n, v);
        if n == "Front" {
            d.text(&o.text, BBox::new(p(w * 0.18, h * 0.40), p(w * 0.82, h * 0.66)), true);
        }
    }
}

// ---------------------------------------------------------------- cutting boards

struct Layout {
    name: &'static str,
    about: &'static str,
    /// The smallest width keeps the lines of the clipart apart.
    fields: &'static [Field],
    draw: fn(&mut Draw, &Opts, &str),
}

/// Name, clipart and the first texts
const BOARD_MOTIFS: [(&str, &str, &str, &str); 25] = [
    ("Spoon and fork", "toolset-1", "The Smiths", "Est. 2026"),
    ("Crossed knives", "toolset-2", "Chef Alex", "Handle with care"),
    ("Whisk and spoon", "toolset-3", "Anna's Kitchen", "Baked with love"),
    ("Baking bowl", "toolset-12", "Home Bakery", "Fresh every day"),
    ("Chef's hat", "cookware-5", "Head Chef", "Taste everything twice"),
    ("Cooking pot", "cookware-1", "Grandma's Kitchen", "Always open"),
    ("Mortar", "cookware-8", "Spice of Life", "Ground by hand"),
    ("Coffee cup", "drink-8", "Coffee First", "Then everything else"),
    ("Wine and grapes", "drink-12", "Wine & Cheese", "Good friends, good evenings"),
    ("Champagne", "drink-7", "Anna & Alex", "Our wedding day"),
    ("Beer mug", "drink-4", "Cheers!", "The house bar"),
    ("Bread", "food-1", "Fresh Bread", "Still warm"),
    ("Cheese", "food-9", "Say Cheese", "Slice and share"),
    ("Cupcake", "food-5", "Sweet Things", "One more is fine"),
    ("Pizza", "food-10", "Pizza Night", "Every Friday"),
    ("Hen", "farm-3", "Farm Fresh", "Good morning"),
    ("Pig", "farm-1", "The Smokehouse", "Low and slow"),
    ("Cow", "farm-2", "Butcher's Best", "Prime cuts"),
    ("Grill tools", "grill-5", "Grill Master", "Licensed to grill"),
    ("Kettle grill", "grill-1", "Garden Grill", "Summer is here"),
    ("Tomato", "vegetable-2", "From the Garden", "Picked today"),
    ("Carrots", "vegetable-13", "Farm to Table", "Homegrown"),
    ("Basil", "basil-sprig", "Fresh Herbs", "A pinch of green"),
    ("Olive branch", "olive-branch-sprig", "Buon Appetito", "Family table"),
    ("Rosemary", "rosemary-bouquet", "Family Recipes", "Made to be shared"),
];

const BOARD_LAYOUTS: [Layout; 10] = [
    Layout { name: "name below", about: "A picture with a name and a line below it.", fields: &[mm("Width", 150.0, 110.0, 380.0)], draw: board_below },
    Layout { name: "name beside", about: "A low, wide arrangement for the edge of a long board.", fields: &[mm("Width", 200.0, 135.0, 380.0)], draw: board_beside },
    Layout { name: "round", about: "Like a stamp. Also good on round boards and trivets.", fields: &[mm("Diameter", 150.0, 125.0, 380.0)], draw: board_round },
    Layout { name: "framed", about: "A picture and a name in a double frame.", fields: &[mm("Width", 190.0, 145.0, 380.0)], draw: board_framed },
    Layout { name: "both sides", about: "The name in the middle, a picture on each side.", fields: &[mm("Width", 240.0, 185.0, 380.0)], draw: board_sides },
    Layout { name: "ribbon", about: "The name stands on a ribbon below the picture.", fields: &[mm("Width", 160.0, 125.0, 380.0)], draw: board_ribbon },
    Layout { name: "recipe", about: "A heading and lines to write a recipe on.", fields: &[mm("Width", 190.0, 175.0, 380.0), count("Lines", 8.0, 3.0, 12.0)], draw: board_recipe },
    Layout { name: "corners", about: "For a whole board: a picture in every corner of a frame.", fields: &[mm("Width", 260.0, 195.0, 380.0)], draw: board_corners },
    Layout { name: "row of three", about: "Three pictures in a row above the name.", fields: &[mm("Width", 210.0, 170.0, 380.0)], draw: board_row },
    Layout { name: "divider", about: "The name above, a line with the picture in the middle, a short text below.", fields: &[mm("Width", 190.0, 165.0, 380.0)], draw: board_divider },
];

/// An area by its middle, width and height.
fn around(x: f64, y: f64, w: f64, h: f64) -> BBox {
    BBox::new(p(x - w / 2.0, y - h / 2.0), p(x + w / 2.0, y + h / 2.0))
}
fn stroke(a: P, b: P) -> Path {
    Path::new(vec![a, b], false)
}

fn board_below(d: &mut Draw, o: &Opts, id: &str) {
    let w = o.n[0];
    let y = d.clip(id, around(0.0, 0.0, w * 0.45, w * 0.45), false).min.y;
    d.serif(&o.text, around(0.0, y - w * 0.13, w, w * 0.14), true);
    d.serif(&o.second, around(0.0, y - w * 0.255, w * 0.55, w * 0.05), false);
    d.lines("lines", [-1.0, 1.0].map(|f| stroke(p(f * w * 0.32, y - w * 0.255), p(f * w * 0.5, y - w * 0.255))).to_vec());
}

fn board_beside(d: &mut Draw, o: &Opts, id: &str) {
    let w = o.n[0];
    let b = d.clip(id, around(0.0, 0.0, w * 0.36, w * 0.36), false);
    let (l, r) = (b.max.x + w * 0.05, b.max.x + w * 0.64);
    d.serif(&o.text, BBox::new(p(l, w * 0.005), p(r, w * 0.14)), true);
    d.lines("line", vec![stroke(p(l, -w * 0.03), p(r, -w * 0.03))]);
    d.serif(&o.second, BBox::new(p(l, -w * 0.12), p(r, -w * 0.065)), false);
}

fn board_round(d: &mut Draw, o: &Opts, id: &str) {
    let r = o.n[0] / 2.0;
    d.lines("ring", vec![disc(p(0.0, 0.0), r), disc(p(0.0, 0.0), r * 0.95)]);
    d.clip(id, around(0.0, r * 0.38, r * 0.8, r * 0.8), false);
    d.serif(&o.text, around(0.0, -r * 0.24, r * 1.6, r * 0.26), true);
    d.serif(&o.second, around(0.0, -r * 0.52, r * 1.2, r * 0.12), false);
    d.engrave("stars", [-0.2, 0.0, 0.2].map(|x| dark(vec![star(p(x * r, -r * 0.73), 5, r * 0.055, r * 0.024)])).to_vec());
}

fn board_framed(d: &mut Draw, o: &Opts, id: &str) {
    let w = o.n[0];
    let (h, g) = (w * 0.74, w * 0.02);
    d.lines("frame", vec![plaque(-w / 2.0, -h / 2.0, w, h, w * 0.05), plaque(g - w / 2.0, g - h / 2.0, w - 2.0 * g, h - 2.0 * g, w * 0.05)]);
    d.clip(id, around(0.0, w * 0.14, w * 0.35, w * 0.35), false);
    d.serif(&o.text, around(0.0, -w * 0.135, w * 0.8, w * 0.12), true);
    d.serif(&o.second, around(0.0, -w * 0.265, w * 0.6, w * 0.05), false);
}

fn board_sides(d: &mut Draw, o: &Opts, id: &str) {
    let w = o.n[0];
    let side = w * 0.26;
    for f in [-1.0, 1.0] {
        d.clip(id, around(f * (w - side) / 2.0, 0.0, side, side), f > 0.0);
    }
    d.serif(&o.text, around(0.0, w * 0.025, w * 0.42, w * 0.11), true);
    d.serif(&o.second, around(0.0, -w * 0.07, w * 0.36, w * 0.04), false);
}

fn board_ribbon(d: &mut Draw, o: &Opts, id: &str) {
    let w = o.n[0];
    let b = d.clip("badge-15", around(0.0, 0.0, w, w), false);
    // The front of the ribbon is a little above the middle of the whole
    let y = b.max.y - w * 0.12;
    d.serif(&o.text, around(0.0, y, w * 0.58, w * 0.13), true);
    d.clip(id, around(0.0, b.max.y + w * 0.23, w * 0.4, w * 0.4), false);
    d.serif(&o.second, around(0.0, b.min.y - w * 0.05, w * 0.6, w * 0.05), false);
}

fn board_recipe(d: &mut Draw, o: &Opts, id: &str) {
    let w = o.n[0];
    let b = d.clip(id, around(-w * 0.36, 0.0, w * 0.27, w * 0.27), false);
    let l = b.max.x + w * 0.04;
    d.serif(&o.text, BBox::new(p(l, -w * 0.02), p(w / 2.0, w * 0.1)), true);
    d.serif(&o.second, BBox::new(p(l, -w * 0.1), p(w / 2.0, -w * 0.05)), false);
    let y = b.min.y - w * 0.05;
    let mut v = vec![stroke(p(-w / 2.0, y), p(w / 2.0, y)), stroke(p(-w / 2.0, y - w * 0.012), p(w / 2.0, y - w * 0.012))];
    v.extend((1..=o.n[1] as usize).map(|i| y - w * 0.075 * i as f64 - w * 0.012).map(|y| stroke(p(-w / 2.0, y), p(w / 2.0, y))));
    d.lines("lines", v);
}

fn board_corners(d: &mut Draw, o: &Opts, id: &str) {
    let w = o.n[0];
    let (h, g, side) = (w * 0.68, w * 0.02, w * 0.245);
    d.lines("frame", vec![rounded(-w / 2.0, -h / 2.0, w, h, w * 0.05), rounded(g - w / 2.0, g - h / 2.0, w - 2.0 * g, h - 2.0 * g, w * 0.035)]);
    for (x, y) in [(-1.0, 1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        d.clip(id, around(x * (w / 2.0 - 2.2 * g - side / 2.0), y * (h / 2.0 - 2.2 * g - side / 2.0), side, side), x > 0.0);
    }
    d.serif(&o.text, around(0.0, w * 0.02, w * 0.36, w * 0.12), true);
    d.serif(&o.second, around(0.0, -w * 0.075, w * 0.32, w * 0.035), false);
}

fn board_row(d: &mut Draw, o: &Opts, id: &str) {
    let w = o.n[0];
    let y = [-0.36, 0.0, 0.36].map(|x| d.clip(id, around(x * w, 0.0, w * 0.28, w * 0.28), false).min.y)[0];
    d.serif(&o.text, around(0.0, y - w * 0.1, w, w * 0.11), true);
    d.serif(&o.second, around(0.0, y - w * 0.2, w * 0.7, w * 0.045), false);
}

fn board_divider(d: &mut Draw, o: &Opts, id: &str) {
    let w = o.n[0];
    let b = d.clip(id, around(0.0, 0.0, w * 0.29, w * 0.29), false);
    let x = b.max.x + w * 0.04;
    d.lines("lines", [-1.0, 1.0].into_iter().flat_map(|f| [0.0, -w * 0.012].map(|y| stroke(p(f * x, y), p(f * w / 2.0, y)))).collect());
    d.serif(&o.text, around(0.0, b.max.y + w * 0.1, w, w * 0.13), true);
    d.serif(&o.second, around(0.0, b.min.y - w * 0.065, w * 0.8, w * 0.06), false);
}

#[cfg(test)]
mod tests {
    use super::*;

    const BED: (f64, f64) = (400.0, 400.0);

    fn inside(v: &[Path], q: P) -> bool {
        v.iter().filter(|x| x.contains(q)).count() % 2 == 1
    }

    /// Put the box together in space: every bit of its walls must belong to exactly one panel.
    #[test]
    fn box_joints_fit_exactly() {
        for (w, d, h, t) in [(120.0, 80.0, 50.0, 3.0), (75.0, 75.0, 100.0, 3.0), (40.0, 40.0, 25.0, 6.0), (133.7, 61.3, 47.9, 4.2), (400.0, 300.0, 200.0, 10.0)] {
            let v = box_panels(w, d, h, t);
            let at = |i: usize, a: f64, b: f64| inside(&v[i].1, p(a, b)) as usize;
            let steps = |l: f64| -> Vec<f64> {
                let mut v: Vec<f64> = (0..47).map(|i| (i as f64 + 0.5) / 47.0 * l).collect();
                v.extend([t * 0.1, t * 0.5, t * 0.9, l - t * 0.9, l - t * 0.5, l - t * 0.1]);
                v
            };
            for x in steps(w) {
                for y in steps(d) {
                    for z in steps(h) {
                        let mut n = 0;
                        if z < t { n += at(0, x, y) }
                        if y < t { n += at(1, x, z) }
                        if y > d - t { n += at(2, x, z) }
                        if x < t { n += at(3, y, z) }
                        if x > w - t { n += at(4, y, z) }
                        let wall = z < t || y < t || y > d - t || x < t || x > w - t;
                        assert_eq!(n, wall as usize, "box {w}×{d}×{h}, {t} mm thick, at {x} {y} {z}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_design_is_sound() {
        for t in TEMPLATES.iter() {
            let mut all = vec![t.opts()];
            // Also with every number at its limits, and with difficult text.
            all.push(Opts { text: "Ünïcode & <very> long name".into(), second: "Ünïcode & <very> long second line".into(), n: t.fields.iter().map(|f| f.min).collect() });
            all.push(Opts { text: " ".into(), second: String::new(), n: t.fields.iter().map(|f| f.max).collect() });
            for (k, o) in all.iter().enumerate() {
                let v = t.build(o, BED);
                assert!(!v.is_empty(), "{}", t.name);
                let has = |f: fn(OpKind) -> bool| v.iter().any(|q| f(q.0));
                // A name on something to cut is engraved.
                let named = k == 1 && t.text.is_some();
                assert!(k == 2 || (has(|k| k.is_raster()), has(|k| k == OpKind::Cut)) == (t.cat != Cat::Cut || named, matches!(t.cat, Cat::Both | Cat::Cut)), "{}", t.name);
                let pieces: Vec<&(OpKind, Object)> = v.iter().filter(|q| q.0 == OpKind::Cut).collect();
                for (kind, o) in &v {
                    assert!(o.xf.is_finite() && o.shape.subs().unwrap().iter().flat_map(|s| &s.paths).flat_map(|q| &q.pts).all(|q| q.x.is_finite() && q.y.is_finite()));
                    let on = pieces.iter().find(|q| q.1.group == o.group);
                    if *kind != OpKind::Cut && matches!(t.cat, Cat::Both | Cat::Cut) {
                        // Everything drawn on a piece stays on it, clear of its edge and holes.
                        let on = on.unwrap_or_else(|| panic!("{}: {} is on no piece", t.name, o.name));
                        let lines = |o: &Object| -> Vec<Path> { o.shape.subs().unwrap().iter().filter(|s| !s.erase).flat_map(|s| &s.paths).map(|q| q.transformed(&o.xf)).collect() };
                        // The lines between puzzle pieces may run through a name.
                        let cut: Vec<Path> = lines(&on.1).into_iter().filter(|q| q.closed).collect();
                        for q in lines(o).iter().flat_map(|q| &q.pts) {
                            assert!(inside(&cut, *q), "{} ({k}): {} leaves its piece at {q:?}", t.name, o.name);
                        }
                    }
                }
                for (i, a) in pieces.iter().enumerate() {
                    let sub = a.1.shape.subs().unwrap();
                    assert_eq!(sub.len(), 1);
                    // One connected part: a single outer edge, everything else inside it.
                    let area = |q: &Path| q.bbox().w() * q.bbox().h();
                    let edge = sub[0].paths.iter().max_by(|a, b| area(a).total_cmp(&area(b))).unwrap();
                    assert!(sub[0].paths.iter().all(|q| edge.bbox().grow(1e-6, 1e-6).contains(&q.bbox())), "{}: {} falls apart", t.name, a.1.name);
                    for b in &pieces[..i] {
                        assert!(!a.1.bbox().intersects(&b.1.bbox()), "{}: pieces lie on each other", t.name);
                    }
                }
                if k == 0 {
                    let b = v.iter().fold(BBox::EMPTY, |b, o| b.union(&o.1.bbox()));
                    assert!(b.w() <= 380.0 && b.h() <= 380.0 && b.w() > 10.0, "{}: {b:?}", t.name);
                }
            }
        }
    }

    /// A name is there when it is given, at a readable size, and nothing else of the piece runs into it.
    #[test]
    fn names_can_be_added() {
        for t in DESIGNS.iter().filter(|t| t.text.is_some()) {
            for name in ["Anna", "Maximilian Weber"] {
                let mut o = t.opts();
                o.text = name.into();
                let v = t.build(&o, BED);
                let texts: Vec<&Object> = v.iter().map(|q| &q.1).filter(|o| matches!(o.shape, Shape::Text(..))).collect();
                assert!(!texts.is_empty(), "{}", t.name);
                for q in &texts {
                    assert!(q.bbox().h() > 1.8, "{}: {name} is only {:.1} mm high", t.name, q.bbox().h());
                }
                let all = v.iter().fold(BBox::EMPTY, |b, o| b.union(&o.1.bbox()));
                assert!(all.w() <= 380.0 && all.h() <= 380.0, "{}", t.name);
            }
            if t.text.unwrap().1.is_empty() {
                assert!(!t.build(&t.opts(), BED).iter().any(|q| matches!(q.1.shape, Shape::Text(..))), "{}", t.name);
            }
        }
        let tags = DESIGNS.iter().find(|t| t.name == "Gift tags").unwrap();
        let mut o = tags.opts();
        o.text = "Anna, Ben,Carla".into();
        let got: Vec<String> = tags.build(&o, BED).iter().filter_map(|q| if let Shape::Text(s, _) = &q.1.shape { Some(s.text.clone()) } else { None }).collect();
        assert_eq!(got, ["Anna", "Ben", "Carla", "Anna", "Ben", "Carla"]);
    }

    /// Nothing on a board touches anything else, and the clipart keeps its lines apart at every size.
    #[test]
    fn boards_are_tidy() {
        let mut names = std::collections::HashSet::new();
        assert!(TEMPLATES.iter().all(|t| names.insert(t.name)));
        let boards: Vec<&Template> = TEMPLATES.iter().filter(|t| t.cat == Cat::Board).collect();
        assert_eq!(boards.len(), 250);
        for t in boards {
            for w in [t.fields[0].value, t.fields[0].min, t.fields[0].max] {
                let mut o = t.opts();
                o.n[0] = w;
                let v = t.build(&o, BED);
                let all = v.iter().fold(BBox::EMPTY, |b, o| b.union(&o.1.bbox()));
                assert!(all.w() < w * 1.03 && all.h() < w * 1.5, "{} {w}: {all:?}", t.name);
                assert_eq!(v.iter().filter(|q| matches!(q.1.shape, Shape::Text(..))).count(), 2, "{}", t.name);
                let clips: Vec<&Object> = v.iter().map(|q| &q.1).filter(|o| !o.clip.is_empty()).collect();
                assert!(!clips.is_empty(), "{}", t.name);
                for (i, o) in v.iter().map(|q| &q.1).enumerate() {
                    if !o.clip.is_empty() {
                        let b = o.bbox();
                        assert!(clipart::find(&o.clip).unwrap().closest(b.w().max(b.h())) > clipart::TIGHT - 0.01, "{} {w}: {} is too fine", t.name, o.name);
                    }
                    // Frames and the ribbon lie around others.
                    let apart = |o: &Object| !["frame", "ring", "Wide ribbon"].contains(&o.name.as_str());
                    for q in v[..i].iter().map(|q| &q.1).filter(|q| apart(q) && apart(o)) {
                        // Rules stand on both sides of a text, so each counts by itself.
                        let parts = |o: &Object| -> Vec<BBox> {
                            if o.name.starts_with("line") { o.shape.subs().unwrap().iter().flat_map(|s| &s.paths).map(|q| q.transformed(&o.xf).bbox()).collect() } else { vec![o.bbox()] }
                        };
                        assert!(parts(q).iter().all(|a| parts(o).iter().all(|b| !a.intersects(b))), "{} {w}: {} touches {}", t.name, q.name, o.name);
                    }
                }
            }
        }
    }

    #[test]
    fn texts_and_sizes_are_used() {
        let t = TEMPLATES.iter().find(|t| t.name == "Keyring").unwrap();
        let v = t.build(&Opts { text: "Mia".into(), second: String::new(), n: vec![80.0, 30.0] }, BED);
        let cut = v.iter().find(|q| q.0 == OpKind::Cut).unwrap();
        assert!((cut.1.bbox().w() - 80.0).abs() < 1e-6 && (cut.1.bbox().h() - 30.0).abs() < 1e-6);
        assert!(v.iter().any(|q| matches!(&q.1.shape, Shape::Text(s, _) if s.text == "Mia")));
    }
}
