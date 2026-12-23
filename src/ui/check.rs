//! "Check the machine": goes through everything a laser has to do, one function after the other. What the controller can
//! tell is judged automatically; for the rest the user is asked what they see.
use super::*;
use crate::tools::{Mark, PowerTest, SizeTest};
use egui::DragValue;
use std::collections::{BTreeMap, BTreeSet};

/// Name of the movements made here. They burn nothing and cannot be continued later.
pub const LABEL: &str = "Test moves";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Item {
    Connection,
    Switches,
    Homing,
    Directions,
    Pause,
    Fast,
    Dot,
    Air,
    Power,
    Size,
}

impl Item {
    pub const ALL: [Item; 10] =
        [Item::Connection, Item::Switches, Item::Homing, Item::Directions, Item::Pause, Item::Fast, Item::Dot, Item::Air, Item::Power, Item::Size];
    pub fn name(self) -> &'static str {
        match self {
            Item::Connection => "Connection and settings",
            Item::Switches => "End switches and sensors",
            Item::Homing => "Homing",
            Item::Directions => "Directions",
            Item::Pause => "Pause and stop",
            Item::Fast => "Fast moves",
            Item::Dot => "Laser dot",
            Item::Air => "Air assist",
            Item::Power => "Laser power",
            Item::Size => "Exact size",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Outcome {
    Good,
    /// What is wrong and what helps.
    Bad(String),
    Skipped,
}

/// A check that is being carried out.
struct Run {
    item: Item,
    stage: u8,
    since: Instant,
    /// When the current stage began.
    mark: Instant,
    start: [f64; 3],
    held: [f64; 3],
    rev: u32,
}

#[derive(Default)]
pub struct Check {
    pub open: Option<Item>,
    pub results: BTreeMap<Item, Outcome>,
    run: Option<Run>,
    /// Which axis moves next in the direction check, and whether it just moved.
    axis: usize,
    moved: bool,
    fast_done: bool,
    /// Was this page on screen in the last frame?
    shown: bool,
    seen: BTreeSet<char>,
    air: Option<Instant>,
    /// Lengths the user measured.
    measured: Option<(f64, f64)>,
    facts: Vec<String>,
}

fn pin(c: char) -> &'static str {
    match c {
        'X' => "Left/right switch",
        'Y' => "Front/back switch",
        'Z' => "Height switch",
        'P' => "Probe",
        'D' => "Lid",
        'H' => "Pause button",
        'R' => "Reset button",
        'S' => "Start button",
        _ => "Other input",
    }
}

const WAYS: [(&str, &str); 3] = [("to the right", "left and right"), ("to the back", "front and back"), ("up", "up and down")];

impl App {
    pub fn check_running(&self) -> bool {
        self.tests.check.run.is_some()
    }

    fn next_check(&mut self) {
        let c = &mut self.tests.check;
        let from = c.open.map_or(0, |i| i as usize + 1);
        let next = Item::ALL.iter().cycle().skip(from).take(Item::ALL.len()).find(|i| !c.results.contains_key(i)).copied();
        self.open_check(next);
    }

    pub fn open_check(&mut self, i: Option<Item>) {
        self.leave_check();
        let c = &mut self.tests.check;
        c.open = i;
        (c.axis, c.moved, c.fast_done, c.measured) = (0, false, false, None);
        self.fit_view();
    }

    /// Nothing may stay switched on when a check is left.
    pub fn leave_check(&mut self) {
        if self.tests.check.air.take().is_some() {
            self.laser.send(Cmd::Line("M9".into()));
        }
        if matches!(self.tests.check.open, Some(Item::Dot | Item::Fast)) && self.laser.view().pointer {
            self.toggle_pointer(false);
        }
    }

    pub fn judge(&mut self, i: Item, r: Outcome) {
        let good = r != Outcome::Skipped && !matches!(r, Outcome::Bad(_));
        self.tests.check.results.insert(i, r.clone());
        // A problem stays open, so its advice can be read.
        if good || r == Outcome::Skipped {
            self.next_check();
        }
    }

    pub fn start_check(&mut self, item: Item) {
        let (start, rev) = {
            let mut s = self.laser.view();
            if item == Item::Homing {
                // An old alarm must not be taken for the result.
                (s.homed, s.alarm) = (false, None);
            }
            if !s.busy() {
                s.progress = None;
            }
            (s.mpos, s.settings_rev)
        };
        self.tests.check.results.remove(&item);
        let now = Instant::now();
        self.tests.check.run = Some(Run { item, stage: 0, since: now, mark: now, start, held: start, rev });
        match item {
            Item::Connection => self.laser.send(Cmd::Line("$$".into())),
            Item::Homing => self.laser.send(Cmd::Home),
            Item::Directions => {
                let m = &self.settings.machine;
                let k = self.tests.check.axis;
                let d = m.to_machine(p(if k == 0 { 20.0 } else { 0.0 }, if k == 1 { 20.0 } else { 0.0 })) - m.to_machine(p(0.0, 0.0));
                self.laser.send(Cmd::Jog { d: [d.x, d.y, if k == 2 { 3.0 } else { 0.0 }], feed: if k == 2 { 200.0 } else { 1500.0 } });
            }
            Item::Pause => {
                // Slowly to and fro, for as long as it takes to try both buttons.
                let far = p(20.0 * self.inward().x, 0.0);
                self.dark_moves((0..80).map(|i| (if i % 2 == 0 { far } else { p(0.0, 0.0) }, 0)).collect(), 1200.0);
            }
            Item::Fast => {
                let (m, k) = (&self.settings.machine, self.inward());
                let (w, h) = ((m.bed_w * 0.4).min(200.0) * k.x, (m.bed_h * 0.4).min(200.0) * k.y);
                let lap = [p(w, 0.0), p(0.0, h), p(w, h), p(0.0, 0.0), p(w, h), p(w * 0.5, 0.0), p(0.0, h * 0.5), p(0.0, 0.0)];
                self.dark_moves((0..10).flat_map(|_| lap).map(|q| (q, RAPID)).collect(), 6000.0);
            }
            _ => self.tests.check.run = None,
        }
    }

    /// How far the middle of the machine's travel is, in machine directions. Known only after homing.
    fn middle(&self, s: &crate::grbl::Shared) -> Option<[f64; 2]> {
        let travel = [*s.settings.get(&130)?, *s.settings.get(&131)?];
        (s.homed && travel.iter().all(|t| *t > 40.0)).then(|| {
            std::array::from_fn(|i| {
                // Many machines count from 0 down to minus the travel after homing.
                let lo = if s.mpos[i] < -0.5 { -travel[i] } else { 0.0 };
                lo + travel[i] / 2.0 - s.mpos[i]
            })
        })
    }

    /// Towards the middle of the bed, where there is room to move.
    fn inward(&self) -> P {
        let (m, h) = (&self.settings.machine, self.head());
        let to = self.middle(&self.laser.view());
        if let Some(d) = to {
            let d = m.to_machine(p(d[0], d[1])) - m.to_machine(p(0.0, 0.0));
            return p(if d.x < 0.0 { -1.0 } else { 1.0 }, if d.y < 0.0 { -1.0 } else { 1.0 });
        }
        p(if h.x < m.bed_w / 2.0 { 1.0 } else { -1.0 }, if h.y < m.bed_h / 2.0 { 1.0 } else { -1.0 })
    }

    /// Move around relative to where the head is now, with the beam off.
    fn dark_moves(&mut self, to: Vec<(P, u16)>, feed: f64) {
        let mut j = Job::default();
        j.event(Event::Step { name: LABEL.into(), kind: OpKind::Score, dynamic: true, air: false });
        for (q, s) in to {
            j.push(q, feed, s);
        }
        j.finish(&self.settings.machine);
        let (keep, at) = (self.last_burn.take(), self.head());
        self.launch(Arc::new(j), at, 0, LABEL.into());
        self.last_burn = keep;
    }

    /// Follow the running check. Called for every frame.
    pub fn watch_check(&mut self, ctx: &egui::Context) {
        let here = self.tab == Tab::Tests && self.tests.tool == Some(tests_tab::Tool::Machine);
        // Only at the moment of leaving: afterwards the dot belongs to the other panels again.
        if std::mem::replace(&mut self.tests.check.shown, here) && !here {
            self.leave_check();
        }
        if self.tests.check.air.is_some_and(|t| t.elapsed() > Duration::from_secs(20)) {
            self.leave_check();
        }
        let pins: Vec<char> = self.laser.view().pins.chars().collect();
        self.tests.check.seen.extend(pins);
        let Some(mut run) = self.tests.check.run.take() else { return };
        ctx.request_repaint_after(Duration::from_millis(50));
        let s = self.laser.view().clone();
        let apart = |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
        let waited = run.mark.elapsed().as_secs_f64();
        let bad = |t: &str| Some(Outcome::Bad(t.into()));
        let mut step = None;
        let moving = matches!(run.item, Item::Pause | Item::Fast);
        let phase = s.progress.as_ref().filter(|q| q.label == LABEL && moving).map(|q| q.phase.clone());
        if phase == Some(Phase::Stopped) && !(run.item == Item::Pause && run.stage >= 4) {
            self.toast(WARN, "The check was stopped.");
            return;
        }
        let mut result = if !s.connected() {
            bad("The connection to the laser was lost during this check. Check the USB cable and the power supply.")
        } else if let Some(Phase::Failed(e)) = &phase {
            Some(Outcome::Bad(e.clone()))
        } else {
            None
        };
        if result.is_none() {
            result = match (run.item, run.stage) {
                (Item::Connection, _) => {
                    if s.settings_rev != run.rev {
                        let ms = run.since.elapsed().as_millis();
                        self.assess(&s, ms)
                    } else {
                        (waited > 6.0).then(|| Outcome::Bad("The laser did not send its settings. It may still work, but Kerfly cannot check its limits. Try another USB cable or port.".into()))
                    }
                }
                // The home corner has no room for the checks that follow, so the head goes to the middle first.
                (Item::Homing, 1) => (waited > 30.0 || (s.state == State::Idle && apart(s.mpos, run.held) < 0.5)).then_some(Outcome::Good),
                (Item::Homing, _) => match s.alarm {
                    _ if s.homed && s.state == State::Idle => match self.middle(&s) {
                        Some(d) => {
                            self.laser.send(Cmd::Jog { d: [d[0], d[1], 0.0], feed: 3000.0 });
                            run.held = [s.mpos[0] + d[0], s.mpos[1] + d[1], s.mpos[2]];
                            step = Some(1);
                            None
                        }
                        None => Some(Outcome::Good),
                    },
                    Some(n @ (1 | 6..=9)) => bad(crate::grbl::alarm_text(n)),
                    _ => (waited > 90.0).then(|| Outcome::Bad("Homing did not finish. Check that the end switches are plugged in and that nothing blocks the head.".into())),
                },
                (Item::Directions, 0) => {
                    let k = self.tests.check.axis;
                    let want = if k == 2 { 3.0 } else { 20.0 };
                    if (apart(s.mpos, run.start) - want).abs() < 0.2 && s.state == State::Idle {
                        self.tests.check.moved = true;
                        return;
                    }
                    if s.state == State::Alarm {
                        bad(crate::grbl::alarm_text(s.alarm.unwrap_or(0)))
                    } else {
                        (waited > 12.0).then(|| Outcome::Bad("The laser did not carry out the move. Move the head to the middle of the bed and try again; if there are end switches, home it first.".into()))
                    }
                }
                (Item::Pause, 0) => {
                    if apart(s.mpos, run.start) > 2.0 {
                        self.laser.send(Cmd::Pause);
                        step = Some(1);
                    }
                    (waited > 8.0).then(|| Outcome::Bad("The head did not start to move.".into()))
                }
                (Item::Pause, 1) => {
                    if s.state == State::Hold && !s.braking {
                        run.held = s.mpos;
                        step = Some(2);
                    }
                    (waited > 5.0).then(|| Outcome::Bad("The laser did not pause. Do not leave it alone, and keep its power switch within reach.".into()))
                }
                (Item::Pause, 2) => {
                    if waited > 0.7 {
                        self.laser.send(Cmd::Resume);
                        step = Some(3);
                    }
                    (apart(s.mpos, run.held) > 0.05).then(|| Outcome::Bad("The head kept moving during the pause.".into()))
                }
                (Item::Pause, 3) => {
                    if apart(s.mpos, run.held) > 1.5 && s.state == State::Run {
                        self.laser.send(Cmd::Stop);
                        step = Some(4);
                    }
                    (waited > 6.0).then(|| Outcome::Bad("The laser did not continue after the pause.".into()))
                }
                // The next check starts from where the head is, so it has to be back first.
                (Item::Pause, 5) => (waited > 12.0 || (s.state == State::Idle && apart(s.mpos, run.start) < 0.5)).then_some(Outcome::Good),
                (Item::Pause, _) => match (phase == Some(Phase::Stopped), s.state) {
                    (true, State::Idle) if !s.unsure => {
                        self.laser.send(Cmd::Goto { x: run.start[0] - s.wco[0], y: run.start[1] - s.wco[1], feed: 1500.0 });
                        step = Some(5);
                        None
                    }
                    (true, State::Alarm) => bad(if s.laser_mode_off() {
                        "It stopped, but lost its exact position, because laser mode is switched off. Run the first check to switch it on."
                    } else {
                        "It stopped, but lost its exact position. Unlock or home it before you go on."
                    }),
                    _ => (waited > 12.0).then(|| Outcome::Bad("The laser did not stop as it should. Do not leave it alone, and keep its power switch within reach.".into())),
                },
                (Item::Fast, _) => match phase {
                    Some(Phase::Done) => {
                        self.tests.check.fast_done = true;
                        return;
                    }
                    _ => None,
                },
                _ => return,
            };
        }
        match result {
            Some(r) => {
                // A failed movement check must not leave the head running around.
                if matches!(r, Outcome::Bad(_)) && phase.is_some() && s.busy() {
                    self.laser.send(Cmd::Stop);
                }
                self.judge(run.item, r);
            }
            None => {
                if let Some(n) = step {
                    (run.stage, run.mark) = (n, Instant::now());
                }
                self.tests.check.run = Some(run);
            }
        }
    }

    /// Judge what the controller says about itself.
    fn assess(&mut self, s: &crate::grbl::Shared, ms: u128) -> Option<Outcome> {
        let get = |k: u32| s.settings.get(&k).copied();
        let yes = |k: u32| get(k).is_some_and(|v| v != 0.0);
        let mut f = vec![format!("Answers in {ms} ms")];
        if !s.version.is_empty() {
            f.push(s.version.split('[').next().unwrap_or("").trim().to_string());
        }
        if let (Some(w), Some(h)) = (get(130), get(131)) {
            f.push(format!("Work area {w:.0} × {h:.0} mm"));
        }
        if let (Some(x), Some(y)) = (get(110), get(111)) {
            f.push(format!("Top speed {x:.0} and {y:.0} mm/min"));
        }
        if let (Some(x), Some(y)) = (get(120), get(121)) {
            f.push(format!("Acceleration {x:.0} and {y:.0} mm/s²"));
        }
        f.push(format!("Homing {}", if yes(22) { "on" } else { "off" }));
        f.push(format!("Stops at the edge of the work area: {}", if yes(20) { "yes" } else { "no" }));
        self.tests.check.facts = f;
        let bad = |t: String| Some(Outcome::Bad(t));
        if s.laser_mode_off() {
            return bad("Laser mode is switched off. Without it the beam stays on at corners and burns dark spots.".into());
        }
        // Many lasers are locked until they are homed: that is not a fault.
        if let (State::Alarm, Some(n @ 1..)) = (s.state, s.alarm) {
            return bad(crate::grbl::alarm_text(n).into());
        }
        if let Some(c) = s.pins.chars().find(|c| "XYZDHR".contains(*c)) {
            return bad(format!("{} reports that it is pressed right now. If nothing touches it, its cable is loose or it is set up the wrong way round.", pin(c)));
        }
        if ms > 1500 {
            return bad("The laser answers very slowly. Use a short USB cable directly on the computer, without a hub.".into());
        }
        Some(Outcome::Good)
    }

    // ------------------------------------------------------------ side panel

    pub fn check_side(&mut self, ui: &mut Ui) {
        let (connected, state, busy, homing) = {
            let s = self.laser.view();
            (s.connected(), s.state, s.busy(), s.settings.get(&22).is_some_and(|v| *v != 0.0))
        };
        if !connected {
            card(ui, |ui| {
                ui.label("Connect the laser first. Then Kerfly tries out its functions with you, one by one.");
                if ui.add(big_btn(Icon::Dot, "Connect", ACCENT)).clicked() {
                    self.dialog = Dialog::Connect;
                }
            });
        }
        let c = &self.tests.check;
        let good = c.results.values().filter(|r| **r == Outcome::Good).count();
        let bad = c.results.values().filter(|r| matches!(r, Outcome::Bad(_))).count();
        let left = Item::ALL.len() - c.results.len();
        if c.results.is_empty() {
            small(ui, "Move the head roughly to the middle of the bed, take everything off the bed and keep your hands clear. Only the last checks burn something, on scrap.");
        } else if left == 0 {
            let skipped = Item::ALL.len() - good - bad;
            let tail = if skipped > 0 { format!(" {skipped} skipped.") } else { String::new() };
            if bad == 0 {
                note(ui, GOOD, &format!("Everything you checked works.{tail}"));
            } else {
                note(ui, WARN, &format!("{good} fine, {bad} with a problem.{tail} Click a red line to see what helps."));
            }
        } else {
            small(ui, &format!("{good} fine, {bad} with a problem, {left} to go"));
        }
        if state == State::Alarm && !self.check_running() {
            let n = self.laser.view().alarm.unwrap_or(0);
            if n == 1 && self.tests.check.open == Some(Item::Switches) {
                note(ui, GOOD, "A switch reacted! Your laser locks itself whenever one is pressed. Let go, unlock it and try the next one.");
            } else {
                note(ui, if n == 0 { WARN } else { BAD }, crate::grbl::alarm_text(n));
            }
        }
        if !self.check_running() {
            self.wake_buttons(ui);
        }
        for i in Item::ALL {
            self.check_line(ui, i);
            if self.tests.check.open == Some(i) {
                card(ui, |ui| {
                    let ready = connected && !busy && !self.check_running() && state == State::Idle;
                    if let Some(Outcome::Bad(t)) = self.tests.check.results.get(&i).cloned() {
                        note(ui, BAD, &t);
                    }
                    self.check_body(ui, i, ready, homing);
                });
            }
        }
        ui.horizontal(|ui| {
            if !self.tests.check.results.is_empty() {
                if ui.button("Copy report").on_hover_text("As text, to ask for help in a forum").clicked() {
                    ui.ctx().copy_text(self.check_report());
                    self.toast(GOOD, "The report is on your clipboard");
                }
                if ui.add_enabled(!self.check_running(), egui::Button::new("Start over")).clicked() {
                    self.leave_check();
                    self.tests.check = Check { open: Some(Item::Connection), ..Default::default() };
                }
            }
        });
    }

    fn check_line(&mut self, ui: &mut Ui, i: Item) {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
        let open = self.tests.check.open == Some(i);
        let r = self.tests.check.results.get(&i);
        let (color, word) = match r {
            Some(Outcome::Good) => (GOOD, "Fine"),
            Some(Outcome::Bad(_)) => (BAD, "Problem"),
            Some(Outcome::Skipped) => (Color32::from_gray(150), "Skipped"),
            None => (Color32::from_gray(150), ""),
        };
        resp.widget_info(|| egui::WidgetInfo::selected(egui::accesskit::Role::Button, true, open, i.name()));
        let v = ui.visuals();
        let pt = ui.painter();
        if open || resp.hovered() || resp.has_focus() {
            pt.rect_filled(rect, 7.0, v.widgets.inactive.weak_bg_fill);
        }
        let dot = pos2(rect.left() + 16.0, rect.center().y);
        if r.is_some_and(|r| *r != Outcome::Skipped) {
            pt.circle_filled(dot, 6.0, color);
        } else {
            pt.circle_stroke(dot, 5.5, Stroke::new(1.5, color));
        }
        pt.text(pos2(rect.left() + 32.0, rect.center().y), Align2::LEFT_CENTER, i.name(), FontId::proportional(14.5), v.text_color());
        pt.text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, word, FontId::proportional(12.5), color);
        if resp.clicked() && !self.check_running() {
            self.open_check(if open { None } else { Some(i) });
        }
    }

    /// Yes or no. `no` says what to do about it.
    fn ask(&mut self, ui: &mut Ui, i: Item, question: &str, no: &[(&str, &str)]) {
        ui.strong(question);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Yes").clicked() {
                self.judge(i, Outcome::Good);
            }
            for (t, advice) in no {
                if ui.button(*t).clicked() {
                    self.judge(i, Outcome::Bad(advice.to_string()));
                }
            }
        });
    }

    fn skip(&mut self, ui: &mut Ui, i: Item, text: &str) {
        if ui.add_enabled(!self.check_running(), egui::Button::new(text).frame(false)).clicked() {
            self.judge(i, Outcome::Skipped);
        }
    }

    fn go_button(&mut self, ui: &mut Ui, i: Item, ready: bool, text: &str) {
        if self.tests.check.run.as_ref().is_some_and(|r| r.item == i) {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Checking…");
            });
        } else if ui.add_enabled(ready, Btn { icon: None, ..big_btn(Icon::Play, text, ACCENT).size(ui.available_width(), 36.0) }).clicked() {
            self.start_check(i);
        }
    }

    fn check_body(&mut self, ui: &mut Ui, i: Item, ready: bool, homing: bool) {
        match i {
            Item::Connection => {
                let state_ok = {
                    let s = self.laser.view();
                    s.connected() && !s.busy() && s.state == State::Alarm
                };
                small(ui, "Reads the laser's settings and looks for anything unusual. Nothing moves.");
                self.go_button(ui, i, ready || (state_ok && !self.check_running()), "Check now");
                for f in &self.tests.check.facts {
                    small(ui, f);
                }
                if self.laser.view().laser_mode_off() && ui.button("Switch laser mode on (recommended)").clicked() {
                    self.laser.send(Cmd::Line("$32=1\n$$".into()));
                    self.tests.check.results.remove(&i);
                }
            }
            Item::Switches => {
                small(ui, "Press every end switch by hand, and open the lid if there is one. Each should light up here while you press it.");
                let now = self.laser.view().pins.clone();
                let seen = &self.tests.check.seen;
                ui.horizontal_wrapped(|ui| {
                    for c in "XYZDPHRS".chars().filter(|c| "XY".contains(*c) || seen.contains(c)) {
                        let on = now.contains(c);
                        let color = if on { GOOD } else { Color32::from_gray(140) };
                        let t = if on { "pressed" } else if seen.contains(&c) { "worked" } else { "not yet" };
                        ui.label(RichText::new(format!("{}: {t}", pin(c))).color(color).strong());
                    }
                });
                self.ask(ui, i, "Did every switch react?", &[(
                    "No",
                    "Check the plug at the switch and on the board, and that the switch clicks. If a switch is shown as pressed all the time, it is probably set up the wrong way round (setting $5).",
                )]);
                self.skip(ui, i, "My laser has no switches");
            }
            Item::Homing => {
                if homing {
                    small(ui, "The head travels to its home corner until it touches the end switches, then to the middle of the bed. Stay close to the power switch.");
                    self.go_button(ui, i, self.laser.view().connected() && !self.laser.view().busy() && !self.check_running(), "Home the laser");
                    self.skip(ui, i, "Skip");
                } else {
                    small(ui, "Homing is switched off in your laser. That is normal for lasers without end switches: put the head in the front left corner by hand before you switch it on.");
                    self.skip(ui, i, "Next");
                }
            }
            Item::Directions => {
                let k = self.tests.check.axis;
                let (way, swap) = WAYS[k];
                small(ui, &format!("The head should move {} {way}.", if k == 2 { "3 mm" } else { "2 cm" }));
                if !self.tests.check.moved {
                    self.go_button(ui, i, ready, &format!("Move {way}"));
                } else {
                    ui.strong(format!("Did it move {way}?"));
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Yes").clicked() {
                            let last = if self.settings.machine.has_z { 2 } else { 1 };
                            self.tests.check.moved = false;
                            self.tests.check.axis += 1;
                            if k >= last {
                                self.judge(i, Outcome::Good);
                            }
                        }
                        if ui.button("The other way").clicked() {
                            self.tests.check.moved = false;
                            let t = if k == 2 {
                                "Up and down are swapped. The direction of the height motor has to be reversed in the laser's settings ($3).".to_string()
                            } else {
                                format!("Everything would come out mirrored, because {swap} are swapped. Press \"Swap {swap}\", then move it once more.")
                            };
                            self.judge(i, Outcome::Bad(t));
                        }
                        if ui.button("Not at all").clicked() {
                            self.tests.check.moved = false;
                            self.judge(i, Outcome::Bad("The laser reported the move, but nothing happened. Check the motor's cable, the belt, and that the pulley is tight on its shaft.".into()));
                        }
                    });
                }
                if k < 2 && matches!(self.tests.check.results.get(&i), Some(Outcome::Bad(t)) if t.contains("swapped")) && ui.button(format!("Swap {swap}")).clicked() {
                    use Origin::*;
                    let o = &mut self.settings.machine.origin;
                    *o = match (k, *o) {
                        (0, FrontLeft) | (1, BackRight) => FrontRight,
                        (0, FrontRight) | (1, BackLeft) => FrontLeft,
                        (0, BackLeft) | (1, FrontRight) => BackRight,
                        _ => BackLeft,
                    };
                    self.tests.check.results.remove(&i);
                    self.toast(GOOD, "Swapped. Check the direction once more.");
                }
            }
            Item::Pause => {
                small(ui, "The head moves slowly to and fro with the beam off. Kerfly pauses, continues and stops it, and watches whether the laser obeys.");
                self.go_button(ui, i, ready, "Try pause and stop");
            }
            Item::Fast => {
                small(ui, "Shows whether the head loses its place at top speed. Put a piece of tape under the head, switch the dot on and mark the spot with a pen. The moves need up to 20 cm of free space towards the middle.");
                self.dot_switch(ui, ready);
                self.go_button(ui, i, ready, if self.tests.check.fast_done { "Once more" } else { "Move fast" });
                if self.tests.check.fast_done && !self.check_running() {
                    small(ui, "Switch the dot on again.");
                    self.ask(ui, i, "Is the dot exactly on your mark?", &[(
                        "No",
                        "The head skipped steps. Clean the rails, tighten the belts and pulleys, and check that no cable pulls on the head. If that does not help, lower the top speed or acceleration of the laser ($110 to $121).",
                    )]);
                }
            }
            Item::Dot => {
                small(ui, "Goggles on! A dim dot should appear below the head.");
                self.dot_switch(ui, ready);
                row(ui, "Dot strength", "Raise it until you can just see the dot. It must not mark the material.", |ui| {
                    ui.add(DragValue::new(&mut self.settings.machine.pointer_power).range(0.1..=5.0).speed(0.02).max_decimals(1).suffix(" %"))
                });
                small(ui, "After a change, switch the dot off and on.");
                self.ask(ui, i, "Can you see the dot?", &[(
                    "No",
                    "Raise the dot strength a little. If there is still nothing, check the key switch, the laser's own power button and the cable to the laser module. Some lasers stay dark below a few percent.",
                )]);
            }
            Item::Air => {
                small(ui, "Switches the air pump or valve on. It goes off by itself after 20 seconds.");
                let mut on = self.tests.check.air.is_some();
                if ui.add_enabled(ready, egui::Button::selectable(on, "Air on")).clicked() {
                    on = !on;
                    self.laser.send(Cmd::Line(if on { "M8" } else { "M9" }.into()));
                    self.tests.check.air = on.then(Instant::now);
                }
                self.ask(ui, i, "Does the air switch on and off?", &[("No", "Check the pump's plug and its cable to the laser. Many pumps are not controlled by the laser: then switch yours on by hand before you cut.")]);
                self.skip(ui, i, "My laser has no air assist");
            }
            Item::Power => {
                small(ui, "Burns five short bars, from weak to full power. Lay a piece of scrap wood or cardboard under them, click on the bed where they should go, and press Start below.");
                self.ask(ui, i, "Do the bars get darker step by step?", &[
                    ("All the same", "The laser does not change its power. Compare the power scale ($30) with your laser's manual, and check the cable between the board and the laser module."),
                    ("Nothing visible", "Check the focus first: a blurry spot leaves no mark. Then check the key switch, the lens, and the cable to the laser module."),
                    ("Weak at full power", "Clean the lens and check the focus. Old or overheated diodes also lose strength."),
                ]);
                self.skip(ui, i, "Skip");
            }
            Item::Size => self.size_body(ui, i, ready),
        }
    }

    fn dot_switch(&mut self, ui: &mut Ui, ready: bool) {
        let on = self.laser.view().pointer;
        if ui.add_enabled(ready, egui::Button::selectable(on, "Show laser dot")).clicked() {
            self.toggle_pointer(!on);
        }
    }

    fn size_body(&mut self, ui: &mut Ui, i: Item, ready: bool) {
        let want = SizeTest::new(&self.settings.machine).size;
        small(ui, &format!("Burns two lines of exactly {want:.0} mm on scrap. Press Start below, then measure both between their end marks, as precisely as you can."));
        let (mut a, mut b) = self.tests.check.measured.unwrap_or((want, want));
        for (label, v) in [("Left to right", &mut a), ("Front to back", &mut b)] {
            row(ui, label, "", |ui| ui.add(DragValue::new(v).range(want * 0.5..=want * 1.5).speed(0.05).max_decimals(2).suffix(" mm")));
        }
        if (a, b) != (want, want) {
            self.tests.check.measured = Some((a, b));
        }
        let off = (a - want).abs().max((b - want).abs());
        if off <= 0.3 {
            if ui.button("These are my measurements").clicked() {
                self.judge(i, Outcome::Good);
            }
        } else if off > want * 0.2 {
            note(ui, WARN, "That is far off. Measure again. If it is right, the laser is set up for another machine: compare its settings $100 and $101 with the manual.");
        } else {
            note(ui, WARN, &format!("Up to {off:.1} mm off. Kerfly can correct this in the laser itself."));
            let old = {
                let s = self.laser.view();
                [100, 101].map(|k| s.settings.get(&k).copied().filter(|v| *v > 0.0))
            };
            if let [Some(x), Some(y)] = old {
                let new = size_fix((x, y), want, (a, b));
                small(ui, &format!("Steps per mm: {x:.3} becomes {:.3}, {y:.3} becomes {:.3}", new.0, new.1));
                if ui.add_enabled(ready, egui::Button::new("Correct the laser")).on_hover_text("Changes settings $100 and $101, which stay in the laser").clicked() {
                    self.laser.send(Cmd::Line(format!("$100={:.3}\n$101={:.3}\n$$", new.0, new.1)));
                    self.tests.check.measured = None;
                    self.toast(GOOD, "Corrected. Home the laser if it has end switches, then burn the lines once more to make sure.");
                }
            } else {
                small(ui, "Your laser does not tell its steps per mm, so this has to be changed with the maker's software.");
            }
        }
        self.skip(ui, i, "Skip");
    }

    pub fn check_report(&self) -> String {
        let c = &self.tests.check;
        let m = &self.settings.machine;
        let mut t = format!("Kerfly {} machine check\n{}, {:.0} × {:.0} mm\n", env!("CARGO_PKG_VERSION"), m.name, m.bed_w, m.bed_h);
        for f in &c.facts {
            t += &format!("  {f}\n");
        }
        for i in Item::ALL {
            t += &match c.results.get(&i) {
                Some(Outcome::Good) => format!("[ok]      {}\n", i.name()),
                Some(Outcome::Bad(w)) => format!("[problem] {}: {w}\n", i.name()),
                Some(Outcome::Skipped) => format!("[skipped] {}\n", i.name()),
                None => format!("[open]    {}\n", i.name()),
            };
        }
        for (k, v) in &self.laser.view().settings {
            t += &format!("${k}={v}\n");
        }
        t
    }
}

/// New steps per mm, after a line of `want` mm came out as `got`.
fn size_fix(old: (f64, f64), want: f64, got: (f64, f64)) -> (f64, f64) {
    (old.0 * want / got.0, old.1 * want / got.1)
}

impl Check {
    /// The pattern the open check burns.
    pub fn job(&self, m: &Machine) -> Option<Job> {
        match self.open? {
            Item::Power => Some(PowerTest { mark: Mark::for_machine(m) }.job(m)),
            Item::Size => Some(SizeTest::new(m).job(m)),
            _ => None,
        }
    }
    pub fn extent(&self, m: &Machine) -> (f64, f64) {
        match self.open {
            Some(Item::Power) => PowerTest::SIZE,
            Some(Item::Size) => {
                let s = SizeTest::new(m).size + 6.0;
                (s, s)
            }
            _ => (0.0, 0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_line_that_is_too_short_gets_more_steps() {
        let (x, y) = super::size_fix((80.0, 80.0), 100.0, (99.0, 102.0));
        assert!((x - 80.808).abs() < 0.001 && (y - 78.431).abs() < 0.001);
    }
}
