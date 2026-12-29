//! Original line art for engraving. No bitmaps and no fills: only lines, in millimetres. Kerfly itself does not draw any of
//! this: it ships with the finished library that `make_clipart` writes.
//!
//! A design is made in three stages: the layout places parts along stems, everything is fitted into the wanted size, and
//! only then the lines are drawn, front to back. Because shading comes last, its spacing is right at every size.
use kerfly::geom::*;
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

/// Free space around everything that lies in front.
pub const GAP: f64 = 0.44;
/// Smallest distance between two hatching lines.
pub const HATCH: f64 = 0.8;
/// Shorter fragments are left out.
pub const SHORTEST: f64 = 0.6;
/// Parts of which less than this can be seen are left out.
const SEEN: f64 = 0.55;
pub const SIZES: std::ops::RangeInclusive<f64> = 30.0..=400.0;
pub const DENSITY: std::ops::RangeInclusive<f64> = 0.5..=1.6;

// ---------------------------------------------------------------- recipes

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    Corner,
    Border,
    /// Two halves that grow outwards from the middle.
    Divider,
    Wreath,
    /// A wreath that is open at the top, with room for a name.
    Laurel,
    Heart,
    /// A corner in all four corners.
    Frame,
    /// One upright branch.
    Sprig,
    /// Several stems tied together.
    Bouquet,
}

impl Layout {
    pub const ALL: [Layout; 9] =
        [Layout::Corner, Layout::Border, Layout::Divider, Layout::Wreath, Layout::Laurel, Layout::Heart, Layout::Frame, Layout::Sprig, Layout::Bouquet];
    pub fn label(self) -> &'static str {
        match self {
            Layout::Corner => "corner",
            Layout::Border => "border",
            Layout::Divider => "divider",
            Layout::Wreath => "wreath",
            Layout::Laurel => "laurel",
            Layout::Heart => "heart",
            Layout::Frame => "frame",
            Layout::Sprig => "sprig",
            Layout::Bouquet => "bouquet",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Leaf,
    RoundLeaf,
    /// Broad at the base, like ivy or linden.
    HeartLeaf,
    /// A leaf with rounded lobes, like oak.
    LobedLeaf,
    /// Pointed lobes around one centre, like maple.
    PalmLeaf,
    /// Spiny, like holly.
    SpinyLeaf,
    /// A whole fern leaf.
    Frond,
    Berry,
    Acorn,
    Petal,
    Flower,
    WheatEar,
    /// A spike of small buds, like lavender.
    BudSpike,
    NeedleSprig,
    Tulip,
    Rose,
    Bell,
    /// Round fruit in a bunch, like grapes.
    Cluster,
    /// Overlapping scales, like a fir cone or hops.
    Cone,
    Pod,
    Cotton,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    #[default]
    Alternate,
    Both,
    Outer,
    Inner,
}

/// One kind of thing that grows on a stem. Sizes are fractions of the whole design.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub part: Kind,
    /// Length of the part.
    pub size: f64,
    /// Width as a fraction of the length.
    #[serde(default = "third")]
    pub width: f64,
    /// Distance to the next one along the stem.
    #[serde(default = "tenth")]
    pub spacing: f64,
    #[serde(default)]
    pub side: Side,
    /// Degrees between the stem and the part.
    #[serde(default = "forty")]
    pub angle: f64,
    #[serde(default)]
    pub bend: f64,
    /// Length of the stalk that holds it.
    #[serde(default)]
    pub stalk: f64,
    /// Where on the stem it grows, from 0 (root) to 1 (tip).
    #[serde(default)]
    pub from: f64,
    #[serde(default = "one")]
    pub to: f64,
    /// Petals of a flower, lobes of a leaf, rows of an ear.
    #[serde(default)]
    pub count: u32,
    /// Only in these layouts. Empty: in all of them.
    #[serde(default)]
    pub only: Vec<Layout>,
}
fn third() -> f64 {
    0.33
}
fn tenth() -> f64 {
    0.1
}
fn forty() -> f64 {
    40.0
}
fn one() -> f64 {
    1.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub name: String,
    #[serde(default)]
    pub about: String,
    /// Width of the main stem as a fraction of the design.
    #[serde(default = "stem")]
    pub stem: f64,
    /// Side shoots of the main stems.
    #[serde(default)]
    pub twigs: u32,
    /// How many stems are tied together in a bouquet.
    #[serde(default = "five")]
    pub bunch: u32,
    /// What grows along the stems. The first in the list lies in front.
    #[serde(default)]
    pub along: Vec<Part>,
    /// What sits at the end of a stem; several take turns.
    #[serde(default)]
    pub tip: Vec<Part>,
}
fn stem() -> f64 {
    0.018
}
fn five() -> u32 {
    5
}

impl Recipe {
    /// Read and check a recipe. The message says what to correct.
    pub fn parse(text: &str) -> Result<Recipe, String> {
        let r: Recipe = serde_json::from_str(text).map_err(|e| format!("This is not a valid recipe: {e}"))?;
        r.check()?;
        Ok(r)
    }
    pub fn check(&self) -> Result<(), String> {
        let within = |what: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && (lo..=hi).contains(&v) { Ok(()) } else { Err(format!("\"{what}\" must be between {lo} and {hi}, but is {v}.")) }
        };
        if self.name.trim().is_empty() || self.name.chars().count() > 60 {
            return Err("\"name\" must have 1 to 60 characters.".into());
        }
        if self.about.chars().count() > 300 {
            return Err("\"about\" is longer than 300 characters.".into());
        }
        if self.along.is_empty() && self.tip.is_empty() {
            return Err("The recipe has no parts: add some to \"along\" or \"tip\".".into());
        }
        if self.along.len() > 8 || self.tip.len() > 8 {
            return Err("\"along\" and \"tip\" can have at most 8 parts each.".into());
        }
        within("stem", self.stem, 0.0, 0.08)?;
        within("twigs", self.twigs as f64, 0.0, 8.0)?;
        within("bunch", self.bunch as f64, 2.0, 9.0)?;
        for q in self.along.iter().chain(&self.tip) {
            within("size", q.size, 0.02, 0.6)?;
            within("width", q.width, 0.05, 1.5)?;
            within("spacing", q.spacing, 0.02, 1.0)?;
            within("angle", q.angle, 0.0, 120.0)?;
            within("bend", q.bend, -1.0, 1.0)?;
            within("stalk", q.stalk, 0.0, 0.4)?;
            within("from", q.from, 0.0, 1.0)?;
            within("to", q.to, q.from, 1.0)?;
            within("count", q.count as f64, 0.0, 24.0)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Plant(Recipe, Layout),
    /// Something that is not made of stems.
    Figure(super::figures::Figure, u32),
}

/// Everything that decides what a drawing looks like: the same values always give exactly the same lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub what: What,
    /// Longest side in mm.
    pub size: f64,
    pub density: f64,
    pub seed: u32,
}

impl Spec {
    pub fn new(what: What, size: f64) -> Spec {
        Spec { what, size, density: 1.0, seed: 1 }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Art {
    pub paths: Vec<Path>,
    pub area: (f64, f64),
    /// mm drawn with the laser on
    pub burn: f64,
    /// Distance of the two closest lines, if they are near each other at all.
    pub closest: Option<f64>,
}

// ---------------------------------------------------------------- chance

/// SplitMix64: small, and the same everywhere.
pub struct Dice(pub u64);
impl Dice {
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    /// -1 to 1
    pub fn sway(&mut self) -> f64 {
        self.next() * 2.0 - 1.0
    }
}

// ---------------------------------------------------------------- shapes

pub fn dir(a: f64) -> P {
    p(a.cos(), a.sin())
}
pub fn mul(q: P, k: f64) -> P {
    p(q.x * k, q.y * k)
}
pub fn dot(a: P, b: P) -> f64 {
    a.x * b.x + a.y * b.y
}
pub fn unit(q: P) -> P {
    let l = q.x.hypot(q.y);
    if l > 0.0 { mul(q, 1.0 / l) } else { p(1.0, 0.0) }
}
pub fn left(q: P) -> P {
    p(-q.y, q.x)
}
/// Towards the light, top left.
const LIGHT: P = p(-std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    /// Centre line, and hatching on the half away from the light.
    Leaf,
    Lobed(u32),
    /// Veins to all points of the outline.
    Palm(u32),
    /// Only a centre line.
    Grain,
    /// Outline only.
    Plain,
    /// The middle of a big flower: full of seeds.
    Seeds,
    Bell,
    /// Hatched all over.
    Dark,
    /// Like Shaded, for ovals.
    Shaded2,
    /// Lines from base to tip that follow the shape.
    Ribs,
    /// Hatched on the lower right half of any shape.
    Shaded3,
    /// Hatched both ways, like a waffle.
    Cross,
    /// Lines across, straight up.
    Upright,
    /// A feather: hatching on both sides of the shaft.
    Barbs,
    /// An insect wing.
    Vein,
    /// Hatched on the half away from the light, without a centre line.
    Shaded,
    Petal,
    Round,
    Cap,
    Stem,
    /// Not an area, just one line. Only its longest visible part is drawn.
    Line,
    /// A line of which every visible part is drawn.
    Thread,
}

/// Something with an outline. `spine` runs from its base to its tip; the outline goes up one side and down the other.
#[derive(Clone, Debug)]
pub struct Obj {
    pub look: Look,
    pub out: Vec<P>,
    pub spine: Vec<P>,
}

pub const N: usize = 28;

pub fn curve(at: P, angle: f64, len: f64, bend: f64) -> Vec<P> {
    let mut q = at;
    let mut v = vec![q];
    for i in 0..N {
        let a = angle + bend * ((i as f64 + 0.5) / N as f64 - 0.35);
        q = q + mul(dir(a), len / N as f64);
        v.push(q);
    }
    v
}

/// Outline around a spine; `half` gives half the width at 0..1.
pub fn around(spine: &[P], half: impl Fn(f64) -> f64) -> Vec<P> {
    let n = spine.len() - 1;
    let side = |k: f64| {
        (0..=n).map(move |i| (i, k)).map(|(i, k)| {
            let t = unit(spine[(i + 1).min(n)] - spine[i.saturating_sub(1)]);
            spine[i] + mul(left(t), k * half(i as f64 / n as f64))
        })
    };
    let mut v: Vec<P> = side(1.0).collect();
    let mut back: Vec<P> = side(-1.0).collect();
    back.reverse();
    v.append(&mut back);
    v
}

pub fn blade(look: Look, at: P, angle: f64, len: f64, wide: f64, bend: f64) -> Obj {
    // Too thin for an outline: one stroke says the same.
    if len * wide < 1.1 {
        return Obj { look: Look::Line, out: vec![], spine: curve(at, angle, len, bend) };
    }
    let spine = curve(at, angle, len, bend);
    let w = len * wide / 2.0;
    let out = match look {
        Look::Lobed(n) => {
            let n = n.max(3) as f64;
            // Finer steps, or the lobes would look like polygons.
            let fine: Vec<P> = (0..=N * 4).map(|i| if i == N * 4 { spine[N] } else { spine[i / 4].lerp(spine[i / 4 + 1], (i % 4) as f64 / 4.0) }).collect();
            around(&fine, |t| {
                let body = (PI * t.powf(1.25)).sin().max(0.0).powf(0.75);
                let lobe = (PI * (n * t.powf(0.9) + 0.02)).sin().abs().powf(0.55);
                w * if t < 0.07 { 0.16 * (t / 0.07) } else { 0.16 + 0.84 * body * (0.42 + 0.58 * lobe) } * if t > 0.93 { ((1.0 - t) / 0.07).sqrt() } else { 1.0 }
            })
        }
        Look::Plain => around(&spine, |t| w * (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0).sqrt()),
        Look::Petal => around(&spine, |t| w * (PI * t.powf(1.55)).sin().max(0.0).powf(0.62)),
        Look::Grain => around(&spine, |t| w * (PI * t.powf(0.8)).sin().max(0.0).powf(0.8)),
        _ => around(&spine, |t| w * (PI * t.powf(0.88)).sin().max(0.0).powf(0.95)),
    };
    Obj { look, out, spine }
}

pub fn oval(look: Look, c: P, angle: f64, long: f64, wide: f64) -> Obj {
    let (u, n) = (dir(angle), 56);
    let out = (0..n)
        .map(|i| {
            let a = i as f64 / n as f64 * TAU;
            // Slightly fuller towards the stalk, like a fruit.
            c + mul(u, a.cos() * long / 2.0) + mul(left(u), a.sin() * wide / 2.0 * (1.0 - 0.07 * a.cos()))
        })
        .collect();
    Obj { look, out, spine: vec![c + mul(u, -long / 2.0), c + mul(u, long / 2.0)] }
}

pub fn line(v: Vec<P>) -> Obj {
    Obj { look: Look::Line, out: vec![], spine: v }
}

pub fn ribbon(spine: Vec<P>, w0: f64, w1: f64) -> Obj {
    if w0 < 1.0 {
        return Obj { look: Look::Thread, out: vec![], spine };
    }
    let w1 = w1.max(0.95);
    Obj { look: Look::Stem, out: around(&spine, |t| (w0 + (w1 - w0) * t) / 2.0), spine }
}

/// Smallest length in mm at which a part can still be recognised.
fn least(k: Kind) -> f64 {
    match k {
        Kind::Leaf | Kind::RoundLeaf => 6.0,
        Kind::HeartLeaf | Kind::SpinyLeaf | Kind::Tulip | Kind::Bell | Kind::Pod => 7.0,
        Kind::PalmLeaf => 10.0,
        Kind::Rose | Kind::Cotton => 11.0,
        Kind::Cluster | Kind::Cone => 13.0,
        Kind::Frond => 14.0,
        Kind::LobedLeaf => 11.0,
        Kind::Berry | Kind::Petal => 4.2,
        Kind::Acorn => 6.5,
        Kind::Flower => 9.0,
        Kind::WheatEar | Kind::BudSpike => 14.0,
        Kind::NeedleSprig => 12.0,
    }
}

/// Draws one part. Whatever comes first lies in front.
pub fn grow(out: &mut Vec<Obj>, q: &Part, at: P, angle: f64, len: f64, bend: f64, dice: &mut Dice) {
    let tip = |len: f64| at + mul(dir(angle), len);
    match q.part {
        Kind::Leaf => out.push(blade(Look::Leaf, at, angle, len, q.width, bend)),
        Kind::RoundLeaf => {
            let mut o = blade(Look::Plain, at, angle, len, q.width, bend);
            if o.look == Look::Plain {
                o.look = Look::Leaf;
            }
            out.push(o);
        }
        Kind::HeartLeaf => {
            let spine = curve(at, angle, len, bend);
            let w = len * q.width / 2.0;
            let o = around(&spine, |t| w * (PI * t.powf(0.5)).sin().max(0.0).powf(0.8));
            out.push(Obj { look: Look::Leaf, out: o, spine });
        }
        Kind::SpinyLeaf => {
            let n = if q.count == 0 { 4 } else { q.count } as f64;
            let spine = curve(at, angle, len, bend);
            let w = len * q.width / 2.0;
            let fine: Vec<P> = (0..=N * 3).map(|i| spine[i / 3].lerp(spine[(i / 3 + 1).min(N)], (i % 3) as f64 / 3.0)).collect();
            let o = around(&fine, |t| w * (PI * t.powf(0.9)).sin().max(0.0).powf(0.6) * (1.0 - 0.42 * (PI * n * t).sin().abs().powf(0.9)));
            out.push(Obj { look: Look::Leaf, out: o, spine });
        }
        Kind::PalmLeaf => {
            let n = if q.count == 0 { 5 } else { q.count.max(3) | 1 };
            let (c, u) = (tip(len * 0.32), dir(angle));
            let k = (n / 2) as i32;
            let ray = |a: f64| {
                let mut r: f64 = 0.2;
                for i in 0..=k {
                    let to = i as f64 * 2.2 / k as f64;
                    let long = 1.0 - 0.42 * (i as f64 / k as f64).powf(1.2);
                    r = r.max(long * (1.0 - 0.5 * ((a - to).abs() / (1.1 / k as f64)).powf(0.85)));
                }
                r * len * 0.68
            };
            let m = 90;
            let side = |s: f64| (0..=m).map(move |i| (1.0 - i as f64 / m as f64) * 2.75).map(move |a| (a, s));
            let mut v: Vec<P> = side(1.0).chain(side(-1.0).collect::<Vec<_>>().into_iter().rev()).map(|(a, s)| c + mul(u, a.cos() * ray(a)) + mul(left(u), s * q.width * 1.2 * a.sin() * ray(a))).collect();
            v.dedup_by(|a, b| a.dist(*b) < 1e-9);
            let spine = (0..=N).map(|i| c.lerp(tip(len), i as f64 / N as f64)).collect();
            out.push(Obj { look: Look::Palm(n), out: v, spine });
            out.push(line(vec![at, tip(len * 0.25)]));
        }
        Kind::Frond => {
            let axis = curve(at, angle, len, bend * 1.4 + dice.sway() * 0.2);
            out.push(Obj { look: Look::Thread, out: vec![], spine: axis.clone() });
            let gap = (len * 0.062).max(1.9);
            let n = (len * 0.84 / gap) as usize;
            for i in 0..=n {
                let t = 0.14 + 0.84 * i as f64 / n as f64;
                let (c, u) = along(&axis, t);
                let a = u.y.atan2(u.x);
                let l = len * 0.3 * (1.0 - ((t - 0.14) / 0.86).powf(1.5) * 0.86) * (0.55 + 0.45 * ((t - 0.1) * 5.0).min(1.0));
                if l < 1.8 {
                    continue;
                }
                for s in [1.0, -1.0] {
                    let open = s * (1.15 - 0.35 * t);
                    // No centre line: there is no room for one.
                    let mut o = blade(Look::Grain, c + mul(dir(a + open), GAP), a + open, l, (gap * 0.86 / l).clamp(0.1, 0.5), -open * 0.3);
                    if o.look == Look::Grain {
                        o.look = Look::Plain;
                    }
                    out.push(o);
                }
            }
        }
        Kind::Tulip => {
            let w = q.width / 0.33;
            out.push(blade(Look::Petal, at, angle, len * 0.94, 0.5 * w, 0.0));
            for s in [1.0, -1.0] {
                out.push(blade(Look::Shaded, at, angle + s * 0.3, len, 0.46 * w, -s * 0.75));
            }
        }
        Kind::Rose => {
            let (c, r) = (tip(len / 2.0), len / 2.0);
            let turn = dice.next() * TAU;
            let swirl: Vec<P> = (0..=40).map(|i| i as f64 / 40.0).map(|t| c + mul(dir(turn + t * TAU * 1.35), r * (0.05 + 0.17 * t))).collect();
            out.push(line(swirl));
            for (ring, (n, d, big)) in [(3, 0.17, 0.5), (4, 0.4, 0.66), (5, 0.64, 0.74)].into_iter().enumerate() {
                for i in 0..n {
                    let a = turn + ring as f64 * 0.7 + (i as f64 + dice.sway() * 0.08) / n as f64 * TAU;
                    out.push(oval(if ring == 2 { Look::Round } else { Look::Plain }, c + mul(dir(a), r * d), a + PI / 2.0, r * big * 1.25, r * big));
                }
            }
        }
        Kind::Bell => {
            let w = len * q.width / 2.0 * 1.6;
            let spine = curve(at, angle, len, bend);
            let mut o = around(&spine, |t| w * if t < 0.35 { 0.62 * (1.0 - (1.0 - t / 0.35).powi(2)).max(0.0).sqrt() } else { 0.62 + 0.38 * ((t - 0.35) / 0.65).powf(2.2) });
            // The open end has a wavy edge.
            let (a, b, u) = (o[N], o[N + 1], dir(angle + bend * 0.6));
            let rim: Vec<P> = (1..18).map(|i| i as f64 / 18.0).map(|t| a.lerp(b, t) + mul(u, len * 0.12 * (PI * t * 3.0).sin().abs())).collect();
            let half: Vec<P> = o.split_off(N + 1);
            o.extend(rim);
            o.extend(half);
            out.push(Obj { look: Look::Bell, out: o, spine });
        }
        Kind::Cluster => {
            let u = dir(angle);
            let rows = if q.count == 0 { 5 } else { q.count.clamp(2, 7) } as usize;
            let d = (len / (0.6 + rows as f64 * 0.78)).max(3.0);
            for r in (0..rows).rev() {
                let n = (rows - r).min(4).max(1);
                for i in 0..n {
                    let x = (i as f64 - (n - 1) as f64 / 2.0) * d * 0.88 + dice.sway() * d * 0.05;
                    out.push(oval(Look::Round, at + mul(u, d * (0.55 + r as f64 * 0.78)) + mul(left(u), x), angle, d, d * 0.95));
                }
            }
        }
        Kind::Cone => {
            let u = dir(angle);
            let w = len * q.width / 2.0 * 1.45;
            let g = (len * 0.27).max(4.4);
            let rows = ((len - g) / (g * 0.42)) as usize + 1;
            for r in 0..rows {
                let t = r as f64 / (rows - 1).max(1) as f64;
                let half = w * (PI * (0.16 + 0.72 * t)).sin();
                let n = ((half * 2.0 / (g * 0.62)).round() as i32).max(1);
                let n = if (n + r as i32) % 2 == 0 && n > 1 { n - 1 } else { n };
                for i in 0..n {
                    let x = if n == 1 { 0.0 } else { i as f64 / (n - 1) as f64 * 2.0 - 1.0 };
                    out.push(blade(Look::Grain, at + mul(u, (len - g) * t) + mul(left(u), x * half * 0.62), angle + x * 0.42, g, 0.72, -x * 0.5));
                }
            }
        }
        Kind::Pod => {
            let u = dir(angle);
            let crown: Vec<P> = (0..=N).map(|i| tip(len * (0.8 + 0.2 * i as f64 / N as f64))).collect();
            let o = around(&crown, |t| len * q.width * (0.3 + 0.42 * t));
            out.push(Obj { look: Look::Dark, out: o, spine: crown });
            let o = oval(Look::Round, at + mul(u, len * 0.41), angle, len * 0.82, len * q.width * 1.5);
            out.push(o);
        }
        Kind::Cotton => {
            let (c, u) = (tip(len * 0.55), dir(angle));
            for (x, y) in [(0.0, -0.08), (0.24, 0.12), (-0.24, 0.12), (0.0, 0.27)] {
                out.push(oval(Look::Round, c + mul(left(u), x * len) + mul(u, y * len), angle, len * 0.42, len * 0.44));
            }
            for s in [-0.95, 0.95, -0.4, 0.4] {
                out.push(blade(Look::Shaded, at, angle + s, len * 0.62, 0.34, -s * 0.7));
            }
        }
        Kind::Petal => out.push(blade(Look::Petal, at, angle, len, q.width, bend)),
        Kind::LobedLeaf => out.push(blade(Look::Lobed(if q.count == 0 { 4 } else { q.count }), at, angle, len, q.width, bend)),
        Kind::Berry => out.push(oval(Look::Round, tip(len / 2.0), angle, len, len * q.width)),
        Kind::Acorn => {
            let w = len * q.width;
            let u = dir(angle);
            // The cap is a dome that sits over the end of the nut.
            let spine: Vec<P> = (0..=N).map(|i| at + mul(u, len * 0.4 * i as f64 / N as f64)).collect();
            let cap = around(&spine, |t| w * 0.56 * (1.0 - (1.0 - t).powi(2)).sqrt() * if t > 0.85 { 1.0 - (t - 0.85) * 0.8 } else { 1.0 });
            out.push(Obj { look: Look::Cap, out: cap, spine });
            let nut: Vec<P> = (0..=N).map(|i| at + mul(u, len * (0.34 + 0.66 * i as f64 / N as f64))).collect();
            let o = around(&nut, |t| w * 0.45 * (1.0 - t.powf(3.2)).max(0.0).powf(0.62) + if t > 0.97 { 0.0 } else { w * 0.02 });
            out.push(Obj { look: Look::Round, out: o, spine: nut });
        }
        Kind::Flower => {
            let n = if q.count == 0 { 6 } else { q.count.max(3) } as usize;
            // Seen a little from the side.
            let (c, r) = (tip(len / 2.0), len / 2.0);
            let (long, short) = (left(dir(angle)), dir(angle));
            let eye = r * if n > 14 { 0.46 } else if n > 7 { 0.3 } else { 0.24 };
            let flat = 0.86;
            let mut o = oval(if eye > 2.2 { Look::Seeds } else { Look::Round }, c, angle, eye * 2.0 * flat, eye * 2.0);
            o.spine.clear();
            out.push(o);
            let turn = dice.next() * TAU / n as f64;
            // Every other petal lies behind its neighbours.
            for i in (0..n).step_by(2).chain((1..n).step_by(2)) {
                let a = turn + (i as f64 + dice.sway() * 0.08) / n as f64 * TAU;
                let e = mul(long, a.cos()) + mul(short, a.sin() * flat);
                let k = e.x.hypot(e.y);
                let l = (r - eye * 0.75) * k * (1.0 + dice.sway() * 0.05);
                out.push(blade(Look::Petal, c + mul(e, eye * 0.75), e.y.atan2(e.x), l, q.width * (r / l), dice.sway() * 0.15));
            }
        }
        Kind::WheatEar | Kind::BudSpike => {
            let wheat = q.part == Kind::WheatEar;
            let axis = curve(at, angle, len * if wheat { 0.74 } else { 0.92 }, bend);
            let grain = if wheat { len * 0.24 } else { len * 0.21 }.max(4.0);
            let long = axis.windows(2).map(|w| w[0].dist(w[1])).sum::<f64>();
            let rows = if q.count == 0 { if wheat { 7 } else { 6 } } else { q.count.max(2) } as usize;
            let rows = rows.min((long / (grain * if wheat { 0.42 } else { 0.5 })) as usize).max(3);
            let place = |t: f64| {
                let k = (t * N as f64).clamp(0.0, N as f64 - 1e-9);
                (axis[k as usize].lerp(axis[k as usize + 1], k.fract()), unit(axis[k as usize + 1] - axis[k as usize]))
            };
            let mut awns = vec![];
            for i in 0..rows {
                let t = i as f64 / (rows - 1) as f64;
                let (c, u) = place(t);
                let a = u.y.atan2(u.x);
                // Fuller at the bottom, a point at the top.
                let k = if wheat { 1.0 - 0.22 * t } else { 1.0 - 0.25 * t };
                let (g, open) = (grain * k, if wheat { 0.5 } else { 0.95 });
                let wide = if wheat { 0.4 } else { 0.52 } * (q.width / 0.33).clamp(0.6, 1.25);
                let mut petals: Vec<f64> = vec![0.0, open, -open];
                if !wheat && i % 2 == 1 {
                    petals = vec![open * 0.5, -open * 0.5];
                }
                if i + 1 == rows {
                    petals.truncate(1);
                }
                for s in petals {
                    let from = c + mul(left(u), s.signum() * if s == 0.0 { 0.0 } else { g * 0.1 });
                    let o = blade(Look::Grain, from, a + s, g, wide, -s * 0.6);
                    if wheat && (s != 0.0 || i + 1 == rows) {
                        let end = *o.spine.last().unwrap();
                        awns.push(line(curve(end + mul(dir(a + s * 0.45), GAP), a + s * 0.45, len * if q.width > 0.45 { 0.4 } else { 0.2 } * (1.0 + dice.sway() * 0.15), -s * 0.3)));
                    }
                    out.push(o);
                }
            }
            out.extend(awns);
        }
        Kind::NeedleSprig => {
            let axis = curve(at, angle, len * 0.88, bend);
            let needle = (len * 0.24).max(4.0);
            let n = ((len * 0.88 / (needle * 0.34)) as usize).clamp(4, 24);
            out.push(line(axis.clone()));
            for i in 0..=n {
                let t = i as f64 / n as f64;
                let k = ((0.06 + 0.94 * t) * N as f64).min(N as f64 - 1e-9);
                let c = axis[k as usize].lerp(axis[k as usize + 1], k.fract());
                let u = axis[k as usize + 1] - axis[k as usize];
                let a = u.y.atan2(u.x);
                let l = needle * (1.0 - 0.45 * t) * (1.0 + dice.sway() * 0.1);
                for s in if i == n { vec![0.0] } else { vec![1.0, -1.0] } {
                    let open = s * (0.85 - 0.3 * t);
                    out.push(blade(Look::Grain, c + mul(dir(a + open), GAP), a + open, l, q.width * 0.55, -open * 0.35));
                }
            }
        }
    }
}

// ---------------------------------------------------------------- layouts

struct Stem {
    line: Vec<P>,
    /// Width at root and tip.
    wide: (f64, f64),
    /// +1: the left side is the outer one.
    outer: f64,
    /// Parts on it are this much smaller.
    scale: f64,
    /// 0 for main stems.
    level: u32,
}

pub fn bezier(a: P, b: P, c: P, d: P) -> Vec<P> {
    let n = 72;
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let s = 1.0 - t;
            mul(a, s * s * s) + mul(b, 3.0 * s * s * t) + mul(c, 3.0 * s * t * t) + mul(d, t * t * t)
        })
        .collect()
}

/// Point and direction at a part of its length.
pub fn along(line: &[P], t: f64) -> (P, P) {
    let total: f64 = line.windows(2).map(|w| w[0].dist(w[1])).sum();
    let mut left = total * t.clamp(0.0, 1.0);
    for w in line.windows(2) {
        let l = w[0].dist(w[1]);
        if left <= l && l > 0.0 {
            return (w[0].lerp(w[1], left / l), unit(w[1] - w[0]));
        }
        left -= l;
    }
    let n = line.len();
    (line[n - 1], unit(line[n - 1] - line[n - 2]))
}

fn stems(r: &Recipe, layout: Layout, s: f64, dice: &mut Dice) -> Vec<Stem> {
    let mut v = vec![];
    let w = (r.stem * s).min(4.0);
    let mut j = |k: f64| dice.sway() * k * s;
    let main = |line, outer| Stem { line, wide: (w, w * 0.5), outer, scale: 1.0, level: 0 };
    match layout {
        Layout::Corner => {
            // The corner is top left, the arms run right and down.
            let a = bezier(p(0.0, -0.2 * s), p(0.1 * s, -0.09 * s), p(0.42 * s + j(0.03), -0.13 * s + j(0.012)), p(0.84 * s, -0.09 * s + j(0.015)));
            let b = bezier(p(0.2 * s, 0.0), p(0.09 * s, -0.1 * s), p(0.13 * s + j(0.012), -0.42 * s + j(0.03)), p(0.09 * s + j(0.015), -0.84 * s));
            v.push(main(a, 1.0));
            v.push(main(b, -1.0));
        }
        Layout::Border => {
            let h = 0.035 * s;
            let k = if j(1.0) < 0.0 { -1.0 } else { 1.0 };
            let line = (0..=120)
                .map(|i| {
                    let t = i as f64 / 120.0;
                    p(t * s * 0.9, k * h * (t * TAU * 1.25).sin())
                })
                .collect();
            v.push(main(line, 1.0));
        }
        Layout::Wreath | Layout::Laurel => {
            // Two branches cross at the bottom and almost meet at the top.
            let r0 = 0.38 * s;
            let sweep = if layout == Layout::Wreath { PI - 0.18 } else { PI - 0.95 };
            for side in [1.0, -1.0] {
                let wob = j(0.02) / s;
                let line = (0..=120)
                    .map(|i| {
                        let t = i as f64 / 120.0;
                        let a = -PI / 2.0 + side * (-0.2 + t * sweep);
                        let k = r0 * (1.0 + 0.03 * (t * TAU * 1.5 + wob * 40.0).sin()) + if t < 0.1 { (0.1 - t) * s * 0.35 } else { 0.0 };
                        mul(dir(a), k)
                    })
                    .collect();
                v.push(main(line, -side));
            }
        }
        Layout::Heart => {
            for side in [1.0, -1.0] {
                let line = (0..=120)
                    .map(|i| {
                        let a = PI * (1.035 - 0.93 * i as f64 / 120.0);
                        let y = 13.0 * a.cos() - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos();
                        mul(p(side * 16.0 * a.sin().powi(3).abs() * a.sin().signum(), y), s * 0.024)
                    })
                    .collect();
                v.push(main(line, -side));
            }
        }
        Layout::Divider => {
            for side in [1.0, -1.0] {
                v.push(main(bezier(p(side * 0.02 * s, 0.0), p(side * 0.14 * s, 0.05 * s), p(side * 0.26 * s, -0.045 * s), p(side * 0.4 * s, 0.012 * s)), side));
            }
        }
        Layout::Bouquet => {
            // A bunch: all stems pass one point and spread out again below it.
            let n = r.bunch as usize;
            let tie = p(0.0, 0.2 * s);
            // From the middle outwards, so the middle one is in front.
            let mut order: Vec<usize> = (0..n).collect();
            order.sort_by_key(|i| (2 * *i as i64 - (n as i64 - 1)).abs());
            for i in order {
                let f = if n > 1 { i as f64 / (n - 1) as f64 * 2.0 - 1.0 } else { 0.0 };
                let tall = s * (0.76 - 0.17 * f.abs() + if i % 2 == 1 { -0.09 } else { 0.0 }) + j(0.02);
                let top = p(f * 0.3 * s + j(0.012), tall);
                let foot = p(-f * 0.13 * s, 0.02 * s * (1.0 - f.abs()));
                let near = tie + p(f * 0.028 * s, 0.0);
                let mut line = bezier(foot, foot.lerp(near, 0.4), near + p(-f * 0.02 * s, -0.06 * s), near);
                line.extend(bezier(near, near + p(f * 0.035 * s, 0.13 * s), p(top.x * 0.78, tall * 0.72), top).into_iter().skip(1));
                v.push(Stem { line, wide: (w, w * 0.8), outer: 1.0, scale: 1.0, level: 0 });
            }
        }
        Layout::Sprig | Layout::Frame => {
            let k = if j(1.0) < 0.0 { -1.0 } else { 1.0 };
            let line = bezier(p(0.0, 0.0), p(k * 0.1 * s, 0.28 * s), p(-k * 0.09 * s, 0.55 * s), p(k * 0.05 * s + j(0.02), 0.84 * s));
            v.push(main(line, 1.0));
        }
    }
    // Side shoots
    let mains = v.len();
    let twigs = match layout {
        Layout::Bouquet | Layout::Heart | Layout::Divider => 0,
        // Even, or one side would look heavier.
        Layout::Wreath | Layout::Laurel => r.twigs as usize / 2 * 2,
        _ => r.twigs as usize,
    };
    for i in 0..twigs {
        let (host, t, turn, len) = match layout {
            // The first one fills the inside of the corner.
            Layout::Corner if i == 0 => (0, 0.2, -0.75, 0.46),
            Layout::Corner => (i % 2, 0.3 + 0.16 * i as f64, if i % 2 == 0 { -0.7 } else { 0.7 }, 0.24),
            Layout::Sprig => (0, 0.2 + 0.5 * i as f64 / twigs as f64, if i % 2 == 0 { 0.75 } else { -0.75 }, 0.36 - 0.03 * i as f64),
            Layout::Border => (0, (i as f64 + 0.6) / (twigs as f64 + 0.4), if i % 2 == 0 { 0.6 } else { -0.6 }, 0.15),
            _ => (i % mains, 0.25 + 0.17 * (i / 2) as f64, if i % 2 == 0 { -0.6 } else { 0.6 }, 0.17),
        };
        let t = (t + dice.sway() * 0.02).clamp(0.05, 0.9);
        let (at, u) = along(&v[host].line, t);
        let a = u.y.atan2(u.x) + turn;
        let l = len * s;
        let (e, bow) = (dir(a), turn.signum() * -0.1 * l * (1.0 + dice.sway() * 0.3));
        let line = bezier(at, at + mul(e, l * 0.35) + mul(left(e), bow), at + mul(e, l * 0.7) + mul(left(e), bow), at + mul(e, l));
        v.push(Stem { line, wide: (w * 0.7, w * 0.45), outer: 1.0, scale: if i == 0 && layout == Layout::Corner { 0.92 } else { 0.8 }, level: 1 });
    }
    v
}

fn measure(v: &[Obj]) -> BBox {
    BBox::of(v.iter().flat_map(|o| if o.out.is_empty() { &o.spine } else { &o.out }).copied())
}

/// All parts of a design, front first, for a working size of `s`.
fn plan(spec: &Spec, s: f64) -> Vec<Obj> {
    let (r, layout) = match &spec.what {
        What::Plant(r, l) => (r, *l),
        What::Figure(f, n) => return super::figures::plan(*f, *n, s, &mut Dice((spec.seed as u64) << 16 | *n as u64)),
    };
    if layout == Layout::Frame {
        let one = Spec { what: What::Plant(r.clone(), Layout::Corner), ..spec.clone() };
        let v = plan(&one, s * 0.52);
        let b = measure(&v);
        let c = p(b.min.x + s / 2.0, b.max.y - s / 2.0);
        let turned = |fx: f64, fy: f64| {
            let v = v.clone();
            v.into_iter().map(move |mut o| {
                o.out.iter_mut().chain(&mut o.spine).for_each(|q| *q = p((q.x - c.x) * fx, (q.y - c.y) * fy));
                o
            })
        };
        return turned(1.0, 1.0).chain(turned(-1.0, 1.0)).chain(turned(1.0, -1.0)).chain(turned(-1.0, -1.0)).collect();
    }
    let mut dice = Dice((spec.seed as u64) << 8 | layout as u64);
    let stems = stems(r, layout, s, &mut dice);
    let shrink = match layout {
        Layout::Border => 0.8,
        Layout::Divider => 0.72,
        Layout::Wreath | Layout::Laurel | Layout::Heart => 0.82,
        _ => 1.0,
    };
    let fits = |q: &&Part| q.only.is_empty() || q.only.contains(&layout);
    let size = |q: &Part, k: f64| (q.size * s * shrink * k).max(least(q.part));
    let bunch = layout == Layout::Bouquet;
    let (mut tips, mut front, mut wood, mut back) = (vec![], vec![], vec![], vec![]);
    let mut taking = (dice.next() * 97.0) as usize;
    for st in &stems {
        let total: f64 = st.line.windows(2).map(|w| w[0].dist(w[1])).sum();
        let mut wooden = st.line.clone();
        let tip: Vec<&Part> = r.tip.iter().filter(fits).collect();
        if !tip.is_empty() {
            let q = tip[taking % tip.len()];
            taking += 1;
            let (at, u) = along(&st.line, 1.0);
            let a = u.y.atan2(u.x) + dice.sway() * 0.08;
            if matches!(q.part, Kind::Flower | Kind::Rose | Kind::Cotton) {
                wooden.push(at + mul(dir(a), size(q, st.scale) * 0.35));
            }
            grow(&mut tips, q, at + mul(u, GAP), a, size(q, st.scale), q.bend * if dice.next() < 0.5 { 1.0 } else { -1.0 }, &mut dice);
        }
        wood.push((st.level, ribbon(wooden, st.wide.0, st.wide.1)));
        for (n, q) in r.along.iter().enumerate().filter(|q| fits(&q.1)) {
            let len = size(q, st.scale);
            // Parts that had to grow to stay recognisable also need more room.
            let step = (q.spacing * s * shrink * st.scale * len / (q.size * s * shrink * st.scale)).max(1.6) / spec.density;
            let (from, to) = (q.from.max(if st.level > 0 { 0.16 } else if bunch { 0.36 } else { 0.0 }), q.to);
            let room = total * (to - from);
            if room < step * 0.4 {
                continue;
            }
            let count = (room / step).round().max(1.0) as usize;
            for i in 0..count {
                let sides: &[f64] = match q.side {
                    Side::Both => &[1.0, -1.0],
                    Side::Outer if st.level == 0 && !bunch => &[1.0],
                    Side::Inner if st.level == 0 && !bunch => &[-1.0],
                    _ => if i % 2 == 0 { &[1.0] } else { &[-1.0] },
                };
                for side in sides {
                    let side = side * if matches!(q.side, Side::Outer | Side::Inner) { st.outer } else { 1.0 };
                    let (sway, wag, grow_by) = (dice.sway(), dice.sway(), dice.sway());
                    let t = (from + (i as f64 + 0.5 + sway * 0.12) / count as f64 * (to - from)).clamp(0.0, 1.0);
                    let (c, u) = along(&st.line, t);
                    // Smaller towards the tip.
                    let l = (len * (1.0 - 0.22 * t) * (1.0 + grow_by * 0.08)).max(least(q.part) * 0.9);
                    let half = (st.wide.0 + (st.wide.1 - st.wide.0) * t) / 2.0;
                    let a = u.y.atan2(u.x) + side * (q.angle + wag * 5.0).to_radians();
                    let mut at = c + mul(left(u), side * (if half < 0.5 { 0.0 } else { half } + GAP * 0.6));
                    let list = if n == 0 && r.along.len() > 1 { &mut front } else { &mut back };
                    if q.stalk > 0.0 {
                        let stalk = curve(at, a - side * 0.25, (q.stalk * s).max(1.5), side * 0.5);
                        at = *stalk.last().unwrap();
                        let e = unit(at - stalk[N - 1]);
                        grow(list, q, at, e.y.atan2(e.x), l, side * q.bend, &mut dice);
                        // Flowers are open between the petals: the stalk goes on to the middle.
                        let mut stalk = stalk;
                        if matches!(q.part, Kind::Flower | Kind::Rose | Kind::Cotton) {
                            stalk.push(at + mul(e, l * 0.35));
                        }
                        list.push(line(stalk));
                    } else {
                        grow(list, q, at, a, l, side * q.bend, &mut dice);
                    }
                }
            }
        }
    }
    wood.sort_by_key(|q| q.0);
    // Leaves nearer to the tip lie on top of the ones below.
    tips.into_iter().chain(front).chain(wood.into_iter().map(|q| q.1)).chain(back).collect()
}

// ---------------------------------------------------------------- drawing

struct Cover {
    pts: Vec<P>,
    closed: bool,
    area: BBox,
}

impl Cover {
    fn new(pts: Vec<P>, closed: bool) -> Cover {
        let area = BBox::of(pts.iter().copied()).grow(GAP, GAP);
        Cover { pts, closed, area }
    }
    fn near(&self, q: P, gap: f64) -> bool {
        let n = self.pts.len();
        (0..if self.closed { n } else { n - 1 }).any(|i| {
            let (a, b) = (self.pts[i], self.pts[(i + 1) % n]);
            q.x > a.x.min(b.x) - gap && q.x < a.x.max(b.x) + gap && q.y > a.y.min(b.y) - gap && q.y < a.y.max(b.y) + gap && seg_dist(q, a, b) < gap
        })
    }
    fn hides(&self, q: P) -> bool {
        self.area.contains_pt(q) && (self.near(q, GAP) || (self.closed && inside(&self.pts, q)))
    }
}

fn inside(v: &[P], q: P) -> bool {
    let mut r = false;
    let mut b = v[v.len() - 1];
    for a in v {
        if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x {
            r = !r;
        }
        b = *a;
    }
    r
}

fn length(v: &[P]) -> f64 {
    v.windows(2).map(|w| w[0].dist(w[1])).sum()
}

/// The parts of a line that are not hidden. The ends lie exactly at the edge of what hides it.
fn visible(q: &Path, hidden: &dyn Fn(P) -> bool) -> Vec<Path> {
    let mut v: Vec<P> = vec![];
    for (a, b) in q.edges() {
        let n = (a.dist(b) / 0.15).ceil().max(1.0) as usize;
        v.extend((0..n).map(|i| a.lerp(b, i as f64 / n as f64)));
    }
    if !q.closed {
        v.extend(q.pts.last());
    }
    let mut hid: Vec<bool> = v.iter().map(|q| hidden(*q)).collect();
    if q.closed {
        let Some(k) = hid.iter().position(|h| *h) else { return vec![q.clone()] };
        v.rotate_left(k);
        hid.rotate_left(k);
        v.push(v[0]);
        hid.push(true);
    }
    // Where between a hidden and a visible point does it change?
    let edge = |mut dark: P, mut light: P| {
        for _ in 0..12 {
            let m = dark.lerp(light, 0.5);
            if hidden(m) { dark = m } else { light = m }
        }
        light
    };
    let (mut out, mut cur): (Vec<Path>, Vec<P>) = (vec![], vec![]);
    for i in 0..v.len() {
        if !hid[i] {
            if cur.is_empty() && i > 0 {
                cur.push(edge(v[i - 1], v[i]));
            }
            cur.push(v[i]);
        } else if !cur.is_empty() {
            cur.push(edge(v[i], v[i - 1]));
            out.push(Path::new(std::mem::take(&mut cur), false));
        }
    }
    if cur.len() > 1 {
        out.push(Path::new(cur, false));
    }
    out.retain(|q| length(&q.pts) >= SHORTEST);
    out
}

/// Parallel lines inside an area.
fn hatch(area: &[P], d: P, pitch: f64) -> Vec<Path> {
    let n = left(d);
    let (lo, hi) = area.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(dot(*q, n)), b.max(dot(*q, n))));
    let mut out = vec![];
    let mut h = lo + pitch * 0.5;
    while h < hi {
        let mut cuts: Vec<f64> = vec![];
        let mut b = area[area.len() - 1];
        for a in area {
            let (u, v) = (dot(*a, n) - h, dot(b, n) - h);
            if (u > 0.0) != (v > 0.0) {
                cuts.push(dot(a.lerp(b, u / (u - v)), d));
            }
            b = *a;
        }
        cuts.sort_by(f64::total_cmp);
        out.extend(cuts.chunks_exact(2).map(|c| Path::new(vec![mul(d, c[0]) + mul(n, h), mul(d, c[1]) + mul(n, h)], false)));
        h += pitch;
    }
    out
}

/// The lines inside a part: veins first, then shading on the side away from the light.
pub fn details(o: &Obj) -> Vec<Path> {
    let open = |v: Vec<P>| Path::new(v, false);
    let mut out = vec![];
    let n = o.spine.len().saturating_sub(1);
    let half = o.out.len() / 2;
    // The two halves of the outline, and which of them lies in the shade.
    let split = || {
        let (l, mut r) = (o.out[..half].to_vec(), o.out[half..].to_vec());
        r.reverse();
        let mid = half / 2;
        if dot(l[mid] - r[mid], LIGHT) < 0.0 { (l, r) } else { (r, l) }
    };
    let area = |side: &[P]| -> Vec<P> { side.iter().copied().chain(o.spine.iter().rev().copied()).collect() };
    let chord = |k: usize| unit(o.spine[k] - o.spine[0]);
    let long = length(&o.spine);
    let pitch = (long * 0.062).clamp(HATCH, 1.7);
    let slant = |shade: &[P]| {
        let c = chord(n);
        let away = if dot(shade[half / 2] - o.spine[n / 2], left(c)) > 0.0 { 1.0 } else { -1.0 };
        unit(mul(c, 0.68) + mul(left(c), away * 0.73))
    };
    match o.look {
        Look::Leaf => {
            out.push(open(o.spine[..=n * 24 / 25].to_vec()));
            let (shade, _) = split();
            out.extend(hatch(&area(&shade), slant(&shade), pitch));
        }
        Look::Lobed(k) => {
            out.push(open(o.spine[..=n * 22 / 25].to_vec()));
            let (shade, lit) = split();
            for i in 0..k {
                // To the middle of every lobe
                let t = ((i as f64 + 0.5) / k as f64).powf(1.0 / 0.9);
                let (a, b) = (((t - 0.13).max(0.03) * n as f64) as usize, ((t * (half - 1) as f64) as usize).min(half - 1));
                out.push(open(vec![o.spine[a], o.spine[a].lerp(lit[b], 0.78)]));
            }
            out.extend(hatch(&area(&shade), slant(&shade), pitch * 1.15));
        }
        Look::Grain => {
            out.push(open(o.spine[n / 5..=n * 3 / 4].to_vec()));
        }
        Look::Petal => {
            if dot(chord(n), LIGHT) < -0.1 {
                // Turned away from the light: shade the half near the middle of the flower.
                let (shade, _) = split();
                out.push(open(o.spine[..=n * 3 / 5].to_vec()));
                let cut = half * 7 / 10;
                let mut a = shade[..cut].to_vec();
                a.extend(o.spine[..(cut * n / half).min(n)].iter().rev());
                out.extend(hatch(&a, slant(&shade), pitch));
            } else {
                out.push(open(o.spine[..=n / 2].to_vec()));
            }
        }
        Look::Round => {
            let c = mul(o.out.iter().fold(p(0.0, 0.0), |a, b| a + *b), 1.0 / o.out.len() as f64);
            let r = Path::new(o.out.clone(), true).edges().map(|(a, b)| seg_dist(c, a, b)).fold(f64::INFINITY, f64::min);
            let pitch = (r * 0.24).clamp(HATCH, 1.5);
            for k in 1..=3 {
                let f = 1.0 - k as f64 * pitch / r;
                if f * r < 0.55 {
                    break;
                }
                let wide = (74.0 - 9.0 * k as f64).to_radians().cos();
                let on: Vec<bool> = o.out.iter().map(|q| -dot(unit(*q - c), LIGHT) > wide).collect();
                let m = on.len();
                let Some(first) = (0..m).find(|i| on[*i] && !on[(i + m - 1) % m]) else { continue };
                out.push(open((0..m).map(|i| (first + i) % m).take_while(|i| on[*i]).map(|i| c + mul(o.out[i] - c, f)).collect()));
            }
        }
        Look::Cap => {
            let c = chord(n);
            out.extend(hatch(&o.out, unit(c + mul(left(c), 0.9)), pitch.max(0.95)));
        }
        Look::Stem => {
            // A little grain near the root, when there is room for it.
            let w = o.out[0].dist(o.out[o.out.len() - 1]);
            if w > 2.0 * GAP + 0.5 {
                out.push(open(o.spine[n / 30..=n * 3 / 10].to_vec()));
            }
        }
        Look::Palm(k) => {
            // From the middle to every point
            let c = o.spine[0];
            out.push(open(o.spine[..=n * 21 / 25].to_vec()));
            for i in 1..=(k / 2) {
                let a = i as f64 * 2.2 / (k / 2) as f64;
                let u = chord(n);
                for s in [1.0, -1.0] {
                    let e = mul(u, a.cos()) + mul(left(u), s * a.sin());
                    let far = o.out.iter().filter(|q| dot(unit(**q - c), unit(e)) > 0.97).map(|q| q.dist(c)).fold(0.0, f64::max);
                    out.push(open(vec![c + mul(e, GAP * 1.6), c + mul(e, far * 0.78)]));
                }
            }
            let (shade, _) = split();
            out.extend(hatch(&area(&shade), slant(&shade), pitch * 1.3));
        }
        Look::Shaded => {
            let (shade, _) = split();
            out.extend(hatch(&area(&shade), slant(&shade), pitch));
        }
        Look::Dark => out.extend(hatch(&o.out, unit(chord(n) + left(chord(n))), pitch)),
        Look::Bell => {
            let k = half / 2;
            for f in [0.4, -0.4] {
                let m = |i: usize| o.spine[i] + mul(if f > 0.0 { o.out[i] } else { o.out[o.out.len() - 1 - i] } - o.spine[i], 0.45);
                out.push(open((n / 3..=n * 9 / 10).map(m).collect()));
            }
            let _ = k;
        }
        Look::Barbs => {
            out.push(open(o.spine[..=n * 24 / 25].to_vec()));
            let (a, b) = split();
            let c = chord(n);
            let pitch = (long * 0.034).clamp(HATCH + 0.05, 1.7);
            for s in [&a, &b] {
                let away = if dot(s[half / 2] - o.spine[n / 2], left(c)) > 0.0 { 1.0 } else { -1.0 };
                out.extend(hatch(&area(s), unit(mul(c, 0.74) + mul(left(c), away * 0.67)), pitch));
            }
        }
        Look::Vein => {
            out.push(open(o.spine[n / 8..=n * 9 / 10].to_vec()));
            for k in 1..5 {
                let i = n * (k * 2) / 11;
                for side in [0, 1] {
                    let e = if side == 0 { o.out[(i + n / 6).min(half - 1)] } else { o.out[o.out.len() - 1 - (i + n / 6).min(half - 1)] };
                    out.push(open(vec![o.spine[i], o.spine[i].lerp(e, 0.86)]));
                }
            }
        }
        Look::Shaded3 => {
            let c = mul(o.out.iter().fold(p(0.0, 0.0), |a, b| a + *b), 1.0 / o.out.len() as f64);
            // Cut off everything on the side of the light.
            let mut shade = vec![];
            for i in 0..o.out.len() {
                let (a, b) = (o.out[i], o.out[(i + 1) % o.out.len()]);
                let (u, v) = (dot(a - c, LIGHT), dot(b - c, LIGHT));
                if u <= 0.0 {
                    shade.push(a);
                }
                if (u <= 0.0) != (v <= 0.0) {
                    shade.push(a.lerp(b, u / (u - v)));
                }
            }
            if shade.len() > 2 {
                out.extend(hatch(&shade, unit(p(1.0, 1.0)), pitch.max(0.9)));
            }
        }
        Look::Cross => {
            for d in [p(1.0, 1.7), p(-1.0, 1.7)] {
                out.extend(hatch(&o.out, unit(d), (long * 0.16).clamp(2.4, 5.0)));
            }
        }
        Look::Upright => out.extend(hatch(&o.out, p(0.0, 1.0), pitch.max(0.9))),
        Look::Shaded2 | Look::Ribs => {
            let c = mul(o.out.iter().fold(p(0.0, 0.0), |a, b| a + *b), 1.0 / o.out.len() as f64);
            let u = chord(n);
            let (l, w) = o.out.iter().fold((0.0f64, 0.0f64), |a, q| (a.0.max(dot(*q - c, u).abs()), a.1.max(dot(*q - c, left(u)).abs())));
            // Meridians, as on a ball
            let k = if o.look == Look::Ribs { (w / 1.35).floor().clamp(1.0, 5.0) } else { (w / 1.6).floor().clamp(1.0, 4.0) };
            for i in 1..=(2.0 * k) as usize {
                let f = i as f64 / (k + 0.5) - 1.0;
                if o.look == Look::Shaded2 && dot(left(u), LIGHT) * f > -0.15 {
                    continue;
                }
                let v = (0..=20).map(|j| (j as f64 / 10.0 - 1.0) * 0.84).map(|t| c + mul(u, l * t) + mul(left(u), w * f * (1.0 - t * t).sqrt())).collect();
                out.push(open(v));
            }
        }
        Look::Seeds => {
            // Sunflower spiral, with room between the seeds
            let c = mul(o.out.iter().fold(p(0.0, 0.0), |a, b| a + *b), 1.0 / o.out.len() as f64);
            for i in 0..220 {
                let r = 1.62 * (i as f64 + 0.3).sqrt();
                let q = c + mul(dir(i as f64 * 2.399_963), r * 0.62 * 1.25);
                if !inside(&o.out, q) || Cover::new(o.out.clone(), true).near(q, 1.0) {
                    continue;
                }
                out.push(Path::new((0..10).map(|k| q + mul(dir(k as f64 / 10.0 * TAU), 0.42)).collect(), true));
            }
        }
        Look::Plain | Look::Line | Look::Thread => {}
    }
    out.retain(|q| q.pts.len() > 1);
    out
}

/// The outline without places that are narrower than GAP: sharp tips and tight notches would burn into a dark spot.
fn blunt(v: &[P]) -> Option<Vec<P>> {
    use i_overlay::core::fill_rule::FillRule;
    use i_overlay::float::simplify::SimplifyShape;
    use i_overlay::mesh::float::outline::offset::OutlineOffset;
    use i_overlay::mesh::float::style::{LineJoin, OutlineStyle};
    type Shapes = Vec<Vec<Vec<[f64; 2]>>>;
    let r = GAP / 2.0 + 0.01;
    let by = |s: Shapes, d: f64| -> Shapes { s.outline(&OutlineStyle::new(d).line_join(LineJoin::Round(0.3))) };
    let one = Path::new(v.to_vec(), true).simplified(0.004);
    let s: Shapes = one.pts.iter().map(|q| [q.x, q.y]).collect::<Vec<_>>().simplify_shape(FillRule::NonZero);
    let s = by(by(by(s, -r), 2.0 * r), -r);
    let of = |v: &Vec<[f64; 2]>| v.iter().map(|q| p(q[0], q[1])).collect::<Vec<_>>();
    let size = |v: &[P]| (0..v.len()).map(|i| (v[i], v[(i + 1) % v.len()])).map(|(a, b)| a.x * b.y - a.y * b.x).sum::<f64>().abs();
    s.iter().filter_map(|q| q.first()).map(of).filter(|q| q.len() > 2).max_by(|a, b| size(a).total_cmp(&size(b)))
}

/// The parts of a drawing, front first, in mm and as large as wanted; and its width and height.
pub fn fitted(spec: &Spec) -> (Vec<Obj>, (f64, f64)) {
    let size = if spec.size.is_finite() { spec.size.clamp(*SIZES.start(), *SIZES.end()) } else { 75.0 };
    let spec = &Spec { size, density: if spec.density.is_finite() { spec.density.clamp(*DENSITY.start(), *DENSITY.end()) } else { 1.0 }, ..spec.clone() };
    // Parts have a smallest size, so the right working size is found step by step.
    let mut s = size;
    let mut objs = plan(spec, s);
    for _ in 0..5 {
        let b = measure(&objs);
        s = (s * size / b.w().max(b.h()).max(1e-6)).clamp(size * 0.2, size * 3.0);
        objs = plan(spec, s);
    }
    let b = measure(&objs);
    if b.is_empty() {
        return (vec![], (0.0, 0.0));
    }
    let k = (size - 0.02) / b.w().max(b.h()).max(1e-6);
    let (w, h) = (b.w() * k + 0.02, b.h() * k + 0.02);
    let c = b.center();
    let to = |q: P| p((q.x - c.x) * k + w / 2.0, (q.y - c.y) * k + h / 2.0);
    for o in &mut objs {
        o.out.iter_mut().chain(&mut o.spine).for_each(|q| *q = to(*q));
    }
    (objs, (w, h))
}

pub fn draw(spec: &Spec) -> Art {
    let (objs, (w, h)) = fitted(spec);
    if objs.is_empty() {
        return Art::default();
    }

    // Front to back: what is drawn already hides what comes later.
    let mut covers: Vec<Cover> = vec![];
    let mut paths: Vec<Path> = vec![];
    for o in &objs {
        let lone = o.out.is_empty();
        let edge = if lone { vec![] } else { blunt(&o.out).unwrap_or_default() };
        if !lone && edge.is_empty() {
            continue;
        }
        let outline = if lone { Path::new(o.spine.clone(), false) } else { Path::new(edge.clone(), true) };
        let area = outline.bbox().grow(GAP, GAP);
        let near: Vec<&Cover> = covers.iter().filter(|c| c.area.intersects(&area)).collect();
        let hidden = |q: P| near.iter().any(|c| c.hides(q));
        let mut seen = visible(&outline, &hidden);
        if lone {
            // One clean stroke instead of dashes
            seen.sort_by(|a, b| length(&b.pts).total_cmp(&length(&a.pts)));
            seen.truncate(if o.look == Look::Line { 1 } else { usize::MAX });
            seen.retain(|q| length(&q.pts) >= 1.2);
            covers.extend(seen.iter().map(|q| Cover::new(q.pts.clone(), false)));
            paths.append(&mut seen);
            continue;
        }
        let part: f64 = seen.iter().map(|q| q.len()).sum::<f64>() / outline.len().max(1e-9);
        if part < if matches!(o.look, Look::Stem | Look::Seeds) || matches!(spec.what, What::Figure(..)) { 0.05 } else { SEEN } {
            continue;
        }
        let mut own = vec![Cover::new(edge.clone(), true)];
        paths.append(&mut seen);
        for d in details(o) {
            // Inside this part, away from its outline and from the lines it already has.
            let bad = |q: P| own[0].near(q, GAP) || !inside(&edge, q) || own[1..].iter().any(|c| c.hides(q)) || hidden(q);
            for q in visible(&d, &bad) {
                own.push(Cover::new(q.pts.clone(), q.closed));
                paths.push(q);
            }
        }
        covers.push(own.swap_remove(0));
    }
    let round = |v: f64| (v * 1000.0).round() / 1000.0;
    let mut paths: Vec<Path> = join_paths(paths.into_iter().map(|q| q.simplified(0.008)).collect(), 0.02);
    for q in &mut paths {
        q.pts.iter_mut().for_each(|v| *v = p(round(v.x.clamp(0.0, w)), round(v.y.clamp(0.0, h))));
    }
    let mut paths = clear(paths);
    for q in &mut paths {
        q.pts.iter_mut().for_each(|v| *v = p(round(v.x), round(v.y)));
    }
    let paths = tidy(paths, p(0.0, h));
    let burn = paths.iter().map(|q| q.len()).sum();
    let closest = closest(&paths);
    Art { paths, area: (w, h), burn, closest }
}

/// Trims whatever is still closer than GAP to a longer line, and ends that curl back to their own line.
fn clear(mut paths: Vec<Path>) -> Vec<Path> {
    use std::collections::HashMap;
    const CELL: f64 = 1.0;
    let near = GAP - 0.015;
    let cell = |q: P| ((q.x / CELL).floor() as i64, (q.y / CELL).floor() as i64);
    let mut grid: HashMap<(i64, i64), Vec<(P, P)>> = HashMap::new();
    let mut out = vec![];
    paths.sort_by(|a, b| b.len().total_cmp(&a.len()));
    for q in paths {
        let close = |a: P| {
            let (x, y) = cell(a);
            (-1..=1).any(|i| (-1..=1).any(|j| grid.get(&(x + i, y + j)).is_some_and(|v| v.iter().any(|(b, c)| seg_dist(a, *b, *c) < near))))
        };
        let mut pieces = visible(&q, &close);
        for q in pieces.iter_mut().filter(|q| !q.closed) {
            for _ in 0..2 {
                // A hook: near to a place of the same line that is further away along the line.
                let hook = |v: &[P]| {
                    let mut at = 0.0;
                    v.windows(2).any(|w| {
                        at += w[0].dist(w[1]);
                        at > 0.95 && seg_dist(v[0], w[0], w[1]) < near
                    })
                };
                while q.pts.len() > 2 && hook(&q.pts) {
                    q.pts.remove(0);
                }
                q.pts.reverse();
            }
        }
        pieces.retain(|q| q.len() >= SHORTEST);
        for q in pieces {
            for (a, b) in q.edges() {
                let n = (a.dist(b) / 0.3).ceil().max(1.0) as usize;
                for i in 0..n {
                    let (a, b) = (a.lerp(b, i as f64 / n as f64), a.lerp(b, (i + 1) as f64 / n as f64));
                    grid.entry(cell(a)).or_default().push((a, b));
                }
            }
            out.push(q);
        }
    }
    out.into_iter().map(|q| q.simplified(0.012)).collect()
}

/// Always the nearest line next, from whichever end is closer.
fn tidy(mut left: Vec<Path>, mut here: P) -> Vec<Path> {
    let mut out = Vec::with_capacity(left.len());
    while !left.is_empty() {
        let mut best = (f64::INFINITY, 0, 0);
        for (i, q) in left.iter().enumerate() {
            let last = q.pts.len() - 1;
            for k in 0..=last {
                if q.closed || k == 0 || k == last {
                    let d = q.pts[k].dist(here);
                    if d < best.0 {
                        best = (d, i, k);
                    }
                }
            }
        }
        let mut q = left.remove(best.1);
        if q.closed {
            q.pts.rotate_left(best.2);
            here = q.pts[0];
        } else {
            if best.2 > 0 {
                q.pts.reverse();
            }
            here = q.pts[q.pts.len() - 1];
        }
        out.push(q);
    }
    out
}

/// Smallest distance between two lines, or between far apart places of the same line. None: more than 2 mm.
pub fn closest(paths: &[Path]) -> Option<f64> {
    nearest(paths).map(|q| q.0)
}

/// The same, with the place.
pub fn nearest(paths: &[Path]) -> Option<(f64, P, bool)> {
    use std::collections::HashMap;
    const CELL: f64 = 2.0;
    // Two sides of a pointed leaf meet at its tip; that is not a flaw.
    const SAME: f64 = 4.0;
    let cell = |v: f64| (v / CELL).floor() as i64;
    let mut grid: HashMap<(i64, i64), Vec<(usize, f64, P, P)>> = HashMap::new();
    let total: Vec<f64> = paths.iter().map(|q| q.len()).collect();
    let short = |i: usize| paths[i].edges().scan(0.0, |at, (a, b)| {
        let l = a.dist(b);
        let n = (l / 0.5).ceil().max(1.0) as usize;
        let v: Vec<(f64, P, P)> = (0..n).map(|k| (*at + l * k as f64 / n as f64, a.lerp(b, k as f64 / n as f64), a.lerp(b, (k + 1) as f64 / n as f64))).collect();
        *at += l;
        Some(v)
    }).flatten().collect::<Vec<_>>();
    for i in 0..paths.len() {
        for (at, a, b) in short(i) {
            grid.entry((cell(a.x), cell(a.y))).or_default().push((i, at, a, b));
        }
    }
    let mut best = (CELL, p(0.0, 0.0), false);
    for i in 0..paths.len() {
        for (at, a, _) in short(i) {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for (j, t, c, d) in grid.get(&(cell(a.x) + dx, cell(a.y) + dy)).into_iter().flatten() {
                        if *j == i {
                            let gap = (at - t).abs();
                            if gap.min(if paths[i].closed { total[i] - gap } else { f64::INFINITY }) < SAME {
                                continue;
                            }
                        }
                        let far = seg_dist(a, *c, *d);
                        if far < best.0 {
                            best = (far, a, *j == i);
                        }
                    }
                }
            }
        }
    }
    (best.0 < CELL).then_some(best)
}
