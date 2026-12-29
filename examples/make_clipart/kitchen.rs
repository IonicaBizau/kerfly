//! Motifs for cutting boards and the kitchen. Like in `figures`, parts are listed front first.
use super::draw::*;
use super::figures::*;
use kerfly::geom::*;
use std::f64::consts::{PI, TAU};

/// Turn around 0,0 and move.
fn placed(mut v: Vec<Obj>, k: f64, angle: f64, to: P) -> Vec<Obj> {
    let (c, s) = (angle.cos() * k, angle.sin() * k);
    for q in v.iter_mut().flat_map(|o| o.out.iter_mut().chain(&mut o.spine)) {
        *q = p(q.x * c - q.y * s, q.x * s + q.y * c) + to;
    }
    v
}
/// A smooth closed shape from points in parts of the size.
fn blob(look: Look, s: f64, v: &[(f64, f64)]) -> Obj {
    obj(look, smooth(&v.iter().map(|q| p(q.0 * s, q.1 * s)).collect::<Vec<_>>(), true))
}
fn poly(look: Look, s: f64, v: &[(f64, f64)]) -> Obj {
    obj(look, v.iter().map(|q| p(q.0 * s, q.1 * s)).collect())
}
fn wire(s: f64, v: &[(f64, f64)]) -> Obj {
    thread(smooth(&v.iter().map(|q| p(q.0 * s, q.1 * s)).collect::<Vec<_>>(), false))
}
/// Standing on y, symmetrical around x: pairs of height and half width.
fn vase(look: Look, s: f64, (x, y): (f64, f64), v: &[(f64, f64)]) -> Obj {
    turned(look, p(x * s, y * s), &v.iter().map(|q| (q.0 * s, q.1 * s)).collect::<Vec<_>>())
}
fn dot(s: f64, x: f64, y: f64, r: f64) -> Obj {
    circle(Look::Plain, p(x * s, y * s), (r * s).max(0.75))
}
fn slab(look: Look, s: f64, x: f64, y: f64, w: f64, h: f64) -> Obj {
    poly(look, s, &[(x, y), (x + w, y), (x + w, y + h), (x, y + h)])
}
fn steam(s: f64, x: f64, y: f64, h: f64) -> Vec<Obj> {
    [-0.09, 0.0, 0.09].iter().enumerate().map(|(i, d)| {
        let h = h * if i == 1 { 1.0 } else { 0.75 };
        thread((0..=24).map(|k| k as f64 / 24.0).map(|t| p((x + d + 0.018 * (t * TAU).sin()) * s, (y + h * t) * s)).collect())
    }).collect()
}
fn leaf(s: f64, x: f64, y: f64, a: f64, l: f64, w: f64) -> Obj {
    blade(Look::Leaf, p(x * s, y * s), a, l * s, w, 0.25)
}

// ---------------------------------------------------------------- tools: upright, 1 high, the working end up

fn handle(s: f64, y0: f64, y1: f64, w: f64) -> Vec<Obj> {
    let h = y1 - y0;
    vec![dot(s, 0.0, y0 + h * 0.1, w * 0.32), vase(Look::Shaded, s, (0.0, y0), &[(0.0, w * 0.5), (h * 0.12, w), (h * 0.5, w * 0.72), (h * 0.9, w * 0.8), (h, w * 0.6)])]
}

pub const TOOLS: &[&str] = &["Whisk", "Wooden spoon", "Slotted turner", "Ladle", "Fork", "Chef's knife", "Cleaver", "Rolling pin", "Spoon", "Pizza cutter", "Honey dipper", "Spatula", "Bread knife", "Potato masher", "Basting brush", "Grater"];

pub fn tool(n: u32, s: f64) -> Vec<Obj> {
    let mut v = vec![];
    match n {
        0 => {
            v.extend(handle(s, -0.5, -0.08, 0.04));
            v.push(vase(Look::Plain, s, (0.0, -0.09), &[(0.0, 0.03), (0.03, 0.034), (0.06, 0.03)]));
            for w in [0.035, 0.085, 0.135, 0.185] {
                v.push(vase(Look::Plain, s, (0.0, -0.04), &[(0.0, 0.012 + w * 0.05), (0.14, w * 0.5), (0.34, w), (0.48, w * 0.8), (0.54, 0.0)]));
            }
        }
        1 => {
            v.push(vase(Look::Round, s, (0.0, 0.2), &[(0.0, 0.02), (0.06, 0.075), (0.17, 0.1), (0.26, 0.07), (0.3, 0.0)]));
            v.push(vase(Look::Shaded, s, (0.0, -0.5), &[(0.0, 0.02), (0.03, 0.03), (0.3, 0.022), (0.72, 0.02)]));
        }
        2 => {
            for x in [-0.06, -0.02, 0.02, 0.06] {
                v.push(vase(Look::Plain, s, (x, 0.24), &[(0.0, 0.0), (0.012, 0.009), (0.17, 0.009), (0.182, 0.0)]));
            }
            v.push(poly(Look::Plain, s, &[(-0.03, 0.14), (0.03, 0.14), (0.085, 0.19), (0.1, 0.48), (0.08, 0.5), (-0.08, 0.5), (-0.1, 0.48), (-0.085, 0.19)]));
            v.extend(handle(s, -0.5, -0.08, 0.035));
            v.push(slab(Look::Plain, s, -0.014, -0.09, 0.028, 0.24));
        }
        3 => {
            v.push(vase(Look::Round, s, (0.0, -0.5), &[(0.0, 0.03), (0.02, 0.09), (0.1, 0.15), (0.17, 0.165)]));
            v.push(oval(Look::Plain, p(0.0, -0.33 * s), 0.0, 0.33 * s, 0.075 * s));
            let hook = bezier(p(0.15 * s, -0.33 * s), p(0.13 * s, 0.1 * s), p(0.14 * s, 0.35 * s), p(0.13 * s, 0.4 * s));
            let end = bezier(p(0.13 * s, 0.4 * s), p(0.12 * s, 0.52 * s), p(0.03 * s, 0.52 * s), p(0.03 * s, 0.42 * s));
            v.push(ribbon(hook.into_iter().chain(end.into_iter().skip(1)).collect(), s * 0.03, s * 0.026));
        }
        4 => {
            v.push(poly(Look::Plain, s, &[
                (-0.018, -0.05), (0.018, -0.05), (0.025, 0.1), (0.075, 0.18), (0.085, 0.26), (0.085, 0.49), (0.06, 0.49), (0.053, 0.29), (0.037, 0.29), (0.035, 0.49), (0.013, 0.49), (0.01, 0.29), (-0.01, 0.29),
                (-0.013, 0.49), (-0.035, 0.49), (-0.037, 0.29), (-0.053, 0.29), (-0.06, 0.49), (-0.085, 0.49), (-0.085, 0.26), (-0.075, 0.18), (-0.025, 0.1),
            ]));
            v.push(vase(Look::Shaded, s, (0.0, -0.5), &[(0.0, 0.02), (0.02, 0.036), (0.14, 0.03), (0.3, 0.018), (0.46, 0.018)]));
        }
        5 | 12 => {
            for y in [-0.42, -0.32, -0.22] {
                v.push(dot(s, -0.005, y, 0.011));
            }
            v.push(blob(Look::Dark, s, &[(-0.045, -0.13), (-0.045, -0.3), (-0.05, -0.44), (-0.02, -0.49), (0.03, -0.49), (0.04, -0.42), (0.032, -0.3), (0.045, -0.13)]));
            v.push(slab(Look::Plain, s, -0.05, -0.13, 0.105, 0.035));
            if n == 5 {
                v.push(wire(s, &[(0.012, -0.06), (0.022, 0.1), (0.005, 0.28), (-0.02, 0.4)]));
                v.push(obj(Look::Plain, {
                    let mut e = bezier(p(0.085 * s, -0.09 * s), p(0.085 * s, 0.2 * s), p(0.04 * s, 0.36 * s), p(-0.045 * s, 0.5 * s));
                    e.push(p(-0.045 * s, -0.09 * s));
                    e
                }));
            } else {
                let mut e: Vec<(f64, f64)> = vec![(-0.04, -0.09), (-0.04, 0.44), (0.0, 0.5)];
                for i in 0..11 {
                    let y = 0.45 - 0.047 * i as f64;
                    e.extend([(0.035, y), (0.05, y - 0.024)]);
                }
                e.push((0.04, -0.09));
                v.push(poly(Look::Plain, s, &e));
            }
        }
        6 => {
            for y in [-0.42, -0.32, -0.22] {
                v.push(dot(s, 0.0, y, 0.012));
            }
            v.push(vase(Look::Dark, s, (0.0, -0.5), &[(0.0, 0.035), (0.02, 0.048), (0.2, 0.034), (0.38, 0.045)]));
            v.push(dot(s, -0.05, 0.42, 0.022));
            v.push(wire(s, &[(0.13, -0.06), (0.135, 0.2), (0.13, 0.46)]));
            v.push(poly(Look::Plain, s, &[(-0.1, -0.12), (0.165, -0.1), (0.19, 0.0), (0.19, 0.4), (0.17, 0.5), (-0.09, 0.5), (-0.1, 0.48)]));
        }
        7 => {
            for f in [1.0, -1.0] {
                v.push(vase(Look::Shaded, s, (0.0, if f > 0.0 { 0.31 } else { -0.5 }), &if f > 0.0 { [(0.0, 0.025), (0.05, 0.03), (0.12, 0.045), (0.17, 0.035), (0.19, 0.0)] } else { [(0.0, 0.0), (0.02, 0.035), (0.07, 0.045), (0.14, 0.03), (0.19, 0.025)] }));
            }
            v.push(vase(Look::Shaded, s, (0.0, -0.31), &[(0.0, 0.085), (0.31, 0.085), (0.62, 0.085)]));
        }
        8 => {
            v.push(vase(Look::Round, s, (0.0, 0.17), &[(0.0, 0.018), (0.08, 0.07), (0.2, 0.085), (0.29, 0.055), (0.33, 0.0)]));
            v.push(vase(Look::Shaded, s, (0.0, -0.5), &[(0.0, 0.02), (0.02, 0.036), (0.14, 0.03), (0.3, 0.017), (0.69, 0.016)]));
        }
        9 => {
            v.push(dot(s, 0.0, 0.29, 0.022));
            v.push(poly(Look::Plain, s, &[(-0.03, 0.02), (0.03, 0.02), (0.04, 0.32), (-0.04, 0.32)]));
            v.push(circle(Look::Plain, p(0.0, 0.29 * s), 0.17 * s));
            v.push(circle(Look::Plain, p(0.0, 0.29 * s), 0.21 * s));
            v.extend(handle(s, -0.5, 0.0, 0.05));
        }
        10 => {
            for i in 0..6 {
                let w = [0.06, 0.09, 0.105, 0.105, 0.09, 0.06][i];
                v.push(vase(Look::Shaded, s, (0.0, 0.18 + i as f64 * 0.053), &[(0.0, w * 0.75), (0.02, w), (0.04, w * 0.75)]));
            }
            v.push(slab(Look::Plain, s, -0.02, 0.15, 0.04, 0.34));
            v.push(vase(Look::Shaded, s, (0.0, -0.5), &[(0.0, 0.0), (0.02, 0.032), (0.06, 0.035), (0.12, 0.02), (0.66, 0.018)]));
        }
        11 => {
            v.push(wire(s, &[(0.0, 0.2), (0.0, 0.34), (0.0, 0.44)]));
            v.push(blob(Look::Plain, s, &[(-0.07, 0.14), (-0.075, 0.3), (-0.075, 0.46), (-0.04, 0.495), (0.05, 0.47), (0.08, 0.4), (0.078, 0.25), (0.07, 0.14), (0.0, 0.12)]));
            v.extend(handle(s, -0.5, 0.13, 0.035));
        }
        13 => {
            v.extend(handle(s, -0.5, -0.1, 0.045));
            v.push(slab(Look::Dark, s, -0.16, 0.42, 0.32, 0.05));
            for f in [1.0, -1.0] {
                v.push(ribbon(bezier(p(0.0, -0.1 * s), p(f * 0.02 * s, 0.12 * s), p(f * 0.12 * s, 0.1 * s), p(f * 0.12 * s, 0.42 * s)), s * 0.024, s * 0.024));
            }
        }
        14 => {
            for i in 0..7 {
                let x = (i as f64 - 3.0) * 0.027;
                v.push(wire(s, &[(x, 0.25), (x * 1.15, 0.36), (x * 1.1, 0.47)]));
            }
            v.push(blob(Look::Plain, s, &[(-0.09, 0.2), (-0.11, 0.35), (-0.105, 0.49), (-0.05, 0.47), (0.0, 0.5), (0.05, 0.47), (0.105, 0.49), (0.11, 0.35), (0.09, 0.2)]));
            v.insert(0, slab(Look::Dark, s, -0.1, 0.12, 0.2, 0.09));
            v.extend(handle(s, -0.5, 0.12, 0.04));
        }
        _ => {
            for r in 0..6 {
                for c in 0..4 {
                    let (x, y) = (-0.1 + 0.066 * c as f64 + if r % 2 == 0 { 0.0 } else { 0.012 }, -0.36 + 0.095 * r as f64);
                    v.push(blade(Look::Plain, p((x - 0.012) * s, y * s), 0.5, (0.036 * s).max(2.4), 0.6, 0.0));
                }
            }
            v.push(poly(Look::Plain, s, &[(-0.19, -0.45), (0.19, -0.45), (0.14, 0.25), (-0.14, 0.25)]));
            v.push(poly(Look::Dark, s, &[(-0.2, -0.5), (0.2, -0.5), (0.2, -0.455), (-0.2, -0.455)]));
            v.push(ribbon(bezier(p(-0.09 * s, 0.25 * s), p(-0.1 * s, 0.52 * s), p(0.1 * s, 0.52 * s), p(0.09 * s, 0.25 * s)), s * 0.04, s * 0.04));
        }
    }
    v
}

pub const SETS: &[&str] = &[
    "Crossed spoon and fork", "Crossed knives", "Crossed whisk and spoon", "Crossed rolling pin and whisk", "Crossed cleaver and knife", "Fork, knife and spoon", "Kitchen tools in a row", "Place setting", "Tools in a jar",
    "Chef's hat with crossed knives", "Crossed fork and turner", "Baking tools",
];

pub fn set(n: u32, s: f64) -> Vec<Obj> {
    let cross = |a: u32, b: u32| {
        let mut v = placed(tool(a, s), 1.0, 0.7, p(0.0, 0.0));
        v.extend(placed(tool(b, s), 1.0, -0.7, p(0.0, 0.0)));
        v
    };
    let row = |v: &[(u32, f64)]| {
        let n = v.len() as f64;
        v.iter().enumerate().flat_map(|(i, (t, w))| placed(tool(*t, s), 1.0, 0.0, p((i as f64 - (n - 1.0) / 2.0) * w * s, 0.0))).collect::<Vec<_>>()
    };
    match n {
        0 => cross(1, 4),
        1 => cross(5, 5),
        2 => cross(0, 1),
        3 => cross(7, 0),
        4 => cross(6, 5),
        5 => row(&[(4, 0.3), (5, 0.3), (8, 0.3)]),
        6 => row(&[(1, 0.3), (2, 0.3), (0, 0.3), (3, 0.3), (11, 0.3)]),
        7 => {
            let r = 0.36;
            let mut v = vec![circle(Look::Plain, p(0.0, 0.0), r * 0.68 * s), circle(Look::Plain, p(0.0, 0.0), r * s)];
            for (t, x) in [(4, -0.5), (5, 0.5), (8, 0.68)] {
                v.extend(placed(tool(t, s), 0.82, 0.0, p(x * s, 0.0)));
            }
            v
        }
        8 => {
            let mut v = vec![vase(Look::Plain, s, (0.0, -0.16), &[(0.0, 0.215), (0.02, 0.23), (0.045, 0.215)]), vase(Look::Round, s, (0.0, -0.6), &[(0.0, 0.17), (0.03, 0.2), (0.24, 0.215), (0.45, 0.19)])];
            for (t, a, x) in [(0, 0.02, 0.0), (1, 0.32, -0.1), (2, -0.3, 0.1), (11, 0.6, -0.17), (3, -0.58, 0.16)] {
                v.extend(placed(tool(t, s), 0.85, a, p((x - a * 0.38) * s, (0.12 - a.abs() * 0.1) * s)));
            }
            v
        }
        9 => {
            let mut v = placed(cookware(4, s), 0.55, 0.0, p(0.0, 0.52 * s));
            v.extend(placed(cross(5, 4), 0.95, 0.0, p(0.0, -0.12 * s)));
            v
        }
        10 => cross(4, 2),
        _ => {
            let mut v = placed(cookware(12, s), 0.6, 0.0, p(0.0, -0.18 * s));
            v.extend(placed(tool(7, s), 0.95, 1.0, p(0.0, 0.1 * s)));
            v.extend(placed(tool(0, s), 0.95, -0.85, p(0.05 * s, 0.1 * s)));
            v
        }
    }
}

// ---------------------------------------------------------------- pots and pans

pub const COOKWARE: &[&str] =
    &["Cooking pot", "Frying pan", "Teapot", "Mug", "Chef's hat", "Apron", "Oven mitt", "Mortar and pestle", "Pepper mill", "Kettle", "Moka pot", "Cutting board", "Mixing bowl", "Mason jar", "Oil bottle", "Salt and pepper"];

pub fn cookware(n: u32, s: f64) -> Vec<Obj> {
    let mut v = vec![];
    match n {
        0 => {
            v.push(vase(Look::Plain, s, (0.0, 0.17), &[(0.0, 0.03), (0.02, 0.05), (0.05, 0.05), (0.065, 0.0)]));
            v.push(vase(Look::Plain, s, (0.0, 0.06), &[(0.0, 0.36), (0.04, 0.34), (0.09, 0.2), (0.115, 0.0)]));
            for f in [1.0, -1.0] {
                v.push(ribbon([(0.35, -0.05), (0.46, -0.05), (0.47, -0.16), (0.35, -0.16)].map(|q| p(f * q.0 * s, q.1 * s)).to_vec(), s * 0.035, s * 0.035));
            }
            v.push(vase(Look::Round, s, (0.0, -0.4), &[(0.0, 0.28), (0.03, 0.335), (0.2, 0.345), (0.45, 0.345)]));
            v.extend(steam(s, 0.0, 0.28, 0.2));
        }
        1 => {
            v.push(circle(Look::Round, p(-0.12 * s, 0.02 * s), 0.075 * s));
            v.push(blob(Look::Plain, s, &[(-0.29, 0.02), (-0.22, 0.17), (-0.08, 0.15), (0.03, 0.14), (0.06, 0.0), (-0.01, -0.09), (-0.09, -0.16), (-0.22, -0.13)]));
            v.push(circle(Look::Plain, p(-0.12 * s, 0.0), 0.29 * s));
            v.push(circle(Look::Plain, p(-0.12 * s, 0.0), 0.35 * s));
            v.push(dot(s, 0.66, 0.0, 0.018));
            v.push(ribbon(vec![p(0.22 * s, 0.0), p(0.45 * s, 0.0), p(0.71 * s, 0.0)], s * 0.065, s * 0.09));
        }
        2 | 9 => {
            let kettle = n == 9;
            v.push(vase(Look::Plain, s, (0.0, 0.25), &[(0.0, 0.02), (0.02, 0.04), (0.05, 0.035), (0.07, 0.0)]));
            v.push(vase(Look::Plain, s, (0.0, 0.17), &[(0.0, 0.17), (0.03, 0.15), (0.07, 0.07), (0.085, 0.0)]));
            v.push(vase(Look::Round, s, (0.0, -0.3), &if kettle { [(0.0, 0.3), (0.04, 0.32), (0.2, 0.28), (0.38, 0.2), (0.47, 0.17)] } else { [(0.0, 0.15), (0.06, 0.24), (0.22, 0.29), (0.38, 0.24), (0.47, 0.17)] }));
            let q = |x: f64, y: f64| p(x * s, y * s);
            v.push(ribbon(bezier(q(-0.2, -0.13), q(-0.38, -0.08), q(-0.33, 0.1), q(-0.47, 0.17)), s * 0.12, s * 0.055));
            if kettle {
                v.push(ribbon(bezier(q(-0.19, 0.1), q(-0.2, 0.55), q(0.2, 0.55), q(0.19, 0.1)), s * 0.042, s * 0.042));
            } else {
                v.push(ribbon(bezier(q(0.2, 0.09), q(0.52, 0.16), q(0.46, -0.18), q(0.22, -0.17)), s * 0.042, s * 0.042));
            }
        }
        3 => {
            v.push(vase(Look::Round, s, (-0.05, -0.35), &[(0.0, 0.2), (0.03, 0.23), (0.25, 0.23), (0.47, 0.23)]));
            v.push(oval(Look::Plain, p(-0.05 * s, 0.12 * s), 0.0, 0.46 * s, 0.1 * s));
            v.push(ribbon(bezier(p(0.17 * s, 0.03 * s), p(0.42 * s, 0.06 * s), p(0.4 * s, -0.28 * s), p(0.16 * s, -0.23 * s)), s * 0.045, s * 0.045));
            v.extend(steam(s, -0.05, 0.2, 0.22));
        }
        4 => {
            for x in [-0.12, 0.0, 0.12] {
                v.push(wire(s, &[(x, -0.17), (x * 1.15, -0.04), (x * 1.1, 0.06)]));
            }
            v.push(slab(Look::Upright, s, -0.24, -0.36, 0.48, 0.13));
            v.push(blob(Look::Round, s, &[(-0.22, -0.23), (-0.24, -0.05), (-0.37, 0.02), (-0.4, 0.17), (-0.28, 0.28), (-0.17, 0.25), (-0.08, 0.36), (0.08, 0.36), (0.17, 0.25), (0.28, 0.28), (0.4, 0.17), (0.37, 0.02), (0.24, -0.05), (0.22, -0.23)]));
        }
        5 => {
            v.push(heart(s, 0.0, 0.17, 0.12));
            v.push(poly(Look::Plain, s, &[(-0.15, -0.28), (0.15, -0.28), (0.15, -0.08), (-0.15, -0.08)]));
            v.push(poly(Look::Dark, s, &[(-0.26, -0.03), (0.26, -0.03), (0.26, 0.015), (-0.26, 0.015)]));
            v.push(blob(Look::Plain, s, &[(-0.14, 0.33), (0.14, 0.33), (0.16, 0.15), (0.27, 0.02), (0.31, -0.2), (0.28, -0.44), (0.0, -0.47), (-0.28, -0.44), (-0.31, -0.2), (-0.27, 0.02), (-0.16, 0.15)]));
            v.push(ribbon(bezier(p(-0.12 * s, 0.32 * s), p(-0.12 * s, 0.56 * s), p(0.12 * s, 0.56 * s), p(0.12 * s, 0.32 * s)), s * 0.026, s * 0.026));
            for f in [1.0, -1.0] {
                v.push(ribbon(bezier(p(f * 0.26 * s, 0.0), p(f * 0.36 * s, 0.05 * s), p(f * 0.4 * s, -0.1 * s), p(f * 0.47 * s, -0.12 * s)), s * 0.026, s * 0.02));
            }
        }
        6 => {
            v.push(heart(s, 0.0, 0.08, 0.17));
            v.push(poly(Look::Upright, s, &[(-0.2, -0.46), (0.17, -0.46), (0.17, -0.31), (-0.2, -0.31)]));
            v.push(blob(Look::Plain, s, &[(-0.19, -0.31), (-0.23, 0.0), (-0.24, 0.25), (-0.14, 0.43), (0.02, 0.47), (0.15, 0.37), (0.19, 0.16), (0.24, 0.13), (0.34, 0.21), (0.41, 0.14), (0.36, 0.0), (0.24, -0.14), (0.16, -0.31)]));
        }
        7 => {
            v.push(vase(Look::Plain, s, (0.0, 0.04), &[(0.0, 0.34), (0.03, 0.36), (0.065, 0.34)]));
            v.push(vase(Look::Round, s, (0.0, -0.42), &[(0.0, 0.2), (0.04, 0.21), (0.09, 0.13), (0.14, 0.15), (0.3, 0.3), (0.47, 0.335)]));
            v.extend(placed(vec![vase(Look::Shaded, s, (0.0, 0.0), &[(0.0, 0.05), (0.3, 0.032), (0.42, 0.045), (0.47, 0.035), (0.49, 0.0)])], 1.0, -0.55, p(0.02 * s, 0.05 * s)));
            v.push(leaf(s, -0.2, 0.1, 2.0, 0.24, 0.45));
            v.push(leaf(s, -0.1, 0.1, 1.5, 0.24, 0.45));
        }
        8 | 15 => {
            let mill = |x: f64, k: f64, s0: f64| {
                let s = s * k;
                let v = vec![
                    vase(Look::Plain, s, (0.0, 0.42), &[(0.0, 0.015), (0.03, 0.04), (0.06, 0.035), (0.08, 0.0)]),
                    vase(Look::Round, s, (0.0, 0.2), &[(0.0, 0.09), (0.05, 0.13), (0.14, 0.13), (0.22, 0.04)]),
                    vase(Look::Plain, s, (0.0, 0.16), &[(0.0, 0.08), (0.02, 0.1), (0.04, 0.08)]),
                    vase(Look::Shaded, s, (0.0, -0.44), &[(0.0, 0.16), (0.08, 0.15), (0.25, 0.085), (0.42, 0.11), (0.52, 0.12), (0.6, 0.08)]),
                    vase(Look::Plain, s, (0.0, -0.5), &[(0.0, 0.17), (0.03, 0.18), (0.06, 0.17)]),
                ];
                placed(v, 1.0, 0.0, p(x * s0, (k - 1.0) * 0.5 * s0))
            };
            if n == 8 {
                v.extend(mill(0.0, 1.0, s));
            } else {
                v.extend(mill(-0.2, 1.0, s));
                v.extend(mill(0.2, 0.75, s));
            }
        }
        10 => {
            let q = |x: f64, y: f64| p(x * s, y * s);
            v.push(vase(Look::Plain, s, (0.0, 0.4), &[(0.0, 0.02), (0.03, 0.035), (0.07, 0.0)]));
            v.push(poly(Look::Plain, s, &[(-0.19, 0.33), (0.17, 0.33), (0.04, 0.4), (-0.04, 0.4)]));
            v.push(poly(Look::Shaded3, s, &[(-0.13, 0.02), (0.13, 0.02), (0.17, 0.32), (-0.25, 0.32), (-0.17, 0.22)]));
            v.push(slab(Look::Dark, s, -0.15, -0.04, 0.3, 0.05));
            v.push(poly(Look::Plain, s, &[(-0.23, -0.48), (0.23, -0.48), (0.14, -0.045), (-0.14, -0.045)]));
            v.push(ribbon(vec![q(0.15, 0.28), q(0.32, 0.29), q(0.35, 0.22), q(0.31, 0.02)], s * 0.045, s * 0.05));
            for x in [-0.085, 0.085] {
                v.insert(0, wire(s, &[(x * 0.8, -0.09), (x * 1.3, -0.44)]));
            }
        }
        11 => {
            v.push(dot(s, 0.0, 0.4, 0.03));
            for (y, w) in [(-0.3, 0.17), (-0.12, 0.19), (0.05, 0.16)] {
                v.push(wire(s, &[(-w, y), (-w * 0.3, y + 0.015), (w * 0.4, y - 0.012), (w, y + 0.008)]));
            }
            v.push(blob(Look::Plain, s, &[(-0.27, -0.44), (-0.28, -0.1), (-0.27, 0.16), (-0.15, 0.24), (-0.075, 0.3), (-0.075, 0.44), (0.0, 0.5), (0.075, 0.44), (0.075, 0.3), (0.15, 0.24), (0.27, 0.16), (0.28, -0.1), (0.27, -0.44), (0.0, -0.47)]));
        }
        12 => {
            v.push(vase(Look::Plain, s, (0.0, 0.2), &[(0.0, 0.45), (0.03, 0.47), (0.06, 0.45)]));
            v.push(vase(Look::Round, s, (0.0, -0.25), &[(0.0, 0.15), (0.04, 0.17), (0.2, 0.36), (0.45, 0.44)]));
        }
        13 => {
            v.push(vase(Look::Upright, s, (0.0, 0.33), &[(0.0, 0.2), (0.02, 0.215), (0.12, 0.215), (0.14, 0.2)]));
            v.push(heart(s, 0.0, -0.08, 0.17));
            v.push(vase(Look::Round, s, (0.0, -0.5), &[(0.0, 0.22), (0.03, 0.27), (0.35, 0.275), (0.68, 0.27), (0.78, 0.2), (0.83, 0.19)]));
        }
        _ => {
            v.push(vase(Look::Dark, s, (0.0, 0.42), &[(0.0, 0.035), (0.03, 0.045), (0.08, 0.035)]));
            v.push(leaf(s, 0.0, -0.33, 1.9, 0.2, 0.36));
            v.push(leaf(s, 0.0, -0.33, 1.1, 0.2, 0.36));
            v.push(vase(Look::Plain, s, (0.0, -0.36), &[(0.0, 0.13), (0.01, 0.135), (0.25, 0.135), (0.26, 0.13)]));
            v.push(vase(Look::Round, s, (0.0, -0.5), &[(0.0, 0.14), (0.03, 0.165), (0.45, 0.165), (0.62, 0.1), (0.72, 0.045), (0.92, 0.04)]));
        }
    }
    v
}

fn heart(s: f64, x: f64, y: f64, w: f64) -> Obj {
    let k = w * s / 32.0;
    obj(Look::Plain, (0..60).map(|i| i as f64 / 60.0 * TAU).map(|t| p(x * s + 16.0 * t.sin().powi(3) * k, y * s + (13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos() + 2.5) * k)).collect())
}

// ---------------------------------------------------------------- drinks

pub const DRINKS: &[&str] = &["Wine bottle", "Wine glass", "Wine bottle and glass", "Beer mug", "Barrel", "Martini glass", "Champagne glasses", "Coffee cup", "Corkscrew", "Beer bottle", "Coffee beans", "Wine, grapes and glass"];

pub fn drink(n: u32, s: f64, dice: &mut Dice) -> Vec<Obj> {
    let mut v = vec![];
    match n {
        0 => {
            v.push(vase(Look::Dark, s, (0.0, 0.33), &[(0.0, 0.04), (0.02, 0.045), (0.15, 0.04), (0.17, 0.035)]));
            v.push(vase(Look::Plain, s, (0.0, -0.3), &[(0.0, 0.095), (0.01, 0.1), (0.24, 0.1), (0.25, 0.095)]));
            v.push(vase(Look::Round, s, (0.0, -0.5), &[(0.0, 0.11), (0.03, 0.13), (0.5, 0.13), (0.62, 0.08), (0.7, 0.036), (0.84, 0.034)]));
        }
        1 => {
            v.push(vase(Look::Plain, s, (0.0, -0.5), &[(0.0, 0.17), (0.02, 0.16), (0.045, 0.03), (0.05, 0.0)]));
            v.push(vase(Look::Shaded, s, (0.0, -0.02), &[(0.0, 0.02), (0.05, 0.11), (0.13, 0.17), (0.22, 0.188)]));
            v.push(vase(Look::Plain, s, (0.0, -0.05), &[(0.0, 0.015), (0.06, 0.12), (0.18, 0.2), (0.32, 0.2), (0.55, 0.145)]));
            v.push(slab(Look::Plain, s, -0.014, -0.47, 0.028, 0.45));
        }
        2 => {
            v.extend(placed(drink(1, s, dice), 0.72, 0.0, p(0.22 * s, -0.14 * s)));
            v.extend(placed(drink(0, s, dice), 1.0, 0.0, p(-0.12 * s, 0.0)));
        }
        3 => {
            for x in [-0.2, -0.05, 0.1] {
                v.push(vase(Look::Plain, s, (x, -0.36), &[(0.0, 0.03), (0.02, 0.045), (0.36, 0.045), (0.4, 0.03)]));
            }
            v.push(blob(Look::Plain, s, &[(-0.32, 0.12), (-0.38, 0.22), (-0.31, 0.32), (-0.19, 0.34), (-0.09, 0.42), (0.03, 0.36), (0.14, 0.38), (0.24, 0.31), (0.27, 0.2), (0.21, 0.12), (0.12, 0.15), (0.06, 0.05), (-0.01, 0.13), (-0.14, 0.13), (-0.2, 0.06)]));
            v.push(poly(Look::Plain, s, &[(-0.3, -0.46), (0.2, -0.46), (0.2, 0.2), (-0.3, 0.2)]));
            v.push(ribbon([(0.2, 0.08), (0.36, 0.08), (0.41, 0.0), (0.41, -0.2), (0.36, -0.28), (0.2, -0.28)].map(|q| p(q.0 * s, q.1 * s)).to_vec(), s * 0.06, s * 0.06));
        }
        4 => {
            for y in [-0.36, -0.13, 0.08, 0.31] {
                let w = 0.3 - 0.32 * f64::abs(y).powi(2);
                v.push(vase(Look::Dark, s, (0.0, y - 0.0), &[(0.0, w), (0.05, 0.3 - 0.32 * f64::abs(y + 0.05).powi(2))]));
            }
            for x in [-0.5, 0.0, 0.5] {
                v.push(wire(s, &[(x * 0.4, -0.45), (x * 0.52, 0.0), (x * 0.4, 0.45)]));
            }
            v.push(vase(Look::Plain, s, (0.0, -0.46), &[(0.0, 0.22), (0.23, 0.275), (0.46, 0.295), (0.69, 0.275), (0.92, 0.22)]));
        }
        5 => {
            v.push(vase(Look::Plain, s, (0.0, -0.5), &[(0.0, 0.18), (0.02, 0.17), (0.045, 0.03), (0.05, 0.0)]));
            v.push(circle(Look::Round, p(-0.02 * s, 0.24 * s), 0.055 * s));
            v.push(ribbon(vec![p(-0.12 * s, 0.13 * s), p(0.2 * s, 0.47 * s)], (s * 0.014).max(0.95), (s * 0.014).max(0.95)));
            v.push(wire(s, &[(-0.22, 0.27), (0.0, 0.27), (0.22, 0.27)]));
            v.push(poly(Look::Plain, s, &[(0.0, -0.02), (0.33, 0.36), (-0.33, 0.36)]));
            v.push(slab(Look::Plain, s, -0.014, -0.47, 0.028, 0.47));
        }
        6 => {
            let flute = |a: f64, x: f64| {
                let v = vec![
                    vase(Look::Shaded, s, (0.0, -0.02), &[(0.0, 0.02), (0.08, 0.055), (0.25, 0.075), (0.32, 0.076)]),
                    vase(Look::Plain, s, (0.0, -0.05), &[(0.0, 0.012), (0.08, 0.068), (0.28, 0.095), (0.5, 0.085)]),
                    vase(Look::Plain, s, (0.0, -0.5), &[(0.0, 0.12), (0.02, 0.11), (0.04, 0.025), (0.05, 0.0)]),
                    slab(Look::Plain, s, -0.012, -0.47, 0.024, 0.45),
                ];
                placed(v, 1.0, a, p(x * s, 0.0))
            };
            v.extend(flute(-0.24, -0.215));
            v.extend(flute(0.24, 0.215));
            for (x, y, r) in [(0.0, 0.6, 0.02), (-0.07, 0.56, 0.014), (0.075, 0.65, 0.016)] {
                v.push(dot(s, x, y, r));
            }
        }
        7 => {
            v.push(vase(Look::Round, s, (-0.05, -0.22), &[(0.0, 0.1), (0.04, 0.16), (0.18, 0.25), (0.3, 0.27)]));
            v.push(oval(Look::Plain, p(-0.05 * s, 0.08 * s), 0.0, 0.54 * s, 0.12 * s));
            v.push(ribbon(bezier(p(0.19 * s, 0.03 * s), p(0.42 * s, 0.08 * s), p(0.36 * s, -0.17 * s), p(0.12 * s, -0.13 * s)), s * 0.04, s * 0.04));
            v.push(oval(Look::Plain, p(-0.05 * s, -0.24 * s), 0.0, 0.8 * s, 0.15 * s));
            v.extend(steam(s, -0.05, 0.17, 0.22));
        }
        8 => {
            v.push(vase(Look::Shaded, s, (0.0, 0.31), &[(0.0, 0.045), (0.03, 0.055), (0.1, 0.055), (0.13, 0.045)]));
            v.last_mut().unwrap().out.iter_mut().for_each(|q| q.x *= 4.4);
            v.push(ribbon((0..=70).map(|i| i as f64 / 70.0).map(|t| p(0.055 * s * (t * TAU * 3.5).sin() * (1.0 - t * 0.3), (0.05 - 0.55 * t) * s)).collect(), s * 0.026, s * 0.016));
            v.push(ribbon(vec![p(0.0, 0.32 * s), p(0.0, 0.05 * s)], s * 0.03, s * 0.026));
        }
        9 => {
            v.push(vase(Look::Upright, s, (0.0, 0.45), &[(0.0, 0.05), (0.05, 0.045)]));
            v.push(oval(Look::Plain, p(0.0, -0.18 * s), PI / 2.0, 0.26 * s, 0.17 * s));
            v.push(vase(Look::Round, s, (0.0, -0.5), &[(0.0, 0.1), (0.03, 0.12), (0.48, 0.12), (0.65, 0.07), (0.8, 0.042), (0.95, 0.038)]));
        }
        10 => {
            for (x, y, a) in [(0.0, 0.18, 0.5), (-0.22, -0.02, 2.2), (0.2, -0.08, 1.2), (-0.02, -0.26, 2.9)] {
                let c = p(x * s, y * s);
                v.push(line((0..=20).map(|i| i as f64 / 10.0 - 1.0).map(|t| c + mul(dir(a), t * 0.15 * s) + mul(left(dir(a)), 0.03 * s * (t * PI).sin())).collect()));
                v.push(oval(Look::Round, c, a, 0.38 * s, 0.25 * s));
            }
        }
        _ => {
            grow(&mut v, &part(Kind::Cluster, 0.6, 4), p(0.33 * s, -0.16 * s), -PI / 2.0, 0.34 * s, 0.0, dice);
            v.push(leaf(s, 0.33, -0.17, 0.5, 0.2, 0.6));
            v.extend(placed(drink(1, s, dice), 0.75, 0.0, p(0.07 * s, -0.125 * s)));
            v.extend(placed(drink(0, s, dice), 1.0, 0.0, p(-0.22 * s, 0.0)));
        }
    }
    v
}

// ---------------------------------------------------------------- bread, cakes and other food

pub const FOOD: &[&str] = &["Bread loaf", "Baguettes", "Croissant", "Pretzel", "Cupcake", "Layer cake", "Pie", "Doughnut", "Cheese wedge", "Pizza slice", "Boiled egg", "Cookie", "Sliced bread", "Burger", "Ice cream", "Sushi"];

pub fn food(n: u32, s: f64) -> Vec<Obj> {
    let mut v = vec![];
    match n {
        0 => {
            for x in [-0.24, -0.02, 0.2] {
                v.push(blade(Look::Grain, p((x - 0.05) * s, -0.05 * s), 1.25, 0.24 * s, 0.34, 0.2));
            }
            v.push(blob(Look::Round, s, &[(-0.44, -0.2), (-0.48, -0.03), (-0.36, 0.15), (-0.1, 0.23), (0.16, 0.22), (0.4, 0.12), (0.48, -0.04), (0.43, -0.2), (0.0, -0.23)]));
        }
        1 => {
            for (a, y) in [(0.75, 0.0), (2.39, 0.0)] {
                let mut w = vec![];
                for i in 0..5 {
                    w.push(blade(Look::Grain, p((-0.36 + 0.165 * i as f64) * s, -0.03 * s), 0.55, 0.13 * s, 0.4, 0.0));
                }
                w.push(oval(Look::Round, p(0.0, 0.0), 0.0, s, 0.17 * s));
                v.extend(placed(w, 1.0, a, p(0.0, y)));
            }
        }
        2 => {
            // Segments along an arch, the middle in front
            for i in [0i32, 1, -1, 2, -2, 3, -3] {
                let a = PI / 2.0 - i as f64 * 0.42;
                let c = p(0.36 * a.cos() * s, (0.33 * a.sin() - 0.2) * s);
                let k = 1.0 - 0.15 * (i as f64).abs();
                v.push(oval(Look::Round, c, a, 0.38 * k * s, 0.25 * k.powf(1.1) * s));
            }
        }
        3 => {
            for (x, y) in [(-0.38, 0.1), (0.38, 0.1), (-0.21, 0.31), (0.21, 0.31), (-0.36, -0.08), (0.36, -0.08), (0.0, -0.335)] {
                v.push(dot(s, x, y, 0.012));
            }
            // Two arms cross in the middle and end on the rim.
            for f in [1.0, -1.0] {
                v.push(ribbon(bezier(p(f * 0.03 * s, 0.17 * s), p(f * 0.17 * s, 0.02 * s), p(-f * 0.02 * s, -0.12 * s), p(-f * 0.24 * s, -0.3 * s)), s * 0.085, s * 0.08));
            }
            let rim = |k: f64| [(0.0, 0.25), (0.2, 0.36), (0.38, 0.25), (0.43, 0.02), (0.31, -0.22), (0.0, -0.38), (-0.31, -0.22), (-0.43, 0.02), (-0.38, 0.25), (-0.2, 0.36)].map(|q: (f64, f64)| {
                let l = (q.0 * q.0 + q.1 * q.1).sqrt();
                (q.0 * (1.0 - k / l), q.1 * (1.0 - k / l))
            });
            v.push(blob(Look::Plain, s, &rim(0.095)));
            v.push(blob(Look::Plain, s, &rim(0.0)));
        }
        4 => {
            v.push(circle(Look::Round, p(0.0, 0.41 * s), 0.055 * s));
            for (y, w) in [(0.27, 0.13), (0.14, 0.22), (0.0, 0.3)] {
                v.push(oval(Look::Round, p(0.0, y * s), 0.05, w * 2.0 * s, 0.2 * s));
            }
            v.push(poly(Look::Upright, s, &[(-0.19, -0.45), (0.19, -0.45), (0.27, -0.03), (-0.27, -0.03)]));
        }
        5 => {
            for x in [-0.12, 0.0, 0.12] {
                v.push(blade(Look::Plain, p(x * s, 0.4 * s), PI / 2.0, (0.075 * s).max(2.6), 0.55, 0.0));
                v.push(slab(Look::Plain, s, x - 0.013, 0.25, 0.026, 0.14));
            }
            for (y, w, h) in [(0.06, 0.22, 0.19), (-0.16, 0.32, 0.22), (-0.4, 0.42, 0.24)] {
                let mut e = vec![(-w, y + h * 0.62), (-w, y + h), (w, y + h), (w, y + h * 0.62)];
                let m = (w / 0.07) as usize;
                for i in 0..=m * 4 {
                    let t = i as f64 / (m * 4) as f64;
                    e.push((w - 2.0 * w * t, y + h * (0.62 - 0.22 * (t * m as f64 * PI).sin().abs())));
                }
                v.push(poly(Look::Plain, s, &e));
                v.push(slab(Look::Plain, s, -w, y, 2.0 * w, h));
            }
            v.push(vase(Look::Plain, s, (0.0, -0.46), &[(0.0, 0.46), (0.02, 0.48), (0.05, 0.46)]));
        }
        6 => {
            for x in [-0.12, 0.0, 0.12] {
                v.push(blade(Look::Plain, p(x * s, 0.06 * s), PI / 2.0 - x * 1.5, (0.13 * s).max(3.0), 0.4, 0.0));
            }
            for i in 0..9 {
                let t = (i as f64 / 8.0 * 2.0 - 1.0) * 0.42;
                v.push(circle(Look::Plain, p(t * s, -0.04 * s), 0.055 * s));
            }
            v.push(vase(Look::Round, s, (0.0, -0.05), &[(0.0, 0.42), (0.1, 0.38), (0.22, 0.24), (0.28, 0.0)]));
            v.push(poly(Look::Upright, s, &[(-0.32, -0.28), (0.32, -0.28), (0.43, -0.05), (-0.43, -0.05)]));
            v.extend(steam(s, 0.0, 0.29, 0.18));
        }
        7 => {
            for i in 0..16 {
                let (a, r) = (i as f64 * 2.4, 0.22 + 0.075 * ((i * 7) % 5) as f64 / 4.0);
                v.push(blade(Look::Plain, at_polar(p(0.0, 0.0), a, r * s), a * 3.1, (0.05 * s).max(2.2), 0.45, 0.0));
            }
            v.push(circle(Look::Plain, p(0.0, 0.0), 0.13 * s));
            v.push(obj(Look::Plain, (0..90).map(|i| i as f64 / 90.0 * TAU).map(|a| at_polar(p(0.0, 0.0), a, (0.385 + 0.022 * (a * 7.0).sin()) * s)).collect()));
            v.push(circle(Look::Plain, p(0.0, 0.0), 0.46 * s));
        }
        8 => {
            for (x, y, r) in [(-0.2, -0.14, 0.05), (0.05, -0.08, 0.065), (0.27, -0.16, 0.045), (-0.03, -0.21, 0.03), (0.17, -0.02, 0.025)] {
                v.push(circle(Look::Round, p(x * s, y * s), r * s));
            }
            v.push(poly(Look::Plain, s, &[(-0.46, -0.28), (0.42, -0.28), (0.42, 0.06), (-0.46, 0.0)]));
            v.push(poly(Look::Dark, s, &[(-0.46, 0.0), (0.42, 0.06), (0.24, 0.3), (0.1, 0.3)]));
        }
        9 => {
            for (x, y, r) in [(-0.1, 0.13, 0.085), (0.12, 0.07, 0.08), (-0.01, -0.12, 0.07)] {
                v.push(circle(Look::Round, p(x * s, y * s), r * s));
            }
            v.push(leaf(s, 0.0, 0.17, 0.5, 0.15, 0.5));
            v.push(blob(Look::Shaded3, s, &[(-0.36, 0.3), (-0.33, 0.4), (-0.15, 0.45), (0.0, 0.46), (0.15, 0.45), (0.33, 0.4), (0.36, 0.3), (0.15, 0.345), (-0.15, 0.345)]));
            v.push(poly(Look::Plain, s, &[(-0.31, 0.32), (0.31, 0.32), (0.16, 0.0), (0.12, -0.06), (0.09, -0.02), (0.0, -0.45), (-0.09, -0.2), (-0.12, -0.12), (-0.15, -0.02)]));
        }
        10 => {
            v.push(vase(Look::Plain, s, (0.0, -0.06), &[(0.0, 0.19), (0.02, 0.21), (0.045, 0.19)]));
            v.push(vase(Look::Round, s, (0.0, -0.42), &[(0.0, 0.17), (0.03, 0.15), (0.1, 0.05), (0.16, 0.06), (0.27, 0.17), (0.37, 0.19)]));
            v.push(vase(Look::Round, s, (0.0, -0.1), &[(0.0, 0.17), (0.12, 0.185), (0.3, 0.15), (0.42, 0.07), (0.46, 0.0)]));
        }
        11 => {
            for i in 0..11 {
                let (a, r) = (i as f64 * 2.4, 0.36 * ((i as f64 + 0.4) / 11.0).sqrt());
                v.push(circle(Look::Dark, at_polar(p(0.0, 0.0), a, r * s), (0.048 * s).max(1.3)));
            }
            v.push(obj(Look::Round, (0..90).map(|i| i as f64 / 90.0 * TAU).map(|a| at_polar(p(0.0, 0.0), a, (0.45 + 0.012 * (a * 5.0).sin() + 0.008 * (a * 11.0).cos()) * s)).collect()));
        }
        12 => {
            for (x, d) in [(-0.16, 0.0), (0.0, 0.03), (0.16, 0.06)] {
                let e = |k: f64| [(-0.2, -0.28), (-0.21, 0.02), (-0.27, 0.12), (-0.2, 0.25), (0.0, 0.29), (0.2, 0.25), (0.27, 0.12), (0.21, 0.02), (0.2, -0.28), (0.0, -0.3)].map(|q| (x + q.0 * k, d + (q.1 + 0.02) * k));
                v.push(blob(Look::Plain, s, &e(0.86)));
                v.push(blob(Look::Plain, s, &e(1.0)));
            }
        }
        13 => {
            for (x, y) in [(-0.2, 0.22), (-0.05, 0.29), (0.1, 0.23), (0.22, 0.17), (0.02, 0.17), (-0.13, 0.13)] {
                v.push(blade(Look::Plain, p(x * s, y * s), 0.4, (0.05 * s).max(2.2), 0.5, 0.0));
            }
            v.push(vase(Look::Round, s, (0.0, 0.03), &[(0.0, 0.4), (0.03, 0.42), (0.18, 0.36), (0.3, 0.2), (0.34, 0.0)]));
            v.push(poly(Look::Plain, s, &(0..=40).map(|i| i as f64 / 40.0).map(|t| (-0.45 + 0.9 * t, -0.03 + 0.03 * (t * PI * 9.0).sin())).chain([(0.43, 0.04), (-0.43, 0.04)]).collect::<Vec<_>>()));
            v.push(vase(Look::Dark, s, (0.0, -0.17), &[(0.0, 0.39), (0.02, 0.41), (0.1, 0.41), (0.12, 0.39)]));
            v.push(vase(Look::Plain, s, (0.0, -0.36), &[(0.0, 0.33), (0.03, 0.38), (0.15, 0.4), (0.17, 0.39)]));
        }
        14 => {
            v.push(circle(Look::Round, p(0.0, 0.34 * s), 0.15 * s));
            v.push(circle(Look::Round, p(-0.11 * s, 0.14 * s), 0.16 * s));
            v.push(circle(Look::Round, p(0.12 * s, 0.13 * s), 0.16 * s));
            v.push(vase(Look::Plain, s, (0.0, -0.02), &[(0.0, 0.2), (0.02, 0.22), (0.05, 0.22), (0.07, 0.2)]));
            v.push(poly(Look::Cross, s, &[(0.0, -0.5), (0.195, -0.01), (-0.195, -0.01)]));
        }
        _ => {
            for (x, y) in [(-0.24, -0.12), (0.24, -0.12), (0.0, 0.17)] {
                let c = p(x * s, y * s);
                v.push(blob(Look::Dark, s, &[(x - 0.06, y + 0.1), (x + 0.05, y + 0.12), (x + 0.07, y + 0.07), (x - 0.03, y + 0.05)]));
                v.push(oval(Look::Plain, c + p(0.0, 0.08 * s), 0.0, 0.3 * s, 0.15 * s));
                v.push(oval(Look::Plain, c + p(0.0, 0.08 * s), 0.0, 0.4 * s, 0.21 * s));
                v.push(vase(Look::Shaded, s, (x, y - 0.17), &[(0.0, 0.12), (0.03, 0.19), (0.25, 0.2)]));
            }
        }
    }
    v
}

// ---------------------------------------------------------------- vegetables

pub const VEGETABLES: &[&str] = &["Carrot", "Tomato", "Garlic", "Onion", "Chilli pepper", "Aubergine", "Corn", "Peas", "Avocado", "Bell pepper", "Radish", "Artichoke", "Carrots", "Chilli peppers", "Pumpkin and corn", "Asparagus"];

pub fn vegetable(n: u32, s: f64, dice: &mut Dice) -> Vec<Obj> {
    let mut v = vec![];
    let carrot = |s: f64| {
        let mut v = vec![];
        for (y, a, b) in [(-0.02, -0.09, 0.0), (0.06, 0.02, 0.1), (-0.12, 0.0, 0.07), (-0.2, -0.06, 0.0), (-0.29, 0.0, 0.035)] {
            v.push(wire(s, &[(a, y), ((a + b) / 2.0, y - 0.01), (b, y + 0.004)]));
        }
        v.push(vase(Look::Round, s, (0.0, -0.5), &[(0.0, 0.0), (0.12, 0.035), (0.42, 0.11), (0.6, 0.135), (0.66, 0.08), (0.67, 0.0)]));
        for (a, l) in [(1.57, 0.36), (1.1, 0.33), (2.04, 0.33)] {
            grow(&mut v, &part(Kind::Frond, 0.3, 0), p(0.0, 0.16 * s), a, l * s, 0.0, &mut Dice(1));
        }
        v
    };
    let chilli = |s: f64| {
        let q = |x: f64, y: f64| p(x * s, y * s);
        let axis = bezier(q(0.0, 0.3), q(0.16, 0.05), q(0.1, -0.25), q(-0.18, -0.48));
        vec![
            ribbon(bezier(q(-0.02, 0.35), q(-0.03, 0.42), q(-0.08, 0.46), q(-0.13, 0.47)), s * 0.03, s * 0.036),
            blob(Look::Plain, s, &[(-0.09, 0.27), (-0.05, 0.36), (0.02, 0.37), (0.09, 0.31), (0.07, 0.25), (0.02, 0.28), (-0.03, 0.24)]),
            Obj { look: Look::Shaded, out: around(&axis, |t| 0.09 * s * (1.0 - t.powf(2.2)).max(0.0) * (0.75 + 0.25 * (t * 6.0).min(1.0))), spine: axis },
        ]
    };
    match n {
        0 => v = carrot(s),
        1 => {
            for i in 0..6 {
                let a = i as f64 / 6.0 * TAU + 0.3;
                v.push(blade(Look::Grain, p(0.0, 0.24 * s), a, 0.17 * s, 0.32, 0.3));
            }
            v.push(ribbon(vec![p(0.0, 0.24 * s), p(0.03 * s, 0.42 * s)], s * 0.035, s * 0.04));
            v.push(blob(Look::Round, s, &[(0.0, 0.25), (-0.2, 0.31), (-0.4, 0.18), (-0.45, -0.06), (-0.3, -0.31), (0.0, -0.38), (0.3, -0.31), (0.45, -0.06), (0.4, 0.18), (0.2, 0.31)]));
        }
        2 => {
            for (x, w) in [(0.0, 0.13), (0.14, 0.17), (-0.14, 0.17)] {
                v.push(vase(if x > 0.0 { Look::Shaded } else { Look::Plain }, s, (x, -0.37), &[(0.0, 0.03), (0.06, w * 0.8), (0.25, w), (0.42, w * 0.55), (0.54, 0.03)]));
                let o = v.last_mut().unwrap();
                o.out.iter_mut().chain(&mut o.spine).for_each(|q| q.x -= x * s * ((q.y / s + 0.15).max(0.0) * 2.2).min(0.95));
            }
            v.push(blob(Look::Plain, s, &[(-0.06, 0.1), (-0.03, 0.28), (-0.05, 0.46), (0.04, 0.46), (0.035, 0.28), (0.06, 0.1)]));
            for x in [-0.09, -0.03, 0.03, 0.09] {
                v.push(wire(s, &[(x, -0.39), (x * 1.3, -0.47)]));
            }
        }
        3 => {
            for x in [-0.55, 0.0, 0.55] {
                v.push(wire(s, &[(x * 0.12, 0.2), (x * 0.5, -0.05), (x * 0.12, -0.31)]));
            }
            v.push(blob(Look::Round, s, &[(-0.04, 0.42), (0.05, 0.43), (0.06, 0.28), (0.2, 0.17), (0.36, 0.0), (0.33, -0.2), (0.12, -0.34), (0.0, -0.36), (-0.12, -0.34), (-0.33, -0.2), (-0.36, 0.0), (-0.2, 0.17), (-0.06, 0.28)]));
            for x in [-0.07, 0.0, 0.07] {
                v.push(wire(s, &[(x, -0.38), (x * 1.6, -0.47)]));
            }
        }
        4 => v = chilli(s),
        5 => {
            v.push(ribbon(vec![p(0.2 * s, 0.36 * s), p(0.3 * s, 0.48 * s)], s * 0.05, s * 0.06));
            v.push(blob(Look::Dark, s, &[(0.05, 0.36), (0.18, 0.4), (0.3, 0.32), (0.33, 0.2), (0.24, 0.24), (0.2, 0.15), (0.13, 0.25), (0.04, 0.24)]));
            v.push(blob(Look::Round, s, &[(0.2, 0.33), (0.3, 0.18), (0.29, -0.05), (0.16, -0.32), (-0.08, -0.46), (-0.28, -0.36), (-0.32, -0.14), (-0.18, 0.06), (0.0, 0.2), (0.08, 0.32)]));
        }
        6 | 14 => {
            let corn = |s: f64| {
                let mut v = vec![];
                for (f, a) in [(1.0, 1.25), (-1.0, 1.89)] {
                    v.push(blade(Look::Leaf, p(f * 0.02 * s, -0.46 * s), a, 0.72 * s, 0.24, f * 0.5));
                }
                v.push(vase(Look::Cross, s, (0.0, -0.42), &[(0.0, 0.08), (0.2, 0.135), (0.45, 0.135), (0.75, 0.09), (0.89, 0.035), (0.92, 0.0)]));
                v
            };
            if n == 6 {
                v = corn(s);
            } else {
                v.extend(placed(plan(Figure::Fruit, 5, s, dice), 0.75, 0.0, p(-0.1 * s, -0.13 * s)));
                v.extend(placed(corn(s), 0.95, -0.5, p(0.36 * s, 0.0)));
            }
        }
        7 => {
            for t in [-0.3, -0.15, 0.0, 0.15, 0.3] {
                v.push(circle(Look::Round, p(t * s, (0.02 + t * t * 0.7) * s), (0.072 - 0.06 * f64::abs(t)) * s));
            }
            v.push(blob(Look::Plain, s, &[(-0.46, 0.17), (-0.3, 0.17), (0.0, 0.11), (0.3, 0.17), (0.46, 0.17), (0.3, -0.03), (0.0, -0.09), (-0.3, -0.03)]));
            v.push(blob(Look::Plain, s, &[(-0.5, 0.21), (-0.3, 0.26), (0.0, 0.17), (0.3, 0.26), (0.5, 0.21), (0.34, -0.09), (0.0, -0.17), (-0.34, -0.09)]));
            v.push(ribbon(bezier(p(0.48 * s, 0.2 * s), p(0.55 * s, 0.24 * s), p(0.6 * s, 0.3 * s), p(0.6 * s, 0.36 * s)), s * 0.024, s * 0.03));
        }
        8 => {
            v.push(circle(Look::Round, p(0.0, -0.14 * s), 0.13 * s));
            for k in [0.87, 1.0] {
                v.push(vase(Look::Plain, s, (0.0, -0.05 - 0.41 * k), &[(0.0, 0.0), (0.03 * k, 0.16 * k), (0.25 * k, 0.29 * k), (0.5 * k, 0.24 * k), (0.75 * k, 0.12 * k), (0.88 * k, 0.07 * k), (0.92 * k, 0.0)]));
            }
        }
        9 => {
            v.push(ribbon(bezier(p(0.0, 0.26 * s), p(0.0, 0.34 * s), p(0.04 * s, 0.4 * s), p(0.1 * s, 0.44 * s)), s * 0.055, s * 0.065));
            v.push(vase(Look::Round, s, (0.0, -0.4), &[(0.0, 0.07), (0.04, 0.12), (0.3, 0.17), (0.6, 0.14), (0.66, 0.05)]));
            for f in [1.0, -1.0] {
                v.push(blob(if f > 0.0 { Look::Round } else { Look::Plain }, s, &[(f * 0.02, 0.24), (f * 0.2, 0.31), (f * 0.36, 0.2), (f * 0.35, -0.05), (f * 0.25, -0.33), (f * 0.12, -0.39), (f * 0.04, -0.2)]));
            }
        }
        10 => {
            v.push(vase(Look::Round, s, (0.0, -0.32), &[(0.0, 0.015), (0.06, 0.1), (0.2, 0.18), (0.34, 0.14), (0.4, 0.03)]));
            v.push(wire(s, &[(0.0, -0.33), (0.02, -0.41), (-0.01, -0.5)]));
            for (a, l) in [(1.57, 0.44), (1.05, 0.42), (2.1, 0.42)] {
                v.push(blade(Look::Leaf, p(0.0, 0.08 * s), a, l * s, 0.36, (1.57 - a) * -0.8));
            }
        }
        11 => {
            grow(&mut v, &part(Kind::Cone, 0.72, 0), p(0.0, -0.2 * s), PI / 2.0, 0.66 * s, 0.0, dice);
            v.push(ribbon(vec![p(0.0, -0.18 * s), p(-0.02 * s, -0.5 * s)], s * 0.075, s * 0.085));
        }
        12 => {
            for (a, x) in [(0.0, 0.0), (0.4, 0.17), (-0.4, -0.17)] {
                v.extend(placed(carrot(s), 0.95, a, p(x * s, 0.0)));
            }
        }
        13 => {
            for (a, x) in [(0.1, 0.0), (0.75, 0.13), (-0.55, -0.13)] {
                v.extend(placed(chilli(s), 0.9, a, p(x * s, 0.0)));
            }
        }
        _ => {
            v.push(slab(Look::Dark, s, -0.24, -0.16, 0.48, 0.07));
            for (x, a) in [(0.0, 0.0), (-0.1, 0.05), (0.1, -0.05), (-0.19, 0.11), (0.19, -0.11)] {
                let mut w = vec![];
                for (dx, y) in [(0.0, 0.31), (0.02, 0.23), (-0.02, 0.18), (0.015, 0.03), (-0.015, -0.25), (0.012, -0.35)] {
                    w.push(blade(Look::Plain, p(dx * s, y * s), PI / 2.0 - dx * 10.0, (0.1 * s).max(3.0), 0.42, 0.0));
                }
                w.push(vase(Look::Plain, s, (0.0, -0.5), &[(0.0, 0.03), (0.5, 0.034), (0.75, 0.05), (0.88, 0.04), (0.95, 0.0)]));
                v.extend(placed(w, 1.0, a, p(x * s, 0.0)));
            }
        }
    }
    v
}

// ---------------------------------------------------------------- grill and farm

pub const GRILL: &[&str] = &["Kettle grill", "Flames", "Steak", "Sausage on a fork", "Crossed grill tools", "Grill with tools", "Kebab", "Ham"];

pub fn grill(n: u32, s: f64) -> Vec<Obj> {
    let mut v = vec![];
    let flame = |s: f64| {
        vec![
            blob(Look::Plain, s, &[(0.0, -0.38), (-0.13, -0.3), (-0.12, -0.15), (-0.02, -0.02), (0.01, 0.08), (0.09, -0.05), (0.13, -0.18), (0.1, -0.31)]),
            obj(Look::Plain, smooth(&[(0.0, -0.46), (-0.2, -0.4), (-0.31, -0.2), (-0.27, 0.02), (-0.2, 0.12), (-0.17, 0.0), (-0.08, 0.15), (-0.06, 0.32), (-0.1, 0.48), (0.08, 0.36), (0.16, 0.18), (0.18, 0.04), (0.24, 0.13), (0.31, -0.04), (0.29, -0.26), (0.18, -0.41)].map(|q| p(q.0 * s, q.1 * s)), true)),
        ]
    };
    match n {
        0 | 5 => {
            v.push(ribbon(bezier(p(-0.06 * s, 0.34 * s), p(-0.06 * s, 0.44 * s), p(0.06 * s, 0.44 * s), p(0.06 * s, 0.34 * s)), s * 0.03, s * 0.03));
            v.push(vase(Look::Round, s, (0.0, 0.05), &[(0.0, 0.34), (0.12, 0.31), (0.24, 0.2), (0.3, 0.0)]));
            v.push(vase(Look::Dark, s, (0.0, 0.01), &[(0.0, 0.35), (0.04, 0.35)]));
            v.push(vase(Look::Round, s, (0.0, -0.22), &[(0.0, 0.06), (0.03, 0.17), (0.12, 0.3), (0.23, 0.34)]));
            for f in [1.0, -1.0] {
                v.push(ribbon(vec![p(f * 0.13 * s, -0.18 * s), p(f * 0.27 * s, -0.5 * s)], s * 0.028, s * 0.028));
            }
            v.push(slab(Look::Plain, s, -0.2, -0.38, 0.4, 0.028));
            if n == 5 {
                v.extend(placed(tool(2, s), 0.85, 0.0, p(-0.52 * s, -0.05 * s)));
                v.extend(placed(tool(4, s), 0.85, 0.0, p(0.52 * s, -0.05 * s)));
            }
        }
        1 => v = flame(s),
        2 => {
            v.push(circle(Look::Plain, p(-0.17 * s, 0.13 * s), 0.05 * s));
            v.push(blob(Look::Plain, s, &[(-0.29, 0.13), (-0.2, 0.24), (-0.06, 0.2), (0.0, 0.1), (0.12, -0.02), (0.26, -0.1), (0.22, -0.16), (0.05, -0.1), (-0.12, 0.0)]));
            v.push(blob(Look::Plain, s, &[(-0.38, 0.1), (-0.27, 0.3), (-0.05, 0.31), (0.12, 0.2), (0.32, 0.13), (0.39, -0.05), (0.31, -0.23), (0.1, -0.27), (-0.1, -0.2), (-0.3, -0.1)]));
            v.push(blob(Look::Dark, s, &[(-0.45, 0.09), (-0.32, 0.36), (-0.04, 0.38), (0.15, 0.26), (0.37, 0.19), (0.46, -0.04), (0.37, -0.3), (0.1, -0.35), (-0.13, -0.27), (-0.37, -0.16)]));
        }
        3 => {
            let mut w = vec![];
            let bend = curve(p(-0.36 * s, 0.0), 0.25, 0.72 * s, -0.5);
            for i in 2..6 {
                let c = bend[bend.len() * i / 8];
                w.push(thread(vec![c + p(-0.025 * s, 0.05 * s), c + p(0.025 * s, -0.04 * s)]));
            }
            w.push(Obj { look: Look::Round, ..ribbon(curve(p(-0.36 * s, 0.0), 0.25, 0.72 * s, -0.5), s * 0.2, s * 0.2) });
            let o = w.last_mut().unwrap();
            o.out = around(&o.spine, |t| 0.1 * s * (1.0 - (2.0 * t - 1.0).abs().powi(8)).max(0.0).sqrt());
            v.extend(placed(w, 1.0, 0.0, p(0.0, 0.26 * s)));
            v.extend(placed(tool(4, s), 1.0, 0.0, p(0.0, -0.05 * s)));
        }
        4 => {
            v.extend(placed(flame(s), 0.42, 0.0, p(0.0, 0.42 * s)));
            v.extend(placed(tool(2, s), 1.0, 0.7, p(0.0, 0.0)));
            v.extend(placed(tool(4, s), 1.0, -0.7, p(0.0, 0.0)));
        }
        6 => {
            let mut w = vec![];
            for (i, x) in [-0.27, -0.13, 0.0, 0.14, 0.28].into_iter().enumerate() {
                w.push(match i % 3 {
                    0 => blob(Look::Dark, s, &[(x - 0.055, -0.1), (x - 0.06, 0.1), (x + 0.055, 0.105), (x + 0.06, -0.09)]),
                    1 => oval(Look::Round, p(x * s, 0.0), PI / 2.0, 0.22 * s, 0.12 * s),
                    _ => oval(Look::Plain, p(x * s, 0.0), PI / 2.0, 0.24 * s, 0.09 * s),
                });
            }
            w.push(circle(Look::Plain, p(0.5 * s, 0.0), 0.035 * s));
            w.push(ribbon(vec![p(-0.46 * s, 0.0), p(0.47 * s, 0.0)], (s * 0.016).max(1.0), (s * 0.016).max(1.0)));
            for y in [-0.17, 0.17] {
                v.extend(placed(w.clone(), 1.0, 0.0, p(0.0, y * s)));
            }
        }
        _ => {
            for (a, b) in [((-0.2, 0.2), (0.06, 0.26)), ((-0.28, 0.02), (0.22, 0.12)), ((-0.24, -0.15), (0.22, -0.05))] {
                v.push(wire(s, &[a, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 - 0.02), b]));
            }
            v.push(blob(Look::Round, s, &[(0.36, -0.26), (0.32, 0.0), (0.2, 0.24), (-0.05, 0.36), (-0.3, 0.26), (-0.4, 0.02), (-0.32, -0.2), (-0.1, -0.3), (0.14, -0.29)]));
            v.push(blob(Look::Plain, s, &[(0.24, -0.22), (0.38, -0.33), (0.4, -0.42), (0.49, -0.42), (0.48, -0.34), (0.55, -0.3), (0.5, -0.23), (0.42, -0.25), (0.32, -0.14)]));
        }
    }
    v
}

pub const FARM: &[&str] = &["Pig", "Cow", "Hen", "Rooster", "Sheep", "Duck", "Pig, cuts of meat", "Cow, cuts of meat"];

pub fn farm(n: u32, s: f64) -> Vec<Obj> {
    let mut v = vec![];
    match n {
        0 | 6 => {
            v.push(dot(s, -0.36, 0.09, 0.012));
            v.push(blob(Look::Dark, s, &[(-0.31, 0.12), (-0.33, 0.25), (-0.24, 0.23), (-0.22, 0.13)]));
            if n == 6 {
                for l in [[(-0.2, 0.2), (-0.17, 0.0), (-0.2, -0.17)], [(0.0, 0.22), (0.02, 0.05), (0.0, -0.18)], [(0.21, 0.2), (0.18, 0.02), (0.2, -0.17)]] {
                    v.push(wire(s, &l));
                }
                v.push(wire(s, &[(-0.17, 0.03), (0.0, 0.05), (0.18, 0.03)]));
            }
            v.push(wire(s, &[(0.4, 0.1), (0.45, 0.14), (0.5, 0.11), (0.47, 0.06), (0.52, 0.02)]));
            v.push(blob(Look::Plain, s, &[
                (-0.5, 0.04), (-0.48, 0.1), (-0.42, 0.12), (-0.36, 0.18), (-0.24, 0.2), (-0.05, 0.23), (0.18, 0.22), (0.35, 0.16), (0.41, 0.03), (0.37, -0.1), (0.36, -0.2), (0.35, -0.33), (0.27, -0.33), (0.25, -0.21), (0.17, -0.17), (0.0, -0.2),
                (-0.12, -0.18), (-0.14, -0.33), (-0.22, -0.33), (-0.24, -0.16), (-0.31, -0.08), (-0.38, -0.03), (-0.46, -0.03),
            ]));
        }
        1 | 7 => {
            v.push(dot(s, -0.4, 0.18, 0.012));
            v.push(blob(Look::Plain, s, &[(-0.34, 0.22), (-0.24, 0.25), (-0.2, 0.2), (-0.28, 0.16)]));
            v.push(ribbon(bezier(p(-0.37 * s, 0.27 * s), p(-0.36 * s, 0.35 * s), p(-0.43 * s, 0.36 * s), p(-0.45 * s, 0.39 * s)), s * 0.03, (s * 0.012).max(0.9)));
            if n == 7 {
                for l in [[(-0.2, 0.18), (-0.18, 0.0), (-0.2, -0.13)], [(-0.02, 0.2), (0.0, 0.04), (-0.01, -0.13)], [(0.17, 0.2), (0.15, 0.04), (0.17, -0.12)], [(0.3, 0.2), (0.27, 0.05), (0.31, -0.08)]] {
                    v.push(wire(s, &l));
                }
                v.push(wire(s, &[(-0.18, 0.03), (0.0, 0.04), (0.15, 0.03)]));
            } else {
                v.push(blob(Look::Dark, s, &[(-0.1, 0.17), (-0.13, 0.05), (0.0, -0.02), (0.08, 0.06), (0.03, 0.17)]));
                v.push(blob(Look::Dark, s, &[(0.2, 0.14), (0.16, 0.0), (0.27, -0.05), (0.33, 0.05), (0.3, 0.15)]));
            }
            v.push(ribbon(bezier(p(0.39 * s, 0.18 * s), p(0.47 * s, 0.13 * s), p(0.44 * s, 0.0), p(0.46 * s, -0.12 * s)), (s * 0.018).max(1.0), (s * 0.018).max(1.0)));
            v.push(blob(Look::Dark, s, &[(0.435, -0.12), (0.43, -0.22), (0.46, -0.25), (0.49, -0.21), (0.48, -0.12)]));
            v.push(blob(Look::Plain, s, &[
                (-0.53, 0.08), (-0.49, 0.17), (-0.43, 0.27), (-0.34, 0.28), (-0.25, 0.22), (-0.05, 0.21), (0.2, 0.22), (0.36, 0.21), (0.41, 0.1), (0.39, -0.06), (0.37, -0.2), (0.38, -0.42), (0.31, -0.42), (0.29, -0.22), (0.24, -0.12),
                (0.05, -0.14), (-0.12, -0.14), (-0.13, -0.42), (-0.2, -0.42), (-0.23, -0.18), (-0.29, -0.06), (-0.34, 0.06), (-0.43, 0.07), (-0.48, 0.03),
            ]));
        }
        2 | 3 => {
            let cock = n == 3;
            v.push(dot(s, -0.27, 0.27, 0.012));
            v.push(blade(Look::Leaf, p(-0.08 * s, 0.0), -0.25, 0.32 * s, 0.6, 0.35));
            v.push(poly(Look::Plain, s, &[(-0.34, 0.28), (-0.43, 0.245), (-0.34, 0.22)]));
            v.push(blob(Look::Dark, s, &[(-0.31, 0.2), (-0.35, 0.11), (-0.3, 0.07), (-0.265, 0.12), (-0.275, 0.2)]));
            v.push(blob(Look::Dark, s, &if cock { [(-0.34, 0.31), (-0.38, 0.41), (-0.32, 0.4), (-0.29, 0.47), (-0.24, 0.41), (-0.17, 0.42), (-0.2, 0.31)] } else { [(-0.32, 0.32), (-0.35, 0.38), (-0.31, 0.37), (-0.28, 0.41), (-0.25, 0.37), (-0.21, 0.37), (-0.21, 0.32)] }));
            v.push(blob(Look::Plain, s, &[(-0.34, 0.26), (-0.28, 0.33), (-0.2, 0.31), (-0.14, 0.18), (-0.02, 0.1), (0.16, 0.08), (0.31, 0.15), (0.3, -0.06), (0.17, -0.24), (-0.04, -0.29), (-0.22, -0.21), (-0.32, -0.02), (-0.31, 0.12)]));
            let tail: &[(f64, f64)] = if cock { &[(1.95, 0.34), (1.5, 0.44), (1.05, 0.44), (0.6, 0.36), (0.15, 0.28)] } else { &[(1.3, 0.2), (0.9, 0.2), (0.5, 0.17)] };
            for (a, l) in tail {
                v.push(blade(Look::Grain, p(0.22 * s, 0.03 * s), *a, l * s + 0.04 * s, 0.32, if cock { -0.9 } else { -0.3 }));
            }
            for x in [-0.08, 0.06] {
                v.push(ribbon(vec![p(x * s, -0.25 * s), p((x + 0.01) * s, -0.45 * s)], (s * 0.02).max(1.0), (s * 0.018).max(1.0)));
                v.push(wire(s, &[(x - 0.08, -0.47), (x, -0.455), (x + 0.07, -0.47)]));
            }
        }
        4 => {
            v.push(dot(s, -0.38, 0.13, 0.012));
            v.push(blob(Look::Plain, s, &[(-0.32, 0.2), (-0.2, 0.2), (-0.18, 0.14), (-0.3, 0.13)]));
            v.push(blob(Look::Shaded3, s, &[(-0.32, 0.22), (-0.42, 0.18), (-0.49, 0.03), (-0.45, -0.04), (-0.37, -0.01), (-0.29, 0.08)]));
            for (x, y) in [(-0.12, 0.08), (0.05, 0.12), (0.2, 0.05), (-0.03, -0.04), (0.12, -0.08), (0.27, -0.05), (-0.15, -0.09)] {
                v.push(thread((0..=20).map(|i| i as f64 / 20.0).map(|t| at_polar(p(x * s, y * s), t * 4.6 + x * 9.0, (0.02 + 0.028 * t) * s)).collect()));
            }
            v.push(obj(Look::Plain, (0..160).map(|i| i as f64 / 160.0 * TAU).map(|a| p((0.05 + (0.33 + 0.028 * (a * 7.0).sin().abs()) * a.cos()) * s, (0.02 + (0.21 + 0.03 * (a * 7.0).sin().abs()) * a.sin()) * s)).collect()));
            for x in [-0.15, -0.05, 0.17, 0.27] {
                v.push(slab(Look::Dark, s, x - 0.022, -0.4, 0.044, 0.28));
            }
        }
        _ => {
            v.push(dot(s, -0.27, 0.26, 0.012));
            v.push(blade(Look::Leaf, p(-0.13 * s, 0.02 * s), -0.05, 0.44 * s, 0.42, 0.4));
            v.push(blob(Look::Dark, s, &[(-0.34, 0.27), (-0.42, 0.25), (-0.5, 0.2), (-0.42, 0.18), (-0.33, 0.2)]));
            v.push(blob(Look::Plain, s, &[(-0.35, 0.25), (-0.31, 0.34), (-0.21, 0.35), (-0.15, 0.26), (-0.18, 0.14), (-0.08, 0.1), (0.15, 0.1), (0.33, 0.13), (0.47, 0.23), (0.44, 0.02), (0.3, -0.14), (0.05, -0.21), (-0.16, -0.18), (-0.29, -0.05), (-0.29, 0.1), (-0.33, 0.18)]));
            for (y, w) in [(-0.27, 0.42), (-0.34, 0.3)] {
                v.push(thread((0..=50).map(|i| i as f64 / 50.0).map(|t| p((0.05 - w + 2.0 * w * t) * s, (y + 0.012 * (t * TAU * 4.0).sin()) * s)).collect()));
            }
        }
    }
    v
}

// ---------------------------------------------------------------- frames for names, and emblems

pub const BADGES: &[&str] = &[
    "Dotted ring", "Rope ring", "Scalloped ring", "Leafy oval", "Shield", "Curly frame", "Ticket frame", "Ribbon banner", "Sunburst ring", "Hexagon frame", "Diamond frame", "Arched label", "Bottle label", "Notched frame", "Wide ribbon", "Double oval",
    "Leaf ring", "Square with corners", "Old sign", "Star ring",
];

fn rounded(w: f64, h: f64, r: f64, scoop: bool) -> Vec<P> {
    let mut v = vec![];
    for (k, (x, y)) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)].into_iter().enumerate() {
        for i in 0..=12 {
            let t = i as f64 / 12.0 * PI / 2.0;
            v.push(if scoop { at_polar(p(x * w, y * h), PI * (1.0 + k as f64 / 2.0) - PI / 2.0 + PI / 2.0 - t, r) } else { at_polar(p(x * (w - r), y * (h - r)), (k as f64 - 1.0) * PI / 2.0 + t, r) });
        }
    }
    v
}

/// `n`: the kind of frame. Lines that enclose an empty middle.
pub fn badge(n: u32, s: f64) -> Vec<Obj> {
    let o = p(0.0, 0.0);
    let g = (s * 0.02).max(1.3);
    let mut v = vec![];
    // Leaves fan out to both sides from a point.
    let spray = |v: &mut Vec<Obj>, c: P, a: f64, l: f64| {
        for (d, k) in [(0.0, 1.0), (0.75, 0.8), (-0.75, 0.8)] {
            v.push(blade(Look::Leaf, c, a + d, (l * k).max(5.5), 0.4, d * 0.3));
        }
    };
    match n {
        0 => {
            let k = ((TAU * s * 0.45 / (g * 2.6)) as usize).max(12);
            v.extend([0.5, 0.4].map(|r| circle(Look::Plain, o, s * r)));
            v.splice(0..0, (0..k).map(|i| circle(Look::Plain, at_polar(o, i as f64 / k as f64 * TAU, s * 0.45), g * 0.62)));
        }
        1 => {
            let k = ((TAU * s * 0.46 / (s * 0.06).max(3.4)) as usize).max(12);
            for i in 0..k {
                let a = i as f64 / k as f64 * TAU;
                v.push(blade(Look::Plain, at_polar(o, a, s * 0.42), a + 0.75, s * 0.12, 0.42, 0.5));
            }
            v.push(circle(Look::Plain, o, s * 0.39));
        }
        2 => {
            v.push(circle(Look::Plain, o, s * 0.4));
            v.push(obj(Look::Plain, (0..360).map(|i| i as f64 / 360.0 * TAU).map(|a| at_polar(o, a, s * (0.445 + 0.05 * (a * 10.0).sin().abs()))).collect()));
        }
        3 | 15 => {
            if n == 3 {
                spray(&mut v, p(-0.36 * s, 0.0), PI, 0.15 * s);
                spray(&mut v, p(0.36 * s, 0.0), 0.0, 0.15 * s);
            }
            v.push(oval(Look::Plain, o, 0.0, s * 0.72, s * 0.5));
            v.push(oval(Look::Plain, o, 0.0, s * 0.72 + 2.0 * g, s * 0.5 + 2.0 * g));
        }
        4 => {
            for k in [0.88, 1.0] {
                v.push(poly(Look::Plain, s * k, &smooth_shield()));
            }
        }
        5 => {
            for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
                for (a, b) in [(0.0, 1.0), (PI / 2.0, -1.0)] {
                    let l = curl(o, a + b * 0.25, s * 0.2, 0.95, b);
                    v.push(thread(l.into_iter().map(|q| p(x * (q.x + 0.36 * s - s * 0.16), y * (q.y + 0.24 * s - s * 0.16)) + p(x * s * 0.1, y * s * 0.1)).collect()));
                }
            }
            v.push(obj(Look::Plain, rounded(0.34 * s, 0.22 * s, 0.03 * s, false)));
        }
        6 | 13 => {
            let r = if n == 6 { 0.07 } else { 0.045 };
            v.push(obj(Look::Plain, rounded(0.5 * s - g * 1.2, 0.3 * s - g * 1.2, r * s, true)));
            v.push(obj(Look::Plain, rounded(0.5 * s, 0.3 * s, r * s, true)));
            if n == 13 {
                for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
                    v.push(circle(Look::Plain, p(x * 0.5 * s, y * 0.3 * s), 0.02 * s));
                }
            }
        }
        7 | 14 => {
            // A ribbon: the middle in front, folded ends behind
            let (h, b) = if n == 7 { (0.09, 0.05) } else { (0.12, 0.0) };
            let arc = |x: f64| b * (1.0 - (x / 0.36).powi(2));
            let side = |y: f64| (0..=30).map(|i| -0.34 + 0.68 * i as f64 / 30.0).map(|x| (x, y + arc(x))).collect::<Vec<_>>();
            let mut e = side(-h);
            e.extend(side(h).into_iter().rev());
            v.push(poly(Look::Plain, s, &e));
            for f in [1.0, -1.0] {
                let y = arc(0.34);
                v.push(poly(Look::Dark, s, &[(f * 0.34, y - h), (f * 0.27, y - h - 0.05), (f * 0.27, y - h + 0.02)]));
                v.push(poly(Look::Plain, s, &[(f * 0.27, y - h - 0.05), (f * 0.5, y - h - 0.07), (f * 0.44, y - 0.05), (f * 0.5, y + h - 0.07), (f * 0.27, y + h - 0.05)]));
            }
        }
        8 => {
            let k = 36;
            v.push(circle(Look::Plain, o, s * 0.34));
            v.push(circle(Look::Plain, o, s * 0.34 + g));
            for i in 0..k {
                let a = i as f64 / k as f64 * TAU;
                v.push(line(vec![at_polar(o, a, s * 0.34 + g * 2.0), at_polar(o, a, s * if i % 3 == 0 { 0.5 } else { 0.44 })]));
            }
        }
        9 | 10 => {
            let k = if n == 9 { 6 } else { 4 };
            let ring = |r: f64| (0..k).map(|i| at_polar(o, i as f64 / k as f64 * TAU + if k == 6 { 0.0 } else { PI / 2.0 }, r)).map(|q| p(q.x, q.y * if k == 4 { 0.72 } else { 1.0 })).collect::<Vec<_>>();
            for i in 0..k {
                let a = i as f64 / k as f64 * TAU;
                let q = ring(s * 0.5)[i];
                let _ = a;
                v.push(circle(Look::Plain, q, s * 0.02));
            }
            v.push(obj(Look::Plain, ring(s * 0.5 - g * 1.5)));
            v.push(obj(Look::Plain, ring(s * 0.5)));
        }
        11 | 12 => {
            for k in [0.0, g] {
                let (w, h) = (0.36 * s - k, 0.3 * s - k);
                let mut e = vec![p(-w, -h), p(w, -h), p(w, h * 0.5)];
                if n == 11 {
                    e.extend((1..24).map(|i| i as f64 / 24.0 * PI).map(|a| p(w * a.cos(), h * 0.5 + (0.24 * s - k * 0.5) * a.sin())));
                } else {
                    e.extend([(0.78, 0.62), (0.62, 1.05), (0.3, 1.12), (0.0, 1.35), (-0.3, 1.12), (-0.62, 1.05), (-0.78, 0.62)].map(|q| p(q.0 * w, q.1 * h)));
                }
                e.push(p(-w, h * 0.5));
                v.insert(0, obj(Look::Plain, e));
            }
        }
        16 => {
            for i in 0..24 {
                let a = i as f64 / 24.0 * TAU;
                v.push(blade(Look::Leaf, at_polar(o, a, s * 0.37), a + if i % 2 == 0 { 1.0 } else { 0.25 }, s * 0.14, 0.4, 0.4));
            }
            v.push(circle(Look::Plain, o, s * 0.37));
        }
        17 => {
            for (x, y, a) in [(1.0, 1.0, PI * 1.25), (-1.0, 1.0, -PI / 4.0), (-1.0, -1.0, PI / 4.0), (1.0, -1.0, PI * 0.75)] {
                spray(&mut v, p(x * 0.46 * s, y * 0.46 * s), a, 0.16 * s);
            }
            v.push(obj(Look::Plain, rounded(0.46 * s - g, 0.46 * s - g, 0.01 * s, false)));
            v.push(obj(Look::Plain, rounded(0.46 * s, 0.46 * s, 0.01 * s, false)));
        }
        18 => {
            for x in [-0.3, 0.3] {
                v.push(circle(Look::Plain, p(x * s, 0.2 * s), 0.014 * s));
                for k in 0..3 {
                    v.push(oval(Look::Plain, p(x * s, (0.25 + 0.045 * k as f64) * s), PI / 2.0, 0.06 * s, 0.03 * s));
                }
            }
            v.push(obj(Look::Plain, rounded(0.5 * s - g, 0.24 * s - g, 0.05 * s, true)));
            v.push(obj(Look::Plain, rounded(0.5 * s, 0.24 * s, 0.05 * s, true)));
        }
        _ => {
            for i in 0..12 {
                let a = i as f64 / 12.0 * TAU + PI / 2.0;
                let mut t = star(p(0.0, 0.0), (s * 0.045).max(2.4), 5, 0.45);
                t.out.iter_mut().for_each(|q| *q = *q + at_polar(o, a, s * 0.44));
                v.push(t);
            }
            v.push(circle(Look::Plain, o, s * 0.375));
            v.push(circle(Look::Plain, o, s * 0.5));
        }
    }
    v
}

fn smooth_shield() -> Vec<(f64, f64)> {
    let mut v = vec![(0.0, 0.5), (0.12, 0.44), (0.26, 0.42), (0.4, 0.46)];
    let q = bezier(p(0.4, 0.46), p(0.44, 0.05), p(0.3, -0.3), p(0.0, -0.5));
    v.extend(q.iter().skip(1).map(|q| (q.x, q.y)));
    let mut w: Vec<(f64, f64)> = v[1..v.len() - 1].iter().rev().map(|q| (-q.0, q.1)).collect();
    v.append(&mut w);
    v
}

const EMBLEM: [(&str, u8, u32); 12] = [("Crossed spoon and fork", 0, 0), ("Crossed knives", 0, 1), ("Whisk and spoon", 0, 2), ("Chef's hat", 1, 4), ("Cooking pot", 1, 0), ("Coffee cup", 2, 7), ("Wine glass", 2, 1), ("Hen", 3, 2), ("Pig", 3, 0), ("Cow", 3, 1), ("Bread", 4, 0), ("Flames", 5, 1)];
const AROUND: [(&str, u32); 4] = [("dotted ring", 0), ("rope ring", 1), ("leaf ring", 16), ("star ring", 19)];

pub fn emblem_names() -> Vec<String> {
    (0..EMBLEM.len() * AROUND.len()).map(|n| format!("{} in a {}", EMBLEM[n / 4].0, AROUND[n % 4].0)).collect()
}

pub fn emblem(n: u32, s: f64, dice: &mut Dice) -> Vec<Obj> {
    let (_, kind, i) = EMBLEM[n as usize / 4];
    let inner = match kind {
        0 => set(i, s),
        1 => cookware(i, s),
        2 => drink(i, s, dice),
        3 => farm(i, s),
        4 => food(i, s),
        _ => grill(i, s),
    };
    // As large as fits into the ring
    let b = BBox::of(inner.iter().flat_map(|o| if o.out.is_empty() { &o.spine } else { &o.out }).copied());
    let c = b.center();
    let r = inner.iter().flat_map(|o| if o.out.is_empty() { &o.spine } else { &o.out }).map(|q| q.dist(c)).fold(1e-9, f64::max);
    let k = s * 0.335 / r;
    let mut v = placed(inner, k, 0.0, mul(c, -k));
    v.extend(badge(AROUND[n as usize % 4].1, s));
    v
}
