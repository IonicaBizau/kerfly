//! Right-hand panel: selected object, material, steps, and moving the head.
use super::*;
use crate::materials::MATERIALS;
use egui::{ComboBox, DragValue, Slider, TextEdit};

pub fn speed(ui: &mut Ui, v: &mut f64, per_sec: bool) -> egui::Response {
    let k = if per_sec { 60.0 } else { 1.0 };
    let w = DragValue::from_get_set(|n| {
        if let Some(n) = n {
            *v = (n * k).clamp(10.0, 60000.0);
        }
        *v / k
    });
    ui.add(w.speed(if per_sec { 0.5 } else { 20.0 }).max_decimals(if per_sec { 1 } else { 0 }).suffix(if per_sec { " mm/s" } else { " mm/min" }))
}

impl App {
    pub fn job_side(&mut self, ui: &mut Ui) {
        if !self.selection.is_empty() {
            self.selection_card(ui);
        }
        self.art_card(ui);
        self.layers_card(ui);
        self.pieces_card(ui);
        self.material_card(ui);
        let used: Vec<usize> = {
            let mut v: Vec<usize> = (0..self.project.steps.len())
                .filter(|i| self.project.objects.iter().any(|o| o.step == self.project.steps[*i].id))
                .collect();
            v.sort_by_key(|i| self.project.steps[*i].kind.order());
            v
        };
        for i in used {
            self.step_card(ui, i);
        }
        if !self.project.objects.is_empty() || self.project.art.is_some() {
            self.helpers_card(ui);
        }
        if self.project.objects.is_empty() && self.project.art.is_none() {
            card(ui, |ui| {
                title(ui, "How it works");
                for (n, t) in ["Add a picture, drawing or text.", "Choose your material above.", "Press Show outline to line things up, then Start."].iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}", n + 1)).strong().color(ACCENT));
                        ui.add(egui::Label::new(*t).wrap());
                    });
                }
            });
            let recent: Vec<std::path::PathBuf> = self.settings.recent.iter().filter(|f| f.exists()).take(6).cloned().collect();
            if !recent.is_empty() {
                card(ui, |ui| {
                    title(ui, "Recent files");
                    for f in recent {
                        let n = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        if ui.add(egui::Button::new(n).truncate()).on_hover_text(f.display().to_string()).clicked() {
                            let ctx = ui.ctx().clone();
                            self.open_path(&f, None, &ctx);
                        }
                    }
                });
            }
        }
    }

    fn selection_card(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            let sel = self.selection.clone();
            let one = (sel.len() == 1).then(|| sel[0]);
            let groups: std::collections::HashSet<u64> = self.project.objects.iter().filter(|o| sel.contains(&o.id)).map(|o| o.group).collect();
            let heading = match self.project.objects.iter().find(|o| sel.contains(&o.id)) {
                Some(o) if one.is_some() => o.name.clone(),
                Some(o) if groups.len() == 1 && o.group != 0 => o.name.split(" (").next().unwrap_or("Piece").to_string(),
                _ if groups.len() > 1 && !groups.contains(&0) => format!("{} pieces", groups.len()),
                _ => format!("{} objects", sel.len()),
            };
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(RichText::new(heading).strong().size(15.5)).truncate());
            });
            if self.selected().iter().any(|o| o.locked) {
                ui.horizontal(|ui| {
                    ui.label("Locked in its place");
                    if ui.button("Unlock").clicked() {
                        self.set_locked(&sel, false);
                    }
                });
            }

            // What should happen with it
            let pics = self.project.objects.iter().filter(|o| sel.contains(&o.id)).any(|o| o.is_picture());
            let kinds: Vec<(u64, String, OpKind)> = self
                .project
                .objects
                .iter()
                .filter(|o| sel.contains(&o.id))
                .map(|o| (o.id, o.name.clone(), self.project.step(o.step).map_or(OpKind::Engrave, |s| s.kind)))
                .collect();
            let mixed = kinds.windows(2).any(|w| w[0].2 != w[1].2);
            // One line per kind of thing, so an imported drawing can be checked and corrected at a glance.
            let mut rows: Vec<(String, OpKind, Vec<u64>)> = vec![];
            for (id, n, k) in &kinds {
                let n = pieces::role(n);
                match rows.iter_mut().find(|r| r.0 == n && r.1 == *k) {
                    Some(r) => r.2.push(*id),
                    None => rows.push((n.to_string(), *k, vec![*id])),
                }
            }
            if mixed && rows.len() <= 12 {
                for (n, kind, ids) in rows {
                    let pic = ids.iter().filter_map(|id| self.project.get(*id)).any(|o| o.is_picture());
                    let mut k = kind;
                    ui.horizontal(|ui| {
                        let w = ui.available_width() - 130.0;
                        ui.allocate_ui_with_layout(vec2(w, 26.0), Layout::left_to_right(Align::Center), |ui| {
                            ui.set_min_width(w);
                            ui.add(egui::Label::new(&n).truncate()).on_hover_text(&n);
                        });
                        let c = ComboBox::from_id_salt(("kind", ids[0])).selected_text(k.label()).width(112.0).show_ui(ui, |ui| {
                            let all: &[OpKind] = if pic { &[OpKind::Photo, OpKind::Engrave] } else { &[OpKind::Engrave, OpKind::Score, OpKind::Cut] };
                            for q in all {
                                ui.selectable_value(&mut k, *q, q.label()).on_hover_text(q.hint());
                            }
                        });
                        name(c.response, &format!("What to do with {n}"));
                    });
                    if k != kind {
                        let step = self.project.step_for(k);
                        self.project.objects.iter_mut().filter(|o| ids.contains(&o.id)).for_each(|o| o.step = step);
                    }
                }
            } else {
                let mut k = kinds.first().map(|q| q.2).filter(|_| !mixed);
                let all: Vec<(Option<OpKind>, &str, &str)> = if pics {
                    [OpKind::Photo, OpKind::Engrave].iter().map(|k| (Some(*k), k.label(), k.hint())).collect()
                } else {
                    [OpKind::Engrave, OpKind::Score, OpKind::Cut].iter().map(|k| (Some(*k), k.label(), k.hint())).collect()
                };
                if let (true, Some(k)) = (segmented(ui, &mut k, &all), k) {
                    let id = self.project.step_for(k);
                    for o in self.project.objects.iter_mut().filter(|o| sel.contains(&o.id)) {
                        o.step = id;
                    }
                }
                small(ui, k.map_or("These objects burn in different ways", |k| k.hint()));
            }

            if self.has_pieces() {
                let tip = "Takes the drawing apart, so each piece can be moved on the bed together with its holes and engraving";
                if ui.add(Btn { fill: None, tip, ..big_btn(Icon::Split, "Rearrange pieces", ACCENT).size(ui.available_width(), 36.0) }).clicked() {
                    self.split_pieces();
                    return;
                }
            }
            let b = self.selection_box();
            if !b.is_empty() {
                let (zero, measure) = (self.zero(), self.settings.measure);
                let at = point_of(&b, measure);
                let (mut w, mut h, mut x, mut y) = (b.w(), b.h(), at.x - zero.x, at.y - zero.y);
                let stretch = self.settings.keep_ratio == ui.input(|i| i.modifiers.shift);
                fn dv(v: &mut f64) -> DragValue<'_> {
                    DragValue::new(v).speed(0.2).max_decimals(2)
                }
                egui::Grid::new("dims").num_columns(4).spacing([8.0, 6.0]).show(ui, |ui| {
                    ui.label("Width").on_hover_text("Millimetres");
                    if ui.add(dv(&mut w).range(0.1..=5000.0)).changed() && b.w() > 1e-6 {
                        let k = w / b.w();
                        self.transform_selected(Affine::scale(k, if stretch { 1.0 } else { k }).around(at));
                    }
                    ui.label("Height");
                    if ui.add(dv(&mut h).range(0.1..=5000.0)).changed() && b.h() > 1e-6 {
                        let k = h / b.h();
                        self.transform_selected(Affine::scale(if stretch { 1.0 } else { k }, k).around(at));
                    }
                    ui.end_row();
                    ui.label(["Left", "Centre X", "Right"][measure.0.min(2) as usize]).on_hover_text("Millimetres to the right of the origin, usually the left edge of the bed");
                    if ui.add(dv(&mut x)).changed() {
                        self.transform_selected(Affine::translate(x + zero.x - at.x, 0.0));
                    }
                    ui.label(["Front", "Centre Y", "Back"][measure.1.min(2) as usize]).on_hover_text("Millimetres behind the origin, usually the front edge of the bed");
                    if ui.add(dv(&mut y)).changed() {
                        self.transform_selected(Affine::translate(0.0, y + zero.y - at.y));
                    }
                    ui.end_row();
                });
                ui.horizontal(|ui| {
                    let tip = "Click the corner, edge or centre of the drawing whose place is shown above. It stays where it is when you type another size.";
                    if let Some(a) = anchor_picker(ui, Some(measure), "Measured point", tip) {
                        self.settings.measure = a;
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        small(ui, "Point that is measured");
                        ui.checkbox(&mut self.settings.keep_ratio, "Keep aspect ratio")
                            .on_hover_text("Width and height change together, here and when dragging the handles. Hold Shift to do the opposite for a moment.");
                    });
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let c = b.center();
                    if ui.add(icon_btn(Icon::RotL, "Rotate 90°")).clicked() {
                        self.transform_selected(Affine { a: 0.0, b: 1.0, c: -1.0, d: 0.0, e: 0.0, f: 0.0 }.around(c));
                    }
                    if ui.add(icon_btn(Icon::FlipH, "Mirror left and right")).clicked() {
                        self.transform_selected(Affine::scale(-1.0, 1.0).around(c));
                    }
                    if ui.add(icon_btn(Icon::FlipV, "Mirror top and bottom")).clicked() {
                        self.transform_selected(Affine::scale(1.0, -1.0).around(c));
                    }
                    if ui.add(icon_btn(Icon::Center, "Centre on the bed")).clicked() {
                        let m = &self.settings.machine;
                        self.transform_selected(Affine::translate(m.bed_w / 2.0 - c.x, m.bed_h / 2.0 - c.y));
                    }
                    if ui.add(icon_btn(Icon::Copy, "Duplicate")).clicked() {
                        self.duplicate();
                    }
                    let parts = one.and_then(|id| self.project.get(id)).and_then(|o| o.shape.subs()).map_or(0, |s| s.len());
                    if parts > 1 && ui.add(icon_btn(Icon::Split, "Break apart into separate pieces")).clicked() {
                        self.break_apart(sel[0]);
                    }
                    if sel.len() > 1 && !pics && ui.add(icon_btn(Icon::Merge, "Join into one object")).clicked() {
                        self.join_selected();
                    }
                    if self.selected().iter().any(|o| !o.locked) && ui.add(icon_btn(Icon::Unlock, "Lock in its place (L)")).clicked() {
                        self.set_locked(&sel, true);
                    }
                    if ui.add(icon_btn(Icon::Trash, "Delete")).clicked() {
                        self.delete_selected();
                    }
                });
            }
            // A piece with a single text on it can be reworded without looking for the text first.
            let mut texts = self.project.objects.iter().filter(|o| sel.contains(&o.id) && matches!(o.shape, Shape::Text(..))).map(|o| o.id);
            let text = texts.next().filter(|_| texts.next().is_none());
            if let Some(id) = text.or(one) {
                self.text_controls(ui, id);
                self.picture_controls(ui, id);
            }
            self.arrange_controls(ui);
            egui::CollapsingHeader::new("Copies in a grid").show(ui, |ui| {
                ui.horizontal(|ui| {
                    name(ui.add(DragValue::new(&mut self.grid.0).range(1..=50).speed(0.05)), "Columns");
                    ui.label("×");
                    name(ui.add(DragValue::new(&mut self.grid.1).range(1..=50).speed(0.05)), "Rows");
                    name(ui.add(DragValue::new(&mut self.grid.2).range(0.0..=100.0).speed(0.1).max_decimals(1).prefix("gap ").suffix(" mm")), "Gap");
                    if ui.add_enabled(self.grid.0 * self.grid.1 > 1, egui::Button::new("Make")).clicked() {
                        self.make_grid();
                    }
                });
            });
        });
    }

    /// Fill a grid with copies, to the right and towards the back.
    pub fn make_grid(&mut self) {
        let (cols, rows, gap) = self.grid;
        let (src, b) = (self.selected(), self.selection_box());
        if b.is_empty() || src.len() * (cols * rows) as usize > 5000 {
            return self.toast(WARN, "That would be too many copies.");
        }
        for r in 0..rows {
            for c in (0..cols).filter(|c| (r, *c) != (0, 0)) {
                let mut groups = HashMap::new();
                for mut o in src.iter().cloned() {
                    self.new_group(&mut o, &mut groups);
                    o.xf = o.xf.then(Affine::translate((b.w() + gap) * c as f64, (b.h() + gap) * r as f64));
                    let id = self.project.add(o);
                    self.selection.push(id);
                }
            }
        }
    }

    fn break_apart(&mut self, id: u64) {
        let Some(o) = self.project.get(id).cloned() else { return };
        let Some(subs) = o.shape.subs().cloned() else { return };
        // White shapes stay with the dark shape they cut into.
        let mut parts: Vec<Vec<Sub>> = vec![];
        for s in subs.iter() {
            let b = s.bbox();
            match parts.iter_mut().rev().find(|q| s.erase && q[0].bbox().intersects(&b)) {
                Some(q) => q.push(s.clone()),
                None => parts.push(vec![s.clone()]),
            }
        }
        if parts.len() > 2000 {
            return self.toast(WARN, "This drawing has too many pieces to break apart.");
        }
        self.project.objects.retain(|q| q.id != id);
        self.selection.clear();
        for (i, q) in parts.into_iter().enumerate() {
            let q = Object::new(format!("{} {}", o.name, i + 1), o.step, o.xf, Shape::Vector(Arc::new(q)));
            let n = self.project.add(Object { group: if self.kind_of(&o).is_raster() { o.group } else { 0 }, sheet: o.sheet, ..q });
            self.selection.push(n);
        }
    }

    /// One object for each kind of work: joining must not turn engraving into cuts.
    pub fn join_selected(&mut self) {
        let all: Vec<Object> = self.selected().into_iter().filter(|o| !o.is_picture()).collect();
        let mut steps: Vec<u32> = all.iter().map(|o| o.step).collect();
        steps.sort();
        steps.dedup();
        let group = all.first().map_or(0, |o| o.group);
        let group = if all.iter().all(|o| o.group == group) { group } else { 0 };
        self.project.objects.retain(|o| !all.iter().any(|q| q.id == o.id));
        self.selection.clear();
        for step in steps {
            let v: Vec<&Object> = all.iter().filter(|o| o.step == step).collect();
            let mut o = v[0].clone();
            if v.len() > 1 {
                let mut subs = vec![];
                for (s, t) in v.iter().filter_map(|o| o.shape.subs().map(|s| (s, o.xf))) {
                    let tr = |l: &[Path]| l.iter().map(|q| q.transformed(&t)).collect::<Vec<_>>();
                    subs.extend(s.iter().map(|q| Sub { paths: tr(&q.paths), ink: q.ink.as_deref().map(tr), ..q.clone() }));
                }
                o = Object { sheet: o.sheet, ..Object::new(o.name.clone(), step, Affine::IDENTITY, Shape::Vector(Arc::new(subs))) };
            }
            o.group = group;
            let id = self.project.add(o);
            self.selection.push(id);
        }
    }

    fn text_controls(&mut self, ui: &mut Ui, id: u64) {
        let Some(Shape::Text(spec, _)) = self.project.get(id).map(|o| &o.shape) else { return };
        let mut s = spec.clone();
        ui.separator();
        ui.add(TextEdit::multiline(&mut s.text).desired_rows(2).desired_width(f32::INFINITY));
        if self.fonts.is_empty() {
            self.fonts = import::font_families();
        }
        ui.horizontal(|ui| {
            let c = ComboBox::from_id_salt("font").selected_text(import::font_label(&s.font)).width(150.0).height(320.0).show_ui(ui, |ui| {
                for f in &self.fonts {
                    ui.selectable_value(&mut s.font, f.clone(), import::font_label(f));
                }
            });
            name(c.response, "Font");
            name(ui.toggle_value(&mut s.bold, RichText::new("B").strong()).on_hover_text("Bold"), "Bold");
            name(ui.toggle_value(&mut s.italic, RichText::new("I").italics()).on_hover_text("Italic"), "Italic");
        });
        row(ui, "Letter size", "", |ui| ui.add(DragValue::new(&mut s.size).range(1.0..=500.0).speed(0.2).suffix(" mm")));
        segmented(ui, &mut s.align, &[(TextAlign::Left, "Left", "Grows to the right"), (TextAlign::Middle, "Middle", "Grows to both sides"), (TextAlign::Right, "Right", "Grows to the left")]);
        row(ui, "Letter gap", "Extra room between the letters", |ui| {
            let mut v = s.spacing * 100.0;
            let r = ui.add(Slider::new(&mut v, -10.0..=80.0).step_by(1.0).suffix(" %"));
            if r.changed() {
                s.spacing = v / 100.0;
            }
            r
        });
        if s.text.lines().count() > 1 {
            row(ui, "Line gap", "From one line to the next", |ui| ui.add(Slider::new(&mut s.leading, 0.8..=2.4).step_by(0.01).fixed_decimals(2)));
        }
        row(ui, "Curve", "Bends the text around a circle: up above 0, down below 0", |ui| ui.add(Slider::new(&mut s.arc, -360.0..=360.0).step_by(5.0).fixed_decimals(0).suffix("°")));
        if s != *spec {
            let subs = Arc::new(import::text(&s));
            let aligned = s.align;
            if let Some(o) = self.project.get_mut(id) {
                let was = o.bbox();
                o.shape = Shape::Text(s, subs);
                o.refresh();
                // On a piece the text stays centred.
                if o.group != 0 && aligned == TextAlign::Left && !o.local_box().is_empty() && was.w() > 0.0 {
                    let d = was.center() - o.bbox().center();
                    o.xf = o.xf.then(Affine::translate(d.x, 0.0));
                }
            }
        }
    }

    fn picture_controls(&mut self, ui: &mut Ui, id: u64) {
        let Some(Shape::Picture(_, a)) = self.project.get_mut(id).map(|o| &mut o.shape) else { return };
        ui.separator();
        row(ui, "Style", "How shades of grey are burnt", |ui| {
            ComboBox::from_id_salt("tone").selected_text(a.tone.label()).width(170.0).show_ui(ui, |ui| {
                for t in Tone::ALL {
                    ui.selectable_value(&mut a.tone, t, t.label());
                }
            })
        });
        if a.tone == Tone::LineArt {
            row(ui, "Dark from", "Everything darker than this is burnt", |ui| ui.add(Slider::new(&mut a.threshold, 1..=254)));
        }
        row(ui, "Brightness", "", |ui| ui.add(Slider::new(&mut a.brightness, -60.0..=60.0).fixed_decimals(0)));
        row(ui, "Contrast", "", |ui| ui.add(Slider::new(&mut a.contrast, -60.0..=60.0).fixed_decimals(0)));
        if a.tone != Tone::LineArt {
            row(ui, "Mid tones", "Higher keeps faces and shadows lighter", |ui| ui.add(Slider::new(&mut a.gamma, 0.4..=2.5).fixed_decimals(2)));
            row(ui, "Sharpness", "", |ui| ui.add(Slider::new(&mut a.sharpen, 0.0..=2.0).fixed_decimals(1)));
        }
        ui.horizontal(|ui| {
            ui.checkbox(&mut a.auto_levels, "Auto levels").on_hover_text("Uses the full range from white to dark");
            ui.checkbox(&mut a.invert, "Invert").on_hover_text("For slate, glass, coated metal and anything that turns lighter");
        });
        if ui.button("Reset picture settings").clicked() {
            *a = Adjust { tone: a.tone, ..Default::default() };
        }
    }

    /// Switch to a material, with the settings used last time or else the suggested ones.
    pub fn use_material(&mut self, n: String) {
        self.project.steps = match self.settings.recall(&n) {
            Some(st) => with_steps(&self.project.steps, st),
            None => self.suggested(&n),
        };
        self.project.material = n;
    }

    /// The current steps with the saved or suggested values for a material filled in.
    pub(super) fn suggested(&self, material: &str) -> Vec<Step> {
        let mut steps = self.project.steps.clone();
        if let Some(q) = self.settings.presets.iter().find(|q| q.name == material) {
            q.apply(&mut steps);
        } else if let Some(q) = MATERIALS.iter().find(|q| q.name == material) {
            q.apply(&mut steps, &self.settings.machine);
        }
        steps
    }

    fn material_card(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            title(ui, "Material");
            let cur = if self.project.material.is_empty() { "Choose your material".to_string() } else { self.project.material.clone() };
            let mut pick: Option<String> = None;
            let mut forget: Option<String> = None;
            let c = ComboBox::from_id_salt("material").selected_text(cur).width(ui.available_width() - 8.0).height(420.0).show_ui(ui, |ui| {
                if !self.settings.presets.is_empty() {
                    small(ui, "Your saved settings");
                    for q in &self.settings.presets {
                        ui.horizontal(|ui| {
                            if ui.selectable_label(self.project.material == q.name, &q.name).clicked() {
                                pick = Some(q.name.clone());
                            }
                            if ui.small_button("×").on_hover_text("Remove from the list").clicked() {
                                forget = Some(q.name.clone());
                            }
                        });
                    }
                    ui.separator();
                    small(ui, "Suggestions");
                }
                for q in MATERIALS {
                    if ui.selectable_label(self.project.material == q.name, q.name).clicked() {
                        pick = Some(q.name.into());
                    }
                }
            });
            name(c.response, "Material");
            if let Some(n) = forget {
                self.settings.presets.retain(|q| q.name != n);
                self.settings.memory.retain(|q| q.material != n);
            }
            if let Some(n) = pick {
                self.use_material(n);
            }
            let own = self.settings.presets.iter().any(|q| q.name == self.project.material);
            if let (Some(q), false) = (MATERIALS.iter().find(|q| q.name == self.project.material), own) {
                if q.danger {
                    note(ui, BAD, q.note);
                    return;
                }
                if !q.note.is_empty() {
                    note(ui, WARN, q.note);
                }
                let cutting = self.project.objects.iter().any(|o| self.project.step(o.step).is_some_and(|s| s.kind == OpKind::Cut));
                if q.cut.is_none() && cutting {
                    note(ui, WARN, "There is no cutting suggestion for this material. Check the cut settings below yourself.");
                }
                if self.project.steps == self.suggested(&self.project.material) {
                    small(ui, "Suggested values are a starting point. A quick material test finds the best ones for your laser.");
                }
            }
            let suggested = self.suggested(&self.project.material);
            if self.project.steps != suggested {
                small(ui, "You changed these settings. Kerfly remembers them for this material.");
                if ui.button(if own { "Back to my saved values" } else { "Back to suggested values" }).clicked() {
                    self.project.steps = suggested;
                }
            }
            if ui.button("How did it turn out?").on_hover_text("Say what a cut or an engraving looks like and get better settings for this material").clicked() {
                self.open_quality(self.project.material.clone());
            }
            ui.horizontal(|ui| {
                if ui.button("Material test").clicked() {
                    self.tab = Tab::Tests;
                    self.tests.open(tests_tab::Tool::Material);
                    self.fit_view();
                }
                if ui.button("Save settings as…").clicked() {
                    self.dialog = Dialog::SavePreset(String::new());
                }
            });
        });
    }

    fn step_card(&mut self, ui: &mut Ui, i: usize) {
        let mmps = self.settings.mm_per_sec;
        let has_z = self.settings.machine.has_z;
        let max = self.settings.machine.max_feed[0].max(self.settings.machine.max_feed[1]);
        let quicker = self.quicker(i);
        let st = &mut self.project.steps[i];
        card(ui, |ui| {
            ui.push_id(st.id, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 6.0, Color32::from_rgb(st.color[0], st.color[1], st.color[2]));
                    title(ui, &st.name);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.checkbox(&mut st.enabled, "On").on_hover_text("Leave this step out when unticked");
                    });
                });
                row(ui, "Speed", "Slower burns darker and deeper", |ui| speed(ui, &mut st.speed, mmps));
                if st.speed > max {
                    small(ui, &format!("Your laser's top speed is {max:.0} mm/min, so that is what it will use."));
                }
                row(ui, "Power", "More power burns darker and deeper", |ui| ui.add(Slider::new(&mut st.power, 0.0..=100.0).fixed_decimals(0).suffix(" %")));
                if let Some((sp, pw)) = quicker {
                    let tip = "Raises speed and power together, so the material receives the same energy in less time";
                    if ui.button("Burn faster, same darkness").on_hover_text(tip).clicked() {
                        (st.speed, st.power) = (sp, pw);
                    }
                }
                row(ui, "Passes", "How many times to repeat", |ui| ui.add(DragValue::new(&mut st.passes).range(1..=50).speed(0.05).suffix(" ×")));
                egui::CollapsingHeader::new("More options").show(ui, |ui| {
                    if st.kind.is_raster() {
                        row(ui, "Line spacing", "Distance between sweeps. 0.1 mm suits most lasers; larger is faster.", |ui| {
                            ui.add(DragValue::new(&mut st.interval).range(0.03..=1.0).speed(0.005).fixed_decimals(3).suffix(" mm"))
                        });
                        row(ui, "Direction", "Automatic picks whichever finishes sooner", |ui| {
                            let n = |d| match d {
                                ScanDir::Auto => "Automatic",
                                ScanDir::Horizontal => "Left and right",
                                ScanDir::Vertical => "Front and back",
                            };
                            ComboBox::from_id_salt("dir").selected_text(n(st.scan)).show_ui(ui, |ui| {
                                for d in [ScanDir::Auto, ScanDir::Horizontal, ScanDir::Vertical] {
                                    ui.selectable_value(&mut st.scan, d, n(d));
                                }
                            })
                        });
                        if st.kind == OpKind::Photo {
                            row(ui, "Lightest", "Power for the lightest grey (Variable power style only)", |ui| {
                                ui.add(Slider::new(&mut st.power_min, 0.0..=100.0).fixed_decimals(0).suffix(" %"))
                            });
                        }
                    } else {
                        row(ui, "Cut width", "Width the beam removes. Parts then come out at exactly the drawn size.", |ui| {
                            ui.add(DragValue::new(&mut st.kerf).range(0.0..=1.0).speed(0.005).fixed_decimals(2).suffix(" mm"))
                        });
                        row(ui, "Overcut", "Closed shapes go on this far past their starting point, so no gap is left there. 0 switches it off.", |ui| {
                            ui.add(DragValue::new(&mut st.overcut).range(0.0..=50.0).speed(0.05).max_decimals(1).suffix(" mm"))
                        });
                    }
                    if st.kind == OpKind::Cut {
                        row(ui, "Holding tabs", "Tiny bridges that keep parts from falling or tilting", |ui| {
                            ui.add(DragValue::new(&mut st.tabs).range(0..=20).speed(0.05));
                            if st.tabs > 0 {
                                ui.add(DragValue::new(&mut st.tab_width).range(0.1..=5.0).speed(0.02).suffix(" mm"));
                            }
                        });
                    }
                    if has_z && st.passes > 1 {
                        row(ui, "Lower by", "Follow the cut down after each pass", |ui| ui.add(DragValue::new(&mut st.z_step).range(0.0..=5.0).speed(0.02).suffix(" mm")));
                    }
                    ui.checkbox(&mut st.air, "Air assist");
                });
            });
        });
    }

    /// Speed and power that deliver the same energy sooner, if there is something to gain.
    fn quicker(&self, i: usize) -> Option<(f64, f64)> {
        let (st, m) = (&self.project.steps[i], &self.settings.machine);
        if !st.kind.is_raster() || st.power < 1.0 {
            return None;
        }
        // Beyond sqrt(width x acceleration) the turnarounds cost more than the speed gains.
        let width = self.project.objects.iter().filter(|o| o.step == st.id && o.visible).map(|o| o.bbox().w()).fold(0.0, f64::max);
        let best = (width * m.accel[0]).sqrt() * 60.0;
        // Photos send many commands per millimetre; a plain USB link tops out well before the motors do.
        let link = if st.kind == OpKind::Photo && m.baud <= 115200 { 6000.0 } else { f64::INFINITY };
        let top = best.min(m.max_feed[0]).min(link).min(st.speed * 85.0 / st.power);
        (top > st.speed * 1.15).then(|| {
            let sp = (top / 50.0).floor() * 50.0;
            (sp, (st.power * sp / st.speed).round().min(100.0))
        })
    }

    pub fn move_side(&mut self, ui: &mut Ui) {
        let (on, state, pointer) = {
            let s = self.laser.view();
            (s.connected(), s.state, s.pointer)
        };
        if !on {
            card(ui, |ui| {
                title(ui, "No laser connected");
                if ui.add(big_btn(Icon::Dot, "Connect", ACCENT)).clicked() {
                    self.dialog = Dialog::Connect;
                }
            });
            card(ui, |ui| {
                title(ui, "Origin (X 0, Y 0)");
                self.origin_picker(ui);
            });
            return;
        }
        if state == State::Alarm {
            let a = self.laser.view().alarm.unwrap_or(0);
            note(ui, BAD, crate::grbl::alarm_text(a));
        }
        self.wake_buttons(ui);
        // Somewhere in the middle of the bed is always inside the machine, unless its zero point is wrong.
        let m = &self.settings.machine;
        let bed = BBox::new(p(1.0, 1.0), p(m.bed_w - 1.0, m.bed_h - 1.0));
        let fix = self.zero_fix(&self.laser.view(), bed);
        if let Some(g) = fix {
            note(ui, WARN, "The laser's zero point is not at the corner of the bed, probably set by another program.");
            if ui.button("Put zero back at the bed corner (recommended)").clicked() {
                self.laser.send(Cmd::Line(g));
            }
        }
        let free = matches!(state, State::Idle | State::Jog) && !self.laser.view().busy();
        card(ui, |ui| {
            title(ui, "Go to a place");
            ui.add_enabled_ui(free, |ui| {
                ui.horizontal(|ui| {
                    let (w, h) = (self.settings.machine.bed_w, self.settings.machine.bed_h);
                    let zero = self.zero();
                    for (v, max, zero, axis, tip) in [(&mut self.target.x, w, zero.x, "X ", "Millimetres to the right of zero"), (&mut self.target.y, h, zero.y, "Y ", "Millimetres behind zero")] {
                        let mut shown = *v - zero;
                        if ui.add(DragValue::new(&mut shown).range(-zero..=max - zero).speed(0.5).max_decimals(2).prefix(axis).suffix(" mm")).on_hover_text(tip).changed() {
                            *v = shown + zero;
                        }
                    }
                    if ui.button("Go there").on_hover_text("Moves the head to these coordinates with the laser off").clicked() {
                        self.move_to(self.target);
                    }
                });
            });
        });
        card(ui, |ui| {
            title(ui, "Origin (X 0, Y 0)");
            self.origin_picker(ui);
            ui.add_enabled_ui(free, |ui| {
                let tip = "Coordinates are counted from the place where the head is now: here, on the rulers and for Left and Front of your drawings. Nothing moves.";
                if ui.add_enabled(state == State::Idle, egui::Button::new("Set X and Y zero here")).on_hover_text(tip).clicked() {
                    self.count_from_head();
                }
            });
        });
        card(ui, |ui| {
            title(ui, "Dot and zero point");
            let mut on = pointer;
            ui.add_enabled_ui(free, |ui| {
                if ui.toggle_value(&mut on, "Show laser dot").on_hover_text("A dim dot to aim with. Goggles on! It switches off by itself after 90 seconds.").clicked() {
                    self.toggle_pointer(on);
                }
                let tip = "Use this when your laser has no end switches: push the head to the front left corner first";
                if ui.button("The head is at the front left corner now").on_hover_text(tip).clicked() {
                    self.set_zero_here();
                }
            });
        });
        egui::CollapsingHeader::new("Console").show(ui, |ui| {
            let log: Vec<String> = self.laser.view().log.iter().rev().take(60).rev().cloned().collect();
            egui::ScrollArea::vertical().max_height(180.0).stick_to_bottom(true).show(ui, |ui| {
                for l in log {
                    ui.label(RichText::new(l).monospace());
                }
            });
            let r = ui.add_enabled(free, TextEdit::singleline(&mut self.console).hint_text("G-code or $ command").desired_width(f32::INFINITY));
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !self.console.trim().is_empty() {
                self.laser.send(Cmd::Line(std::mem::take(&mut self.console)));
                r.request_focus();
            }
        });
    }

    /// Arrows to move the head. They stay at the bottom right in every view.
    pub fn move_pad(&mut self, ui: &mut Ui) {
        let (on, state, pos, z, homing, busy) = {
            let s = self.laser.view();
            (s.connected(), s.state, s.wpos(), s.z(), s.settings.get(&22).is_some_and(|v| *v != 0.0), s.busy())
        };
        let free = on && matches!(state, State::Idle | State::Jog) && !busy;
        let mut go = None;
        ui.horizontal(|ui| {
            ui.add_enabled_ui(free, |ui| {
                let b = |ui: &mut Ui, i, tip| ui.add(Btn { fill: None, ..icon_btn(i, tip).size(42.0, 34.0) }).clicked();
                egui::Grid::new("jog").spacing([4.0, 4.0]).min_col_width(42.0).show(ui, |ui| {
                    ui.label("");
                    if b(ui, Icon::Up, "Back") {
                        go = Some((0.0, 1.0));
                    }
                    ui.end_row();
                    if b(ui, Icon::Left, "Left") {
                        go = Some((-1.0, 0.0));
                    }
                    if b(ui, Icon::Home, if homing { "Find the home corner" } else { "Go to the front left corner" }) {
                        if homing {
                            self.laser.send(Cmd::Home);
                        } else {
                            self.go_to(p(0.0, 0.0));
                        }
                    }
                    if b(ui, Icon::Right, "Right") {
                        go = Some((1.0, 0.0));
                    }
                    ui.end_row();
                    ui.label("");
                    if b(ui, Icon::Down, "Forward") {
                        go = Some((0.0, -1.0));
                    }
                    ui.end_row();
                });
            });
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 5.0);
                if on {
                    let q = self.settings.machine.to_machine(pos) - self.zero();
                    // Never "-0.0"
                    let tenth = |v: f64| (v * 10.0).round() / 10.0 + 0.0;
                    ui.strong(format!("Head at {:.1}, {:.1}", tenth(q.x), tenth(q.y)));
                } else {
                    ui.strong("Move laser");
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().button_padding.x = 5.0;
                    for s in [0.1, 1.0, 10.0, 50.0] {
                        ui.selectable_value(&mut self.jog_step, s, format!("{s}")).on_hover_text(format!("Each arrow moves the head {s} mm"));
                    }
                    ui.label("mm");
                });
                if !on {
                    small(ui, "Connect your laser to move it.");
                } else if state == State::Jog {
                    if ui.button("Stop moving").clicked() {
                        self.laser.send(Cmd::CancelJog);
                    }
                } else if busy {
                    small(ui, "Locked while a job runs.");
                } else if state == State::Alarm {
                    if ui.link("Locked: see Move laser").clicked() {
                        if self.tab == Tab::Tests {
                            self.tab = Tab::Design;
                        }
                        self.side = SideTab::Move;
                    }
                } else if ui.toggle_value(&mut self.click_to_move, "Click on the bed to move").on_hover_text("The head goes where you click, with the laser off").clicked() && self.click_to_move {
                    self.tab = Tab::Design;
                    self.selection.clear();
                }
                if on && self.settings.machine.has_z {
                    ui.add_enabled_ui(free, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(format!("Height {z:.2}"));
                            for (t, k) in [("Up", 1.0), ("Down", -1.0)] {
                                if ui.button(t).clicked() {
                                    self.laser.send(Cmd::Jog { d: [0.0, 0.0, k * self.jog_step.min(5.0)], feed: 300.0 });
                                }
                            }
                        });
                    });
                }
            });
        });
        if let Some((x, y)) = go {
            let m = &self.settings.machine;
            let step = self.jog_step;
            let d = m.to_machine(p(x * step, y * step)) - m.to_machine(p(0.0, 0.0));
            self.laser.send(Cmd::Jog { d: [d.x, d.y, 0.0], feed: m.max_feed[0].min(m.max_feed[1]) * 0.6 });
        }
    }

    pub fn toggle_pointer(&mut self, on: bool) {
        let m = &self.settings.machine;
        self.laser.send(Cmd::Pointer(on.then_some(m.s_max * m.pointer_power / 100.0)));
    }
}

/// Take over remembered values step by step; the project's own step ids and extra steps stay.
fn with_steps(now: &[Step], from: &[Step]) -> Vec<Step> {
    let mut used = vec![false; from.len()];
    now.iter()
        .map(|s| match (0..from.len()).find(|i| !used[*i] && from[*i].kind == s.kind) {
            Some(i) => {
                used[i] = true;
                Step { id: s.id, name: s.name.clone(), color: s.color, enabled: s.enabled, ..from[i].clone() }
            }
            None => s.clone(),
        })
        .collect()
}
