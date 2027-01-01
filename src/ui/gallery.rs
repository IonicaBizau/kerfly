//! The gallery of ready-made designs. Drawings are prepared by a worker, so the window never waits for them.
use super::canvas::{Map, coverage, polyline, quad};
use super::*;
use crate::templates::{Cat, Opts, TEMPLATES, THICKNESS, Template};
use egui::{Rect, Response, TextureHandle};

/// A design that is ready to be shown and used.
struct Ready {
    opts: Opts,
    bed: (f64, f64),
    objects: Vec<(OpKind, Object)>,
    sketch: Sketch,
}

/// A small picture of a design.
pub(super) struct Sketch {
    lines: Vec<(OpKind, Path)>,
    fill: Option<(TextureHandle, BBox)>,
    pub area: BBox,
}

type Made = (usize, bool, Option<Ready>);

pub struct Gallery {
    small: Vec<Option<Ready>>,
    large: Option<(usize, Ready)>,
    pick: usize,
    pub opts: Opts,
    filter: Option<Cat>,
    pub search: String,
    /// The thickness that was filled in from the material. A different one was typed by the user.
    filled: Option<f64>,
    /// What the worker is drawing or failed to draw; it is not asked for the same thing twice.
    asked: Option<(usize, Opts, (f64, f64))>,
    busy: bool,
    started: bool,
    pipe: (std::sync::mpsc::Sender<Made>, Receiver<Made>),
}

impl Default for Gallery {
    fn default() -> Self {
        Gallery {
            small: TEMPLATES.iter().map(|_| None).collect(),
            large: None,
            pick: 0,
            opts: TEMPLATES[0].opts(),
            filter: None,
            search: String::new(),
            filled: None,
            asked: None,
            busy: false,
            started: false,
            pipe: channel(),
        }
    }
}

impl Gallery {
    fn found(&self) -> Vec<usize> {
        let words = self.search.to_lowercase();
        let fits = |t: &Template| words.split_whitespace().all(|w| format!("{} {} {}", t.name, t.about, what(t.cat)).to_lowercase().contains(w));
        (0..TEMPLATES.len()).filter(|i| self.filter.is_none_or(|c| c == TEMPLATES[*i].cat) && fits(&TEMPLATES[*i])).collect()
    }
    pub fn all_drawn(&self) -> bool {
        self.small.iter().all(|q| q.is_some())
    }
}

fn make(ctx: &egui::Context, i: usize, opts: Opts, bed: (f64, f64), px: f64) -> Option<Ready> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let objects = TEMPLATES[i].build(&opts, bed);
        let sketch = sketch(ctx, &format!("design{i}"), &objects, px);
        Ready { opts, bed, objects, sketch }
    }))
    .ok()
}

pub(super) fn sketch(ctx: &egui::Context, name: &str, objects: &[(OpKind, Object)], px: f64) -> Sketch {
    let (mut lines, mut fills) = (vec![], vec![]);
    for (kind, o) in objects {
        for s in o.shape.subs().into_iter().flat_map(|s| s.iter()) {
            let to = |v: &[Path]| -> Vec<Path> { v.iter().map(|q| q.transformed(&o.xf)).collect() };
            if kind.is_raster() {
                fills.push(Sub { paths: to(s.fill_paths()), ink: None, ..s.clone() });
            } else {
                lines.extend(to(&s.paths).into_iter().map(|q| (*kind, q)));
            }
        }
    }
    let b = fills.iter().fold(BBox::EMPTY, |b, s| b.union(&s.bbox()));
    let fill = (!b.is_empty() && b.w() > 0.0 && b.h() > 0.0).then(|| {
        let k = px / b.w().max(b.h());
        let (w, h) = (((b.w() * k) as usize).max(2), ((b.h() * k) as usize).max(2));
        let img = egui::ColorImage::new([w, h], coverage(&fills, &b, w, h).into_iter().map(Color32::from_white_alpha).collect());
        (ctx.load_texture(name, img, egui::TextureOptions::LINEAR), b)
    });
    let area = objects.iter().fold(BBox::EMPTY, |b, o| b.union(&o.1.bbox()));
    Sketch { lines, fill, area }
}

impl Sketch {
    /// Shown as part of this area.
    pub fn of(self, area: BBox) -> Sketch {
        Sketch { area, ..self }
    }
    /// Its area fills this place.
    pub fn map(&self, r: Rect) -> Map {
        let zoom = (r.width() as f64 / self.area.w().max(1.0)).min(r.height() as f64 / self.area.h().max(1.0)) as f32;
        Map { rect: r, view: View { center: self.area.center(), zoom } }
    }
    pub fn paint(&self, pt: &egui::Painter, r: Rect) {
        paint(pt, r, self);
    }
}

fn paint(pt: &egui::Painter, r: Rect, q: &Sketch) {
    let map = q.map(r);
    let color = |k: OpKind| {
        let [r, g, b] = Step::new(0, k).color;
        Color32::from_rgb(r, g, b)
    };
    if let Some((t, b)) = &q.fill {
        quad(pt, t.id(), b.corners().map(|c| map.to(c)), color(OpKind::Engrave));
    }
    for (k, l) in &q.lines {
        polyline(pt, &map, l, &Affine::IDENTITY, Stroke::new(if *k == OpKind::Cut { 1.3 } else { 0.9 }, color(*k)));
    }
}

fn what(c: Cat) -> &'static str {
    match c {
        Cat::Engrave => "Engrave",
        Cat::Cut => "Cut",
        Cat::Both => "Engrave and cut",
        Cat::Board => "Engrave on a board",
    }
}

/// "Plywood 5 mm" is 5 mm thick.
fn thickness_of(material: &str) -> Option<f64> {
    let mut w = material.split_whitespace().collect::<Vec<_>>().into_iter().rev().skip_while(|w| w.trim_end_matches(',') != "mm");
    w.next()?;
    w.next()?.replace(',', ".").parse().ok().filter(|v| (0.5..=20.0).contains(v))
}

impl App {
    pub fn open_gallery(&mut self) {
        self.dialog = Dialog::Designs;
        self.pick_design(self.gallery.pick, false);
    }

    /// `fresh`: forget what was typed for this design before.
    pub fn pick_design(&mut self, i: usize, fresh: bool) {
        let t = &TEMPLATES[i];
        if self.gallery.pick != i || fresh || self.gallery.opts.n.len() != t.fields.len() {
            self.gallery.opts = t.opts();
            self.gallery.filled = None;
        }
        self.gallery.pick = i;
        if let (Some(k), Some(v)) = (t.fields.iter().position(|f| f.label == THICKNESS), thickness_of(&self.project.material)) {
            if self.gallery.opts.n[k] == self.gallery.filled.unwrap_or(t.fields[k].value) {
                let v = v.clamp(t.fields[k].min, t.fields[k].max);
                self.gallery.opts.n[k] = v;
                self.gallery.filled = Some(v);
            }
        }
    }

    /// The chosen design with the current name and sizes, once it is drawn.
    fn chosen(&self) -> Option<&Ready> {
        let g = &self.gallery;
        let bed = (self.settings.machine.bed_w, self.settings.machine.bed_h);
        g.large.as_ref().filter(|q| q.0 == g.pick && q.1.opts == g.opts && q.1.bed == bed).map(|q| &q.1)
    }
    pub fn design_ready(&self) -> bool {
        self.chosen().is_some()
    }

    fn draw_gallery(&mut self, ctx: &egui::Context) {
        let bed = (self.settings.machine.bed_w, self.settings.machine.bed_h);
        let g = &mut self.gallery;
        while let Ok((i, small, made)) = g.pipe.1.try_recv() {
            if small {
                g.small[i] = made;
            } else {
                g.busy = false;
                if let Some(q) = made {
                    g.large = Some((i, q));
                }
            }
        }
        if !g.started {
            g.started = true;
            let (tx, ctx) = (g.pipe.0.clone(), ctx.clone());
            std::thread::spawn(move || {
                for (i, t) in TEMPLATES.iter().enumerate() {
                    let _ = tx.send((i, true, make(&ctx, i, t.opts(), (400.0, 400.0), 300.0)));
                    ctx.request_repaint();
                }
            });
        }
        let want = (g.pick, g.opts.clone(), bed);
        if !g.busy && g.asked.as_ref() != Some(&want) {
            g.asked = Some(want.clone());
            g.busy = true;
            let (tx, ctx) = (g.pipe.0.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = tx.send((want.0, false, make(&ctx, want.0, want.1, want.2, 800.0)));
                ctx.request_repaint();
            });
        }
    }

    pub fn gallery_dialog(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        self.draw_gallery(ctx);
        let height = (ctx.content_rect().height() - 170.0).clamp(260.0, 560.0);
        ui.horizontal(|ui| {
            title(ui, "Ready-made designs");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    self.dialog = Dialog::None;
                }
                let r = ui.add(egui::TextEdit::singleline(&mut self.gallery.search).hint_text("Search, for example: coffee").desired_width(200.0));
                name(r, "Search designs");
            });
        });
        ui.horizontal_top(|ui| {
            let side = 270.0;
            ui.allocate_ui_with_layout(vec2(ui.available_width() - side - 16.0, height), Layout::top_down(Align::Min), |ui| {
                let all = [(None, "All", "Every design"), (Some(Cat::Both), "Engrave and cut", "Cut out and engraved"), (Some(Cat::Cut), "Cut", "Only cut, or cut with light lines"), (Some(Cat::Engrave), "Engrave", "Engraved on something you already have"), (Some(Cat::Board), "Boards", "For cutting boards and the kitchen, with your own words")];
                segmented(ui, &mut self.gallery.filter, &all);
                egui::ScrollArea::vertical().id_salt(("designs", self.gallery.filter.map(|c| c as u8))).auto_shrink([false, false]).show(ui, |ui| self.design_cards(ui));
            });
            ui.add_space(6.0);
            ui.allocate_ui_with_layout(vec2(side, height), Layout::top_down(Align::Min), |ui| {
                ui.set_width(side);
                self.design_details(ui, ctx);
            });
        });
    }

    fn design_cards(&mut self, ui: &mut Ui) {
        const GAP: f32 = 8.0;
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        let cols = ((ui.available_width() + GAP) / 150.0).floor().max(1.0);
        let w = ((ui.available_width() - 8.0 + GAP) / cols - GAP).floor();
        let list: Vec<usize> = self.gallery.found();
        if list.is_empty() {
            small(ui, "Nothing was found. Try another word.");
        }
        for line in list.chunks(cols as usize) {
            // Rows that cannot be seen only take their place.
            let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), w * 0.8 + 30.0));
            if !ui.is_rect_visible(row) && !line.contains(&self.gallery.pick) {
                ui.allocate_space(row.size());
                continue;
            }
            ui.horizontal(|ui| {
                for i in line {
                    let r = self.design_card(ui, *i, vec2(w, w * 0.8 + 30.0));
                    if r.clicked() {
                        self.pick_design(*i, false);
                    }
                }
            });
        }
    }

    fn design_card(&self, ui: &mut Ui, i: usize, size: Vec2) -> Response {
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let t = &TEMPLATES[i];
        let on = self.gallery.pick == i;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::accesskit::Role::Button, true, on, t.name));
        if ui.is_rect_visible(rect) {
            let v = ui.visuals();
            let pt = ui.painter_at(rect);
            let hot = resp.hovered() || resp.has_focus();
            pt.rect_filled(rect, 9.0, if on { v.selection.bg_fill.gamma_multiply(0.45) } else { v.widgets.inactive.weak_bg_fill.gamma_multiply(if hot { 1.0 } else { 0.55 }) });
            pt.rect_stroke(rect, 9.0, Stroke::new(if on || resp.has_focus() { 2.0 } else { 0.0 }, ACCENT), egui::StrokeKind::Inside);
            let picture = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.max.y - 28.0)).shrink(10.0);
            match &self.gallery.small[i] {
                Some(q) => q.sketch.paint(&pt, picture),
                None => {
                    pt.text(picture.center(), Align2::CENTER_CENTER, "…", FontId::proportional(20.0), v.weak_text_color());
                }
            }
            let mut job = egui::text::LayoutJob::simple_singleline(t.name.into(), FontId::proportional(13.0), v.text_color());
            job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 10.0);
            let g = ui.fonts_mut(|f| f.layout_job(job));
            pt.galley(pos2(rect.center().x - g.size().x / 2.0, rect.bottom() - 9.0 - g.size().y), g, v.text_color());
        }
        resp.on_hover_text(format!("{}\n{}", t.name, what(t.cat)))
    }

    fn design_details(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let i = self.gallery.pick;
        let t = &TEMPLATES[i];
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 190.0), Sense::hover());
        ui.painter().rect_filled(rect, 9.0, ui.visuals().widgets.inactive.weak_bg_fill.gamma_multiply(0.4));
        // While a change is being drawn, the last picture stays.
        match self.gallery.large.as_ref().filter(|q| q.0 == i).map(|q| &q.1).or(self.gallery.small[i].as_ref()) {
            Some(q) => q.sketch.paint(&ui.painter_at(rect), rect.shrink(12.0)),
            None => {
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Drawing…", FontId::proportional(14.0), ui.visuals().weak_text_color());
            }
        }
        ui.strong(t.name);
        small(ui, t.about);
        let g = &mut self.gallery;
        if let Some((label, first)) = t.text {
            let (tip, hint) = if first.is_empty() { ("Leave it empty to do without", "Optional") } else { ("", "") };
            row(ui, label, tip, |ui| ui.add(egui::TextEdit::singleline(&mut g.opts.text).hint_text(hint).char_limit(60).desired_width(150.0)));
        }
        if let Some((label, _)) = t.second {
            row(ui, label, "Leave it empty to do without", |ui| ui.add(egui::TextEdit::singleline(&mut g.opts.second).char_limit(60).desired_width(150.0)));
        }
        for (v, f) in g.opts.n.iter_mut().zip(t.fields) {
            let tip = if f.label == THICKNESS { "Measure it: 3 mm plywood is often a little thicker or thinner" } else { "" };
            row(ui, f.label, tip, |ui| {
                let d = egui::DragValue::new(v).range(f.min..=f.max);
                ui.add(if f.whole { d.speed(0.05).max_decimals(0) } else { d.speed(if f.max <= 10.0 { 0.01 } else { 0.5 }).max_decimals(2).suffix(" mm") })
            });
        }
        ui.add_space(4.0);
        let (bw, bh) = (self.settings.machine.bed_w, self.settings.machine.bed_h);
        let mut fits = true;
        if let Some(q) = self.chosen() {
            let (w, h) = (q.sketch.area.w(), q.sketch.area.h());
            small(ui, &format!("Needs {w:.0} × {h:.0} mm of material"));
            if w > bw + 1e-3 || h > bh + 1e-3 {
                // Shrinking parts that slot together would make them useless.
                fits = !t.exact();
                let tail = if fits { "It will be shrunk to fit." } else { "Choose a smaller size." };
                note(ui, WARN, &format!("This is larger than your {bw:.0} × {bh:.0} mm work area. {tail}"));
            }
        }
        let ready = self.design_ready() && fits;
        let empty = self.project.objects.is_empty();
        let text = if empty { "Use this design" } else { "Add to my project" };
        if ui.add_enabled(ready, Btn { icon: None, ..big_btn(Icon::Import, text, ACCENT).size(ui.available_width(), 40.0) }).clicked() {
            self.use_design(empty);
        }
        if !empty && ui.add_enabled(ready, Btn { fill: None, icon: None, ..big_btn(Icon::New, "Start a new project with it", ACCENT).size(ui.available_width(), 34.0) }).clicked() {
            self.guarded(After::Design, ctx);
        }
    }

    /// Put the chosen design on the bed. `first`: it is the start of a project.
    pub fn use_design(&mut self, first: bool) {
        let Some(mut objects) = self.chosen().map(|q| q.objects.clone()) else { return };
        let t = &TEMPLATES[self.gallery.pick];
        self.dialog = Dialog::None;
        // Settings somebody has made for things already on the bed are left alone.
        if self.project.material.is_empty() && self.project.objects.is_empty() && self.project.steps == Project::default().steps {
            self.use_material(t.material.into());
        }
        let b = objects.iter().fold(BBox::EMPTY, |b, o| b.union(&o.1.bbox()));
        let taken: Vec<BBox> = self.project.objects.iter().filter(|o| o.visible).map(|o| o.tight_bbox()).collect();
        let mut at = if first { None } else { self.free_spot(&taken, b.w(), b.h()) };
        if !first && at.is_none() && self.spread(&mut objects, taken) {
            at = Some(objects.iter().fold(BBox::EMPTY, |b, o| b.union(&o.1.bbox())).center());
        }
        self.place(Imported { objects, notes: vec![], summary: None }, at);
        if !first && at.is_none() {
            self.toast(WARN, "There was no free space left, so the design lies on top of others. Move it before you burn.");
        }
        self.toast(GOOD, format!("{} is ready. Check the material, then press Start.", t.name));
    }

    /// Find a place for every piece by itself, the largest first.
    fn spread(&self, objects: &mut [(OpKind, Object)], mut taken: Vec<BBox>) -> bool {
        let mut units: Vec<(u64, BBox)> = vec![];
        for (_, o) in objects.iter() {
            match units.iter_mut().find(|u| u.0 == o.group) {
                Some(u) => u.1 = u.1.union(&o.bbox()),
                None => units.push((o.group, o.bbox())),
            }
        }
        units.sort_by(|a, b| (b.1.w() * b.1.h()).total_cmp(&(a.1.w() * a.1.h())));
        let mut moves = HashMap::new();
        for (g, b) in units {
            let Some(c) = self.free_spot(&taken, b.w(), b.h()) else { return false };
            let d = c - b.center();
            taken.push(b.translated(d));
            moves.insert(g, d);
        }
        for (_, o) in objects {
            let d = moves[&o.group];
            o.xf = o.xf.then(Affine::translate(d.x, d.y));
        }
        true
    }

    /// The middle of the free area closest to the middle of the bed.
    pub(super) fn free_spot(&self, taken: &[BBox], w: f64, h: f64) -> Option<P> {
        let (bw, bh) = (self.settings.machine.bed_w, self.settings.machine.bed_h);
        let steps = |room: f64| (0..=40).map(move |i| room * i as f64 / 40.0);
        if w > bw || h > bh {
            return None;
        }
        let mid = self.new_spot();
        let spots = steps(bw - w).flat_map(|x| steps(bh - h).map(move |y| p(x, y)));
        spots
            .filter(|q| {
                let b = BBox::new(*q, *q + p(w, h));
                !taken.iter().any(|t| t.grow(2.0, 2.0).intersects(&b))
            })
            .map(|q| q + p(w / 2.0, h / 2.0))
            .min_by(|a, b| a.dist(mid).total_cmp(&b.dist(mid)))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn thickness_is_read_from_the_material() {
        use super::thickness_of;
        assert_eq!(thickness_of("Plywood 3 mm"), Some(3.0));
        assert_eq!(thickness_of("Acrylic 3 mm, dark"), Some(3.0));
        assert_eq!(thickness_of("Birch 4,2 mm"), Some(4.2));
        assert_eq!(thickness_of("Leather 2 mm (vegetable tanned)"), Some(2.0));
        assert_eq!((thickness_of("Slate"), thickness_of("mm"), thickness_of("")), (None, None, None));
    }
}
