use kerfly::{cam, doc::*, geom::*, job::*};
use std::sync::{Arc, atomic::AtomicBool};

fn vector(paths: Vec<Path>, step: u32) -> Object {
    Object::new("t", step, Affine::IDENTITY, Shape::Vector(Arc::new(vec![Sub { paths, even_odd: true, ..Default::default() }])))
}
fn project(objs: Vec<Object>) -> Project {
    let mut q = Project::default();
    objs.into_iter().for_each(|o| {
        q.add(o);
    });
    q
}
fn build(q: &Project, m: &Machine) -> Job {
    cam::build(q, m, true, &AtomicBool::new(false)).ok().unwrap()
}
fn burnt(j: &Job) -> f64 {
    j.moves.windows(2).filter(|w| w[1].power() > 0.0).map(|w| w[0].p().dist(w[1].p())).sum()
}

#[test]
fn engraves_before_cutting_and_holes_before_outline() {
    let q = project(vec![
        vector(vec![Path::rect(10., 10., 50., 50.), Path::rect(20., 20., 5., 5.)], 4),
        vector(vec![Path::rect(30., 30., 10., 10.)], 1),
    ]);
    let j = build(&q, &Machine::default());
    let kinds: Vec<OpKind> = j.events.iter().filter_map(|e| if let Event::Step { kind, .. } = &e.1 { Some(*kind) } else { None }).collect();
    assert_eq!(kinds, [OpKind::Engrave, OpKind::Cut]);
    let cut = &j.moves[j.events[1].0..];
    let hole = cut.iter().position(|m| m.p().dist(p(20., 20.)) < 0.01).unwrap();
    let outer = cut.iter().position(|m| m.p().dist(p(10., 10.)) < 0.01).unwrap();
    assert!(hole < outer);
}

#[test]
fn engraving_covers_the_area_and_stays_on_the_bed() {
    let q = project(vec![vector(vec![Path::rect(0., 0., 40., 10.)], 1)]);
    let m = Machine::default();
    let j = build(&q, &m);
    assert!((burnt(&j) * 0.1 - 400.0).abs() < 12.0, "{}", burnt(&j) * 0.1);
    let t = j.travel.unwrap();
    assert!(t.min.x >= 0.0 && t.min.y >= 0.0);
    assert!(t.max.x > 41.0, "has run-up on the free side");
}

#[test]
fn far_apart_islands_are_not_swept_together() {
    let sq = |x: f64| vector(vec![Path::rect(x, 20., 10., 10.)], 1);
    let secs = |v| build(&project(v), &Machine::default()).seconds;
    let (one, near, far) = (secs(vec![sq(20.)]), secs(vec![sq(20.), sq(32.)]), secs(vec![sq(20.), sq(320.)]));
    assert!(far < one * 2.0 + 4.0, "{far} vs {one}");
    assert!(near < one * 1.5, "close islands share a sweep: {near} vs {one}");
}

#[test]
fn tall_narrow_areas_are_swept_along_their_long_side() {
    let q = |w, h| build(&project(vec![vector(vec![Path::rect(50., 50., w, h)], 1)]), &Machine::default()).seconds;
    assert!((q(4.0, 100.0) / q(100.0, 4.0) - 1.0).abs() < 0.1);
}

#[test]
fn kerf_grows_parts_and_shrinks_holes() {
    let mut q = project(vec![vector(vec![Path::rect(10., 10., 50., 50.), Path::rect(20., 20., 10., 10.)], 4)]);
    q.steps[3].kerf = 0.2;
    q.steps[3].overcut = 0.0;
    let j = build(&q, &Machine::default());
    let b = j.burn.unwrap();
    assert!((b.w() - 50.2).abs() < 0.01, "{}", b.w());
    assert!((burnt(&j) - (4.0 * 50.2 + 4.0 * 9.8)).abs() < 0.1, "{}", burnt(&j));
}

#[test]
fn tabs_leave_bridges() {
    let mut q = project(vec![vector(vec![Path::rect(10., 10., 50., 50.)], 4)]);
    q.steps[3].tabs = 4;
    q.steps[3].tab_width = 1.0;
    q.steps[3].overcut = 0.0;
    assert!((burnt(&build(&q, &Machine::default())) - 196.0).abs() < 0.01);
    // The first bridge spans 24.5 to 25.5 mm: a long overcut must not cut through it.
    q.steps[3].overcut = 30.0;
    assert!((burnt(&build(&q, &Machine::default())) - 196.0 - 29.0).abs() < 0.01);
}

#[test]
fn time_estimate_matches_hand_calculation() {
    let m = Machine { accel: [1000.0; 2], ..Default::default() };
    let mut j = Job::default();
    j.push(p(0., 0.), 6000., RAPID);
    j.push(p(100., 0.), 6000., 5000);
    j.finish(&m);
    // 100 mm/s, 1000 mm/s²: 0.1 s up, 0.1 s down, 90 mm cruising
    assert!((j.seconds - 1.1).abs() < 0.01, "{}", j.seconds);
}

#[test]
fn gcode_is_safe_compact_and_resumable() {
    let q = project(vec![vector(vec![Path::rect(10., 10., 50., 50.)], 4), vector(vec![Path::rect(30., 30., 10., 10.)], 1)]);
    let m = Machine::default();
    let j = build(&q, &m);
    let g: Vec<String> = j.gcode(&m, p(0., 0.), 0).collect();
    let mut s = 0i64;
    for l in &g {
        if let Some(i) = l.find('S') {
            s = l[i + 1..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap();
        }
        assert!(l.len() < 70);
        assert!(!(l.starts_with("G0") && s != 0), "travel with laser on: {l}");
    }
    assert_eq!(g[g.len() - 4..], ["S0", "M5", "G4P0.1", "M9"]);
    let half = j.moves.len() / 2;
    let r: Vec<String> = j.gcode(&m, p(0., 0.), half).collect();
    assert!(r.iter().take(8).any(|l| l.starts_with("M4")));
    let tail = 20;
    assert_eq!(r[r.len() - tail..], g[g.len() - tail..]);
}

#[test]
fn dense_photo_never_outruns_the_serial_link() {
    let (w, h) = (400usize, 60usize);
    let luma = (0..w * h).map(|i| ((i * 7919) % 256) as u8).collect();
    for tone in Tone::ALL {
        let mut q = Project::default();
        q.steps[1].speed = 9000.0;
        q.add(Object::new("p", 2, Affine::scale(0.1, 0.1).then(Affine::translate(100., 100.)), Shape::Picture(Arc::new(Picture { w, h, luma: Vec::clone(&luma) }), Adjust { tone, ..Default::default() })));
        let m = Machine::default();
        let j = build(&q, &m);
        let bytes: usize = j.gcode(&m, p(0., 0.), 0).map(|l| l.len() + 1).sum();
        // nominal duration if the machine ran each move at its programmed feed
        let secs: f64 = j.moves.windows(2).map(|w| w[0].p().dist(w[1].p()) / (w[1].feed as f64 / 60.0)).sum();
        assert!(bytes as f64 / secs < 11520.0, "{tone:?}: {} B/s", bytes as f64 / secs);
    }
}

#[test]
fn big_photo_is_fast_to_prepare() {
    let (w, h) = (4000usize, 4000usize);
    let luma = (0..w * h).map(|i| ((i % w) * 255 / w) as u8 ^ ((i / w) / 16) as u8).collect();
    let mut q = Project::default();
    q.add(Object::new("p", 2, Affine::scale(0.1, 0.1), Shape::Picture(Arc::new(Picture { w, h, luma }), Adjust::default())));
    let t = std::time::Instant::now();
    let j = build(&q, &Machine::default());
    eprintln!("400x400 mm photo: {} moves in {:?}, burn time {:.0} min", j.moves.len(), t.elapsed(), j.seconds / 60.0);
}

#[test]
fn sweep_correction_stays_on_the_bed() {
    let q = project(vec![vector(vec![Path::rect(0., 0., 400., 5.)], 1)]);
    let m = Machine { scan_offset: vec![(4000.0, -0.2)], ..Default::default() };
    let j = build(&q, &m);
    assert!(j.moves.iter().all(|m| m.x >= 0.0 && m.x <= 400.0));
}

#[test]
fn continuing_finds_the_right_depth_again() {
    let mut q = project(vec![vector(vec![Path::rect(10., 10., 50., 50.)], 4)]);
    let st = q.steps.iter_mut().find(|s| s.kind == OpKind::Cut).unwrap();
    (st.passes, st.z_step) = (3, 1.0);
    let m = Machine { has_z: true, ..Default::default() };
    let j = build(&q, &m);
    let zs: Vec<usize> = j.events.iter().filter(|e| matches!(e.1, Event::Z(_))).map(|e| e.0).collect();
    // Inside the second pass the head must be 1 mm below the start, however often the job was continued.
    let mut g = j.gcode(&m, p(0., 0.), zs[0] + 1);
    g.z0 = Some(5.0);
    let g: Vec<String> = g.collect();
    assert!(g.iter().any(|l| l == "S0G0Z4"), "{g:?}");
    assert_eq!(g.iter().filter(|l| l.contains("G91")).count(), 2);
}

#[test]
fn kerf_sees_holes_in_other_objects_and_keeps_shared_edges() {
    let mut q = Project::default();
    q.steps[3].kerf = 0.2;
    let mut add = |v: Vec<Path>| {
        let subs = v.into_iter().map(|q| Sub { paths: vec![q], even_odd: true, ..Default::default() }).collect();
        q.add(Object::new("x", 4, Affine::IDENTITY, Shape::Vector(std::sync::Arc::new(subs))));
    };
    add(vec![Path::rect(10., 10., 40., 40.)]);
    add(vec![Path::rect(20., 20., 10., 10.)]); // a hole drawn by itself
    add(vec![Path::rect(100., 10., 20., 20.), Path::rect(120., 10., 20., 20.)]); // side by side
    let j = cam::build(&q, &Machine::default(), true, &std::sync::atomic::AtomicBool::new(false)).ok().unwrap();
    let cut: Vec<(P, P)> = j.moves.windows(2).filter(|w| w[1].power() > 0.0).map(|w| (w[0].p(), w[1].p())).collect();
    let upright = |x: f64, y: f64| cut.iter().any(|(a, b)| (a.x - x).abs() < 0.01 && (b.x - x).abs() < 0.01 && a.y.min(b.y) < y && a.y.max(b.y) > y);
    assert!(upright(9.9, 25.0) && upright(50.1, 25.0), "the part grows");
    assert!(upright(20.1, 25.0) && upright(29.9, 25.0), "the hole shrinks");
    assert!(upright(120.1, 20.0) || upright(119.9, 20.0), "neighbours are cut apart");
}

/// One outline drawn at 100 mm/s with 30 % power. Returns the beam-on points, the start first.
fn outline(q: Path, overcut: f64) -> (Job, Vec<P>) {
    let mut prj = project(vec![vector(vec![q], 3)]);
    (prj.steps[2].speed, prj.steps[2].power, prj.steps[2].overcut) = (6000.0, 30.0, overcut);
    let j = build(&prj, &Machine::default());
    assert!(j.moves[0].is_rapid() && j.moves[1..].iter().all(|m| m.s == 3000 && m.feed == 6000), "same power and speed throughout");
    let pts = j.moves.iter().map(|m| m.p()).collect();
    (j, pts)
}
fn length(v: &[P]) -> f64 {
    v.windows(2).map(|w| w[0].dist(w[1])).sum()
}

#[test]
fn overcut_goes_past_the_corner_of_a_rectangle() {
    let (j, v) = outline(Path::rect(10., 10., 10., 6.), 2.0);
    assert_eq!(v, [p(10., 10.), p(20., 10.), p(20., 16.), p(10., 16.), p(10., 10.), p(12., 10.)]);
    let g: Vec<String> = j.gcode(&Machine::default(), p(0., 0.), 0).collect();
    assert_eq!(g[3..], ["; Draw line", "M5", "M9", "M4S0", "G0X10Y10", "G1X20S300F6000", "Y16", "X10", "Y10", "X12", "S0", "M5", "G4P0.1", "M9"]);
}

#[test]
fn overcut_follows_the_path_over_short_segments() {
    let q = Path::new(vec![p(10., 10.), p(10.5, 10.), p(10.5, 10.5), p(20., 10.5), p(20., 20.), p(10., 20.)], true);
    let (_, v) = outline(q, 2.0);
    assert_eq!(v[6..], [p(10., 10.), p(10.5, 10.), p(10.5, 10.5), p(11.5, 10.5)]);
}

#[test]
fn overcut_is_at_most_one_lap() {
    let (_, v) = outline(Path::rect(10., 10., 0.5, 0.25), 2.0);
    assert_eq!(v.len(), 9);
    assert_eq!(v[..5], v[4..], "exactly the same lap again");
}

#[test]
fn overcut_follows_a_curve() {
    let (_, v) = outline(Path::ellipse(p(50., 50.), 5., 5.), 3.0);
    let end = v.iter().skip(1).position(|q| *q == v[0]).unwrap() + 1;
    let extra = &v[end..];
    assert!(extra.len() > 3 && (length(extra) - 3.0).abs() < 0.001, "{}", length(extra));
    assert!(extra.iter().all(|q| (q.dist(p(50., 50.)) - 5.0).abs() < 0.02));
}

#[test]
fn no_overcut_on_open_paths_or_when_switched_off() {
    let (_, v) = outline(Path::new(vec![p(10., 10.), p(20., 10.), p(20., 20.)], false), 2.0);
    assert!((length(&v) - 20.0).abs() < 1e-6);
    let (_, v) = outline(Path::rect(10., 10., 10., 6.), 0.0);
    assert_eq!(v.len(), 5);
    assert_eq!(v[0], v[4], "still closed");
}

#[test]
fn passes_of_a_single_outline_run_into_each_other() {
    let mut q = project(vec![vector(vec![Path::rect(10., 10., 10., 6.)], 4)]);
    q.steps[3].passes = 3;
    let j = build(&q, &Machine::default());
    assert_eq!(j.moves.iter().filter(|m| m.is_rapid()).count(), 1);
    assert!((burnt(&j) - 98.0).abs() < 0.01);
}

#[test]
fn travel_is_dark_and_power_follows_the_machine_scale() {
    for constant in [false, true] {
        let mut q = project(vec![vector(vec![Path::rect(10., 10., 10., 6.), Path::rect(40., 10., 10., 6.)], 3), vector(vec![Path::rect(70., 10., 5., 5.)], 1)]);
        (q.steps[2].power, q.constant_power) = (40.0, constant);
        let m = Machine { s_max: 255.0, ..Default::default() };
        let g: Vec<String> = build(&q, &m).gcode(&m, p(0., 0.), 0).collect();
        let on = |c: &str| g.iter().any(|l| l.starts_with(c));
        assert_eq!((on("M3"), on("M4")), (constant, !constant));
        assert!(g.iter().any(|l| l.contains("S102")), "40 % of 255");
        let (mut s, mut rapid, mut travels) = (0.0, false, 0);
        for l in g.iter().filter(|l| !l.starts_with(';')) {
            if let Some(i) = l.find('S') {
                s = l[i + 1..].split(|c: char| !c.is_ascii_digit()).next().unwrap().parse().unwrap();
            }
            rapid = if l.starts_with("G0") { true } else if l.starts_with("G1") { false } else { rapid };
            if rapid && l.contains(['X', 'Y']) {
                travels += 1;
                assert_eq!(s, 0.0, "{l}");
            }
        }
        assert!(travels > 2);
    }
}
