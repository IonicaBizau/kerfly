use kerfly::{doc::*, geom::*, job::*, tools::*};

fn burnt(j: &Job) -> Vec<(P, P)> {
    j.moves.windows(2).filter(|w| w[1].power() > 0.0).map(|w| (w[0].p(), w[1].p())).collect()
}

/// Draw the burnt lines into a fake phone photo: perspective, uneven light, noise and blur that depends on the spot.
fn photo(map: &BedMap, jobs: &[Job], view: &Homography, w: usize, h: usize, beam: impl Fn(P, usize) -> f64) -> Picture {
    let mut dark = vec![0.0f64; w * h];
    let px = view.apply(p(200., 200.)).dist(view.apply(p(201., 200.)));
    for (k, j) in jobs.iter().enumerate() {
        for (a, b) in burnt(j) {
            let sigma_mm = beam(a, k) / 2.35;
            let sigma = (sigma_mm * px).hypot(0.6);
            let (qa, qb) = (view.apply(a), view.apply(b));
            let r = (sigma * 4.0).ceil() + 1.0;
            let bb = BBox::new(qa, qb).grow(r, r);
            for y in bb.min.y.max(0.) as usize..(bb.max.y as usize).min(h - 1) {
                for x in bb.min.x.max(0.) as usize..(bb.max.x as usize).min(w - 1) {
                    let d = seg_dist(p(x as f64 + 0.5, y as f64 + 0.5), qa, qb);
                    dark[y * w + x] += 0.08 / sigma_mm.max(0.03) * 0.5 * (-d * d / (2.0 * sigma * sigma)).exp();
                }
            }
        }
    }
    let _ = map;
    let luma = dark
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let light = 215.0 - 40.0 * (i % w) as f64 / w as f64;
            let noise = ((i as u64).wrapping_mul(6364136223846793005) >> 60) as f64 - 7.5;
            (light * (1.0 - 0.8 * d.min(1.0)) + noise * 0.6).clamp(0.0, 255.0) as u8
        })
        .collect();
    Picture { w, h, luma }
}

fn setup(heights: Vec<f64>) -> (Machine, BedMap, Homography, [P; 4]) {
    let m = Machine::default();
    let map = BedMap { heights, ..BedMap::covering(&m, 5) };
    let clicks = [p(260., 3050.), p(3200., 2990.), p(3090., 190.), p(330., 150.)];
    let view = Homography::new(map.targets(), clicks).unwrap();
    // The user clicks a few pixels off.
    (m, map, view, clicks.map(|c| c + p(3.0, -2.0)))
}

#[test]
fn photo_of_a_tilted_bed_is_diagnosed_with_direction_and_amount() {
    let (m, map, view, clicks) = setup(vec![-2.0, -1.0, 0.0, 1.0, 2.0]);
    let jobs: Vec<Job> = (0..5).map(|k| map.pass(k, &m)).collect();
    // The surface rises 1.5 mm from left to right, centred on zero.
    let surface = |q: P| (q.x - 200.0) / 376.0 * 1.5;
    let pic = photo(&map, &jobs, &view, 3400, 3250, |q, k| 0.1f64.hypot(0.16 * (map.heights[k] - surface(q))));
    let r = read_photo(&map, &pic, clicks).unwrap();
    for j in 0..5 {
        for i in 0..5 {
            let want = surface(map.center(i, j));
            let got = r[j * 5 + i].height.unwrap();
            assert!((got - want).abs() < 0.45, "cell {i},{j}: {got:.2} vs {want:.2}");
        }
    }
    let (head, todo) = diagnose(&map, &r).unwrap();
    assert!(head.contains("right side") && head.contains("too high"), "{head} / {todo}");
}

#[test]
fn single_pass_photo_finds_the_blurry_corner() {
    let (m, map, view, clicks) = setup(vec![0.0]);
    let pic = photo(&map, &[map.pass(0, &m)], &view, 3400, 3250, |q, _| if q.dist(p(388., 388.)) < 110.0 { 0.35 } else { 0.1 });
    let r = read_photo(&map, &pic, clicks).unwrap();
    let blur = |i: usize, j: usize| r[j * 5 + i].blur.unwrap();
    assert!(blur(4, 4) > 0.6, "{}", blur(4, 4));
    assert!(blur(0, 0) < 0.25 && blur(2, 2) < 0.25, "{} {}", blur(0, 0), blur(2, 2));
}

#[test]
fn blank_photo_gives_advice() {
    let (_, map, _, clicks) = setup(vec![0.0]);
    let pic = Picture { w: 3400, h: 3250, luma: vec![200; 3400 * 3250] };
    assert!(read_photo(&map, &pic, clicks).unwrap_err().contains("photo"));
}

#[test]
fn every_test_pattern_fits_the_bed_and_returns_z() {
    let m = Machine { has_z: true, ..Default::default() };
    let map = BedMap { heights: vec![-1., 0., 1.], ..BedMap::covering(&m, 7) };
    let f = FocusTest { step: 0.5, count: 9, mark: Mark::for_machine(&m) };
    let jobs = [
        map.automatic(&m),
        f.automatic(&m),
        RampTest { length: 150., rise: 10., mark: f.mark }.job(&m),
        MaterialTest::new(OpKind::Cut, &m).job(&m),
        MaterialTest::new(OpKind::Engrave, &m).job(&m),
        AlignTest::new(&m).job(&m),
    ];
    for (i, j) in jobs.iter().enumerate() {
        let b = j.burn.unwrap();
        assert!(b.w() <= m.bed_w && b.h() <= m.bed_h, "{i} {b:?}");
        let z: f64 = j.events.iter().filter_map(|e| if let Event::Z(z) = e.1 { Some(z) } else { None }).sum();
        assert!(z.abs() < 1e-9);
        assert!(j.events.iter().all(|e| e.0 < j.moves.len()), "every event is reached");
        eprintln!("test pattern {i}: {:.0} x {:.0} mm, {:.1} min", b.w(), b.h(), j.seconds / 60.0);
    }
    let map_box = jobs[0].burn.unwrap();
    assert!(map_box.min.x >= 0.0 && map_box.max.x <= m.bed_w);
}
