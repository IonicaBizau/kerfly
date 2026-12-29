//! Motifs for occasions, faith, animals, hobbies, travel and the home. Unlike elsewhere, parts are listed back to front.
use super::draw::Look::*;
use super::draw::*;
use super::figures::*;
use kerfly::geom::*;
use std::f64::consts::{PI, TAU};

type V<'a> = &'a [(f64, f64)];

/// Draws in parts of the size: the middle is 0,0 and the drawing goes from about -0.5 to 0.5.
struct D {
    s: f64,
    v: Vec<Obj>,
}

impl D {
    fn at(&self, x: f64, y: f64) -> P {
        p(x * self.s, y * self.s)
    }
    fn pts(&self, v: V) -> Vec<P> {
        v.iter().map(|q| self.at(q.0, q.1)).collect()
    }
    /// A smooth closed shape
    fn blob(&mut self, l: Look, v: V) {
        self.v.push(obj(l, smooth(&self.pts(v), true)));
    }
    fn poly(&mut self, l: Look, v: V) {
        self.v.push(obj(l, self.pts(v)));
    }
    /// Lower left corner, width and height
    fn slab(&mut self, l: Look, x: f64, y: f64, w: f64, h: f64) {
        self.poly(l, &[(x, y), (x + w, y), (x + w, y + h), (x, y + h)]);
    }
    fn round(&mut self, l: Look, x: f64, y: f64, r: f64) {
        self.v.push(circle(l, self.at(x, y), (r * self.s).max(0.75)));
    }
    fn oval(&mut self, l: Look, x: f64, y: f64, a: f64, long: f64, wide: f64) {
        self.v.push(oval(l, self.at(x, y), a, long * self.s, wide * self.s));
    }
    /// Symmetrical around x: pairs of height above y and half the width
    fn vase(&mut self, l: Look, x: f64, y: f64, v: V) {
        self.v.push(turned(l, self.at(x, y), &v.iter().map(|q| (q.0 * self.s, q.1 * self.s)).collect::<Vec<_>>()));
    }
    fn wire(&mut self, v: V) {
        self.v.push(thread(smooth(&self.pts(v), false)));
    }
    fn cord(&mut self, v: V) {
        self.v.push(thread(self.pts(v)));
    }
    /// A bent bar of even width
    fn tube(&mut self, v: V, w: f64) {
        let w = (w * self.s).max(1.1);
        self.v.push(ribbon(smooth(&self.pts(v), false), w, w));
    }
    /// A straight bar
    fn bar(&mut self, l: Look, a: (f64, f64), b: (f64, f64), w: f64) {
        let (a, b) = (self.at(a.0, a.1), self.at(b.0, b.1));
        let n = mul(left(unit(b - a)), (w * self.s).max(1.1) / 2.0);
        self.v.push(obj(l, vec![a + n, a - n, b - n, b + n]));
    }
    fn blade(&mut self, l: Look, x: f64, y: f64, a: f64, long: f64, wide: f64, bend: f64) {
        self.v.push(blade(l, self.at(x, y), a, long * self.s, wide, bend));
    }
    fn heart(&mut self, l: Look, x: f64, y: f64, w: f64, turn: f64) {
        let c = self.at(x, y);
        let k = w * self.s / 32.0;
        let (sn, cs) = turn.sin_cos();
        let v = (0..80).map(|i| i as f64 / 80.0 * TAU).map(|t| p(16.0 * t.sin().powi(3), 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos() + 2.0));
        self.v.push(obj(l, v.map(|q| c + mul(p(q.x * cs - q.y * sn, q.x * sn + q.y * cs), k)).collect()));
    }
    fn star(&mut self, l: Look, x: f64, y: f64, r: f64, n: usize, deep: f64) {
        let mut o = star(self.at(x, y), (r * self.s).max(1.6), n, deep);
        o.look = l;
        self.v.push(o);
    }
    fn arc(&mut self, x: f64, y: f64, r: f64, a: f64, b: f64) {
        let c = self.at(x, y);
        self.v.push(thread((0..=40).map(|i| at_polar(c, a + (b - a) * i as f64 / 40.0, r * self.s)).collect()));
    }
    /// The same again, turned around the middle, made larger or smaller, and moved
    fn put(&mut self, v: Vec<Obj>, k: f64, turn: f64, x: f64, y: f64) {
        let (c, s, to) = (turn.cos() * k, turn.sin() * k, self.at(x, y));
        self.v.extend(v.into_iter().map(|mut o| {
            o.out.iter_mut().chain(&mut o.spine).for_each(|q| *q = p(q.x * c - q.y * s, q.x * s + q.y * c) + to);
            o
        }));
    }
    fn cross(&mut self, l: Look, x: f64, y: f64, h: f64, t: f64) {
        let (w, a, t) = (h * 0.32, y + h * 0.2, t / 2.0);
        self.poly(l, &[(x - t, y - h / 2.0), (x + t, y - h / 2.0), (x + t, a - t), (x + w, a - t), (x + w, a + t), (x + t, a + t), (x + t, y + h / 2.0), (x - t, y + h / 2.0), (x - t, a + t), (x - w, a + t), (x - w, a - t), (x - t, a - t)]);
    }
    fn flame(&mut self, x: f64, y: f64, h: f64) {
        self.vase(Plain, x, y, &[(0.0, 0.0), (h * 0.12, h * 0.2), (h * 0.35, h * 0.27), (h * 0.7, h * 0.12), (h, 0.0)]);
    }
    fn candle(&mut self, x: f64, y: f64, w: f64, h: f64, f: f64) {
        self.slab(Shaded3, x - w / 2.0, y, w, h);
        self.cord(&[(x, y + h), (x, y + h + f * 0.22)]);
        self.flame(x, y + h + f * 0.2, f);
    }
    fn holly(&mut self, x: f64, y: f64, l: f64) {
        for a in [0.35, PI - 0.35] {
            self.blade(Lobed(4), x, y, a, l, 0.5, 0.2);
        }
        for (dx, dy) in [(-0.13, 0.05), (0.13, 0.05), (0.0, 0.22)] {
            self.round(Plain, x + dx * l, y + dy * l, l * 0.13);
        }
    }
    /// A bow with its knot at x, y
    fn bow(&mut self, x: f64, y: f64, w: f64) {
        for f in [1.0, -1.0] {
            self.poly(Plain, &[(x, y), (x + f * w * 0.12, y - w * 0.02), (x + f * w * 0.42, y - w * 0.42), (x + f * w * 0.26, y - w * 0.4), (x + f * w * 0.18, y - w * 0.52)]);
        }
        for f in [1.0, -1.0] {
            self.blob(Shaded3, &[(x + f * w * 0.03, y + w * 0.03), (x + f * w * 0.25, y + w * 0.2), (x + f * w * 0.47, y + w * 0.2), (x + f * w * 0.5, y), (x + f * w * 0.45, y - w * 0.15), (x + f * w * 0.22, y - w * 0.1), (x + f * w * 0.03, y - w * 0.04)]);
            self.wire(&[(x + f * w * 0.1, y + w * 0.02), (x + f * w * 0.22, y + w * 0.05), (x + f * w * 0.33, y + w * 0.05)]);
        }
        self.oval(Plain, x, y, PI / 2.0, w * 0.17, w * 0.13);
    }
    /// A wing that spreads to the right (f = 1) or left from x, y
    fn wing(&mut self, x: f64, y: f64, f: f64, l: f64) {
        for (i, (a, k)) in [(-0.75, 0.5), (-0.45, 0.68), (-0.15, 0.84), (0.15, 0.96), (0.45, 1.0)].into_iter().enumerate() {
            let a = if f > 0.0 { a } else { PI - a };
            self.blade(Grain, x + f * l * 0.05, y + l * (0.03 * i as f64), a, l * k, 0.24, f * 0.55);
        }
        for (a, k) in [(-0.5, 0.36), (-0.05, 0.46), (0.45, 0.52)] {
            let a = if f > 0.0 { a } else { PI - a };
            self.blade(Plain, x, y + l * 0.05, a, l * k, 0.36, f * 0.5);
        }
    }
    fn eyes(&mut self, x: f64, y: f64, d: f64, r: f64) {
        for f in [1.0, -1.0] {
            self.round(Plain, x + f * d, y, r);
        }
    }
}

pub struct Set {
    pub id: &'static str,
    pub category: &'static str,
    pub words: &'static str,
    pub names: &'static [&'static str],
    draw: fn(&mut D, u32),
}

pub const SETS: &[Set] = &[
    Set { id: "religious", category: "Religious", words: "religion faith church god", draw: religious, names: &[
        "Cross", "Cross with rays", "Celtic cross", "Orthodox cross", "Budded cross", "Cross with a heart", "Cross with a vine", "Three crosses on a hill", "Dove of peace", "Open Bible", "Bible", "Chalice and host", "Baptism candle", "Christian fish", "Church",
        "Orthodox church", "Angel", "Angel wings", "Crown with a cross", "Rosary", "Lamb with a flag", "Star of Bethlehem", "Nativity stable", "Noah's ark", "Baptism shell", "Star of David", "Menorah", "Hanukkah candles", "Torah scroll", "Dreidel",
        "Crescent and star", "Mosque", "Ramadan lantern", "Lotus", "Dharma wheel", "Diya lamp", "Yin and yang", "Church bell",
    ] },
    Set { id: "christmas", category: "Christmas", words: "xmas winter advent holiday", draw: christmas, names: &[
        "Christmas tree", "Christmas bauble", "Bauble with a star", "Christmas stocking", "Candy cane", "Crossed candy canes", "Christmas present", "Bells with holly", "Reindeer", "Gingerbread man", "Snowman", "Santa's hat", "Sleigh", "Candle with holly", "Snow globe",
        "Gingerbread house", "Mitten",
    ] },
    Set { id: "easter", category: "Easter", words: "spring holiday egg", draw: easter, names: &["Easter egg with waves", "Easter egg with zigzags", "Easter egg with flowers", "Three Easter eggs", "Easter bunny", "Chick", "Hatching chick", "Basket of eggs", "Bunny ears and egg"] },
    Set { id: "wedding", category: "Wedding and love", words: "love wedding valentine marriage heart romantic", draw: wedding, names: &[
        "Wedding rings", "Two hearts", "Heart with an arrow", "Wedding cake", "Heart lock and key", "Love letter", "Winged heart", "Endless love", "Bow tie", "Ribbon bow", "Diamond", "Engagement ring", "Heart balloon", "Swans in love", "Big heart",
    ] },
    Set { id: "baby", category: "Baby and family", words: "baby birth child nursery toy", draw: baby, names: &["Pram", "Baby bottle", "Rattle", "Dummy", "Baby feet", "Teddy bear", "Toy blocks", "Romper", "Rubber duck", "Spinning top", "Sleepy moon"] },
    Set { id: "halloween", category: "Halloween", words: "halloween spooky october", draw: halloween, names: &["Pumpkin lantern", "Ghost", "Bat", "Cobweb", "Spider", "Witch's hat", "Cauldron", "Gravestone", "Black cat", "Skull", "Broomstick", "Haunted house"] },
    Set { id: "party", category: "Celebrations", words: "party birthday celebration award", draw: party, names: &[
        "Birthday cake", "Balloons", "Party hat", "Trophy", "Medal", "Graduation cap", "Diploma", "Crown", "Fireworks", "Bunting", "Four-leaf clover", "Horseshoe",
    ] },
    Set { id: "wildlife", category: "Animals", words: "animal pet wildlife", draw: wildlife, names: &[
        "Sitting cat", "Cat face", "Dog face", "Paw print", "Dog bone", "Owl", "Fox face", "Bear face", "Panda face", "Rabbit", "Elephant", "Turtle", "Whale", "Octopus", "Snail", "Crab", "Penguin", "Hedgehog", "Stag head", "Lion face", "Frog face", "Bird on a branch", "Swan",
        "Starfish", "Jellyfish", "Koala face",
    ] },
    Set { id: "hobby", category: "Hobbies and sport", words: "hobby sport music game", draw: hobby, names: &[
        "Guitar", "Music note", "Two quavers", "Camera", "Football", "Basketball", "Tennis racket", "Baseball", "Dartboard", "Chess king", "Dice", "Books", "Fishing hook and fish", "Paint palette", "Game controller", "Bicycle", "Dumb-bell", "Drum", "Headphones", "Microphone",
    ] },
    Set { id: "travel", category: "Travel and outdoors", words: "travel outdoor camping adventure holiday", draw: travel, names: &[
        "Tent", "Campfire", "Hot-air balloon", "Sailing boat", "Lighthouse", "Aeroplane", "Car", "Caravan", "Rucksack", "Signpost", "Camping lantern", "Binoculars", "Canoe and paddles", "Palm island", "Suitcase", "Globe", "Crossed axes",
    ] },
    Set { id: "home", category: "Home and tools", words: "house home workshop garden tool", draw: home, names: &[
        "House", "Key", "Hammer", "Spanner", "Saw", "Scissors", "Cotton reel", "Light bulb", "Clock", "Hourglass", "Watering can", "Bird house", "Umbrella", "Table lamp", "Armchair", "Gear wheel", "Crossed hammer and spanner", "Garden spade and fork",
    ] },
];

pub fn plan(set: u8, n: u32, s: f64) -> Vec<Obj> {
    let mut d = D { s, v: vec![] };
    (SETS[set as usize].draw)(&mut d, n);
    d.v.reverse();
    d.v
}
/// Parts of another drawing in this file, back to front
fn of(draw: fn(&mut D, u32), n: u32, s: f64) -> Vec<Obj> {
    let mut d = D { s, v: vec![] };
    draw(&mut d, n);
    d.v
}
/// Parts of a drawing from elsewhere, back to front
fn front_first(mut v: Vec<Obj>) -> Vec<Obj> {
    v.reverse();
    v
}
const BOTH: [f64; 2] = [1.0, -1.0];

fn religious(d: &mut D, n: u32) {
    match n {
        0 => {
            d.cross(Plain, 0.0, 0.0, 1.0, 0.17);
            d.cross(Plain, 0.0, 0.0, 0.9, 0.08);
        }
        1 => {
            for i in 0..24 {
                let a = i as f64 / 24.0 * TAU + PI / 24.0;
                let (r, y) = (if i % 2 == 0 { 0.4 } else { 0.32 }, 0.13);
                d.cord(&[(0.17 * a.cos(), y + 0.17 * a.sin()), (r * a.cos(), y + r * a.sin())]);
            }
            d.cross(Shaded3, 0.0, 0.0, 1.0, 0.13);
        }
        2 => {
            d.round(Plain, 0.0, 0.17, 0.27);
            d.round(Plain, 0.0, 0.17, 0.2);
            d.poly(Plain, &[(-0.1, -0.5), (0.1, -0.5), (0.055, 0.115), (0.35, 0.09), (0.35, 0.25), (0.055, 0.225), (0.09, 0.5), (-0.09, 0.5), (-0.055, 0.225), (-0.35, 0.25), (-0.35, 0.09), (-0.055, 0.115)]);
            d.round(Plain, 0.0, 0.17, 0.045);
            for y in [-0.08, -0.2, -0.32] {
                d.blob(Plain, &[(0.0, y + 0.05), (0.04, y), (0.0, y - 0.05), (-0.04, y)]);
            }
            for f in BOTH {
                d.oval(Plain, f * 0.24, 0.17, 0.0, 0.12, 0.05);
            }
            d.oval(Plain, 0.0, 0.38, PI / 2.0, 0.12, 0.05);
        }
        3 => {
            d.bar(Plain, (-0.17, -0.17), (0.17, -0.29), 0.075);
            d.bar(Plain, (-0.15, 0.36), (0.15, 0.36), 0.075);
            d.bar(Plain, (-0.3, 0.17), (0.3, 0.17), 0.085);
            d.bar(Shaded3, (0.0, -0.5), (0.0, 0.5), 0.085);
        }
        4 => {
            for (x, y, a) in [(0.0, 0.4, PI / 2.0), (0.3, 0.13, 0.0), (-0.3, 0.13, PI), (0.0, -0.4, -PI / 2.0)] {
                for t in [1.6, -1.6, 0.0] {
                    d.round(Round, x + 0.055 * (a + t as f64).cos(), y + 0.055 * (a + t as f64).sin(), 0.05);
                }
            }
            d.cross(Plain, 0.0, 0.0, 0.84, 0.1);
            d.round(Plain, 0.0, 0.17, 0.07);
        }
        5 => {
            d.cross(Plain, 0.0, 0.0, 1.0, 0.13);
            d.heart(Shaded3, 0.0, 0.17, 0.3, 0.0);
        }
        6 => {
            d.cross(Plain, 0.0, 0.0, 1.0, 0.13);
            d.wire(&[(0.14, -0.5), (-0.1, -0.36), (0.11, -0.2), (-0.11, -0.04), (0.1, 0.1), (-0.08, 0.26), (0.04, 0.38)]);
            for (x, y, a) in [(0.09, -0.46, 0.4), (-0.1, -0.35, 2.6), (0.11, -0.2, 0.3), (-0.11, -0.04, 2.7), (0.1, 0.06, -0.5), (-0.09, 0.26, 2.4), (0.05, 0.36, 0.8)] {
                d.blade(Leaf, x, y, a, 0.15, 0.5, 0.3);
            }
        }
        7 => {
            d.round(Plain, 0.0, 0.02, 0.27);
            for (x, y, h) in [(-0.27, -0.08, 0.36), (0.27, -0.08, 0.36), (0.0, 0.08, 0.6)] {
                d.cross(Dark, x, y, h, h * 0.12);
            }
            d.blob(Shaded3, &[(-0.5, -0.4), (-0.36, -0.25), (-0.15, -0.21), (0.0, -0.14), (0.16, -0.21), (0.36, -0.25), (0.5, -0.4), (0.0, -0.42)]);
        }
        8 => dove(d),
        9 | 10 => {
            if n == 9 {
                for f in BOTH {
                    d.blob(Plain, &[(0.0, -0.24), (f * 0.2, -0.2), (f * 0.5, -0.26), (f * 0.5, 0.18), (f * 0.24, 0.24), (0.0, 0.17)]);
                    d.poly(Plain, &[(0.0, -0.2), (f * 0.14, -0.15), (f * 0.28, -0.15), (f * 0.46, -0.2), (f * 0.46, 0.22), (f * 0.28, 0.27), (f * 0.12, 0.26), (0.0, 0.2)]);
                }
                for y in [0.14, 0.06, -0.02, -0.1] {
                    d.wire(&[(-0.4, y), (-0.25, y + 0.04), (-0.07, y + 0.01)]);
                }
                d.cross(Dark, 0.24, 0.05, 0.28, 0.05);
                d.blob(Dark, &[(-0.02, -0.18), (0.02, -0.18), (0.05, -0.38), (0.015, -0.35), (-0.02, -0.39)]);
            } else {
                d.poly(Plain, &[(-0.32, -0.46), (0.32, -0.46), (0.32, -0.36), (-0.32, -0.36)]);
                for y in [-0.435, -0.41, -0.385] {
                    d.cord(&[(-0.29, y), (0.32, y)]);
                }
                d.poly(Plain, &[(-0.35, -0.36), (0.33, -0.36), (0.33, 0.48), (-0.32, 0.48), (-0.35, 0.44)]);
                d.slab(Dark, -0.35, -0.42, 0.07, 0.86);
                d.poly(Plain, &[(-0.2, -0.28), (0.26, -0.28), (0.26, 0.4), (-0.2, 0.4)]);
                d.cross(Shaded3, 0.03, 0.08, 0.46, 0.08);
            }
        }
        11 => {
            for i in 0..13 {
                let a = i as f64 / 12.0 * PI;
                d.cord(&[(0.21 * a.cos(), 0.28 + 0.21 * a.sin()), (0.29 * a.cos(), 0.28 + 0.29 * a.sin())]);
            }
            d.round(Plain, 0.0, 0.28, 0.16);
            d.cross(Plain, 0.0, 0.31, 0.17, 0.04);
            d.vase(Shaded, 0.0, -0.5, &[(0.0, 0.2), (0.03, 0.2), (0.08, 0.08), (0.2, 0.04), (0.33, 0.035)]);
            d.oval(Plain, 0.0, -0.24, 0.0, 0.15, 0.08);
            d.vase(Shaded, 0.0, -0.19, &[(0.0, 0.03), (0.05, 0.14), (0.16, 0.2), (0.36, 0.22)]);
            d.oval(Plain, 0.0, 0.17, 0.0, 0.44, 0.07);
        }
        12 => {
            d.candle(0.0, -0.36, 0.2, 0.62, 0.22);
            d.cross(Dark, 0.0, 0.05, 0.3, 0.04);
            d.vase(Plain, 0.0, -0.5, &[(0.0, 0.16), (0.03, 0.24), (0.1, 0.26), (0.13, 0.26)]);
            d.oval(Plain, 0.0, -0.37, 0.0, 0.52, 0.08);
            for f in BOTH {
                d.blade(Leaf, f * 0.08, -0.33, if f > 0.0 { 0.5 } else { PI - 0.5 }, 0.26, 0.42, f * 0.3);
            }
        }
        13 => {
            d.tube(&[(0.5, 0.17), (0.28, -0.04), (0.0, -0.16), (-0.26, -0.13), (-0.5, 0.0)], 0.045);
            d.tube(&[(0.5, -0.17), (0.28, 0.04), (0.0, 0.16), (-0.26, 0.13), (-0.5, 0.0)], 0.045);
            d.cross(Dark, -0.1, 0.0, 0.2, 0.035);
        }
        14 => {
            d.slab(Plain, -0.08, -0.5, 0.52, 0.38);
            d.poly(Shaded3, &[(-0.1, -0.12), (0.48, -0.12), (0.4, 0.1), (-0.1, 0.1)]);
            for x in [0.1, 0.22, 0.34] {
                d.vase(Dark, x, -0.38, &[(0.0, 0.03), (0.1, 0.03), (0.16, 0.0)]);
            }
            d.slab(Plain, -0.32, -0.5, 0.28, 0.62);
            d.poly(Shaded3, &[(-0.35, 0.12), (-0.01, 0.12), (-0.18, 0.38)]);
            d.cross(Dark, -0.18, 0.43, 0.14, 0.03);
            d.vase(Dark, -0.18, -0.5, &[(0.0, 0.065), (0.15, 0.065), (0.22, 0.0)]);
            d.round(Plain, -0.18, -0.08, 0.05);
            d.cord(&[(-0.5, -0.5), (0.5, -0.5)]);
        }
        15 => {
            for (x, w, y) in [(-0.29, 0.2, -0.12), (0.29, 0.2, -0.12), (0.0, 0.26, 0.02)] {
                let r = w * 0.5;
                d.slab(Plain, x - r * 0.8, y - 0.12, r * 1.6, 0.14);
                d.vase(Shaded, x, y + 0.02, &[(0.0, r * 0.75), (r * 0.6, r * 1.05), (r * 1.4, r * 0.6), (r * 2.0, r * 0.15), (r * 2.3, 0.0)]);
                d.cross(Dark, x, y + 0.02 + r * 2.8, r * 1.1, 0.022);
            }
            d.slab(Plain, -0.42, -0.5, 0.84, 0.3);
            for x in [-0.42, -0.14, 0.14] {
                d.v.push(obj(Plain, { let c = d.at(x + 0.14, -0.2); (0..=24).map(|i| at_polar(c, i as f64 / 24.0 * PI, 0.14 * d.s)).collect() }));
            }
            for x in [-0.28, 0.28] {
                d.vase(Dark, x, -0.38, &[(0.0, 0.03), (0.1, 0.03), (0.15, 0.0)]);
            }
            d.vase(Dark, 0.0, -0.5, &[(0.0, 0.07), (0.17, 0.07), (0.25, 0.0)]);
        }
        16 => {
            for f in BOTH {
                d.wing(f * 0.05, 0.05, f, 0.44);
            }
            d.vase(Shaded, 0.0, -0.5, &[(0.0, 0.25), (0.02, 0.25), (0.25, 0.14), (0.5, 0.075), (0.62, 0.06)]);
            for f in BOTH {
                d.tube(&[(f * 0.07, 0.07), (f * 0.14, -0.06), (0.02 * f, -0.04)], 0.055);
            }
            d.round(Round, 0.0, 0.21, 0.1);
            d.wire(&[(-0.09, 0.23), (-0.03, 0.27), (0.04, 0.27), (0.09, 0.22)]);
            d.oval(Plain, 0.0, 0.38, 0.0, 0.24, 0.07);
            d.oval(Plain, 0.0, 0.38, 0.0, 0.16, 0.025);
        }
        17 => {
            for f in BOTH {
                d.wing(f * 0.03, -0.06, f, 0.5);
            }
        }
        18 => {
            crown(d);
            d.cross(Plain, 0.0, 0.38, 0.24, 0.06);
        }
        19 => {
            for i in 0..34 {
                let a = i as f64 / 34.0 * TAU - PI / 2.0;
                d.round(if i % 6 == 0 { Round } else { Plain }, 0.3 * a.cos(), 0.17 + 0.32 * a.sin(), if i % 6 == 0 { 0.036 } else { 0.02 });
            }
            for y in [-0.2, -0.245] {
                d.round(Plain, 0.0, y, 0.018);
            }
            d.cross(Plain, 0.0, -0.39, 0.24, 0.055);
        }
        20 => {
            d.bar(Plain, (0.13, -0.3), (0.13, 0.5), 0.025);
            d.bar(Plain, (0.04, 0.4), (0.22, 0.4), 0.025);
            d.poly(Plain, &[(0.14, 0.36), (0.3, 0.33), (0.46, 0.37), (0.4, 0.27), (0.46, 0.17), (0.3, 0.13), (0.14, 0.16)]);
            d.cross(Dark, 0.26, 0.245, 0.13, 0.026);
            let v = front_first(super::kitchen::farm(4, d.s));
            d.put(v, 0.85, 0.0, 0.03, -0.14);
        }
        21 => {
            for i in 0..8 {
                let a = i as f64 / 8.0 * TAU + PI / 8.0;
                d.cord(&[(0.09 * a.cos(), 0.16 + 0.09 * a.sin()), (0.2 * a.cos(), 0.16 + 0.2 * a.sin())]);
            }
            d.poly(Shaded3, &[(0.0, 0.5), (0.035, 0.195), (0.25, 0.16), (0.035, 0.125), (0.0, -0.5), (-0.035, 0.125), (-0.25, 0.16), (-0.035, 0.195)]);
        }
        22 => {
            d.star(Plain, 0.0, 0.4, 0.1, 5, 0.42);
            for x in [-0.33, 0.33] {
                d.bar(Plain, (x, -0.42), (x, 0.0), 0.045);
            }
            for f in BOTH {
                d.bar(Shaded3, (f * 0.48, -0.09), (-f * 0.02, 0.28), 0.06);
            }
            for (x, l) in [(-0.17, 0.0), (0.17, 0.0)] {
                d.vase(Shaded, x, -0.42, &[(l, 0.09), (0.2, 0.065), (0.27, 0.03)]);
                d.round(Plain, x, -0.12, 0.05);
            }
            d.poly(Plain, &[(-0.1, -0.31), (0.1, -0.31), (0.06, -0.39), (-0.06, -0.39)]);
            d.oval(Plain, 0.0, -0.3, 0.0, 0.14, 0.05);
            d.cord(&[(-0.45, -0.42), (0.45, -0.42)]);
        }
        23 => {
            d.arc(0.0, -0.05, 0.46, 0.25, PI - 0.25);
            d.arc(0.0, -0.05, 0.42, 0.28, PI - 0.28);
            d.arc(0.0, -0.05, 0.38, 0.31, PI - 0.31);
            d.slab(Plain, -0.2, -0.1, 0.4, 0.17);
            for x in [-0.1, 0.02] {
                d.slab(Dark, x, -0.05, 0.08, 0.08);
            }
            d.poly(Shaded3, &[(-0.25, 0.07), (0.25, 0.07), (0.17, 0.18), (-0.17, 0.18)]);
            d.blob(Plain, &[(-0.46, 0.0), (-0.3, -0.09), (0.0, -0.11), (0.3, -0.09), (0.46, 0.0), (0.36, -0.24), (0.2, -0.3), (-0.2, -0.3), (-0.36, -0.24)]);
            for y in [-0.16, -0.22] {
                d.wire(&[(-0.34, y + 0.02), (0.0, y - 0.01), (0.34, y + 0.02)]);
            }
            waves(d, -0.33, 0.5);
            waves(d, -0.39, 0.4);
        }
        24 => {
            let mut v = front_first(super::figures::plan(Figure::Shell, 0, d.s, &mut Dice(1)));
            v.retain(|o| o.look != Line);
            d.put(v, 0.8, 0.0, 0.0, 0.12);
            for (x, y) in [(-0.13, -0.34), (0.0, -0.4), (0.13, -0.34)] {
                d.vase(Plain, x, y - 0.05, &[(0.0, 0.0), (0.02, 0.035), (0.05, 0.035), (0.13, 0.0)]);
            }
        }
        25 => {
            // Two triangles, woven
            let t = |up: f64, r: f64| (0..3).map(|i| PI * up / 2.0 + i as f64 / 3.0 * TAU).map(|a| (r * a.cos(), r * a.sin())).collect::<Vec<_>>();
            let (a, b) = (t(1.0, 0.46), t(-1.0, 0.46));
            let mid = |a: (f64, f64), b: (f64, f64), t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            // Both edges of each band; at every second crossing the other triangle lies on top.
            let depth = |v: &[(f64, f64)], q: (f64, f64)| (0..3).map(|i| mid(v[i], v[(i + 1) % 3], 0.5)).map(|m| (q.0 * m.0 + q.1 * m.1) / m.0.hypot(m.1)).fold(f64::MIN, f64::max);
            for (k, (own, other)) in [(&a, &b), (&b, &a)].into_iter().enumerate() {
                for r in [1.0, 0.72] {
                    let edge: Vec<(f64, f64)> = (0..=360).map(|i| (i / 120, (i % 120) as f64 / 120.0)).map(|(i, t)| mid(own[i % 3], own[(i + 1) % 3], t)).map(|q| (q.0 * r, q.1 * r)).collect();
                    let hidden = |q: (f64, f64)| {
                        let turn = (q.1.atan2(q.0) / (PI / 3.0)).round().rem_euclid(6.0) as usize;
                        turn % 2 == k && (0.72 * 0.23..=0.23).contains(&depth(other, q))
                    };
                    for part in edge.split(|q| hidden(*q)).filter(|v| v.len() > 3) {
                        d.cord(part);
                    }
                }
            }
        }
        26 | 27 => {
            let k = if n == 26 { 3 } else { 4 };
            let gap = if n == 26 { 0.14 } else { 0.115 };
            for i in (1..=k).rev() {
                let r = i as f64 * gap;
                let c = d.at(0.0, 0.14);
                d.v.push(ribbon((0..=40).map(|j| at_polar(c, PI + PI * j as f64 / 40.0, r * d.s)).collect(), (0.03 * d.s).max(1.2), (0.03 * d.s).max(1.2)));
            }
            d.bar(Plain, (0.0, -0.42), (0.0, if n == 27 { 0.22 } else { 0.14 }), 0.035);
            d.vase(Shaded, 0.0, -0.5, &[(0.0, 0.2), (0.03, 0.2), (0.06, 0.08), (0.1, 0.03)]);
            for i in -k..=k {
                let y = if n == 27 && i == 0 { 0.22 } else { 0.14 };
                d.slab(Plain, i as f64 * gap - 0.04, y, 0.08, 0.03);
                if n == 27 {
                    d.slab(Plain, i as f64 * gap - 0.018, y + 0.03, 0.036, 0.12);
                }
                d.flame(i as f64 * gap, y + if n == 27 { 0.16 } else { 0.04 }, 0.12);
            }
        }
        28 => {
            d.poly(Plain, &[(-0.27, -0.3), (0.27, -0.3), (0.27, 0.3), (-0.27, 0.3)]);
            for i in 0..7 {
                let y = 0.22 - i as f64 * 0.07;
                d.cord(&[(-0.17, y), (if i % 3 == 2 { 0.08 } else { 0.17 }, y)]);
            }
            for f in BOTH {
                let x = f * 0.31;
                for (y, h) in [(0.3, 0.2), (-0.5, 0.2)] {
                    d.slab(Dark, x - 0.02, y, 0.04, h);
                }
                d.vase(Shaded, x, -0.33, &[(0.0, 0.08), (0.33, 0.085), (0.66, 0.08)]);
                for y in [0.33, -0.37] {
                    d.slab(Plain, x - 0.1, y, 0.2, 0.04);
                }
            }
        }
        29 => {
            d.slab(Plain, -0.035, 0.25, 0.07, 0.25);
            d.poly(Shaded3, &[(0.05, -0.28), (0.3, -0.14), (0.3, 0.22), (0.05, 0.12)]);
            d.poly(Plain, &[(-0.3, -0.14), (0.05, -0.28), (0.05, 0.12), (-0.3, 0.22)]);
            d.poly(Plain, &[(-0.3, 0.22), (0.05, 0.12), (0.3, 0.22), (-0.03, 0.3)]);
            d.poly(Dark, &[(-0.3, -0.14), (0.05, -0.28), (0.3, -0.14), (0.02, -0.5)]);
            d.tube(&[(-0.2, 0.1), (-0.07, 0.08), (-0.06, -0.12), (-0.07, -0.13)], 0.035);
            d.tube(&[(-0.21, -0.07), (-0.12, -0.11), (-0.06, -0.12)], 0.035);
        }
        30 => {
            crescent(d, -0.06, 0.0, 0.46, 0.2);
            d.star(Shaded3, 0.25, 0.04, 0.17, 5, 0.42);
        }
        31 => {
            for f in BOTH {
                d.slab(Plain, f * 0.41 - 0.035, -0.5, 0.07, 0.66);
                d.slab(Plain, f * 0.41 - 0.055, 0.02, 0.11, 0.035);
                d.vase(Dark, f * 0.41, 0.16, &[(0.0, 0.045), (0.05, 0.045), (0.16, 0.0)]);
            }
            d.cord(&[(0.0, 0.34), (0.0, 0.4)]);
            crescent(d, 0.0, 0.44, 0.045, 0.02);
            d.vase(Shaded, 0.0, -0.08, &[(0.0, 0.2), (0.12, 0.24), (0.27, 0.17), (0.36, 0.05), (0.42, 0.0)]);
            d.slab(Plain, -0.23, -0.14, 0.46, 0.06);
            d.slab(Plain, -0.32, -0.5, 0.64, 0.36);
            for x in [-0.21, 0.21] {
                d.vase(Dark, x, -0.4, &[(0.0, 0.05), (0.1, 0.055), (0.18, 0.0)]);
            }
            d.vase(Plain, 0.0, -0.5, &[(0.0, 0.1), (0.17, 0.11), (0.31, 0.0)]);
            d.vase(Dark, 0.0, -0.5, &[(0.0, 0.065), (0.14, 0.07), (0.23, 0.0)]);
        }
        32 => {
            d.round(Plain, 0.0, 0.44, 0.055);
            d.vase(Dark, 0.0, 0.22, &[(0.0, 0.17), (0.04, 0.16), (0.1, 0.08), (0.17, 0.02)]);
            d.vase(Plain, 0.0, -0.3, &[(0.0, 0.13), (0.25, 0.23), (0.5, 0.17)]);
            for k in [0.55, 0.0] {
                d.wire(&[(-0.13 * k, -0.3), (-0.23 * k, -0.05), (-0.17 * k, 0.2)]);
                d.wire(&[(0.13 * k, -0.3), (0.23 * k, -0.05), (0.17 * k, 0.2)]);
            }
            d.star(Plain, 0.0, -0.05, 0.12, 8, 0.6);
            d.slab(Plain, -0.18, 0.19, 0.36, 0.035);
            d.slab(Plain, -0.15, -0.33, 0.3, 0.035);
            d.vase(Shaded, 0.0, -0.5, &[(0.0, 0.17), (0.04, 0.17), (0.1, 0.08), (0.17, 0.1)]);
        }
        33 => {
            for f in BOTH {
                for (a, l) in [(0.12, 0.5), (0.5, 0.52)] {
                    d.blade(Petal, 0.0, -0.18, if f > 0.0 { a } else { PI - a }, l, 0.36, f * 0.25);
                }
            }
            for f in BOTH {
                d.blade(Petal, 0.0, -0.18, if f > 0.0 { 0.9 } else { PI - 0.9 }, 0.54, 0.38, f * 0.15);
            }
            d.blade(Petal, 0.0, -0.18, PI / 2.0, 0.56, 0.42, 0.0);
            for f in BOTH {
                d.blade(Plain, 0.0, -0.19, if f > 0.0 { 0.35 } else { PI - 0.35 }, 0.32, 0.34, f * 0.4);
            }
            waves(d, -0.26, 0.36);
            waves(d, -0.32, 0.22);
        }
        34 => {
            d.round(Plain, 0.0, 0.0, 0.42);
            d.round(Plain, 0.0, 0.0, 0.34);
            for i in 0..8 {
                let a = i as f64 / 8.0 * TAU;
                d.bar(Plain, (0.0, 0.0), (0.36 * a.cos(), 0.36 * a.sin()), 0.035);
                d.round(Round, 0.45 * a.cos(), 0.45 * a.sin(), 0.05);
            }
            d.round(Plain, 0.0, 0.0, 0.11);
            d.round(Shaded3, 0.0, 0.0, 0.06);
        }
        35 => {
            for (h, l) in [(0.44, Plain), (0.24, Plain)] {
                d.flame(0.0, 0.02, h);
                let _ = l;
            }
            d.oval(Plain, 0.0, -0.03, 0.0, 0.84, 0.15);
            d.vase(Shaded, 0.0, -0.4, &[(0.0, 0.14), (0.04, 0.16), (0.14, 0.32), (0.3, 0.43), (0.37, 0.42)]);
            d.wire(&[(-0.38, -0.12), (0.0, -0.2), (0.38, -0.12)]);
            for i in -3..=3 {
                let x = i as f64 * 0.095;
                d.round(Plain, x, -0.27 + 0.4 * x * x, 0.022);
            }
        }
        36 => {
            let c = d.at(0.0, 0.0);
            d.round(Plain, 0.0, 0.0, 0.5);
            let r = 0.46 * d.s;
            let mut v: Vec<P> = (0..=40).map(|i| at_polar(c, -PI / 2.0 + PI * i as f64 / 40.0, r)).collect();
            v.extend((1..=24).map(|i| at_polar(c + p(0.0, r / 2.0), PI / 2.0 + PI * i as f64 / 24.0, r / 2.0)));
            v.extend((1..24).map(|i| at_polar(c - p(0.0, r / 2.0), PI / 2.0 - PI * i as f64 / 24.0, r / 2.0)));
            d.round(Plain, 0.0, 0.0, 0.46);
            d.v.push(obj(Dark, v));
            d.round(Dark, 0.0, 0.23, 0.065);
            d.round(Plain, 0.0, -0.23, 0.065);
        }
        _ => {
            d.round(Plain, 0.0, 0.43, 0.06);
            d.round(Dark, 0.0, -0.4, 0.08);
            d.vase(Shaded, 0.0, -0.38, &[(0.0, 0.4), (0.05, 0.38), (0.2, 0.27), (0.5, 0.22), (0.68, 0.14), (0.76, 0.0)]);
            for y in [-0.29, -0.22] {
                d.wire(&[(-0.33, y), (0.0, y - 0.05), (0.33, y)]);
            }
            d.cross(Dark, 0.0, 0.05, 0.25, 0.045);
        }
    }
}

fn waves(d: &mut D, y: f64, w: f64) {
    let v: Vec<(f64, f64)> = (0..=80).map(|i| -1.0 + i as f64 / 40.0).map(|t| (t * w, y + 0.014 * (t * w * 42.0).sin())).collect();
    d.cord(&v);
}
fn crescent(d: &mut D, x: f64, y: f64, r: f64, off: f64) {
    let c = d.at(x, y);
    let (r1, r2, o) = (r * d.s, r * 0.8 * d.s, off * d.s);
    let cx = (r1 * r1 - r2 * r2 + o * o) / (2.0 * o);
    let (a, b) = ((cx / r1).clamp(-1.0, 1.0).acos(), ((cx - o) / r2).clamp(-1.0, 1.0).acos());
    let mut v: Vec<P> = (0..=60).map(|i| at_polar(c, a + (TAU - 2.0 * a) * i as f64 / 60.0, r1)).collect();
    v.extend((1..60).rev().map(|i| at_polar(c + p(o, 0.0), b + (TAU - 2.0 * b) * i as f64 / 60.0, r2)));
    d.v.push(obj(Shaded3, v));
}
fn crown(d: &mut D) {
    d.poly(Plain, &[(-0.38, -0.2), (0.38, -0.2), (0.47, 0.22), (0.24, 0.02), (0.0, 0.3), (-0.24, 0.02), (-0.47, 0.22)]);
    for (x, y) in [(-0.47, 0.25), (0.47, 0.25)] {
        d.round(Round, x, y, 0.045);
    }
    for (x, y) in [(-0.24, -0.09), (0.0, -0.04), (0.24, -0.09)] {
        d.blob(Shaded3, &[(x, y + 0.07), (x + 0.045, y), (x, y - 0.07), (x - 0.045, y)]);
    }
    d.slab(Shaded3, -0.4, -0.32, 0.8, 0.12);
}
fn dove(d: &mut D) {
    for (a, l) in [(0.55, 0.36), (0.25, 0.4), (-0.05, 0.36)] {
        d.blade(Grain, 0.16, -0.1, a - 0.4, l * 0.8, 0.3, -0.2);
    }
    for (a, l) in [(1.0, 0.36), (1.3, 0.42), (1.65, 0.44), (2.0, 0.4)] {
        d.blade(Grain, 0.04, 0.02, a, l, 0.27, -0.35);
    }
    d.blob(Plain, &[(-0.45, 0.07), (-0.38, 0.13), (-0.29, 0.13), (-0.2, 0.05), (-0.05, 0.03), (0.12, 0.0), (0.24, -0.1), (0.12, -0.19), (-0.06, -0.21), (-0.22, -0.14), (-0.31, -0.02), (-0.38, 0.05)]);
    for (a, l) in [(0.55, 0.3), (0.85, 0.38), (1.15, 0.42), (1.45, 0.4)] {
        d.blade(Grain, -0.08, -0.06, a, l, 0.27, -0.35);
    }
    d.round(Plain, -0.34, 0.085, 0.012);
    d.wire(&[(-0.43, 0.06), (-0.47, -0.02), (-0.45, -0.14)]);
    for (y, a) in [(0.02, 2.8), (-0.03, -0.5), (-0.07, 3.5), (-0.12, -1.0), (-0.14, -1.9)] {
        d.blade(Leaf, -0.465, y, a, 0.12, 0.42, 0.0);
    }
}

fn gift(d: &mut D, x: f64, y: f64, w: f64) {
    d.slab(Shaded3, x - w * 0.45, y, w * 0.9, w * 0.62);
    d.slab(Dark, x - w * 0.07, y, w * 0.14, w * 0.62);
    d.slab(Plain, x - w * 0.5, y + w * 0.62, w, w * 0.17);
    d.slab(Dark, x - w * 0.07, y + w * 0.62, w * 0.14, w * 0.17);
    d.bow(x, y + w * 0.88, w * 0.62);
}
fn cane(d: &mut D, f: f64) {
    let v: Vec<(f64, f64)> = [(0.1, -0.5), (0.1, -0.2), (0.1, 0.1), (0.1, 0.28), (0.03, 0.42), (-0.09, 0.44), (-0.18, 0.36), (-0.19, 0.24)].iter().map(|q| (q.0 * f, q.1)).collect();
    d.tube(&v, 0.1);
    let l = smooth(&d.pts(&v), false);
    for i in 0..11 {
        let (q, t) = along(&l, 0.05 + i as f64 * 0.088);
        let n = mul(left(unit(t)), 0.05 * d.s);
        let u = mul(unit(t), 0.022 * d.s);
        d.v.push(obj(Dark, vec![q + n + u, q - n - u, q - n + u, q + n + mul(u, 3.0)]));
    }
}
fn bell(d: &mut D, x: f64, y: f64, h: f64, turn: f64) {
    let mut e = D { s: d.s, v: vec![] };
    e.round(Dark, 0.0, -h * 0.5, h * 0.1);
    e.vase(Shaded, 0.0, -h * 0.5, &[(0.0, h * 0.46), (h * 0.07, h * 0.44), (h * 0.3, h * 0.29), (h * 0.65, h * 0.25), (h * 0.88, h * 0.14), (h * 0.96, 0.0)]);
    e.wire(&[(-h * 0.36, -h * 0.34), (0.0, -h * 0.39), (h * 0.36, -h * 0.34)]);
    d.put(e.v, 1.0, turn, x, y);
}

fn christmas(d: &mut D, n: u32) {
    match n {
        0 => {
            d.slab(Dark, -0.055, -0.5, 0.11, 0.14);
            for (y, w, h) in [(-0.38, 0.37, 0.34), (-0.16, 0.29, 0.31), (0.06, 0.2, 0.31)] {
                d.poly(Shaded3, &[(-w, y), (-w * 0.6, y + 0.02), (-w * 0.3, y - 0.02), (0.0, y + 0.02), (w * 0.3, y - 0.02), (w * 0.6, y + 0.02), (w, y), (w * 0.42, y + h * 0.5), (0.0, y + h), (-w * 0.42, y + h * 0.5)]);
            }
            for (x, y) in [(-0.2, -0.28), (0.02, -0.25), (0.2, -0.3), (-0.12, -0.06), (0.1, -0.04), (-0.04, 0.15), (0.06, 0.2)] {
                d.round(Plain, x, y, 0.028);
            }
            d.star(Plain, 0.0, 0.4, 0.1, 5, 0.45);
        }
        1 | 2 => {
            d.round(Plain, 0.0, 0.45, 0.045);
            d.slab(Dark, -0.07, 0.31, 0.14, 0.09);
            d.round(if n == 1 { Round } else { Plain }, 0.0, -0.09, 0.41);
            if n == 1 {
                d.poly(Plain, &(0..=40).map(|i| -1.0 + i as f64 / 20.0).map(|x| (x * 0.4, 0.0 - 0.05 * (1.0 - x * x))).chain((0..=40).map(|i| 1.0 - i as f64 / 20.0).map(|x| (x * 0.385, -0.17 - 0.05 * (1.0 - x * x)))).collect::<Vec<_>>());
                for i in -3..=3 {
                    let x = i as f64 * 0.105;
                    d.star(Plain, x, -0.13 + 0.3 * x * x, 0.05, 4, 0.4);
                }
            } else {
                d.round(Plain, 0.0, -0.09, 0.34);
                d.star(Shaded3, 0.0, -0.09, 0.28, 8, 0.5);
                d.round(Plain, 0.0, -0.09, 0.05);
            }
        }
        3 => {
            d.blob(Shaded3, &[(-0.16, 0.3), (0.17, 0.3), (0.18, 0.05), (0.18, -0.2), (0.1, -0.38), (-0.12, -0.46), (-0.36, -0.44), (-0.4, -0.28), (-0.24, -0.2), (-0.15, -0.08), (-0.15, 0.1)]);
            d.blob(Dark, &[(-0.36, -0.44), (-0.41, -0.33), (-0.34, -0.23), (-0.25, -0.25), (-0.23, -0.4), (-0.27, -0.47)]);
            d.blob(Dark, &[(0.18, -0.02), (0.19, -0.2), (0.12, -0.3), (0.06, -0.2), (0.07, -0.06)]);
            d.blob(Plain, &[(-0.22, 0.3), (-0.24, 0.42), (-0.2, 0.48), (0.0, 0.46), (0.2, 0.48), (0.25, 0.4), (0.22, 0.28), (0.0, 0.3)]);
            d.star(Plain, 0.0, 0.1, 0.09, 5, 0.45);
            d.tube(&[(0.22, 0.42), (0.31, 0.48), (0.32, 0.38), (0.23, 0.38)], 0.02);
        }
        4 => cane(d, 1.0),
        5 => {
            for f in BOTH {
                let mut e = D { s: d.s, v: vec![] };
                cane(&mut e, f);
                d.put(e.v, 0.95, f * 0.5, 0.0, 0.0);
            }
            d.bow(0.0, -0.12, 0.34);
        }
        6 => gift(d, 0.0, -0.45, 0.76),
        7 => {
            bell(d, -0.2, -0.12, 0.52, -0.35);
            bell(d, 0.2, -0.12, 0.52, 0.35);
            d.holly(0.0, 0.17, 0.32);
        }
        8 => {
            antlers(d, 0.13);
            for f in BOTH {
                d.blob(Shaded3, &[(f * 0.13, 0.05), (f * 0.3, 0.12), (f * 0.34, 0.05), (f * 0.24, -0.03), (f * 0.14, -0.02)]);
            }
            d.blob(Plain, &[(-0.14, 0.09), (0.0, 0.14), (0.14, 0.09), (0.16, -0.05), (0.11, -0.24), (0.12, -0.38), (0.0, -0.47), (-0.12, -0.38), (-0.11, -0.24), (-0.16, -0.05)]);
            d.eyes(0.0, -0.06, 0.075, 0.018);
            d.oval(Dark, 0.0, -0.33, 0.0, 0.17, 0.13);
            d.wire(&[(-0.05, -0.43), (0.0, -0.44), (0.05, -0.43)]);
        }
        9 => {
            d.blob(Shaded3, &[(0.0, 0.18), (0.1, 0.15), (0.34, 0.2), (0.42, 0.12), (0.36, 0.04), (0.17, -0.02), (0.18, -0.16), (0.28, -0.38), (0.22, -0.48), (0.1, -0.46), (0.0, -0.24), (-0.1, -0.46), (-0.22, -0.48), (-0.28, -0.38), (-0.18, -0.16), (-0.17, -0.02), (-0.36, 0.04), (-0.42, 0.12), (-0.34, 0.2), (-0.1, 0.15)]);
            d.round(Plain, 0.0, 0.3, 0.19);
            d.eyes(0.0, 0.34, 0.07, 0.022);
            d.arc(0.0, 0.31, 0.1, PI + 0.5, TAU - 0.5);
            for y in [0.06, -0.03, -0.12] {
                d.round(Plain, 0.0, y, 0.024);
            }
            for f in BOTH {
                d.wire(&[(f * 0.31, 0.19), (f * 0.32, 0.13), (f * 0.3, 0.08), (f * 0.31, 0.04)]);
                d.wire(&[(f * 0.1, -0.37), (f * 0.15, -0.35), (f * 0.2, -0.38), (f * 0.26, -0.36)]);
            }
        }
        10 => {
            for f in BOTH {
                d.tube(&[(f * 0.16, 0.02), (f * 0.32, 0.11), (f * 0.44, 0.2)], 0.022);
                d.tube(&[(f * 0.37, 0.15), (f * 0.44, 0.12)], 0.02);
            }
            d.round(Round, 0.0, -0.27, 0.23);
            d.round(Round, 0.0, 0.03, 0.17);
            d.round(Plain, 0.0, 0.26, 0.125);
            d.poly(Dark, &[(-0.11, 0.36), (0.11, 0.36), (0.1, 0.5), (-0.1, 0.5)]);
            d.slab(Plain, -0.17, 0.33, 0.34, 0.035);
            d.eyes(0.0, 0.29, 0.045, 0.014);
            d.poly(Plain, &[(0.0, 0.26), (0.0, 0.225), (0.15, 0.225)]);
            d.poly(Shaded3, &[(0.05, 0.13), (0.13, 0.13), (0.17, -0.07), (0.09, -0.09)]);
            d.blob(Shaded3, &[(-0.14, 0.17), (0.0, 0.13), (0.14, 0.17), (0.16, 0.12), (0.0, 0.08), (-0.16, 0.12)]);
            for y in [-0.02, -0.19, -0.29] {
                d.round(Plain, 0.0, y, 0.018);
            }
        }
        11 => {
            d.blob(Shaded3, &[(-0.36, -0.16), (-0.27, 0.14), (-0.06, 0.32), (0.18, 0.28), (0.36, 0.1), (0.44, -0.1), (0.34, -0.02), (0.36, -0.16), (0.0, -0.2)]);
            d.wire(&[(0.05, 0.22), (0.2, 0.1), (0.32, 0.04)]);
            d.round(Round, 0.43, -0.14, 0.08);
            d.blob(Plain, &[(-0.42, -0.16), (-0.45, -0.26), (-0.4, -0.33), (-0.2, -0.32), (0.0, -0.34), (0.2, -0.32), (0.4, -0.33), (0.45, -0.25), (0.41, -0.16), (0.2, -0.14), (0.0, -0.16), (-0.2, -0.14)]);
        }
        12 => {
            d.tube(&[(-0.38, -0.36), (0.0, -0.38), (0.36, -0.37), (0.49, -0.26), (0.44, -0.16), (0.38, -0.21)], 0.035);
            for x in [-0.22, 0.16] {
                d.bar(Plain, (x, -0.36), (x, -0.2), 0.03);
            }
            for (x, y, w) in [(-0.12, 0.05, 0.24), (0.1, 0.03, 0.2)] {
                gift(d, x, y, w);
            }
            d.blob(Shaded3, &[(-0.42, 0.3), (-0.47, 0.1), (-0.36, -0.16), (-0.12, -0.24), (0.2, -0.23), (0.38, -0.1), (0.42, 0.12), (0.3, 0.08), (0.12, 0.02), (-0.14, 0.03), (-0.28, 0.14), (-0.34, 0.32)]);
            d.wire(&[(-0.38, 0.12), (-0.27, -0.06), (-0.08, -0.12), (0.18, -0.12), (0.34, 0.0)]);
        }
        13 => {
            for (x, h) in [(-0.13, 0.42), (0.13, 0.42), (0.0, 0.6)] {
                d.candle(x, -0.3, 0.13, h, 0.17);
            }
            d.holly(-0.2, -0.3, 0.26);
            d.holly(0.2, -0.3, 0.26);
            d.holly(0.0, -0.35, 0.28);
        }
        14 => {
            d.round(Plain, 0.0, 0.1, 0.38);
            d.poly(Shaded3, &[(-0.16, -0.12), (0.12, -0.12), (0.065, 0.02), (0.09, 0.02), (0.04, 0.14), (0.06, 0.14), (-0.02, 0.32), (-0.1, 0.14), (-0.08, 0.14), (-0.13, 0.02), (-0.1, 0.02)]);
            d.slab(Plain, 0.14, -0.13, 0.13, 0.12);
            d.poly(Dark, &[(0.12, -0.01), (0.29, -0.01), (0.205, 0.08)]);
            d.blob(Plain, &[(-0.3, -0.14), (-0.1, -0.1), (0.1, -0.13), (0.3, -0.12), (0.24, -0.21), (0.0, -0.27), (-0.24, -0.21)]);
            for (x, y) in [(-0.24, 0.12), (0.16, 0.24), (-0.16, 0.3), (0.28, 0.1), (0.08, 0.38)] {
                d.round(Plain, x, y, 0.016);
            }
            d.vase(Shaded, 0.0, -0.5, &[(0.0, 0.36), (0.07, 0.36), (0.16, 0.29), (0.25, 0.27)]);
        }
        15 => {
            d.slab(Plain, 0.14, 0.14, 0.11, 0.22);
            d.poly(Plain, &[(-0.33, -0.42), (0.33, -0.42), (0.33, 0.04), (0.0, 0.33), (-0.33, 0.04)]);
            for f in BOTH {
                d.bar(Plain, (f * 0.42, -0.02), (-f * 0.04, 0.38), 0.07);
                for i in 0..4 {
                    d.round(Plain, f * (0.36 - 0.1 * i as f64), 0.02 + 0.087 * i as f64 + 0.01, 0.022);
                }
                d.slab(Dark, f * 0.21 - 0.05, -0.17, 0.1, 0.11);
                d.wire(&[(f * 0.13, -0.05), (f * 0.17, -0.02), (f * 0.21, -0.05), (f * 0.25, -0.02), (f * 0.29, -0.05)]);
            }
            d.vase(Shaded3, 0.0, -0.42, &[(0.0, 0.08), (0.17, 0.08), (0.25, 0.0)]);
            d.heart(Plain, 0.0, 0.1, 0.12, 0.0);
            d.blob(Plain, &[(-0.46, -0.44), (-0.2, -0.4), (0.0, -0.43), (0.2, -0.4), (0.46, -0.44), (0.3, -0.5), (-0.3, -0.5)]);
        }
        _ => {
            d.blob(Shaded3, &[(-0.2, -0.24), (-0.23, 0.05), (-0.2, 0.33), (-0.05, 0.48), (0.11, 0.43), (0.18, 0.25), (0.18, 0.1), (0.27, 0.14), (0.37, 0.1), (0.36, -0.02), (0.22, -0.12), (0.18, -0.24)]);
            d.blob(Plain, &[(-0.25, -0.24), (-0.26, -0.42), (-0.2, -0.47), (0.0, -0.46), (0.19, -0.47), (0.25, -0.42), (0.23, -0.24), (0.0, -0.22)]);
            d.star(Plain, -0.03, 0.12, 0.13, 6, 0.4);
        }
    }
}
fn antlers(d: &mut D, y: f64) {
    for f in BOTH {
        d.tube(&[(f * 0.07, y - 0.03), (f * 0.16, y + 0.12), (f * 0.3, y + 0.2), (f * 0.32, y + 0.35)], 0.034);
        d.tube(&[(f * 0.13, y + 0.08), (f * 0.11, y + 0.18), (f * 0.14, y + 0.28)], 0.028);
        d.tube(&[(f * 0.22, y + 0.165), (f * 0.22, y + 0.25), (f * 0.2, y + 0.33)], 0.028);
        d.tube(&[(f * 0.29, y + 0.19), (f * 0.39, y + 0.21), (f * 0.44, y + 0.3)], 0.028);
    }
}

fn egg(d: &mut D, x: f64, y: f64, h: f64, kind: u32) {
    let w = |t: f64| 0.76 * h * 0.5 * (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0).sqrt() * (1.12 - 0.27 * t);
    let e: Vec<(f64, f64)> = (0..=24).map(|i| (1.0 - (i as f64 / 24.0 * PI).cos()) / 2.0).map(|t| (t * h, w(t))).collect();
    d.vase(if kind == 9 { Shaded } else { Plain }, x, y - h / 2.0, &e);
    let across = |t: f64, f: &dyn Fn(f64) -> f64| -> Vec<(f64, f64)> { (0..=60).map(|i| -1.0 + i as f64 / 30.0).map(|u| (x + u * w(t), y - h / 2.0 + t * h + h * f(u) - h * 0.03 * (1.0 - u * u))).collect() };
    match kind {
        0 => {
            for (t, a) in [(0.2, 0.0), (0.28, 0.022), (0.42, 0.0), (0.58, 0.0), (0.7, 0.022), (0.79, 0.0)] {
                d.cord(&across(t, &|u| a * (u * 14.0).sin()));
            }
            for i in -3..=3 {
                let u = i as f64 / 3.8;
                d.round(Dark, x + u * w(0.5), y - h * 0.03 * (1.0 - u * u), h * 0.035);
            }
        }
        1 => {
            for t in [0.18, 0.4, 0.62, 0.82] {
                d.cord(&across(t, &|_| 0.0));
            }
            for t in [0.29, 0.51, 0.72] {
                d.cord(&across(t, &|u| 0.05 * ((u * 4.0).rem_euclid(1.0) * 2.0 - 1.0).abs() - 0.025));
            }
        }
        2 => {
            for (a, b, r) in [(0.0, 0.06, 0.16), (-0.2, -0.17, 0.1), (0.2, -0.2, 0.11), (0.02, -0.33, 0.07), (0.17, 0.27, 0.075), (-0.17, 0.24, 0.08)] {
                for i in 0..5 {
                    d.blade(Plain, x + a * h, y + b * h, i as f64 / 5.0 * TAU + a * 9.0, r * h, 0.6, 0.0);
                }
                d.round(Dark, x + a * h, y + b * h, r * h * 0.28);
            }
        }
        _ => {}
    }
}
fn easter(d: &mut D, n: u32) {
    match n {
        0..=2 => egg(d, 0.0, 0.0, 1.0, n),
        3 => {
            egg(d, -0.24, 0.02, 0.56, 1);
            egg(d, 0.24, 0.02, 0.56, 2);
            egg(d, 0.0, -0.06, 0.6, 0);
            for i in 0..15 {
                let x = -0.46 + i as f64 * 0.066;
                d.blade(Grain, x, -0.42, PI / 2.0 + 0.35 * ((i * 7 % 5) as f64 / 2.0 - 1.0), 0.17 + 0.03 * (i % 3) as f64, 0.2, 0.2);
            }
        }
        4 => {
            for f in BOTH {
                d.blade(Plain, f * 0.06, 0.16, PI / 2.0 - f * 0.17, 0.36, 0.34, -f * 0.2);
                d.blade(Dark, f * 0.065, 0.2, PI / 2.0 - f * 0.17, 0.25, 0.22, -f * 0.2);
            }
            d.oval(Plain, 0.0, -0.24, PI / 2.0, 0.48, 0.42);
            for f in BOTH {
                d.oval(Shaded3, f * 0.17, -0.45, 0.0, 0.2, 0.1);
            }
            d.blob(Plain, &[(0.0, 0.21), (0.13, 0.17), (0.19, 0.05), (0.13, -0.06), (0.0, -0.09), (-0.13, -0.06), (-0.19, 0.05), (-0.13, 0.17)]);
            d.eyes(0.0, 0.08, 0.075, 0.018);
            d.heart(Dark, 0.0, 0.03, 0.05, 0.0);
            d.wire(&[(-0.05, -0.02), (-0.02, -0.035), (0.0, 0.0), (0.02, -0.035), (0.05, -0.02)]);
            for f in BOTH {
                d.cord(&[(f * 0.09, 0.03), (f * 0.25, 0.05)]);
                d.cord(&[(f * 0.09, 0.005), (f * 0.25, -0.01)]);
            }
            egg(d, 0.0, -0.27, 0.27, 1);
            for f in BOTH {
                d.oval(Plain, f * 0.125, -0.2, PI / 2.0 + f * 0.6, 0.15, 0.08);
            }
        }
        5 => chick(d, 0.0, 0.0, 1.0, true),
        6 => {
            chick(d, 0.0, 0.12, 0.8, false);
            let top: Vec<(f64, f64)> = (0..=10).map(|i| (-0.36 + i as f64 * 0.072, if i % 2 == 0 { -0.02 } else { -0.11 })).collect();
            let mut v = top.clone();
            v.extend((1..24).map(|i| -(i as f64) / 24.0 * PI).map(|a| (0.36 * a.cos(), -0.05 + 0.44 * a.sin())));
            d.poly(Shaded3, &v);
        }
        7 => {
            d.tube(&[(-0.4, -0.08), (-0.34, 0.24), (0.0, 0.44), (0.34, 0.24), (0.4, -0.08)], 0.045);
            egg(d, -0.2, 0.0, 0.34, 1);
            egg(d, 0.2, 0.0, 0.34, 0);
            egg(d, 0.0, 0.03, 0.38, 2);
            d.poly(Cross, &[(-0.42, -0.08), (0.42, -0.08), (0.32, -0.44), (-0.32, -0.44)]);
            d.slab(Plain, -0.45, -0.11, 0.9, 0.06);
            d.bow(0.0, -0.12, 0.26);
        }
        _ => {
            for f in BOTH {
                d.blade(Plain, f * 0.06, 0.02, PI / 2.0 - f * 0.22, 0.48, 0.32, -f * 0.2);
                d.blade(Dark, f * 0.07, 0.1, PI / 2.0 - f * 0.22, 0.32, 0.2, -f * 0.2);
            }
            egg(d, 0.0, -0.2, 0.6, 9);
            d.bow(0.0, -0.14, 0.34);
        }
    }
}
fn chick(d: &mut D, x: f64, y: f64, k: f64, feet: bool) {
    let mut e = D { s: d.s, v: vec![] };
    if feet {
        for f in BOTH {
            e.cord(&[(f * 0.09, -0.36), (f * 0.09, -0.46)]);
            e.cord(&[(f * 0.09 - 0.06, -0.49), (f * 0.09, -0.45), (f * 0.09 + 0.06, -0.49)]);
        }
    }
    e.round(Round, 0.0, -0.13, 0.27);
    for a in [-0.35, 0.0, 0.35] {
        e.blade(Grain, 0.0, 0.33, PI / 2.0 + a, 0.12, 0.3, 0.0);
    }
    e.round(Plain, 0.0, 0.18, 0.19);
    e.eyes(0.0, 0.21, 0.08, 0.02);
    e.poly(Shaded3, &[(-0.05, 0.16), (0.0, 0.19), (0.05, 0.16), (0.0, 0.1)]);
    for f in BOTH {
        e.blade(Leaf, f * 0.2, -0.04, if f > 0.0 { -0.7 } else { PI + 0.7 }, 0.2, 0.55, 0.0);
    }
    d.put(e.v, k, 0.0, x, y);
}

fn swan(d: &mut D, f: f64) {
    let m = |v: V| v.iter().map(|q| (q.0 * f, q.1)).collect::<Vec<_>>();
    d.blob(Plain, &m(&[(0.06, -0.12), (0.2, 0.0), (0.38, 0.03), (0.49, 0.14), (0.46, -0.1), (0.34, -0.24), (0.14, -0.26), (0.05, -0.2)]));
    for (a, l) in [(0.55, 0.3), (0.3, 0.28), (0.05, 0.24)] {
        d.blade(Grain, f * 0.17, -0.13, if f > 0.0 { a } else { PI - a }, l, 0.34, f * 0.3);
    }
    d.tube(&m(&[(0.1, -0.19), (0.05, -0.05), (0.14, 0.08), (0.18, 0.2), (0.12, 0.29), (0.06, 0.27)]), 0.06);
    d.oval(Plain, f * 0.075, 0.265, if f > 0.0 { 0.35 } else { PI - 0.35 }, 0.11, 0.075);
    d.poly(Dark, &m(&[(0.03, 0.275), (0.035, 0.225), (-0.015, 0.22)]));
}
fn diamond(d: &mut D, x: f64, y: f64, w: f64) {
    let q = |a: f64, b: f64| (x + a * w, y + b * w);
    d.poly(Plain, &[q(-0.5, 0.18), q(-0.28, 0.4), q(0.28, 0.4), q(0.5, 0.18), q(0.0, -0.4)]);
    d.cord(&[q(-0.5, 0.18), q(0.5, 0.18)]);
    d.cord(&[q(-0.28, 0.4), q(-0.18, 0.18), q(0.0, 0.4), q(0.18, 0.18), q(0.28, 0.4)]);
    d.cord(&[q(-0.18, 0.18), q(0.0, -0.4), q(0.18, 0.18)]);
}
fn wedding(d: &mut D, n: u32) {
    match n {
        0 | 11 => {
            let c: &[(f64, f64)] = if n == 0 { &[(-0.18, -0.06), (0.18, -0.06)] } else { &[(0.0, -0.14)] };
            for (i, (x, y)) in c.iter().rev().enumerate() {
                let r = if n == 0 { 0.31 } else { 0.35 };
                let q = d.at(*x, *y);
                // It begins and ends below the first one.
                let a = if n == 0 && i == 0 { -2.19 } else { PI / 2.0 };
                {
                    let b = a + TAU;
                    d.v.push(ribbon((0..=70).map(|j| at_polar(q, a + (b - a) * j as f64 / 70.0, r * d.s)).collect(), (0.055 * d.s).max(1.4), (0.055 * d.s).max(1.4)));
                }
            }
            if n == 0 {
                diamond(d, -0.18, 0.33, 0.2);
            } else {
                diamond(d, 0.0, 0.32, 0.36);
            }
        }
        1 => {
            d.heart(Plain, -0.15, 0.06, 0.62, 0.25);
            d.heart(Shaded3, 0.19, -0.1, 0.5, -0.25);
        }
        2 => {
            d.bar(Plain, (-0.46, -0.27), (0.42, 0.24), 0.03);
            for i in 0..3 {
                let (x, y) = (-0.47 + 0.055 * i as f64, -0.276 + 0.032 * i as f64);
                for a in [2.75, -2.05 + 0.4] {
                    d.blade(Grain, x, y, a + 0.2, 0.11, 0.3, 0.0);
                }
            }
            d.poly(Dark, &[(0.5, 0.285), (0.4, 0.29), (0.45, 0.2)]);
            d.heart(Shaded3, 0.0, 0.0, 0.62, 0.0);
        }
        3 => {
            d.slab(Plain, -0.34, -0.44, 0.68, 0.25);
            d.slab(Plain, -0.23, -0.19, 0.46, 0.22);
            d.slab(Plain, -0.13, 0.03, 0.26, 0.2);
            for (w, y) in [(0.34, -0.19), (0.23, 0.03), (0.13, 0.23)] {
                let k = (w / 0.057) as usize;
                for i in 0..k {
                    let x = -w + (2.0 * w / k as f64) * (i as f64 + 0.5);
                    d.vase(Plain, x, y - 0.06, &[(0.0, 0.0), (0.015, 0.8 * w / k as f64), (0.06, 0.95 * w / k as f64)]);
                }
            }
            for (x, y) in [(-0.2, -0.35), (0.0, -0.35), (0.2, -0.35), (-0.1, -0.12), (0.1, -0.12)] {
                d.round(Dark, x, y, 0.028);
            }
            d.heart(Shaded3, 0.0, 0.34, 0.22, 0.0);
            d.vase(Plain, 0.0, -0.5, &[(0.0, 0.2), (0.03, 0.42), (0.06, 0.45)]);
        }
        4 => {
            d.tube(&[(-0.3, 0.14), (-0.3, 0.32), (-0.17, 0.45), (-0.04, 0.32), (-0.04, 0.14)], 0.055);
            d.heart(Shaded3, -0.17, 0.0, 0.62, 0.0);
            d.round(Dark, -0.17, 0.03, 0.05);
            d.poly(Dark, &[(-0.19, 0.02), (-0.15, 0.02), (-0.13, -0.1), (-0.21, -0.1)]);
            d.bar(Plain, (0.35, 0.16), (0.35, -0.36), 0.04);
            for y in [-0.33, -0.24] {
                d.slab(Plain, 0.37, y, 0.09, 0.045);
            }
            d.heart(Plain, 0.35, 0.25, 0.26, 0.0);
            d.heart(Plain, 0.35, 0.255, 0.11, 0.0);
        }
        5 => {
            d.slab(Plain, -0.47, -0.32, 0.94, 0.62);
            for f in BOTH {
                d.cord(&[(f * 0.47, -0.32), (f * 0.09, 0.02)]);
            }
            d.poly(Shaded3, &[(-0.47, 0.3), (0.47, 0.3), (0.05, -0.05), (-0.05, -0.05)]);
            d.heart(Plain, 0.0, 0.0, 0.24, 0.0);
        }
        6 => {
            for f in BOTH {
                d.wing(f * 0.12, 0.0, f, 0.38);
            }
            d.heart(Shaded3, 0.0, -0.02, 0.4, 0.0);
        }
        7 => {
            let v: Vec<(f64, f64)> = (0..=100).map(|i| 0.3 + i as f64 / 100.0 * TAU).map(|t| (0.47 * t.cos() / (1.0 + t.sin().powi(2)), 0.55 * t.sin() * t.cos() / (1.0 + t.sin().powi(2)))).collect();
            let l = d.pts(&v);
            d.v.push(ribbon(l[..52].to_vec(), 0.055 * d.s, 0.055 * d.s));
            d.v.push(ribbon(l[49..].to_vec(), 0.055 * d.s, 0.055 * d.s));
            d.heart(Shaded3, 0.0, 0.01, 0.26, 0.0);
        }
        8 => {
            for f in BOTH {
                d.blob(Shaded3, &[(f * 0.05, 0.05), (f * 0.25, 0.17), (f * 0.44, 0.21), (f * 0.48, 0.0), (f * 0.44, -0.21), (f * 0.25, -0.17), (f * 0.05, -0.05)]);
                d.wire(&[(f * 0.1, 0.02), (f * 0.2, 0.05), (f * 0.32, 0.06)]);
                d.wire(&[(f * 0.1, -0.02), (f * 0.2, -0.05), (f * 0.32, -0.06)]);
            }
            d.blob(Plain, &[(-0.07, 0.08), (0.07, 0.08), (0.08, 0.0), (0.07, -0.08), (-0.07, -0.08), (-0.08, 0.0)]);
        }
        9 => d.bow(0.0, 0.1, 0.96),
        10 => diamond(d, 0.0, 0.0, 1.0),
        12 => {
            d.wire(&[(0.0, -0.16), (0.04, -0.28), (-0.03, -0.38), (0.02, -0.5)]);
            d.poly(Plain, &[(-0.035, -0.2), (0.035, -0.2), (0.0, -0.13)]);
            d.heart(Shaded3, 0.0, 0.17, 0.66, 0.0);
            d.arc(-0.13, 0.27, 0.12, PI * 0.55, PI * 1.1);
        }
        13 => {
            swan(d, 1.0);
            swan(d, -1.0);
            waves(d, -0.29, 0.46);
            waves(d, -0.35, 0.3);
        }
        _ => {
            d.heart(Plain, 0.0, 0.0, 1.0, 0.0);
            d.heart(Shaded3, 0.0, 0.0, 0.84, 0.0);
        }
    }
}

fn wheel(d: &mut D, x: f64, y: f64, r: f64, spokes: usize) {
    d.round(Plain, x, y, r);
    d.round(Plain, x, y, r * 0.8);
    for i in 0..spokes {
        let a = i as f64 / spokes as f64 * TAU + 0.3;
        d.cord(&[(x + r * 0.25 * a.cos(), y + r * 0.25 * a.sin()), (x + r * 0.76 * a.cos(), y + r * 0.76 * a.sin())]);
    }
    d.round(Dark, x, y, r * 0.2);
}
fn baby(d: &mut D, n: u32) {
    match n {
        0 => {
            d.tube(&[(0.3, 0.02), (0.42, 0.1), (0.5, 0.13)], 0.03);
            for f in BOTH {
                d.bar(Plain, (f * 0.2, -0.36), (-f * 0.14, -0.14), 0.028);
            }
            let (c, r) = (d.at(-0.02, 0.05), 0.4 * d.s);
            let fan = |a: f64, b: f64| std::iter::once(c).chain((0..=20).map(|i| at_polar(c, a + (b - a) * i as f64 / 20.0, r))).collect::<Vec<_>>();
            for i in 0..4 {
                d.v.push(obj(if i % 2 == 0 { Plain } else { Shaded3 }, fan(PI / 2.0 + i as f64 * PI / 8.0, PI / 2.0 + (i + 1) as f64 * PI / 8.0)));
            }
            d.v.push(obj(Shaded3, { let mut v: Vec<P> = (0..=40).map(|i| at_polar(c, PI + PI * i as f64 / 40.0, r)).collect(); v.iter_mut().for_each(|q| q.y = c.y + (q.y - c.y) * 0.62); v }));
            d.slab(Plain, -0.44, 0.02, 0.84, 0.05);
            for f in BOTH {
                wheel(d, f * 0.23, -0.37, 0.13, 6);
            }
            d.heart(Plain, 0.0, -0.08, 0.13, 0.0);
        }
        1 => {
            d.vase(Plain, 0.0, 0.29, &[(0.0, 0.14), (0.04, 0.12), (0.09, 0.055), (0.16, 0.055), (0.2, 0.03), (0.21, 0.0)]);
            d.slab(Dark, -0.17, 0.2, 0.34, 0.1);
            d.vase(Plain, 0.0, -0.5, &[(0.0, 0.17), (0.03, 0.21), (0.3, 0.2), (0.55, 0.2), (0.66, 0.15), (0.7, 0.15)]);
            d.poly(Shaded3, &[(-0.175, -0.47), (0.175, -0.47), (0.165, -0.02), (-0.165, -0.02)]);
            for (i, y) in [-0.38, -0.29, -0.2, -0.11].into_iter().enumerate() {
                d.cord(&[(-0.165, y), (if i % 2 == 0 { -0.05 } else { -0.09 }, y)]);
            }
        }
        2 => {
            d.bar(Shaded3, (0.12, -0.12), (0.3, -0.34), 0.07);
            d.round(Plain, 0.35, -0.4, 0.1);
            d.round(Plain, 0.35, -0.4, 0.05);
            d.round(Round, -0.12, 0.14, 0.32);
            d.bar(Plain, (-0.34, -0.12), (0.13, 0.36), 0.1);
            for (x, y) in [(-0.21, 0.02), (-0.105, 0.125), (0.0, 0.23)] {
                d.star(Plain, x, y, 0.035, 5, 0.5);
            }
        }
        3 => {
            d.round(Plain, 0.0, -0.26, 0.2);
            d.round(Plain, 0.0, -0.26, 0.145);
            d.vase(Plain, 0.0, 0.05, &[(0.0, 0.06), (0.12, 0.08), (0.28, 0.13), (0.4, 0.07), (0.43, 0.0)]);
            d.blob(Shaded3, &[(-0.38, 0.05), (-0.3, 0.13), (0.0, 0.08), (0.3, 0.13), (0.38, 0.05), (0.3, -0.13), (0.0, -0.09), (-0.3, -0.13)]);
            d.slab(Plain, -0.08, -0.09, 0.16, 0.1);
        }
        4 => {
            for f in BOTH {
                let x = f * 0.23;
                d.blob(Shaded3, &[(x - f * 0.12, 0.12), (x + f * 0.02, 0.18), (x + f * 0.13, 0.08), (x + f * 0.1, -0.1), (x + f * 0.1, -0.28), (x, -0.4), (x - f * 0.1, -0.3), (x - f * 0.07, -0.1)]);
                for (i, r) in [0.062, 0.045, 0.04, 0.035, 0.03].into_iter().enumerate() {
                    let t = i as f64;
                    d.round(Plain, x + f * (-0.12 + 0.072 * t), 0.26 - 0.012 * t * t + if i == 0 { -0.01 } else { 0.015 }, r);
                }
            }
        }
        5 => {
            for f in BOTH {
                d.oval(Shaded3, f * 0.2, -0.38, if f > 0.0 { -0.5 } else { PI + 0.5 }, 0.28, 0.17);
                d.oval(Shaded3, f * 0.24, -0.08, if f > 0.0 { -0.6 } else { PI + 0.6 }, 0.26, 0.13);
            }
            d.oval(Plain, 0.0, -0.2, PI / 2.0, 0.44, 0.4);
            d.oval(Plain, 0.0, -0.21, PI / 2.0, 0.27, 0.24);
            for f in BOTH {
                d.round(Shaded3, f * 0.19, 0.39, 0.09);
                d.round(Plain, f * 0.19, 0.39, 0.045);
                d.round(Plain, f * 0.27, -0.44, 0.045);
            }
            d.oval(Plain, 0.0, 0.23, 0.0, 0.48, 0.42);
            d.oval(Plain, 0.0, 0.16, 0.0, 0.21, 0.16);
            d.eyes(0.0, 0.28, 0.1, 0.02);
            d.oval(Dark, 0.0, 0.195, 0.0, 0.08, 0.05);
            d.wire(&[(-0.05, 0.125), (0.0, 0.105), (0.05, 0.125)]);
            d.bow(0.0, 0.01, 0.2);
        }
        6 => {
            for (x, y, k) in [(-0.24, -0.46, 0), (0.24, -0.46, 1), (0.0, 0.02, 2)] {
                d.slab(Plain, x - 0.22, y, 0.44, 0.44);
                d.slab(if k == 2 { Plain } else { Shaded3 }, x - 0.17, y + 0.05, 0.34, 0.34);
                match k {
                    0 => d.star(Plain, x, y + 0.21, 0.13, 5, 0.45),
                    1 => d.heart(Plain, x, y + 0.22, 0.22, 0.0),
                    _ => d.put(of(baby, 8, d.s), 0.27, 0.0, x, y + 0.22),
                }
            }
        }
        7 => {
            d.blob(Shaded3, &[(-0.13, 0.4), (-0.24, 0.38), (-0.46, 0.2), (-0.36, 0.06), (-0.24, 0.12), (-0.24, -0.15), (-0.22, -0.32), (-0.08, -0.46), (0.08, -0.46), (0.22, -0.32), (0.24, -0.15), (0.24, 0.12), (0.36, 0.06), (0.46, 0.2), (0.24, 0.38), (0.13, 0.4), (0.0, 0.31)]);
            d.wire(&[(-0.15, 0.36), (0.0, 0.26), (0.15, 0.36)]);
            d.heart(Plain, 0.0, 0.03, 0.2, 0.0);
            for x in [-0.045, 0.0, 0.045] {
                d.round(Plain, x, -0.4, 0.013);
            }
            for f in BOTH {
                d.wire(&[(f * 0.235, -0.18), (f * 0.14, -0.26), (f * 0.07, -0.42)]);
            }
        }
        8 => {
            d.blob(Shaded3, &[(-0.27, -0.05), (-0.1, 0.02), (0.14, 0.0), (0.32, 0.06), (0.47, 0.18), (0.45, -0.1), (0.3, -0.33), (0.0, -0.39), (-0.25, -0.33), (-0.35, -0.18)]);
            d.round(Plain, -0.17, 0.19, 0.22);
            d.blob(Dark, &[(-0.36, 0.22), (-0.5, 0.19), (-0.48, 0.1), (-0.36, 0.1)]);
            d.round(Plain, -0.22, 0.25, 0.028);
            d.blade(Leaf, 0.0, -0.14, 0.1, 0.32, 0.5, 0.5);
        }
        9 => {
            d.slab(Plain, -0.025, 0.24, 0.05, 0.18);
            d.round(Round, 0.0, 0.44, 0.06);
            d.vase(Plain, 0.0, -0.46, &[(0.0, 0.0), (0.06, 0.04), (0.16, 0.1), (0.34, 0.37), (0.47, 0.42), (0.6, 0.28), (0.72, 0.05)]);
            for (y, w) in [(-0.08, 0.4), (0.03, 0.415), (0.13, 0.29)] {
                d.wire(&[(-w, y), (0.0, y - 0.07), (w, y)]);
            }
            for i in -3..=3 {
                let x = i as f64 * 0.11;
                d.round(Dark, x, -0.09 + 0.38 * x * x, 0.025);
            }
        }
        _ => {
            crescent(d, 0.02, 0.0, 0.48, 0.22);
            d.wire(&[(-0.31, 0.06), (-0.26, 0.02), (-0.21, 0.05)]);
            d.wire(&[(-0.27, -0.13), (-0.23, -0.16), (-0.2, -0.13)]);
            for (x, y, r) in [(0.2, 0.12, 0.11), (0.33, -0.12, 0.07), (0.1, -0.12, 0.06)] {
                d.star(Plain, x, y, r, 5, 0.48);
            }
        }
    }
}

fn halloween(d: &mut D, n: u32) {
    match n {
        0 => {
            d.tube(&[(0.0, 0.28), (0.02, 0.4), (0.09, 0.48)], 0.08);
            for (x, w) in [(-0.33, 0.32), (0.33, 0.32), (-0.18, 0.36), (0.18, 0.36), (0.0, 0.34)] {
                d.oval(Plain, x, -0.06, PI / 2.0, 0.76 - 0.3 * f64::abs(x), w);
            }
            for f in BOTH {
                d.poly(Dark, &[(f * 0.08, 0.02), (f * 0.29, 0.02), (f * 0.2, 0.17)]);
            }
            d.poly(Dark, &[(-0.05, -0.08), (0.05, -0.08), (0.0, 0.0)]);
            d.poly(Dark, &[(-0.33, -0.1), (-0.2, -0.16), (-0.17, -0.12), (-0.1, -0.19), (0.0, -0.2), (0.05, -0.14), (0.1, -0.19), (0.2, -0.16), (0.33, -0.1), (0.24, -0.27), (0.12, -0.33), (0.08, -0.28), (0.02, -0.35), (-0.12, -0.33), (-0.24, -0.27)]);
        }
        1 => {
            d.blob(Shaded3, &[(0.0, 0.48), (0.2, 0.38), (0.27, 0.12), (0.4, 0.1), (0.42, 0.0), (0.28, -0.06), (0.3, -0.3), (0.36, -0.46), (0.22, -0.4), (0.12, -0.48), (0.0, -0.4), (-0.12, -0.48), (-0.22, -0.4), (-0.36, -0.46), (-0.3, -0.3), (-0.28, -0.06), (-0.42, 0.0), (-0.4, 0.1), (-0.27, 0.12), (-0.2, 0.38)]);
            for f in BOTH {
                d.oval(Dark, f * 0.09, 0.22, PI / 2.0, 0.13, 0.08);
            }
            d.oval(Dark, 0.0, 0.05, PI / 2.0, 0.14, 0.11);
        }
        2 => bat(d),
        3 => {
            let c = d.at(-0.48, 0.48);
            let k = 7;
            let ang = |i: usize| -PI / 2.0 * i as f64 / (k - 1) as f64;
            for i in 0..k {
                let r = if i == 0 || i == k - 1 { 0.98 } else { 0.92 + 0.06 * (i % 2) as f64 };
                let e = at_polar(c, ang(i), r * d.s);
                d.v.push(thread(vec![c, e]));
            }
            for j in 1..=6 {
                let r = 0.145 * j as f64 * d.s;
                for i in 0..k - 1 {
                    let (a, b) = (at_polar(c, ang(i), r), at_polar(c, ang(i + 1), r));
                    let m = at_polar(c, (ang(i) + ang(i + 1)) / 2.0, r * 0.88);
                    d.v.push(thread(bezier(a, a.lerp(m, 0.7), b.lerp(m, 0.7), b)));
                }
            }
        }
        4 => {
            d.cord(&[(0.0, 0.2), (0.0, 0.5)]);
            for f in BOTH {
                for (a, b, c) in [((0.28, 0.24), (0.42, 0.1), 0.05), ((0.32, 0.1), (0.48, -0.08), 0.02), ((0.31, -0.06), (0.44, -0.28), -0.02), ((0.24, -0.14), (0.32, -0.42), -0.05)] {
                    d.wire(&[(f * 0.06, c), (f * a.0, a.1), (f * b.0, b.1)]);
                }
            }
            d.oval(Dark, 0.0, -0.17, PI / 2.0, 0.4, 0.32);
            d.round(Plain, 0.0, 0.08, 0.1);
            d.eyes(0.0, 0.1, 0.04, 0.02);
            d.blob(Plain, &[(0.0, -0.12), (0.05, -0.05), (0.0, -0.18), (0.05, -0.3), (-0.05, -0.3), (0.0, -0.18), (-0.05, -0.05)]);
        }
        5 => hat(d, 0.0, 0.0, 1.0),
        6 => {
            for (x, y, r) in [(-0.17, 0.27, 0.06), (0.05, 0.36, 0.08), (0.2, 0.25, 0.05), (-0.08, 0.45, 0.04), (0.17, 0.46, 0.035)] {
                d.round(Plain, x, y, r);
            }
            for x in [-0.22, 0.22] {
                d.bar(Dark, (x, -0.38), (x * 1.25, -0.5), 0.07);
            }
            d.vase(Shaded, 0.0, -0.44, &[(0.0, 0.16), (0.08, 0.32), (0.25, 0.41), (0.42, 0.36), (0.52, 0.29)]);
            d.oval(Plain, 0.0, 0.1, 0.0, 0.72, 0.16);
            d.oval(Dark, 0.0, 0.1, 0.0, 0.56, 0.09);
            for f in BOTH {
                d.round(Plain, f * 0.42, -0.08, 0.07);
            }
        }
        7 => {
            d.vase(Shaded, 0.02, -0.42, &[(0.0, 0.27), (0.5, 0.27), (0.72, 0.21), (0.84, 0.09), (0.87, 0.0)]);
            d.cross(Plain, 0.02, 0.2, 0.26, 0.05);
            for (y, w) in [(-0.02, 0.17), (-0.1, 0.13), (-0.18, 0.16)] {
                d.cord(&[(0.02 - w, y), (0.02 + w, y)]);
            }
            for i in 0..14 {
                d.blade(Grain, -0.45 + i as f64 * 0.069, -0.47, PI / 2.0 + 0.4 * ((i * 7 % 5) as f64 / 2.0 - 1.0), 0.13 + 0.03 * (i % 3) as f64, 0.22, 0.2);
            }
        }
        8 => {
            d.tube(&[(0.2, -0.36), (0.42, -0.3), (0.44, -0.08), (0.34, 0.08), (0.42, 0.18)], 0.06);
            d.blob(Dark, &[(-0.16, 0.0), (0.0, 0.08), (0.12, 0.06), (0.25, -0.1), (0.29, -0.32), (0.22, -0.46), (-0.18, -0.46), (-0.2, -0.3)]);
            cat_head(d, -0.08, 0.18, 0.21, Dark);
        }
        9 => {
            d.blob(Plain, &[(0.0, 0.48), (0.26, 0.4), (0.38, 0.16), (0.34, -0.06), (0.2, -0.17), (0.19, -0.3), (0.0, -0.33), (-0.19, -0.3), (-0.2, -0.17), (-0.34, -0.06), (-0.38, 0.16), (-0.26, 0.4)]);
            for f in BOTH {
                d.blob(Dark, &[(f * 0.06, 0.05), (f * 0.14, 0.14), (f * 0.26, 0.1), (f * 0.27, -0.02), (f * 0.16, -0.08), (f * 0.08, -0.05)]);
            }
            d.poly(Dark, &[(-0.045, -0.15), (0.0, -0.06), (0.045, -0.15), (0.0, -0.13)]);
            d.blob(Plain, &[(-0.17, -0.22), (0.0, -0.25), (0.17, -0.22), (0.16, -0.4), (0.0, -0.48), (-0.16, -0.4)]);
            for x in [-0.09, -0.03, 0.03, 0.09] {
                d.cord(&[(x, -0.25), (x, -0.36)]);
            }
            d.cord(&[(-0.13, -0.305), (0.13, -0.305)]);
        }
        10 => {
            d.bar(Plain, (0.46, 0.42), (-0.14, -0.13), 0.045);
            for i in 0..9 {
                d.blade(Grain, -0.12, -0.1, 3.88 + (i as f64 - 4.0) * 0.1, 0.44 - 0.012 * ((i as f64) - 4.0).powi(2), 0.12, 0.0);
            }
            d.bar(Dark, (-0.22, -0.09), (-0.09, -0.24), 0.05);
        }
        _ => {
            crescent(d, 0.3, 0.33, 0.13, 0.05);
            d.slab(Shaded3, -0.32, -0.45, 0.64, 0.42);
            d.poly(Dark, &[(-0.38, -0.03), (0.38, -0.03), (0.25, 0.16), (-0.25, 0.16)]);
            d.slab(Plain, -0.11, -0.45, 0.22, 0.68);
            d.poly(Dark, &[(-0.17, 0.23), (0.17, 0.23), (0.02, 0.5), (0.0, 0.5)]);
            d.vase(Dark, 0.0, -0.45, &[(0.0, 0.055), (0.13, 0.055), (0.19, 0.0)]);
            d.round(Plain, 0.0, 0.1, 0.055);
            d.cord(&[(-0.055, 0.1), (0.055, 0.1)]);
            for x in [-0.21, 0.21] {
                d.slab(Plain, x - 0.05, -0.27, 0.1, 0.14);
                d.cord(&[(x, -0.27), (x, -0.13)]);
            }
            for i in 0..15 {
                let x = -0.47 + i as f64 * 0.067;
                if x.abs() > 0.1 {
                    d.slab(Plain, x - 0.013, -0.5, 0.026, 0.12);
                }
            }
        }
    }
}
fn bat(d: &mut D) {
    for f in BOTH {
        d.poly(Shaded3, &smooth(&[p(0.04, 0.03), p(0.12, 0.1), p(0.22, 0.2)], false).iter().chain(&smooth(&[p(0.22, 0.2), p(0.38, 0.14), p(0.5, -0.05)], false)).chain(&smooth(&[p(0.5, -0.05), p(0.42, 0.0), p(0.35, -0.08)], false)).chain(&smooth(&[p(0.35, -0.08), p(0.28, -0.02), p(0.2, -0.13)], false)).chain(&smooth(&[p(0.2, -0.13), p(0.14, -0.06), p(0.05, -0.1)], false)).map(|q| (f * q.x, q.y)).collect::<Vec<_>>());
        for e in [(0.35, -0.07), (0.2, -0.12)] {
            d.wire(&[(f * 0.22, 0.18), (f * (0.02 + (0.22 + e.0) / 2.0), 0.05), (f * e.0, e.1)]);
        }
    }
    d.oval(Dark, 0.0, -0.03, PI / 2.0, 0.28, 0.13);
    for f in BOTH {
        d.poly(Plain, &[(f * 0.02, 0.17), (f * 0.085, 0.12), (f * 0.075, 0.25)]);
    }
    d.round(Plain, 0.0, 0.12, 0.085);
    d.eyes(0.0, 0.13, 0.035, 0.014);
}
fn hat(d: &mut D, x: f64, y: f64, k: f64) {
    let mut e = D { s: d.s, v: vec![] };
    e.oval(Plain, 0.0, -0.3, 0.0, 1.0, 0.26);
    e.blob(Shaded3, &[(-0.27, -0.28), (-0.18, 0.0), (-0.08, 0.26), (0.06, 0.4), (0.27, 0.45), (0.15, 0.32), (0.12, 0.16), (0.18, -0.06), (0.27, -0.28), (0.0, -0.35)]);
    e.poly(Dark, &[(-0.275, -0.29), (-0.14, -0.33), (0.0, -0.345), (0.14, -0.33), (0.275, -0.29), (0.235, -0.18), (0.12, -0.215), (0.0, -0.225), (-0.12, -0.215), (-0.24, -0.18)]);
    e.slab(Plain, -0.08, -0.35, 0.16, 0.15);
    e.slab(Plain, -0.04, -0.31, 0.08, 0.07);
    d.put(e.v, k, 0.0, x, y);
}
fn cat_head(d: &mut D, x: f64, y: f64, r: f64, l: Look) {
    for f in BOTH {
        d.poly(l, &[(x + f * r * 0.15, y + r * 0.7), (x + f * r * 0.95, y + r * 0.2), (x + f * r * 0.85, y + r * 1.45)]);
    }
    d.oval(if l == Dark { Shaded3 } else { Plain }, x, y, 0.0, r * 2.2, r * 1.85);
    for f in BOTH {
        d.oval(Plain, x + f * r * 0.42, y + r * 0.12, PI / 2.0, r * 0.4, r * 0.28);
    }
    d.poly(Plain, &[(x - r * 0.12, y - r * 0.2), (x + r * 0.12, y - r * 0.2), (x, y - r * 0.36)]);
    d.wire(&[(x - r * 0.28, y - r * 0.55), (x - r * 0.12, y - r * 0.6), (x, y - r * 0.4), (x + r * 0.12, y - r * 0.6), (x + r * 0.28, y - r * 0.55)]);
    for f in BOTH {
        for (a, b) in [(-0.18, 0.0), (-0.38, -0.42)] {
            d.cord(&[(x + f * r * 0.55, y + a * r), (x + f * r * 1.5, y + b * r)]);
        }
    }
}

fn party(d: &mut D, n: u32) {
    match n {
        0 => {
            for x in [-0.18, 0.0, 0.18] {
                d.candle(x, 0.08, 0.045, 0.2, 0.15);
            }
            d.vase(Shaded, 0.0, -0.4, &[(0.0, 0.38), (0.02, 0.38), (0.24, 0.38), (0.26, 0.38)]);
            d.slab(Plain, -0.27, -0.14, 0.54, 0.24);
            for (w, y) in [(0.38, -0.14), (0.27, 0.1)] {
                let k = (w / 0.05) as usize;
                let mut v = vec![(-w, y), (w, y)];
                v.extend((0..=60).map(|i| i as f64 / 60.0).map(|t| (w - 2.0 * w * t, y - 0.055 - 0.035 * (t * PI * k as f64).sin().abs())));
                d.poly(Plain, &v);
            }
            d.oval(Plain, 0.0, -0.42, 0.0, 1.0, 0.1);
            d.slab(Plain, -0.38, -0.42, 0.76, 0.03);
            for x in [-0.25, -0.08, 0.08, 0.25] {
                d.round(Dark, x, -0.33, 0.026);
            }
        }
        1 => {
            for (x, y, a) in [(-0.22, 0.12, 0.1), (0.24, 0.1, -0.1), (0.0, 0.22, 0.0)] {
                d.wire(&[(x + a * 0.5, y - 0.25), (x * 0.5, -0.2), (0.0, -0.42)]);
                d.poly(Plain, &[(x - 0.03, y - 0.27), (x + 0.03, y - 0.27), (x, y - 0.21)]);
                d.vase(Shaded, x, y - 0.235, &[(0.0, 0.0), (0.05, 0.08), (0.2, 0.18), (0.36, 0.17), (0.46, 0.08), (0.48, 0.0)]);
            }
            d.bow(0.0, -0.4, 0.2);
        }
        2 => {
            d.poly(Plain, &[(-0.3, -0.4), (0.3, -0.4), (0.0, 0.34)]);
            for (a, b) in [(0.0, 0.13), (0.3, 0.43), (0.62, 0.76)] {
                let w = |t: f64| 0.3 * (1.0 - t);
                d.poly(Dark, &[(-w(a), -0.4 + a * 0.74), (w(a + 0.06), -0.4 + (a + 0.06) * 0.74), (w(b + 0.06), -0.4 + (b + 0.06) * 0.74), (-w(b), -0.4 + b * 0.74)]);
            }
            for i in 0..9 {
                d.blade(Grain, 0.0, 0.34, i as f64 / 9.0 * TAU, 0.14, 0.3, 0.0);
            }
            d.vase(Plain, 0.0, -0.46, &[(0.0, 0.33), (0.03, 0.35), (0.07, 0.33)]);
        }
        3 => {
            for f in BOTH {
                d.tube(&[(f * 0.24, 0.32), (f * 0.42, 0.34), (f * 0.42, 0.12), (f * 0.16, 0.0)], 0.045);
            }
            d.vase(Shaded, 0.0, -0.32, &[(0.0, 0.09), (0.08, 0.045), (0.2, 0.05)]);
            d.vase(Shaded, 0.0, -0.13, &[(0.0, 0.05), (0.1, 0.17), (0.3, 0.26), (0.56, 0.28)]);
            d.oval(Plain, 0.0, 0.43, 0.0, 0.56, 0.08);
            d.star(Plain, 0.0, 0.2, 0.13, 5, 0.45);
            d.slab(Dark, -0.2, -0.5, 0.4, 0.18);
            d.slab(Plain, -0.11, -0.46, 0.22, 0.09);
        }
        4 => {
            for f in BOTH {
                d.poly(Shaded3, &[(f * 0.03, 0.0), (f * 0.16, 0.0), (f * 0.32, 0.5), (f * 0.14, 0.5)]);
            }
            d.round(Plain, 0.0, -0.2, 0.3);
            d.round(Plain, 0.0, -0.2, 0.245);
            d.star(Shaded3, 0.0, -0.2, 0.18, 5, 0.45);
        }
        5 => {
            d.poly(Dark, &[(-0.24, 0.0), (0.24, 0.0), (0.24, -0.24), (0.1, -0.3), (-0.1, -0.3), (-0.24, -0.24)]);
            d.poly(Shaded3, &[(-0.5, 0.1), (0.0, -0.1), (0.5, 0.1), (0.0, 0.3)]);
            d.wire(&[(0.0, 0.1), (0.2, 0.06), (0.36, 0.0), (0.37, -0.18)]);
            d.round(Plain, 0.0, 0.1, 0.025);
            d.vase(Plain, 0.37, -0.36, &[(0.0, 0.055), (0.1, 0.04), (0.17, 0.02), (0.19, 0.0)]);
        }
        6 => {
            let mut e = D { s: d.s, v: vec![] };
            e.slab(Plain, -0.4, -0.12, 0.8, 0.24);
            for f in BOTH {
                e.oval(Plain, f * 0.4, 0.0, PI / 2.0, 0.28, 0.13);
                e.oval(Plain, f * 0.4, 0.0, PI / 2.0, 0.13, 0.055);
            }
            e.slab(Dark, -0.07, -0.125, 0.14, 0.25);
            d.put(e.v, 1.0, 0.35, 0.0, 0.0);
            for f in BOTH {
                d.poly(Shaded3, &[(f * 0.01, 0.0), (f * 0.08, -0.02), (f * 0.17, -0.32), (f * 0.09, -0.28), (f * 0.04, -0.35)]);
            }
            d.round(Plain, 0.0, 0.0, 0.1);
            d.star(Plain, 0.0, 0.0, 0.06, 5, 0.5);
        }
        7 => {
            crown(d);
            d.round(Round, 0.0, 0.34, 0.05);
        }
        8 => {
            for (x, y, r, k) in [(-0.14, 0.12, 0.34, 16), (0.28, -0.05, 0.21, 12), (0.24, 0.33, 0.15, 10)] {
                for i in 0..k {
                    let a = i as f64 / k as f64 * TAU;
                    let (q, w) = if i % 2 == 0 { (0.3, 1.0) } else { (0.45, 0.78) };
                    d.cord(&[(x + r * q * a.cos(), y + r * q * a.sin()), (x + r * w * 0.88 * a.cos(), y + r * w * 0.88 * a.sin())]);
                    if i % 2 == 0 {
                        d.round(Plain, x + r * a.cos(), y + r * a.sin(), 0.016);
                    }
                }
                d.star(Plain, x, y, r * 0.18, 5, 0.5);
            }
            d.wire(&[(-0.14, -0.26), (-0.11, -0.38), (-0.02, -0.5)]);
            d.wire(&[(0.27, -0.3), (0.2, -0.42), (0.08, -0.5)]);
        }
        9 => {
            for row in 0..2 {
                let (y0, n) = (0.22 - 0.4 * row as f64, 5);
                let at = |t: f64| (-0.5 + t, y0 - 0.35 * t * (1.0 - t));
                for i in 0..n {
                    let (a, b) = (at((i as f64 + 0.1) / n as f64), at((i as f64 + 0.9) / n as f64));
                    let c = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 - 0.21);
                    d.poly(if (i + row) % 2 == 0 { Shaded3 } else { Plain }, &[a, b, c]);
                }
                let v: Vec<(f64, f64)> = (0..=30).map(|i| at(i as f64 / 30.0)).map(|q| (q.0, q.1 + 0.02)).collect();
                d.cord(&v);
            }
        }
        10 => {
            d.tube(&[(0.02, -0.02), (0.05, -0.25), (0.17, -0.47)], 0.03);
            for i in 0..4 {
                let a = PI / 4.0 + i as f64 * PI / 2.0;
                d.heart(Shaded3, 0.2 * a.cos(), 0.08 + 0.2 * a.sin(), 0.36, a + PI / 2.0 + PI);
                d.cord(&[(0.05 * a.cos(), 0.08 + 0.05 * a.sin()), (0.24 * a.cos(), 0.08 + 0.24 * a.sin())]);
            }
        }
        _ => {
            let c = d.at(0.0, 0.08);
            let ring = |r: f64, q: f64| (0..=60).map(|i| -0.95 + (PI + 1.9) * i as f64 / 60.0).map(|a| { let u = at_polar(p(0.0, 0.0), a, r * d.s); c + p(u.x * q, u.y) }).collect::<Vec<_>>();
            let (a, mut b) = (ring(0.42, 1.0), ring(0.26, 0.95));
            b.reverse();
            let v = [a, b].concat();
            d.v.push(obj(Shaded3, v));
            for i in 0..7 {
                let a = -0.6 + (PI + 1.2) * i as f64 / 6.0;
                d.round(Plain, 0.34 * a.cos(), 0.08 + 0.34 * a.sin(), 0.022);
            }
            for f in BOTH {
                d.bar(Plain, (f * 0.13, -0.3), (f * 0.33, -0.22), 0.08);
            }
        }
    }
}

fn face(d: &mut D, y: f64, w: f64, nose: f64) {
    d.oval(Dark, 0.0, y, 0.0, nose, nose * 0.66);
    d.cord(&[(0.0, y - nose * 0.33), (0.0, y - nose * 0.75)]);
    d.wire(&[(-w, y - nose * 0.75), (-w * 0.5, y - nose * 1.05), (0.0, y - nose * 0.75), (w * 0.5, y - nose * 1.05), (w, y - nose * 0.75)]);
}
fn wildlife(d: &mut D, n: u32) {
    match n {
        0 => {
            d.tube(&[(0.16, -0.42), (0.38, -0.4), (0.42, -0.24), (0.34, -0.16)], 0.06);
            d.blob(Shaded3, &[(-0.13, 0.04), (0.0, 0.1), (0.13, 0.04), (0.22, -0.2), (0.2, -0.45), (0.0, -0.48), (-0.2, -0.45), (-0.22, -0.2)]);
            for f in BOTH {
                d.oval(Plain, f * 0.075, -0.45, 0.0, 0.13, 0.07);
            }
            d.cord(&[(0.0, -0.2), (0.0, -0.42)]);
            cat_head(d, 0.0, 0.18, 0.19, Plain);
        }
        1 => cat_head(d, 0.0, -0.08, 0.36, Plain),
        2 => {
            d.blob(Plain, &[(0.0, 0.4), (0.22, 0.34), (0.29, 0.1), (0.24, -0.14), (0.15, -0.32), (0.0, -0.38), (-0.15, -0.32), (-0.24, -0.14), (-0.29, 0.1), (-0.22, 0.34)]);
            for f in BOTH {
                d.blob(Dark, &[(f * 0.17, 0.38), (f * 0.33, 0.34), (f * 0.42, 0.08), (f * 0.4, -0.14), (f * 0.31, -0.13), (f * 0.25, 0.1)]);
            }
            d.blob(Plain, &[(0.0, 0.02), (0.1, -0.02), (0.17, -0.14), (0.12, -0.27), (0.0, -0.25), (-0.12, -0.27), (-0.17, -0.14), (-0.1, -0.02)]);
            d.blob(Plain, &[(-0.055, -0.23), (0.055, -0.23), (0.05, -0.36), (0.0, -0.41), (-0.05, -0.36)]);
            d.eyes(0.0, 0.12, 0.11, 0.03);
            face(d, -0.05, 0.1, 0.12);
        }
        3 => paw(d, 0.0, 0.0, 1.0),
        4 => {
            let v = [(-0.3, 0.07), (-0.34, 0.17), (-0.44, 0.17), (-0.48, 0.06), (-0.43, 0.0), (-0.48, -0.06), (-0.44, -0.17), (-0.34, -0.17), (-0.3, -0.07)];
            let mut w = v.to_vec();
            w.extend([(0.0, -0.06)]);
            w.extend(v.iter().rev().map(|q| (-q.0, q.1)));
            w.extend([(0.0, 0.06)]);
            d.blob(Shaded3, &w);
            d.wire(&[(-0.22, 0.02), (0.0, 0.02), (0.2, 0.02)]);
        }
        5 => {
            d.tube(&[(-0.42, -0.42), (0.0, -0.4), (0.42, -0.43)], 0.05);
            d.oval(Plain, 0.0, -0.07, PI / 2.0, 0.74, 0.54);
            for f in BOTH {
                d.poly(Dark, &[(f * 0.05, 0.27), (f * 0.23, 0.17), (f * 0.24, 0.42)]);
            }
            for r in 0..4 {
                for i in 0..4 - r % 2 {
                    let x = (i as f64 - (3.0 - (r % 2) as f64) / 2.0) * 0.085;
                    let y = 0.0 - r as f64 * 0.075;
                    d.wire(&[(x - 0.032, y), (x, y - 0.035), (x + 0.032, y)]);
                }
            }
            for f in BOTH {
                d.blade(Leaf, f * 0.23, 0.05, -PI / 2.0 - f * 0.08, 0.42, 0.42, f * -0.35);
                d.round(Plain, f * 0.105, 0.17, 0.105);
                d.round(Dark, f * 0.105, 0.17, 0.05);
                for x in [-0.03, 0.03] {
                    d.oval(Plain, f * 0.09 + x, -0.41, PI / 2.0, 0.09, 0.045);
                }
            }
            d.poly(Shaded3, &[(-0.04, 0.12), (0.04, 0.12), (0.0, 0.02)]);
        }
        6 => {
            for f in BOTH {
                d.poly(Shaded3, &[(f * 0.13, 0.22), (f * 0.38, 0.12), (f * 0.35, 0.47)]);
                d.poly(Dark, &[(f * 0.21, 0.23), (f * 0.32, 0.18), (f * 0.31, 0.36)]);
            }
            d.poly(Plain, &smooth(&[p(0.0, 0.26), p(0.24, 0.24), p(0.42, 0.0), p(0.22, -0.18), p(0.0, -0.42), p(-0.22, -0.18), p(-0.42, 0.0), p(-0.24, 0.24)], true).iter().map(|q| (q.x, q.y)).collect::<Vec<_>>());
            for f in BOTH {
                d.wire(&[(f * 0.4, 0.0), (f * 0.24, 0.0), (f * 0.1, -0.12), (f * 0.05, -0.33)]);
                d.oval(Dark, f * 0.15, 0.09, if f > 0.0 { 0.3 } else { PI - 0.3 }, 0.09, 0.055);
            }
            d.oval(Dark, 0.0, -0.35, 0.0, 0.1, 0.075);
        }
        7 | 8 | 25 => {
            let (ear, r, y) = if n == 25 { (Shaded3, 0.17, 0.12) } else { (if n == 8 { Dark } else { Shaded3 }, 0.12, 0.29) };
            let x = if n == 25 { 0.33 } else { 0.27 };
            for f in BOTH {
                d.round(ear, f * x, y, r);
                if n != 8 {
                    d.round(Plain, f * x, y, r * 0.55);
                }
            }
            d.blob(Plain, &[(0.0, 0.33), (0.24, 0.26), (0.37, 0.02), (0.3, -0.24), (0.0, -0.37), (-0.3, -0.24), (-0.37, 0.02), (-0.24, 0.26)]);
            if n == 8 {
                for f in BOTH {
                    d.blob(Dark, &[(f * 0.06, 0.06), (f * 0.15, 0.13), (f * 0.24, 0.04), (f * 0.24, -0.09), (f * 0.14, -0.1)]);
                    d.round(Plain, f * 0.145, 0.03, 0.03);
                }
                face(d, -0.12, 0.09, 0.11);
            } else if n == 7 {
                d.oval(Plain, 0.0, -0.15, 0.0, 0.34, 0.28);
                d.eyes(0.0, 0.07, 0.14, 0.03);
                face(d, -0.07, 0.09, 0.13);
            } else {
                d.eyes(0.0, 0.05, 0.16, 0.03);
                d.oval(Dark, 0.0, -0.06, PI / 2.0, 0.25, 0.15);
                d.wire(&[(-0.07, -0.24), (0.0, -0.27), (0.07, -0.24)]);
            }
        }
        9 => {
            d.round(Plain, 0.4, -0.22, 0.085);
            for (x, a) in [(-0.13, 1.35), (-0.2, 1.85)] {
                d.blade(Leaf, x, 0.16, a, 0.36, 0.3, 0.0);
            }
            d.blob(Shaded3, &[(-0.1, 0.02), (0.05, 0.1), (0.26, 0.04), (0.38, -0.14), (0.36, -0.36), (0.1, -0.4), (-0.12, -0.38), (-0.17, -0.16)]);
            d.wire(&[(0.09, -0.14), (0.2, -0.08), (0.3, -0.18), (0.28, -0.32)]);
            d.oval(Plain, 0.2, -0.4, 0.0, 0.3, 0.1);
            d.oval(Plain, -0.14, -0.39, 0.0, 0.2, 0.09);
            d.oval(Plain, -0.18, 0.1, PI - 0.2, 0.34, 0.26);
            d.round(Plain, -0.22, 0.13, 0.022);
            d.round(Dark, -0.34, 0.08, 0.02);
        }
        10 => {
            for x in [-0.1, 0.24] {
                d.slab(Dark, x, -0.36, 0.11, 0.24);
            }
            d.wire(&[(0.43, 0.02), (0.48, -0.08), (0.46, -0.18)]);
            d.blob(Shaded3, &[(-0.24, 0.17), (0.0, 0.26), (0.28, 0.21), (0.44, 0.04), (0.42, -0.2), (0.41, -0.4), (0.27, -0.4), (0.25, -0.2), (0.05, -0.17), (0.02, -0.4), (-0.13, -0.4), (-0.14, -0.14), (-0.24, -0.06)]);
            d.blob(Plain, &[(-0.14, 0.2), (-0.26, 0.27), (-0.38, 0.17), (-0.41, 0.0), (-0.43, -0.2), (-0.49, -0.3), (-0.43, -0.37), (-0.35, -0.27), (-0.32, -0.08), (-0.22, -0.05), (-0.13, 0.04)]);
            d.blob(Dark, &[(-0.2, 0.2), (-0.08, 0.22), (0.03, 0.1), (0.0, -0.08), (-0.1, -0.09), (-0.18, 0.02)]);
            d.round(Plain, -0.29, 0.11, 0.018);
            d.blade(Plain, -0.32, -0.05, -2.0, 0.13, 0.32, -0.4);
        }
        11 => {
            for (x, a) in [(0.25, -0.9), (-0.22, -2.2)] {
                d.blade(Shaded3, x, -0.12, a, 0.24, 0.5, 0.0);
            }
            d.blade(Shaded3, 0.36, -0.1, -0.1, 0.14, 0.4, 0.0);
            d.oval(Plain, -0.42, 0.0, PI - 0.3, 0.2, 0.15);
            d.round(Plain, -0.45, 0.03, 0.017);
            d.blob(Plain, &[(-0.38, -0.1), (-0.3, 0.12), (-0.08, 0.27), (0.16, 0.24), (0.34, 0.06), (0.4, -0.1), (0.2, -0.16), (-0.2, -0.16)]);
            for (x, y, r) in [(0.0, 0.08, 0.1), (-0.21, 0.02, 0.075), (0.21, 0.02, 0.075)] {
                let v: Vec<(f64, f64)> = (0..6).map(|i| i as f64 / 6.0 * TAU).map(|a| (x + r * a.cos(), y + r * a.sin())).collect();
                d.poly(Dark, &v);
            }
            d.wire(&[(-0.38, -0.08), (0.0, -0.1), (0.4, -0.08)]);
        }
        12 => {
            for a in [1.2, 1.95] {
                d.wire(&[(-0.18, 0.24), (-0.18 + 0.12 * f64::cos(a), 0.4), (-0.18 + 0.3 * f64::cos(a), 0.4), (-0.18 + 0.38 * f64::cos(a), 0.33)]);
            }
            d.blob(Shaded3, &[(-0.48, -0.05), (-0.4, 0.14), (-0.18, 0.22), (0.05, 0.14), (0.22, -0.02), (0.36, 0.0), (0.4, 0.16), (0.3, 0.24), (0.38, 0.27), (0.44, 0.22), (0.5, 0.28), (0.5, 0.12), (0.46, -0.1), (0.3, -0.24), (0.0, -0.3), (-0.34, -0.26)]);
            d.poly(Ribs, &[(-0.47, -0.1), (-0.3, -0.13), (-0.12, -0.1), (0.02, -0.17), (0.0, -0.28), (-0.2, -0.29), (-0.38, -0.24)]);
            d.round(Plain, -0.3, 0.0, 0.02);
            d.blade(Plain, -0.06, -0.12, -0.9, 0.2, 0.45, 0.0);
            waves(d, -0.36, 0.44);
        }
        13 => {
            for f in BOTH {
                for (a, b, c) in [((0.2, -0.16), (0.42, -0.1), (0.46, 0.06)), ((0.17, -0.24), (0.36, -0.3), (0.46, -0.2)), ((0.12, -0.28), (0.24, -0.42), (0.38, -0.42)), ((0.05, -0.26), (0.09, -0.42), (0.17, -0.48))] {
                    d.tube(&[(f * 0.05, -0.08), (f * a.0, a.1), (f * b.0, b.1), (f * c.0, c.1)], 0.062);
                }
            }
            d.blob(Shaded3, &[(0.0, 0.46), (0.2, 0.38), (0.27, 0.18), (0.18, -0.02), (0.16, -0.14), (0.0, -0.2), (-0.16, -0.14), (-0.18, -0.02), (-0.27, 0.18), (-0.2, 0.38)]);
            d.eyes(0.0, 0.1, 0.09, 0.045);
            d.eyes(0.0, 0.095, 0.085, 0.02);
            d.wire(&[(-0.05, 0.0), (0.0, -0.025), (0.05, 0.0)]);
        }
        14 => {
            for x in [-0.4, -0.31] {
                d.wire(&[(x + 0.03, 0.0), (x, 0.12), (x - 0.02, 0.2)]);
                d.round(Dark, x - 0.02, 0.21, 0.02);
            }
            d.blob(Shaded3, &[(-0.44, 0.02), (-0.36, 0.06), (-0.28, 0.0), (-0.24, -0.14), (0.0, -0.18), (0.3, -0.2), (0.48, -0.3), (0.2, -0.3), (-0.28, -0.3), (-0.4, -0.18)]);
            d.round(Round, 0.05, 0.05, 0.27);
            let c = d.at(0.05, 0.05);
            d.v.push(thread((0..=90).map(|i| i as f64 / 90.0).map(|t| at_polar(c, -2.0 + t * 13.5, (0.03 + 0.21 * t) * d.s)).collect()));
        }
        15 => {
            for f in BOTH {
                for (y, e) in [(-0.05, 0.0), (-0.1, -0.12), (-0.15, -0.24)] {
                    d.tube(&[(f * 0.22, y), (f * 0.36, y + 0.03), (f * 0.44, e - 0.08)], 0.035);
                }
                d.tube(&[(f * 0.2, 0.02), (f * 0.33, 0.1), (f * 0.31, 0.2)], 0.05);
                d.blob(Shaded3, &[(f * 0.28, 0.18), (f * 0.38, 0.19), (f * 0.43, 0.32), (f * 0.35, 0.44), (f * 0.35, 0.31), (f * 0.25, 0.41), (f * 0.21, 0.28)]);
                d.cord(&[(f * 0.08, 0.08), (f * 0.08, 0.19)]);
                d.round(Plain, f * 0.08, 0.21, 0.035);
            }
            d.blob(Shaded3, &[(0.0, 0.12), (0.2, 0.09), (0.3, -0.04), (0.2, -0.2), (0.0, -0.25), (-0.2, -0.2), (-0.3, -0.04), (-0.2, 0.09)]);
            d.wire(&[(-0.1, -0.1), (0.0, -0.15), (0.1, -0.1)]);
        }
        16 => {
            for f in BOTH {
                d.oval(Shaded3, f * 0.12, -0.46, 0.0, 0.2, 0.08);
                d.blade(Dark, f * 0.18, 0.12, -PI / 2.0 + f * 0.5, 0.4, 0.3, -f * 0.3);
            }
            d.blob(Dark, &[(0.0, 0.48), (0.16, 0.42), (0.2, 0.24), (0.25, -0.05), (0.22, -0.36), (0.0, -0.45), (-0.22, -0.36), (-0.25, -0.05), (-0.2, 0.24), (-0.16, 0.42)]);
            d.blob(Plain, &[(0.0, 0.3), (0.09, 0.37), (0.15, 0.28), (0.11, 0.16), (0.18, -0.05), (0.15, -0.33), (0.0, -0.4), (-0.15, -0.33), (-0.18, -0.05), (-0.11, 0.16), (-0.15, 0.28), (-0.09, 0.37)]);
            d.eyes(0.0, 0.27, 0.07, 0.02);
            d.poly(Shaded3, &[(-0.045, 0.23), (0.045, 0.23), (0.0, 0.15)]);
        }
        17 => {
            for r in (0..3).rev() {
                for i in 0..10 {
                    let a = -0.15 + i as f64 * 0.27;
                    let q = 0.2 + 0.055 * r as f64;
                    d.blade(Grain, 0.08 + q * a.cos(), -0.12 + q * a.sin(), a, 0.17, 0.24, 0.0);
                }
            }
            d.blob(Shaded3, &[(-0.46, -0.17), (-0.32, -0.02), (-0.18, 0.08), (0.05, 0.1), (0.24, 0.02), (0.36, -0.15), (0.3, -0.29), (0.0, -0.32), (-0.3, -0.29)]);
            d.round(Dark, -0.46, -0.16, 0.035);
            d.round(Plain, -0.28, -0.09, 0.02);
            d.round(Plain, -0.12, -0.02, 0.05);
            for x in [-0.18, 0.02, 0.2] {
                d.oval(Plain, x, -0.32, 0.0, 0.1, 0.055);
            }
        }
        18 => {
            antlers(d, 0.12);
            for f in BOTH {
                d.blade(Leaf, f * 0.12, 0.08, if f > 0.0 { 0.1 } else { PI - 0.1 }, 0.24, 0.42, 0.0);
            }
            d.blob(Shaded3, &[(-0.13, 0.13), (0.0, 0.17), (0.13, 0.13), (0.15, 0.0), (0.09, -0.2), (0.08, -0.34), (0.0, -0.39), (-0.08, -0.34), (-0.09, -0.2), (-0.15, 0.0)]);
            for f in BOTH {
                d.oval(Dark, f * 0.09, 0.0, if f > 0.0 { 0.5 } else { PI - 0.5 }, 0.06, 0.04);
            }
            d.oval(Dark, 0.0, -0.31, 0.0, 0.11, 0.08);
        }
        19 => {
            for i in 0..18 {
                let a = i as f64 / 18.0 * TAU;
                d.blade(Leaf, 0.2 * a.cos(), 0.2 * a.sin(), a, if i % 2 == 0 { 0.3 } else { 0.26 }, 0.42, 0.3);
            }
            for f in BOTH {
                d.round(Shaded3, f * 0.22, 0.2, 0.08);
            }
            d.blob(Plain, &[(0.0, 0.26), (0.19, 0.2), (0.25, 0.0), (0.16, -0.2), (0.0, -0.28), (-0.16, -0.2), (-0.25, 0.0), (-0.19, 0.2)]);
            d.eyes(0.0, 0.06, 0.1, 0.022);
            d.oval(Plain, 0.0, -0.12, 0.0, 0.24, 0.17);
            face(d, -0.07, 0.07, 0.11);
        }
        20 => {
            d.blob(Shaded3, &[(0.0, 0.16), (0.3, 0.14), (0.47, -0.06), (0.36, -0.28), (0.0, -0.35), (-0.36, -0.28), (-0.47, -0.06), (-0.3, 0.14)]);
            for f in BOTH {
                d.round(Plain, f * 0.22, 0.2, 0.14);
                d.round(Dark, f * 0.22, 0.2, 0.065);
                d.round(Plain, f * 0.045, 0.0, 0.013);
            }
            d.wire(&[(-0.38, -0.05), (-0.2, -0.17), (0.0, -0.21), (0.2, -0.17), (0.38, -0.05)]);
        }
        21 => {
            d.tube(&[(-0.5, -0.32), (-0.2, -0.24), (0.15, -0.27), (0.5, -0.18)], 0.045);
            for (x, y, a) in [(0.3, -0.23, 0.9), (0.4, -0.2, -0.7), (-0.36, -0.28, 2.1), (-0.3, -0.27, -1.6), (0.12, -0.27, -1.0)] {
                d.blade(Leaf, x, y, a, 0.18, 0.5, 0.2);
            }
            for x in [-0.03, 0.05] {
                d.cord(&[(x, -0.1), (x, -0.24)]);
            }
            d.blade(Dark, 0.14, 0.0, -0.45, 0.38, 0.26, 0.0);
            d.blob(Plain, &[(-0.3, 0.2), (-0.24, 0.33), (-0.1, 0.35), (0.02, 0.22), (0.16, 0.08), (0.2, -0.04), (0.08, -0.14), (-0.1, -0.12), (-0.22, 0.0), (-0.27, 0.12)]);
            d.poly(Shaded3, &[(-0.29, 0.26), (-0.41, 0.21), (-0.29, 0.18)]);
            d.round(Plain, -0.2, 0.25, 0.02);
            d.blade(Leaf, -0.08, 0.1, -0.4, 0.33, 0.46, -0.2);
        }
        22 => {
            let mut e = D { s: d.s, v: vec![] };
            swan(&mut e, 1.0);
            d.put(e.v, 1.5, 0.0, -0.35, 0.0);
            waves(d, -0.41, 0.42);
        }
        23 => {
            let v: Vec<(f64, f64)> = (0..10).map(|i| (i, i as f64 / 10.0 * TAU + PI / 2.0)).map(|(i, a)| { let r = if i % 2 == 0 { 0.5 } else { 0.2 }; (r * a.cos(), r * a.sin()) }).collect();
            d.blob(Plain, &v);
            for i in 0..5 {
                let a = i as f64 / 5.0 * TAU + PI / 2.0;
                for (k, r) in [(1, 0.036), (2, 0.032), (3, 0.027), (4, 0.022)] {
                    let q = 0.1 * k as f64;
                    d.round(Dark, q * a.cos(), q * a.sin(), r);
                }
            }
            d.round(Dark, 0.0, 0.0, 0.04);
        }
        _ => {
            for (i, x) in [-0.26, -0.16, -0.05, 0.05, 0.16, 0.26].into_iter().enumerate() {
                let l = [0.3, 0.44, 0.5, 0.42, 0.48, 0.32][i];
                d.wire(&[(x, 0.06), (x + 0.05, 0.06 - l * 0.3), (x - 0.04, 0.06 - l * 0.65), (x + 0.03, 0.06 - l * 1.1)]);
            }
            d.blob(Shaded3, &[(0.0, 0.48), (0.24, 0.4), (0.37, 0.16), (0.35, 0.04), (0.25, 0.08), (0.12, 0.02), (0.0, 0.07), (-0.12, 0.02), (-0.25, 0.08), (-0.35, 0.04), (-0.37, 0.16), (-0.24, 0.4)]);
            d.wire(&[(-0.1, 0.38), (-0.2, 0.3), (-0.25, 0.2)]);
        }
    }
}
fn paw(d: &mut D, x: f64, y: f64, k: f64) {
    d.blob(Shaded3, &[(x, y + 0.08 * k), (x + 0.16 * k, y - 0.03 * k), (x + 0.28 * k, y - 0.2 * k), (x + 0.25 * k, y - 0.38 * k), (x + 0.1 * k, y - 0.38 * k), (x, y - 0.35 * k), (x - 0.1 * k, y - 0.38 * k), (x - 0.25 * k, y - 0.38 * k), (x - 0.28 * k, y - 0.2 * k), (x - 0.16 * k, y - 0.03 * k)]);
    for f in BOTH {
        d.oval(Shaded3, x + f * 0.13 * k, y + 0.28 * k, PI / 2.0 - f * 0.12, 0.28 * k, 0.17 * k);
        d.oval(Shaded3, x + f * 0.36 * k, y + 0.07 * k, PI / 2.0 - f * 0.4, 0.25 * k, 0.15 * k);
    }
}

fn note(d: &mut D, x: f64, y: f64, h: f64) {
    d.oval(Dark, x, y, 0.35, 0.26 * h, 0.18 * h);
    d.bar(Dark, (x + 0.115 * h, y + 0.03 * h), (x + 0.115 * h, y + h * 0.82), 0.035 * h);
}
fn ball(d: &mut D, n: u32) {
    d.round(Round, 0.0, 0.0, 0.5);
    match n {
        4 => {
            let pent = |x: f64, y: f64, r: f64, t: f64, k: f64| (0..5).map(|i| t + i as f64 / 5.0 * TAU).map(|a| { let q = (r * a.cos(), r * a.sin()); let u = (x * x + y * y).sqrt().max(1e-9); let (ux, uy) = (x / u, y / u); let along = q.0 * ux + q.1 * uy; (x + q.0 - ux * along * (1.0 - k), y + q.1 - uy * along * (1.0 - k)) }).collect::<Vec<_>>();
            d.poly(Dark, &pent(0.0, 0.0, 0.16, PI / 2.0, 1.0));
            for i in 0..5 {
                let a = PI / 2.0 + i as f64 / 5.0 * TAU;
                d.cord(&[(0.16 * a.cos(), 0.16 * a.sin()), (0.31 * a.cos(), 0.31 * a.sin())]);
                d.poly(Dark, &pent(0.4 * a.cos(), 0.4 * a.sin(), 0.14, a + PI, 0.55));
                let b = a + PI / 5.0;
                let e = (0.37 * b.cos(), 0.37 * b.sin());
                for s in BOTH {
                    let q = a + if s > 0.0 { 0.0 } else { TAU / 5.0 };
                    d.cord(&[(0.31 * q.cos() + 0.06 * b.cos(), 0.31 * q.sin() + 0.06 * b.sin()), e]);
                }
                d.cord(&[e, (0.48 * b.cos(), 0.48 * b.sin())]);
            }
        }
        5 => {
            d.cord(&[(-0.5, 0.0), (0.5, 0.0)]);
            d.cord(&[(0.0, -0.5), (0.0, 0.5)]);
            for f in BOTH {
                d.wire(&[(f * 0.36, 0.35), (f * 0.2, 0.17), (f * 0.16, 0.0), (f * 0.2, -0.17), (f * 0.36, -0.35)]);
            }
        }
        _ => {
            for f in BOTH {
                d.wire(&[(f * 0.34, 0.36), (f * 0.2, 0.18), (f * 0.16, 0.0), (f * 0.2, -0.18), (f * 0.34, -0.36)]);
                for i in -4..=4 {
                    let y = i as f64 * 0.075;
                    let x = 0.16 + 1.4 * y * y;
                    d.cord(&[(f * (x - 0.045), y + 0.02), (f * x, y), (f * (x + 0.045), y + 0.02)]);
                }
            }
        }
    }
}
fn hobby(d: &mut D, n: u32) {
    match n {
        0 => {
            let mut e = D { s: d.s, v: vec![] };
            e.slab(Dark, -0.045, 0.4, 0.09, 0.14);
            for y in [0.43, 0.47, 0.51] {
                for f in BOTH {
                    e.round(Plain, f * 0.065, y, 0.014);
                }
            }
            e.vase(Shaded, 0.0, -0.5, &[(0.0, 0.1), (0.04, 0.18), (0.14, 0.2), (0.26, 0.14), (0.34, 0.13), (0.44, 0.15), (0.51, 0.1), (0.53, 0.0)]);
            e.round(Dark, 0.0, -0.17, 0.065);
            e.slab(Plain, -0.03, -0.1, 0.06, 0.52);
            for i in 0..7 {
                let y = 0.0 + i as f64 * 0.057;
                e.cord(&[(-0.03, y), (0.03, y)]);
            }
            e.slab(Dark, -0.08, -0.36, 0.16, 0.03);
            d.put(e.v, 1.0, -0.55, 0.0, 0.0);
        }
        1 => {
            note(d, -0.12, -0.36, 0.92);
            d.blob(Dark, &[(-0.01, 0.39), (0.04, 0.24), (0.2, 0.1), (0.24, -0.08), (0.2, 0.2), (0.08, 0.32), (0.02, 0.41)]);
        }
        2 => {
            note(d, -0.28, -0.3, 0.75);
            note(d, 0.22, -0.2, 0.75);
            d.poly(Dark, &[(-0.21, 0.3), (0.32, 0.4), (0.32, 0.28), (-0.21, 0.18)]);
        }
        3 => {
            d.slab(Dark, -0.36, 0.2, 0.13, 0.06);
            d.poly(Plain, &[(-0.13, 0.2), (0.13, 0.2), (0.08, 0.32), (-0.08, 0.32)]);
            d.blob(Plain, &[(-0.46, 0.18), (-0.48, 0.0), (-0.46, -0.28), (0.0, -0.3), (0.46, -0.28), (0.48, 0.0), (0.46, 0.18), (0.0, 0.21)]);
            d.slab(Dark, -0.475, -0.18, 0.95, 0.24);
            d.round(Plain, 0.0, -0.05, 0.22);
            d.round(Shaded3, 0.0, -0.05, 0.16);
            d.round(Dark, 0.0, -0.05, 0.075);
            d.round(Plain, 0.36, 0.12, 0.03);
        }
        4 | 5 | 7 => ball(d, n),
        6 => {
            let mut e = D { s: d.s, v: vec![] };
            for f in BOTH {
                e.bar(Plain, (f * 0.12, -0.02), (0.0, -0.18), 0.035);
            }
            e.bar(Dark, (0.0, -0.15), (0.0, -0.5), 0.06);
            e.oval(Plain, 0.0, 0.2, PI / 2.0, 0.6, 0.46);
            let inner = 0.52;
            e.oval(Plain, 0.0, 0.2, PI / 2.0, inner, 0.38);
            for i in -3..=3 {
                let t = i as f64 / 4.0;
                let r = (1.0 - t * t).sqrt() * 0.95;
                e.cord(&[(t * 0.19, 0.2 - r * 0.26), (t * 0.19, 0.2 + r * 0.26)]);
                e.cord(&[(-r * 0.19, 0.2 + t * 0.26), (r * 0.19, 0.2 + t * 0.26)]);
            }
            d.put(e.v, 1.0, -0.6, -0.05, 0.0);
            d.round(Round, 0.33, -0.3, 0.1);
            d.wire(&[(0.27, -0.23), (0.32, -0.29), (0.3, -0.38)]);
        }
        8 => {
            d.round(Plain, 0.0, 0.0, 0.5);
            let c = d.at(0.0, 0.0);
            for i in 0..20 {
                let (a, b) = ((i as f64 - 0.5) / 20.0 * TAU, (i as f64 + 0.5) / 20.0 * TAU);
                let v = (0..=6).map(|j| at_polar(c, a + (b - a) * j as f64 / 6.0, 0.41 * d.s)).chain((0..=6).rev().map(|j| at_polar(c, a + (b - a) * j as f64 / 6.0, 0.1 * d.s))).collect();
                d.v.push(obj(if i % 2 == 0 { Dark } else { Plain }, v));
            }
            for r in [0.27, 0.23] {
                d.v.push(thread((0..=80).map(|j| at_polar(c, j as f64 / 80.0 * TAU, r * d.s)).collect()));
            }
            d.round(Plain, 0.0, 0.0, 0.1);
            d.round(Dark, 0.0, 0.0, 0.045);
        }
        9 => {
            d.cross(Plain, 0.0, 0.4, 0.2, 0.05);
            d.vase(Shaded, 0.0, 0.08, &[(0.0, 0.09), (0.12, 0.13), (0.2, 0.15), (0.24, 0.0)]);
            d.vase(Shaded, 0.0, -0.32, &[(0.0, 0.17), (0.08, 0.12), (0.25, 0.075), (0.38, 0.085)]);
            d.oval(Plain, 0.0, 0.07, 0.0, 0.28, 0.06);
            d.vase(Shaded, 0.0, -0.5, &[(0.0, 0.24), (0.05, 0.24), (0.1, 0.2), (0.14, 0.2), (0.18, 0.17)]);
        }
        10 => {
            for (x, y, t, dots) in [(-0.2, -0.16, 0.25, vec![(0.0, 0.0), (0.09, 0.09), (-0.09, -0.09), (0.09, -0.09), (-0.09, 0.09)]), (0.23, 0.17, -0.3, vec![(0.0, 0.0), (0.08, 0.08), (-0.08, -0.08)])] {
                let mut e = D { s: d.s, v: vec![] };
                e.blob(Shaded3, &[(-0.21, -0.17), (-0.17, -0.21), (0.17, -0.21), (0.21, -0.17), (0.21, 0.17), (0.17, 0.21), (-0.17, 0.21), (-0.21, 0.17)]);
                for (a, b) in dots {
                    e.round(Dark, a, b, 0.033);
                }
                d.put(e.v, 1.05, t, x, y);
            }
        }
        11 => {
            for (y, w, x, l) in [(-0.42, 0.44, 0.0, Shaded3), (-0.22, 0.38, 0.03, Plain), (-0.02, 0.41, -0.02, Shaded3)] {
                d.slab(Plain, x - w + 0.05, y + 0.03, 2.0 * w - 0.05, 0.12);
                for q in [0.065, 0.1] {
                    d.cord(&[(x - w + 0.09, y + q), (x + w, y + q)]);
                }
                d.blob(l, &[(x - w + 0.08, y), (x - w, y + 0.03), (x - w - 0.02, y + 0.09), (x - w, y + 0.15), (x - w + 0.08, y + 0.18), (x - w + 0.05, y + 0.09)]);
                d.slab(l, x - w + 0.06, y, 2.0 * w - 0.04, 0.03);
                d.slab(l, x - w + 0.06, y + 0.15, 2.0 * w - 0.04, 0.03);
            }
            d.put(front_first(super::kitchen::drink(7, d.s, &mut Dice(3))), 0.33, 0.0, 0.05, 0.33);
        }
        12 => {
            d.round(Plain, 0.3, 0.44, 0.045);
            d.tube(&[(0.3, 0.39), (0.3, 0.0), (0.28, -0.32), (0.08, -0.47), (-0.13, -0.36), (-0.15, -0.16)], 0.035);
            d.poly(Dark, &[(-0.19, -0.18), (-0.12, -0.02), (-0.06, -0.21), (-0.13, -0.17)]);
            d.poly(Shaded3, &[(0.12, 0.17), (0.25, 0.27), (0.22, 0.13), (0.25, 0.0)]);
            d.blob(Plain, &[(-0.42, 0.13), (-0.28, 0.24), (-0.08, 0.25), (0.15, 0.14), (-0.08, 0.03), (-0.28, 0.03)]);
            d.round(Plain, -0.3, 0.16, 0.02);
            d.wire(&[(-0.21, 0.23), (-0.17, 0.14), (-0.21, 0.04)]);
            for x in [-0.1, -0.02] {
                d.wire(&[(x, 0.2), (x + 0.03, 0.14), (x, 0.08)]);
            }
        }
        13 => {
            d.blob(Shaded3, &[(-0.05, 0.36), (0.25, 0.3), (0.44, 0.08), (0.42, -0.14), (0.24, -0.18), (0.14, -0.26), (0.1, -0.38), (-0.12, -0.38), (-0.38, -0.2), (-0.46, 0.06), (-0.32, 0.29)]);
            for (x, y, r) in [(-0.3, 0.02, 0.062), (-0.2, 0.19, 0.06), (0.0, 0.25, 0.058), (0.19, 0.17, 0.055), (0.31, 0.0, 0.05)] {
                d.round(Plain, x, y, r);
            }
            d.oval(Plain, -0.16, -0.2, 0.4, 0.16, 0.12);
            let mut e = D { s: d.s, v: vec![] };
            e.bar(Plain, (0.0, -0.25), (0.0, 0.32), 0.035);
            e.slab(Dark, -0.025, -0.33, 0.05, 0.08);
            e.vase(Plain, 0.0, -0.46, &[(0.0, 0.0), (0.05, 0.03), (0.13, 0.025)]);
            d.put(e.v, 0.9, -0.7, 0.18, 0.05);
        }
        14 => {
            d.blob(Shaded3, &[(-0.3, 0.2), (0.0, 0.17), (0.3, 0.2), (0.42, 0.08), (0.49, -0.2), (0.4, -0.3), (0.28, -0.2), (0.16, -0.09), (-0.16, -0.09), (-0.28, -0.2), (-0.4, -0.3), (-0.49, -0.2), (-0.42, 0.08)]);
            let (x, y, a, b) = (-0.27, 0.06, 0.09, 0.03);
            d.poly(Plain, &[(x - b, y - a), (x + b, y - a), (x + b, y - b), (x + a, y - b), (x + a, y + b), (x + b, y + b), (x + b, y + a), (x - b, y + a), (x - b, y + b), (x - a, y + b), (x - a, y - b), (x - b, y - b)]);
            for (dx, dy) in [(0.065, 0.0), (-0.065, 0.0), (0.0, 0.065), (0.0, -0.065)] {
                d.round(Plain, 0.27 + dx, 0.06 + dy, 0.027);
            }
            for f in BOTH {
                d.round(Dark, f * 0.11, -0.02, 0.055);
            }
        }
        15 => {
            for f in BOTH {
                wheel(d, f * 0.3, -0.16, 0.2, 9);
            }
            for (a, b) in [((-0.3, -0.16), (-0.13, 0.12)), ((-0.3, -0.16), (-0.03, -0.16)), ((-0.03, -0.16), (0.2, 0.13)), ((-0.13, 0.12), (0.2, 0.13)), ((-0.03, -0.16), (-0.16, 0.2)), ((0.3, -0.16), (0.18, 0.24))] {
                d.bar(Plain, a, b, 0.024);
            }
            d.tube(&[(0.18, 0.24), (0.28, 0.27), (0.31, 0.19)], 0.024);
            d.blob(Dark, &[(-0.26, 0.23), (-0.16, 0.21), (-0.07, 0.22), (-0.1, 0.26), (-0.24, 0.27)]);
            d.round(Plain, -0.03, -0.16, 0.055);
        }
        16 => {
            d.bar(Shaded3, (-0.3, 0.0), (0.3, 0.0), 0.06);
            for f in BOTH {
                d.slab(Plain, f * 0.44 - 0.03, -0.09, 0.06, 0.18);
                d.slab(Shaded3, f * 0.37 - 0.045, -0.19, 0.09, 0.38);
                d.slab(Dark, f * 0.27 - 0.045, -0.26, 0.09, 0.52);
            }
        }
        17 => {
            for f in BOTH {
                d.bar(Plain, (f * 0.42, 0.45), (-f * 0.08, 0.2), 0.03);
                d.oval(Shaded3, -f * 0.1, 0.19, if f > 0.0 { 0.46 } else { PI - 0.46 }, 0.09, 0.055);
            }
            d.slab(Plain, -0.38, -0.32, 0.76, 0.42);
            for i in 0..4 {
                let x = -0.38 + i as f64 * 0.19;
                d.cord(&[(x, 0.06), (x + 0.095, -0.28), (x + 0.19, 0.06)]);
            }
            d.vase(Plain, 0.0, -0.42, &[(0.0, 0.3), (0.04, 0.38), (0.12, 0.4)]);
            d.oval(Plain, 0.0, 0.1, 0.0, 0.8, 0.22);
            d.oval(Plain, 0.0, 0.11, 0.0, 0.68, 0.15);
        }
        18 => {
            d.tube(&[(-0.36, -0.1), (-0.36, 0.14), (-0.22, 0.38), (0.0, 0.45), (0.22, 0.38), (0.36, 0.14), (0.36, -0.1)], 0.06);
            for f in BOTH {
                d.blob(Shaded3, &[(f * 0.36, 0.06), (f * 0.48, 0.0), (f * 0.49, -0.2), (f * 0.38, -0.3), (f * 0.33, -0.12)]);
                d.oval(Dark, f * 0.31, -0.12, PI / 2.0, 0.42, 0.13);
            }
        }
        _ => {
            let mut e = D { s: d.s, v: vec![] };
            e.vase(Shaded, 0.0, -0.56, &[(0.0, 0.045), (0.02, 0.055), (0.5, 0.095), (0.62, 0.1)]);
            e.slab(Dark, -0.12, 0.06, 0.24, 0.07);
            e.round(Cross, 0.0, 0.3, 0.2);
            e.slab(Plain, -0.03, -0.12, 0.06, 0.1);
            d.put(e.v, 0.98, -0.6, 0.0, 0.0);
        }
    }
}

fn axe(d: &mut D) {
    d.tube(&[(0.0, -0.5), (0.02, -0.2), (0.0, 0.2), (0.0, 0.48)], 0.055);
    d.blob(Shaded3, &[(-0.045, 0.24), (-0.045, 0.42), (0.1, 0.42), (0.27, 0.5), (0.31, 0.33), (0.27, 0.15), (0.1, 0.25)]);
    d.wire(&[(0.22, 0.45), (0.25, 0.33), (0.22, 0.21)]);
}
fn travel(d: &mut D, n: u32) {
    match n {
        0 => {
            for x in [-0.36, 0.38] {
                d.poly(Shaded3, &[(x - 0.09, -0.12), (x + 0.09, -0.12), (x, 0.34)]);
            }
            d.poly(Shaded3, &[(0.0, 0.22), (0.3, 0.16), (0.48, -0.3), (0.3, -0.3)]);
            d.poly(Plain, &[(-0.36, -0.3), (0.3, -0.3), (0.0, 0.22)]);
            d.poly(Dark, &[(-0.13, -0.3), (0.11, -0.3), (0.0, 0.1)]);
            for f in BOTH {
                d.cord(&[(0.0, 0.22), (f * 0.05, 0.29)]);
            }
            d.cord(&[(-0.5, -0.3), (0.5, -0.3)]);
        }
        1 => {
            for (h, w, y) in [(0.72, 0.27, -0.3), (0.42, 0.16, -0.24), (0.2, 0.075, -0.19)] {
                d.blob(if h > 0.6 { Shaded3 } else { Plain }, &[(0.0, y), (w, y + h * 0.14), (w * 0.95, y + h * 0.4), (w * 0.45, y + h * 0.66), (0.0, y + h), (-w * 0.45, y + h * 0.64), (-w * 0.8, y + h * 0.5), (-w, y + h * 0.14)]);
            }
            for f in BOTH {
                d.bar(Shaded3, (f * 0.42, -0.42), (-f * 0.34, -0.22), 0.1);
                d.round(Plain, f * 0.42, -0.42, 0.055);
            }
        }
        2 => {
            for f in BOTH {
                d.cord(&[(f * 0.13, -0.17), (f * 0.075, -0.36)]);
            }
            d.vase(Plain, 0.0, -0.2, &[(0.0, 0.12), (0.06, 0.15), (0.28, 0.31), (0.48, 0.34), (0.62, 0.24), (0.7, 0.0)]);
            for (k, l) in [(0.66, Dark), (0.27, Plain)] {
                d.vase(l, 0.0, -0.2, &[(0.0, 0.12 * k), (0.06, 0.15 * k), (0.28, 0.31 * k), (0.48, 0.34 * k), (0.62, 0.24 * k), (0.7, 0.0)]);
            }
            d.vase(Plain, 0.0, -0.22, &[(0.0, 0.11), (0.04, 0.14)]);
            d.vase(Cross, 0.0, -0.5, &[(0.0, 0.075), (0.02, 0.09), (0.14, 0.1)]);
        }
        3 => {
            d.bar(Plain, (0.0, -0.22), (0.0, 0.48), 0.025);
            d.poly(Plain, &smooth(&[p(0.03, -0.14), p(0.2, -0.1), p(0.36, -0.14)], false).iter().chain(&smooth(&[p(0.36, -0.14), p(0.24, 0.2), p(0.03, 0.46)], false)).map(|q| (q.x, q.y)).collect::<Vec<_>>());
            d.poly(Shaded3, &smooth(&[p(-0.03, -0.14), p(-0.16, -0.11), p(-0.28, -0.14)], false).iter().chain(&smooth(&[p(-0.28, -0.14), p(-0.17, 0.14), p(-0.03, 0.38)], false)).map(|q| (q.x, q.y)).collect::<Vec<_>>());
            d.poly(Shaded3, &[(-0.38, -0.18), (0.44, -0.18), (0.32, -0.36), (-0.26, -0.36)]);
            d.cord(&[(-0.34, -0.23), (0.4, -0.23)]);
            waves(d, -0.39, 0.5);
            waves(d, -0.45, 0.36);
        }
        4 => {
            d.blob(Shaded3, &[(-0.36, -0.48), (-0.24, -0.36), (0.0, -0.32), (0.24, -0.35), (0.38, -0.48)]);
            d.poly(Plain, &[(-0.14, -0.35), (0.14, -0.35), (0.085, 0.2), (-0.085, 0.2)]);
            for (a, b) in [(0.12, 0.3), (0.5, 0.68)] {
                let w = |t: f64| 0.14 - 0.055 * t;
                let y = |t: f64| -0.35 + 0.55 * t;
                d.poly(Dark, &[(-w(a), y(a)), (w(a), y(a)), (w(b), y(b)), (-w(b), y(b))]);
            }
            d.slab(Plain, -0.12, 0.2, 0.24, 0.035);
            d.slab(Plain, -0.065, 0.235, 0.13, 0.12);
            d.poly(Dark, &[(-0.095, 0.355), (0.095, 0.355), (0.0, 0.48)]);
            for f in BOTH {
                for (a, b) in [(0.33, 0.42), (0.295, 0.295), (0.26, 0.17)] {
                    d.cord(&[(f * 0.12, a), (f * 0.42, b)]);
                }
            }
        }
        5 => {
            let mut e = D { s: d.s, v: vec![] };
            e.poly(Shaded3, &[(0.0, 0.18), (0.5, -0.02), (0.5, -0.1), (0.0, -0.02), (-0.5, -0.1), (-0.5, -0.02)]);
            e.poly(Shaded3, &[(0.0, -0.3), (0.19, -0.42), (0.19, -0.47), (0.0, -0.42), (-0.19, -0.47), (-0.19, -0.42)]);
            e.vase(Plain, 0.0, -0.5, &[(0.0, 0.0), (0.05, 0.03), (0.3, 0.06), (0.8, 0.06), (0.94, 0.04), (1.0, 0.0)]);
            for f in BOTH {
                e.vase(Plain, f * 0.25, -0.02, &[(0.0, 0.025), (0.12, 0.028), (0.14, 0.0)]);
            }
            e.wire(&[(-0.04, 0.38), (0.0, 0.41), (0.04, 0.38)]);
            d.put(e.v, 0.95, -0.7, 0.0, 0.0);
        }
        6 | 7 => {
            if n == 6 {
                d.blob(Plain, &[(-0.27, 0.0), (-0.2, 0.16), (-0.06, 0.2), (0.1, 0.19), (0.22, 0.02), (0.0, -0.04)]);
                for (a, b) in [(-0.21, -0.03), (0.01, 0.15)] {
                    d.poly(Dark, &[(a, 0.01), (b, 0.01), (b - if b > 0.1 { 0.06 } else { 0.0 }, 0.14), (a + if a < -0.1 { 0.05 } else { 0.0 }, 0.14)]);
                }
                d.blob(Shaded3, &[(-0.48, -0.02), (-0.3, 0.02), (0.0, 0.02), (0.24, 0.02), (0.44, -0.04), (0.5, -0.18), (0.4, -0.21), (0.0, -0.22), (-0.44, -0.21), (-0.5, -0.14)]);
                d.cord(&[(-0.01, 0.0), (-0.01, -0.18)]);
                d.round(Plain, 0.45, -0.09, 0.03);
            } else {
                d.cord(&[(0.4, -0.18), (0.5, -0.18)]);
                d.blob(Plain, &[(-0.4, 0.26), (0.0, 0.3), (0.28, 0.27), (0.4, 0.08), (0.41, -0.14), (0.3, -0.21), (-0.3, -0.21), (-0.44, -0.14), (-0.46, 0.08)]);
                d.poly(Shaded3, &[(-0.45, -0.02), (0.41, -0.02), (0.41, -0.1), (-0.45, -0.1)]);
                d.slab(Dark, -0.34, 0.04, 0.25, 0.14);
                d.slab(Plain, 0.04, -0.2, 0.17, 0.4);
                d.slab(Dark, 0.08, 0.06, 0.09, 0.09);
                d.heart(Plain, 0.3, 0.12, 0.08, 0.0);
            }
            for x in if n == 6 { vec![-0.29, 0.29] } else { vec![-0.15] } {
                d.round(Dark, x, -0.22, 0.105);
                d.round(Plain, x, -0.22, 0.055);
            }
        }
        8 => {
            d.tube(&[(-0.08, 0.36), (-0.06, 0.46), (0.06, 0.46), (0.08, 0.36)], 0.035);
            for f in BOTH {
                d.blob(Shaded3, &[(f * 0.26, -0.05), (f * 0.38, -0.08), (f * 0.39, -0.36), (f * 0.26, -0.4)]);
            }
            d.blob(Plain, &[(0.0, 0.38), (0.2, 0.33), (0.29, 0.12), (0.3, -0.2), (0.28, -0.44), (0.0, -0.47), (-0.28, -0.44), (-0.3, -0.2), (-0.29, 0.12), (-0.2, 0.33)]);
            d.blob(Shaded3, &[(-0.2, 0.32), (0.0, 0.36), (0.2, 0.32), (0.27, 0.14), (0.2, 0.05), (0.0, 0.03), (-0.2, 0.05), (-0.27, 0.14)]);
            d.blob(Plain, &[(-0.19, -0.12), (0.19, -0.12), (0.2, -0.36), (0.0, -0.4), (-0.2, -0.36)]);
            d.cord(&[(-0.19, -0.19), (0.19, -0.19)]);
            for f in BOTH {
                d.slab(Dark, f * 0.13 - 0.02, -0.06, 0.04, 0.15);
            }
        }
        9 => {
            d.bar(Shaded3, (0.0, -0.5), (0.0, 0.48), 0.07);
            d.poly(Plain, &[(-0.3, 0.2), (0.28, 0.2), (0.4, 0.29), (0.28, 0.38), (-0.3, 0.38)]);
            d.poly(Plain, &[(0.3, -0.06), (-0.26, -0.06), (-0.38, 0.03), (-0.26, 0.12), (0.3, 0.12)]);
            for (x, y) in [(-0.05, 0.29), (0.04, 0.03)] {
                d.wire(&[(x - 0.18, y + 0.02), (x, y + 0.03), (x + 0.2, y + 0.02)]);
                d.wire(&[(x - 0.2, y - 0.04), (x, y - 0.03), (x + 0.18, y - 0.04)]);
            }
            for i in 0..9 {
                d.blade(Grain, -0.22 + i as f64 * 0.055, -0.5, PI / 2.0 + 0.4 * ((i * 7 % 5) as f64 / 2.0 - 1.0), 0.17, 0.2, 0.2);
            }
        }
        10 => {
            d.tube(&[(-0.22, 0.12), (-0.24, 0.36), (0.0, 0.48), (0.24, 0.36), (0.22, 0.12)], 0.025);
            d.vase(Dark, 0.0, 0.18, &[(0.0, 0.18), (0.05, 0.17), (0.1, 0.09), (0.15, 0.07), (0.17, 0.0)]);
            d.vase(Plain, 0.0, -0.24, &[(0.0, 0.13), (0.14, 0.19), (0.3, 0.18), (0.42, 0.13)]);
            d.flame(0.0, -0.22, 0.24);
            for f in BOTH {
                d.wire(&[(f * 0.15, -0.24), (f * 0.225, -0.05), (f * 0.15, 0.17)]);
            }
            d.vase(Shaded, 0.0, -0.5, &[(0.0, 0.2), (0.03, 0.22), (0.15, 0.21), (0.2, 0.14), (0.26, 0.14)]);
        }
        11 => {
            d.slab(Plain, -0.09, -0.08, 0.18, 0.2);
            d.round(Plain, 0.0, 0.15, 0.05);
            for f in BOTH {
                d.slab(Dark, f * 0.2 - 0.075, 0.3, 0.15, 0.08);
                d.poly(Plain, &[(f * 0.11, 0.3), (f * 0.29, 0.3), (f * 0.4, -0.25), (f * 0.09, -0.25)]);
                d.poly(Shaded3, &[(f * 0.075, -0.24), (f * 0.425, -0.24), (f * 0.435, -0.38), (f * 0.065, -0.38)]);
                d.wire(&[(f * 0.12, 0.2), (f * 0.21, 0.18), (f * 0.31, 0.2)]);
            }
        }
        12 => {
            for f in BOTH {
                let mut e = D { s: d.s, v: vec![] };
                e.bar(Plain, (0.0, -0.42), (0.0, 0.2), 0.03);
                e.slab(Plain, -0.05, -0.46, 0.1, 0.04);
                e.vase(Leaf, 0.0, 0.12, &[(0.0, 0.015), (0.08, 0.05), (0.25, 0.065), (0.34, 0.04), (0.37, 0.0)]);
                d.put(e.v, 1.0, f * 0.85, 0.0, 0.08);
            }
            d.poly(Shaded3, &smooth(&[p(-0.5, 0.05), p(-0.3, -0.06), p(0.0, -0.09), p(0.3, -0.06), p(0.5, 0.05)], false).iter().chain(&smooth(&[p(0.5, 0.05), p(0.44, -0.18), p(0.25, -0.27), p(0.0, -0.29), p(-0.25, -0.27), p(-0.44, -0.18), p(-0.5, 0.05)], false)).map(|q| (q.x, q.y)).collect::<Vec<_>>());
            d.wire(&[(-0.43, -0.04), (0.0, -0.15), (0.43, -0.04)]);
            waves(d, -0.34, 0.45);
        }
        13 => {
            d.round(Plain, 0.27, 0.22, 0.13);
            d.tube(&[(0.02, -0.28), (-0.06, -0.05), (-0.04, 0.18)], 0.05);
            for (a, b) in [(0.35, -1.3), (1.0, -1.3), (-0.3, -1.0), (2.1, 1.3), (2.8, 1.3), (3.5, 1.0)] {
                d.blade(Leaf, -0.04, 0.2, a, 0.34, 0.26, b);
            }
            for (x, y) in [(-0.075, 0.15), (0.0, 0.14)] {
                d.round(Dark, x, y, 0.035);
            }
            d.blob(Shaded3, &[(-0.4, -0.34), (-0.2, -0.25), (0.02, -0.22), (0.24, -0.26), (0.4, -0.34), (0.0, -0.37)]);
            waves(d, -0.38, 0.5);
            waves(d, -0.44, 0.38);
        }
        14 => {
            d.tube(&[(-0.13, 0.22), (-0.12, 0.35), (0.12, 0.35), (0.13, 0.22)], 0.04);
            d.blob(Plain, &[(-0.44, 0.22), (-0.46, 0.0), (-0.44, -0.34), (0.0, -0.36), (0.44, -0.34), (0.46, 0.0), (0.44, 0.22), (0.0, 0.24)]);
            for x in [-0.3, 0.3] {
                d.slab(Dark, x - 0.04, -0.355, 0.08, 0.59);
                d.slab(Plain, x - 0.06, 0.0, 0.12, 0.09);
            }
            d.star(Plain, 0.0, 0.05, 0.12, 5, 0.45);
            d.heart(Plain, -0.08, -0.2, 0.13, 0.3);
            d.round(Plain, 0.12, -0.2, 0.06);
        }
        15 => {
            d.arc(0.0, 0.07, 0.44, -PI * 0.62, PI * 0.42);
            d.arc(0.0, 0.07, 0.41, -PI * 0.62, PI * 0.42);
            d.slab(Dark, -0.025, -0.44, 0.05, 0.13);
            d.vase(Shaded, 0.0, -0.5, &[(0.0, 0.2), (0.03, 0.2), (0.07, 0.05)]);
            d.round(Plain, 0.0, 0.07, 0.36);
            d.blob(Dark, &[(-0.28, 0.22), (-0.13, 0.34), (0.0, 0.3), (-0.06, 0.18), (-0.17, 0.1), (-0.14, 0.0), (-0.22, 0.04), (-0.3, 0.12)]);
            d.blob(Dark, &[(-0.13, -0.02), (0.0, -0.04), (0.02, -0.13), (-0.08, -0.26), (-0.14, -0.14)]);
            d.blob(Dark, &[(0.08, 0.3), (0.2, 0.3), (0.31, 0.16), (0.24, 0.1), (0.26, -0.02), (0.18, -0.16), (0.11, -0.02), (0.06, 0.08), (0.12, 0.18)]);
        }
        _ => {
            for f in BOTH {
                let mut v = of(|d, _| axe(d), 0, d.s);
                if f < 0.0 {
                    v.iter_mut().flat_map(|o| o.out.iter_mut().chain(&mut o.spine)).for_each(|q| q.x = -q.x);
                }
                d.put(v, 1.0, f * -0.62, 0.0, 0.0);
            }
        }
    }
}

fn home(d: &mut D, n: u32) {
    match n {
        0 => {
            d.slab(Shaded3, 0.17, 0.1, 0.11, 0.28);
            d.slab(Plain, -0.35, -0.45, 0.7, 0.5);
            d.poly(Dark, &[(-0.48, 0.02), (0.48, 0.02), (0.0, 0.44)]);
            d.poly(Plain, &[(-0.32, 0.05), (0.32, 0.05), (0.0, 0.33)]);
            d.heart(Shaded3, 0.0, 0.15, 0.16, 0.0);
            d.slab(Shaded3, -0.08, -0.45, 0.16, 0.32);
            d.round(Plain, 0.045, -0.3, 0.013);
            for x in [-0.22, 0.22] {
                d.slab(Plain, x - 0.075, -0.26, 0.15, 0.17);
                d.cord(&[(x, -0.26), (x, -0.09)]);
                d.cord(&[(x - 0.075, -0.175), (x + 0.075, -0.175)]);
            }
            d.cord(&[(-0.5, -0.45), (0.5, -0.45)]);
        }
        1 => {
            d.bar(Plain, (0.0, 0.18), (0.0, -0.46), 0.05);
            d.poly(Shaded3, &[(0.02, -0.44), (0.2, -0.44), (0.2, -0.37), (0.13, -0.37), (0.13, -0.32), (0.2, -0.32), (0.2, -0.24), (0.02, -0.24)]);
            for i in 0..4 {
                let a = i as f64 * PI / 2.0;
                d.round(Plain, 0.11 * a.cos(), 0.32 + 0.11 * a.sin(), 0.095);
            }
            d.round(Shaded3, 0.0, 0.32, 0.1);
            d.round(Plain, 0.0, 0.32, 0.05);
            for y in [0.12, 0.06] {
                d.slab(Plain, -0.05, y, 0.1, 0.035);
            }
        }
        2 => hammer(d),
        3 => spanner(d),
        4 => {
            let mut v = vec![(-0.5, 0.0), (-0.48, 0.08), (0.2, 0.17), (0.22, -0.17)];
            for i in 0..18 {
                let x = 0.18 - i as f64 * 0.036;
                let y = -0.165 + (0.2 - x) * 0.2;
                v.extend([(x, y - 0.03), (x - 0.018, y)]);
            }
            d.poly(Plain, &v);
            d.blob(Dark, &[(0.18, 0.2), (0.38, 0.22), (0.49, 0.1), (0.5, -0.1), (0.42, -0.23), (0.2, -0.2), (0.24, 0.0)]);
            d.blob(Plain, &[(0.3, 0.1), (0.39, 0.08), (0.41, -0.06), (0.34, -0.12), (0.29, -0.04)]);
        }
        5 => {
            for f in BOTH {
                let q = d.at(f * 0.17, -0.34);
                d.v.push(oval(Shaded3, q, PI / 2.0 + f * 0.35, 0.3 * d.s, 0.22 * d.s));
                d.v.push(oval(Plain, q, PI / 2.0 + f * 0.35, 0.18 * d.s, 0.11 * d.s));
            }
            for f in BOTH {
                d.poly(Plain, &[(f * 0.13, -0.23), (f * 0.065, -0.2), (-f * 0.06, 0.02), (-f * 0.17, 0.48), (-f * 0.09, 0.4), (f * 0.02, 0.06)]);
            }
            d.round(Plain, 0.0, 0.01, 0.022);
        }
        6 => {
            d.slab(Shaded3, -0.2, -0.3, 0.4, 0.58);
            for i in 0..11 {
                let y = -0.26 + i as f64 * 0.05;
                d.cord(&[(-0.2, y), (0.2, y + 0.025)]);
            }
            for y in [0.28, -0.42] {
                d.vase(Shaded, 0.0, y, &[(0.0, 0.29), (0.02, 0.32), (0.1, 0.32), (0.12, 0.29)]);
            }
            d.wire(&[(0.2, 0.1), (0.36, 0.06), (0.4, -0.15), (0.46, -0.3)]);
            d.bar(Plain, (0.42, -0.42), (0.49, 0.12), 0.02);
        }
        7 => {
            for i in 0..9 {
                let a = -0.35 + i as f64 / 8.0 * (PI + 0.7);
                d.cord(&[(0.37 * a.cos(), 0.12 + 0.37 * a.sin()), (0.46 * a.cos(), 0.12 + 0.46 * a.sin())]);
            }
            d.vase(Plain, 0.0, -0.24, &[(0.0, 0.11), (0.1, 0.14), (0.24, 0.25), (0.38, 0.29), (0.54, 0.23), (0.65, 0.0)]);
            d.wire(&[(-0.05, -0.22), (-0.09, 0.08), (-0.045, 0.14), (0.0, 0.06), (0.045, 0.14), (0.09, 0.08), (0.05, -0.22)]);
            for y in [-0.3, -0.36, -0.42] {
                d.slab(Shaded3, -0.12, y, 0.24, 0.045);
            }
            d.vase(Dark, 0.0, -0.49, &[(0.0, 0.04), (0.05, 0.08), (0.07, 0.09)]);
        }
        8 => {
            d.round(Plain, 0.0, 0.0, 0.5);
            d.round(Plain, 0.0, 0.0, 0.43);
            for i in 0..12 {
                let a = i as f64 / 12.0 * TAU;
                let l = if i % 3 == 0 { 0.09 } else { 0.05 };
                d.bar(Dark, (0.39 * a.cos(), 0.39 * a.sin()), ((0.39 - l) * a.cos(), (0.39 - l) * a.sin()), 0.03);
            }
            d.vase(Plain, 0.0, 0.0, &[(0.0, 0.015), (0.2, 0.025), (0.29, 0.0)]);
            d.blade(Plain, 0.0, 0.0, 0.35, 0.21, 0.24, 0.0);
            d.round(Dark, 0.0, 0.0, 0.035);
        }
        9 => {
            for f in BOTH {
                d.vase(Plain, f * 0.27, -0.4, &[(0.0, 0.025), (0.2, 0.018), (0.4, 0.028), (0.6, 0.018), (0.8, 0.025)]);
                d.slab(Dark, -0.35, f * 0.445 - 0.05, 0.7, 0.1);
            }
            d.vase(Plain, 0.0, -0.39, &[(0.0, 0.2), (0.12, 0.2), (0.34, 0.05), (0.39, 0.022), (0.44, 0.05), (0.66, 0.2), (0.78, 0.2)]);
            d.vase(Seeds, 0.0, -0.37, &[(0.0, 0.17), (0.08, 0.15), (0.16, 0.0)]);
            d.vase(Seeds, 0.0, 0.03, &[(0.0, 0.01), (0.1, 0.09), (0.18, 0.15), (0.19, 0.0)]);
            d.cord(&[(0.0, -0.18), (0.0, 0.01)]);
        }
        10 => {
            d.tube(&[(0.16, 0.12), (0.42, 0.2), (0.44, -0.12), (0.2, -0.26)], 0.04);
            d.tube(&[(-0.14, 0.14), (-0.08, 0.32), (0.1, 0.32), (0.18, 0.14)], 0.035);
            d.poly(Shaded3, &[(-0.16, -0.26), (-0.16, -0.14), (-0.38, 0.17), (-0.42, 0.14)]);
            d.bar(Dark, (-0.47, 0.1), (-0.33, 0.22), 0.05);
            d.poly(Shaded3, &[(-0.2, -0.38), (0.24, -0.38), (0.2, 0.14), (-0.16, 0.14)]);
            d.oval(Plain, 0.02, 0.14, 0.0, 0.36, 0.08);
            d.heart(Plain, 0.02, -0.12, 0.17, 0.0);
            for (x, y) in [(-0.46, 0.0), (-0.4, -0.1), (-0.47, -0.17), (-0.38, -0.25)] {
                d.vase(Plain, x, y - 0.03, &[(0.0, 0.0), (0.015, 0.02), (0.03, 0.02), (0.07, 0.0)]);
            }
        }
        11 => {
            d.bar(Shaded3, (0.0, -0.5), (0.0, -0.3), 0.06);
            d.poly(Plain, &[(-0.25, -0.32), (0.25, -0.32), (0.25, 0.1), (0.0, 0.4), (-0.25, 0.1)]);
            for f in BOTH {
                d.bar(Dark, (f * 0.36, 0.0), (-f * 0.035, 0.46), 0.07);
            }
            d.round(Dark, 0.0, 0.05, 0.09);
            d.bar(Plain, (0.0, -0.14), (0.0, -0.08), 0.03);
            for y in [-0.2, -0.26] {
                d.cord(&[(-0.25, y), (0.25, y)]);
            }
            for f in BOTH {
                d.blade(Leaf, f * 0.03, -0.42, if f > 0.0 { 0.5 } else { PI - 0.5 }, 0.2, 0.45, 0.0);
            }
        }
        12 => {
            d.tube(&[(0.0, 0.05), (0.0, -0.3), (0.05, -0.43), (0.14, -0.42), (0.17, -0.34)], 0.035);
            d.cord(&[(0.0, 0.4), (0.0, 0.47)]);
            let e = |x: f64| smooth(&[p(x - 0.0833, 0.0), p(x, 0.035), p(x + 0.0833, 0.0)], false).iter().map(|q| (q.x, q.y)).collect::<Vec<_>>();
            let mut v: Vec<(f64, f64)> = (0..6).flat_map(|i| e(-0.4167 + i as f64 / 6.0)).collect();
            v.extend((1..40).map(|i| i as f64 / 40.0 * PI).map(|a| (0.5 * a.cos(), 0.42 * a.sin())));
            d.poly(Shaded3, &v);
            for x in [-0.333, -0.1667, 0.1667, 0.333] {
                d.wire(&[(0.0, 0.41), (x * 0.72, 0.28), (x, 0.02)]);
            }
            d.cord(&[(0.0, 0.4), (0.0, 0.02)]);
        }
        13 => {
            d.vase(Shaded, 0.0, -0.5, &[(0.0, 0.17), (0.03, 0.17), (0.07, 0.06), (0.16, 0.08), (0.24, 0.09), (0.34, 0.04), (0.46, 0.03)]);
            d.poly(Ribs, &[(-0.36, -0.04), (0.36, -0.04), (0.18, 0.44), (-0.18, 0.44)]);
            d.wire(&[(0.25, -0.04), (0.26, -0.13), (0.25, -0.18)]);
            d.round(Plain, 0.25, -0.2, 0.02);
        }
        14 => {
            for x in [-0.3, 0.3] {
                d.slab(Dark, x - 0.03, -0.46, 0.06, 0.1);
            }
            d.blob(Shaded3, &[(-0.28, -0.1), (-0.3, 0.22), (-0.22, 0.4), (0.0, 0.45), (0.22, 0.4), (0.3, 0.22), (0.28, -0.1)]);
            for (x, y) in [(-0.13, 0.25), (0.0, 0.25), (0.13, 0.25), (-0.065, 0.13), (0.065, 0.13)] {
                d.round(Plain, x, y, 0.018);
            }
            d.slab(Plain, -0.3, -0.36, 0.6, 0.18);
            d.blob(Plain, &[(-0.26, -0.17), (0.0, -0.18), (0.26, -0.17), (0.27, -0.06), (0.0, -0.03), (-0.27, -0.06)]);
            for f in BOTH {
                d.blob(Plain, &[(f * 0.26, -0.37), (f * 0.4, -0.37), (f * 0.42, -0.05), (f * 0.43, 0.06), (f * 0.34, 0.11), (f * 0.25, 0.05), (f * 0.26, -0.08)]);
                d.round(Plain, f * 0.34, 0.02, 0.045);
            }
        }
        15 => gear(d),
        16 => {
            let mut e = D { s: d.s, v: vec![] };
            hammer(&mut e);
            d.put(e.v, 1.0, -0.7, 0.0, 0.0);
            let mut e = D { s: d.s, v: vec![] };
            spanner(&mut e);
            d.put(e.v, 1.0, 0.7, 0.0, 0.0);
        }
        _ => {
            for f in BOTH {
                let mut e = D { s: d.s, v: vec![] };
                e.bar(Plain, (0.0, -0.42), (0.0, 0.16), 0.035);
                e.tube(&[(0.0, -0.4), (0.08, -0.46), (0.0, -0.52), (-0.08, -0.46), (0.0, -0.4)], 0.028);
                if f > 0.0 {
                    e.blob(Shaded3, &[(-0.1, 0.14), (0.1, 0.14), (0.11, 0.32), (0.0, 0.5), (-0.11, 0.32)]);
                    e.wire(&[(0.0, 0.18), (0.0, 0.28), (0.0, 0.36)]);
                } else {
                    e.slab(Plain, -0.12, 0.14, 0.24, 0.045);
                    for x in [-0.1, -0.034, 0.034, 0.1] {
                        e.vase(Plain, x, 0.18, &[(0.0, 0.017), (0.24, 0.015), (0.3, 0.0)]);
                    }
                }
                d.put(e.v, 0.98, f * 0.6, 0.0, 0.0);
            }
        }
    }
}
fn hammer(d: &mut D) {
    d.vase(Shaded, 0.0, -0.5, &[(0.0, 0.045), (0.03, 0.055), (0.3, 0.045), (0.5, 0.03), (0.78, 0.03)]);
    d.blob(Dark, &[(-0.05, 0.27), (-0.05, 0.42), (-0.18, 0.44), (-0.33, 0.32), (-0.2, 0.34), (-0.12, 0.29)]);
    d.slab(Shaded3, 0.05, 0.27, 0.12, 0.13);
    d.slab(Dark, 0.17, 0.24, 0.08, 0.19);
    d.slab(Plain, -0.06, 0.25, 0.12, 0.19);
}
fn spanner(d: &mut D) {
    let mut v = vec![(-0.05, -0.28), (-0.05, 0.22)];
    let c = (0.0, 0.34);
    v.extend((0..=14).map(|i| 3.95 - i as f64 / 14.0 * 2.05).map(|a| (c.0 + 0.155 * a.cos(), c.1 + 0.155 * a.sin())));
    v.extend([(-0.06, 0.36), (0.0, 0.32), (0.06, 0.36)]);
    v.extend((0..=14).map(|i| 1.24 - i as f64 / 14.0 * 2.05).map(|a| (c.0 + 0.155 * a.cos(), c.1 + 0.155 * a.sin())));
    v.extend([(0.05, 0.22), (0.05, -0.28)]);
    v.extend((0..=24).map(|i| 1.15 - i as f64 / 24.0 * (TAU - 0.85)).map(|a| (0.125 * a.cos(), -0.38 + 0.125 * a.sin())));
    d.poly(Plain, &v);
    d.poly(Dark, &(0..6).map(|i| i as f64 / 6.0 * TAU).map(|a| (0.07 * a.cos(), -0.38 + 0.07 * a.sin())).collect::<Vec<_>>());
    d.slab(Plain, -0.022, -0.2, 0.044, 0.36);
}
fn gear(d: &mut D) {
    let n = 12;
    let v: Vec<(f64, f64)> = (0..n).flat_map(|i| [(-0.3, 0.4), (-0.17, 0.5), (0.17, 0.5), (0.3, 0.4)].map(|(t, r)| { let a = (i as f64 + t) / n as f64 * TAU; (r * a.cos(), r * a.sin()) })).collect();
    d.poly(Shaded3, &v);
    d.round(Plain, 0.0, 0.0, 0.31);
    for i in 0..5 {
        let a = i as f64 / 5.0 * TAU + PI / 2.0;
        d.round(Dark, 0.205 * a.cos(), 0.205 * a.sin(), 0.06);
    }
    d.round(Plain, 0.0, 0.0, 0.1);
    d.round(Dark, 0.0, 0.0, 0.05);
}
