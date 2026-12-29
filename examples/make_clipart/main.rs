//! Draws the clipart library and writes it to clipart/library.bin.
//!
//!     cargo run --release --example make_clipart            all of it
//!     cargo run --release --example make_clipart -- DIR     also as SVG and JPEG files, to look at
//!     ... -- DIR WORD     only the grey pictures whose id begins with WORD, as JPEG files, to look at
mod draw;
mod figures;
mod kitchen;
mod occasions;
mod shade;
use draw::*;
use kerfly::clipart::{Drawing, Piece, Shade, read_shades, svg, write, write_shades};

/// Looked at and left out: too crowded to engrave well.
const LEFT_OUT: &[&str] = &[
    "barley-frame", "wheat-frame", "hops-frame", "grapevine-frame", "maple-frame", "fern-frame", "lavender-frame", "barley-heart", "wheat-heart", "fern-heart", "lavender-heart", "bluebell-bouquet",
];
const SIZES: [f64; 3] = [50.0, 75.0, 120.0];

fn sentence(t: &str) -> String {
    let mut c = t.chars();
    c.next().map(|a| a.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Everything there is to draw: id, name, category, words to find it by.
fn all() -> Vec<([String; 4], What)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("clipart/recipes");
    let mut files: Vec<_> = std::fs::read_dir(&dir).expect("clipart/recipes exists").map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    let mut v = vec![];
    for f in files {
        let r = Recipe::parse(&std::fs::read_to_string(&f).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        let id = f.file_stem().unwrap().to_string_lossy().to_string();
        for l in Layout::ALL {
            let cat = match l {
                Layout::Corner => "Corners",
                Layout::Border | Layout::Divider => "Borders",
                Layout::Wreath | Layout::Laurel | Layout::Heart => "Wreaths",
                Layout::Frame => "Frames",
                Layout::Sprig => "Branches",
                Layout::Bouquet => "Bouquets",
            };
            let extra = if r.about.contains("christmas") { "|Christmas" } else if ["rose", "eucalyptus"].contains(&id.as_str()) { "|Wedding and love" } else { "" };
            v.push(([format!("{id}-{}", l.label()), format!("{} {}", r.name, l.label()), format!("{cat}{extra}"), format!("plant {}", r.about)], What::Plant(r.clone(), l)));
        }
    }
    for (f, n, cat, name, names) in figures::FIGURES {
        for i in 0..*n {
            let title = names.get(i as usize).map_or_else(|| format!("{name} {}", i + 1), |t| t.to_string());
            v.push(([format!("{}-{}", format!("{f:?}").to_lowercase(), i + 1), sentence(&title), cat.to_string(), name.to_lowercase()], What::Figure(*f, i)));
        }
    }
    for (i, name) in kitchen::emblem_names().into_iter().enumerate() {
        v.push(([format!("emblem-{}", i + 1), name, "Emblems".into(), "kitchen badge logo round".into()], What::Figure(figures::Figure::Emblem, i as u32)));
    }
    for (k, set) in occasions::SETS.iter().enumerate() {
        for (i, name) in set.names.iter().enumerate() {
            v.push(([format!("{}-{}", set.id, i + 1), name.to_string(), set.category.into(), set.words.into()], What::Figure(figures::Figure::Motif(k as u8), i as u32)));
        }
    }
    v.retain(|q| !LEFT_OUT.contains(&q.0[0].as_str()));
    v
}

/// Does it make a good picture with soft gradients? Frames, borders and thin ornaments do not.
fn shaded((text, what): &([String; 4], What)) -> bool {
    use figures::Figure::*;
    match what {
        What::Plant(_, l) => matches!(l, Layout::Wreath | Layout::Sprig | Layout::Bouquet),
        What::Figure(Mandala | Snowflake | Flourish | Arrow | Badge | Emblem, _) => false,
        _ => !["religious-26", "halloween-4", "party-9"].contains(&text[0].as_str()),
    }
}

/// Runs `f` for every number on several cores; the results are in order.
fn spread<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(vec![]);
    std::thread::scope(|t| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get().min(6)) {
            t.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= n {
                        break;
                    }
                    let q = f(i);
                    done.lock().unwrap().push((i, q));
                }
            });
        }
    });
    let mut v = done.into_inner().unwrap();
    v.sort_by_key(|q| q.0);
    v.into_iter().map(|q| q.1).collect()
}

fn pictures(list: &[([String; 4], What)], only: &str) -> Vec<Shade> {
    let pack = |[id, name, category, words]: [String; 4], q: shade::Gray| {
        let mut file = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, 84).encode(&q.luma, q.w as u32, q.h as u32, image::ExtendedColorType::L8).expect("can be packed");
        Shade { id, name, category, words, size: (q.w, q.h), file: file.into() }
    };
    let own: Vec<_> = list.iter().filter(|q| shaded(q) && q.0[0].starts_with(only)).collect();
    let mut v = spread(own.len(), |i| pack(own[i].0.clone(), shade::relief(&Spec::new(own[i].1.clone(), 75.0))));
    let scenes: Vec<([String; 4], usize, bool)> = (0..shade::SCENES.len() * 2)
        .map(|i| (i / 2, i % 2 == 1))
        .map(|(n, round)| ([format!("scene-{}{}", n + 1, if round { "-round" } else { "" }), format!("{}{}", shade::SCENES[n], if round { ", round" } else { "" }), "Landscapes".into(), "scene view nature sky background".into()], n, round))
        .filter(|q| q.0[0].starts_with(only))
        .collect();
    v.extend(spread(scenes.len(), |i| pack(scenes[i].0.clone(), shade::scene(scenes[i].1, scenes[i].2))));
    v
}

fn main() {
    let out = std::env::args().nth(1);
    let list = all();
    let only = std::env::args().nth(2);
    let grey = pictures(&list, only.as_deref().unwrap_or(""));
    if let Some(out) = &out {
        for q in &grey {
            std::fs::write(format!("{out}/{}.jpg", q.id), &q.file).unwrap();
        }
    }
    if only.is_some() {
        return;
    }
    let data: &'static [u8] = write_shades(&grey).leak();
    assert_eq!(read_shades(data).expect("can be read again").len(), grey.len());
    std::fs::write(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("clipart/shaded.bin"), data).unwrap();
    println!("{} grey pictures, {} kB", grey.len(), data.len() / 1000);
    let v: Vec<Piece> = spread(list.len(), |i| {
        let (text, what) = list[i].clone();
        let sizes = SIZES
            .iter()
            .map(|s| {
                let a = draw(&Spec::new(what.clone(), *s));
                Drawing::new(*s, a.area, a.burn, a.closest.unwrap_or(2.0), &a.paths)
            })
            .collect();
        let [id, name, category, words] = text;
        Piece { id, name, category, words, sizes }
    });
    for q in &v {
        for d in &q.sizes {
            if let Some(out) = &out {
                std::fs::write(format!("{out}/{}-{:.0}.svg", q.id, d.size), svg(&d.paths(), d.area)).unwrap();
            }
            if d.closest < 0.4 || d.count < 4 {
                println!("CHECK {} at {}: {} lines, closest {:.2} {:?}", q.id, d.size, d.count, d.closest, nearest(&d.paths()));
            }
        }
    }
    let data: &'static [u8] = write(&v).leak();
    assert_eq!(kerfly::clipart::read(data).expect("can be read again").len(), v.len());
    let to = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("clipart/library.bin");
    std::fs::write(&to, data).unwrap();
    println!("{} pieces, {} kB", v.len(), data.len() / 1000);
}
