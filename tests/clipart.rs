//! The clipart library that ships with Kerfly, and the program that draws it.
use kerfly::clipart::*;
use std::collections::HashSet;

#[allow(dead_code)]
#[path = "../examples/make_clipart/draw.rs"]
mod draw;
#[allow(dead_code)]
#[path = "../examples/make_clipart/figures.rs"]
mod figures;
#[allow(dead_code)]
#[path = "../examples/make_clipart/kitchen.rs"]
mod kitchen;
#[allow(dead_code)]
#[path = "../examples/make_clipart/occasions.rs"]
mod occasions;
#[allow(dead_code)]
#[path = "../examples/make_clipart/shade.rs"]
mod shade;
use draw::{Layout, Recipe, Spec, What};

fn recipe(name: &str) -> Recipe {
    Recipe::parse(&std::fs::read_to_string(format!("{}/clipart/recipes/{name}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap()
}

#[test]
fn hundreds_of_pieces_in_three_sizes() {
    let all = library();
    assert!(all.len() >= 850, "{}", all.len());
    assert_eq!(all.iter().map(|q| &q.id).collect::<HashSet<_>>().len(), all.len(), "every id is there once");
    assert_eq!(all.iter().map(|q| &q.name).collect::<HashSet<_>>().len(), all.len(), "every name is there once");
    for q in all {
        assert_eq!(q.sizes.iter().map(|d| d.size).collect::<Vec<_>>(), [50.0, 75.0, 120.0], "{}", q.id);
    }
}

#[test]
fn nothing_leaves_the_size_and_no_lines_touch() {
    for q in library() {
        for d in &q.sizes {
            let v = d.paths();
            assert_eq!(v.len(), d.count, "{} {} is damaged", q.id, d.size);
            assert!(d.area.0.max(d.area.1) <= d.size + 1e-3, "{} {}", q.id, d.size);
            assert!(v.iter().flat_map(|l| &l.pts).all(|c| c.x >= 0.0 && c.y >= 0.0 && c.x <= d.area.0 + 0.011 && c.y <= d.area.1 + 0.011), "{} {}", q.id, d.size);
            assert!(v.iter().all(|l| l.len() >= 0.55), "{} {} has crumbs", q.id, d.size);
            assert!(d.closest >= TIGHT - 0.005, "{} {}: {}", q.id, d.size, d.closest);
        }
    }
    // The stored value is true: measure some again.
    for q in library().iter().step_by(9) {
        for d in &q.sizes {
            let again = draw::closest(&d.paths()).unwrap_or(2.0);
            // At a pointed tip, more than a millimetre apart, rounding moves the place that is measured.
            assert!((again.min(1.0) - d.closest.min(1.0)).abs() < 0.03, "{} {}: {again} is not {}", q.id, d.size, d.closest);
        }
    }
}

#[test]
fn drawing_again_gives_the_same_lines() {
    let olive = |seed| draw::draw(&Spec { seed, ..Spec::new(What::Plant(recipe("olive-branch"), Layout::Corner), 75.0) }).paths;
    assert!(olive(1) == olive(1) && olive(1) != olive(2));
    let mandala = Spec::new(What::Figure(figures::Figure::Mandala, 3), 50.0);
    for (id, spec) in [("olive-branch-corner", Spec::new(What::Plant(recipe("olive-branch"), Layout::Corner), 50.0)), ("mandala-4", mandala)] {
        let a = draw::draw(&spec);
        let stored = &find(id).unwrap().sizes[0];
        let new = Drawing::new(50.0, a.area, a.burn, a.closest.unwrap_or(2.0), &a.paths);
        let (new, old) = (new.paths(), stored.paths());
        // The library was drawn on Windows. Other systems round sines a little differently, which can move or drop a line.
        let length = |v: &[kerfly::geom::Path]| v.iter().map(|q| q.len()).sum::<f64>();
        let alike = new.len().abs_diff(old.len()) * 50 <= old.len() && (length(&new) / length(&old) - 1.0).abs() < 0.02;
        assert!(if cfg!(windows) { new == old } else { alike }, "{id}: {} lines, {} stored: run `cargo run --release --example make_clipart`", new.len(), old.len());
    }
}

#[test]
fn shading_gets_wider_or_denser_with_the_size_but_never_too_dense() {
    let q = find("oak-corner").unwrap();
    assert_eq!((q.at(30.0).size, q.at(74.0).size, q.at(75.0).size, q.at(119.0).size, q.at(500.0).size), (50.0, 50.0, 75.0, 75.0, 120.0));
    for size in [50.0, 60.0, 74.0, 75.0, 119.0, 120.0, 400.0] {
        assert!(q.closest(size) >= TIGHT - 0.005, "{size}");
    }
    assert!(q.closest(25.0) < TIGHT);
}

#[test]
fn search_finds_by_name_category_and_meaning() {
    let n = |t: &str| library().iter().filter(|q| q.matches(t)).count();
    // Laurels and hearts are in the category Wreaths, too.
    assert_eq!(n("olive wreath"), 3);
    assert!(n("christmas") > 10 && n("WREATH") > 25 && n("mandala") >= 30);
    assert_eq!((n(""), n("steam engine")), (library().len(), 0));
}

#[test]
fn bad_recipes_are_refused_with_a_reason() {
    for bad in ["{}", "nonsense", r#"{"name":"x","about":"","along":[],"tip":[{"part":"rocket","size":0.2}]}"#, r#"{"name":"x","about":"","along":[],"tip":[{"part":"leaf","size":90}]}"#] {
        let e = Recipe::parse(bad).unwrap_err();
        assert!(!e.is_empty(), "{bad}");
    }
}

#[test]
fn exported_files_come_back_at_the_same_size() {
    let d = &find("holly-wreath").unwrap().sizes[1];
    let got = kerfly::import::svg(svg(&d.paths(), d.area).as_bytes(), "x", None).unwrap();
    let b = got.objects.iter().fold(kerfly::geom::BBox::EMPTY, |b, o| b.union(&o.1.bbox()));
    assert!((b.w().max(b.h()) - 75.0).abs() < 0.8, "{b:?}");
    assert!(got.objects.iter().all(|o| o.0 == kerfly::doc::OpKind::Score), "lines to draw, not to cut");
}

#[test]
fn grey_pictures_have_real_gradients_on_white_paper() {
    let all = shades();
    assert!(all.len() >= 500, "{}", all.len());
    assert_eq!(all.iter().map(|q| &q.id).collect::<HashSet<_>>().len(), all.len(), "every id is there once");
    std::thread::scope(|t| {
        for part in all.chunks(all.len() / 4 + 1) {
            t.spawn(move || {
                for q in part {
                    let pic = kerfly::import::decode_picture(&q.file).unwrap();
                    assert_eq!((pic.w, pic.h), q.size, "{}", q.id);
                    assert_eq!(pic.w.max(pic.h), shade::SIDE, "{}", q.id);
                    let mut n = [0usize; 16];
                    pic.luma.iter().for_each(|v| n[*v as usize / 16] += 1);
                    let ink: usize = n[..15].iter().sum();
                    // Neither black spots nor plain outlines: many different greys.
                    assert!(n[..15].iter().filter(|c| **c * 100 > ink).count() >= 6, "{}: {n:?}", q.id);
                    assert!(q.id.starts_with("scene") || n[0] + n[1] < ink * 6 / 10, "{} is too dark: {n:?}", q.id);
                }
            });
        }
    });
    // The stored file is what the program makes.
    let new = shade::relief(&Spec::new(What::Figure(figures::Figure::Motif(0), 0), 75.0));
    let q = all.iter().find(|q| q.id == "religious-1").unwrap();
    let old = kerfly::import::decode_picture(&q.file).unwrap();
    let off: u64 = new.luma.iter().zip(&old.luma).map(|(a, b)| a.abs_diff(*b) as u64).sum();
    assert!(new.luma.len() == old.luma.len() && off / (new.luma.len() as u64) < 3, "run `cargo run --release --example make_clipart`");
}
