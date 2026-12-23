//! The bed view: drawing, selecting, moving and resizing.
use super::theme::*;
use super::*;
use crate::doc::Shape;
use egui::*;

#[derive(Clone, Copy)]
pub struct View {
    pub center: P,
    /// points per mm; 0 = fit on next frame
    pub zoom: f32,
}

#[derive(Clone, Copy)]
pub struct Map {
    pub rect: Rect,
    pub view: View,
}

impl Map {
    pub fn to(&self, q: P) -> Pos2 {
        let c = self.rect.center();
        pos2(c.x + ((q.x - self.view.center.x) as f32) * self.view.zoom, c.y - ((q.y - self.view.center.y) as f32) * self.view.zoom)
    }
    pub fn from(&self, q: Pos2) -> P {
        let c = self.rect.center();
        p(self.view.center.x + ((q.x - c.x) / self.view.zoom) as f64, self.view.center.y - ((q.y - c.y) / self.view.zoom) as f64)
    }
    pub fn rect_of(&self, b: &BBox) -> Rect {
        Rect::from_two_pos(self.to(b.min), self.to(b.max))
    }
}

pub enum Drag {
    Pan,
    Marquee(P),
    Move { from: P, orig: Vec<(u64, Affine)>, bbox: BBox, moved: bool },
    /// Handle position in units of the box: (-1..1, -1..1)
    Scale { hx: f64, hy: f64, orig: Vec<(u64, Affine)>, bbox: BBox },
    Rotate { orig: Vec<(u64, Affine)>, center: P, start: f64 },
}

pub struct Tex {
    key: u64,
    tex: TextureHandle,
}

fn hash(v: impl std::hash::Hash) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// Antialiased coverage of filled shapes in local coordinates, for display only.
pub fn coverage(subs: &[Sub], b: &BBox, w: usize, h: usize) -> Vec<u8> {
    let t = Affine::translate(-b.min.x, -b.min.y).then(Affine::scale(w as f64 / b.w(), h as f64 / b.h()));
    const SS: usize = 3;
    let r = fill_spans(subs.iter().map(|s| (s, &t)), 1.0 / SS as f64, Axis::H);
    let mut acc = vec![0.0f32; w * h];
    for (i, spans) in r.rows.iter().enumerate() {
        let k = r.first + i as i64;
        let y = k.div_euclid(SS as i64);
        if !(0..h as i64).contains(&y) {
            continue;
        }
        let line = &mut acc[(h - 1 - y as usize) * w..][..w];
        for (a, c) in spans {
            let (a, c) = (a.max(0.0), c.min(w as f64));
            for (x, cell) in line.iter_mut().enumerate().take((c.ceil().max(0.0)) as usize).skip(a as usize) {
                *cell += ((c.min(x as f64 + 1.0) - a.max(x as f64)).max(0.0) / SS as f64) as f32;
            }
        }
    }
    acc.into_iter().map(|v| (v * 255.0).min(255.0) as u8).collect()
}

/// Greyscale as the laser will see it, before dots: dots would shimmer on screen.
fn picture_view(pic: &Picture, a: &Adjust, max: usize) -> ColorImage {
    let curve = tone_curve(pic, a);
    let k = (pic.w.max(pic.h) as f64 / max as f64).max(1.0);
    let (w, h) = (((pic.w as f64 / k) as usize).max(1), ((pic.h as f64 / k) as usize).max(1));
    let img: image::ImageBuffer<image::Luma<u8>, &[u8]> = image::ImageBuffer::from_raw(pic.w as u32, pic.h as u32, &pic.luma[..]).expect("size matches");
    let small = image::imageops::thumbnail(&img, w as u32, h as u32);
    let px = small
        .into_raw()
        .into_iter()
        .map(|v| {
            let v = curve[v as usize];
            let v = if a.tone == Tone::LineArt { if v < a.threshold { 0 } else { 255 } } else { v };
            Color32::from_rgba_unmultiplied(40, 24, 14, 255 - v)
        })
        .collect();
    ColorImage::new([w, h], px)
}

pub fn quad(painter: &Painter, tex: TextureId, c: [Pos2; 4], tint: Color32) {
    // corners in the order: bottom-left, bottom-right, top-right, top-left
    let mut m = Mesh::with_texture(tex);
    for (q, uv) in c.into_iter().zip([pos2(0.0, 1.0), pos2(1.0, 1.0), pos2(1.0, 0.0), pos2(0.0, 0.0)]) {
        m.vertices.push(epaint::Vertex { pos: q, uv, color: tint });
    }
    m.indices = vec![0, 1, 2, 0, 2, 3];
    painter.add(egui::Shape::mesh(m));
}

pub fn polyline(painter: &Painter, map: &Map, q: &Path, t: &Affine, stroke: Stroke) {
    let mut pts: Vec<Pos2> = Vec::with_capacity(q.pts.len().min(4096));
    for v in &q.pts {
        let s = map.to(t.apply(*v));
        // Points closer than a pixel cannot be seen; skipping them keeps huge drawings fluid.
        if pts.last().is_none_or(|l| l.distance_sq(s) > 0.6) {
            pts.push(s);
        }
    }
    if pts.len() < 2 {
        if let Some(q) = pts.first() {
            painter.circle_filled(*q, stroke.width * 0.6, stroke.color);
        }
        return;
    }
    painter.add(if q.closed { egui::Shape::closed_line(pts, stroke) } else { egui::Shape::line(pts, stroke) });
}

impl App {
    pub fn selection_box(&self) -> BBox {
        self.project.objects.iter().filter(|o| self.selection.contains(&o.id)).fold(BBox::EMPTY, |b, o| b.union(&o.tight_bbox()))
    }

    fn pick(&self, q: P, tol: f64) -> Option<u64> {
        let mut best: Option<(bool, f64, u64)> = None;
        for o in self.project.objects.iter().rev().filter(|o| o.visible) {
            if !o.bbox().grow(tol, tol).contains_pt(q) {
                continue;
            }
            let Some(inv) = o.xf.inverse() else { continue };
            let l = inv.apply(q);
            let (edge, inside) = match o.shape.subs() {
                None => (false, o.local_box().contains_pt(l)),
                Some(s) => {
                    let paths = || s.iter().flat_map(|s| s.paths.iter().chain(s.ink.iter().flatten()));
                    let lt = tol / o.xf.det().abs().sqrt().max(1e-9);
                    (paths().any(|e| e.edges().any(|(a, b)| seg_dist(l, a, b) < lt)), paths().any(|e| e.closed && e.contains(l)))
                }
            };
            if !edge && !inside {
                continue;
            }
            // Outline hits win; otherwise the smallest shape under the pointer.
            let b = o.bbox();
            let c = (!edge, b.w() * b.h(), o.id);
            if best.is_none_or(|q| (c.0, c.1) < (q.0, q.1)) {
                best = Some(c);
            }
        }
        best.map(|b| b.2)
    }

    pub fn fit_view(&mut self) {
        self.view.zoom = 0.0;
    }

    /// Draws the bed and handles zoom and pan. Returns the mapping and the interaction response.
    pub fn bed(&mut self, ui: &mut Ui) -> (Map, Response, Painter) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        resp.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Laser bed"));
        let m = &self.settings.machine;
        // Until the user zooms or pans, keep the interesting part filling the window.
        if self.view.zoom <= 0.0 || !self.view.zoom.is_finite() {
            self.auto_view = true;
        }
        if self.auto_view {
            let area = match self.tab {
                Tab::Tests => self.tests.focus_area(),
                _ => None,
            }
            .unwrap_or(BBox::new(p(0.0, 0.0), p(m.bed_w, m.bed_h)));
            let z = ((rect.width() - 80.0) / area.w() as f32).min((rect.height() - 96.0) / area.h() as f32).max(0.05);
            self.view = View { center: area.center() - p(0.0, (6.0 / z) as f64), zoom: z };
        }
        let mut map = Map { rect, view: self.view };
        if resp.hovered() {
            let (mut factor, mut pan) = (1.0f32, Vec2::ZERO);
            ui.input(|i| {
                factor *= i.zoom_delta();
                for e in &i.events {
                    if let egui::Event::MouseWheel { unit, delta, modifiers, .. } = e {
                        if modifiers.command || modifiers.ctrl {
                            continue; // already part of zoom_delta
                        }
                        // Mouse wheels zoom; two fingers on a trackpad pan.
                        match unit {
                            MouseWheelUnit::Point => pan += *delta,
                            _ => factor *= 1.18f32.powf(delta.y),
                        }
                    }
                }
            });
            if factor != 1.0 || pan != Vec2::ZERO {
                self.auto_view = false;
            }
            if let (true, Some(q)) = (factor != 1.0, resp.hover_pos()) {
                let before = map.from(q);
                self.view.zoom = (self.view.zoom * factor).clamp(0.05, 400.0);
                map.view = self.view;
                self.view.center = self.view.center + (before - map.from(q));
            }
            self.view.center = self.view.center - p((pan.x / self.view.zoom) as f64, -(pan.y / self.view.zoom) as f64);
        }
        let space = ui.input(|i| i.key_down(Key::Space));
        if resp.dragged_by(PointerButton::Middle) || resp.dragged_by(PointerButton::Secondary) || (space && resp.dragged()) {
            let d = resp.drag_delta() / self.view.zoom;
            self.view.center = self.view.center - p(d.x as f64, -d.y as f64);
            self.drag = Some(Drag::Pan);
            self.auto_view = false;
        } else if matches!(self.drag, Some(Drag::Pan)) {
            self.drag = None;
        }
        self.view.center = p(self.view.center.x.clamp(-m.bed_w, 2.0 * m.bed_w), self.view.center.y.clamp(-m.bed_h, 2.0 * m.bed_h));
        map.view = self.view;

        let pt = ui.painter_at(rect);
        let dark = ui.visuals().dark_mode;
        pt.rect_filled(rect, 0.0, if dark { Color32::from_rgb(23, 25, 29) } else { Color32::from_rgb(228, 231, 236) });
        let bed = map.rect_of(&BBox::new(p(0.0, 0.0), p(m.bed_w, m.bed_h)));
        // The bed stays light in the dark theme: burn marks have to look like burn marks.
        pt.rect_filled(bed, 3.0, if dark { Color32::from_rgb(214, 211, 204) } else { Color32::WHITE });
        let step = [1.0, 5.0, 10.0, 50.0, 100.0, 500.0].into_iter().find(|s| s * self.view.zoom as f64 >= 9.0).unwrap_or(1000.0);
        let text = FontId::proportional(11.0);
        let ink = if dark { Color32::from_gray(150) } else { Color32::from_gray(110) };
        for (vertical, size) in [(true, m.bed_w), (false, m.bed_h)] {
            for k in 0..=(size / step + 1e-6) as i64 {
                let v = k as f64 * step;
                let major = k % if step == 5.0 || step == 50.0 { 2 } else { 5 } == 0;
                let c = Color32::from_black_alpha(if major { 34 } else { 14 });
                let (a, b) = if vertical { (map.to(p(v, 0.0)), map.to(p(v, m.bed_h))) } else { (map.to(p(0.0, v)), map.to(p(m.bed_w, v))) };
                pt.line_segment([a, b], Stroke::new(1.0, c));
                if major {
                    if vertical {
                        pt.text(a + vec2(0.0, 4.0), Align2::CENTER_TOP, v, text.clone(), ink);
                    } else {
                        pt.text(a - vec2(5.0, 0.0), Align2::RIGHT_CENTER, v, text.clone(), ink);
                    }
                }
            }
        }
        pt.text(pos2(bed.center().x, bed.bottom() + 20.0), Align2::CENTER_TOP, "Front of the machine (mm)", text, ink);
        (map, resp, pt)
    }

    pub fn head_marker(&self, map: &Map, pt: &Painter) {
        let s = self.laser.view();
        if !s.connected() {
            return;
        }
        let q = map.to(self.settings.machine.to_machine(s.wpos()));
        let c = if s.busy() || s.pointer { BAD } else { ACCENT };
        pt.circle_stroke(q, 8.0, Stroke::new(3.5, Color32::WHITE));
        pt.circle_stroke(q, 8.0, Stroke::new(2.0, c));
        for d in [vec2(1.0, 0.0), vec2(0.0, 1.0)] {
            pt.line_segment([q - d * 13.0, q + d * 13.0], Stroke::new(1.5, c));
        }
    }

    pub fn draw_objects(&mut self, map: &Map, pt: &Painter, faded: bool) {
        let ctx = pt.ctx().clone();
        let mut live = std::collections::HashSet::new();
        for o in self.project.objects.iter().filter(|o| o.visible) {
            let Some(st) = self.project.steps.iter().find(|s| s.id == o.step) else { continue };
            live.insert(o.id);
            let screen = map.rect_of(&o.bbox());
            if !screen.expand(4.0).intersects(map.rect) {
                continue;
            }
            let [r, g, b] = st.color;
            let alpha = if !st.enabled || faded { 0.3 } else { 1.0 };
            let color = Color32::from_rgb(r, g, b).gamma_multiply(alpha);
            let lb = o.local_box();
            let key = match &o.shape {
                Shape::Picture(q, a) => hash((Arc::as_ptr(q) as usize, format!("{a:?}"))),
                Shape::Vector(s) | Shape::Text(_, s) if st.kind.is_raster() => hash(Arc::as_ptr(s) as usize),
                _ => 0,
            };
            if key != 0 && lb.w() > 0.0 && lb.h() > 0.0 {
                let fresh = self.textures.get(&o.id).is_some_and(|t| t.key == key);
                if !fresh {
                    let img = match &o.shape {
                        Shape::Picture(q, a) => picture_view(q, a, 1400),
                        Shape::Vector(s) | Shape::Text(_, s) => {
                            let mm = (lb.w() * o.xf.scale_x()).max(lb.h() * o.xf.scale_y());
                            let k = (mm * 10.0).clamp(48.0, 1200.0) / lb.w().max(lb.h());
                            let (w, h) = (((lb.w() * k) as usize).max(2), ((lb.h() * k) as usize).max(2));
                            ColorImage::new([w, h], coverage(s, &lb, w, h).into_iter().map(Color32::from_white_alpha).collect())
                        }
                    };
                    let tex = ctx.load_texture(format!("obj{}", o.id), img, TextureOptions::LINEAR);
                    self.textures.insert(o.id, Tex { key, tex });
                }
                let tint = if o.is_picture() { Color32::from_white_alpha((255.0 * alpha) as u8) } else { color.gamma_multiply(0.75) };
                quad(pt, self.textures[&o.id].tex.id(), o.corners().map(|c| map.to(c)), tint);
            }
            if let Some(subs) = o.shape.subs() {
                let raster = st.kind.is_raster();
                for s in subs.iter().filter(|_| !raster) {
                    for q in &s.paths {
                        polyline(pt, map, q, &o.xf, Stroke::new(1.6, color));
                    }
                }
                // Filled shapes are drawn as a picture. Only close up does that need crisp edges, and those are drawn
                // edge by edge: joined lines grow long spikes at the sharp corners of small letters.
                if raster && self.view.zoom > 6.0 {
                    for q in subs.iter().flat_map(|s| s.fill_paths()) {
                        for (a, b) in q.edges() {
                            let (a, b) = (map.to(o.xf.apply(a)), map.to(o.xf.apply(b)));
                            if map.rect.intersects(Rect::from_two_pos(a, b)) {
                                pt.line_segment([a, b], Stroke::new(0.8, color));
                            }
                        }
                    }
                }
            }
        }
        self.textures.retain(|k, _| live.contains(k));
    }

    pub fn design_canvas(&mut self, ui: &mut Ui) {
        let (map, resp, pt) = self.bed(ui);
        if let (Some(s), true) = (self.sheet(), self.project.objects.iter().any(|o| o.group != 0)) {
            let (r, wood) = (map.rect_of(&s), Color32::from_rgb(196, 146, 84));
            pt.rect(r, 0.0, wood.gamma_multiply(0.16), Stroke::new(1.2, wood), StrokeKind::Middle);
            pt.text(r.right_top() + vec2(0.0, -4.0), Align2::RIGHT_BOTTOM, "Your material", FontId::proportional(12.0), wood);
        }
        self.draw_objects(&map, &pt, false);
        self.ghost(&map, &pt);
        let sb = self.selection_box();
        let zoom = self.view.zoom as f64;
        let handles: Vec<(f64, f64, Pos2)> = if sb.is_empty() || (sb.w() < 1e-9 && sb.h() < 1e-9) {
            vec![]
        } else {
            let r = map.rect_of(&sb).expand(5.0);
            [(-1., -1.), (0., -1.), (1., -1.), (1., 0.), (1., 1.), (0., 1.), (-1., 1.), (-1., 0.)]
                .into_iter()
                .filter(|h: &(f64, f64)| (h.0 == 0.0 || sb.w() > 1e-6) && (h.1 == 0.0 || sb.h() > 1e-6))
                .map(|(x, y)| (x, y, r.center() + vec2(x as f32 * r.width() / 2.0, -y as f32 * r.height() / 2.0)))
                .collect()
        };
        let knob = (!handles.is_empty()).then(|| map.rect_of(&sb).expand(5.0).center_top() - vec2(0.0, 26.0));
        let hover = resp.hover_pos();
        let over_handle = |q: Pos2| handles.iter().find(|h| h.2.distance(q) < 9.0).copied();
        let over_knob = |q: Pos2| knob.is_some_and(|k| k.distance(q) < 11.0);

        if let Some(q) = hover {
            if over_knob(q) {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            } else if let Some((x, y, _)) = over_handle(q) {
                ui.ctx().set_cursor_icon(match (x * y, x) {
                    (0.0, 0.0) => CursorIcon::ResizeVertical,
                    (0.0, _) => CursorIcon::ResizeHorizontal,
                    (k, _) if k > 0.0 => CursorIcon::ResizeNeSw,
                    _ => CursorIcon::ResizeNwSe,
                });
            }
        }
        let (shift, free, alone) = ui.input(|i| (i.modifiers.shift, i.modifiers.command, i.modifiers.alt));
        let space = ui.input(|i| i.key_down(Key::Space));
        let snapshot = |s: &Self| s.project.objects.iter().filter(|o| s.selection.contains(&o.id)).map(|o| (o.id, o.xf)).collect::<Vec<_>>();

        if resp.clicked() && !self.click_to_move {
            if let Some(q) = resp.interact_pointer_pos() {
                match self.pick(map.from(q), 6.0 / zoom) {
                    Some(id) => {
                        let ids = if alone { vec![id] } else { self.mates(id) };
                        if !shift {
                            self.selection = ids;
                        } else if self.selection.contains(&id) {
                            self.selection.retain(|s| !ids.contains(s));
                        } else {
                            self.selection.extend(ids);
                        }
                    }
                    None => self.selection.clear(),
                }
            }
        }
        if resp.clicked() && self.click_to_move {
            if let Some(q) = resp.interact_pointer_pos() {
                self.go_to(map.from(q));
            }
        }
        if resp.drag_started_by(PointerButton::Primary) && !space {
            if let Some(q) = ui.input(|i| i.pointer.press_origin()) {
                let w = map.from(q);
                self.drag = Some(if over_knob(q) {
                    let c = sb.center();
                    Drag::Rotate { orig: snapshot(self), center: c, start: (w.y - c.y).atan2(w.x - c.x) }
                } else if let Some((hx, hy, _)) = over_handle(q) {
                    Drag::Scale { hx, hy, orig: snapshot(self), bbox: sb }
                } else {
                    let hit = self.pick(w, 6.0 / zoom);
                    if !alone {
                        self.select_whole_pieces();
                    }
                    let sb = self.selection_box();
                    let inside = !alone && !sb.is_empty() && sb.contains_pt(w) && hit.is_none_or(|h| self.selection.contains(&h));
                    match hit {
                        _ if inside => Drag::Move { from: w, orig: snapshot(self), bbox: sb, moved: false },
                        Some(id) => {
                            if alone {
                                self.selection = vec![id];
                            } else if !self.selection.contains(&id) {
                                if !shift {
                                    self.selection.clear();
                                }
                                self.selection.extend(self.mates(id));
                            }
                            Drag::Move { from: w, orig: snapshot(self), bbox: self.selection_box(), moved: false }
                        }
                        None => Drag::Marquee(w),
                    }
                });
            }
        }
        if let (Some(q), true) = (resp.interact_pointer_pos(), resp.dragged_by(PointerButton::Primary)) {
            let w = map.from(q);
            self.drag_to(w, shift, free, zoom, &map, &pt);
        }
        if resp.drag_stopped() {
            if let (Some(Drag::Marquee(a)), Some(q)) = (&self.drag, resp.interact_pointer_pos()) {
                let b = BBox::new(*a, map.from(q));
                let hits: Vec<u64> = self.project.objects.iter().filter(|o| o.visible && b.contains(&o.tight_bbox())).map(|o| o.id).collect();
                if !shift {
                    self.selection.clear();
                }
                for h in hits.into_iter().flat_map(|h| self.mates(h)).collect::<Vec<_>>() {
                    if !self.selection.contains(&h) {
                        self.selection.push(h);
                    }
                }
            }
            if matches!(self.drag, Some(Drag::Move { .. })) && !self.loose_engraving {
                let ids = self.selection.clone();
                self.reattach(Some(&ids));
            }
            self.drag = None;
        }

        let sb = self.selection_box();
        if !sb.is_empty() {
            let r = map.rect_of(&sb).expand(5.0);
            pt.rect_stroke(r, 0.0, Stroke::new(1.2, ACCENT), StrokeKind::Middle);
            if !matches!(self.drag, Some(Drag::Move { .. })) {
                let top = r.center_top();
                pt.line_segment([top, top - vec2(0.0, 26.0)], Stroke::new(1.2, ACCENT));
                pt.circle(top - vec2(0.0, 26.0), 6.5, Color32::WHITE, Stroke::new(2.0, ACCENT));
                for (x, y, _) in &handles {
                    let c = r.center() + vec2(*x as f32 * r.width() / 2.0, -*y as f32 * r.height() / 2.0);
                    pt.rect(Rect::from_center_size(c, Vec2::splat(10.0)), 2.5, Color32::WHITE, Stroke::new(1.8, ACCENT), StrokeKind::Middle);
                }
            }
            if self.drag.is_some() {
                let t = format!("{:.1} × {:.1} mm   at {:.1}, {:.1}", sb.w(), sb.h(), sb.min.x, sb.min.y);
                let g = pt.layout_no_wrap(t, FontId::proportional(13.0), Color32::WHITE);
                let at = pos2(r.center().x - g.size().x / 2.0, (r.bottom() + 12.0).min(map.rect.bottom() - 28.0));
                pt.rect_filled(Rect::from_min_size(at, g.size()).expand2(vec2(8.0, 4.0)), 6.0, Color32::from_rgb(40, 43, 50));
                pt.galley(at, g, Color32::WHITE);
            }
        }
        self.head_marker(&map, &pt);
        if self.project.objects.is_empty() {
            self.empty_state(ui, map.rect);
        }
    }

    /// With "from the laser head" placement, show where the job will really land.
    pub fn ghost(&self, map: &Map, pt: &Painter) {
        if self.settings.placement != Placement::Head || self.job.is_empty() || !self.laser.view().connected() {
            return;
        }
        let d = self.shift();
        let pts: Vec<Pos2> = self.job.hull.iter().map(|q| map.to(*q + d)).collect();
        if pts.len() > 1 {
            pt.extend(egui::Shape::dashed_line(&pts.iter().copied().chain([pts[0]]).collect::<Vec<_>>(), Stroke::new(1.8, GOOD), 7.0, 5.0));
            let top = pts.iter().fold(pts[0], |a, b| if b.y < a.y { *b } else { a });
            pt.text(top - vec2(0.0, 5.0), Align2::CENTER_BOTTOM, "Will burn here", FontId::proportional(12.0), GOOD);
        }
    }

    fn drag_to(&mut self, w: P, shift: bool, free: bool, zoom: f64, map: &Map, pt: &Painter) {
        let set = |s: &mut Project, orig: &[(u64, Affine)], t: Affine| {
            for (id, xf) in orig {
                if let Some(o) = s.get_mut(*id) {
                    let n = xf.then(t);
                    if n.is_finite() && n.det().abs() > 1e-9 {
                        o.xf = n;
                    }
                }
            }
        };
        match &mut self.drag {
            Some(Drag::Marquee(a)) => {
                let r = map.rect_of(&BBox::new(*a, w));
                pt.rect(r, 2.0, ACCENT.gamma_multiply(0.12), Stroke::new(1.0, ACCENT), StrokeKind::Middle);
            }
            Some(Drag::Move { from, orig, bbox, moved }) => {
                let mut d = w - *from;
                if shift {
                    if d.x.abs() > d.y.abs() { d.y = 0.0 } else { d.x = 0.0 }
                }
                if !*moved && d.x.hypot(d.y) * zoom < 3.0 {
                    return;
                }
                *moved = true;
                if !free {
                    // Snap edges and centres to the bed and to other objects.
                    let m = &self.settings.machine;
                    let ids: Vec<u64> = orig.iter().map(|o| o.0).collect();
                    let (mut xs, mut ys) = (vec![0.0, m.bed_w / 2.0, m.bed_w], vec![0.0, m.bed_h / 2.0, m.bed_h]);
                    for o in self.project.objects.iter().filter(|o| o.visible && !ids.contains(&o.id)).take(200) {
                        let b = o.bbox();
                        xs.extend([b.min.x, b.center().x, b.max.x]);
                        ys.extend([b.min.y, b.center().y, b.max.y]);
                    }
                    let b = bbox.translated(d);
                    let snap = |mine: [f64; 3], to: &[f64]| {
                        mine.iter().flat_map(|a| to.iter().map(move |t| (t - a, *t))).filter(|q| q.0.abs() * zoom < 6.0).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
                    };
                    let guide = Stroke::new(1.0, Color32::from_rgb(220, 40, 160));
                    if let Some((k, at)) = snap([b.min.x, b.center().x, b.max.x], &xs) {
                        d.x += k;
                        let x = map.to(p(at, 0.0)).x;
                        pt.line_segment([pos2(x, map.rect.top()), pos2(x, map.rect.bottom())], guide);
                    }
                    if let Some((k, at)) = snap([b.min.y, b.center().y, b.max.y], &ys) {
                        d.y += k;
                        let y = map.to(p(0.0, at)).y;
                        pt.line_segment([pos2(map.rect.left(), y), pos2(map.rect.right(), y)], guide);
                    }
                }
                let o = std::mem::take(orig);
                set(&mut self.project, &o, Affine::translate(d.x, d.y));
                if let Some(Drag::Move { orig, .. }) = &mut self.drag {
                    *orig = o;
                }
            }
            Some(Drag::Scale { hx, hy, orig, bbox }) => {
                let (hx, hy, b) = (*hx, *hy, *bbox);
                let fix = p(if hx > 0.0 { b.min.x } else { b.max.x }, if hy > 0.0 { b.min.y } else { b.max.y });
                let f = |h: f64, at: f64, fix: f64, size: f64| if h == 0.0 || size < 1e-9 { 1.0 } else { ((at - fix) * h / size).max(0.5 / size.max(0.5)) };
                let (mut sx, mut sy) = (f(hx, w.x, fix.x, b.w()), f(hy, w.y, fix.y, b.h()));
                if hx != 0.0 && hy != 0.0 && !shift {
                    let k = sx.max(sy);
                    (sx, sy) = (k, k);
                }
                let o = orig.clone();
                set(&mut self.project, &o, Affine::scale(sx, sy).around(fix));
            }
            Some(Drag::Rotate { orig, center, start }) => {
                let (c, o) = (*center, orig.clone());
                let mut a = (w.y - c.y).atan2(w.x - c.x) - *start;
                let step = if free { 0.1f64 } else if shift { 15.0 } else { 1.0 }.to_radians();
                a = (a / step).round() * step;
                set(&mut self.project, &o, Affine::rotate(a).around(c));
            }
            _ => {}
        }
    }
}
