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
