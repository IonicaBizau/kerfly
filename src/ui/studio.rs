//! The engraving designer: choosing a template, the artwork area, layers, alignment, holding things in place and guides.
use super::canvas::Map;
use super::gallery::{Sketch, sketch};
use super::*;
use crate::designer::*;
use egui::{ComboBox, DragValue, Painter, Rect, Response};

type Drawn = (usize, Option<Art>, Option<Sketch>);

pub struct Studio {
    pane: &'static str,
    pub search: String,
    pub pick: usize,
    /// The size, edge and border the design will get
    pub art: Art,
    small: Vec<Option<Sketch>>,
    large: Option<(usize, Art, Sketch)>,
    asked: Option<(usize, Art)>,
    busy: bool,
    started: bool,
    pipe: (std::sync::mpsc::Sender<Drawn>, Receiver<Drawn>),
    /// Line things up with the artwork, not with each other.
    pub to_art: bool,
}

impl Default for Studio {
    fn default() -> Self {
        Studio {
            pane: "templates",
            search: String::new(),
            pick: 1,
            art: Art::default(),
            small: templates().iter().map(|_| None).collect(),
            large: None,
            asked: None,
            busy: false,
            started: false,
            pipe: channel(),
            to_art: false,
        }
    }
}

impl Studio {
    /// A search looks everywhere.
    pub fn found(&self) -> Vec<usize> {
        let all = !self.search.trim().is_empty();
        templates().iter().enumerate().filter(|(_, t)| if all { t.matches(&self.search) } else { t.pane == self.pane }).map(|q| q.0).collect()
    }
    pub fn all_drawn(&self) -> bool {
        self.small.iter().all(|q| q.is_some())
    }
}

/// Edge, border and their measures. Returns true when something changed.
fn finish_controls(ui: &mut Ui, a: &mut Art, salt: &str) -> bool {
    let old = *a;
    row(ui, "Outline", "The outer edge of the artwork. It is cut, unless you only engrave.", |ui| {
        ComboBox::from_id_salt((salt, "edge")).selected_text(a.edge.label()).width(150.0).show_ui(ui, |ui| {
            for e in Edge::ALL {
                ui.selectable_value(&mut a.edge, e, e.label());
            }
        })
    });
    if a.edge == Edge::Rounded {
        let most = a.w.min(a.h) / 2.0;
        row(ui, "Corner radius", "", |ui| ui.add(DragValue::new(&mut a.radius).range(0.1..=most).speed(0.1).max_decimals(1).suffix(" mm")));
    }
    row(ui, "Border", "Engraved inside the edge", |ui| {
        ComboBox::from_id_salt((salt, "border")).selected_text(a.border.label()).width(150.0).show_ui(ui, |ui| {
            for e in Border::ALL {
                ui.selectable_value(&mut a.border, e, e.label());
            }
        })
    });
    if a.border != Border::None {
        let most = a.max_inset();
        row(ui, "From the edge", "How far the border is from the edge", |ui| ui.add(DragValue::new(&mut a.inset).range(0.0..=most).speed(0.1).max_decimals(1).suffix(" mm")));
    }
    old != *a
}

impl App {
    pub fn open_studio(&mut self) {
        if let Some(a) = self.project.art {
            self.studio.art = a;
        }
        self.dialog = Dialog::Designer;
    }

    fn draw_studio(&mut self, ctx: &egui::Context) {
        let g = &mut self.studio;
        while let Ok((i, art, made)) = g.pipe.1.try_recv() {
            match art {
                None => g.small[i] = made,
                Some(a) => {
                    g.busy = false;
                    if let Some(q) = made {
                        g.large = Some((i, a, q));
                    }
                }
            }
        }
        fn draw(ctx: &egui::Context, i: usize, a: Art, px: f64, name: &str) -> Option<Sketch> {
            let made = || sketch(ctx, name, &templates()[i].build(&a), px).of(a.bbox());
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(made)).ok()
        }
        if !g.started {
            g.started = true;
            let (tx, ctx) = (g.pipe.0.clone(), ctx.clone());
            std::thread::spawn(move || {
                for i in 0..templates().len() {
                    let _ = tx.send((i, None, draw(&ctx, i, Art::default(), 180.0, &format!("template{i}"))));
                    ctx.request_repaint();
                }
            });
        }
        let want = (g.pick, Art { x: 0.0, y: 0.0, ..g.art });
        if !g.busy && g.asked != Some(want) {
            (g.asked, g.busy) = (Some(want), true);
            let (tx, ctx) = (g.pipe.0.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = tx.send((want.0, Some(want.1), draw(&ctx, want.0, want.1, 800.0, "template")));
                ctx.request_repaint();
            });
        }
    }

    pub fn studio_dialog(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        self.draw_studio(ctx);
        let height = (ctx.content_rect().height() - 170.0).clamp(260.0, 560.0);
        ui.horizontal(|ui| {
            title(ui, "Engraving designer");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    self.dialog = Dialog::None;
                }
                let r = ui.add(egui::TextEdit::singleline(&mut self.studio.search).hint_text("Search, for example: home").desired_width(200.0));
                name(r, "Search templates");
            });
        });
        ui.horizontal_top(|ui| {
            let side = 270.0;
            ui.allocate_ui_with_layout(vec2(ui.available_width() - side - 16.0, height), Layout::top_down(Align::Min), |ui| {
                let all = [("templates", "Templates", "Names, dates and occasions"), ("quotes", "Quotes", "Short and long sayings"), ("religious", "Religious", "Verses and keepsakes")];
                segmented(ui, &mut self.studio.pane, &all);
                egui::ScrollArea::vertical().id_salt(("templates", self.studio.pane, self.studio.search.clone())).auto_shrink([false, false]).show(ui, |ui| self.template_cards(ui));
            });
            ui.add_space(6.0);
            ui.allocate_ui_with_layout(vec2(side, height), Layout::top_down(Align::Min), |ui| {
                ui.set_width(side);
                egui::ScrollArea::vertical().id_salt("template details").auto_shrink([false, false]).show(ui, |ui| self.template_details(ui, ctx));
            });
        });
    }

    fn template_cards(&mut self, ui: &mut Ui) {
        const GAP: f32 = 8.0;
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        let cols = ((ui.available_width() + GAP) / 170.0).floor().max(1.0);
        let w = ((ui.available_width() - 8.0 + GAP) / cols - GAP).floor();
        let list = self.studio.found();
        if list.is_empty() {
            small(ui, "Nothing was found. Try another word.");
        }
        for part in list.chunk_by(|a, b| templates()[*a].heading == templates()[*b].heading) {
            ui.strong(&templates()[part[0]].heading);
            for line in part.chunks(cols as usize) {
                ui.horizontal(|ui| {
                    for i in line {
                        if self.template_card(ui, *i, vec2(w, w * 0.625 + 20.0)).clicked() {
                            self.studio.pick = *i;
                        }
                    }
                });
            }
        }
    }

    fn template_card(&self, ui: &mut Ui, i: usize, size: Vec2) -> Response {
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let (t, on) = (&templates()[i], self.studio.pick == i);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::accesskit::Role::Button, true, on, &t.name));
        if ui.is_rect_visible(rect) {
            let v = ui.visuals();
            let pt = ui.painter_at(rect);
            let hot = resp.hovered() || resp.has_focus();
            pt.rect_filled(rect, 9.0, if on { v.selection.bg_fill.gamma_multiply(0.45) } else { v.widgets.inactive.weak_bg_fill.gamma_multiply(if hot { 1.0 } else { 0.55 }) });
            pt.rect_stroke(rect, 9.0, Stroke::new(if on || resp.has_focus() { 2.0 } else { 0.0 }, ACCENT), egui::StrokeKind::Inside);
            let picture = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.max.y - 20.0)).shrink(6.0);
            match &self.studio.small[i] {
                Some(q) if i > 0 => q.paint(&pt, picture),
                q => {
                    pt.text(picture.center(), Align2::CENTER_CENTER, if q.is_some() { "+" } else { "…" }, FontId::proportional(24.0), v.weak_text_color());
                }
            }
            let mut job = egui::text::LayoutJob::simple_singleline(t.name.clone(), FontId::proportional(13.0), v.text_color());
            job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 10.0);
            let g = ui.fonts_mut(|f| f.layout_job(job));
            pt.galley(pos2(rect.center().x - g.size().x / 2.0, rect.bottom() - 6.0 - g.size().y), g, v.text_color());
        }
        resp.on_hover_text(&t.name)
    }

    fn template_details(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let i = self.studio.pick;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 180.0), Sense::hover());
        ui.painter().rect_filled(rect, 9.0, ui.visuals().widgets.inactive.weak_bg_fill.gamma_multiply(0.4));
        // While a change is being drawn, the last picture stays.
        match self.studio.large.as_ref().filter(|q| q.0 == i).map(|q| &q.2).or(self.studio.small[i].as_ref()) {
            Some(q) => {
                let r = q.map(rect.shrink(12.0)).rect_of(&q.area);
                ui.painter().rect_filled(r, 0.0, Color32::WHITE);
                q.paint(&ui.painter_at(rect), rect.shrink(12.0));
                ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_gray(190)), egui::StrokeKind::Outside);
            }
            None => {
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Drawing…", FontId::proportional(14.0), ui.visuals().weak_text_color());
            }
        }
        ui.strong(&templates()[i].name);
        small(ui, "Every word and picture can be changed on the bed afterwards.");
        let (bw, bh) = (self.settings.machine.bed_w, self.settings.machine.bed_h);
        let a = &mut self.studio.art;
        row(ui, "Width", "Of the whole artwork", |ui| ui.add(DragValue::new(&mut a.w).range(10.0..=bw.max(10.0)).speed(0.5).max_decimals(1).suffix(" mm")));
        row(ui, "Height", "Of the whole artwork", |ui| ui.add(DragValue::new(&mut a.h).range(10.0..=bh.max(10.0)).speed(0.5).max_decimals(1).suffix(" mm")));
        finish_controls(ui, a, "new");
        ui.add_space(4.0);
        let (empty, has) = (self.project.objects.is_empty(), self.project.art.is_some());
        let text = if has { "Use on my artwork" } else if empty { "Start designing" } else { "Add to my project" };
        if ui.add(Btn { icon: None, ..big_btn(Icon::Import, text, ACCENT).size(ui.available_width(), 40.0) }).clicked() {
            self.use_template();
        }
        if has && !self.project.on_art().is_empty() {
            small(ui, "It takes the place of what is on the artwork now. Undo brings that back.");
        }
        if !empty && ui.add(Btn { fill: None, icon: None, ..big_btn(Icon::New, "Start a new project with it", ACCENT).size(ui.available_width(), 34.0) }).clicked() {
            self.guarded(After::Designer, ctx);
        }
    }

    /// Put the chosen template on the bed, on the artwork that is there or on a new one.
    pub fn use_template(&mut self) {
        self.dialog = Dialog::None;
        (self.tab, self.side) = (Tab::Design, SideTab::Job);
        self.click_to_move = false;
        if self.project.material.is_empty() && self.project.objects.is_empty() && self.project.steps == Project::default().steps {
            self.use_material("Plywood 3 mm".into());
        }
        let (bw, bh) = (self.settings.machine.bed_w, self.settings.machine.bed_h);
        let mut a = self.studio.art;
        (a.w, a.h) = (a.w.min(bw), a.h.min(bh));
        let fresh = self.project.art.is_none() && self.project.objects.is_empty();
        let c = match self.project.art {
            Some(old) => {
                let ids = self.project.on_art();
                self.project.objects.retain(|o| !ids.contains(&o.id));
                old.bbox().center()
            }
            None => {
                let taken: Vec<BBox> = self.project.objects.iter().filter(|o| o.visible).map(|o| o.tight_bbox()).collect();
                self.free_spot(&taken, a.w, a.h).unwrap_or_else(|| {
                    self.toast(WARN, "There was no free space left, so the artwork lies on top of others. Move it before you burn.");
                    p(bw / 2.0, bh / 2.0)
                })
            }
        };
        (a.x, a.y) = ((c.x - a.w / 2.0).clamp(0.0, bw - a.w), (c.y - a.h / 2.0).clamp(0.0, bh - a.h));
        self.project.objects.retain(|o| !o.part);
        self.project.art = Some(a);
        let sheet = self.sheets().0;
        for (kind, mut o) in templates()[self.studio.pick].build(&a) {
            o.step = self.project.step_for(kind);
            o.sheet = sheet;
            self.project.add(o);
        }
        self.selection.clear();
        if fresh && self.settings.at_head {
            self.to_origin();
        }
        self.show_art();
    }

    /// Fill the window with the artwork.
    pub fn show_art(&mut self) {
        self.view.zoom = 0.0;
        self.near_art = self.project.art.is_some();
    }

    // ------------------------------------------------------------ the side panel

    pub fn art_card(&mut self, ui: &mut Ui) {
        let Some(old) = self.project.art else { return };
        card(ui, |ui| {
            ui.horizontal(|ui| {
                title(ui, "Artwork");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Templates…").on_hover_text("Choose another template for this artwork").clicked() {
                        self.open_studio();
                    }
                });
            });
            let (mut a, zero) = (old, self.zero());
            let (bw, bh) = (self.settings.machine.bed_w, self.settings.machine.bed_h);
            egui::Grid::new("artwork size").num_columns(4).spacing([8.0, 6.0]).show(ui, |ui| {
                let field = |ui: &mut Ui, label: &str, tip: &str, v: &mut f64, from: f64, to: f64| {
                    let l = ui.label(label).on_hover_text(tip);
                    let r = ui.add(DragValue::new(v).range(from..=to).speed(0.5).max_decimals(2)).labelled_by(l.id);
                    name(r, &format!("Artwork {}", label.to_lowercase()));
                };
                field(ui, "Width", "Everything on the artwork is resized with it", &mut a.w, 5.0, bw.max(5.0));
                field(ui, "Height", "Everything on the artwork is resized with it", &mut a.h, 5.0, bh.max(5.0));
                ui.end_row();
                let (mut x, mut y) = (a.x - zero.x, a.y - zero.y);
                field(ui, "Left", "Millimetres to the right of zero", &mut x, -zero.x, bw - zero.x);
                field(ui, "Front", "Millimetres behind zero", &mut y, -zero.y, bh - zero.y);
                (a.x, a.y) = (x + zero.x, y + zero.y);
                ui.end_row();
            });
            finish_controls(ui, &mut a, "artwork");
            if a != old {
                self.project.set_art(a);
            }
            if self.project.sticks_out() {
                note(ui, WARN, "Something reaches over the edge of the artwork.");
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Fit inside").on_hover_text("Shrink everything until it fits, and centre it").clicked() {
                    self.project.fit_inside();
                }
                if ui.button("Show artwork").on_hover_text("Fill the window with the artwork").clicked() {
                    self.show_art();
                }
                if ui.button("Export SVG…").on_hover_text("Black is engraved, blue is drawn lightly, red is cut").clicked() {
                    self.export_art();
                }
                if ui.button("Remove area").on_hover_text("What you have drawn stays. The border and the outline go away.").clicked() {
                    self.project.art = None;
                    self.project.objects.iter_mut().for_each(|o| o.pin = [Pin::Free; 2]);
                    self.project.refresh_art();
                }
            });
        });
    }

    fn export_art(&mut self) {
        let Some(text) = self.project.art_svg() else { return };
        let ids = self.project.on_art();
        let pictures = self.project.objects.iter().any(|o| ids.contains(&o.id) && o.is_picture());
        let Some(f) = rfd::FileDialog::new().add_filter("SVG drawing", &["svg"]).set_file_name("artwork.svg").save_file() else { return };
        match std::fs::write(&f, text) {
            Ok(()) if pictures => self.toast(WARN, "The drawing was saved without its pictures"),
            Ok(()) => self.toast(GOOD, "The drawing was saved"),
            Err(e) => self.toast(BAD, format!("The drawing could not be saved: {e}")),
        }
    }

    pub fn layers_card(&mut self, ui: &mut Ui) {
        let rows: Vec<(u64, String, bool)> = self.project.objects.iter().rev().filter(|o| o.visible && !o.part).map(|o| (o.id, layer_name(o), o.locked)).collect();
        if rows.is_empty() {
            return;
        }
        card(ui, |ui| {
            let open = self.project.art.is_some();
            egui::CollapsingHeader::new(RichText::new("Layers").strong().size(15.5)).id_salt("layers").default_open(open).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("layer list").max_height(190.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (id, label, locked) in rows.iter().take(300) {
                        ui.horizontal(|ui| {
                            let tip = format!("{} {label}", if *locked { "Unlock" } else { "Lock" });
                            let lock = Btn { icon: Some(if *locked { Icon::Lock } else { Icon::Unlock }), size: vec2(26.0, 24.0), on: *locked, ..icon_btn(Icon::Lock, &tip) };
                            if ui.add(lock).clicked() {
                                self.set_locked(&[*id], !locked);
                            }
                            let on = self.selection.contains(id);
                            let wide = ui.available_width() - 14.0;
                            let left = Layout::top_down_justified(Align::Min);
                            let r = ui.allocate_ui_with_layout(vec2(wide, 24.0), left, |ui| ui.add(egui::Button::selectable(on, label).truncate())).inner;
                            if r.clicked() {
                                if !ui.input(|i| i.modifiers.shift || i.modifiers.command) {
                                    self.selection = vec![*id];
                                } else if on {
                                    self.selection.retain(|s| s != id);
                                } else {
                                    self.selection.push(*id);
                                }
                            }
                        });
                    }
                    if rows.len() > 300 {
                        small(ui, &format!("and {} more", rows.len() - 300));
                    }
                });
            });
        });
    }

    pub fn set_locked(&mut self, ids: &[u64], on: bool) {
        self.project.objects.iter_mut().filter(|o| ids.contains(&o.id) && !o.part).for_each(|o| o.locked = on);
    }

    pub fn helpers_card(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            egui::CollapsingHeader::new(RichText::new("Guides and snapping").strong().size(15.5)).id_salt("helpers").default_open(!self.project.guides.is_empty()).show(ui, |ui| {
                ui.checkbox(&mut self.settings.snap, "Snap to guides").on_hover_text("Edges, middles and equal gaps attract what you move or resize. Hold Ctrl to move freely for a moment.");
                let area = self.project.art.map_or(BBox::new(p(0.0, 0.0), p(self.settings.machine.bed_w, self.settings.machine.bed_h)), |a| a.bbox());
                ui.horizontal(|ui| {
                    if ui.button("+ Upright guide").on_hover_text("Then drag it on the bed").clicked() {
                        self.project.guides.push(Guide { upright: true, at: area.center().x });
                    }
                    if ui.button("+ Level guide").on_hover_text("Then drag it on the bed").clicked() {
                        self.project.guides.push(Guide { upright: false, at: area.center().y });
                    }
                });
                // Measured on the artwork if there is one.
                let from = self.project.art.map_or(self.zero(), |a| p(a.x, a.y));
                let mut gone = None;
                for (i, g) in self.project.guides.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        let from = if g.upright { from.x } else { from.y };
                        let mut v = g.at - from;
                        let r = ui.add(DragValue::new(&mut v).speed(0.2).max_decimals(2).prefix(if g.upright { "From the left " } else { "From the front " }).suffix(" mm"));
                        if name(r, &format!("Guide {}", i + 1)).changed() {
                            g.at = v + from;
                        }
                        if ui.add(icon_btn(Icon::Trash, "Remove this guide")).clicked() {
                            gone = Some(i);
                        }
                    });
                }
                if let Some(i) = gone {
                    self.project.guides.remove(i);
                }
                if self.project.art.is_none() && ui.button("Add an artwork area").on_hover_text("An area of an exact size, with a border and an outline if you like").clicked() {
                    self.add_area();
                }
            });
        });
    }

    /// An artwork around what is already there.
    pub fn add_area(&mut self) {
        let (bw, bh) = (self.settings.machine.bed_w, self.settings.machine.bed_h);
        let b = self.project.objects.iter().filter(|o| o.visible).fold(BBox::EMPTY, |b, o| b.union(&o.tight_bbox()));
        let b = if b.is_empty() { BBox::new(p(bw / 2.0 - 80.0, bh / 2.0 - 50.0), p(bw / 2.0 + 80.0, bh / 2.0 + 50.0)) } else { b.grow(5.0, 5.0) };
        let (lo, hi) = (p(b.min.x.max(0.0).floor(), b.min.y.max(0.0).floor()), p(b.max.x.min(bw).ceil(), b.max.y.min(bh).ceil()));
        self.project.art = Some(Art { x: lo.x, y: lo.y, w: (hi.x - lo.x).max(5.0), h: (hi.y - lo.y).max(5.0), ..Default::default() });
    }

    /// Lining up, sharing out and holding: part of the panel for what is selected.
    pub fn arrange_controls(&mut self, ui: &mut Ui) {
        let units = self.moving_units().len();
        if units == 0 {
            return;
        }
        egui::CollapsingHeader::new("Line up and hold").id_salt("line up").default_open(self.project.art.is_some()).show(ui, |ui| {
            if units > 1 {
                let all = [(false, "With each other", "The outermost ones stay where they are"), (true, if self.project.art.is_some() { "On the artwork" } else { "On the bed" }, "Each one by itself")];
                segmented(ui, &mut self.studio.to_art, &all);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (icon, axis, side, text) in [
                    (Icon::AlignL, 0, 0.0, "Line up on the left"),
                    (Icon::AlignC, 0, 0.5, "Centre across"),
                    (Icon::AlignR, 0, 1.0, "Line up on the right"),
                    (Icon::AlignT, 1, 1.0, "Line up at the back"),
                    (Icon::AlignM, 1, 0.5, "Centre from front to back"),
                    (Icon::AlignB, 1, 0.0, "Line up at the front"),
                ] {
                    if ui.add(icon_btn(icon, text)).clicked() {
                        self.line_up(axis, side);
                    }
                }
                if units > 2 {
                    if ui.add(icon_btn(Icon::ShareH, "Equal gaps from left to right")).clicked() {
                        self.share_out(0);
                    }
                    if ui.add(icon_btn(Icon::ShareV, "Equal gaps from front to back")).clicked() {
                        self.share_out(1);
                    }
                }
            });
            if self.project.art.is_some() {
                self.pin_controls(ui);
            }
        });
    }

    fn pin_controls(&mut self, ui: &mut Ui) {
        let ids: Vec<u64> = self.project.objects.iter().filter(|o| self.selection.contains(&o.id) && !o.locked).map(|o| o.id).collect();
        for (axis, label, low, high) in [(0, "Hold across", "From the left", "From the right"), (1, "Hold in depth", "From the front", "From the back")] {
            let pins: Vec<Pin> = self.project.objects.iter().filter(|o| ids.contains(&o.id)).map(|o| o.pin[axis]).collect();
            let text = |q: Pin| match q {
                Pin::Free => "Free",
                Pin::Middle => "In the middle",
                Pin::Low(_) => low,
                Pin::High(_) => high,
            };
            let Some(first) = pins.first().copied() else { return };
            let same = pins.iter().all(|q| text(*q) == text(first));
            let mut now = first;
            row(ui, label, "Keeps its place on the artwork when you change the text, its size or the artwork", |ui| {
                ComboBox::from_id_salt(("pin", axis)).selected_text(if same { text(first) } else { "Different" }).width(125.0).show_ui(ui, |ui| {
                    for q in [Pin::Free, Pin::Middle, Pin::Low(0.0), Pin::High(0.0)] {
                        if ui.selectable_label(same && text(q) == text(first), text(q)).clicked() {
                            now = q;
                        }
                    }
                })
            });
            if text(now) != text(first) || (!same && now != first) {
                self.project.pin(&ids, axis, now);
            }
            if let (true, Pin::Low(mut v) | Pin::High(mut v)) = (same && now == first, first) {
                row(ui, "", "", |ui| {
                    let r = ui.add(DragValue::new(&mut v).speed(0.2).max_decimals(2).suffix(" mm"));
                    if name(r, &format!("{} distance", text(first))).changed() {
                        for o in self.project.objects.iter_mut().filter(|o| ids.contains(&o.id)) {
                            o.pin[axis] = if matches!(first, Pin::Low(_)) { Pin::Low(v) } else { Pin::High(v) };
                        }
                    }
                });
            }
        }
    }

    /// What is selected and can be moved. The parts of a piece stay together.
    fn moving_units(&self) -> Vec<(Vec<u64>, BBox)> {
        let mut v: Vec<(u64, Vec<u64>, BBox)> = vec![];
        for o in self.project.objects.iter().filter(|o| self.selection.contains(&o.id) && !o.locked) {
            let b = o.tight_bbox();
            match v.iter_mut().find(|u| o.group != 0 && u.0 == o.group) {
                Some(u) => {
                    u.1.push(o.id);
                    u.2 = u.2.union(&b);
                }
                None => v.push((o.group, vec![o.id], b)),
            }
        }
        v.into_iter().map(|u| (u.1, u.2)).collect()
    }

    fn shift_unit(&mut self, ids: &[u64], axis: usize, by: f64) {
        let t = if axis == 0 { Affine::translate(by, 0.0) } else { Affine::translate(0.0, by) };
        for o in self.project.objects.iter_mut().filter(|o| ids.contains(&o.id)) {
            o.xf = o.xf.then(t);
            // Lined up somewhere else, it is held there from now on.
            if let Pin::Low(v) = &mut o.pin[axis] {
                *v += by;
            } else if let Pin::High(v) = &mut o.pin[axis] {
                *v -= by;
            }
        }
    }

    /// `side`: 0 left or front, 0.5 the middle, 1 right or back.
    pub fn line_up(&mut self, axis: usize, side: f64) {
        let units = self.moving_units();
        let whole = units.iter().fold(BBox::EMPTY, |b, u| b.union(&u.1));
        let m = &self.settings.machine;
        let area = self.project.art.map_or(BBox::new(p(0.0, 0.0), p(m.bed_w, m.bed_h)), |a| a.bbox());
        let to = if units.len() > 1 && !self.studio.to_art { whole } else { area };
        let at = |b: &BBox| if axis == 0 { b.min.x + b.w() * side } else { b.min.y + b.h() * side };
        for (ids, b) in &units {
            self.shift_unit(ids, axis, at(&to) - at(b));
        }
    }

    /// The same gap between all of them; the outermost two stay.
    pub fn share_out(&mut self, axis: usize) {
        let mut units = self.moving_units();
        let span = |b: &BBox| if axis == 0 { (b.min.x, b.max.x) } else { (b.min.y, b.max.y) };
        units.sort_by(|a, b| (span(&a.1).0 + span(&a.1).1).total_cmp(&(span(&b.1).0 + span(&b.1).1)));
        if units.len() < 3 {
            return;
        }
        let (from, to) = (span(&units[0].1).0, span(&units[units.len() - 1].1).1);
        let used: f64 = units.iter().map(|u| span(&u.1).1 - span(&u.1).0).sum();
        let gap = (to - from - used) / (units.len() - 1) as f64;
        let mut at = from;
        for (ids, b) in &units {
            let (lo, hi) = span(b);
            self.shift_unit(ids, axis, at - lo);
            at += hi - lo + gap;
        }
    }

    // ------------------------------------------------------------ on the bed

    /// What a moving thing snaps to: the artwork or the bed, guides, and everything else around it.
    pub(super) fn targets(&self, skip: &[u64], near: &BBox) -> [Targets; 2] {
        let m = &self.settings.machine;
        let mut t = [Targets::default(), Targets::default()];
        let (area, on_art) = self.project.art.map_or((BBox::new(p(0.0, 0.0), p(m.bed_w, m.bed_h)), false), |a| (a.bbox(), true));
        let names = if on_art { ["Edge of the artwork", "Middle of the artwork"] } else { ["Edge of the bed", "Middle of the bed"] };
        for (i, lo, hi) in [(0, area.min.x, area.max.x), (1, area.min.y, area.max.y)] {
            t_push(&mut t[i], &[(lo, names[0]), ((lo + hi) / 2.0, names[1]), (hi, names[0])]);
        }
        for g in &self.project.guides {
            t[!g.upright as usize].lines.push((g.at, "Guide"));
        }
        for o in self.project.objects.iter().filter(|o| o.visible && !o.part && !skip.contains(&o.id)).take(200) {
            let b = o.bbox();
            t_push(&mut t[0], &[(b.min.x, "In line"), (b.center().x, "Middles in line"), (b.max.x, "In line")]);
            t_push(&mut t[1], &[(b.min.y, "In line"), (b.center().y, "Middles in line"), (b.max.y, "In line")]);
            // Only what lies in the same row or column can have equal gaps.
            if b.min.y < near.max.y && b.max.y > near.min.y {
                t[0].others.push((b.min.x, b.max.x));
            }
            if b.min.x < near.max.x && b.max.x > near.min.x {
                t[1].others.push((b.min.y, b.max.y));
            }
        }
        t.iter_mut().for_each(|t| t.others.sort_by(|a, b| a.0.total_cmp(&b.0)));
        t
    }

    pub(super) fn draw_guides(&self, map: &Map, pt: &Painter) {
        for g in &self.project.guides {
            let (a, b) = if g.upright {
                let x = map.to(p(g.at, 0.0)).x;
                (pos2(x, map.rect.top()), pos2(x, map.rect.bottom()))
            } else {
                let y = map.to(p(0.0, g.at)).y;
                (pos2(map.rect.left(), y), pos2(map.rect.right(), y))
            };
            pt.extend(egui::Shape::dashed_line(&[a, b], Stroke::new(1.2, GUIDE), 6.0, 4.0));
        }
    }

    pub(super) fn guide_at(&self, map: &Map, q: egui::Pos2) -> Option<usize> {
        self.project.guides.iter().position(|g| if g.upright { (map.to(p(g.at, 0.0)).x - q.x).abs() < 5.0 } else { (map.to(p(0.0, g.at)).y - q.y).abs() < 5.0 })
    }

    /// The artwork area, and the tab above it that moves everything.
    pub(super) fn draw_art(&self, map: &Map, pt: &Painter) -> Option<Rect> {
        let a = self.project.art?;
        let r = map.rect_of(&a.bbox());
        pt.rect(r, 0.0, GUIDE.gamma_multiply(0.05), Stroke::new(1.2, GUIDE.gamma_multiply(0.8)), egui::StrokeKind::Middle);
        let g = pt.layout_no_wrap(format!("Artwork  {} × {} mm", trim(a.w), trim(a.h)), FontId::proportional(12.0), Color32::WHITE);
        let tab = Rect::from_min_size(r.left_top() - vec2(0.0, g.size().y + 12.0), g.size() + vec2(16.0, 8.0));
        pt.rect_filled(tab, 5.0, GUIDE);
        pt.galley(tab.min + vec2(8.0, 4.0), g, Color32::WHITE);
        Some(tab)
    }
}

pub const GUIDE: Color32 = Color32::from_rgb(30, 122, 190);

fn t_push(t: &mut Targets, v: &[(f64, &'static str)]) {
    t.lines.extend_from_slice(v);
}

fn trim(v: f64) -> String {
    format!("{}", (v * 10.0).round() / 10.0)
}

/// Texts are easier to find by what they say.
fn layer_name(o: &Object) -> String {
    match &o.shape {
        Shape::Text(t, _) if !t.text.trim().is_empty() => t.text.split_whitespace().collect::<Vec<_>>().join(" "),
        _ => o.name.clone(),
    }
}
