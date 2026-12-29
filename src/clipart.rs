//! The clipart library: finished line art that ships with Kerfly. Nothing is drawn here; `examples/make_clipart` writes the
//! file. Every piece is stored in several sizes, because shading that is right at 120 mm would burn black at 50 mm.
use crate::geom::*;
use std::borrow::Cow;
use std::sync::LazyLock;

/// Lines closer than this tend to burn into one dark spot.
pub const TIGHT: f64 = 0.4;

#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    /// The longest side it was drawn for, in mm.
    pub size: f64,
    pub area: (f64, f64),
    /// mm drawn with the laser on
    pub burn: f64,
    /// Distance of the two closest lines; at least 2 mm if nothing is near each other.
    pub closest: f64,
    /// How many lines there are.
    pub count: usize,
    /// The lines themselves stay packed until they are needed.
    lines: Cow<'static, [u8]>,
}

impl Drawing {
    pub fn new(size: f64, area: (f64, f64), burn: f64, closest: f64, paths: &[Path]) -> Drawing {
        let mut o = vec![];
        for l in paths {
            assert!(l.pts.len() < 1 << 15);
            o.extend((((l.pts.len() as u16) << 1) | l.closed as u16).to_le_bytes());
            let mut last = (0i32, 0i32);
            for q in &l.pts {
                let c = ((q.x * UNIT).round() as i32, (q.y * UNIT).round() as i32);
                let (dx, dy) = (c.0 - last.0, c.1 - last.1);
                if dx.abs() < 127 && dy.abs() < 127 {
                    o.extend([dx as i8 as u8, dy as i8 as u8]);
                } else {
                    o.push(0x80);
                    o.extend((dx as i16).to_le_bytes());
                    o.extend((dy as i16).to_le_bytes());
                }
                last = c;
            }
        }
        Drawing { size, area, burn, closest, count: paths.len(), lines: o.into() }
    }
    /// All lines, in mm, Y up, with the lower left corner at 0,0.
    pub fn paths(&self) -> Vec<Path> {
        let mut i = In(&self.lines);
        (0..self.count)
            .map_while(|_| {
                let head = i.u16()?;
                let mut at = (0i32, 0i32);
                let pts = (0..head >> 1)
                    .map(|_| {
                        let a = i.take(1)?[0];
                        let d = if a == 0x80 { (i.i16()?, i.i16()?) } else { (a as i8 as i32, i.take(1)?[0] as i8 as i32) };
                        at = (at.0 + d.0, at.1 + d.1);
                        Some(p(at.0 as f64 / UNIT, at.1 as f64 / UNIT))
                    })
                    .collect::<Option<Vec<P>>>()?;
                Some(Path::new(pts, head & 1 == 1))
            })
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// Never changes, so projects can refer to it.
    pub id: String,
    pub name: String,
    /// One or more, with | between them.
    pub category: String,
    /// More words to find it by.
    pub words: String,
    /// Smallest first.
    pub sizes: Vec<Drawing>,
}

impl Piece {
    /// The drawing to use for a final size: the largest one made for this size or less, so that lines only move apart.
    pub fn at(&self, size: f64) -> &Drawing {
        self.sizes.iter().rev().find(|d| d.size <= size + 0.5).unwrap_or(&self.sizes[0])
    }
    /// Distance of the closest lines at a final size.
    pub fn closest(&self, size: f64) -> f64 {
        let d = self.at(size);
        d.closest * size / d.size
    }
    pub fn categories(&self) -> impl Iterator<Item = &str> {
        self.category.split('|')
    }
    pub fn matches(&self, search: &str) -> bool {
        let all = format!("{} {} {}", self.name, self.category, self.words).to_lowercase();
        search.to_lowercase().split_whitespace().all(|w| all.contains(w))
    }
}

/// A grey picture with soft gradients, to be burnt like a photo.
#[derive(Clone, Debug, PartialEq)]
pub struct Shade {
    pub id: String,
    pub name: String,
    pub category: String,
    pub words: String,
    /// Width and height in pixels
    pub size: (usize, usize),
    /// A JPEG file
    pub file: Cow<'static, [u8]>,
}

impl Shade {
    pub fn categories(&self) -> impl Iterator<Item = &str> {
        self.category.split('|')
    }
    pub fn matches(&self, search: &str) -> bool {
        let all = format!("{} {} {} shaded grey gradient 3d", self.name, self.category, self.words).to_lowercase();
        search.to_lowercase().split_whitespace().all(|w| all.contains(w))
    }
}

/// All grey pictures that ship with Kerfly.
pub fn shades() -> &'static [Shade] {
    static ALL: LazyLock<Vec<Shade>> = LazyLock::new(|| read_shades(include_bytes!("../clipart/shaded.bin")).unwrap_or_default());
    &ALL
}

const SHADES: &[u8] = b"KERFGREY1";

pub fn write_shades(v: &[Shade]) -> Vec<u8> {
    let mut o = SHADES.to_vec();
    o.extend((v.len() as u16).to_le_bytes());
    for q in v {
        for t in [&q.id, &q.name, &q.category, &q.words] {
            o.extend((t.len() as u16).to_le_bytes());
            o.extend(t.as_bytes());
        }
        o.extend((q.size.0 as u16).to_le_bytes());
        o.extend((q.size.1 as u16).to_le_bytes());
        o.extend((q.file.len() as u32).to_le_bytes());
        o.extend(q.file.iter());
    }
    o
}

/// None if the data is damaged.
pub fn read_shades(data: &'static [u8]) -> Option<Vec<Shade>> {
    let mut i = In(data.strip_prefix(SHADES)?);
    (0..i.u16()?)
        .map(|_| {
            let (id, name, category, words) = (i.text()?, i.text()?, i.text()?, i.text()?);
            let size = (i.u16()? as usize, i.u16()? as usize);
            let n = u32::from_le_bytes(i.take(4)?.try_into().ok()?) as usize;
            Some(Shade { id, name, category, words, size, file: i.take(n)?.into() })
        })
        .collect()
}

const MAGIC: &[u8] = b"KERFCLIP1";
/// Coordinates are stored in 1/100 mm.
const UNIT: f64 = 100.0;

/// Everything that ships with Kerfly.
pub fn library() -> &'static [Piece] {
    static ALL: LazyLock<Vec<Piece>> = LazyLock::new(|| read(include_bytes!("../clipart/library.bin")).unwrap_or_default());
    &ALL
}

pub fn find(id: &str) -> Option<&'static Piece> {
    library().iter().find(|q| q.id == id)
}

struct In<'a>(&'a [u8]);
impl<'a> In<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn i16(&mut self) -> Option<i32> {
        Some(self.u16()? as i16 as i32)
    }
    fn f32(&mut self) -> Option<f64> {
        Some(f32::from_le_bytes(self.take(4)?.try_into().ok()?) as f64)
    }
    fn text(&mut self) -> Option<String> {
        let n = self.u16()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }
}

pub fn write(v: &[Piece]) -> Vec<u8> {
    let mut o = MAGIC.to_vec();
    let text = |o: &mut Vec<u8>, t: &str| {
        o.extend((t.len() as u16).to_le_bytes());
        o.extend(t.as_bytes());
    };
    o.extend((v.len() as u16).to_le_bytes());
    for q in v {
        for t in [&q.id, &q.name, &q.category, &q.words] {
            text(&mut o, t);
        }
        o.push(q.sizes.len() as u8);
        for d in &q.sizes {
            for n in [d.size, d.area.0, d.area.1, d.burn, d.closest] {
                o.extend((n as f32).to_le_bytes());
            }
            o.extend((d.count as u16).to_le_bytes());
            o.extend((d.lines.len() as u32).to_le_bytes());
            o.extend(d.lines.iter());
        }
    }
    o
}

/// None if the data is damaged.
pub fn read(data: &'static [u8]) -> Option<Vec<Piece>> {
    let mut i = In(data.strip_prefix(MAGIC)?);
    (0..i.u16()?)
        .map(|_| {
            let (id, name, category, words) = (i.text()?, i.text()?, i.text()?, i.text()?);
            let sizes = (0..i.take(1)?[0])
                .map(|_| {
                    let (size, area, burn, closest) = (i.f32()?, (i.f32()?, i.f32()?), i.f32()?, i.f32()?);
                    let count = i.u16()? as usize;
                    let n = u32::from_le_bytes(i.take(4)?.try_into().ok()?) as usize;
                    Some(Drawing { size, area, burn, closest, count, lines: i.take(n)?.into() })
                })
                .collect::<Option<Vec<Drawing>>>()
                .filter(|v| !v.is_empty())?;
            Some(Piece { id, name, category, words, sizes })
        })
        .collect()
}

/// Lines only, one unit per millimetre.
pub fn svg(paths: &[Path], (w, h): (f64, f64)) -> String {
    use std::fmt::Write;
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.3}mm\" height=\"{h:.3}mm\" viewBox=\"0 0 {w:.3} {h:.3}\">\n<g fill=\"none\" stroke=\"#0000ff\" stroke-width=\"0.2\" stroke-linecap=\"round\" stroke-linejoin=\"round\">\n");
    for q in paths {
        s.push_str("<path d=\"");
        for (i, v) in q.pts.iter().enumerate() {
            let _ = write!(s, "{}{:.2} {:.2}", if i == 0 { "M" } else { "L" }, v.x, h - v.y);
        }
        s.push_str(if q.closed { "Z\"/>\n" } else { "\"/>\n" });
    }
    s + "</g>\n</svg>\n"
}
