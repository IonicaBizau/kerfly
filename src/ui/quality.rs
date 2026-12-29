//! "Better results": says how a cut or an engraving turned out, and gets better settings for that material. It opens by
//! itself in a small way after a job, or at any time from the material.
use super::*;
use crate::materials::MATERIALS;
use crate::quality::{Test, Try, Verdict, answers, changes, improve, take};

/// What was burnt, kept until somebody says how it looks.
#[derive(Clone, Debug, PartialEq)]
pub struct Burnt {
    pub material: String,
    pub steps: Vec<Step>,
    /// Speed and power in %, as changed by hand during the burn
    pub over: [u16; 2],
    /// The practice laser burns nothing, so there is nothing to learn from it.
    pub trial: bool,
}

impl Burnt {
    /// The settings that really burnt.
    fn real(&self, m: &Machine) -> Vec<Step> {
        let k = self.over.map(|v| if v == 0 { 1.0 } else { v as f64 / 100.0 });
        let top = m.max_feed[0].max(m.max_feed[1]);
        self.steps.iter().map(|s| Step { speed: (s.speed.min(top) * k[0]).round(), power: (s.power * k[1]).min(100.0).round(), ..s.clone() }).collect()
    }
}

pub struct Review {
    pub material: String,
    pub steps: Vec<Step>,
    pub at: usize,
    pub answer: Option<Verdict>,
    /// The size a part should have, and the size it has
    pub size: (f64, f64),
    pub from_job: bool,
    trial: bool,
    /// What was done with each step
    done: Vec<Option<String>>,
}

impl Review {
    fn new(material: String, steps: Vec<Step>, from_job: bool, trial: bool) -> Review {
        let done = vec![None; steps.len()];
        Review { material, steps, at: 0, answer: None, size: (50.0, 50.0), from_job, trial, done }
    }
}

fn dangerous(material: &str) -> bool {
    MATERIALS.iter().any(|q| q.danger && q.name == material)
}

/// "Cut out: 300 mm/min, 100 %, 2 passes"
fn describe(s: &Step, mmps: bool) -> String {
    let speed = if mmps { format!("{:.1} mm/s", s.speed / 60.0) } else { format!("{:.0} mm/min", s.speed) };
    let mut t = format!("{speed}, {:.0} %", s.power);
    if s.passes > 1 {
        t += &format!(", {} passes", s.passes);
    }
    if s.kind.is_raster() {
        t += &format!(", lines {} mm apart", (s.interval * 1000.0).round() / 1000.0);
    }
    if s.air {
        t += ", air";
    }
    t
}

impl App {
    /// Remember what is about to burn.
    pub(super) fn note_burn(&mut self, label: &str, from: usize) {
        self.ask = None;
        if from > 0 || passing(label) {
            return; // the rest of the same burn, or no burn at all
        }
        self.burnt = (label == "Design").then(|| {
            let (now, _) = self.sheets();
            let used = |s: &&Step| s.enabled && self.project.objects.iter().any(|o| o.step == s.id && o.sheet == now);
            let mut steps: Vec<Step> = self.project.steps.iter().filter(used).cloned().collect();
            steps.sort_by_key(|s| s.kind.order());
            let trial = self.practising();
            Burnt { material: self.project.material.clone(), steps, over: [100, 100], trial }
        });
    }

    /// The job is done: put the question on the screen.
    pub(super) fn ask_quality(&mut self) {
        self.ask = self.burnt.take().filter(|b| self.settings.ask_quality && !b.steps.is_empty() && !dangerous(&b.material));
    }

    /// The question after a job. It covers nothing important and needs no answer.
    pub(super) fn quality_question(&mut self, ctx: &egui::Context) {
        let Some(b) = self.ask.clone() else { return };
        if self.dialog != Dialog::None {
            return;
        }
        let mut close = false;
        let frame = Frame::new().fill(ctx.global_style().visuals.window_fill).stroke(Stroke::new(1.5, ACCENT)).corner_radius(12).inner_margin(Margin::same(14));
        egui::Area::new(egui::Id::unique("quality question")).anchor(Align2::CENTER_BOTTOM, vec2(-128.0, -84.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_width(400.0);
                title(ui, "How did it turn out?");
                small(ui, "Take a look once the laser has stopped. Your answer improves the settings for the next time.");
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.add(Btn { icon: None, ..big_btn(Icon::Dot, "Perfect", GOOD).size(100.0, 36.0) }).clicked() {
                        self.all_great(&b);
                        close = true;
                    }
                    if ui.add(Btn { icon: None, ..big_btn(Icon::Dot, "Could be better…", ACCENT).size(150.0, 36.0) }).clicked() {
                        let steps = b.real(&self.settings.machine);
                        self.review = Some(Review::new(b.material.clone(), steps, true, b.trial));
                        self.dialog = Dialog::Quality;
                        close = true;
                    }
                    if ui.button("Skip").clicked() {
                        close = true;
                    }
                });
            });
        });
        if close {
            self.ask = None;
        }
    }

    fn all_great(&mut self, b: &Burnt) {
        if b.trial {
            return self.toast(GOOD, "Good! The practice laser burns nothing, so nothing was saved.");
        }
        if b.material.is_empty() {
            return self.toast(GOOD, "Good! Choose a material under Job, and Kerfly can keep these settings for it.");
        }
        for s in b.real(&self.settings.machine) {
            self.keep_try(&b.material, &s, Verdict::Great);
            self.adopt_step(&b.material, &s);
        }
        self.toast(GOOD, format!("Kept as good settings for {}", b.material));
    }

    /// "Better results" for a material, without a job.
    pub fn open_quality(&mut self, material: String) {
        let material = if dangerous(&material) { String::new() } else { material };
        let steps = self.steps_for(&material);
        let mut r = Review::new(material, steps, false, false);
        // Begin with what the design uses.
        r.at = r.steps.iter().position(|s| self.project.objects.iter().any(|o| self.project.step(o.step).is_some_and(|q| q.kind == s.kind))).unwrap_or(0);
        self.review = Some(r);
        self.ask = None;
        self.dialog = Dialog::Quality;
    }

    /// One step of each kind, with the values used for a material now.
    fn steps_for(&self, material: &str) -> Vec<Step> {
        let known = if material == self.project.material { self.project.steps.clone() } else { self.settings.recall(material).cloned().unwrap_or_else(|| self.suggested(material)) };
        let mut kinds = OpKind::ALL.to_vec();
        kinds.sort_by_key(|k| std::cmp::Reverse(k.order()));
        kinds.into_iter().map(|k| known.iter().find(|s| s.kind == k).cloned().unwrap_or_else(|| Step::new(0, k))).collect()
    }

    fn keep_try(&mut self, material: &str, step: &Step, verdict: Verdict) {
        let watts = self.settings.machine.watts;
        self.settings.tries.insert(0, Try { material: material.into(), watts, step: step.clone(), verdict });
        self.settings.tries.truncate(400);
    }

    /// Use these values for the material from now on, and in the design if it is made of it.
    fn adopt_step(&mut self, material: &str, s: &Step) {
        if self.project.material == material {
            let q = &mut self.project.steps;
            let i = q.iter().position(|o| o.id == s.id && o.kind == s.kind).or_else(|| q.iter().position(|o| o.kind == s.kind));
            if let Some(i) = i {
                take(&mut q[i], s);
            }
        }
        if material.is_empty() {
            return;
        }
        let mut all = self.settings.recall(material).cloned().unwrap_or_else(|| self.suggested(material));
        match all.iter_mut().find(|o| o.kind == s.kind) {
            Some(o) => take(o, s),
            None => all.push(s.clone()),
        }
        // Only look after this material: the design may be made of another one.
        let last = self.settings.material.clone();
        self.settings.learn(material, &all, None);
        self.settings.material = last;
    }

    fn material_names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.settings.presets.iter().map(|q| q.name.clone()).collect();
        for q in MATERIALS.iter().filter(|q| !q.danger) {
            if !v.iter().any(|n| n == q.name) {
                v.push(q.name.into());
            }
        }
        v
    }

    pub(super) fn quality_dialog(&mut self, ui: &mut Ui) {
        let Some(mut r) = self.review.take() else {
            self.dialog = Dialog::None;
            return;
        };
        title(ui, if r.from_job { "How did it turn out?" } else { "Better results" });
        small(ui, "Say what you see on a finished piece. Kerfly changes the settings for this material step by step until it is right.");
        ui.add_space(4.0);
        let tall = (ui.ctx().content_rect().height() - 210.0).clamp(120.0, 520.0);
        egui::ScrollArea::vertical().max_height(tall).show(ui, |ui| self.quality_body(ui, &mut r));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("Close").clicked() {
                self.dialog = Dialog::None;
            }
            ui.checkbox(&mut self.settings.ask_quality, "Ask after each job");
        });
        if self.dialog == Dialog::Quality {
            self.review = Some(r);
        }
    }

    fn quality_body(&mut self, ui: &mut Ui, r: &mut Review) {
        let mmps = self.settings.mm_per_sec;
        let watts = self.settings.machine.watts;
        let mut other = None;
        row(ui, "Material", "", |ui| {
            let cur = if r.material.is_empty() { "Choose the material" } else { &r.material };
            egui::ComboBox::from_id_salt("quality material").selected_text(cur).width(280.0).height(320.0).show_ui(ui, |ui| {
                for n in self.material_names() {
                    if ui.selectable_label(r.material == n, &n).clicked() {
                        other = Some(n);
                    }
                }
            })
        });
        if let Some(n) = other.filter(|n| *n != r.material) {
            if r.from_job {
                // The burn stays the same; only its material was wrong or missing.
                if self.project.material.is_empty() {
                    self.project.material = n.clone();
                }
            } else {
                r.steps = self.steps_for(&n);
            }
            r.done = vec![None; r.steps.len()];
            r.answer = None;
            r.material = n;
        }
        if r.trial {
            note(ui, WARN, "This was the practice laser, which burns nothing. You can look around here, but nothing is saved.");
        }
        if r.material.is_empty() || r.steps.is_empty() {
            return small(ui, "Settings are kept for each material, so choose it first.");
        }
        r.at = r.at.min(r.steps.len() - 1);
        if r.steps.len() > 1 {
            let old = r.at;
            let names: Vec<(usize, String)> = r.steps.iter().enumerate().map(|(i, s)| (i, if r.from_job { s.name.clone() } else { s.kind.label().into() })).collect();
            let items: Vec<(usize, &str, &str)> = names.iter().map(|(i, n)| (*i, n.as_str(), "")).collect();
            segmented(ui, &mut r.at, &items);
            if r.at != old {
                r.answer = None;
            }
        }
        let i = r.at;
        let kind = r.steps[i].kind;
        ui.add_space(4.0);
        if r.from_job {
            ui.label(format!("Burnt with {}", describe(&r.steps[i], mmps)));
        } else {
            small(ui, "Burnt with these settings (change them if yours were different):");
            let s = &mut r.steps[i];
            let before = s.clone();
            row(ui, "Speed", "", |ui| side::speed(ui, &mut s.speed, mmps));
            row(ui, "Power", "", |ui| ui.add(egui::DragValue::new(&mut s.power).range(1.0..=100.0).speed(0.5).max_decimals(0).suffix(" %")));
            row(ui, "Passes", "", |ui| ui.add(egui::DragValue::new(&mut s.passes).range(1..=50).speed(0.05)));
            if kind.is_raster() {
                row(ui, "Line spacing", "", |ui| ui.add(egui::DragValue::new(&mut s.interval).range(0.03..=1.0).speed(0.005).fixed_decimals(3).suffix(" mm")));
            }
            if *s != before {
                r.done[i] = None;
            }
        }
        ui.add_space(6.0);
        if let Some(t) = &r.done[i] {
            note(ui, GOOD, t);
            if !r.from_job && ui.button("I burnt it again").clicked() {
                r.done[i] = None;
                r.answer = None;
            }
        } else {
            ui.strong(match kind {
                OpKind::Cut => "How is the cut?",
                OpKind::Score => "How are the lines?",
                _ => "How is the engraving?",
            });
            ui.horizontal_wrapped(|ui| {
                for (v, label) in answers(kind) {
                    if ui.add(egui::Button::selectable(r.answer == Some(*v), *label).frame_when_inactive(true).min_size(vec2(0.0, 30.0))).clicked() {
                        r.answer = Some(*v);
                    }
                }
            });
            if let Some(v) = r.answer {
                self.quality_advice(ui, r, v);
            }
        }
        self.quality_history(ui, &r.material, kind, watts, mmps);
    }

    fn quality_advice(&mut self, ui: &mut Ui, r: &mut Review, v: Verdict) {
        let i = r.at;
        let now = r.steps[i].clone();
        if v == Verdict::WrongSize {
            ui.add_space(4.0);
            let mm = |v| egui::DragValue::new(v).range(1.0..=2000.0).speed(0.05).max_decimals(2).suffix(" mm");
            row(ui, "Should be", "An outer edge of a part, as drawn", |ui| ui.add(mm(&mut r.size.0)));
            row(ui, "Measured", "The same edge, measured on the piece", |ui| ui.add(mm(&mut r.size.1)));
        }
        let real = (r.size.0 != r.size.1).then_some(r.size);
        let watts = self.settings.machine.watts;
        let advice = {
            let tries: Vec<&Try> = self.settings.tries.iter().filter(|t| t.material == r.material && t.watts == watts && t.step.kind == now.kind).collect();
            improve(&now, v, &tries, real, &self.settings.machine)
        };
        ui.add_space(6.0);
        card(ui, |ui| {
            let diff = changes(&now, &advice.step);
            for t in &diff {
                ui.strong(t);
            }
            for t in &advice.say {
                small(ui, t);
            }
            if let Some(t) = advice.test {
                let (tool, text) = match t {
                    Test::Focus => (tests_tab::Tool::Focus, "Open the focus test"),
                    Test::Sweeps => (tests_tab::Tool::Align, "Open Sharpen engravings"),
                };
                if ui.button(text).clicked() {
                    if !r.trial {
                        self.keep_try(&r.material, &now, v);
                    }
                    self.dialog = Dialog::None;
                    self.tab = Tab::Tests;
                    self.tests.open(tool);
                    self.fit_view();
                    return;
                }
            }
            let great = v == Verdict::Great;
            if (great || !diff.is_empty()) && !r.trial && ui.add(Btn { icon: None, ..big_btn(Icon::Dot, if great { "Keep these settings" } else { "Use the new settings" }, GOOD).size(190.0, 36.0) }).clicked() {
                self.keep_try(&r.material, &now, v);
                self.adopt_step(&r.material, &advice.step);
                r.done[i] = Some(if great {
                    format!("Kept as good settings for {}.", r.material)
                } else {
                    format!("Saved for {}. Burn a small piece of scrap with them, then tell me again.", r.material)
                });
                if !r.from_job {
                    r.steps[i] = advice.step.clone();
                }
                r.answer = None;
            }
        });
    }

    fn quality_history(&mut self, ui: &mut Ui, material: &str, kind: OpKind, watts: f64, mmps: bool) {
        let list: Vec<usize> = self.settings.tries.iter().enumerate().filter(|(_, t)| t.material == material && t.watts == watts && t.step.kind == kind).map(|q| q.0).collect();
        if list.is_empty() {
            return;
        }
        ui.add_space(8.0);
        ui.strong("What you tried");
        let (mut again, mut forget) = (None, None);
        for i in list.into_iter().take(20) {
            let t = &self.settings.tries[i];
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width() - 110.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let color = if t.verdict == Verdict::Great { GOOD } else { ui.visuals().text_color() };
                    ui.colored_label(color, t.verdict.label(kind));
                    small(ui, &describe(&t.step, mmps));
                });
                if ui.small_button("Use again").clicked() {
                    again = Some(t.step.clone());
                }
                if ui.small_button("×").on_hover_text("Forget this one").clicked() {
                    forget = Some(i);
                }
            });
        }
        if let Some(i) = forget {
            self.settings.tries.remove(i);
        }
        if let Some(s) = again {
            self.adopt_step(material, &s);
            self.toast(GOOD, format!("{} now uses these settings", material));
        }
    }
}
