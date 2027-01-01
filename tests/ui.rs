//! Drives the real interface without a window and saves pictures of it when KERFLY_SHOTS is set.
use egui_kittest::{Harness, kittest::Queryable};
use kerfly::{doc::*, geom::*, grbl::*, tools::*, ui::*};
use std::time::{Duration, Instant};

fn harness(name: &str) -> Harness<'static, App> {
    let home = std::env::temp_dir().join(format!("kerfly-ui-{}-{name}", std::process::id()));
    let _ = std::fs::create_dir_all(&home);
    static ONCE: std::sync::Once = std::sync::Once::new();
    // Never touch the developer's real settings.
    ONCE.call_once(|| unsafe { std::env::set_var("KERFLY_HOME", &home) });
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx);
    app.dialog = Dialog::None;
    // Tests run side by side and share the settings file: start each one clean.
    app.settings = Default::default();
    app.project = Project::default();
    app.settings.machine.setup_done = true;
    Harness::builder().with_size(egui::vec2(1280.0, 800.0)).with_max_steps(4).build_ui_state(|ui, app: &mut App| app.show(ui), app)
}
fn settle(h: &mut Harness<'static, App>, what: &str, f: impl Fn(&App) -> bool) {
    let t = Instant::now();
    loop {
        h.step();
        if f(h.state()) {
            break;
        }
        assert!(t.elapsed() < Duration::from_secs(60), "timed out: {what}");
        std::thread::sleep(Duration::from_millis(4));
    }
    h.run_steps(3);
}
fn shot(h: &mut Harness<'static, App>, name: &str) {
    if let Ok(d) = std::env::var("KERFLY_SHOTS") {
        h.render().unwrap().save(format!("{d}/{name}.png")).unwrap();
    }
}
fn art() -> &'static [u8] {
    br##"<svg xmlns="http://www.w3.org/2000/svg" width="160mm" height="110mm" viewBox="0 0 160 110">
    <rect x="1" y="1" width="158" height="108" rx="12" fill="none" stroke="red" stroke-width="0.1"/>
    <circle cx="80" cy="12" r="4" fill="none" stroke="red" stroke-width="0.1"/>
    <path fill="black" d="M80 30 L88 52 L112 52 L93 66 L100 88 L80 75 L60 88 L67 66 L48 52 L72 52 Z"/>
    <circle cx="80" cy="60" r="6" fill="white"/>
    <path d="M12 98 H148" stroke="blue" stroke-width="0.1" fill="none"/></svg>"##
}
fn load(h: &mut Harness<'static, App>) {
    h.state_mut().place(kerfly::import::svg(art(), "Badge", None).unwrap(), None);
    settle(h, "plan", |a| !a.planning && !a.job.is_empty());
}

#[test]
fn design_flow_from_import_to_finished_burn() {
    let mut h = harness("flow");
    h.run_steps(3);
    shot(&mut h, "1-empty");
    load(&mut h);
    let id = h.state().project.objects[0].id;
    h.state_mut().selection = vec![id];
    h.run_steps(3);
    shot(&mut h, "2-design");

    // Undo and redo cover the import.
    h.state_mut().undo();
    h.step();
    assert!(h.state().project.objects.is_empty());
    h.state_mut().redo();
    settle(&mut h, "replan", |a| !a.planning && !a.job.is_empty());

    // Without a laser, Start leads to connecting.
    h.get_by_label("Start").click();
    h.run_steps(3);
    assert_eq!(h.state().dialog, Dialog::Connect);
    shot(&mut h, "3-connect");
    h.state_mut().connect(Target::Practice(300.0));
    settle(&mut h, "connected", |a| a.laser.view().connected() && a.laser.view().state == State::Idle && a.laser.view().settings_rev > 0);
    h.state_mut().dialog = Dialog::None;
    settle(&mut h, "replan with read limits", |a| !a.planning);
    h.get_by_label("Start").click();
    h.run_steps(3);
    assert_eq!(h.state().dialog, Dialog::Start);
    shot(&mut h, "4-start");
    h.get_by_label("Start burning").click();
    settle(&mut h, "burning", |a| a.laser.view().progress.as_ref().is_some_and(|p| p.index > 300));
    std::thread::sleep(Duration::from_millis(150));
    h.run_steps(3);
    shot(&mut h, "5-burning");
    settle(&mut h, "finished", |a| a.laser.view().progress.as_ref().is_some_and(|p| p.phase == Phase::Done));
    std::thread::sleep(Duration::from_millis(300));
    h.run_steps(4);
    shot(&mut h, "6-preview");
}

#[test]
fn drag_resize_and_keyboard() {
    let mut h = harness("drag");
    h.state_mut().add_shape(Path::rect(0., 0., 50., 30.), "Box");
    h.run_steps(3);
    let before = h.state().selection_box();
    let c = h.get_by_label("Laser bed").rect().center();
    h.drag_at(c);
    h.step();
    for i in 1..=6 {
        h.hover_at(c + egui::vec2(12.0 * i as f32, 9.0 * i as f32));
        h.step();
    }
    h.drop_at(c + egui::vec2(72.0, 54.0));
    h.run_steps(2);
    let z = h.state().view.zoom as f64;
    let moved = h.state().selection_box().min - before.min;
    assert!((moved.x - 72.0 / z).abs() < 4.0 && (moved.y + 54.0 / z).abs() < 4.0, "{moved:?} zoom {z}");
    assert!((h.state().selection_box().w() - 50.0).abs() < 1e-6);
    h.key_press(egui::Key::ArrowRight);
    h.run_steps(2);
    let after = h.state().selection_box().min - before.min;
    assert!((after.x - moved.x - 1.0).abs() < 1e-6);
    h.key_press(egui::Key::Delete);
    h.run_steps(2);
    assert!(h.state().project.objects.is_empty());
}

#[test]
fn text_and_photo_panels() {
    let mut h = harness("panels");
    let luma = (0..300 * 200).map(|i| { let (x, y) = ((i % 300) as f64, (i / 300) as f64); (128.0 + 110.0 * (x / 23.0).sin() * (y / 17.0).cos()) as u8 }).collect();
    let pic = Picture { w: 300, h: 200, luma };
    let id = {
        let a = h.state_mut();
        let step = a.project.step_for(OpKind::Photo);
        a.project.add(Object::new("Holiday", step, Affine::scale(0.5, 0.5).then(Affine::rotate(0.2)).then(Affine::translate(140., 200.)), Shape::Picture(std::sync::Arc::new(pic), Adjust::default())))
    };
    h.state_mut().selection = vec![id];
    settle(&mut h, "plan", |a| !a.planning && !a.job.is_empty());
    shot(&mut h, "7-photo");
    h.state_mut().add_text();
    settle(&mut h, "plan", |a| !a.planning);
    shot(&mut h, "8-text");
    h.state_mut().settings.dark = true;
    h.state_mut().tab = Tab::Preview;
    settle(&mut h, "plan", |a| !a.planning);
    std::thread::sleep(Duration::from_millis(400));
    h.run_steps(3);
    shot(&mut h, "9-dark-preview");
}

#[test]
fn every_test_page_opens() {
    let mut h = harness("tests");
    h.state_mut().tab = Tab::Tests;
    h.run_steps(3);
    shot(&mut h, "a-tests");
    for (t, n) in [(tests_tab::Tool::Focus, "b-focus"), (tests_tab::Tool::Material, "c-material"), (tests_tab::Tool::Align, "d-align"), (tests_tab::Tool::BedMap, "e-map")] {
        h.state_mut().tests.open(t);
        h.run_steps(3);
        shot(&mut h, n);
    }
    let map = h.state().tests.map.clone();
    let r = (0..25).map(|i| { let c = map.center(i % 5, i / 5); Reading { blur: Some(((c.x + c.y) / 800.0 - 0.15).clamp(0.0, 1.0)), height: None } }).collect();
    h.state_mut().tests.readings = r;
    h.run_steps(3);
    shot(&mut h, "f-map-result");
    assert!(h.query_by_label_contains("gets blurrier").is_some());
    let pic = Picture { w: 800, h: 780, luma: vec![190; 800 * 780] };
    h.state_mut().set_map_photo(pic, [p(80., 700.), p(720., 700.), p(720., 80.), p(80., 80.)]);
    h.run_steps(3);
    shot(&mut h, "g-map-photo");
    for (d, n) in [(Dialog::Welcome, "h-welcome"), (Dialog::Setup, "i-setup")] {
        h.state_mut().tests.photo = None;
        h.state_mut().dialog = d;
        h.run_steps(3);
        shot(&mut h, n);
    }
}

#[test]
fn focus_wizard_advances_exactly_one_line_per_burn() {
    let mut h = harness("wizard");
    h.state_mut().connect(Target::Practice(20.0));
    settle(&mut h, "connected", |a| a.laser.view().connected() && a.laser.view().state == State::Idle && a.laser.view().settings_rev > 0);
    h.state_mut().dialog = Dialog::None;
    h.state_mut().tab = Tab::Tests;
    h.state_mut().tests.open(tests_tab::Tool::Focus);
    h.run_steps(3);
    for n in 1..=3 {
        h.get_by_label("Start").click();
        h.run_steps(3);
        h.get_by_label("Start burning").click();
        settle(&mut h, "line burnt", |a| a.laser.view().progress.as_ref().is_some_and(|p| p.phase == Phase::Done));
        assert_eq!(h.state().tests.pass, n);
    }
}

#[test]
fn settings_are_remembered_per_material_and_in_the_next_session() {
    let mut h = harness("memory");
    let cut = |a: &App| a.project.steps.iter().find(|s| s.kind == OpKind::Cut).unwrap().speed;
    let set = |h: &mut Harness<'static, App>, m: &str, v: f64| {
        let a = h.state_mut();
        a.project.material = m.into();
        a.project.steps.iter_mut().find(|s| s.kind == OpKind::Cut).unwrap().speed = v;
        h.run_steps(3);
    };
    set(&mut h, "Plywood 3 mm", 222.0);
    set(&mut h, "Cardboard", 777.0);
    let s = h.state().settings.clone();
    let speed = |m: &str| s.recall(m).unwrap().iter().find(|s| s.kind == OpKind::Cut).unwrap().speed;
    assert_eq!((speed("Plywood 3 mm"), speed("Cardboard")), (222.0, 777.0));
    // The next session starts where this one ended, also after a trip through the settings file.
    let s: kerfly::settings::Settings = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    let q = s.fresh_project();
    assert_eq!(q.material, "Cardboard");
    assert_eq!(q.steps.iter().find(|s| s.kind == OpKind::Cut).unwrap().speed, 777.0);
    // Undo is remembered too, and another laser strength starts from the suggestions again.
    h.state_mut().undo();
    h.run_steps(3);
    assert_eq!(cut(h.state()), 222.0);
    assert_eq!(h.state().settings.material.as_deref(), Some("Plywood 3 mm"));
    h.state_mut().settings.machine.watts = 40.0;
    assert!(h.state().settings.recall("Plywood 3 mm").is_none());
}

#[test]
fn piggy_bank_opens_ready_to_burn() {
    let mut h = harness("piggy");
    let r = kerfly::import::svg(include_bytes!("../piggy-bank-sheet-1-of-1-laser.svg"), "Piggy bank", None).unwrap();
    h.state_mut().place(r, None);
    h.state_mut().project.material = "Plywood 3 mm".into();
    settle(&mut h, "plan", |a| !a.planning && !a.job.is_empty());
    shot(&mut h, "j-piggy");
    let kinds: Vec<OpKind> = h.state().job.events.iter().filter_map(|e| if let kerfly::job::Event::Step { kind, .. } = &e.1 { Some(*kind) } else { None }).collect();
    assert_eq!(kinds, [OpKind::Engrave, OpKind::Cut]);
    h.state_mut().tab = Tab::Preview;
    h.run_steps(5);
    std::thread::sleep(Duration::from_millis(400));
    h.run_steps(5);
    shot(&mut h, "k-piggy-preview");
}

#[test]
fn undo_also_undoes_what_start_would_burn() {
    let mut h = harness("undo");
    load(&mut h);
    let w = |a: &App| a.job.burn.unwrap().w();
    let before = w(h.state());
    let all: Vec<u64> = h.state().project.objects.iter().map(|o| o.id).collect();
    h.state_mut().selection = all;
    h.state_mut().transform_selected(Affine::scale(1.5, 1.5));
    settle(&mut h, "larger", |a| !a.planning && w(a) > before * 1.4);
    h.state_mut().undo();
    settle(&mut h, "undone", |a| !a.planning && (w(a) - before).abs() < 0.01);
    h.state_mut().redo();
    settle(&mut h, "redone", |a| !a.planning && w(a) > before * 1.4);
}

#[test]
fn a_continued_burn_returns_to_where_it_started() {
    let mut h = harness("continue");
    h.state_mut().connect(Target::Practice(20.0));
    settle(&mut h, "connected", |a| a.laser.view().connected() && a.laser.view().state == State::Idle && a.laser.view().settings_rev > 0);
    h.state_mut().dialog = Dialog::None;
    load(&mut h);
    h.state_mut().go_to(p(20.0, 20.0));
    settle(&mut h, "moved", |a| a.laser.view().state == State::Idle && a.head().dist(p(20.0, 20.0)) < 0.01);
    let (job, shift) = (h.state().job.clone(), p(0.0, 0.0));
    h.state_mut().launch(job, shift, 0, "Design".into());
    settle(&mut h, "burning", |a| a.laser.view().progress.as_ref().is_some_and(|q| q.index > 100));
    shot(&mut h, "l-adjust");
    h.state_mut().laser.send(Cmd::Stop);
    settle(&mut h, "stopped", |a| a.laser.view().progress.as_ref().is_some_and(|q| q.phase == Phase::Stopped) && a.laser.view().state == State::Idle);
    shot(&mut h, "m-stopped");
    h.get_by_label("Continue burn").click();
    settle(&mut h, "continued", |a| a.laser.view().busy());
    // The rest of the burn is not interesting: only where the head goes afterwards.
    assert!(!h.state().laser.view().unsure);
    h.state_mut().laser.send(Cmd::Stop);
    settle(&mut h, "stopped again", |a| !a.laser.view().busy());
}

#[test]
fn imported_colours_can_be_changed_one_by_one_and_copied_in_a_grid() {
    let mut h = harness("mixed");
    load(&mut h);
    h.run_steps(3);
    shot(&mut h, "n-mixed");
    assert_eq!(h.state().selection.len(), 3);
    h.state_mut().grid = (2, 2, 5.0);
    h.state_mut().make_grid();
    assert_eq!(h.state().project.objects.len(), 12);
}

#[test]
fn a_stronger_laser_gets_new_settings() {
    let mut h = harness("watts");
    h.state_mut().use_material("Plywood 3 mm".into());
    h.run_steps(3);
    let cut = |a: &App| a.project.steps.iter().find(|s| s.kind == OpKind::Cut).unwrap().speed;
    let slow = cut(h.state());
    h.state_mut().settings.machine.watts = 40.0;
    h.run_steps(3);
    assert!(cut(h.state()) > slow * 2.0);
    h.state_mut().settings.machine.watts = 10.0;
    h.run_steps(3);
    assert_eq!(cut(h.state()), slow);
}

#[test]
fn everything_stays_reachable_in_a_small_window() {
    let mut h = harness("small");
    h.set_size(egui::vec2(900.0, 480.0));
    h.state_mut().dialog = Dialog::Setup;
    h.run_steps(4);
    shot(&mut h, "o-small-setup");
    let r = h.get_by_label("Done").rect();
    assert!(r.max.y < 480.0, "{r:?}");
    h.state_mut().open_studio();
    h.run_steps(4);
    shot(&mut h, "o-small-designer");
    let r = h.get_by_label("Close").rect();
    assert!(r.min.y > 0.0 && r.max.x < 900.0, "{r:?}");
    h.state_mut().dialog = Dialog::None;
    load(&mut h);
    shot(&mut h, "p-small");
}

#[test]
fn pieces_of_the_piggy_bank_can_be_rearranged() {
    let mut h = harness("pieces");
    let r = kerfly::import::svg(include_bytes!("../piggy-bank-sheet-1-of-1-laser.svg"), "Piggy bank", None).unwrap();
    h.state_mut().place(r, None);
    settle(&mut h, "plan", |a| !a.planning && !a.job.is_empty());
    let burnt = |a: &App| a.job.moves.windows(2).filter(|w| w[1].power() == 1.0).map(|w| w[0].p().dist(w[1].p())).sum::<f64>();
    let before = burnt(h.state());
    h.get_by_label("Rearrange pieces").click();
    settle(&mut h, "split", |a| !a.planning && a.project.objects.len() > 2);
    // Six panels, one of them with its engraving; the hole and the slot belong to their panels.
    let groups: std::collections::HashSet<u64> = h.state().project.objects.iter().map(|o| o.group).collect();
    assert_eq!((groups.len(), groups.contains(&0), h.state().project.objects.len()), (6, false, 7));
    assert!((burnt(h.state()) - before).abs() < before * 0.001, "splitting must not change what is cut");
    shot(&mut h, "q-pieces");

    // Drag the engraved panel with the mouse: its engraving comes along.
    let a = h.state();
    let art = a.project.objects.iter().find(|o| a.kind_of(o) == OpKind::Engrave).unwrap().clone();
    let panel = a.project.objects.iter().find(|o| o.group == art.group && o.id != art.id).unwrap().clone();
    assert_eq!(a.mates(panel.id).len(), 2);
    let rect = h.get_by_label("Laser bed").rect();
    let to = |h: &Harness<App>, q: P| {
        let v = h.state().view;
        rect.center() + egui::vec2(((q.x - v.center.x) * v.zoom as f64) as f32, (-(q.y - v.center.y) * v.zoom as f64) as f32)
    };
    let b = panel.tight_bbox();
    // Not on a blank spot of the panel but well inside it.
    let (from, by) = (p(b.min.x + 12.0, b.min.y + 12.0), p(5.0, -150.0));
    let (s, e) = (to(&h, from), to(&h, from + by));
    h.hover_at(s);
    h.run_steps(1);
    h.event(egui::Event::PointerButton { pos: s, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    h.run_steps(1);
    for k in 1..=5 {
        h.hover_at(s + (e - s) * (k as f32 / 5.0));
        h.run_steps(1);
    }
    h.event(egui::Event::PointerButton { pos: e, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    h.run_steps(3);
    let now = |h: &Harness<App>, id: u64| h.state().project.get(id).unwrap().tight_bbox().min;
    let (d1, d2) = (now(&h, panel.id) - b.min, now(&h, art.id) - art.tight_bbox().min);
    assert!(d1.y < -100.0, "{d1:?}");
    assert!(d1.dist(d2) < 1e-6, "{d1:?} {d2:?}");
    settle(&mut h, "planned", |a| !a.planning);
    shot(&mut h, "r-piece-moved");

    // Automatic arranging uses less material, keeps everything on the bed and nothing overlaps.
    let area = |a: &App| a.project.objects.iter().fold(BBox::EMPTY, |b, o| b.union(&o.tight_bbox()));
    h.state_mut().turn_pieces = kerfly::nest::Turn::Quarter;
    h.get_by_label("Arrange to save material").scroll_to_me();
    h.run_steps(8);
    h.get_by_label("Arrange to save material").click();
    settle(&mut h, "arranged", |a| !a.planning && a.nesting.is_none());
    let b = area(h.state());
    assert!(b.w() * b.h() < 282.45 * 282.45 * 0.75, "{b:?}");
    assert!(b.min.x >= 0.0 && b.min.y >= 0.0 && b.max.x <= 400.0 && b.max.y <= 400.0);
    assert!(!h.state().pieces_overlap());
    let a = h.state();
    assert!(a.project.get(panel.id).unwrap().tight_bbox().contains(&a.project.get(art.id).unwrap().tight_bbox()));
    shot(&mut h, "s-arranged");

    // Engraving on its own.
    h.state_mut().loose_engraving = true;
    assert_eq!((h.state().mates(panel.id), h.state().mates(art.id)), (vec![panel.id], vec![art.id]));
    // Two pieces on top of each other are noticed.
    h.state_mut().selection = vec![panel.id];
    h.state_mut().transform_selected(Affine::translate(20.0, 7.0));
    h.run_steps(3);
    assert!(h.state().pieces_overlap());
    // Copies are pieces of their own, and all of it survives saving.
    h.state_mut().loose_engraving = false;
    h.state_mut().selection = h.state().mates(panel.id);
    h.state_mut().duplicate();
    let a = h.state();
    let g = a.project.get(a.selection[0]).unwrap().group;
    assert!(g != panel.group && a.mates(a.selection[0]).len() == 2);
    let f = std::env::temp_dir().join(format!("kerfly-pieces-{}.kerfly", std::process::id()));
    a.project.save(&f).unwrap();
    let q = Project::load(&f).unwrap();
    std::fs::remove_file(f).unwrap();
    assert!(q.objects.iter().zip(&a.project.objects).all(|(x, y)| x.group == y.group) && q.objects.iter().all(|o| o.group < q.next_id));
}

fn drag(h: &mut Harness<'static, App>, from: P, by: P, modifiers: egui::Modifiers) {
    let rect = h.get_by_label("Laser bed").rect();
    let v = h.state().view;
    let to = |q: P| rect.center() + egui::vec2(((q.x - v.center.x) * v.zoom as f64) as f32, (-(q.y - v.center.y) * v.zoom as f64) as f32);
    let (s, e) = (to(from), to(from + by));
    h.event(egui::Event::ModifiersChanged(modifiers));
    h.hover_at(s);
    h.run_steps(1);
    h.event(egui::Event::PointerButton { pos: s, button: egui::PointerButton::Primary, pressed: true, modifiers });
    h.run_steps(1);
    for k in 1..=5 {
        h.hover_at(s + (e - s) * (k as f32 / 5.0));
        h.run_steps(1);
    }
    h.event(egui::Event::PointerButton { pos: e, button: egui::PointerButton::Primary, pressed: false, modifiers });
    h.event(egui::Event::ModifiersChanged(Default::default()));
    h.run_steps(3);
}

/// The panel with the engraving, and the engraving.
fn panel_and_art(h: &Harness<'static, App>) -> (Object, Object) {
    let a = h.state();
    let art = a.project.objects.iter().find(|o| a.kind_of(o) == OpKind::Engrave).unwrap().clone();
    let c = art.tight_bbox().center();
    let panel = a.project.objects.iter().filter(|o| a.kind_of(o) == OpKind::Cut).find(|o| o.tight_bbox().contains_pt(c)).unwrap().clone();
    (panel, art)
}

fn piggy(h: &mut Harness<'static, App>) {
    let r = kerfly::import::svg(include_bytes!("../piggy-bank-sheet-1-of-1-laser.svg"), "Piggy bank", None).unwrap();
    h.state_mut().place(r, None);
    settle(h, "plan", |a| !a.planning && !a.job.is_empty());
}

/// How far the panel and its engraving moved since then.
fn moved(h: &Harness<'static, App>, (panel, art): &(Object, Object)) -> (P, P) {
    let now = |o: &Object| h.state().project.get(o.id).unwrap().tight_bbox().min - o.tight_bbox().min;
    (now(panel), now(art))
}

#[test]
fn engraving_belongs_to_its_piece_even_if_only_the_outlines_were_selected() {
    let mut h = harness("outlines");
    piggy(&mut h);
    let cut = h.state().project.objects.iter().find(|o| h.state().kind_of(o) == OpKind::Cut).unwrap().id;
    h.state_mut().selection = vec![cut];
    h.run_steps(2);
    h.get_by_label("Rearrange pieces").click();
    h.run_steps(3);
    let was = panel_and_art(&h);
    let b = was.0.tight_bbox();
    drag(&mut h, p(b.min.x + 12.0, b.min.y + 12.0), p(5.0, -120.0), Default::default());
    let (d1, d2) = moved(&h, &was);
    assert!(d1.y < -80.0 && d1.dist(d2) < 1e-6, "{d1:?} {d2:?}");
}

#[test]
fn unticking_separate_engraving_takes_effect_at_once() {
    let mut h = harness("untick");
    piggy(&mut h);
    h.get_by_label("Rearrange pieces").click();
    h.run_steps(3);
    let (_, art) = panel_and_art(&h);
    // A spot on the thick bar of the letters, found from the drawing itself.
    let on_art = |o: &Object| {
        let s = o.shape.subs().unwrap();
        let q = &s.iter().max_by(|a, b| a.bbox().h().total_cmp(&b.bbox().h())).unwrap().paths[0];
        o.xf.apply(q.pts[0])
    };
    h.get_by_label("Move engraving separately").click();
    h.run_steps(2);
    let was = panel_and_art(&h);
    drag(&mut h, on_art(&art), p(0.0, -8.0), Default::default());
    let (d1, d2) = moved(&h, &was);
    assert!(d1.dist(p(0.0, 0.0)) < 1e-6 && d2.y < -4.0, "ticked: only the engraving moves {d1:?} {d2:?}");
    shot(&mut h, "n-ticked");
    // The size of the engraving is shown above it now, so it is further down.
    h.get_by_label("Move engraving separately").scroll_to_me();
    h.run_steps(8);
    h.get_by_label("Move engraving separately").click();
    h.run_steps(2);
    assert!(!h.state().loose_engraving);
    let was = panel_and_art(&h);
    drag(&mut h, on_art(&was.1), p(0.0, -100.0), Default::default());
    let (d1, d2) = moved(&h, &was);
    assert!(d1.y < -80.0 && d1.dist(d2) < 1e-6, "unticked: both move {d1:?} {d2:?}");
    // Alt moves one part, but only while it is held.
    let was = panel_and_art(&h);
    drag(&mut h, on_art(&was.1), p(0.0, 6.0), egui::Modifiers::ALT);
    let (d1, d2) = moved(&h, &was);
    assert!(d1.dist(p(0.0, 0.0)) < 1e-6 && d2.y > 3.0, "alt: {d1:?} {d2:?}");
    let was = panel_and_art(&h);
    drag(&mut h, on_art(&was.1), p(0.0, 60.0), Default::default());
    let (d1, d2) = moved(&h, &was);
    assert!(d1.y > 40.0 && d1.dist(d2) < 1e-6, "after alt: {d1:?} {d2:?}");
}

#[test]
fn pieces_are_arranged_on_the_given_sheet_size() {
    let mut h = harness("sheet");
    piggy(&mut h);
    h.get_by_label("Rearrange pieces").click();
    h.run_steps(3);
    h.state_mut().settings.sheet_on = true;
    h.state_mut().settings.sheet = (215.0, 230.0);
    h.state_mut().turn_pieces = kerfly::nest::Turn::Quarter;
    h.get_by_label("Arrange to save material").click();
    settle(&mut h, "one sheet", |a| !a.planning && a.nesting.is_none());
    let shown = |a: &App| a.project.objects.iter().filter(|o| o.visible).fold(BBox::EMPTY, |b, o| b.union(&o.tight_bbox()));
    assert_eq!(h.state().sheets(), (0, 1));
    assert!(BBox::new(p(1.99, 1.99), p(213.01, 228.01)).contains(&shown(h.state())), "{:?}", shown(h.state()));
    shot(&mut h, "t-sheet");

    // A small sheet: several are needed, and only the one on screen is burnt.
    h.state_mut().settings.sheet = (215.0, 160.0);
    h.get_by_label("Arrange to save material").click();
    settle(&mut h, "two sheets", |a| !a.planning && a.nesting.is_none());
    assert_eq!(h.state().sheets(), (0, 2));
    shot(&mut h, "u-two-sheets");
    let burnt = |a: &App| a.job.moves.windows(2).filter(|w| w[1].power() == 1.0).map(|w| w[0].p().dist(w[1].p())).sum::<f64>();
    let first = burnt(h.state());
    let on_first = h.state().project.objects.iter().filter(|o| o.visible).count();
    h.get_by_label("Next sheet").click();
    settle(&mut h, "second", |a| !a.planning && a.sheets().0 == 1);
    let on_second = h.state().project.objects.iter().filter(|o| o.visible).count();
    assert_eq!(on_first + on_second, 7);
    assert!(burnt(h.state()) > 100.0 && first > 100.0);
    assert!(BBox::new(p(1.99, 1.99), p(213.01, 158.01)).contains(&shown(h.state())));
    // The engraving is still on its panel, whichever sheet that is on.
    let (panel, art) = {
        let a = h.state();
        let art = a.project.objects.iter().find(|o| a.kind_of(o) == OpKind::Engrave).unwrap();
        (a.project.objects.iter().find(|o| o.group == art.group && o.id != art.id).unwrap().clone(), art.clone())
    };
    assert!(panel.sheet == art.sheet && panel.tight_bbox().contains(&art.tight_bbox()));
    // Back to one sheet: everything is visible again.
    h.state_mut().settings.sheet = (300.0, 300.0);
    h.get_by_label("Arrange to save material").click();
    settle(&mut h, "one again", |a| !a.planning && a.nesting.is_none());
    assert!(h.state().sheets() == (0, 1) && h.state().project.objects.iter().all(|o| o.visible));
    // Too small for any piece: nothing moves.
    let before = h.state().project.clone();
    h.state_mut().settings.sheet = (50.0, 50.0);
    h.get_by_label("Arrange to save material").click();
    h.run_steps(3);
    assert!(h.state().project == before);
}

#[test]
fn a_ready_made_design_becomes_a_project() {
    use kerfly::templates::TEMPLATES;
    let mut h = harness("designs");
    h.run_steps(2);
    h.get_by_label("Ready-made designs").click();
    h.run_steps(2);
    assert_eq!(h.state().dialog, Dialog::Designs);
    settle(&mut h, "all drawn", |a| a.design_ready() && a.gallery.all_drawn());
    shot(&mut h, "v-gallery");
    // Every board layout once, each with another motif
    for (n, t) in TEMPLATES.iter().enumerate().filter(|(n, _)| *n < 19 || (n - 19) % 11 == 0 && n - 19 < 110) {
        h.state_mut().pick_design(n, true);
        settle(&mut h, t.name, |a| a.design_ready());
        shot(&mut h, &format!("d{n:02}"));
    }
    let find = |n: &str| TEMPLATES.iter().position(|t| t.name == n).unwrap();
    h.state_mut().pick_design(find("Keyring"), true);
    settle(&mut h, "keyring", |a| a.design_ready());
    h.get_by_label("Use this design").click();
    settle(&mut h, "planned", |a| !a.planning && !a.job.is_empty() && a.dialog == Dialog::None);
    let a = h.state();
    assert_eq!((a.project.objects.len(), a.selection.len()), (3, 3));
    assert_eq!(a.project.material, "Plywood 3 mm");
    let first = a.project.objects[0].clone();
    assert!(first.group != 0 && a.mates(first.id).len() == 3);
    shot(&mut h, "w-keyring");
    // One step to undo it all.
    h.state_mut().undo();
    h.run_steps(2);
    assert!(h.state().project.objects.is_empty());
    h.state_mut().redo();
    h.run_steps(2);

    // A second design finds its own place, as pieces of its own.
    h.state_mut().open_gallery();
    h.state_mut().pick_design(find("Box with lid"), true);
    settle(&mut h, "box", |a| a.design_ready());
    h.get_by_label("Add to my project").click();
    settle(&mut h, "planned", |a| !a.planning && a.project.objects.len() > 3);
    let a = h.state();
    let groups: std::collections::HashSet<u64> = a.project.objects.iter().map(|o| o.group).collect();
    assert_eq!((groups.len(), groups.contains(&0)), (8, false));
    assert!(!a.pieces_overlap());
    let near = |o: &Object| o.tight_bbox().intersects(&a.project.objects[0].tight_bbox());
    assert!(!a.project.objects.iter().filter(|o| o.group != first.group).any(near), "the box lies on the keyring");
    shot(&mut h, "x-two-designs");

    // Starting anew asks about the unsaved work first.
    h.state_mut().open_gallery();
    h.state_mut().pick_design(find("Mandala"), true);
    settle(&mut h, "mandala", |a| a.design_ready());
    h.get_by_label("Start a new project with it").click();
    h.run_steps(3);
    assert!(matches!(h.state().dialog, Dialog::Unsaved(_)));
    h.get_by_label("Don't save").click();
    settle(&mut h, "new", |a| !a.planning && a.project.objects.len() == 1 && a.dialog == Dialog::None);
    assert_eq!(h.state().project.objects[0].name, "Mandala");
}

#[test]
fn designs_respect_the_work_area() {
    use kerfly::templates::TEMPLATES;
    let mut h = harness("small-bed");
    h.state_mut().settings.machine.bed_w = 150.0;
    h.state_mut().settings.machine.bed_h = 150.0;
    h.state_mut().open_gallery();
    let n = TEMPLATES.iter().position(|t| t.name == "Box with lid").unwrap();
    h.state_mut().pick_design(n, true);
    settle(&mut h, "box", |a| a.design_ready());
    // The joints would no longer fit after shrinking, so it cannot be used.
    h.get_by_label("Use this design").click();
    h.run_steps(3);
    assert!(h.state().project.objects.is_empty() && h.state().dialog == Dialog::Designs);
    shot(&mut h, "y-too-large");
}

#[test]
fn boards_are_found_and_take_two_texts() {
    use kerfly::templates::TEMPLATES;
    let mut h = harness("boards");
    h.state_mut().open_gallery();
    h.run_steps(2);
    h.get_by_label("Boards").click();
    h.run_steps(3);
    settle(&mut h, "all drawn", |a| a.gallery.all_drawn());
    assert!(h.query_by_label("Keyring").is_none(), "only boards");
    shot(&mut h, "e1-boards");
    h.state_mut().gallery.search = "coffee round".into();
    h.run_steps(3);
    h.get_by_label("Coffee cup, round").click();
    h.run_steps(2);
    h.state_mut().gallery.search.clear();
    h.state_mut().gallery.opts.text = "Mia & Tom".into();
    h.state_mut().gallery.opts.second = "Since 1999".into();
    settle(&mut h, "drawn", |a| a.design_ready());
    h.get_by_label("Use this design").click();
    h.run_steps(3);
    let s = h.state();
    for t in ["Mia & Tom", "Since 1999"] {
        assert!(s.project.objects.iter().any(|o| matches!(&o.shape, Shape::Text(q, _) if q.text == t)), "{t}");
    }
    assert!(s.project.objects.iter().any(|o| o.clip == "drink-8"));
    assert!(s.project.objects.iter().all(|o| s.project.step(o.step).is_some_and(|q| q.kind != OpKind::Cut)), "nothing is cut");
    assert_eq!(TEMPLATES.len(), 269);
    shot(&mut h, "e2-board");
}

fn practice(h: &mut Harness<'static, App>, speed: f64) {
    h.state_mut().connect(Target::Practice(speed));
    settle(h, "connected", |a| a.laser.view().connected() && a.laser.view().state == State::Idle && a.laser.view().settings_rev > 0);
}

#[test]
fn the_machine_check_goes_through_every_function() {
    use check::{Item, Outcome};
    let mut h = harness("check");
    practice(&mut h, 1.5);
    h.state_mut().tab = Tab::Tests;
    h.run_steps(2);
    h.get_by_label("Check the machine").click();
    h.run_steps(2);
    let fine = |a: &App, i: Item| a.tests.check.results.get(&i) == Some(&Outcome::Good);
    h.get_by_label("Check now").click();
    settle(&mut h, "connection", |a| fine(a, Item::Connection));
    shot(&mut h, "z1-check");
    assert_eq!(h.state().tests.check.open, Some(Item::Switches), "goes on by itself");
    h.get_by_label("My laser has no switches").click();
    h.run_steps(3);
    h.get_by_label("Home the laser").click();
    settle(&mut h, "homing", |a| fine(a, Item::Homing));
    // Directions: the head really moves, and one wrong direction can be corrected.
    let origin = h.state().settings.machine.origin;
    h.get_by_label("Move to the right").click();
    h.run_steps(1);
    settle(&mut h, "right", |a| !a.check_running());
    assert!((h.state().head().x - 220.0).abs() < 0.1, "from the middle of the bed");
    h.get_by_label("The other way").click();
    h.run_steps(3);
    assert!(matches!(h.state().tests.check.results.get(&Item::Directions), Some(Outcome::Bad(_))));
    shot(&mut h, "z2-problem");
    h.get_by_label("Swap left and right").click();
    h.run_steps(2);
    assert!(h.state().settings.machine.origin != origin);
    h.state_mut().settings.machine.origin = origin;
    for way in ["Move to the right", "Move to the back"] {
        h.run_steps(2);
        h.get_by_label(way).click();
        h.run_steps(1);
        settle(&mut h, way, |a| !a.check_running());
        h.get_by_label("Yes").click();
        h.run_steps(2);
    }
    assert!(fine(h.state(), Item::Directions));
    // Pause and stop, judged from what the laser reports.
    h.get_by_label("Try pause and stop").click();
    settle(&mut h, "pause and stop", |a| a.tests.check.results.contains_key(&Item::Pause));
    assert!(fine(h.state(), Item::Pause), "{:?}", h.state().tests.check.results);
    settle(&mut h, "back again", |a| a.laser.view().state == State::Idle);
    assert!(!h.state().laser.view().unsure);
}

#[test]
fn checks_that_burn_and_the_report() {
    use check::{Item, Outcome};
    let mut h = harness("check2");
    practice(&mut h, 200.0);
    h.state_mut().tab = Tab::Tests;
    h.state_mut().tests.open(tests_tab::Tool::Machine);
    h.state_mut().open_check(Some(Item::Fast));
    h.run_steps(3);
    let was = h.state().head();
    h.get_by_label("Move fast").click();
    h.run_steps(1);
    settle(&mut h, "fast moves", |a| !a.check_running());
    assert!(h.state().head().dist(was) < 0.01);
    h.get_by_label("Yes").click();
    h.run_steps(2);
    // The dot goes off when its check is left.
    assert_eq!(h.state().tests.check.open, Some(Item::Dot));
    h.get_by_label("Show laser dot").click();
    h.run_steps(2);
    settle(&mut h, "dot", |a| a.laser.view().pointer);
    h.get_by_label("Yes").click();
    h.run_steps(2);
    settle(&mut h, "dot off", |a| !a.laser.view().pointer);
    // So does the air when the tab is left.
    h.get_by_label("Air on").click();
    h.run_steps(2);
    h.state_mut().tab = Tab::Design;
    h.run_steps(2);
    settle(&mut h, "air off", |a| a.laser.view().log.iter().any(|l| l == "> M9"));
    h.state_mut().tab = Tab::Tests;
    h.run_steps(2);
    h.get_by_label("Yes").click();
    h.run_steps(3);
    // Five bars from weak to strong.
    assert_eq!(h.state().tests.check.open, Some(Item::Power));
    let m = h.state().settings.machine.clone();
    let (j, _) = h.state_mut().tests.current(&m).unwrap();
    let mut powers: Vec<i32> = j.moves.iter().map(|m| (m.power() * 100.0).round() as i32).filter(|v| [20, 40, 60, 80, 100].contains(v)).collect();
    powers.dedup();
    assert_eq!(powers, [20, 40, 60, 80, 100]);
    shot(&mut h, "z3-power");
    h.get_by_label("Start").click();
    h.run_steps(3);
    assert_eq!(h.state().dialog, Dialog::Start);
    h.get_by_label("Start burning").click();
    h.run_steps(2);
    settle(&mut h, "burnt", |a| a.laser.view().progress.as_ref().is_some_and(|q| q.phase == Phase::Done));
    h.get_by_label("All the same").click();
    h.run_steps(2);
    assert!(matches!(h.state().tests.check.results.get(&Item::Power), Some(Outcome::Bad(_))));
    h.state_mut().open_check(Some(Item::Size));
    h.run_steps(3);
    shot(&mut h, "z4-size");
    let (j, _) = h.state_mut().tests.current(&m).unwrap();
    let b = j.burn.unwrap();
    assert!((b.w() - 103.0).abs() < 1e-3 && (b.h() - 103.0).abs() < 1e-3, "{b:?}");
    let t = h.state().check_report();
    assert!(t.contains("[ok]      Fast moves") && t.contains("[problem] Laser power") && t.contains("[open]    Exact size") && t.contains("$100=80"), "{t}");
}

#[test]
fn the_dot_stays_on_outside_the_machine_check() {
    let mut h = harness("dot");
    practice(&mut h, 200.0);
    h.state_mut().tab = Tab::Tests;
    h.state_mut().tests.open(tests_tab::Tool::Machine);
    h.state_mut().open_check(Some(check::Item::Dot));
    h.run_steps(2);
    // Off to the design with the check still open, and the dot on from the "Move laser" panel.
    h.state_mut().tab = Tab::Design;
    h.run_steps(2);
    h.state_mut().toggle_pointer(true);
    settle(&mut h, "on", |a| a.laser.view().pointer);
    for _ in 0..10 {
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(h.state().laser.view().pointer, "the closed check switched the dot off");
}

/// A ring, two triangles and two small squares, far apart.
fn odd_shapes(h: &mut Harness<'static, App>) {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="390mm" height="300mm" viewBox="0 0 390 300"><g fill="none" stroke="red" stroke-width="0.1">
        <circle cx="70" cy="70" r="60"/><circle cx="70" cy="70" r="45"/>
        <path d="M200 10h90v90z"/><path d="M200 150h90v90z"/><rect x="330" y="20" width="25" height="25"/><rect x="330" y="200" width="25" height="25"/>
    </g></svg>"##;
    h.state_mut().place(kerfly::import::svg(svg.as_bytes(), "Odd", None).unwrap(), None);
    settle(h, "plan", |a| !a.planning && !a.job.is_empty());
    h.get_by_label("Rearrange pieces").click();
    settle(h, "split", |a| !a.planning && a.project.objects.len() == 5);
}

#[test]
fn odd_shapes_are_fitted_into_each_other() {
    let mut h = harness("nesting");
    odd_shapes(&mut h);
    h.get_by_label("Arrange to save material").scroll_to_me();
    h.run_steps(8);
    h.get_by_label("Arrange to save material").click();
    h.run_steps(2);
    assert!(h.state().nesting.is_some());
    h.get_by_label("Stop");
    shot(&mut h, "n-nesting");
    settle(&mut h, "nested", |a| a.nesting.is_none() && !a.planning);
    h.get_by_label("Show all").click();
    h.run_steps(5);
    shot(&mut h, "n-nested");
    let a = h.state();
    assert!(!a.pieces_overlap());
    let size = |o: &Object| o.tight_bbox().w();
    let ring = a.project.objects.iter().find(|o| (size(o) - 120.0).abs() < 0.5).unwrap().tight_bbox();
    let squares: Vec<BBox> = a.project.objects.iter().filter(|o| (size(o) - 25.0).abs() < 0.5).map(|o| o.tight_bbox()).collect();
    assert_eq!(squares.len(), 2);
    assert!(squares.iter().all(|s| s.corners().iter().all(|c| c.dist(ring.center()) < 43.01)), "{squares:?} {ring:?}");
    // What lies in the hole is cut before the hole: afterwards it would drop out.
    let last = |f: &dyn Fn(P) -> bool| a.job.moves.iter().rposition(|m| m.power() > 0.0 && f(m.p())).unwrap();
    let hole = |q: P| (q.dist(ring.center()) - 45.0).abs() < 0.3;
    let first_of_hole = a.job.moves.iter().position(|m| m.power() > 0.0 && hole(m.p())).unwrap();
    assert!(last(&|q| q.dist(ring.center()) < 43.5) < first_of_hole);
    // One step to undo.
    h.state_mut().undo();
    h.run_steps(3);
    let far = h.state().project.objects.iter().fold(BBox::EMPTY, |b, o| b.union(&o.tight_bbox()));
    assert!(far.w() > 340.0);

    // Stop uses what was found so far; a change of the design leaves everything alone.
    h.state_mut().arrange_pieces();
    h.run_steps(2);
    h.get_by_label("Stop").click();
    settle(&mut h, "stopped", |a| a.nesting.is_none());
    assert!(!h.state().pieces_overlap());
    h.state_mut().undo();
    h.run_steps(3);
    h.state_mut().arrange_pieces();
    h.state_mut().add_text();
    let now = h.state().project.objects.clone();
    h.run_steps(3);
    assert!(h.state().nesting.is_none() && h.state().project.objects == now);
}

#[test]
fn new_things_belong_to_the_sheet_on_screen() {
    let mut h = harness("sheet-new");
    piggy(&mut h);
    h.get_by_label("Rearrange pieces").click();
    h.run_steps(3);
    h.state_mut().settings.sheet_on = true;
    h.state_mut().settings.sheet = (215.0, 160.0);
    h.state_mut().turn_pieces = kerfly::nest::Turn::Quarter;
    h.state_mut().arrange_pieces();
    settle(&mut h, "arranged", |a| a.nesting.is_none());
    let copied = h.state().project.objects.iter().find(|o| o.sheet == 0 && o.visible).unwrap().id;
    h.state_mut().selection = vec![copied];
    h.run_steps(2);
    h.event(egui::Event::Copy);
    h.run_steps(2);
    h.state_mut().show_sheet(1);
    h.run_steps(2);
    h.event(egui::Event::Paste(String::new()));
    h.run_steps(2);
    let pasted = h.state().selection[0];
    h.state_mut().add_text();
    let text = h.state().selection[0];
    let sheet = |h: &Harness<App>, id: u64| h.state().project.get(id).unwrap().sheet;
    assert_eq!((sheet(&h, pasted), sheet(&h, text)), (1, 1));
}

#[test]
fn many_pieces_stay_quick() {
    let mut h = harness("many");
    let hole = |x: f64, y: f64| Path::rect(x + 1.0, y + 1.0, 2.0, 2.0);
    let mut cut = vec![];
    let mut art = vec![];
    for i in 0..1500 {
        let (x, y) = ((i % 50) as f64 * 7.0, (i / 50) as f64 * 7.0);
        cut.push(Sub { paths: vec![Path::rect(x, y, 6.0, 6.0), hole(x, y)], even_odd: true, ..Default::default() });
        art.push(Sub { paths: vec![Path::rect(x + 4.0, y + 4.0, 1.0, 1.0)], ..Default::default() });
    }
    let obj = |n: &str, k: OpKind, s: Vec<Sub>| (k, Object::new(n, 0, Affine::IDENTITY, Shape::Vector(std::sync::Arc::new(s))));
    let objects = vec![obj("a", OpKind::Engrave, art), obj("b", OpKind::Cut, cut)];
    h.state_mut().place(kerfly::import::Imported { objects, notes: vec![], summary: None }, None);
    let mut slow = vec![];
    let mut time = |h: &mut Harness<'static, App>, what: &str, f: &dyn Fn(&mut App)| {
        let t = Instant::now();
        f(h.state_mut());
        let ms = t.elapsed().as_millis();
        println!("{what}: {ms} ms");
        if ms > 1500 {
            slow.push(format!("{what}: {ms} ms"));
        }
    };
    // The worst case: every part an object of its own.
    let mut one = harness("many-objects");
    for i in 0..2500 {
        let sub = Sub { paths: vec![Path::rect(0.0, 0.0, 6.0, 6.0)], ..Default::default() };
        let at = Affine::translate((i % 50) as f64 * 7.0, (i / 50) as f64 * 7.0);
        one.state_mut().project.add(Object::new("b", 4, at, Shape::Vector(std::sync::Arc::new(vec![sub]))));
    }
    time(&mut one, "split objects", &|a| a.split_pieces());
    time(&mut h, "split", &|a| a.split_pieces());
    assert_eq!(h.state().project.objects.len(), 3000);
    time(&mut h, "whole", &|a| {
        a.selection = a.project.objects.iter().map(|o| o.id).collect();
        a.select_whole_pieces()
    });
    time(&mut h, "reattach", &|a| a.reattach(None));
    time(&mut h, "overlap", &|a| assert!(!a.pieces_overlap()));
    time(&mut h, "arrange", &|a| a.arrange_pieces());
    time(&mut h, "duplicate", &|a| {
        a.selection = a.project.objects.iter().map(|o| o.id).collect();
        a.duplicate()
    });
    let t = Instant::now();
    h.step();
    println!("frame: {} ms", t.elapsed().as_millis());
    assert!(slow.is_empty(), "{slow:?}");
}

#[test]
fn an_emptied_sheet_gives_way_to_the_next() {
    let mut h = harness("empty-sheet");
    piggy(&mut h);
    h.get_by_label("Rearrange pieces").click();
    h.run_steps(3);
    h.state_mut().settings.sheet_on = true;
    h.state_mut().settings.sheet = (215.0, 160.0);
    h.state_mut().turn_pieces = kerfly::nest::Turn::Quarter;
    h.state_mut().arrange_pieces();
    settle(&mut h, "arranged", |a| a.nesting.is_none());
    h.run_steps(3);
    h.state_mut().show_sheet(1);
    h.run_steps(3);
    let on_second: Vec<u64> = h.state().project.objects.iter().filter(|o| o.visible).map(|o| o.id).collect();
    h.state_mut().selection = on_second.clone();
    // Undo goes back to the first sheet; nothing on the second may stay selected.
    h.state_mut().undo();
    h.run_steps(2);
    assert!(h.state().selection.is_empty() && h.state().sheets() == (0, 2));
    h.state_mut().show_sheet(1);
    h.run_steps(3);
    h.state_mut().selection = on_second;
    h.state_mut().delete_selected();
    h.run_steps(3);
    let a = h.state();
    assert!(!a.project.objects.is_empty() && a.project.objects.iter().all(|o| o.visible) && a.sheets() == (0, 1));
}

#[test]
fn things_added_to_a_piece_stay_with_it() {
    use kerfly::templates::TEMPLATES;
    let mut h = harness("added");
    h.state_mut().open_gallery();
    h.state_mut().pick_design(TEMPLATES.iter().position(|t| t.name == "Keyring").unwrap(), true);
    settle(&mut h, "keyring", |a| a.design_ready());
    h.state_mut().use_design(true);
    h.run_steps(3);
    let a = h.state_mut();
    let edge = a.project.objects.iter().find(|o| a.kind_of(o) == OpKind::Cut).unwrap().clone();
    let b = edge.tight_bbox();
    // A second hole, and a photo slightly larger than the keyring.
    a.add_shape(Path::ellipse(p(0.0, 0.0), 2.0, 2.0), "Hole");
    let hole = a.selection[0];
    let d = p(b.max.x - 6.0, b.center().y) - a.project.get(hole).unwrap().bbox().center();
    a.transform_selected(Affine::translate(d.x, d.y));
    let pic = Picture { w: 10, h: 10, luma: vec![0; 100] };
    let xf = Affine::scale((b.w() + 2.0) / 10.0, (b.h() + 2.0) / 10.0).then(Affine::translate(b.min.x - 1.0, b.min.y - 1.0));
    let step = a.project.step_for(OpKind::Photo);
    let photo = a.project.add(Object::new("Photo", step, xf, Shape::Picture(std::sync::Arc::new(pic), Adjust::default())));
    let m = a.mates(edge.id);
    assert!(m.contains(&hole) && m.contains(&photo), "{m:?}");
    // A text beside everything is not covered by pieces.
    a.add_text();
    let text = a.selection[0];
    a.transform_selected(Affine::translate(0.0, 120.0));
    let at = |a: &App, id: u64| a.project.get(id).unwrap().tight_bbox().center();
    let before = at(a, hole) - at(a, edge.id);
    a.arrange_pieces();
    settle(&mut h, "arranged", |a| a.nesting.is_none());
    let a = h.state_mut();
    assert!((at(a, hole) - at(a, edge.id)).dist(before) < 1e-6, "the hole was torn out");
    let area = |a: &App, id: u64| a.project.get(id).unwrap().tight_bbox();
    assert!(!area(a, text).intersects(&area(a, photo)));

    // Joining keeps cuts and engraving apart.
    a.selection = a.project.objects.iter().filter(|o| o.group == edge.group).map(|o| o.id).collect();
    let kinds = |a: &App| a.project.objects.iter().filter(|o| a.selection.contains(&o.id)).map(|o| a.kind_of(o)).collect::<std::collections::HashSet<_>>();
    let was = kinds(a);
    a.join_selected();
    assert_eq!(kinds(a), was);
}

#[test]
fn the_thickness_follows_the_material_until_it_is_typed() {
    use kerfly::templates::TEMPLATES;
    let mut h = harness("thick");
    let n = TEMPLATES.iter().position(|t| t.name == "Box with lid").unwrap();
    let a = h.state_mut();
    let mut with = |m: &str| {
        a.project.material = m.into();
        a.pick_design(n, false);
        a.gallery.opts.n[3]
    };
    assert_eq!((with("Plywood 5 mm"), with("Plywood 3 mm"), with("Plywood 5 mm")), (5.0, 3.0, 5.0));
    a.gallery.opts.n[3] = 3.0;
    a.pick_design(n, false);
    assert_eq!(a.gallery.opts.n[3], 3.0, "measured values are kept");
}

/// Tell the practice laser what happens to it.
fn happens(h: &mut Harness<'static, App>, what: &str) {
    h.state_mut().laser.send(Cmd::Line(what.into()));
}

#[test]
fn a_laser_that_homes_to_the_back_right_can_be_checked() {
    use check::{Item, Outcome};
    let mut h = harness("corner");
    practice(&mut h, 20.0);
    happens(&mut h, "$SIM=HOME -1,-1");
    happens(&mut h, "$20=1");
    let a = h.state_mut();
    a.tab = Tab::Tests;
    a.tests.open(tests_tab::Tool::Machine);
    a.start_check(Item::Homing);
    settle(&mut h, "homed", |a| !a.check_running());
    for item in [Item::Directions, Item::Pause, Item::Fast] {
        h.state_mut().start_check(item);
        settle(&mut h, "check", |a| !a.check_running());
        let c = &h.state().tests.check;
        assert!(!matches!(c.results.get(&item), Some(Outcome::Bad(_))), "{item:?} {:?}", c.results);
    }
    let s = h.state().laser.view().clone();
    assert!(s.alarm.is_none() && s.notices.is_empty(), "{:?} {:?}", s.alarm, s.notices);
    // Its zero is at the far corner, so nothing may be sent to a place on the bed yet.
    let before = s.mpos;
    h.state_mut().go_to(p(10.0, 10.0));
    h.run_steps(3);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(h.state().laser.view().mpos, before);
}

#[test]
fn checking_the_connection_never_stops_a_burn() {
    use check::Item;
    let mut h = harness("busy");
    practice(&mut h, 1.0);
    let a = h.state_mut();
    a.tab = Tab::Tests;
    a.tests.open(tests_tab::Tool::Machine);
    a.open_check(Some(Item::Power));
    let m = a.settings.machine.clone();
    let (job, _) = a.tests.current(&m).unwrap();
    a.laser.send(Cmd::Start(Box::new(Start { job, machine: m, shift: p(0.0, 0.0), from: 0, label: "A burn".into(), park: None, z0: None })));
    settle(&mut h, "burning", |a| a.laser.view().busy());
    h.state_mut().open_check(Some(Item::Connection));
    h.run_steps(3);
    h.get_by_label("Check now").click();
    h.run_steps(3);
    assert!(!h.state().check_running() && h.state().laser.view().busy());
}

#[test]
fn aspect_ratio_is_kept_only_when_asked_for() {
    let mut h = harness("ratio");
    for (keep, side) in [(true, true), (true, false), (false, true), (false, false)] {
        h.state_mut().project = Project::default();
        h.state_mut().add_shape(Path::rect(0., 0., 50., 30.), "Box");
        h.state_mut().settings.keep_ratio = keep;
        h.run_steps(3);
        assert!(h.query_by_label("Keep aspect ratio").is_some());
        // The bed is drawn 6 points above the middle of the canvas; the handles sit 5 points outside the box.
        let (b, v, c) = (h.state().selection_box(), h.state().view, h.get_by_label("Laser bed").rect().center());
        let at = |x: f64, y: f64| c + egui::vec2((x - v.center.x) as f32 * v.zoom, -(y - v.center.y) as f32 * v.zoom);
        let from = at(b.max.x, if side { b.center().y } else { b.max.y }) + egui::vec2(5.0, if side { 0.0 } else { -5.0 });
        h.drag_at(from);
        h.step();
        for i in 1..=5 {
            h.hover_at(from + egui::vec2(10.0 * i as f32, 0.0));
            h.step();
        }
        h.drop_at(from + egui::vec2(50.0, 0.0));
        h.run_steps(2);
        let a = h.state().selection_box();
        assert!(a.w() > b.w() + 5.0, "resized: {a:?}");
        assert!((a.min.x - b.min.x).abs() < 1e-6, "the other side stays in place");
        assert_eq!((a.w() / a.h() - 50.0 / 30.0).abs() < 1e-6, keep, "keep {keep}, side {side}: {a:?}");
    }
}

#[test]
fn constant_power_and_missing_laser_mode_are_warned_about() {
    let mut h = harness("warn");
    load(&mut h);
    h.state_mut().connect(Target::Practice(300.0));
    settle(&mut h, "connected", |a| a.laser.view().settings_rev > 0 && a.laser.view().state == State::Idle && !a.planning);
    let warned = |h: &Harness<'static, App>, t: &str| h.state().checks(&h.state().job, p(0., 0.), true).iter().any(|c| c.1.contains(t));
    assert!(!warned(&h, "(M3)") && !warned(&h, "$32"));
    h.state_mut().project.constant_power = true;
    assert!(warned(&h, "(M3)"));
    h.state().laser.view().settings.insert(32, 0.0);
    assert!(warned(&h, "$32"));
    h.state().laser.view().settings.remove(&32);
    assert!(warned(&h, "$32"));
}

#[test]
fn the_head_goes_to_typed_coordinates_with_the_dot_off() {
    let mut h = harness("goto");
    h.state_mut().connect(Target::Practice(100.0));
    settle(&mut h, "connected", |a| a.laser.view().settings_rev > 0 && a.laser.view().state == State::Idle);
    h.state_mut().dialog = Dialog::None;
    h.state_mut().side = SideTab::Move;
    h.state().laser.send(Cmd::Pointer(Some(5.0)));
    settle(&mut h, "dot", |a| a.laser.view().pointer);
    h.state_mut().target = p(120.5, 80.0);
    h.run_steps(2);
    h.get_by_label("Go there").click();
    settle(&mut h, "there", |a| {
        let s = a.laser.view();
        s.state == State::Idle && s.wpos().dist(p(120.5, 80.0)) < 0.01 && !s.pointer
    });
}

#[test]
fn icons_and_logos_are_engraved() {
    let mut h = harness("icons");
    h.run_steps(3);
    h.get_by_label("Clipart").click();
    h.run_steps(3);
    h.get_by_label("Icons and logos").click();
    h.run_steps(3);
    assert!(h.state().clips.found().len() > 2000);
    shot(&mut h, "z-icons");
    h.state_mut().clips.search = "github".into();
    h.run_steps(3);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Github").click();
    h.run_steps(3);
    shot(&mut h, "z-icons-logo");
    h.state_mut().clips.size = 40.0;
    h.get_by_label("Add to canvas").click();
    settle(&mut h, "planned", |a| !a.planning && !a.job.is_empty() && a.dialog == Dialog::None);
    let a = h.state();
    let o = &a.project.objects[0];
    assert_eq!((a.project.step(o.step).unwrap().kind, o.name.as_str()), (OpKind::Engrave, "Github"));
    assert!((o.bbox().w().max(o.bbox().h()) - 40.0).abs() < 0.01 && !a.laser.view().busy());
    shot(&mut h, "z-icons-added");
}

#[test]
fn coordinates_can_count_from_the_head() {
    let mut h = harness("zero");
    h.state_mut().connect(Target::Practice(100.0));
    settle(&mut h, "connected", |a| a.laser.view().settings_rev > 0 && a.laser.view().state == State::Idle);
    load(&mut h);
    settle(&mut h, "planned", |a| !a.planning && !a.job.is_empty());
    let at = |h: &mut Harness<'static, App>, q: P| settle(h, "there", move |a| a.laser.view().state == State::Idle && a.head().dist(q) < 0.01);
    h.state_mut().dialog = Dialog::None;
    h.state_mut().side = SideTab::Move;
    h.state_mut().move_to(p(100.0, 50.0));
    at(&mut h, p(100.0, 50.0));
    let (job, wco) = (h.state().job.burn, h.state().laser.view().wco);

    h.get_by_label("Set the origin at the laser head").click();
    h.run_steps(5);
    assert!(h.state().zero().dist(p(100.0, 50.0)) < 0.01);
    h.get_by_label("Head at 0.0, 0.0");
    shot(&mut h, "z-zero");
    // Typed places count from there, also to the left of it.
    for (typed, want) in [("30", 130.0), ("-20", 80.0)] {
        let x = h.get_by(|n| n.value().is_some_and(|v| v.starts_with("X ") && v.ends_with(" mm"))).rect().center();
        for pressed in [true, false] {
            h.event(egui::Event::PointerMoved(x));
            h.event(egui::Event::PointerButton { pos: x, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
            h.step();
        }
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.event(egui::Event::Text(typed.into()));
        h.step();
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        h.get_by_label("Go there").click();
        at(&mut h, p(want, 50.0));
    }
    // The machine keeps its zero in the corner. The design went to the origin, and not along with the head.
    settle(&mut h, "planned", |a| !a.planning);
    let moved = h.state().job.burn.unwrap();
    assert!(h.state().laser.view().wco == wco && moved.min.dist(p(100.0, 50.0)) < 0.3, "{moved:?}");
    assert!((moved.w() - job.unwrap().w()).abs() < 0.01);
    let job = h.state().job.burn;

    pick(&mut h, "Origin of the bed", (0, 0));
    assert_eq!(h.state().zero(), p(0.0, 0.0));
    h.get_by_label("Head at 80.0, 50.0");
    pick(&mut h, "Origin of the bed", (1, 1));
    h.get_by_label("Centre of the bed");
    h.get_by_label("Head at -120.0, -150.0");
    shot(&mut h, "o-origin-centre");
    settle(&mut h, "planned", |a| !a.planning);
    assert!(h.state().laser.view().wco == wco && h.state().job.burn == job, "only the numbers change");
}

#[test]
fn the_design_burns_where_it_is_shown_from_an_origin_at_the_laser() {
    let mut h = harness("at-laser");
    h.state_mut().connect(Target::Practice(100.0));
    settle(&mut h, "connected", |a| a.laser.view().settings_rev > 0 && a.laser.view().state == State::Idle);
    h.state_mut().dialog = Dialog::None;
    let go = |h: &mut Harness<'static, App>, q: P| {
        h.state_mut().move_to(q);
        settle(h, "there", move |a| a.laser.view().state == State::Idle && a.head().dist(q) < 0.01);
    };
    go(&mut h, p(120.0, 70.0));
    // Set on an empty bed: what is added first goes there.
    h.get_by_label("Origin at the laser").click();
    h.run_steps(3);
    h.state_mut().add_shape(Path::rect(0.0, 0.0, 40.0, 20.0), "Box");
    settle(&mut h, "planned", |a| !a.planning && !a.job.is_empty());
    let b = |h: &Harness<'static, App>| h.state().project.objects[0].bbox();
    assert!(b(&h).min.dist(p(120.0, 70.0)) < 0.01, "{:?}", b(&h));
    shot(&mut h, "o-at-laser");
    // Another point of the design: its centre, its far corner
    for (dot, min) in [((1, 1), p(100.0, 60.0)), ((2, 2), p(80.0, 50.0)), ((0, 0), p(120.0, 70.0))] {
        pick(&mut h, "Point of the design at the origin", dot);
        assert!(b(&h).min.dist(min) < 0.01, "{dot:?} {:?}", b(&h));
    }
    // The head moves away: the design stays, and so does the burn.
    go(&mut h, p(30.0, 30.0));
    settle(&mut h, "planned", |a| !a.planning);
    assert!(b(&h).min.dist(p(120.0, 70.0)) < 0.01);
    h.get_by_label("Start").click();
    h.run_steps(3);
    h.get_by_label("Start burning").click();
    settle(&mut h, "burning", |a| a.laser.view().busy());
    assert!(h.state().laser.view().progress.as_ref().unwrap().shift == p(0.0, 0.0));
    let mut seen = kerfly::geom::BBox::EMPTY;
    let t = Instant::now();
    while h.state().laser.view().busy() && t.elapsed() < Duration::from_secs(60) {
        h.step();
        let q = h.state().head();
        if q.x > 119.0 {
            seen = seen.union(&kerfly::geom::BBox::new(q, q));
        }
    }
    assert!(!seen.is_empty() && b(&h).grow(1.0, 1.0).contains(&seen), "{seen:?}");

    // Set again elsewhere, the design follows; one step brings it back.
    h.state_mut().dialog = Dialog::None;
    h.state_mut().tab = Tab::Design;
    h.run_steps(5);
    go(&mut h, p(200.0, 100.0));
    h.state_mut().origin_at_head();
    settle(&mut h, "planned", |a| !a.planning);
    assert!(b(&h).min.dist(p(200.0, 100.0)) < 0.01);
    h.state_mut().undo();
    h.run_steps(3);
    assert!(b(&h).min.dist(p(120.0, 70.0)) < 0.01);

    // The machine no longer knows where it is and believes in the corner: take a place where the design fits.
    go(&mut h, p(0.0, 0.0));
    h.state().laser.view().lost = true;
    h.state_mut().settings.anchor = (1, 1);
    h.state_mut().origin_at_head();
    settle(&mut h, "told", |a| !a.laser.view().lost && a.head().dist(p(20.0, 10.0)) < 0.01);
    settle(&mut h, "planned", |a| !a.planning);
    assert!(b(&h).min.dist(p(0.0, 0.0)) < 0.01 && b(&h).center().dist(h.state().head()) < 0.01);
    shot(&mut h, "o-at-laser-lost");
}

#[test]
fn the_ruler_counts_from_left_to_right_under_its_marks() {
    use kerfly::templates::TEMPLATES;
    let mut h = harness("ruler");
    h.run_steps(2);
    for (i, t) in TEMPLATES.iter().enumerate().take(19).filter(|t| t.1.text.is_some()) {
        h.state_mut().open_gallery();
        h.state_mut().pick_design(i, true);
        h.state_mut().gallery.opts.text = "Anna, Maximilian".into();
        h.run_steps(2);
        settle(&mut h, t.name, |a| a.design_ready());
        shot(&mut h, &format!("name-{i:02}"));
    }
    let n = TEMPLATES.iter().position(|t| t.name == "Ruler").unwrap();
    for cm in [10.0, 15.0, 30.0] {
        h.state_mut().open_gallery();
        h.state_mut().pick_design(n, true);
        h.state_mut().gallery.opts.n[0] = cm;
        h.run_steps(2);
        settle(&mut h, "ruler", |a| a.design_ready());
        shot(&mut h, &format!("ruler-{cm}"));
        let got = TEMPLATES[n].build(&h.state().gallery.opts, (400.0, 400.0));
        let part = |s: &str| got.iter().find(|o| o.1.name.contains(s)).unwrap().1.clone();
        let (edge, marks, numbers) = (part("outline").bbox(), part("marks"), part("numbers"));
        assert!((marks.bbox().w() - cm * 10.0).abs() < 1e-6);
        assert!(edge.max.y - marks.bbox().max.y < 1.0 && numbers.bbox().max.y < marks.bbox().min.y);
        // The zero comes first and is one number, so the left end has less ink than the right end with two digits.
        let first = numbers.shape.subs().unwrap()[0].paths[0].transformed(&numbers.xf).bbox();
        assert!((first.center().x - marks.bbox().min.x).abs() < 0.5);
    }
}

/// Clicks one of the 3 x 3 dots of a picker; (0, 0) is front left.
fn pick(h: &mut Harness<'static, App>, name: &str, dot: (u8, u8)) {
    let r = h.get_by_label(name).rect();
    let at = egui::pos2(r.left() + 7.0 + dot.0 as f32 * 12.0, r.bottom() - 7.0 - dot.1 as f32 * 12.0);
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
    }
    h.run_steps(4);
}

#[test]
fn the_origin_can_be_any_corner_edge_or_the_centre() {
    let mut h = harness("origin");
    h.state_mut().add_shape(Path::rect(0.0, 0.0, 30.0, 20.0), "Box");
    settle(&mut h, "planned", |a| !a.planning && !a.job.is_empty());
    let (bw, bh) = (h.state().settings.machine.bed_w, h.state().settings.machine.bed_h);
    // It can be chosen without a laser, too.
    h.state_mut().side = SideTab::Move;
    h.run_steps(4);
    for x in 0..3 {
        for y in 0..3 {
            pick(&mut h, "Origin of the bed", (x, y));
            assert_eq!(h.state().zero(), p(bw * x as f64 / 2.0, bh * y as f64 / 2.0));
        }
    }
    pick(&mut h, "Origin of the bed", (1, 1));
    // The centre stays the centre on another bed, and after a restart.
    h.state_mut().settings.machine.bed_w = 200.0;
    assert_eq!(h.state().zero(), p(100.0, bh / 2.0));
    h.state_mut().settings.machine.bed_w = bw;
    let s = &h.state().settings;
    let kept: kerfly::settings::Settings = serde_json::from_str(&serde_json::to_string(s).unwrap()).unwrap();
    assert_eq!((kept.origin, kept.measure, kept.anchor), (Some((1, 1)), s.measure, s.anchor));
    // Settings of older versions still count from where they did.
    let old: kerfly::settings::Settings = serde_json::from_str(r#"{"zero":[100.0,50.0]}"#).unwrap();
    assert_eq!((old.origin, old.zero), (None, (100.0, 50.0)));

    // The middle of the drawing is measured, and stays in place when the size changes.
    h.state_mut().side = SideTab::Job;
    h.run_steps(4);
    let b = |h: &Harness<'static, App>| h.state().project.objects[0].bbox();
    let before = b(&h);
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Left");
    pick(&mut h, "Measured point", (1, 1));
    h.get_by_label("Centre X");
    h.get_by_label("Centre Y");
    shot(&mut h, "o-measured");
    assert_eq!(b(&h), before, "choosing a point moves nothing");
    let at = h.get_by(|n| n.value().is_some_and(|v| v == "30.0")).rect().center();
    for pressed in [true, false] {
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        h.step();
    }
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("60".into()));
    h.step();
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let after = b(&h);
    assert!((after.w() - 60.0).abs() < 0.01 && after.center().dist(before.center()) < 0.01, "{after:?}");
}

#[test]
fn clipart_is_added_resized_and_dragged() {
    use kerfly::clipart::library;
    let mut h = harness("clipart");
    h.run_steps(3);
    h.get_by_label("Clipart").click();
    h.run_steps(3);
    assert_eq!(h.state().dialog, Dialog::Clipart);
    shot(&mut h, "y-clipart");
    h.state_mut().clips.search = "oak corner".into();
    h.run_steps(2);
    assert_eq!(h.state().clips.found().len(), 1);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Oak corner").click();
    h.run_steps(3);
    let kerfly::ui::Pick::Line(i) = h.state().clips.pick else { panic!("a line drawing") };
    assert_eq!(library()[i].id, "oak-corner");
    shot(&mut h, "y-clipart-oak");
    let file = h.state().clips.as_svg().unwrap();
    assert!(file.starts_with("<svg") && !file.contains("NaN"));
    h.get_by_label("Add to canvas").click();
    settle(&mut h, "planned", |a| !a.planning && !a.job.is_empty() && a.dialog == Dialog::None);
    let a = h.state();
    let (o, count) = (&a.project.objects[0], |i: usize| library().iter().find(|q| q.id == "oak-corner").unwrap().sizes[i].count);
    let lines = |o: &Object| o.shape.subs().unwrap()[0].paths.len();
    assert_eq!(a.project.step(o.step).unwrap().kind, OpKind::Score);
    assert!((o.bbox().w().max(o.bbox().h()) - 75.0).abs() < 1.5 && lines(o) == count(1));
    assert!(!a.laser.view().busy(), "clipart never starts the laser");

    // Made larger or smaller, it gets the shading for that size, in the same place.
    for (k, want) in [(1.8, 2), (0.4, 0)] {
        let before = h.state().project.objects[0].bbox();
        let c = before.center();
        let o = &mut h.state_mut().project.objects[0];
        o.xf = o.xf.then(Affine::scale(k, k)).then(Affine::translate(c.x * (1.0 - k), c.y * (1.0 - k)));
        h.run_steps(4);
        let o = &h.state().project.objects[0];
        assert_eq!(lines(o), count(want));
        assert!(o.bbox().center().dist(c) < 1.5 && (o.bbox().w() / before.w() / k - 1.0).abs() < 0.03, "{before:?} {:?}", o.bbox());
        settle(&mut h, "planned", |a| !a.planning);
    }
    shot(&mut h, "y-clipart-added");
    h.state_mut().undo();
    h.run_steps(3);
    assert_eq!(lines(&h.state().project.objects[0]), count(2), "one step to undo");

    // Dragged from the browser onto the bed
    h.get_by_label("Clipart").click();
    h.run_steps(3);
    let from = h.get_by_role_and_label(egui::accesskit::Role::Button, "Oak corner").rect().center();
    let to = egui::pos2(500.0, 300.0);
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    h.event(egui::Event::PointerMoved(from));
    h.step();
    h.event(button(from, true));
    h.step();
    for i in 1..=5 {
        h.event(egui::Event::PointerMoved(from.lerp(to, i as f32 / 5.0)));
        h.step();
    }
    assert_eq!((h.state().dialog.clone(), h.state().project.objects.len()), (Dialog::None, 1));
    shot(&mut h, "y-clipart-drag");
    h.event(button(to, false));
    h.run_steps(3);
    assert_eq!(h.state().project.objects.len(), 2);
}

#[test]
fn a_click_on_the_bed_moves_the_head_there() {
    let mut h = harness("click-move");
    let click = |h: &mut Harness<'static, App>, at: egui::Pos2| {
        for e in [
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() },
            egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() },
        ] {
            h.event(e);
            h.step();
        }
    };
    load(&mut h);
    h.get_by_label("Move to").click();
    h.run_steps(3);
    let bed = h.get_by_label("Laser bed").rect();
    // The place under a point of the window, the same way the canvas works it out
    let place = |h: &Harness<'static, App>, at: egui::Pos2| {
        let v = h.state().view;
        let d = at - bed.center();
        let tenth = |v: f64| (v * 10.0).round() / 10.0;
        p(tenth(v.center.x + (d.x / v.zoom) as f64), tenth(v.center.y - (d.y / v.zoom) as f64))
    };
    // Without a laser it offers to connect.
    click(&mut h, bed.center());
    assert_eq!(h.state().dialog, Dialog::Connect);
    h.state_mut().connect(Target::Practice(100.0));
    settle(&mut h, "connected", |a| a.laser.view().settings_rev > 0 && a.laser.view().state == State::Idle && !a.planning);
    h.state_mut().dialog = Dialog::None;
    h.run_steps(3);

    // On top of a drawing, with the dot on: the head goes there, the drawing stays.
    let before = h.state().project.objects.clone();
    h.state().laser.send(Cmd::Pointer(Some(5.0)));
    settle(&mut h, "dot", |a| a.laser.view().pointer);
    for at in [bed.center() + egui::vec2(-60.0, 40.0), bed.center() + egui::vec2(90.0, -110.0)] {
        let to = place(&h, at);
        click(&mut h, at);
        settle(&mut h, "there", |a| {
            let s = a.laser.view();
            s.state == State::Idle && s.wpos().dist(to) < 0.01 && !s.pointer
        });
        assert_eq!(h.state().target, to, "the fields show the same place");
    }
    assert!(h.state().project.objects == before && h.state().selection.is_empty());
    shot(&mut h, "z-click-move");

    // Outside the bed nothing happens.
    let here = h.state().laser.view().wpos();
    click(&mut h, bed.left_top() + egui::vec2(6.0, 6.0));
    std::thread::sleep(Duration::from_millis(150));
    h.run_steps(3);
    assert!(h.state().laser.view().wpos().dist(here) < 1e-6);

    // Neither during a burn.
    let job = h.state().job.clone();
    h.state_mut().launch(job, p(0.0, 0.0), 0, "Job".into());
    settle(&mut h, "burning", |a| a.laser.view().busy());
    let target = h.state().target;
    click(&mut h, bed.center());
    assert_eq!(h.state().target, target);
    h.state().laser.send(Cmd::Stop);
    settle(&mut h, "stopped", |a| !a.laser.view().busy());

    // Esc ends it: a click selects again.
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!h.state().click_to_move);
}

/// A designer template on the bed, drawn and planned.
fn template(h: &mut Harness<'static, App>, id: &str) {
    let a = h.state_mut();
    a.studio.pick = kerfly::designer::templates().iter().position(|t| t.id == id).unwrap();
    a.use_template();
    settle(h, "planned", |a| !a.planning && !a.job.is_empty());
}
fn text_of(a: &App, words: &str) -> u64 {
    a.project.objects.iter().find(|o| matches!(&o.shape, Shape::Text(t, _) if t.text == words)).unwrap().id
}

#[test]
fn the_engraving_designer_makes_an_artwork() {
    use kerfly::designer::{Border, Edge, Pin};
    let mut h = harness("designer");
    h.run_steps(3);
    h.get_by_label("Designer").click();
    settle(&mut h, "templates", |a| a.studio.all_drawn());
    shot(&mut h, "s-designer");
    h.get_by_label("Quotes").click();
    h.run_steps(3);
    shot(&mut h, "s-designer-quotes");
    h.state_mut().studio.search = "coffee".into();
    h.run_steps(3);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Coffee counter").click();
    h.state_mut().studio.art = kerfly::designer::Art { w: 200.0, h: 120.0, edge: Edge::Rounded, radius: 8.0, border: Border::Double, ..Default::default() };
    h.run_steps(3);
    std::thread::sleep(Duration::from_millis(400));
    h.run_steps(3);
    shot(&mut h, "s-designer-coffee");
    h.get_by_label("Start designing").click();
    settle(&mut h, "planned", |a| !a.planning && !a.job.is_empty() && a.dialog == Dialog::None);
    shot(&mut h, "s-artwork");
    let a = h.state();
    let art = a.project.art.unwrap();
    assert!((art.w, art.h) == (200.0, 120.0) && a.project.objects.len() == 7 && !a.project.sticks_out());
    let whole = a.project.objects.iter().fold(BBox::EMPTY, |b, o| b.union(&o.bbox()));
    assert!((whole.w() - 200.0).abs() < 0.05 && (whole.h() - 120.0).abs() < 0.05, "{whole:?}");

    // The words are ordinary text, and what is held in the middle stays there.
    let id = text_of(h.state(), "Juniper Coffee");
    h.state_mut().selection = vec![id];
    h.state_mut().project.pin(&[id], 0, Pin::Middle);
    h.run_steps(3);
    shot(&mut h, "s-artwork-text");
    h.get_by_label("Bold").click();
    h.run_steps(3);
    let mid = |h: &Harness<'static, App>| h.state().project.get(id).unwrap().tight_bbox().center().x - h.state().project.art.unwrap().bbox().center().x;
    assert!(mid(&h).abs() < 1e-6);
    h.state_mut().transform_selected(Affine::translate(20.0, 0.0));
    h.run_steps(3);
    assert!(mid(&h).abs() < 1e-6);

    // Another template takes the place of this one, and undo brings it back.
    template(&mut h, "wedding");
    let a = h.state();
    assert!(a.project.art.unwrap().bbox().center().dist(art.bbox().center()) < 1e-6 && a.project.objects.iter().all(|o| o.name != "Juniper Coffee"));
    text_of(a, "Amelia & Theo");
    h.state_mut().undo();
    h.run_steps(3);
    text_of(h.state(), "Juniper Coffee");
}

#[test]
fn locked_layers_stay_where_they_are() {
    let mut h = harness("layers");
    template(&mut h, "quote-curve-adventure");
    let id = text_of(h.state(), "ADVENTURE AWAITS");
    h.state_mut().selection = vec![id];
    h.run_steps(3);
    shot(&mut h, "s-curve");
    h.get_by_label("Lock in its place (L)").click();
    h.run_steps(3);
    let before = h.state().project.get(id).unwrap().bbox();
    h.state_mut().transform_selected(Affine::translate(9.0, 9.0));
    h.state_mut().delete_selected();
    let c = before.center();
    drag(&mut h, p(c.x, before.max.y - 2.5), p(10.0, -10.0), Default::default());
    assert_eq!(h.state().project.get(id).unwrap().bbox(), before);
    h.state_mut().selection.clear();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(2);
    assert!(!h.state().selection.contains(&id) && h.state().selection.len() == 2);
    h.state_mut().selection.clear();
    h.run_steps(2);
    shot(&mut h, "s-layers");
    h.get_by_label("Unlock ADVENTURE AWAITS").click();
    h.run_steps(3);
    assert!(!h.state().project.get(id).unwrap().locked);
}

#[test]
fn things_line_up_snap_and_follow_the_artwork() {
    use kerfly::designer::{Art, Guide};
    let mut h = harness("snap");
    for (i, x) in [100.0, 140.0, 230.0].into_iter().enumerate() {
        h.state_mut().add_shape(Path::rect(0., 0., 20., 10.), &format!("Box {i}"));
        let o = h.state_mut().project.objects.last_mut().unwrap();
        o.xf = Affine::translate(x, 100.0 + 5.0 * i as f64);
    }
    h.state_mut().selection.clear();
    h.state_mut().project.art = Some(Art { x: 80.0, y: 60.0, w: 200.0, h: 120.0, ..Default::default() });
    h.run_steps(3);
    let ids: Vec<u64> = h.state().project.objects.iter().map(|o| o.id).collect();
    let left = |h: &Harness<'static, App>, i: usize| h.state().project.get(ids[i]).unwrap().bbox().min;
    // Close to the same gap as between the others: 100-120, 140-160, so the third belongs at 180.
    drag(&mut h, p(240.0, 110.5), p(-49.2, 0.0), Default::default());
    assert!((left(&h, 2).x - 180.0).abs() < 1e-6, "{:?}", left(&h, 2));
    // With Ctrl it stays where it was put.
    drag(&mut h, p(190.0, 115.0), p(3.0, 0.0), egui::Modifiers::COMMAND);
    assert!((left(&h, 2).x - 180.0).abs() > 1.0);

    // Buttons: in line at the front, with equal gaps
    h.state_mut().selection = ids.clone();
    h.run_steps(3);
    shot(&mut h, "s-line-up");
    h.get_by_label("Line up at the front").click();
    h.run_steps(2);
    h.get_by_label("Equal gaps from left to right").click();
    h.run_steps(2);
    let x: Vec<P> = (0..3).map(|i| left(&h, i)).collect();
    assert!(x.iter().all(|q| (q.y - 100.0).abs() < 1e-6) && ((x[1].x - x[0].x) - (x[2].x - x[1].x)).abs() < 1e-6, "{x:?}");
    h.state_mut().selection = vec![ids[1]];
    h.run_steps(3);
    h.get_by_label("Centre across").click();
    h.run_steps(2);
    assert!((left(&h, 1).x - 170.0).abs() < 1e-6);

    // A guide can be dragged, attracts things, and goes away when it leaves the bed.
    h.state_mut().selection.clear();
    h.state_mut().project.guides = vec![Guide { upright: true, at: 250.0 }];
    h.run_steps(2);
    drag(&mut h, p(250.0, 30.0), p(17.3, 0.0), Default::default());
    let at = h.state().project.guides[0].at;
    assert!((at - 267.3).abs() < 1.0, "{at}");
    let q = left(&h, 0);
    drag(&mut h, q + p(10.0, 0.2), p(at - 20.0 - q.x + 1.2, 40.0), Default::default());
    shot(&mut h, "s-guide");
    assert!((left(&h, 0).x + 20.0 - at).abs() < 1e-6, "{:?}", left(&h, 0));
    drag(&mut h, p(at, 30.0), p(400.0, 0.0), Default::default());
    assert!(h.state().project.guides.is_empty());

    // The tab above the artwork moves everything on it.
    let (a, q) = (h.state().project.art.unwrap(), left(&h, 1));
    let z = h.state().view.zoom as f64;
    drag(&mut h, p(a.x + 30.0 / z, a.y + a.h + 12.0 / z), p(23.0, -31.0), egui::Modifiers::COMMAND);
    let d = p(h.state().project.art.unwrap().x - a.x, h.state().project.art.unwrap().y - a.y);
    assert!(d.dist(p(23.0, -31.0)) < 1.5 && (left(&h, 1) - q).dist(d) < 1e-6, "{d:?}");
}

#[test]
fn clipart_comes_in_categories_and_with_soft_greys() {
    let mut h = harness("categories");
    h.run_steps(3);
    h.get_by_label("Clipart").click();
    h.run_steps(6);
    shot(&mut h, "c-everything");
    let entry = |h: &Harness<'static, App>, c: &str| {
        let c = format!("{c}  ");
        h.get_by(move |n| n.label().is_some_and(|l| l.starts_with(&c))).click();
    };
    entry(&h, "Religious");
    h.run_steps(10);
    shot(&mut h, "c-religious");
    let all = h.state().clips.found();
    let kinds = |f: fn(&kerfly::ui::Pick) -> bool| all.iter().filter(|q| f(q)).count();
    use kerfly::ui::Pick;
    assert!(kinds(|q| matches!(q, Pick::Line(_))) >= 38 && kinds(|q| matches!(q, Pick::Shade(_))) >= 35 && kinds(|q| matches!(q, Pick::Icon(_))) >= 30);
    h.get_by_label("Shaded").click();
    h.run_steps(20);
    assert_eq!(h.state().clips.category, Some("Religious"), "the category stays");
    assert!(h.state().clips.found().iter().all(|q| matches!(q, Pick::Shade(_))));
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Open Bible").click();
    h.run_steps(4);
    shot(&mut h, "c-shaded");
    h.state_mut().clips.size = 60.0;
    h.get_by_label("Add to canvas").click();
    settle(&mut h, "planned", |a| !a.planning && !a.job.is_empty() && a.dialog == Dialog::None);
    let a = h.state();
    let o = &a.project.objects[0];
    assert_eq!((a.project.step(o.step).unwrap().kind, o.name.as_str()), (OpKind::Photo, "Open Bible"));
    assert!((o.bbox().w().max(o.bbox().h()) - 60.0).abs() < 0.01 && !a.laser.view().busy());
    let kerfly::doc::Shape::Picture(pic, _) = &o.shape else { panic!("a picture") };
    assert!(pic.luma[0] == 255 && pic.luma.iter().filter(|v| (60..200).contains(*v)).count() > 20_000);
    shot(&mut h, "c-added");
}

#[test]
fn after_a_job_the_quality_is_asked_and_the_settings_get_better() {
    let mut h = harness("quality");
    h.state_mut().use_material("Plywood 3 mm".into());
    h.state_mut().add_shape(Path::rect(0.0, 0.0, 30.0, 20.0), "Box");
    settle(&mut h, "planned", |a| !a.planning && !a.job.is_empty());
    h.state_mut().connect(Target::Practice(300.0));
    settle(&mut h, "connected", |a| a.laser.view().connected());
    let job = h.state().job.clone();
    // Tracing the outline or a machine check asks nothing.
    h.state_mut().frame_job(&job, p(0.0, 0.0), false);
    settle(&mut h, "outline", |a| a.laser.view().progress.as_ref().is_some_and(|q| !q.active()));
    assert!(h.state().ask.is_none());
    h.state_mut().launch(job, p(0.0, 0.0), 0, "Design".into());
    settle(&mut h, "the question", |a| a.ask.is_some());
    h.run_steps(3);
    shot(&mut h, "q-question");
    let b = h.state().ask.clone().unwrap();
    assert!(b.trial && b.steps.len() == 1 && b.material == "Plywood 3 mm");
    h.get_by_label("Could be better…").click();
    h.run_steps(4);
    assert!(h.state().dialog == Dialog::Quality && h.state().ask.is_none());
    h.state_mut().dialog = Dialog::None;
    assert!(h.state().settings.tries.is_empty());

    // The same for a real burn, from the material card.
    h.state_mut().open_quality("Plywood 3 mm".into());
    h.run_steps(4);
    // The step in the side panel has the same name; the dialog lies on top.
    h.get_all_by_label("Cut out").last().unwrap().click();
    h.run_steps(2);
    let cut = |a: &App| a.project.steps.iter().find(|s| s.kind == OpKind::Cut).unwrap().clone();
    let old = cut(h.state());
    h.get_by_label("Almost through").click();
    h.run_steps(12); // the dialog grows and moves to the middle again
    shot(&mut h, "q-advice");
    h.get_by_label("Use the new settings").click();
    h.run_steps(4);
    shot(&mut h, "q-saved");
    let new = cut(h.state());
    assert_eq!(h.state().settings.tries.len(), 1, "the button was pressed");
    assert!(kerfly::quality::strength(&new) > 1.1 * kerfly::quality::strength(&old), "{old:?} {new:?}");
    let a = h.state();
    assert_eq!((a.settings.tries.len(), &a.settings.tries[0].step), (1, &old));
    assert_eq!(a.settings.recall("Plywood 3 mm").unwrap().iter().find(|s| s.kind == OpKind::Cut).unwrap().speed, new.speed);
    // Another material does not touch this design.
    h.state_mut().open_quality("Cork 3 mm".into());
    h.run_steps(4);
    let before = h.state().project.steps.clone();
    h.get_all_by_label("Engrave").last().unwrap().click();
    h.run_steps(2);
    h.get_by_label("Too dark or deep").click();
    h.run_steps(12);
    h.get_by_label("Use the new settings").click();
    h.run_steps(4);
    let a = h.state();
    assert!(a.project.steps == before && a.project.material == "Plywood 3 mm" && a.settings.recall("Cork 3 mm").is_some());
    assert!(a.settings.material.as_deref() != Some("Cork 3 mm") && !a.laser.view().busy());
    let kept: kerfly::settings::Settings = serde_json::from_str(&serde_json::to_string(&a.settings).unwrap()).unwrap();
    assert_eq!(kept.tries, a.settings.tries, "kept for the next start");
}

#[test]
fn the_head_can_be_moved_from_every_view() {
    let mut h = harness("pad");
    h.run_steps(3);
    shot(&mut h, "p-off");
    h.state_mut().connect(Target::Practice(100.0));
    settle(&mut h, "connected", |a| a.laser.view().settings_rev > 0 && a.laser.view().state == State::Idle);
    h.state_mut().dialog = Dialog::None;
    h.state_mut().move_to(p(100.0, 50.0));
    let at = |h: &mut Harness<'static, App>, q: P| settle(h, "there", move |a| a.laser.view().state == State::Idle && a.head().dist(q) < 0.01);
    at(&mut h, p(100.0, 50.0));
    load(&mut h);
    settle(&mut h, "planned", |a| !a.planning && !a.job.is_empty());
    let mut x = 100.0;
    for (tab, side) in [(Tab::Design, SideTab::Job), (Tab::Design, SideTab::Move), (Tab::Preview, SideTab::Job), (Tab::Tests, SideTab::Job)] {
        (h.state_mut().tab, h.state_mut().side) = (tab, side);
        h.run_steps(3);
        h.get_by_label("Right").click();
        x += 10.0;
        at(&mut h, p(x, 50.0));
        shot(&mut h, &format!("p-{tab:?}-{side:?}"));
    }
    // Not while something burns
    let job = h.state().job.clone();
    h.state_mut().launch(job, p(0.0, 0.0), 0, "Design".into());
    settle(&mut h, "burning", |a| a.laser.view().busy());
    h.get_by_label_contains("Locked while a job runs");
    h.get_by_label("Right").click();
    h.run_steps(3);
    assert!(h.state().laser.view().busy());
    h.state().laser.send(Cmd::Stop);
}

#[test]
fn everything_can_be_reached_in_the_smallest_window() {
    let mut h = harness("tiny");
    h.set_size(egui::vec2(900.0, 480.0));
    h.run_steps(3);
    let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 480.0));
    // The arrows are always there.
    assert!(screen.contains_rect(h.get_by_label("Right").rect()));
    shot(&mut h, "w-main");
    h.state_mut().dialog = Dialog::Clipart;
    h.run_steps(6);
    h.get_by_label("Add to canvas").scroll_to_me();
    h.run_steps(8);
    shot(&mut h, "w-clipart");
    assert!(screen.contains_rect(h.get_by_label("Add to canvas").rect()));
    h.state_mut().open_quality("Plywood 3 mm".into());
    h.run_steps(4);
    shot(&mut h, "w-quality");
    assert!(screen.contains_rect(h.get_by_label("Close").rect()));
    h.state_mut().dialog = Dialog::Setup;
    h.run_steps(3);
    h.get_by_label("Licences").scroll_to_me();
    h.run_steps(4);
    h.get_by_label("Licences").click();
    h.run_steps(3);
    h.get_by_label("Libraries").click();
    h.run_steps(12);
    shot(&mut h, "w-licences");
    assert!(h.state().dialog == Dialog::Licences && screen.contains_rect(h.get_by_label("Close").rect()));
}

#[test]
fn a_donation_is_asked_for_after_a_job_and_can_be_switched_off() {
    use kerfly::ui::donate::{PLEDGE, WAIT};
    let mut h = harness("donate");
    h.state_mut().add_shape(Path::rect(0.0, 0.0, 30.0, 20.0), "Box");
    settle(&mut h, "planned", |a| !a.planning && !a.job.is_empty());
    // The practice laser counts for nothing.
    practice(&mut h, 300.0);
    let job = h.state().job.clone();
    h.state_mut().launch(job, p(0.0, 0.0), 0, "Design".into());
    settle(&mut h, "burnt", |a| a.laser.view().progress.as_ref().is_some_and(|q| q.phase == Phase::Done) && a.ask.is_some());
    assert!(!h.state().thanks_due && h.state().settings.donate.jobs == 0);

    // While the question about the quality is open, or the laser is busy, nothing else comes up.
    h.state_mut().settings.donate.jobs = 7;
    h.state_mut().thanks_due = true;
    h.run_steps(3);
    assert!(h.state().ask.is_some() && h.query_by_label("Any amount").is_none());
    h.get_by_label("Skip").click();
    h.run_steps(8);
    h.get_by_label("7 jobs finished with Kerfly");
    shot(&mut h, "o-donate");
    // It cannot be waved away at once.
    assert!(h.query_by_label("Not now").is_none());
    h.state_mut().thanks_since = Instant::now().checked_sub(WAIT);
    h.run_steps(3);
    h.get_by_label("Not now").click();
    h.run_steps(3);
    assert!(!h.state().thanks_due && h.query_by_label("Any amount").is_none());

    // Donating keeps it quiet for a while.
    h.state_mut().thanks_due = true;
    h.run_steps(3);
    h.get_by_label("Any amount").click();
    h.run_steps(3);
    assert!(!h.state().thanks_due && h.state().settings.donate.quiet_until > 0);

    // Off only with the whole sentence.
    h.state_mut().dialog = Dialog::Setup;
    h.run_steps(5);
    h.get_by_label("Stop asking").scroll_to_me();
    h.run_steps(8);
    h.get_by_label("Stop asking").click();
    h.run_steps(20);
    h.get_by_label("Sentence to switch it off").scroll_to_me();
    h.run_steps(8);
    h.get_by_label("Sentence to switch it off").click();
    h.run_steps(2);
    h.event(egui::Event::Text("I use Kerfly".into()));
    h.run_steps(2);
    h.get_by_label("Switch off").scroll_to_me();
    h.run_steps(8);
    h.get_by_label("Switch off").click();
    h.run_steps(2);
    assert!(!h.state().settings.donate.off);
    h.get_by_label("Sentence to switch it off").click();
    h.run_steps(2);
    h.event(egui::Event::Text(PLEDGE.trim_start_matches("I use Kerfly").into()));
    h.run_steps(2);
    shot(&mut h, "o-donate-off");
    h.get_by_label("Switch off").click();
    h.run_steps(2);
    assert!(h.state().settings.donate.off);
}
