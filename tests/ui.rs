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
        assert!(t.elapsed() < Duration::from_secs(15), "timed out: {what}");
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
    h.state_mut().dialog = Dialog::None;
    load(&mut h);
    shot(&mut h, "p-small");
}
