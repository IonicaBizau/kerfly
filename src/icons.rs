//! Filled artwork: the drawings of the engraving designer, and the icons and logos of Font Awesome Free (CC BY 4.0, https://fontawesome.com). `scripts/make_icons.py` packs them.
use crate::doc::Sub;
use crate::geom::*;
use crate::import;
use std::sync::LazyLock;

pub const LOGOS: &str = "Logos";
pub const CREDIT: &str = "Font Awesome Free by Fonticons, CC BY 4.0";

#[derive(Debug)]
pub struct Icon {
    /// Style and name, such as `solid/heart`.
    pub id: &'static str,
    pub name: &'static str,
    pub groups: Vec<&'static str>,
    words: &'static str,
    size: (f64, f64),
    path: &'static str,
    even_odd: bool,
}

/// Icons first, then logos, both by name.
pub fn icons() -> &'static [Icon] {
    static ALL: LazyLock<Vec<Icon>> = LazyLock::new(|| {
        let line = |l: &'static str| {
            let v: Vec<&str> = l.split('\t').collect();
            let (&[id, name, groups, words, w, h, path], rule) = v.split_first_chunk::<7>()?;
            Some(Icon { id, name, groups: groups.split('|').collect(), words, size: (w.parse().ok()?, h.parse().ok()?), path, even_odd: rule == ["evenodd"] })
        };
        include_str!("../clipart/icons.tsv").lines().chain(include_str!("../clipart/designer.tsv").lines()).filter_map(line).collect()
    });
    &ALL
}

impl Icon {
    pub fn is_logo(&self) -> bool {
        self.groups[0] == LOGOS
    }
    pub fn words(&self) -> &str {
        self.words
    }
    /// From the engraving designer, not from Font Awesome.
    pub fn is_studio(&self) -> bool {
        self.id.starts_with("studio/")
    }
    pub fn matches(&self, search: &str) -> bool {
        let all = format!("{} {} {}", self.name, self.groups.join(" "), self.words).to_lowercase();
        search.to_lowercase().split_whitespace().all(|w| all.contains(w))
    }
    /// The filled shape: its middle at 0,0 and its longest side 1 mm.
    pub fn shape(&self) -> Vec<Sub> {
        let mut v = import::filled(&self.svg("", 1000.0));
        let b = v.iter().fold(BBox::EMPTY, |b, s| b.union(&s.bbox()));
        if b.is_empty() {
            return vec![];
        }
        let (k, c) = (1.0 / b.w().max(b.h()).max(1e-9), b.center());
        let t = Affine::translate(-c.x, -c.y).then(Affine::scale(k, k));
        for q in v.iter_mut().flat_map(|s| s.paths.iter_mut().chain(s.ink.iter_mut().flatten())) {
            *q = q.transformed(&t);
        }
        v
    }
    /// `turn`: an SVG transform. `width` in mm.
    pub fn svg(&self, turn: &str, width: f64) -> String {
        let (w, h) = self.size;
        let height = width * h / w;
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.3}mm\" height=\"{height:.3}mm\" viewBox=\"0 0 {w} {h}\">\n{}<path{} transform=\"{turn}\" d=\"{}\"/>\n</svg>\n", if self.is_studio() { String::new() } else { format!("<!-- {CREDIT} -->\n") }, if self.even_odd { " fill-rule=\"evenodd\"" } else { "" }, self.path)
    }
    /// As a file, `long` mm on the longest side of what is drawn.
    pub fn file(&self, long: f64, flip: (bool, bool)) -> String {
        let b = import::filled(&self.svg("", 1000.0)).iter().fold(BBox::EMPTY, |b, s| b.union(&s.bbox()));
        let turn = |on: bool, size: f64| if on { (-1, size) } else { (1, 0.0) };
        let ((x, dx), (y, dy)) = (turn(flip.0, self.size.0), turn(flip.1, self.size.1));
        self.svg(&format!("matrix({x} 0 0 {y} {dx} {dy})"), 1000.0 * long / b.w().max(b.h()).max(1e-9))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_has_a_shape() {
        assert_eq!(icons().len(), include_str!("../clipart/icons.tsv").lines().count() + include_str!("../clipart/designer.tsv").lines().count());
        let mut ids = std::collections::HashSet::new();
        std::thread::scope(|t| {
            for part in icons().chunks(icons().len() / 4 + 1) {
                t.spawn(move || {
                    for q in part {
                        let b = q.shape().iter().fold(BBox::EMPTY, |b, s| b.union(&s.bbox()));
                        assert!((b.w().max(b.h()) - 1.0).abs() < 1e-6 && b.center().dist(p(0.0, 0.0)) < 1e-6, "{}: {b:?}", q.id);
                    }
                });
            }
        });
        assert!(icons().iter().all(|q| ids.insert(q.id) && !q.name.is_empty()));
        assert!(icons().iter().filter(|q| q.is_logo()).count() > 500);
    }

    #[test]
    fn files_have_the_size_that_was_asked_for() {
        let q = icons().iter().find(|q| q.id == "brands/github").unwrap();
        for flip in [(false, false), (true, false), (true, true)] {
            let b = import::filled(&q.file(40.0, flip)).iter().fold(BBox::EMPTY, |b, s| b.union(&s.bbox()));
            assert!((b.w().max(b.h()) - 40.0).abs() < 0.01, "{b:?}");
        }
        assert!(q.matches("GitHub logo") && !q.matches("coffee"));
    }
}
