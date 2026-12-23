use kerfly::{cam, doc::*, geom::*, grbl::*, job::*};
use std::sync::{Arc, atomic::AtomicBool};
use std::time::{Duration, Instant};

fn wait(l: &Laser, what: &str, f: impl Fn(&Shared) -> bool) {
    let t = Instant::now();
    while !f(&l.view()) {
        assert!(t.elapsed() < Duration::from_secs(20), "timed out: {what}: {:?} {:?}", l.view().state, l.view().progress);
        std::thread::sleep(Duration::from_millis(3));
    }
}
fn connect(k: f64) -> Laser {
    let l = Laser::new(|| {});
    l.send(Cmd::Connect(Target::Practice(k), 115200));
    wait(&l, "connect", |s| s.connected() && s.settings_rev > 0 && s.state == State::Idle);
    l
}
fn job(m: &Machine) -> Arc<Job> {
    let mut q = Project::default();
    let sub = Sub { paths: vec![Path::ellipse(p(60., 60.), 20., 20.)], ..Default::default() };
    for st in [1, 4] {
        q.add(Object::new("c", st, Affine::IDENTITY, Shape::Vector(Arc::new(vec![sub.clone()]))));
    }
    Arc::new(cam::build(&q, m, true, &AtomicBool::new(false)).ok().unwrap())
}
fn start(l: &Laser, j: &Arc<Job>, from: usize) {
    l.send(Cmd::Start(Box::new(Start { job: j.clone(), machine: Machine::default(), shift: p(0., 0.), from, label: "t".into(), park: Some(p(0., 0.)), z0: None })));
    wait(l, "start", |s| s.progress.as_ref().is_some_and(|q| q.phase == Phase::Running && q.index >= from));
}
fn phase(s: &Shared) -> Option<Phase> {
    s.progress.as_ref().map(|q| q.phase.clone())
}

#[test]
fn whole_job_runs_and_parks() {
    let l = connect(2000.0);
    assert_eq!(l.view().settings[&130], 400.0);
    let j = job(&Machine::default());
    start(&l, &j, 0);
    wait(&l, "done", |s| phase(s) == Some(Phase::Done));
    let s = l.view();
    assert_eq!(s.state, State::Idle);
    assert!(s.wpos().dist(p(0., 0.)) < 0.01);
    assert!(s.notices.is_empty(), "{:?}", s.notices);
}

#[test]
fn pause_resume_stop_then_continue_from_there() {
    let l = connect(20.0);
    let j = job(&Machine::default());
    start(&l, &j, 0);
    wait(&l, "some progress", |s| s.progress.as_ref().unwrap().index > 100);
    l.send(Cmd::Pause);
    wait(&l, "hold", |s| s.state == State::Hold);
    let at = l.view().mpos;
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(l.view().mpos, at);
    l.send(Cmd::Resume);
    wait(&l, "moving", |s| s.mpos != at && s.state == State::Run);
    let t = Instant::now();
    l.send(Cmd::Stop);
    wait(&l, "stopped", |s| phase(s) == Some(Phase::Stopped));
    assert!(t.elapsed() < Duration::from_millis(1500));
    // Stopping waits until the head stands still: no alarm, and the position is still good.
    assert!(l.view().alarm.is_none() && !l.view().unsure);
    let i = l.view().progress.as_ref().unwrap().index;
    assert!(i > 100 && i < j.moves.len());
    wait(&l, "idle", |s| s.state == State::Idle);
    start(&l, &j, i.saturating_sub(20));
    l.send(Cmd::Stop);
    wait(&l, "stopped again", |s| phase(s) == Some(Phase::Stopped));
}

#[test]
fn the_stream_is_lossless() {
    use kerfly::sim::SimPort;
    // Drive the simulator directly with the documented character-counting rule and compare what was burnt.
    let m = Machine::default();
    let j = job(&m);
    let mut sim = SimPort::new(1e6);
    let stats = sim.stats.clone();
    let (mut flight, mut text) = (std::collections::VecDeque::new(), String::new());
    let mut buf = [0u8; 512];
    let mut lines = j.gcode(&m, p(0., 0.), 0).filter(|l| !l.starts_with(';')).peekable();
    while lines.peek().is_some() || !flight.is_empty() {
        while let Some(g) = lines.peek() {
            if flight.iter().sum::<usize>() + g.len() + 1 > 127 {
                break;
            }
            let g = lines.next().unwrap();
            flight.push_back(g.len() + 1);
            sim.write_all(format!("{g}\n").as_bytes()).unwrap();
        }
        let n = sim.read(&mut buf).unwrap();
        text.push_str(&String::from_utf8_lossy(&buf[..n]));
        while let Some(i) = text.find('\n') {
            if text[..i].trim() == "ok" {
                flight.pop_front();
            }
            text.drain(..=i);
        }
    }
    std::thread::sleep(Duration::from_millis(5));
    sim.read(&mut buf).unwrap();
    let want: f64 = j.moves.windows(2).filter(|w| w[1].power() > 0.0).map(|w| w[0].p().dist(w[1].p())).sum();
    let s = stats.lock().unwrap();
    assert!(!s.overflow && s.bad_lines.is_empty() && s.hot_travel == 0, "{s:?}");
    assert!((s.burnt_mm - want).abs() / want < 0.001, "{} vs {want}", s.burnt_mm);
}

#[test]
fn jog_limits_are_explained() {
    let l = connect(100.0);
    l.send(Cmd::Jog { d: [-10.0, 0.0, 0.0], feed: 3000.0 });
    wait(&l, "notice", |s| s.notices.iter().any(|n| n.contains("work area")));
    l.send(Cmd::Goto { x: 50.0, y: 60.0, feed: 3000.0 });
    wait(&l, "arrived", |s| s.state == State::Idle && s.wpos().dist(p(50., 60.)) < 0.01);
}

#[test]
fn speed_and_power_can_be_adjusted_during_a_burn() {
    let l = connect(20.0);
    let j = job(&Machine::default());
    start(&l, &j, 0);
    l.send(Cmd::Adjust(0x91));
    l.send(Cmd::Adjust(0x9B));
    wait(&l, "adjusted", |s| s.over == [110, 90]);
    l.send(Cmd::Stop);
    wait(&l, "stopped", |s| phase(s) == Some(Phase::Stopped));
}

fn line(l: &Laser, t: &str) {
    l.send(Cmd::Line(t.into()));
}

#[test]
fn the_dot_goes_off_even_while_the_head_moves() {
    let l = connect(5.0);
    l.send(Cmd::Pointer(Some(5.0)));
    wait(&l, "dot", |s| s.pointer);
    l.send(Cmd::Goto { x: 300.0, y: 0.0, feed: 3000.0 });
    wait(&l, "moving", |s| s.state == State::Jog);
    l.send(Cmd::Pointer(None));
    wait(&l, "off", |s| !s.pointer);
    let s = l.view();
    assert!(s.log.iter().any(|t| t == "> M5S0") && !s.log.iter().any(|t| t.contains("error")), "{:?}", s.log);
}

#[test]
fn a_switch_pressed_by_hand_only_locks_the_laser() {
    let l = connect(50.0);
    line(&l, "$21=1");
    line(&l, "$SIM=PIN X");
    wait(&l, "locked", |s| s.alarm == Some(1) && s.state == State::Alarm);
    // It has to go on answering although real lasers wait for a reset now.
    std::thread::sleep(Duration::from_millis(500));
    line(&l, "$SIM=PIN");
    l.send(Cmd::Unlock);
    wait(&l, "unlocked", |s| s.connected() && s.state == State::Idle);
    assert!(l.view().lost, "the position is no longer certain");
    l.send(Cmd::Home);
    wait(&l, "homed", |s| s.homed && !s.lost);
}

#[test]
fn an_open_lid_can_be_continued_and_a_late_pause_does_nothing() {
    let l = connect(50.0);
    line(&l, "$SIM=DOOR");
    wait(&l, "open", |s| s.state == State::Door);
    l.send(Cmd::Resume);
    wait(&l, "closed", |s| s.state == State::Idle);
    l.send(Cmd::Pause);
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(l.view().state, State::Idle);
}

#[test]
fn a_stopped_burn_cannot_be_continued_after_reconnecting() {
    let l = connect(20.0);
    let j = job(&Machine::default());
    start(&l, &j, 0);
    wait(&l, "some progress", |s| s.progress.as_ref().unwrap().index > 100);
    l.send(Cmd::Stop);
    wait(&l, "stopped", |s| phase(s) == Some(Phase::Stopped) && !s.unsure);
    l.send(Cmd::Disconnect);
    wait(&l, "disconnected", |s| !s.connected());
    l.send(Cmd::Connect(Target::Practice(20.0), 115200));
    wait(&l, "again", |s| s.connected() && s.settings_rev > 1);
    assert!(l.view().unsure && l.view().lost);
}

#[test]
fn a_stopped_burn_brings_the_head_back_up() {
    let l = connect(20.0);
    let m = Machine { has_z: true, ..Machine::default() };
    let mut q = Project::default();
    (q.steps[3].passes, q.steps[3].z_step) = (3, 1.0);
    let sub = Sub { paths: vec![Path::ellipse(p(60., 60.), 20., 20.)], ..Default::default() };
    q.add(Object::new("c", 4, Affine::IDENTITY, Shape::Vector(Arc::new(vec![sub]))));
    let j = Arc::new(cam::build(&q, &m, true, &AtomicBool::new(false)).ok().unwrap());
    l.send(Cmd::Start(Box::new(Start { job: j, machine: m, shift: p(0., 0.), from: 0, label: "t".into(), park: None, z0: None })));
    wait(&l, "second pass", |s| s.mpos[2] < -0.9);
    l.send(Cmd::Stop);
    wait(&l, "stopped", |s| phase(s) == Some(Phase::Stopped));
    wait(&l, "back up", |s| s.state == State::Idle && s.mpos[2].abs() < 0.01);
}
