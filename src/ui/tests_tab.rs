//! "Focus & tests": guided helpers that burn a small pattern and turn what you see into settings.
use super::*;
use crate::tools::*;
use egui::{DragValue, Mesh, Pos2, Rect, Slider, StrokeKind};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Focus,
    BedMap,
    Material,
    Align,
    Machine,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Method {
    Steps,
    Ramp,
}

pub struct Photo {
    pic: Arc<Picture>,
    tex: Option<egui::TextureHandle>,
    /// Pixel positions of the four crosses, order of `BedMap::targets`.
    corners: [P; 4],
    held: Option<usize>,
}

pub struct Tests {
    pub tool: Option<Tool>,
    pub check: check::Check,
    machine: Machine,
    pub pass: usize,
    method: Method,
    focus: FocusTest,
    focus_pick: Option<usize>,
    ramp: RampTest,
    ramp_mark: f64,
    pub map: BedMap,
    pub readings: Vec<Reading>,
    cell: Option<(usize, usize)>,
    pub photo: Option<Photo>,
    photo_rx: Option<Receiver<Result<Picture, String>>>,
    mat: MaterialTest,
    mat_pick: Option<(usize, usize)>,
    align: AlignTest,
    align_pick: Vec<usize>,
    pub at: P,
    cache: Option<(String, Arc<Job>)>,
    seeded: Option<(f64, f64, f64)>,
}

impl Tests {
    pub fn new(m: &Machine) -> Tests {
        let mark = Mark::for_machine(m);
        let align = AlignTest::new(m);
        Tests {
            tool: None,
            check: Default::default(),
            machine: m.clone(),
            pass: 0,
            method: Method::Steps,
            focus: FocusTest { step: 1.0, count: 7, mark },
            focus_pick: None,
            ramp: RampTest { length: 150.0, rise: 10.0, mark },
            ramp_mark: 5.0,
            map: BedMap::covering(m, 5),
            readings: vec![Reading::default(); 25],
            cell: None,
            photo: None,
            photo_rx: None,
            mat: MaterialTest::new(OpKind::Engrave, m),
            mat_pick: None,
            align_pick: vec![AlignTest::N / 2; align.speeds.len()],
            align,
            at: p(20.0, 20.0),
            cache: None,
            seeded: None,
        }
    }

    pub fn open(&mut self, t: Tool) {
        self.tool = Some(t);
        self.pass = 0;
        self.photo = None;
        self.cache = None;
    }

    pub fn title(&self) -> &'static str {
        match self.tool {
            Some(Tool::Focus) => "Focus test",
            Some(Tool::BedMap) => "Focus map",
            Some(Tool::Material) => "Material test",
            Some(Tool::Align) => "Alignment test",
            Some(Tool::Machine) => "Machine check",
            None => "Test",
        }
    }

    /// Machine details changed: regenerate the defaults that depend on them.
    fn reseed(&mut self, m: &Machine) {
        if self.machine != *m {
            self.machine = m.clone();
        }
        let key = (m.bed_w, m.bed_h, m.watts);
        if self.seeded != Some(key) {
            self.seeded = Some(key);
            let n = self.map.nx;
            let heights = self.map.heights.clone();
            self.map = BedMap { heights, ..BedMap::covering(m, n) };
            self.focus.mark = self.map.mark;
            self.ramp.mark = self.map.mark;
            self.ramp.length = self.ramp.length.min(m.bed_w - 20.0);
            self.mat = MaterialTest::new(self.mat.kind, m);
            self.align = AlignTest::new(m);
            self.cache = None;
        }
    }

    pub fn current(&mut self, m: &Machine) -> Option<(Arc<Job>, P)> {
        self.reseed(m);
        let tool = self.tool?;
        let key = match tool {
            Tool::Focus => format!("{:?}{:?}{:?}{}", self.method, self.focus, self.ramp, self.pass),
            Tool::BedMap => format!("{:?}{}", self.map, self.pass),
            Tool::Material => format!("{:?}", self.mat),
            Tool::Align => format!("{:?}", self.align),
            Tool::Machine => format!("{:?}", self.check.open),
        } + &format!("{m:?}");
        if self.cache.as_ref().is_none_or(|c| c.0 != key) {
            let j = match tool {
                Tool::Focus if self.method == Method::Ramp => self.ramp.job(m),
                Tool::Focus if m.has_z => self.focus.automatic(m),
                Tool::Focus => self.focus.single(self.pass.min(self.focus.count - 1), m),
                Tool::BedMap if m.has_z && self.map.heights.len() > 1 => self.map.automatic(m),
                Tool::BedMap => self.map.pass(self.pass.min(self.map.heights.len() - 1), m),
                Tool::Material => self.mat.job(m),
                Tool::Align => self.align.job(m),
                Tool::Machine => self.check.job(m)?,
            };
            self.cache = Some((key, Arc::new(j)));
        }
        let j = self.cache.as_ref()?.1.clone();
        Some((j, if tool == Tool::BedMap { p(0.0, 0.0) } else { self.at }))
    }

    /// What the bed view should show: small patterns are magnified, with room around them to click.
    pub fn focus_area(&self) -> Option<BBox> {
        let (w, h) = self.extent();
        (w > 0.0 && self.tool.is_some()).then(|| BBox::new(self.at, self.at + p(w, h)).grow(18.0, 14.0))
    }

    /// Size of the whole pattern, for dragging it around.
    fn extent(&self) -> (f64, f64) {
        match self.tool {
            Some(Tool::Focus) if self.method == Method::Steps => self.focus.size(),
            Some(Tool::Focus) => (self.ramp.length + 3.0, 12.0),
            Some(Tool::Material) => {
                let c = self.mat.cell_at(self.mat.cols, self.mat.rows);
                (c.x, c.y)
            }
            Some(Tool::Align) => (AlignTest::N as f64 * 6.0, self.align.speeds.len() as f64 * 11.0 + 5.0),
            Some(Tool::Machine) => self.check.extent(&self.machine),
            _ => (0.0, 0.0),
        }
    }

    /// Several burns make up one test when the head is moved by hand.
    pub fn finished(&mut self, pass: usize) {
        let last = match self.tool {
            Some(Tool::Focus) if self.method == Method::Steps => self.focus.count,
            Some(Tool::BedMap) => self.map.heights.len(),
            _ => return,
        };
        self.pass = (pass + 1).min(last);
    }

    fn reset_map(&mut self) {
        self.readings = vec![Reading::default(); self.map.nx * self.map.ny];
        self.cell = None;
        self.pass = 0;
        self.photo = None;
    }
}

fn heat(v: f64) -> Color32 {
    // calm blue-green to alarming red, readable for colour-blind users through the lightness change
    let stops = [(0.0, [28, 150, 132]), (0.5, [244, 188, 60]), (1.0, [204, 38, 44])];
    let v = v.clamp(0.0, 1.0);
    let i = if v < 0.5 { 0 } else { 1 };
    let k = (v - stops[i].0) / 0.5;
    let c: [u8; 3] = std::array::from_fn(|n| (stops[i].1[n] as f64 + (stops[i + 1].1[n] as f64 - stops[i].1[n] as f64) * k) as u8);
    Color32::from_rgb(c[0], c[1], c[2])
}

fn signed(h: f64) -> String {
    if h.abs() < 0.005 { "0".into() } else { format!("{h:+.1}").replace(".0", "") }
}

impl App {
    pub fn tests_side(&mut self, ui: &mut Ui) {
        self.tests.reseed(&self.settings.machine);
        let Some(tool) = self.tests.tool else {
            title(ui, "What would you like to check?");
            for (t, name, about) in [
                (Tool::Machine, "Check the machine", "Try out every function: switches, directions, pause and stop, dot, air, power and size."),
                (Tool::Focus, "Find the focus", "Get the sharpest, strongest beam. Do this first, and whenever the material thickness changes."),
                (Tool::BedMap, "Check the whole bed", "Burn small marks everywhere and see on a map where the laser is out of focus, and why."),
                (Tool::Material, "Material test", "Burn a grid of speeds and powers, click the best square, done."),
                (Tool::Align, "Sharpen engravings", "Line up left and right sweeps, so edges stay crisp at high speed."),
            ] {
                card(ui, |ui| {
                    if ui.add(Btn { icon: None, text: name, tip: "", size: vec2(284.0, 36.0), fill: Some(ACCENT), on: false, stacked: false }).clicked() {
                        self.tests.open(t);
                        if t == Tool::Machine && self.tests.check.open.is_none() && self.tests.check.results.is_empty() {
                            self.tests.check.open = Some(check::Item::Connection);
                        }
                        self.fit_view();
                    }
                    small(ui, about);
                });
            }
            return;
        };
        ui.horizontal(|ui| {
            if ui.add(icon_btn(Icon::Left, "Back to all tests")).clicked() {
                self.tests.tool = None;
                self.fit_view();
                self.tests.photo = None;
            }
            title(ui, self.tests.title());
        });
        match tool {
            Tool::Focus => self.focus_side(ui),
            Tool::BedMap => self.map_side(ui),
            Tool::Material => self.material_side(ui),
            Tool::Align => self.align_side(ui),
            Tool::Machine => self.check_side(ui),
        }
    }

    fn mark_card(&mut self, ui: &mut Ui) {
        let mmps = self.settings.mm_per_sec;
        egui::CollapsingHeader::new("Line strength").show(ui, |ui| {
            small(ui, "The lines should be thin and clearly visible, without cutting through.");
            let m = &mut self.tests.map.mark;
            row(ui, "Speed", "", |ui| side::speed(ui, &mut m.speed, mmps));
            row(ui, "Power", "", |ui| ui.add(Slider::new(&mut m.power, 1.0..=100.0).fixed_decimals(0).suffix(" %")));
            self.tests.focus.mark = *m;
            self.tests.ramp.mark = *m;
        });
    }

    fn focus_side(&mut self, ui: &mut Ui) {
        let has_z = self.settings.machine.has_z;
        card(ui, |ui| {
            ui.strong("1. Get close");
            small(ui, "Use the spacer that came with your laser, or turn on the dot and move the head up or down until the dot is as small as possible.");
            let (mut on, ok) = {
                let s = self.laser.view();
                (s.pointer, s.connected() && !s.busy())
            };
            if ui.add_enabled(ok, egui::Button::selectable(on, "Show laser dot")).clicked() {
                on = !on;
                self.toggle_pointer(on);
            }
        });
        card(ui, |ui| {
            ui.strong("2. Burn a test on scrap");
            let mut m = self.tests.method;
            if segmented(ui, &mut m, &[
                (Method::Steps, "Several heights", "One short line per height"),
                (Method::Ramp, "Tilted board", "One long line across a board that is raised on one side. Quickest for lasers focused by hand."),
            ]) {
                self.tests.method = m;
                self.tests.pass = 0;
            }
            let t = &mut self.tests;
            match t.method {
                Method::Steps => {
                    let old = t.focus.clone();
                    row(ui, "Lines", "", |ui| ui.add(DragValue::new(&mut t.focus.count).range(3..=15).speed(0.05)));
                    row(ui, "Height step", "", |ui| ui.add(DragValue::new(&mut t.focus.step).range(0.1..=5.0).speed(0.02).suffix(" mm")));
                    if old != t.focus {
                        t.pass = 0;
                        t.focus_pick = None;
                    }
                    if has_z {
                        small(ui, "Your laser moves its head by itself. Press Start and all lines are burnt in one go.");
                    } else if t.pass < t.focus.count {
                        let h = t.focus.height(t.pass);
                        note(ui, ACCENT, &format!("Line {} of {}: set the head {} and press Start.", t.pass + 1, t.focus.count, if h.abs() < 1e-9 { "to your starting height".to_string() } else { format!("{:.1} mm {} than your starting height", h.abs(), if h > 0.0 { "higher" } else { "lower" }) }));
                        ui.horizontal(|ui| {
                            if t.pass > 0 && ui.button("Repeat previous line").clicked() {
                                t.pass -= 1;
                            }
                            if ui.button("Skip this line").clicked() {
                                t.pass += 1;
                            }
                        });
                    } else {
                        note(ui, GOOD, "All lines are burnt. Pick the thinnest one below.");
                        if ui.button("Start over").clicked() {
                            t.pass = 0;
                        }
                    }
                }
                Method::Ramp => {
                    row(ui, "Line length", "", |ui| ui.add(DragValue::new(&mut t.ramp.length).range(40.0..=self.settings.machine.bed_w - 10.0).suffix(" mm")));
                    row(ui, "Right end up", "Thickness of the block under the right end of the board", |ui| ui.add(DragValue::new(&mut t.ramp.rise).range(2.0..=60.0).speed(0.1).suffix(" mm")));
                    note(ui, ACCENT, &format!("Put a {:.0} mm block under the board exactly at the right end of the line. Make sure the head clears the raised side!", t.ramp.rise));
                }
            }
        });
        card(ui, |ui| {
            ui.strong("3. Which spot is thinnest?");
            let t = &mut self.tests;
            match t.method {
                Method::Steps => {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                        for i in 0..t.focus.count {
                            let s = signed(t.focus.height(i));
                            if ui.selectable_label(t.focus_pick == Some(i), s).clicked() {
                                t.focus_pick = Some(i);
                            }
                        }
                    });
                    if let Some(i) = t.focus_pick {
                        let h = t.focus.height(i);
                        let edge = i == 0 || i + 1 == t.focus.count;
                        let s = if h.abs() < 1e-9 { "Your starting height was already right.".to_string() } else { format!("Set the head {:.1} mm {} than where you started.", h.abs(), if h > 0.0 { "higher" } else { "lower" }) };
                        note(ui, GOOD, &s);
                        if edge {
                            note(ui, WARN, "The best line is at the end of the row, so the true focus may lie beyond it. Move the head there and run the test once more.");
                        }
                        if has_z && h.abs() > 1e-9 && ui.button("Move the head there").clicked() {
                            self.laser.send(Cmd::Jog { d: [0.0, 0.0, h], feed: 300.0 });
                            t.focus_pick = None;
                        }
                    }
                }
                Method::Ramp => {
                    row(ui, "At mark", "", |ui| ui.add(Slider::new(&mut t.ramp_mark, 0.0..=10.0).fixed_decimals(1)));
                    note(ui, GOOD, &format!(
                        "Measure from the laser head straight down to the board at mark {:.1}. That distance is your perfect focus: cut a spacer to exactly that length. (The board is {:.1} mm above its low end there.)",
                        t.ramp_mark,
                        t.ramp.height(t.ramp_mark)
                    ));
                }
            }
        });
        self.mark_card(ui);
    }

    fn map_side(&mut self, ui: &mut Ui) {
        let has_z = self.settings.machine.has_z;
        let ctx = ui.ctx().clone();
        if let Some(rx) = &self.tests.photo_rx {
            match rx.try_recv() {
                Ok(Ok(q)) => {
                    let (w, h) = (q.w as f64, q.h as f64);
                    let c = [p(0.1 * w, 0.9 * h), p(0.9 * w, 0.9 * h), p(0.9 * w, 0.1 * h), p(0.1 * w, 0.1 * h)];
                    self.tests.photo = Some(Photo { pic: Arc::new(q), tex: None, corners: c, held: None });
                    self.tests.photo_rx = None;
                }
                Ok(Err(e)) => {
                    self.tests.photo_rx = None;
                    self.toast(BAD, e);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Opening the photo…");
                    });
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
                Err(_) => self.tests.photo_rx = None,
            }
        }
        if self.tests.photo.is_some() {
            card(ui, |ui| {
                ui.strong("Mark the four crosses");
                ui.add(egui::Label::new("Drag each circle onto the burnt cross in that corner. The magnifier helps you hit the middle.").wrap());
                ui.horizontal(|ui| {
                    if ui.add(Btn { icon: None, ..big_btn(Icon::Dot, "Read the photo", GOOD).size(150.0, 38.0) }).clicked() {
                        let q = self.tests.photo.as_ref().unwrap();
                        match read_photo(&self.tests.map, &q.pic, q.corners) {
                            Ok(r) => {
                                self.tests.readings = r;
                                self.tests.photo = None;
                                self.toast(GOOD, "Photo read. You can still correct single spots by clicking them.");
                            }
                            Err(e) => self.toast(BAD, e),
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        self.tests.photo = None;
                    }
                });
            });
            return;
        }
        card(ui, |ui| {
            ui.strong("1. Burn the marks");
            small(ui, "Cover the bed with one flat sheet: thin plywood, card or painted board. Focus in the middle first.");
            let t = &mut self.tests;
            let (mut n, mut hs) = (t.map.nx, t.map.heights.len());
            segmented(ui, &mut n, &[(3, "3 × 3", "Quick look"), (5, "5 × 5", "Good for most beds"), (7, "7 × 7", "Detailed"), (9, "9 × 9", "Very detailed")]);
            ui.add_space(2.0);
            segmented(ui, &mut hs, &[
                (1, "Find blurry spots", "One pass: shows where it is out of focus"),
                (3, "Measure height", "Three passes at different heights: shows how many millimetres each spot is too high or low"),
            ]);
            let mut gap = t.map.heights.last().copied().unwrap_or(0.0).max(0.0);
            if hs == 3 {
                gap = if gap == 0.0 { 1.5 } else { gap };
                row(ui, "Height step", "Thickness of your spacers", |ui| ui.add(DragValue::new(&mut gap).range(0.3..=5.0).speed(0.02).suffix(" mm")));
            }
            let heights = if hs == 3 { vec![-gap, 0.0, gap] } else { vec![0.0] };
            if n != t.map.nx || heights != t.map.heights {
                t.map.nx = n;
                t.map.ny = n;
                t.map.heights = heights;
                t.reset_map();
            }
            egui::CollapsingHeader::new("Only part of the bed").show(ui, |ui| {
                let (w, h) = (self.settings.machine.bed_w, self.settings.machine.bed_h);
                fn d(v: &mut f64) -> DragValue<'_> {
                    DragValue::new(v).speed(1.0).max_decimals(0).suffix(" mm")
                }
                let (room_x, room_y) = ((w - 12.0 - t.map.w).max(12.0), (h - 12.0 - t.map.h).max(12.0));
                row(ui, "Size", "", |ui| {
                    ui.add(d(&mut t.map.w).range(60.0..=w - 24.0));
                    ui.add(d(&mut t.map.h).range(60.0..=h - 24.0));
                });
                row(ui, "From corner", "", |ui| {
                    ui.add(d(&mut t.map.x).range(12.0..=room_x));
                    ui.add(d(&mut t.map.y).range(12.0..=room_y));
                });
            });
            if hs == 3 && !has_z {
                if t.pass < 3 {
                    let h = t.map.heights[t.pass];
                    let what = if h == 0.0 { "at your normal focus height".to_string() } else { format!("{:.1} mm {} than normal", h.abs(), if h > 0.0 { "higher" } else { "lower" }) };
                    note(ui, ACCENT, &format!("Pass {} of 3: set the head {what}, then press Start. Do not move the sheet between passes.", t.pass + 1));
                    if ui.button("Skip this pass").clicked() {
                        t.pass += 1;
                    }
                } else {
                    note(ui, GOOD, "All passes are done.");
                    if ui.button("Start over").clicked() {
                        t.reset_map();
                    }
                }
            } else {
                small(ui, "Press Start below when the sheet is in place.");
            }
        });
        card(ui, |ui| {
            ui.strong("2. Tell Kerfly what you see");
            if ui.add(big_btn(Icon::Import, "Use a photo", ACCENT).size(284.0, 38.0)).clicked() {
                if let Some(f) = rfd::FileDialog::new().add_filter("Photo", &["jpg", "jpeg", "png", "webp", "tif", "tiff", "bmp"]).pick_file() {
                    let (tx, rx) = channel();
                    self.tests.photo_rx = Some(rx);
                    std::thread::spawn(move || {
                        let r = std::fs::read(&f).map_err(|e| e.to_string()).and_then(|d| crate::import::decode_picture(&d));
                        let _ = tx.send(r);
                    });
                }
            }
            small(ui, "Take it straight from above in even light, at full resolution, with all four corner crosses visible. iPhone photos: choose JPEG, not HEIC.");
            let t = &mut self.tests;
            if t.map.heights.len() == 1 {
                small(ui, "Or judge by eye: click a spot on the map to switch between sharp, soft and blurry. In a sharp mark you can count all the fine lines.");
            } else if let Some((i, j)) = t.cell {
                ui.label(format!("Spot {} from the left, {} from the front. Which mark is sharpest?", i + 1, j + 1));
                let hs = t.map.heights.clone();
                let mut chosen = None;
                ui.horizontal(|ui| {
                    for (k, n) in ["Left", "Middle", "Right"].iter().enumerate() {
                        if ui.selectable_label(t.readings[j * t.map.nx + i].height == Some(hs[k]), format!("{n} ({})", signed(hs[k]))).clicked() {
                            chosen = Some(hs[k]);
                        }
                    }
                });
                if let Some(h) = chosen {
                    t.readings[j * t.map.nx + i].height = Some(h);
                    let next = j * t.map.nx + i + 1;
                    t.cell = (next < t.map.nx * t.map.ny).then_some((next % t.map.nx, next / t.map.nx));
                }
            } else {
                small(ui, "Or judge by eye: click a spot on the map, then pick its sharpest mark.");
            }
        });
        if let Some((head, todo)) = diagnose(&self.tests.map, &self.tests.readings) {
            card(ui, |ui| {
                ui.strong("3. Result");
                let fine = head.contains("even across");
                note(ui, if fine { GOOD } else { WARN }, &head);
                ui.add(egui::Label::new(todo).wrap());
                if ui.button("Clear results").clicked() {
                    self.tests.reset_map();
                }
            });
        }
        self.mark_card(ui);
    }

    fn material_side(&mut self, ui: &mut Ui) {
        let mmps = self.settings.mm_per_sec;
        card(ui, |ui| {
            ui.strong("1. Burn the grid on scrap");
            let mut k = self.tests.mat.kind;
            if segmented(ui, &mut k, &[(OpKind::Engrave, "Engraving", "Filled squares"), (OpKind::Cut, "Cutting", "Outlined squares")]) {
                self.tests.mat = MaterialTest::new(k, &self.settings.machine);
                self.tests.mat_pick = None;
            }
            let t = &mut self.tests.mat;
            row(ui, "Slowest", "", |ui| side::speed(ui, &mut t.speed.0, mmps));
            row(ui, "Fastest", "", |ui| side::speed(ui, &mut t.speed.1, mmps));
            row(ui, "Power from", "", |ui| {
                ui.add(DragValue::new(&mut t.power.0).range(1.0..=100.0).suffix(" %"));
                ui.label("to");
                ui.add(DragValue::new(&mut t.power.1).range(1.0..=100.0).suffix(" %"));
            });
            row(ui, "Squares", "", |ui| {
                ui.add(DragValue::new(&mut t.cols).range(2..=12).speed(0.05));
                ui.label("×");
                ui.add(DragValue::new(&mut t.rows).range(2..=12).speed(0.05));
            });
            if k.is_raster() {
                row(ui, "Line spacing", "", |ui| ui.add(DragValue::new(&mut t.interval).range(0.03..=0.5).speed(0.005).fixed_decimals(3).suffix(" mm")));
            }
            small(ui, "Click an empty place on the bed to move the grid there.");
        });
        card(ui, |ui| {
            ui.strong("2. Click the best square");
            let Some((c, r)) = self.tests.mat_pick else {
                small(ui, if self.tests.mat.kind == OpKind::Cut { "Choose the fastest square that falls out by itself." } else { "Choose the square with the colour you like. When two look the same, take the faster one." });
                return;
            };
            let (sp, pw, kind, iv) = (self.tests.mat.speed_at(r), self.tests.mat.power_at(c), self.tests.mat.kind, self.tests.mat.interval);
            let shown = if mmps { format!("{:.1} mm/s", sp / 60.0) } else { format!("{sp:.0} mm/min") };
            note(ui, GOOD, &format!("{shown} at {pw:.0} % power"));
            ui.horizontal(|ui| {
                let (a, b) = (ui.button("Use it").clicked(), ui.button("Use and save…").clicked());
                if a || b {
                    for st in self.project.steps.iter_mut().filter(|s| s.kind == kind || (kind == OpKind::Engrave && s.kind == OpKind::Photo)) {
                        st.speed = sp;
                        st.power = pw;
                        st.passes = 1;
                        st.interval = iv;
                    }
                    if b {
                        self.dialog = Dialog::SavePreset(String::new());
                    } else {
                        self.toast(GOOD, "Settings applied, and remembered for this material");
                    }
                }
            });
        });
    }

    fn align_side(&mut self, ui: &mut Ui) {
        let mmps = self.settings.mm_per_sec;
        card(ui, |ui| {
            ui.strong("1. Burn the test on scrap");
            small(ui, "At high speed the laser fires a tiny moment late, so left and right sweeps do not quite meet and edges look fuzzy. This test measures that and corrects it.");
            row(ui, "Power", "", |ui| ui.add(Slider::new(&mut self.tests.align.power, 5.0..=100.0).fixed_decimals(0).suffix(" %")));
            row(ui, "Range", "Widen this if no pair lines up", |ui| ui.add(DragValue::new(&mut self.tests.align.range).range(0.06..=2.0).speed(0.01).suffix(" mm")));
        });
        card(ui, |ui| {
            ui.strong("2. Where do the halves line up?");
            small(ui, "In every row, find the bar whose upper and lower half form one straight line, and click it on the bed or choose its number here.");
            let t = &mut self.tests;
            t.align_pick.resize(t.align.speeds.len(), AlignTest::N / 2);
            for r in (0..t.align.speeds.len()).rev() {
                let sp = t.align.speeds[r];
                let n = if mmps { format!("{:.0} mm/s", sp / 60.0) } else { format!("{sp:.0}") };
                row(ui, &n, "Speed of this row", |ui| {
                    egui::ComboBox::from_id_salt(("al", r)).width(90.0).selected_text(format!("{:.0}", t.align.offset(t.align_pick[r]) * 100.0)).show_ui(ui, |ui| {
                        for i in 0..AlignTest::N {
                            ui.selectable_value(&mut t.align_pick[r], i, format!("{:.0}", t.align.offset(i) * 100.0));
                        }
                    })
                });
            }
            if ui.add(Btn { icon: None, ..big_btn(Icon::Save, "Save alignment", GOOD).size(284.0, 38.0) }).clicked() {
                self.settings.machine.scan_offset = t.align.speeds.iter().zip(&t.align_pick).map(|(s, i)| (*s, t.align.offset(*i))).collect();
                self.toast(GOOD, "Saved. All engravings now use this correction.");
            }
            if !self.settings.machine.scan_offset.is_empty() && ui.button("Remove correction").clicked() {
                self.settings.machine.scan_offset.clear();
            }
        });
    }

    // ------------------------------------------------------------ bed view

    pub fn tests_canvas(&mut self, ui: &mut Ui) {
        if self.tests.photo.is_some() {
            return self.photo_view(ui);
        }
        let (map, resp, pt) = self.bed(ui);
        let current = self.tests.current(&self.settings.machine);
        let click = if resp.clicked() { resp.interact_pointer_pos().map(|q| map.from(q)) } else { None };
        let font = |s: f32| FontId::proportional(s);
        let ink = Color32::from_rgb(70, 44, 28);
        let at = self.tests.at;
        let m = self.settings.machine.clone();
        match self.tests.tool {
            None => {
                pt.text(map.rect.center(), Align2::CENTER_CENTER, "Choose a test on the right", font(17.0), Color32::from_gray(120));
            }
            Some(Tool::Material) => {
                let t = &self.tests.mat;
                let mut hit = false;
                for r in 0..t.rows {
                    for c in 0..t.cols {
                        let o = t.cell_at(c, r) + at;
                        let b = BBox::new(o, o + p(t.cell, t.cell));
                        let rc = map.rect_of(&b);
                        let dark = (t.power_at(c) / 100.0 * m.watts / (t.speed_at(r) / 60.0) * 9.0).clamp(0.08, 1.0) as f32;
                        if t.kind.is_raster() {
                            pt.rect_filled(rc, 0.0, ink.gamma_multiply(dark));
                        } else {
                            pt.rect_stroke(rc, 0.0, Stroke::new(1.5, ink), StrokeKind::Middle);
                        }
                        if self.tests.mat_pick == Some((c, r)) {
                            pt.rect_stroke(rc.expand(3.0), 3.0, Stroke::new(3.0, GOOD), StrokeKind::Outside);
                        }
                        if click.is_some_and(|q| b.grow(1.4, 1.4).contains_pt(q)) {
                            hit = true;
                            self.tests.mat_pick = Some((c, r));
                        }
                    }
                }
                let t = &self.tests.mat;
                let z = (2.8 * self.view.zoom).clamp(6.0, 22.0);
                for c in 0..t.cols {
                    pt.text(map.to(t.cell_at(c, 0) + at + p(t.cell / 2.0, -1.5)), Align2::CENTER_TOP, format!("{}", t.power_at(c)), font(z), ink);
                }
                for r in 0..t.rows {
                    pt.text(map.to(t.cell_at(0, r) + at + p(-1.5, t.cell / 2.0)), Align2::RIGHT_CENTER, format!("{}", t.speed_at(r)), font(z), ink);
                }
                if !hit {
                    self.move_pattern(click);
                }
            }
            Some(Tool::Align) => {
                let mut hit = false;
                for r in 0..self.tests.align.speeds.len() {
                    for i in 0..AlignTest::N {
                        let o = self.tests.align.at(i, r) + at;
                        let d = self.tests.align.offset(i);
                        for (y, dx) in [(3.0, 0.0), (0.0, d)] {
                            pt.rect_filled(map.rect_of(&BBox::new(o + p(-0.4 + dx, y), o + p(0.4 + dx, y + 3.0))), 0.0, ink);
                        }
                        let b = BBox::new(o + p(-2.6, -1.0), o + p(2.6, 7.0));
                        if self.tests.align_pick.get(r) == Some(&i) {
                            pt.rect_stroke(map.rect_of(&b), 4.0, Stroke::new(2.0, GOOD), StrokeKind::Middle);
                        }
                        if click.is_some_and(|q| b.contains_pt(q)) {
                            hit = true;
                            self.tests.align_pick[r] = i;
                        }
                    }
                }
                if !hit {
                    self.move_pattern(click);
                }
            }
            Some(Tool::Focus) => {
                if let Some((j, d)) = &current {
                    draw_job(&map, &pt, j, *d, ink);
                }
                if self.tests.method == Method::Steps {
                    // Show all lines faintly so the user sees where the series will go.
                    let (w, h) = self.tests.extent();
                    pt.rect_stroke(map.rect_of(&BBox::new(at, at + p(w, h))), 4.0, Stroke::new(1.0, Color32::from_gray(170)), StrokeKind::Outside);
                }
                self.move_pattern(click);
            }
            Some(Tool::Machine) => {
                if let Some((j, d)) = &current {
                    draw_job(&map, &pt, j, *d, ink);
                    self.move_pattern(click);
                }
            }
            Some(Tool::BedMap) => {
                self.draw_heat(&map, &pt);
                if let Some((j, d)) = &current {
                    draw_job(&map, &pt, j, *d, ink);
                }
                self.map_cells(&map, &pt, click);
            }
        }
        self.head_marker(&map, &pt);
    }

    fn move_pattern(&mut self, click: Option<P>) {
        let (w, h) = self.tests.extent();
        let m = &self.settings.machine;
        let want = click.map(|q| q - p(w / 2.0, h / 2.0)).unwrap_or(self.tests.at);
        self.tests.at = p(want.x.min(m.bed_w - w - 2.0).max(2.0), want.y.min(m.bed_h - h - 2.0).max(2.0));
    }

    fn draw_heat(&self, map: &canvas::Map, pt: &egui::Painter) {
        let t = &self.tests;
        let value = |r: &Reading| match (r.height, r.blur) {
            (Some(h), _) => Some((h.abs() / 1.5).min(1.0)),
            (_, b) => b,
        };
        // Colours blend between neighbouring marks.
        let mut mesh = Mesh::default();
        for j in 0..t.map.ny - 1 {
            for i in 0..t.map.nx - 1 {
                let c = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                let v: Vec<Option<f64>> = c.iter().map(|(i, j)| t.readings.get(j * t.map.nx + i).and_then(value)).collect();
                if v.iter().any(|v| v.is_none()) {
                    continue;
                }
                const N: usize = 6;
                let base = mesh.vertices.len() as u32;
                for y in 0..=N {
                    for x in 0..=N {
                        let (fx, fy) = (x as f64 / N as f64, y as f64 / N as f64);
                        let q = |k: usize| v[k].unwrap_or(0.0);
                        let val = (q(0) * (1.0 - fx) + q(1) * fx) * (1.0 - fy) + (q(3) * (1.0 - fx) + q(2) * fx) * fy;
                        let (a, b) = (t.map.center(i, j), t.map.center(i + 1, j + 1));
                        mesh.colored_vertex(map.to(p(a.x + (b.x - a.x) * fx, a.y + (b.y - a.y) * fy)), heat(val).gamma_multiply(0.42));
                    }
                }
                for y in 0..N as u32 {
                    for x in 0..N as u32 {
                        let k = base + y * (N as u32 + 1) + x;
                        mesh.add_triangle(k, k + 1, k + N as u32 + 1);
                        mesh.add_triangle(k + 1, k + N as u32 + 2, k + N as u32 + 1);
                    }
                }
            }
        }
        pt.add(egui::Shape::mesh(mesh));
    }

    fn map_cells(&mut self, map: &canvas::Map, pt: &egui::Painter, click: Option<P>) {
        let t = &mut self.tests;
        let (nx, multi) = (t.map.nx, t.map.heights.len() > 1);
        let reach = (t.map.w / nx as f64 / 2.0).min(t.map.h / t.map.ny as f64 / 2.0);
        for j in 0..t.map.ny {
            for i in 0..nx {
                let c = t.map.center(i, j);
                let q = map.to(c - p(0.0, 8.0));
                let r = &mut t.readings[j * nx + i];
                if click.is_some_and(|k| k.dist(c) < reach) {
                    if multi {
                        t.cell = Some((i, j));
                    } else {
                        r.blur = match r.blur {
                            None => Some(0.0),
                            Some(b) if b < 0.33 => Some(0.5),
                            Some(b) if b < 0.67 => Some(1.0),
                            _ => None,
                        };
                    }
                }
                let (color, text) = match (r.height, r.blur) {
                    (Some(h), _) => (heat(h.abs() / 1.5), format!("{} mm", signed(h))),
                    (_, Some(b)) => (heat(b), if b < 0.33 { "sharp" } else if b < 0.67 { "soft" } else { "blurry" }.into()),
                    _ => (Color32::from_gray(150), String::new()),
                };
                if text.is_empty() {
                    pt.circle_stroke(q, 5.0, Stroke::new(1.5, color));
                } else {
                    let g = pt.layout_no_wrap(text, FontId::proportional(12.0), Color32::WHITE);
                    let b = Rect::from_center_size(q, g.size() + vec2(12.0, 5.0));
                    pt.rect_filled(b, 8.0, color.lerp_to_gamma(Color32::BLACK, 0.18));
                    pt.galley(b.min + vec2(6.0, 2.5), g, Color32::WHITE);
                }
                if t.cell == Some((i, j)) {
                    let (w, h) = t.map.mark_size();
                    pt.rect_stroke(map.rect_of(&BBox::new(c, c).grow(w / 2.0 + 2.0, h / 2.0 + 2.0)), 4.0, Stroke::new(2.5, ACCENT), StrokeKind::Outside);
                }
            }
        }
    }

    fn photo_view(&mut self, ui: &mut Ui) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let pt = ui.painter_at(rect);
        pt.rect_filled(rect, 0.0, Color32::from_gray(40));
        let limit = ui.ctx().input(|i| i.max_texture_side).min(2048) as f64;
        let ph = self.tests.photo.as_mut().unwrap();
        let (pw, phh) = (ph.pic.w as f64, ph.pic.h as f64);
        if ph.tex.is_none() {
            let k = (pw.max(phh) / limit).max(1.0);
            let img: image::ImageBuffer<image::Luma<u8>, &[u8]> = image::ImageBuffer::from_raw(ph.pic.w as u32, ph.pic.h as u32, &ph.pic.luma[..]).expect("size matches");
            let s = image::imageops::thumbnail(&img, (pw / k) as u32, (phh / k) as u32);
            let size = [s.width() as usize, s.height() as usize];
            ph.tex = Some(ui.ctx().load_texture("photo", egui::ColorImage::from_gray(size, s.as_raw()), egui::TextureOptions::LINEAR));
        }
        let tex = ph.tex.as_ref().unwrap().id();
        let k = ((rect.width() - 40.0) as f64 / pw).min((rect.height() - 40.0) as f64 / phh) as f32;
        let view = Rect::from_center_size(rect.center(), vec2(pw as f32, phh as f32) * k);
        let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        pt.image(tex, view, full, Color32::WHITE);
        let to = |q: P| view.min + vec2(q.x as f32, q.y as f32) * k;
        if resp.drag_started() {
            if let Some(o) = ui.input(|i| i.pointer.press_origin()) {
                ph.held = (0..4).filter(|i| to(ph.corners[*i]).distance(o) < 34.0).min_by(|a, b| to(ph.corners[*a]).distance(o).total_cmp(&to(ph.corners[*b]).distance(o)));
            }
        }
        if let (Some(i), true) = (ph.held, resp.dragged()) {
            // Slow down with Shift for pixel-exact placement.
            let f = if ui.input(|i| i.modifiers.shift) { 0.2 } else { 1.0 };
            let d = resp.drag_delta() * f / k;
            let q = ph.corners[i] + p(d.x as f64, d.y as f64);
            ph.corners[i] = p(q.x.clamp(0.0, pw - 1.0), q.y.clamp(0.0, phh - 1.0));
        }
        if resp.drag_stopped() {
            ph.held = None;
        }
        let pts: Vec<Pos2> = ph.corners.iter().map(|c| to(*c)).collect();
        pt.add(egui::Shape::closed_line(pts.clone(), Stroke::new(1.5, ACCENT)));
        for (i, q) in pts.iter().enumerate() {
            pt.circle(*q, 13.0, Color32::TRANSPARENT, Stroke::new(3.0, if ph.held == Some(i) { GOOD } else { ACCENT }));
            pt.circle_filled(*q, 1.5, ACCENT);
            let label = ["Front left", "Front right", "Back right", "Back left"][i];
            let off = if i < 2 { vec2(0.0, 26.0) } else { vec2(0.0, -26.0) };
            let g = pt.layout_no_wrap(label.into(), FontId::proportional(13.0), Color32::WHITE);
            let b = Rect::from_center_size(*q + off, g.size() + vec2(12.0, 6.0));
            pt.rect_filled(b, 6.0, Color32::from_black_alpha(190));
            pt.galley(b.min + vec2(6.0, 3.0), g, Color32::WHITE);
        }
        if let Some(i) = ph.held {
            // Magnifier in the corner farthest from the finger.
            let c = ph.corners[i];
            let left = pts[i].x > rect.center().x;
            let size = 190.0;
            let r = Rect::from_min_size(pos2(if left { rect.left() + 16.0 } else { rect.right() - 16.0 - size }, rect.top() + 16.0), Vec2::splat(size));
            let h = vec2((size as f64 / 2.0 / (k as f64 * 5.0) / pw) as f32, (size as f64 / 2.0 / (k as f64 * 5.0) / phh) as f32);
            let uv = pos2((c.x / pw) as f32, (c.y / phh) as f32);
            pt.image(tex, r, Rect::from_min_max(uv - h, uv + h), Color32::WHITE);
            pt.rect_stroke(r, 4.0, Stroke::new(3.0, GOOD), StrokeKind::Outside);
            pt.line_segment([r.center_top(), r.center_bottom()], Stroke::new(1.0, GOOD));
            pt.line_segment([r.left_center(), r.right_center()], Stroke::new(1.0, GOOD));
        }
    }

    /// For automated UI tests: jump straight to the photo step.
    pub fn set_map_photo(&mut self, pic: Picture, corners: [P; 4]) {
        self.tests.photo = Some(Photo { pic: Arc::new(pic), tex: None, corners, held: None });
    }
}

fn draw_job(map: &canvas::Map, pt: &egui::Painter, j: &Job, d: P, color: Color32) {
    let mut prev = P::default();
    for m in &j.moves {
        let q = m.p() + d;
        if m.power() > 0.0 {
            pt.line_segment([map.to(prev), map.to(q)], Stroke::new(1.2, color));
        }
        prev = q;
    }
}
