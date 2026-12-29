//! Motifs that are not made of stems: mandalas, butterflies, trees, mountains and so on. Each one is a list of parts,
//! front first; hidden lines, shading and spacing are the business of `draw`.
use super::draw::*;
use kerfly::geom::*;
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Figure {
    Mandala,
    Snowflake,
    Butterfly,
    Feather,
    Mushroom,
    Conifer,
    Tree,
    Mountain,
    Shell,
    Fish,
    Sun,
    Moon,
    Compass,
    Insect,
    Fruit,
    Pot,
    Flourish,
    Arrow,
    Nautical,
    Bloom,
    Tool,
    ToolSet,
    Cookware,
    Drink,
    Food,
    Vegetable,
    Grill,
    Farm,
    Badge,
    /// Not in the table below: see `kitchen::emblem_names`.
    Emblem,
    /// A set of `occasions::SETS`.
    Motif(u8),
}

/// Figure, how many there are, category, name, and the names of the variants if they differ.
pub const FIGURES: &[(Figure, u32, &str, &str, &[&str])] = &[
    (Figure::Bloom, 18, "Flowers", "Bloom", &["Daisy", "Sunflower", "Poppy", "Tulip", "Rose", "Bluebell", "Aster", "Buttercup", "Cosmos", "Poppy pod", "Dahlia", "Anemone", "Cotton", "Tulip pair", "Daisy pair", "Rose with buds", "Marguerite", "Periwinkle"]),
    (Figure::Pot, 12, "Flowers", "Potted plant", &["Cactus in a pot", "Tulips in a pot", "Fern in a pot", "Daisies in a pot", "Aloe in a pot", "Rubber plant", "Vase of poppies", "Vase of tulips", "Vase of eucalyptus", "Sunflowers in a vase", "Round cactus", "Herbs in a pot"]),
    (Figure::Fruit, 12, "Food", "Fruit", &["Apple", "Pear", "Cherries", "Lemon", "Strawberry", "Pumpkin", "Grapes", "Plum", "Three apples", "Blueberries", "Pomegranate", "Acorns"]),
    (Figure::Mushroom, 10, "Woodland", "Mushrooms", &[]),
    (Figure::Conifer, 4, "Woodland", "Fir trees", &[]),
    (Figure::Tree, 4, "Woodland", "Tree", &[]),
    (Figure::Mountain, 10, "Landscapes", "Mountains", &[]),
    (Figure::Butterfly, 8, "Animals", "Butterfly", &[]),
    (Figure::Insect, 9, "Animals", "Insect", &["Bee", "Dragonfly", "Ladybird", "Slim bee", "Slim dragonfly", "Ladybird on a leaf", "Bumblebee", "Broad-winged dragonfly", "Beetle"]),
    (Figure::Fish, 3, "Animals", "Fish", &[]),
    (Figure::Feather, 6, "Animals", "Feather", &[]),
    (Figure::Shell, 8, "Sea", "Scallop shell", &[]),
    (Figure::Nautical, 4, "Sea", "Nautical", &["Ship's wheel", "Anchor", "Ship's wheel, eight spokes", "Anchor with waves"]),
    (Figure::Sun, 10, "Sky", "Sun", &[]),
    (Figure::Moon, 8, "Sky", "Moon", &[]),
    (Figure::Compass, 6, "Sky", "Compass rose", &[]),
    (Figure::Snowflake, 24, "Christmas", "Snowflake", &[]),
    (Figure::Mandala, 30, "Mandalas", "Mandala", &[]),
    (Figure::Flourish, 18, "Ornaments", "Flourish", &[]),
    (Figure::Arrow, 6, "Ornaments", "Arrow", &[]),
    (Figure::Tool, 16, "Kitchen", "Kitchen tool", super::kitchen::TOOLS),
    (Figure::ToolSet, 12, "Kitchen", "Kitchen tools cooking", super::kitchen::SETS),
    (Figure::Cookware, 16, "Kitchen", "Kitchen cooking", super::kitchen::COOKWARE),
    (Figure::Drink, 12, "Drinks", "Bar drinks", super::kitchen::DRINKS),
    (Figure::Food, 16, "Food", "Kitchen baking food", super::kitchen::FOOD),
    (Figure::Vegetable, 16, "Vegetables", "Kitchen garden vegetable", super::kitchen::VEGETABLES),
    (Figure::Grill, 8, "Grill", "Barbecue bbq grill meat", super::kitchen::GRILL),
    (Figure::Farm, 8, "Animals", "Farm animal butcher", super::kitchen::FARM),
    (Figure::Badge, 20, "Name frames", "Frame label monogram initial name empty", super::kitchen::BADGES),
];

pub fn obj(look: Look, out: Vec<P>) -> Obj {
    let b = BBox::of(out.iter().copied());
    let y = (b.min.y + b.max.y) / 2.0;
    Obj { look, spine: (0..=N).map(|i| p(b.min.x, y).lerp(p(b.max.x, y), i as f64 / N as f64)).collect(), out }
}
pub fn thread(spine: Vec<P>) -> Obj {
    Obj { look: Look::Thread, out: vec![], spine }
}
pub fn at_polar(c: P, a: f64, r: f64) -> P {
    c + mul(dir(a), r)
}
pub fn circle(look: Look, c: P, r: f64) -> Obj {
    let mut o = oval(look, c, 0.0, 2.0 * r, 2.0 * r);
    o.out = (0..72).map(|i| at_polar(c, i as f64 / 72.0 * TAU, r)).collect();
    o
}

/// A smooth line through points.
pub fn smooth(v: &[P], closed: bool) -> Vec<P> {
    let n = v.len() as i64;
    let g = |i: i64| if closed { v[i.rem_euclid(n) as usize] } else { v[i.clamp(0, n - 1) as usize] };
    let mut out = vec![];
    for i in 0..if closed { n } else { n - 1 } {
        let (a, b, c, d) = (g(i - 1), g(i), g(i + 1), g(i + 2));
        for k in 0..14 {
            let t = k as f64 / 14.0;
            let (t2, t3) = (t * t, t * t * t);
            let f = |a: f64, b: f64, c: f64, d: f64| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (3.0 * b - a - 3.0 * c + d) * t3);
            out.push(p(f(a.x, b.x, c.x, d.x), f(a.y, b.y, c.y, d.y)));
        }
    }
    if !closed {
        out.push(v[n as usize - 1]);
    }
    out
}

/// A body described by its left and right side, both from bottom to top.
fn body(look: Look, l: &[P], r: &[P]) -> Obj {
    let even = |v: &[P]| -> Vec<P> { (0..=N * 2).map(|i| along(v, i as f64 / (N * 2) as f64).0).collect() };
    let (l, mut r) = (even(l), even(r));
    let spine = l.iter().zip(&r).map(|(a, b)| a.lerp(*b, 0.5)).collect();
    r.reverse();
    Obj { look, out: l.into_iter().chain(r).collect(), spine }
}
/// The same, symmetrical around x = c.x; `half` lists (height, half width) from bottom to top.
pub fn turned(look: Look, c: P, half: &[(f64, f64)]) -> Obj {
    let side = |k: f64| smooth(&half.iter().map(|q| p(c.x + k * q.1, c.y + q.0)).collect::<Vec<_>>(), false);
    let (mut l, mut r) = (side(-1.0), side(1.0));
    // Close the bottom and the top in the middle.
    let (lo, hi) = (p(c.x, c.y + half[0].0), p(c.x, c.y + half[half.len() - 1].0));
    for v in [&mut l, &mut r] {
        v.insert(0, lo);
        v.push(hi);
        v.dedup_by(|a, b| a.dist(*b) < 1e-9);
    }
    body(look, &l, &r)
}
fn mirrored(v: &[Obj], x: f64) -> Vec<Obj> {
    v.iter()
        .cloned()
        .map(|mut o| {
            o.out.iter_mut().chain(&mut o.spine).for_each(|q| q.x = 2.0 * x - q.x);
            o
        })
        .collect()
}
pub fn part(kind: Kind, width: f64, count: u32) -> Part {
    let mut q: Part = serde_json::from_str("{\"part\":\"leaf\",\"size\":0.1}").expect("is valid");
    (q.part, q.width, q.count) = (kind, width, count);
    q
}
fn stalk(a: P, b: P, bow: f64, w: f64) -> Obj {
    let d = b - a;
    ribbon(bezier(a, a + mul(d, 0.33) + mul(left(d), bow), a + mul(d, 0.66) + mul(left(d), bow), b), w, w * 0.8)
}

pub fn plan(f: Figure, n: u32, s: f64, dice: &mut Dice) -> Vec<Obj> {
    match f {
        Figure::Mandala => mandala(n, s, dice),
        Figure::Snowflake => snowflake(n, s, dice),
        Figure::Butterfly => butterfly(n, s, dice),
        Figure::Feather => feather(n, s, dice),
        Figure::Mushroom => mushrooms(n, s, dice),
        Figure::Conifer => conifers(n, s, dice),
        Figure::Tree => tree(n, s, dice),
        Figure::Mountain => mountains(n, s, dice),
        Figure::Shell => shell(n, s),
        Figure::Fish => fish(n, s),
        Figure::Sun => sun(n, s),
        Figure::Moon => moon(n, s, dice),
        Figure::Compass => compass(n, s),
        Figure::Insect => insect(n, s),
        Figure::Fruit => fruit(n, s, dice),
        Figure::Pot => pot(n, s, dice),
        Figure::Flourish => flourish(n, s),
        Figure::Arrow => arrow(n, s),
        Figure::Nautical => nautical(n, s),
        Figure::Bloom => bloom(n, s, dice),
        Figure::Tool => super::kitchen::tool(n, s),
        Figure::ToolSet => super::kitchen::set(n, s),
        Figure::Cookware => super::kitchen::cookware(n, s),
        Figure::Drink => super::kitchen::drink(n, s, dice),
        Figure::Food => super::kitchen::food(n, s),
        Figure::Vegetable => super::kitchen::vegetable(n, s, dice),
        Figure::Grill => super::kitchen::grill(n, s),
        Figure::Farm => super::kitchen::farm(n, s),
        Figure::Badge => super::kitchen::badge(n, s),
        Figure::Motif(set) => super::occasions::plan(set, n, s),
        Figure::Emblem => super::kitchen::emblem(n, s, dice),
    }
}

fn mandala(n: u32, s: f64, dice: &mut Dice) -> Vec<Obj> {
    let fold = [8, 12, 10, 16, 6, 14][n as usize % 6] as usize;
    let o = p(0.0, 0.0);
    let big = s / 2.0;
    let mut out = vec![circle(Look::Plain, o, big * 0.05)];
    let mut r = big * 0.05;
    let mut half = false;
    let mut kind = n as usize % 5;
    while r < big * 0.8 {
        kind = (kind + 1 + (dice.next() * 2.0) as usize) % 5;
        let len = (big * (0.17 + 0.13 * dice.next())).min(big - r);
        // Twice as many further out, as long as they do not get tiny.
        let k = if r > big * 0.45 && kind != 3 { fold * 2 } else { fold };
        let room = TAU * (r + len * 0.5) / k as f64;
        if room < 2.4 {
            r += len * 0.5;
            continue;
        }
        let turn = if half { 0.5 } else { 0.0 };
        half = !half;
        let around = |i: usize| (i as f64 + turn) / k as f64 * TAU + PI / 2.0;
        for i in 0..k {
            let a = around(i);
            match kind {
                0 | 1 => {
                    let l = len * 1.3;
                    let w = (room * 0.98 / l).min(0.85);
                    let q = blade(if kind == 0 { Look::Plain } else { Look::Petal }, at_polar(o, a, r), a, l, w, 0.0);
                    if l > 7.0 && w * l > 4.0 {
                        out.push(blade(Look::Plain, at_polar(o, a, r + l * 0.2), a, l * 0.52, w * 0.85, 0.0));
                    }
                    out.push(Obj { look: Look::Plain, ..q });
                }
                2 => out.push(circle(Look::Plain, at_polar(o, a, r + room * 0.34), room * 0.34)),
                3 => {
                    let l = len * 1.45;
                    let mut q = blade(Look::Grain, at_polar(o, a, r), a, l, (room * 0.8 / l).min(0.6), 0.0);
                    q.look = Look::Grain;
                    out.push(q);
                }
                _ => {
                    // Arches
                    let l = len * 1.15;
                    let w = room * 0.49;
                    let u = dir(a);
                    let arch = |k: f64| -> Vec<P> {
                        (0..=24).map(|j| j as f64 / 24.0 * PI).map(|t| at_polar(o, a, r) + mul(left(u), w * k * t.cos()) + mul(u, l * (0.4 + 0.6 * k) * t.sin().powf(0.75))).collect()
                    };
                    if w > 2.6 {
                        out.push(thread(arch(0.55)));
                    }
                    out.push(obj(Look::Plain, arch(1.0)));
                }
            }
        }
        r += match kind {
            2 => room * 0.72,
            0 | 1 => len * 0.95,
            _ => len * 1.02,
        };
        if dice.next() < 0.35 && r < big * 0.8 {
            r += 0.9;
            out.push(circle(Look::Plain, o, r));
            r += 0.6;
        }
    }
    if n % 2 == 0 {
        out.push(circle(Look::Plain, o, r + 1.4));
    }
    out
}

fn snowflake(n: u32, s: f64, dice: &mut Dice) -> Vec<Obj> {
    let o = p(0.0, 0.0);
    let r = s / 2.0;
    let k = 3 + (n % 3) as usize;
    let twigs: Vec<(f64, f64)> = (0..k).map(|i| (0.3 + 0.56 * i as f64 / (k - 1) as f64 + dice.sway() * 0.03, (0.34 - 0.2 * i as f64 / k as f64) * (0.75 + 0.5 * dice.next()))).collect();
    let angle = [PI / 3.0, PI / 4.0, PI / 3.0, PI / 2.6][n as usize % 4];
    let style = (n / 4) % 6;
    let mut out = vec![];
    for i in 0..6 {
        let a = i as f64 * TAU / 6.0 + PI / 2.0;
        match style {
            1 => out.push(circle(Look::Plain, at_polar(o, a, r * 0.95), (r * 0.05).max(0.8))),
            2 => out.push(obj(Look::Plain, [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)].map(|(x, y)| at_polar(o, a, r * 0.93) + mul(dir(a), y * r * 0.07) + mul(left(dir(a)), x * r * 0.045)).to_vec())),
            3 => out.push(blade(Look::Grain, at_polar(o, a, r * 0.78), a, r * 0.24, 0.42, 0.0)),
            _ => {}
        }
        if style >= 4 {
            let l = r * 0.27;
            out.push(blade(Look::Plain, at_polar(o, a, r * 0.05), a, l, if style == 4 { 0.42 } else { 0.62 }, 0.0));
        }
        out.push(thread(vec![at_polar(o, a, r * if style >= 4 { 0.33 } else { 0.05 }), at_polar(o, a, r)]));
        for (t, l) in &twigs {
            let c = at_polar(o, a, r * t);
            out.push(thread(vec![c + mul(dir(a + angle), r * l), c, c + mul(dir(a - angle), r * l)]));
        }
    }
    if style < 4 {
        let hex = |r: f64, t: f64| (0..6).map(|i| at_polar(o, (i as f64 + t) * TAU / 6.0 + PI / 2.0, r)).collect::<Vec<_>>();
        out.push(obj(Look::Plain, hex(r * 0.17, if n % 2 == 0 { 0.0 } else { 0.5 })));
    }
    out
}

fn butterfly(n: u32, s: f64, dice: &mut Dice) -> Vec<Obj> {
    let k = s / 100.0;
    let j = |d: &mut Dice, v: f64| v + d.sway() * 4.0;
    let q = |x: f64, y: f64| p(x * k, y * k);
    let tail = n % 3 == 2;
    let (up, out_x) = (j(dice, 34.0), j(dice, 44.0));
    let upper = [q(2.0, 6.0), q(12.0, 20.0), q(out_x * 0.68, up), q(out_x, up + 2.0), q(out_x + 2.0, up - 11.0), q(out_x - 7.0, 9.0), q(24.0, -2.0), q(8.0, 0.0)];
    let low = j(dice, -28.0);
    let lower = if tail { vec![q(2.0, 1.0), q(14.0, 0.5), q(30.0, -4.0), q(34.0, -15.0), q(26.0, low + 2.0), q(24.0, low - 14.0), q(20.0, low - 13.0), q(17.0, low), q(8.0, low * 0.7)] } else { vec![q(2.0, 1.0), q(14.0, 0.5), q(31.0, -4.0), q(36.0, -15.0), q(30.0, low), q(18.0, low - 4.0), q(8.0, low * 0.62)] };
    let mut side: Vec<Obj> = vec![];
    for (i, w) in [smooth(&upper, true), smooth(&lower, true)].into_iter().enumerate() {
        let root = w[0];
        let far = |a: f64| {
            let e = dir(a);
            w.iter().copied().filter(|v| dot(unit(*v - root), e) > 0.985).max_by(|a, b| a.dist(root).total_cmp(&b.dist(root))).unwrap_or(root)
        };
        let cells = if s < 60.0 { 3 } else { 4 };
        let (a0, a1) = if i == 0 { (0.93, 0.18) } else { (-0.12, -1.12) };
        for c in 0..cells {
            let a = a0 + (a1 - a0) * (c as f64 + 0.5) / cells as f64;
            let e = far(a);
            let l = e.dist(root);
            if n % 2 == 0 {
                let r = (l * 0.045).max(0.9);
                side.push(circle(Look::Plain, root.lerp(e, 0.88), r));
            }
            // Cells between the veins
            let to = if n % 2 == 0 { 0.74 } else { 0.86 };
            side.push(blade(if n % 4 < 2 { Look::Grain } else { Look::Plain }, root.lerp(e, 0.2), (e - root).y.atan2((e - root).x), l * (to - 0.2), 0.3, 0.0));
        }
        side.push(obj(Look::Plain, w));
    }
    let mut out = vec![turned(Look::Round, p(0.0, 10.5 * k), &[(0.0, 0.3 * k), (1.5 * k, 2.4 * k), (4.0 * k, 2.4 * k), (5.6 * k, 0.4 * k)])];
    out.push(turned(Look::Dark, p(0.0, -23.0 * k), &[(0.0, 0.3 * k), (6.0 * k, 1.9 * k), (18.0 * k, 2.3 * k), (28.0 * k, 3.0 * k), (33.0 * k, 0.8 * k)]));
    for f in [1.0, -1.0] {
        out.push(thread(bezier(q(f * 1.0, 16.5), q(f * 3.0, 26.0), q(f * 8.0, 34.0), q(f * 13.0, 37.0))));
        out.push(circle(Look::Plain, q(f * 13.8, 37.8), (0.9 * k).max(0.7)));
    }
    let other = mirrored(&side, 0.0);
    out.extend(side);
    out.extend(other);
    out
}

fn feather(n: u32, s: f64, dice: &mut Dice) -> Vec<Obj> {
    let mut out = vec![];
    let count = [1, 1, 1, 2, 1, 3][n as usize % 6];
    for i in 0..count {
        let lean = if count == 1 { 0.12 } else { 0.42 * (i as f64 - (count - 1) as f64 / 2.0) };
        let bend = (0.25 + 0.4 * dice.next()) * if n % 2 == 0 { 1.0 } else { -1.0 };
        let l = s * if count == 1 { 1.0 } else { 0.92 - 0.1 * (i % 2) as f64 };
        let axis = curve(p(0.0, 0.0), PI / 2.0 - lean, l, bend);
        let w = l * [0.11, 0.14, 0.085, 0.1, 0.16, 0.09][n as usize % 6];
        let vane: Vec<P> = (0..=N * 3).map(|i| along(&axis, 0.2 + 0.8 * i as f64 / (N * 3) as f64).0).collect();
        // A few notches where the barbs have parted
        let cuts: Vec<(f64, f64)> = (0..4).map(|k| (0.22 + 0.17 * k as f64 + dice.sway() * 0.03, if k % 2 == 0 { 1.0 } else { -1.0 })).collect();
        let half = |t: f64, side: f64| {
            let round = if n % 3 == 1 { 0.55 } else { 0.8 };
            let mut h = w * (PI * t.powf(0.72)).sin().max(0.0).powf(round);
            for (c, f) in &cuts {
                if *f == side && n % 4 != 3 {
                    let d = (t - c) / 0.035;
                    if (0.0..1.0).contains(&d) {
                        h *= 0.55 + 0.45 * d;
                    }
                }
            }
            h
        };
        let m = vane.len() - 1;
        let side = |f: f64| -> Vec<P> { (0..=m).map(|i| vane[i] + mul(left(unit(vane[(i + 1).min(m)] - vane[i.max(1) - 1])), f * half(i as f64 / m as f64, f))).collect() };
        let (a, mut b) = (side(1.0), side(-1.0));
        b.reverse();
        out.push(Obj { look: Look::Barbs, out: a.into_iter().chain(b).collect(), spine: vane });
        out.push(thread((0..=6).map(|i| along(&axis, 0.24 * i as f64 / 6.0).0).collect()));
    }
    out
}

fn grass(out: &mut Vec<Obj>, x: f64, y: f64, h: f64, dice: &mut Dice) {
    for i in 0..5 {
        let f = i as f64 / 2.0 - 1.0;
        out.push(line(curve(p(x + f * h * 0.16, y), PI / 2.0 - f * 0.45, h * (0.75 + 0.35 * dice.next()), -f * 0.7)));
    }
}

fn mushrooms(n: u32, s: f64, dice: &mut Dice) -> Vec<Obj> {
    let count = [1, 2, 3, 1, 3][n as usize % 5];
    let tall = n % 3 == 1;
    let mut out = vec![];
    for i in 0..count {
        let k = s * [0.9, 0.62, 0.46][i] / if count == 1 { 1.0 } else { 1.05 };
        let x = [0.0, 0.33, -0.3][i] * s;
        let (cw, ch) = if tall { (k * 0.25, k * 0.36) } else { (k * 0.38, k * 0.3) };
        let y = k * if tall { 0.55 } else { 0.5 };
        let c = p(x, y);
        // Spots, the cap, its underside, a ring, the stem
        if n % 2 == 0 {
            for (a, b, r) in [(-0.45, 0.42, 0.13), (0.08, 0.68, 0.12), (0.45, 0.3, 0.1), (-0.05, 0.24, 0.11), (-0.72, 0.13, 0.07), (0.76, 0.1, 0.06)] {
                if r * cw > 0.8 {
                    out.push(oval(Look::Plain, c + p(a * cw, b * ch + 0.02 * k), 0.0, r * cw * 2.0, r * cw * 1.6));
                }
            }
        }
        let cap = |f: f64| smooth(&[p(0.0, -0.02 * k), p(0.5 * cw * f, -0.035 * k), p(0.96 * cw * f, 0.0), p(0.95 * cw * f, 0.22 * ch), p(0.7 * cw * f, 0.66 * ch), p(0.32 * cw * f, 0.94 * ch), p(0.0, ch)].map(|q| q + c), false);
        out.push(body(Look::Shaded, &cap(-1.0), &cap(1.0)));
        let under = turned(Look::Upright, c + p(0.0, -0.1 * k), &[(0.0, cw * 0.3), (0.035 * k, cw * 0.6), (0.1 * k, cw * 0.88)]);
        out.push(under);
        if n % 4 != 1 {
            out.push(turned(Look::Upright, c + p(0.0, -0.21 * k), &[(0.0, k * 0.1), (0.03 * k, k * 0.095), (0.075 * k, k * 0.055)]));
        }
        out.push(turned(Look::Shaded, p(x, 0.0), &[(0.0, k * 0.075), (0.05 * k, k * 0.1), (0.2 * k, k * 0.068), (y, k * 0.055)]));
        let f = if i == 1 { 1.0 } else { -1.0 };
        grass(&mut out, x + f * k * 0.17, 0.0, k * 0.22, dice);
    }
    if count == 1 {
        grass(&mut out, s * 0.17, 0.0, s * 0.17, dice);
    }
    out
}

fn conifer(out: &mut Vec<Obj>, at: P, h: f64, tiers: usize, wide: f64, dice: &mut Dice) {
    let trunk = h * 0.1;
    let top = at.y + h;
    let step = (h - trunk) / (tiers as f64 + 0.55);
    for i in 0..tiers {
        let w = h * wide * (0.3 + 0.7 * (i + 1) as f64 / tiers as f64) * (1.0 + dice.sway() * 0.04);
        let hi = top - step * i as f64 * 0.98;
        let lo = hi - step * 1.55;
        let teeth = (w / 1.9).floor().clamp(2.0, 5.0) as usize;
        let side = |f: f64| {
            let mut v = vec![p(at.x, lo + step * 0.1)];
            // A ragged edge of hanging twigs
            for t in 0..teeth {
                let a = (t as f64 + 0.5) / teeth as f64;
                let b = (t + 1) as f64 / teeth as f64;
                let y = |q: f64| lo + step * 0.1 + step * 0.16 * q * q;
                v.push(p(at.x + f * w * a, y(a) - step * 0.11));
                if t + 1 < teeth {
                    v.push(p(at.x + f * w * b, y(b) + step * 0.05));
                }
            }
            v.push(p(at.x + f * w * 1.06, lo + step * 0.16));
            v.extend((1..=8).map(|q| q as f64 / 8.0).map(|q| p(at.x + f * w * (1.0 - q).powf(1.35), lo + step * 0.16 + (hi - lo - step * 0.16) * q)));
            v
        };
        out.push(body(Look::Shaded, &side(-1.0), &side(1.0)));
    }
    let w = (h * 0.035).max(0.6);
    out.push(obj(Look::Plain, vec![p(at.x - w, at.y), p(at.x + w, at.y), p(at.x + w, at.y + trunk * 2.5), p(at.x - w, at.y + trunk * 2.5)]));
}

fn conifers(n: u32, s: f64, dice: &mut Dice) -> Vec<Obj> {
    let mut out = vec![];
    let tiers = 4 + (n % 3) as usize;
    let wide = [0.3, 0.24, 0.36, 0.2][n as usize % 4];
    match n % 4 {
        0 | 3 => conifer(&mut out, p(0.0, 0.0), s, tiers, wide, dice),
        1 => {
            conifer(&mut out, p(0.0, 0.0), s * 0.9, tiers, wide, dice);
            conifer(&mut out, p(s * 0.33, s * 0.03), s * 0.62, tiers - 1, wide * 1.1, dice);
        }
        _ => {
            conifer(&mut out, p(0.0, 0.0), s * 0.85, tiers, 0.28, dice);
            conifer(&mut out, p(-s * 0.32, s * 0.03), s * 0.58, tiers - 1, 0.3, dice);
            conifer(&mut out, p(s * 0.33, s * 0.02), s * 0.66, tiers - 1, 0.29, dice);
        }
    }
    let b = out.iter().flat_map(|o| &o.out).fold((0.0f64, 0.0f64), |a, q| (a.0.min(q.x), a.1.max(q.x)));
    out.push(thread(smooth(&[p(b.0 * 0.95, s * 0.015), p(b.0 * 0.4, s * 0.035), p(b.1 * 0.4, s * 0.02), p(b.1 * 0.95, s * 0.035)], false)));
    out
}

fn tree(n: u32, s: f64, dice: &mut Dice) -> Vec<Obj> {
    let (rx, ry) = [(0.4, 0.32), (0.3, 0.36), (0.44, 0.28), (0.34, 0.34)][n as usize % 4];
    let c = p(0.0, s * (0.98 - ry));
    let l = (s * [0.115, 0.13, 0.12][n as usize % 3]).max(6.0);
    let mut out = vec![];
    let mut leaves = vec![];
    let gap = l * 0.6;
    let count = (rx * ry * PI * s * s / (gap * gap)) as usize;
    for i in 0..count {
        let r = ((i as f64 + 0.5) / count as f64).sqrt();
        let a = i as f64 * 2.399_963 + dice.sway() * 0.1;
        let q = c + p(a.cos() * r * rx * s, a.sin() * r * ry * s);
        let away = (q - p(0.0, s * 0.3)).y.atan2(q.x) + dice.sway() * 0.35;
        leaves.push((r, blade(if n % 4 == 0 { Look::Leaf } else { Look::Grain }, q - mul(dir(away), l * 0.5), away, l * (0.9 + 0.2 * dice.next()), 0.42, dice.sway() * 0.5)));
    }
    // The outer ones lie behind, like roof tiles seen from below.
    leaves.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.extend(leaves.into_iter().map(|q| q.1));
    let w = s * 0.045;
    let trunk = |f: f64| smooth(&[p(f * w * 2.3, 0.0), p(f * w * 1.25, s * 0.05), p(f * w, s * 0.18), p(f * w * 0.9, s * 0.4), p(f * w * 0.6, s * 0.62)], false);
    out.push(body(Look::Shaded, &trunk(-1.0), &trunk(1.0)));
    for f in [-1.0, 1.0] {
        for (y, l) in [(0.26, 0.24), (0.36, 0.2)] {
            let a = p(f * w * 0.5, s * y);
            out.push(ribbon(bezier(a, a + p(f * s * l * 0.4, s * 0.03), a + p(f * s * l * 0.7, s * 0.09), a + p(f * s * l, s * 0.2)), w * 0.9, w * 0.4));
        }
    }
    if n % 2 == 1 {
        grass(&mut out, -s * 0.16, 0.0, s * 0.08, dice);
        grass(&mut out, s * 0.17, 0.0, s * 0.07, dice);
    }
    out
}

fn mountains(n: u32, s: f64, dice: &mut Dice) -> Vec<Obj> {
    let mut out = vec![];
    if n % 2 == 0 {
        for (x, h) in [(0.12, 0.24), (0.22, 0.18), (0.8, 0.2), (0.89, 0.25)] {
            conifer(&mut out, p(x * s, -s * 0.02), h * s, 3, 0.3, dice);
        }
    }
    let peaks: &[(f64, f64, f64)] = match n % 5 {
        0 => &[(0.34, 0.42, 0.33), (0.68, 0.55, 0.36)],
        1 => &[(0.5, 0.58, 0.44), (0.2, 0.34, 0.26), (0.82, 0.38, 0.28)],
        2 => &[(0.28, 0.36, 0.28), (0.72, 0.4, 0.3), (0.5, 0.6, 0.36)],
        3 => &[(0.62, 0.5, 0.4), (0.27, 0.38, 0.3)],
        _ => &[(0.22, 0.3, 0.24), (0.48, 0.44, 0.3), (0.76, 0.56, 0.32)],
    };
    for (x, h, w) in peaks {
        let top = p(x * s, h * s);
        let edge = |f: f64, d: &mut Dice| {
            let m = 9;
            (0..=m)
                .map(|i| {
                    let t = i as f64 / m as f64;
                    let wob = if i == 0 || i == m { 0.0 } else { d.sway() * 0.02 * s };
                    p(top.x + f * w * s * (1.0 - t).powf(1.12) + wob, top.y * t + wob * 0.5)
                })
                .collect::<Vec<_>>()
        };
        let (l, r) = (edge(-1.0, dice), edge(1.0, dice));
        let mut o = body(Look::Leaf, &l, &r);
        // The ridge runs down in a zigzag; everything right of it lies in the shade.
        let m = o.spine.len() - 1;
        for (i, q) in o.spine.iter_mut().enumerate() {
            let t = i as f64 / m as f64;
            let zig = ((t * 5.0).fract() - 0.5).abs() * 2.0 - 0.5;
            *q = p(top.x + zig * 0.07 * s * (1.0 - t).powf(0.5) * (1.0 - t).min(1.0) * 1.6 - 0.02 * s * (1.0 - t), top.y * t);
        }
        out.push(o);
    }
    let c = p(s * if n % 3 == 0 { 0.2 } else { 0.86 }, s * 0.6);
    if n % 3 != 2 {
        out.push(circle(Look::Plain, c, s * 0.065));
        if n % 3 == 0 {
            for i in 0..12 {
                let a = i as f64 / 12.0 * TAU;
                out.push(line(vec![at_polar(c, a, s * 0.085), at_polar(c, a, s * if i % 2 == 0 { 0.125 } else { 0.108 })]));
            }
        }
    } else {
        for (x, y) in [(0.2, 0.55), (0.3, 0.61), (0.13, 0.62)] {
            out.push(line(vec![p((x - 0.03) * s, (y + 0.015) * s), p(x * s, y * s), p((x + 0.03) * s, (y + 0.015) * s)]));
        }
    }
    if n >= 5 {
        // Water in front
        for i in 0..4 {
            let y = -s * 0.055 - i as f64 * (s * 0.032).max(1.4);
            let w = 0.42 - 0.07 * i as f64;
            out.push(thread((0..=60).map(|k| k as f64 / 60.0).map(|t| p(s * (0.52 - w + 2.0 * w * t), y + s * 0.007 * (t * TAU * 6.0 + i as f64).sin())).collect()));
        }
    }
    out
}

fn shell(n: u32, s: f64) -> Vec<Obj> {
    let ribs = 7 + 2 * (n % 3) as usize;
    let open = [1.05, 1.25, 0.9, 1.15][n as usize % 4];
    let r = s * 0.8;
    let base = p(0.0, 0.0);
    let edge = |t: f64| {
        let a = PI / 2.0 + open * (1.0 - 2.0 * t);
        let bump = (PI * t * ribs as f64).sin().abs().powf(0.6);
        at_polar(base, a, r * (0.8 + 0.2 * (PI * t).sin()) * (0.95 + 0.05 * bump))
    };
    let mut v: Vec<P> = vec![p(-r * 0.05, r * 0.02)];
    v.extend((0..=220).map(|i| edge(i as f64 / 220.0)));
    v.push(p(r * 0.05, r * 0.02));
    let mut out = vec![obj(Look::Plain, vec![p(-r * 0.2, -r * 0.05), p(-r * 0.05, r * 0.04), p(r * 0.05, r * 0.04), p(r * 0.2, -r * 0.05), p(r * 0.12, -r * 0.12), p(-r * 0.12, -r * 0.12)])];
    // Ribs start further out where they would run together.
    for i in 1..ribs {
        let e = edge(i as f64 / ribs as f64);
        out.push(thread(vec![base.lerp(e, (0.2 + 1.3 * ribs as f64 / r).min(0.55) + if i % 2 == 0 { 0.1 } else { 0.0 }), base.lerp(e, 0.985)]));
    }
    if n >= 4 {
        for k in [0.62, 0.8] {
            out.push(thread((0..=80).map(|i| base.lerp(edge(0.03 + 0.94 * i as f64 / 80.0), k)).collect()));
        }
    }
    out.push(obj(Look::Plain, v));
    out
}

fn fish(n: u32, s: f64) -> Vec<Obj> {
    let h = [0.17, 0.24, 0.14][n as usize % 3] * s;
    let mut out = vec![circle(Look::Plain, p(s * 0.13, h * 0.22), (s * 0.018).max(0.8))];
    out.push(line((0..=20).map(|i| i as f64 / 20.0 * 2.0 - 1.0).map(|t| p(s * (0.24 - 0.035 * t * t), h * 0.72 * t)).collect()));
    out.push(blade(Look::Leaf, p(s * 0.31, -h * 0.15), -0.35, s * 0.15, 0.42, -0.4));
    // Rows of scales
    let step = (s * 0.058).max(3.2);
    let half = |x: f64| h * (PI * (x / (s * 0.78)).powf(0.75)).sin().max(0.0).powf(0.8);
    let mut x = s * 0.3;
    let mut odd = false;
    while x < s * 0.7 {
        let m = (half(x) * 0.8 / step) as i32;
        for i in -m..=m {
            let y = (i as f64 + if odd { 0.5 } else { 0.0 }) * step;
            if y.abs() < half(x) * 0.84 {
                out.push(line((0..=12).map(|k| k as f64 / 12.0 * PI - PI / 2.0).map(|a| p(x + step * 0.42 * a.cos(), y + step * 0.4 * a.sin())).collect()));
            }
        }
        odd = !odd;
        x += step * 0.95;
    }
    let side = |f: f64| (0..=40).map(|i| i as f64 / 40.0 * s * 0.78).map(|x| p(x, f * half(x).max(if x > s * 0.6 { h * 0.2 } else { 0.0 }))).collect::<Vec<_>>();
    out.push(body(Look::Plain, &side(1.0), &side(-1.0)));
    let fan = |v: &[(f64, f64)]| obj(Look::Dark, smooth(&v.iter().map(|q| p(q.0 * s, q.1 * h)).collect::<Vec<_>>(), true));
    out.push(fan(&[(0.76, 0.0), (0.86, 0.75), (1.0, 1.15), (0.93, 0.0), (1.0, -1.15), (0.86, -0.75)]));
    out.push(fan(&[(0.3, 0.8), (0.42, 1.55), (0.6, 1.3), (0.62, 0.6)]));
    out.push(fan(&[(0.45, -0.7), (0.55, -1.4), (0.64, -1.15), (0.63, -0.5)]));
    out
}

fn sun(n: u32, s: f64) -> Vec<Obj> {
    let o = p(0.0, 0.0);
    let r = s * [0.2, 0.24, 0.17][n as usize % 3];
    let mut out = vec![];
    if n % 4 == 3 {
        // A flower of light in the middle
        for i in 0..8 {
            out.push(blade(Look::Grain, o, i as f64 / 8.0 * TAU, r * 0.8, 0.5, 0.0));
        }
    }
    if n % 4 == 1 {
        out.push(circle(Look::Round, o, r * 0.72));
    }
    out.push(circle(if n % 4 == 0 || n % 4 == 2 { Look::Round } else { Look::Plain }, o, r));
    let k = [16, 12, 24, 20][n as usize % 4];
    let long = s / 2.0 - r - 1.0;
    for i in 0..k {
        let a = i as f64 / k as f64 * TAU + PI / 2.0;
        let l = long * if i % 2 == 0 { 1.0 } else { 0.62 };
        let w = TAU * (r + 1.0) / k as f64 * 0.92;
        let at = at_polar(o, a, r + 1.0);
        match n % 5 {
            // Flames
            1 => {
                let spine: Vec<P> = (0..=N).map(|j| j as f64 / N as f64).map(|t| at + mul(dir(a), l * t) + mul(left(dir(a)), w.min(l * 0.3) * 0.3 * (t * TAU).sin())).collect();
                out.push(Obj { look: Look::Plain, out: around(&spine, |t| w.min(l * 0.3) / 2.0 * (1.0 - t).powf(0.85)), spine });
            }
            2 => out.push(blade(Look::Grain, at, a, l, (w * 1.05 / l).min(0.5), 0.0)),
            3 if i % 2 == 1 => out.push(line(vec![at, at_polar(o, a, r + 1.0 + l)])),
            4 if i % 2 == 1 => out.push(circle(Look::Plain, at_polar(o, a, r + 1.0 + l * 0.6), (w * 0.3).max(0.7))),
            _ => {
                let q = |x: f64, y: f64| at + mul(dir(a), y) + mul(left(dir(a)), x);
                out.push(body(Look::Shaded, &[q(w / 2.0, 0.0), q(0.0, l)], &[q(-w / 2.0, 0.0), q(0.0, l)]));
            }
        }
    }
    out
}

pub fn star(c: P, r: f64, points: usize, deep: f64) -> Obj {
    obj(Look::Plain, (0..points * 2).map(|i| at_polar(c, i as f64 / (points * 2) as f64 * TAU + PI / 2.0, if i % 2 == 0 { r } else { r * deep })).collect())
}

fn moon(n: u32, s: f64, dice: &mut Dice) -> Vec<Obj> {
    let r = s * 0.48;
    let (d, k) = [(0.45, 0.8), (0.3, 0.86), (0.6, 0.78), (0.36, 0.76)][n as usize % 4];
    let o = p(0.0, 0.0);
    let c = p(r * d, r * 0.06);
    let q = r * k;
    // Where the two circles cross
    let l = o.dist(c);
    let base = (c - o).y.atan2((c - o).x);
    let cut = ((r * r + l * l - q * q) / (2.0 * r * l)).clamp(-1.0, 1.0).acos();
    let cut2 = ((q * q + l * l - r * r) / (2.0 * q * l)).clamp(-1.0, 1.0).acos();
    let outer: Vec<P> = (0..=60).map(|i| i as f64 / 60.0).map(|t| at_polar(o, base + cut + (TAU - 2.0 * cut) * t, r)).collect();
    let inner: Vec<P> = (0..=60).map(|i| i as f64 / 60.0).map(|t| at_polar(c, base + PI - cut2 + 2.0 * cut2 * t, q)).collect();
    let mut out = vec![];
    if n >= 4 {
        // Flowers grow on it
        let mut list = vec![];
        for (t, z, m) in [(0.62, 0.26, 6), (0.75, 0.2, 5), (0.5, 0.17, 5)] {
            let at = outer[(t * 60.0) as usize].lerp(inner[(t * 60.0) as usize], 0.4);
            let l = (z * s).max(9.0);
            grow(&mut list, &part(Kind::Flower, 0.66, m), at - mul(dir(1.0), l / 2.0), 1.0, l, 0.0, dice);
            for a in [2.6, 5.2] {
                list.push(blade(Look::Leaf, at_polar(at, a, l * 0.42), a, l * 0.62, 0.36, 0.3));
            }
        }
        // Flowers before leaves
        let (a, b): (Vec<Obj>, Vec<Obj>) = list.into_iter().partition(|o| o.look != Look::Leaf);
        out.extend(a);
        out.extend(b);
    }
    // The two sides are the outer and the inner edge.
    out.push(body(if n >= 4 { Look::Plain } else { Look::Shaded }, &outer, &inner));
    for (x, y, z) in [(0.42, 0.3, 0.075), (0.3, -0.05, 0.05), (0.52, -0.06, 0.04), (0.4, -0.3, 0.06)].iter().take(2 + n as usize % 3) {
        out.push(star(p(x * s, y * s), (z * s).max(2.6), if n % 2 == 0 { 5 } else { 4 }, if n % 2 == 0 { 0.45 } else { 0.36 }));
    }
    out
}

fn compass(n: u32, s: f64) -> Vec<Obj> {
    let o = p(0.0, 0.0);
    let r = s / 2.0;
    let mut out = vec![];
    if n % 3 == 1 {
        out.push(circle(Look::Plain, o, r * 0.07));
    }
    let point = |a: f64, l: f64, w: f64| {
        let tip = at_polar(o, a, l);
        let q = |f: f64| at_polar(o, a + f * PI / 4.0, w);
        let mut v = body(Look::Leaf, &[o, q(1.0), tip], &[o, q(-1.0), tip]);
        v.spine = (0..=N).map(|i| o.lerp(tip, i as f64 / N as f64)).collect();
        v
    };
    let ring = r * if n % 2 == 0 { 0.66 } else { 0.98 };
    let main = if n % 2 == 0 { r } else { r * 0.9 };
    for i in 0..4 {
        out.push(point(i as f64 * PI / 2.0 + PI / 2.0, main, r * 0.17));
    }
    for i in 0..4 {
        out.push(point(i as f64 * PI / 2.0 + PI / 4.0, r * if n % 2 == 0 { 0.6 } else { 0.68 }, r * 0.15));
    }
    if n % 4 >= 2 {
        for i in 0..8 {
            out.push(point((i as f64 + 0.5) * PI / 4.0, r * 0.45, r * 0.12));
        }
    }
    if n % 5 != 4 {
        let gap = (r * 0.05).max(1.4);
        let ticks = [32, 24, 16, 36][n as usize % 4];
        let thin = ((TAU * ring / 1.8) as usize / 8 * 8).max(8);
        for i in 0..ticks.min(thin) {
            let a = i as f64 / ticks.min(thin) as f64 * TAU;
            if gap > 2.0 {
                out.push(line(vec![at_polar(o, a, ring - gap + GAP * 1.02), at_polar(o, a, ring - GAP * 1.02)]));
            }
        }
        let round = |r: f64| (0..=120).map(|i| at_polar(o, i as f64 / 120.0 * TAU, r)).collect::<Vec<_>>();
        out.push(thread(round(ring)));
        out.push(thread(round(ring - gap)));
    }
    out
}

fn insect(n: u32, s: f64) -> Vec<Obj> {
    let k = s / 100.0;
    let q = |x: f64, y: f64| p(x * k, y * k);
    let mut out = vec![];
    let feelers = |out: &mut Vec<Obj>, y: f64| {
        for f in [1.0, -1.0] {
            out.push(line(bezier(q(f * 2.5, y), q(f * 5.0, y + 7.0), q(f * 9.0, y + 11.0), q(f * 14.0, y + 11.0))));
        }
    };
    let legs = |out: &mut Vec<Obj>, x: f64, l: f64, ys: [f64; 3]| {
        for f in [1.0, -1.0] {
            for (i, y) in ys.into_iter().enumerate() {
                let up = [0.9, 0.15, -0.7][i];
                out.push(line(vec![q(f * x, y), q(f * (x + l * 0.55), y + l * 0.45 * up), q(f * (x + l), y + l * 0.5 * up - l * 0.35)]));
            }
        }
    };
    match n {
        0 | 3 | 6 => {
            // Bees: striped body, two pairs of wings
            let fat = [1.0, 0.85, 1.25][n as usize / 3];
            out.push(turned(Look::Round, q(0.0, 25.0), &[(0.0, 1.0 * k), (3.0 * k, 7.0 * k), (8.0 * k, 7.0 * k), (12.0 * k, 1.0 * k)]));
            out.push(turned(Look::Shaded, q(0.0, 7.0), &[(0.0, 2.0 * k), (3.0 * k, 9.0 * k * fat), (12.0 * k, 9.5 * k * fat), (18.0 * k, 2.0 * k)]));
            let bodyw = |t: f64| (PI * t.powf(0.7)).sin().max(0.0).powf(0.7) * 12.0 * fat;
            let mut y0 = 0.0;
            for (i, y1) in [0.2, 0.4, 0.6, 0.8, 1.0].into_iter().enumerate() {
                let side = |f: f64| (0..=10).map(|j| y0 + (y1 - y0) * j as f64 / 10.0).map(|t| q(f * bodyw(t), 7.0 - 46.0 * t)).collect::<Vec<_>>();
                out.push(body(if i % 2 == 1 { Look::Dark } else { Look::Plain }, &side(-1.0), &side(1.0)));
                y0 = y1 + 0.012;
            }
            for f in [1.0, -1.0] {
                let a = PI / 2.0 - f * 1.15;
                out.push(blade(Look::Vein, q(f * 6.0, 20.0), a, 47.0 * k, 0.42, -f * 0.3));
                out.push(blade(Look::Vein, q(f * 7.0, 13.0), PI / 2.0 - f * 1.85, 33.0 * k, 0.45, -f * 0.3));
            }
            feelers(&mut out, 36.0);
            legs(&mut out, 9.0, 11.0, [24.0, 10.0, -4.0]);
        }
        1 | 4 | 7 => {
            let w = [0.2, 0.15, 0.26][n as usize / 3];
            for f in [1.0, -1.0] {
                out.push(circle(Look::Plain, q(f * 3.6, 40.0), 3.4 * k));
            }
            out.push(turned(Look::Shaded, q(0.0, 20.0), &[(0.0, 1.5 * k), (5.0 * k, 5.0 * k), (12.0 * k, 5.0 * k), (17.0 * k, 1.5 * k)]));
            for i in 0..7 {
                let y = 19.5 - i as f64 * 9.0;
                out.push(turned(if i % 2 == 0 { Look::Plain } else { Look::Dark }, q(0.0, y - 8.3), &[(0.0, 1.9 * k), (4.0 * k, 2.4 * k), (8.3 * k, 1.9 * k)]));
            }
            for f in [1.0, -1.0] {
                out.push(blade(Look::Vein, q(f * 4.5, 31.0), PI / 2.0 - f * 1.32, 50.0 * k, w, -f * 0.12));
                out.push(blade(Look::Vein, q(f * 4.5, 25.0), PI / 2.0 - f * 1.82, 46.0 * k, w * 1.15, -f * 0.12));
            }
        }
        _ => {
            let beetle = n == 8;
            out.push(turned(Look::Dark, q(0.0, 26.0), &[(0.0, 11.0 * k), (5.0 * k, 11.0 * k), (12.0 * k, 5.0 * k), (13.0 * k, 0.5 * k)]));
            let half = |f: f64| {
                let edge = smooth(&[q(f * 0.6, 24.5), q(f * 12.0, 23.0), q(f * 23.0, 10.0), q(f * if beetle { 20.0 } else { 24.0 }, -8.0), q(f * if beetle { 12.0 } else { 15.0 }, -25.0), q(f * 0.6, if beetle { -36.0 } else { -31.0 })], false);
                obj(Look::Plain, edge)
            };
            for f in [1.0, -1.0] {
                if beetle {
                    for x in [6.0, 11.5] {
                        out.push(line(bezier(q(f * x, 17.0), q(f * (x + 1.0), 5.0), q(f * x, -10.0), q(f * x * 0.7, -24.0))));
                    }
                } else {
                    for (x, y, r) in [(9.0, 13.0, 4.0), (16.0, 0.0, 3.8), (7.5, -7.0, 4.0), (10.0, -20.0, 3.0)] {
                        out.push(circle(Look::Dark, q(f * x, y), r * k));
                    }
                }
                out.push(half(f));
            }
            feelers(&mut out, 37.0);
            legs(&mut out, 22.0, 13.0, [16.0, 1.0, -14.0]);
            if n == 5 {
                out.push(blade(Look::Leaf, q(-62.0, -52.0), 0.72, 165.0 * k, 0.52, 0.25));
            }
        }
    }
    out
}

fn apple(out: &mut Vec<Obj>, c: P, r: f64) {
    out.push(blade(Look::Leaf, c + p(r * 0.08, r * 1.12), 0.45, r * 0.85, 0.42, -0.5));
    out.push(stalk(c + p(0.0, r * 0.74), c + p(r * 0.12, r * 1.35), -0.12, r * 0.09));
    let side = |f: f64| smooth(&[p(0.0, -0.86), p(f * 0.28, -0.96), p(f * 0.68, -0.72), p(f * 0.98, -0.05), p(f * 0.85, 0.6), p(f * 0.4, 0.84), p(0.0, 0.7)].map(|q| c + mul(q, r)), false);
    out.push(body(Look::Round, &side(-1.0), &side(1.0)));
}

fn fruit(n: u32, s: f64, dice: &mut Dice) -> Vec<Obj> {
    let mut out = vec![];
    let r = s * 0.4;
    match n {
        0 => apple(&mut out, p(0.0, 0.0), r),
        8 => {
            apple(&mut out, p(-0.16 * s, 0.0), s * 0.21);
            apple(&mut out, p(0.24 * s, -0.02 * s), s * 0.19);
            apple(&mut out, p(0.06 * s, 0.24 * s), s * 0.19);
        }
        1 => {
            out.push(blade(Look::Leaf, p(s * 0.01, s * 0.86), 0.25, s * 0.27, 0.42, -0.5));
            out.push(stalk(p(0.0, s * 0.8), p(s * 0.04, s * 0.97), -0.1, s * 0.03));
            out.push(turned(Look::Round, p(0.0, 0.0), &[(0.0, s * 0.08), (s * 0.04, s * 0.19), (s * 0.24, s * 0.29), (s * 0.45, s * 0.2), (s * 0.66, s * 0.13), (s * 0.79, s * 0.08), (s * 0.82, s * 0.02)]));
        }
        2 => {
            for (x, y) in [(-0.2, 0.0), (0.2, -0.06)] {
                out.push(oval(Look::Round, p(x * s, y * s), PI / 2.0, s * 0.31, s * 0.33));
            }
            out.push(blade(Look::Leaf, p(s * 0.05, s * 0.66), -0.35, s * 0.36, 0.42, 0.4));
            out.push(blade(Look::Leaf, p(s * 0.03, s * 0.66), PI + 0.4, s * 0.3, 0.42, -0.4));
            out.push(stalk(p(-0.19 * s, 0.14 * s), p(0.04 * s, 0.68 * s), 0.14, s * 0.018));
            out.push(stalk(p(0.2 * s, 0.08 * s), p(0.04 * s, 0.68 * s), -0.12, s * 0.018));
        }
        3 => {
            out.push(blade(Look::Leaf, p(-s * 0.35, s * 0.18), 0.9, s * 0.36, 0.42, -0.6));
            let v = [(-0.45, 0.0), (-0.36, 0.08), (-0.18, 0.21), (0.08, 0.24), (0.3, 0.13), (0.4, 0.05), (0.46, 0.0), (0.4, -0.06), (0.28, -0.16), (0.05, -0.24), (-0.2, -0.2), (-0.37, -0.09)];
            out.push(obj(Look::Round, smooth(&v.map(|q| p(q.0 * s, q.1 * s)), true)));
        }
        4 => {
            for i in 0..7 {
                let a = PI / 2.0 + (i as f64 - 3.0) * 0.48;
                out.push(blade(Look::Grain, p(0.0, s * 0.31), a + if i == 3 { 0.0 } else { (i as f64 - 3.0).signum() * 0.75 }, s * 0.23, 0.4, 0.0));
            }
            for y in 0..5 {
                let m = [2, 3, 2, 1, 1][y];
                for x in 0..m {
                    let c = p((x as f64 - (m - 1) as f64 / 2.0) * s * 0.17, s * (0.13 - 0.13 * y as f64));
                    out.push(blade(Look::Plain, c, -PI / 2.0, (s * 0.045).max(2.4), 0.6, 0.0));
                }
            }
            out.push(turned(Look::Round, p(0.0, -s * 0.52), &[(0.0, s * 0.02), (s * 0.08, s * 0.12), (s * 0.35, s * 0.28), (s * 0.62, s * 0.33), (s * 0.8, s * 0.2), (s * 0.84, s * 0.02)]));
        }
        5 => {
            out.push(stalk(p(0.0, s * 0.24), p(s * 0.06, s * 0.46), -0.1, s * 0.07));
            out.push(blade(Look::Leaf, p(-s * 0.02, s * 0.33), PI - 0.45, s * 0.28, 0.55, 0.4));
            // Ribs from the middle outwards
            for (x, w) in [(0.0, 0.17), (0.17, 0.15), (-0.17, 0.15), (0.31, 0.14), (-0.31, 0.14)] {
                let h = 0.62 - 0.35 * f64::abs(x);
                out.push(oval(if x > 0.1 { Look::Shaded2 } else { Look::Plain }, p(x * s, 0.0), PI / 2.0, h * s, w * 2.0 * s));
            }
        }
        6 => {
            out.push(blade(Look::Leaf, p(s * 0.02, s * 0.02), 0.35, s * 0.4, 0.6, 0.3));
            out.push(blade(Look::Leaf, p(-s * 0.02, s * 0.02), PI - 0.35, s * 0.36, 0.6, -0.3));
            grow(&mut out, &part(Kind::Cluster, 0.6, 6), p(0.0, 0.0), -PI / 2.0, s * 0.75, 0.0, dice);
            out.push(stalk(p(0.0, 0.0), p(s * 0.04, s * 0.2), 0.1, s * 0.03));
        }
        7 => {
            for (x, y) in [(-0.1, 0.0), (0.18, 0.12)] {
                out.push(line(curve(p((x + 0.06) * s, (y - 0.19) * s), 1.9, s * 0.36, -0.9)));
                out.push(oval(Look::Round, p(x * s, y * s), 1.35, s * 0.5, s * 0.44));
            }
            out.push(blade(Look::Leaf, p(s * 0.02, s * 0.27), 1.9, s * 0.32, 0.4, 0.4));
        }
        9 => {
            for (x, y) in [(-0.2, 0.0), (0.12, -0.04), (-0.03, 0.22), (0.34, 0.16)] {
                let c = p(x * s, y * s);
                out.push(star(c + p(-s * 0.01, s * 0.05), (s * 0.05).max(2.4), 5, 0.5));
                out.push(circle(Look::Round, c, s * 0.155));
            }
            for (a, x, y) in [(2.2, -0.12, 0.3), (0.9, 0.2, 0.28), (3.3, -0.3, 0.02)] {
                out.push(blade(Look::Leaf, p(x * s, y * s), a, s * 0.3, 0.46, 0.3));
            }
        }
        10 => {
            for f in [0.0, 0.7, -0.7] {
                out.push(blade(Look::Grain, p(f * s * 0.05, s * 0.33), PI / 2.0 - f * 0.8, s * 0.19, 0.5, 0.0));
            }
            out.push(circle(Look::Round, p(0.0, 0.0), s * 0.36));
            out.push(blade(Look::Leaf, p(s * 0.2, s * 0.24), 0.6, s * 0.33, 0.4, -0.4));
        }
        _ => {
            grow(&mut out, &part(Kind::Acorn, 0.62, 0), p(-s * 0.05, s * 0.05), -1.9, s * 0.48, 0.0, dice);
            grow(&mut out, &part(Kind::Acorn, 0.62, 0), p(s * 0.08, s * 0.05), -1.15, s * 0.45, 0.0, dice);
            for (a, l) in [(1.57, 0.5), (0.45, 0.46), (2.7, 0.46)] {
                out.push(blade(Look::Lobed(4), p(0.0, s * 0.09), a, l * s, 0.55, 0.2));
            }
        }
    }
    out
}

fn pot(n: u32, s: f64, dice: &mut Dice) -> Vec<Obj> {
    let vase = matches!(n, 6..=9);
    let mut out = vec![];
    let (w, h) = if vase { (s * 0.15, s * 0.4) } else { (s * 0.2, s * 0.3) };
    if vase {
        out.push(turned(Look::Plain, p(0.0, h * 0.96), &[(0.0, w * 0.62), (h * 0.05, w * 0.68), (h * 0.09, w * 0.62)]));
        out.push(turned(Look::Round, p(0.0, 0.0), &[(0.0, w * 0.6), (h * 0.12, w * 0.9), (h * 0.42, w * 1.15), (h * 0.74, w * 0.72), (h * 0.95, w * 0.52)]));
    } else {
        out.push(obj(Look::Plain, vec![p(-w, h * 0.78), p(w, h * 0.78), p(w, h), p(-w, h)]));
        out.push(body(Look::Shaded, &[p(0.0, 0.0), p(-w * 0.62, 0.0), p(-w * 0.86, h * 0.76), p(0.0, h * 0.76)], &[p(0.0, 0.0), p(w * 0.62, 0.0), p(w * 0.86, h * 0.76), p(0.0, h * 0.76)]));
    }
    let top = p(0.0, h);
    let mut heads = |out: &mut Vec<Obj>, q: Part, l: f64, spots: &[(f64, f64)], leaves: f64| {
        let mut later = vec![];
        for (x, y) in spots {
            let a = p(x * s * 0.14, h);
            let b = p(x * s, y * s);
            let u = unit(b - a.lerp(b, 0.6) + p(0.0, s * 0.06));
            grow(out, &q, b, u.y.atan2(u.x), l * s, 0.0, dice);
            later.push(stalk(a, b + mul(u, if q.part == Kind::Flower { l * s * 0.4 } else { 0.0 }), x * -0.22, s * 0.012));
        }
        out.extend(later);
        if leaves > 0.0 {
            for (x, a, l) in [(0.03, 1.15, 0.3), (-0.03, 2.0, 0.32), (0.05, 0.75, 0.24), (-0.05, 2.45, 0.25)] {
                out.push(blade(Look::Leaf, p(x * s, h), a, l * s, leaves, if x > 0.0 { -0.6 } else { 0.6 }));
            }
        }
    };
    match n {
        0 => {
            for (c, a, l, w) in [(p(0.0, h + s * 0.22), PI / 2.0, 0.5, 0.2), (p(s * 0.17, h + s * 0.26), 1.35, 0.24, 0.1), (p(-s * 0.17, h + s * 0.2), 1.8, 0.22, 0.1)] {
                out.push(oval(Look::Ribs, c, a, l * s, w * s));
            }
        }
        10 => {
            grow(&mut out, &part(Kind::Flower, 0.6, 6), p(-s * 0.02, h + s * 0.36), PI / 2.0, (s * 0.17).max(9.0), 0.0, dice);
            out.push(oval(Look::Ribs, p(0.0, h + s * 0.17), PI / 2.0, s * 0.44, s * 0.46));
        }
        1 | 7 => heads(&mut out, part(Kind::Tulip, 0.33, 0), 0.17, &[(0.0, 0.78), (0.2, 0.7), (-0.2, 0.72)], 0.24),
        2 => {
            for a in [1.57, 1.1, 2.04, 0.62, 2.52, 0.2, 2.94] {
                grow(&mut out, &part(Kind::Frond, 0.3, 0), top, a, s * 0.55, if a < 1.5 { -0.7 } else if a > 1.6 { 0.7 } else { 0.0 }, dice);
            }
        }
        3 => heads(&mut out, part(Kind::Flower, 0.4, 11), 0.21, &[(0.02, 0.76), (0.24, 0.66), (-0.23, 0.68)], 0.3),
        4 => {
            for (a, l) in [(1.57, 0.5), (1.2, 0.48), (1.95, 0.48), (0.8, 0.42), (2.35, 0.42), (0.42, 0.34), (2.72, 0.34)] {
                out.push(blade(Look::Shaded, top, a, l * s, 0.2, (1.57 - a) * -0.5));
            }
        }
        5 => {
            for (y, a, l) in [(0.1, 0.5, 0.33), (0.13, 2.65, 0.34), (0.24, 0.85, 0.32), (0.28, 2.3, 0.32), (0.38, 1.5, 0.32)] {
                out.push(blade(Look::Leaf, top + p(0.0, y * s), a, l * s, 0.5, 0.2));
            }
            out.push(stalk(top, top + p(0.0, s * 0.4), 0.02, s * 0.02));
        }
        6 => heads(&mut out, part(Kind::Flower, 0.92, 5), 0.24, &[(0.02, 0.76), (0.27, 0.64), (-0.25, 0.68)], 0.0),
        8 => {
            for a in [1.57, 1.05, 2.1] {
                let axis = curve(top, a, s * 0.55, (1.57 - a) * -0.4);
                for i in (0..5).rev() {
                    let (c, u) = along(&axis, 0.3 + 0.7 * i as f64 / 4.0);
                    for f in if i == 4 { vec![0.0] } else { vec![0.9, -0.9] } {
                        let mut o = blade(Look::Plain, c, u.y.atan2(u.x) + f, (s * 0.12).max(6.0), 0.8, 0.0);
                        o.look = Look::Leaf;
                        out.push(o);
                    }
                }
                out.push(thread(axis));
            }
        }
        9 => heads(&mut out, part(Kind::Flower, 0.3, 16), 0.27, &[(0.02, 0.76), (0.27, 0.62), (-0.26, 0.66)], 0.42),
        _ => {
            for a in [1.57, 1.25, 1.9, 0.9, 2.25] {
                let axis = curve(top, a, s * (0.5 - 0.1 * (a - 1.57f64).abs()), (1.57 - a) * -0.6);
                for i in (0..8).rev() {
                    let (c, u) = along(&axis, 0.15 + 0.85 * i as f64 / 7.0);
                    for f in if i == 7 { vec![0.0] } else { vec![0.8, -0.8] } {
                        out.push(blade(Look::Grain, c, u.y.atan2(u.x) + f, (s * 0.085).max(5.0), 0.34, 0.0));
                    }
                }
                out.push(thread(axis));
            }
        }
    }
    out
}

/// A curl: a line that winds up into a spiral.
pub fn curl(at: P, a: f64, len: f64, turns: f64, side: f64) -> Vec<P> {
    let mut q = at;
    let mut v = vec![q];
    let m = 90;
    for i in 0..m {
        let t = (i as f64 + 0.5) / m as f64;
        let bend = side * TAU * turns * t.powf(2.4);
        q = q + mul(dir(a + bend), len / m as f64 * (1.0 - 0.45 * t));
        v.push(q);
    }
    v
}

fn flourish(n: u32, s: f64) -> Vec<Obj> {
    let k = n % 6;
    let w = (s * [0.02, 0.0, 0.028][n as usize / 6]).min(3.0);
    let rib = |v: Vec<P>| {
        if w < 1.0 { thread(v) } else { Obj { look: Look::Plain, out: around(&v, |t| (w / 2.0 * (PI * (0.12 + 0.8 * t)).sin()).max(0.42)), spine: v } }
    };
    let mut half: Vec<Obj> = vec![];
    let leaf = |c: P, a: f64, l: f64, b: f64| blade(Look::Leaf, c, a, (l * s).max(5.0), 0.38, b);
    let x = s * 0.035;
    match k {
        0 => {
            half.push(rib(curl(p(x, 0.0), 0.35, s * 0.62, 0.95, -1.0)));
            half.push(rib(curl(p(x, -s * 0.02), -0.5, s * 0.36, 1.0, 1.0)));
            half.push(leaf(p(s * 0.2, s * 0.08), 1.2, 0.12, -0.5));
            half.push(leaf(p(s * 0.36, s * 0.0), -0.9, 0.12, 0.5));
        }
        1 => {
            half.push(rib(curl(p(x, 0.0), 0.0, s * 0.68, 0.9, 1.0)));
            half.push(rib(curl(p(s * 0.09, -s * 0.012), -0.35, s * 0.34, 1.05, -1.0)));
            half.push(rib(curl(p(s * 0.06, s * 0.012), 0.6, s * 0.28, 1.0, -1.0)));
        }
        2 => {
            let axis = bezier(p(x, 0.0), p(s * 0.15, s * 0.09), p(s * 0.3, -s * 0.09), p(s * 0.46, 0.0));
            for i in (0..5).rev() {
                let (c, u) = along(&axis, 0.12 + 0.2 * i as f64);
                let a = u.y.atan2(u.x);
                for f in [0.7, -0.7] {
                    half.push(leaf(c + mul(dir(a + f), GAP + w * 0.3), a + f, 0.105 - 0.012 * i as f64, -f * 0.5));
                }
            }
            half.push(rib(axis));
        }
        3 => {
            for (y, l, a) in [(0.0, 0.6, 0.12), (0.03, 0.42, 0.75), (-0.03, 0.42, -0.6)] {
                half.push(rib(curl(p(x, y * s), a, s * l, 0.95, if y < 0.0 { 1.0 } else { -1.0 })));
            }
        }
        4 => {
            half.push(rib(curl(p(x, 0.0), 1.0, s * 0.55, 1.0, -1.0)));
            half.push(rib(curl(p(x, 0.0), -1.0, s * 0.55, 1.0, 1.0)));
            half.push(leaf(p(s * 0.22, 0.0), 0.0, 0.2, 0.0));
        }
        _ => {
            half.push(leaf(p(s * 0.3, s * 0.03), 0.9, 0.13, -0.4));
            half.push(leaf(p(s * 0.3, -s * 0.03), -0.9, 0.13, 0.4));
            half.push(rib(curl(p(x, s * 0.01), 0.55, s * 0.4, 1.1, -1.0)));
            half.push(rib(curl(p(x, -s * 0.01), -0.55, s * 0.4, 1.1, 1.0)));
            half.push(rib(vec![p(s * 0.18, 0.0), p(s * 0.25, 0.0), p(s * 0.32, 0.0), p(s * 0.4, 0.0), p(s * 0.47, 0.0)]));
        }
    }
    let r = s * 0.03;
    let mid = match (n / 2) % 3 {
        0 => obj(Look::Plain, vec![p(0.0, r * 1.5), p(r, 0.0), p(0.0, -r * 1.5), p(-r, 0.0)]),
        1 => circle(Look::Plain, p(0.0, 0.0), r * 0.8),
        _ => star(p(0.0, 0.0), r * 1.4, 4, 0.45),
    };
    let other = mirrored(&half, 0.0);
    std::iter::once(mid).chain(half).chain(other).collect()
}

fn arrow(n: u32, s: f64) -> Vec<Obj> {
    let mut out = vec![];
    let turn = if n % 2 == 0 { 0.0 } else { 0.72 };
    for f in if n >= 4 { vec![1.0, -1.0] } else { vec![1.0] } {
        let a = if n >= 4 { PI / 2.0 - f * 0.75 } else { turn };
        let u = dir(a);
        let at = |t: f64, y: f64| mul(u, (t - 0.5) * s) + mul(left(u), y * s);
        let mut head = body(Look::Leaf, &[at(0.88, 0.0), at(0.86, 0.045), at(1.0, 0.0)], &[at(0.88, 0.0), at(0.86, -0.045), at(1.0, 0.0)]);
        head.spine = (0..=N).map(|i| at(0.88 + 0.12 * i as f64 / N as f64, 0.0)).collect();
        out.push(head);
        for q in [1.0, -1.0] {
            let edge = vec![at(0.03, q * 0.012), at(0.0, q * 0.055), at(0.2, q * 0.055), at(0.25, q * 0.012)];
            let mut v = obj(Look::Dark, edge);
            v.spine = vec![at(0.0, 0.0), at(0.2, q * 0.12)];
            out.push(v);
        }
        if n % 3 != 0 {
            for t in [0.3, 0.33, 0.8, 0.83] {
                out.push(line(vec![at(t, 0.022), at(t, 0.0065)]));
                out.push(line(vec![at(t, -0.0065), at(t, -0.022)]));
            }
        }
        if n % 3 == 2 || n == 3 {
            for q in [1.0, -1.0] {
                for i in 0..3 {
                    out.push(blade(Look::Leaf, at(0.42 + 0.11 * i as f64, q * 0.008), a + q * 0.8, (s * 0.11).max(6.0), 0.4, -q * 0.4));
                }
            }
        }
        out.push(ribbon((0..=20).map(|i| at(0.02 + 0.86 * i as f64 / 20.0, 0.0)).collect(), s * 0.011, s * 0.011));
    }
    out
}

fn nautical(n: u32, s: f64) -> Vec<Obj> {
    let o = p(0.0, 0.0);
    let mut out = vec![];
    if n % 2 == 0 {
        let k = if n == 0 { 6 } else { 8 };
        let r = s / 2.0;
        out.push(circle(Look::Round, o, r * 0.1));
        out.push(circle(Look::Plain, o, r * 0.17));
        for i in 0..k * 2 {
            // Wooden pegs in the rim
            out.push(circle(Look::Plain, at_polar(o, (i as f64 + 0.5) / (k * 2) as f64 * TAU + PI / 2.0, r * 0.635), (r * 0.022).max(0.6)));
        }
        let ring = |r: f64| (0..=120).map(|i| at_polar(o, i as f64 / 120.0 * TAU, r)).collect::<Vec<_>>();
        for q in [0.55, 0.72] {
            out.push(thread(ring(r * q)));
        }
        for i in 0..k {
            let a = i as f64 / k as f64 * TAU + PI / 2.0;
            let u = dir(a);
            let bar = |from: f64, half: &[(f64, f64)]| {
                let side = |f: f64| half.iter().map(|q| at_polar(o, a, r * (from + q.0)) + mul(left(u), f * q.1 * r)).collect::<Vec<_>>();
                body(Look::Shaded, &smooth(&side(1.0), false), &smooth(&side(-1.0), false))
            };
            out.push(bar(0.75, &[(0.0, 0.025), (0.06, 0.04), (0.16, 0.05), (0.23, 0.035), (0.25, 0.005)]));
            out.push(bar(0.19, &[(0.0, 0.03), (0.12, 0.045), (0.24, 0.03), (0.34, 0.035)]));
        }
    } else {
        let q = |x: f64, y: f64| p(x * s, y * s);
        out.push(circle(Look::Plain, q(0.0, 0.44), s * 0.032));
        out.push(circle(Look::Plain, q(0.0, 0.44), s * 0.066));
        out.push(turned(Look::Shaded, q(0.0, 0.27), &[(0.0, 0.17 * s), (0.02 * s, 0.185 * s), (0.045 * s, 0.17 * s)]));
        let arm = |f: f64| {
            let v = [(0.0, -0.5), (0.18, -0.44), (0.33, -0.28), (0.38, -0.08), (0.45, -0.13), (0.36, 0.06), (0.24, -0.1), (0.31, -0.09), (0.26, -0.24), (0.14, -0.35), (0.035, -0.39)];
            v.map(|(x, y)| q(f * x, y)).to_vec()
        };
        // Both arms are one piece.
        let mut v = arm(1.0);
        v.extend(arm(-1.0).into_iter().skip(1).rev());
        let mut shank = body(Look::Shaded, &[q(-0.032, -0.34), q(-0.026, 0.37)], &[q(0.032, -0.34), q(0.026, 0.37)]);
        shank.look = Look::Shaded;
        out.push(shank);
        out.push(obj(Look::Dark, v));
        if n == 3 {
            for i in 0..3 {
                let y = -0.3 - 0.075 * i as f64;
                out.push(thread((0..=100).map(|k| k as f64 / 100.0).map(|t| q(-0.62 + 1.24 * t, y + 0.022 * (t * TAU * 5.0 + i as f64 * 1.6).sin())).collect()));
            }
        }
    }
    out
}

fn bloom(n: u32, s: f64, dice: &mut Dice) -> Vec<Obj> {
    let mut out = vec![];
    let one = |out: &mut Vec<Obj>, q: Part, l: f64, root: P, top: P, leaf: (Kind, f64, f64), dice: &mut Dice| {
        let bow = if top.x > root.x { 0.07 } else { -0.07 };
        let axis = bezier(root, root.lerp(top, 0.33) + mul(left(top - root), bow), root.lerp(top, 0.66) + mul(left(top - root), bow), top);
        let u = along(&axis, 1.0).1;
        grow(out, &q, top, u.y.atan2(u.x), l * s, 0.0, dice);
        let mut stem = axis.clone();
        if matches!(q.part, Kind::Flower | Kind::Rose | Kind::Cotton) {
            stem.push(top + mul(u, l * s * 0.4));
        }
        out.push(ribbon(stem, s * 0.02, s * 0.016));
        for (t, f, k) in [(0.42, 1.0, 1.0), (0.22, -1.0, 1.1), (0.66, -1.0, 0.75)].into_iter().take(if leaf.2 < 0.25 { 2 } else { 3 }) {
            let (c, u) = along(&axis, t);
            let a = u.y.atan2(u.x) + f * 0.7;
            grow(out, &part(leaf.0, leaf.2, 0), c + mul(left(u), f * (s * 0.01 + GAP)), a, leaf.1 * s * k, -f * 0.5, dice);
        }
    };
    let f = |w, c| part(Kind::Flower, w, c);
    let (a, b) = (p(0.0, 0.0), p(s * 0.03, s * 0.6));
    let plain = (Kind::Leaf, 0.27, 0.36);
    let lobed = (Kind::LobedLeaf, 0.3, 0.5);
    match n {
        0 => one(&mut out, f(0.32, 13), 0.42, a, b, plain, dice),
        1 => one(&mut out, f(0.32, 18), 0.48, a, b, (Kind::HeartLeaf, 0.3, 0.7), dice),
        2 => one(&mut out, f(1.0, 5), 0.42, a, b, lobed, dice),
        3 => one(&mut out, part(Kind::Tulip, 0.36, 0), 0.33, a, b, (Kind::Leaf, 0.46, 0.2), dice),
        4 => one(&mut out, part(Kind::Rose, 1.0, 0), 0.4, a, b, (Kind::Leaf, 0.25, 0.52), dice),
        5 => {
            let axis = curve(a, 1.45, s * 0.95, 0.75);
            for i in 0..6 {
                let (c, _) = along(&axis, 0.42 + 0.115 * i as f64);
                let f = if i % 2 == 0 { -1.0 } else { 1.0 };
                let st = curve(c, -PI / 2.0 + f * 1.1, s * 0.05, -f * 1.0);
                grow(&mut out, &part(Kind::Bell, 0.45, 0), st[N], -PI / 2.0 + f * 0.25, (s * (0.155 - 0.012 * i as f64)).max(6.0), 0.0, dice);
                out.push(line(st));
            }
            out.push(ribbon(axis, s * 0.018, s * 0.01));
            for (x, l) in [(1.2, 0.5), (2.0, 0.46)] {
                out.push(blade(Look::Leaf, a, x, l * s, 0.16, (x - 1.5) * 0.7));
            }
        }
        6 => one(&mut out, f(0.26, 17), 0.42, a, b, (Kind::Leaf, 0.24, 0.2), dice),
        7 => one(&mut out, f(0.78, 5), 0.36, a, b, (Kind::PalmLeaf, 0.27, 0.9), dice),
        8 => one(&mut out, f(0.6, 8), 0.42, a, b, (Kind::Frond, 0.3, 0.3), dice),
        9 => {
            one(&mut out, part(Kind::Pod, 0.36, 0), 0.27, a, b, lobed, dice);
            one(&mut out, part(Kind::Pod, 0.36, 0), 0.2, p(s * 0.03, 0.0), p(s * 0.26, s * 0.46), (Kind::Leaf, 0.12, 0.2), dice);
        }
        10 => {
            let c = p(0.0, s * 0.72);
            for (r, m, l) in [(0.0, 8, 0.1), (0.07, 10, 0.1), (0.13, 13, 0.1)] {
                for i in 0..m {
                    let a = (i as f64 + r * 8.0) / m as f64 * TAU;
                    out.push(blade(Look::Grain, at_polar(c, a, r * s), a, (l * s).max(5.0), 0.55, 0.0));
                }
            }
            out.push(ribbon(bezier(a, p(-s * 0.03, s * 0.2), p(-s * 0.03, s * 0.4), c), s * 0.02, s * 0.016));
            for (t, f) in [(0.2, 1.0), (0.32, -1.0)] {
                out.push(blade(Look::Leaf, p(-0.02 * s + f * s * 0.012, t * s), PI / 2.0 - f * 0.8, s * 0.27, 0.42, f * 0.4));
            }
        }
        11 => one(&mut out, f(0.72, 8), 0.44, a, b, lobed, dice),
        12 => {
            one(&mut out, part(Kind::Cotton, 0.8, 0), 0.32, a, b, (Kind::Leaf, 0.22, 0.4), dice);
            one(&mut out, part(Kind::Cotton, 0.8, 0), 0.26, p(s * 0.02, s * 0.1), p(s * 0.3, s * 0.42), (Kind::Leaf, 0.12, 0.3), dice);
        }
        13 => {
            one(&mut out, part(Kind::Tulip, 0.36, 0), 0.28, a, p(s * 0.1, s * 0.66), (Kind::Leaf, 0.42, 0.2), dice);
            one(&mut out, part(Kind::Tulip, 0.36, 0), 0.25, p(-s * 0.03, 0.0), p(-s * 0.18, s * 0.5), (Kind::Leaf, 0.3, 0.2), dice);
        }
        14 => {
            one(&mut out, f(0.34, 12), 0.36, a, p(s * 0.12, s * 0.66), plain, dice);
            one(&mut out, f(0.34, 12), 0.31, p(-s * 0.03, 0.0), p(-s * 0.2, s * 0.44), plain, dice);
        }
        15 => {
            one(&mut out, part(Kind::Rose, 1.0, 0), 0.34, a, p(s * 0.04, s * 0.62), (Kind::Leaf, 0.22, 0.52), dice);
            one(&mut out, part(Kind::Tulip, 0.3, 0), 0.17, p(s * 0.01, s * 0.22), p(s * 0.27, s * 0.56), (Kind::Leaf, 0.12, 0.5), dice);
            one(&mut out, part(Kind::Tulip, 0.3, 0), 0.15, p(-s * 0.01, s * 0.3), p(-s * 0.23, s * 0.55), (Kind::Leaf, 0.12, 0.5), dice);
        }
        16 => one(&mut out, f(0.42, 10), 0.4, a, b, lobed, dice),
        _ => {
            one(&mut out, f(0.8, 5), 0.32, a, p(s * 0.1, s * 0.62), (Kind::RoundLeaf, 0.2, 0.6), dice);
            one(&mut out, f(0.8, 5), 0.28, p(-s * 0.02, 0.0), p(-s * 0.2, s * 0.46), (Kind::RoundLeaf, 0.18, 0.6), dice);
        }
    }
    // Flowers in front of every leaf
    out.sort_by_key(|o| matches!(o.look, Look::Leaf | Look::Lobed(_) | Look::Stem | Look::Thread) as u8);
    out
}
