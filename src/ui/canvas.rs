//! The bed view: drawing, selecting, moving and resizing.
use super::theme::*;
use super::*;
use crate::designer::{Art, Snap, Targets};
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
    /// The artwork with everything on it
    Art { from: P, orig: Art },
    Guide(usize),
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

/// A small dark label.
fn tag(pt: &Painter, at: Pos2, text: &str) {
    let g = pt.layout_no_wrap(text.into(), FontId::proportional(12.0), Color32::WHITE);
    let r = Rect::from_min_size(at, g.size());
    let r = r.translate((pt.clip_rect().max - r.max - vec2(8.0, 8.0)).min(Vec2::ZERO));
    pt.rect_filled(r.expand2(vec2(6.0, 3.0)), 5.0, Color32::from_rgb(170, 30, 125));
    pt.galley(r.min, g, Color32::WHITE);
}

/// The lines something has snapped to, or the equal gaps, for something that now lies at `b`.
fn show_snaps(s: &[Option<Snap>; 2], b: &BBox, map: &Map, pt: &Painter) {
    let line = Stroke::new(1.0, Color32::from_rgb(220, 40, 160));
    for (upright, s) in [(true, &s[0]), (false, &s[1])].into_iter().filter_map(|(u, s)| Some((u, s.as_ref()?))) {
        let r = map.rect;
        if s.gaps.is_empty() {
            let q = map.to(p(s.at, s.at));
            let (a, z, at) = if upright { (pos2(q.x, r.top()), pos2(q.x, r.bottom()), pos2(q.x + 10.0, r.top() + 10.0)) } else { (pos2(r.left(), q.y), pos2(r.right(), q.y), pos2(r.left() + 12.0, q.y + 8.0)) };
            pt.line_segment([a, z], line);
            tag(pt, at, s.label);
            continue;
        }
        let mid = b.center();
        for (from, to) in &s.gaps {
            let (a, z) = if upright { (map.to(p(*from, mid.y)), map.to(p(*to, mid.y))) } else { (map.to(p(mid.x, *from)), map.to(p(mid.x, *to))) };
            let side = if upright { vec2(0.0, 5.0) } else { vec2(5.0, 0.0) };
            pt.line_segment([a, z], line);
            pt.line_segment([a - side, a + side], line);
            pt.line_segment([z - side, z + side], line);
        }
        let (from, to) = s.gaps[0];
        let c = if upright { map.to(p((from + to) / 2.0, mid.y)) + vec2(-18.0, 10.0) } else { map.to(p(mid.x, (from + to) / 2.0)) + vec2(12.0, -8.0) };
        tag(pt, c, &format!("{:.1} mm", to - from));
    }
}

impl App {
    pub fn selection_box(&self) -> BBox {
        self.project.objects.iter().filter(|o| self.selection.contains(&o.id)).fold(BBox::EMPTY, |b, o| b.union(&o.tight_bbox()))
    }

    fn pick(&self, q: P, tol: f64) -> Option<u64> {
        let mut best: Option<(bool, f64, u64)> = None;
        for o in self.project.objects.iter().rev().filter(|o| o.visible && !o.locked) {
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
        self.near_art = false;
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
                _ => self.project.art.filter(|_| self.near_art).map(|a| a.bbox()),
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
        let zero = self.zero();
        for (vertical, size, zero) in [(true, m.bed_w, zero.x), (false, m.bed_h, zero.y)] {
            for k in (-zero / step - 1e-6).ceil() as i64..=((size - zero) / step + 1e-6).floor() as i64 {
                let (n, v) = (k as f64 * step, k as f64 * step + zero);
                let major = k % if step == 5.0 || step == 50.0 { 2 } else { 5 } == 0;
                let c = Color32::from_black_alpha(if major { 34 } else { 14 });
                let (a, b) = if vertical { (map.to(p(v, 0.0)), map.to(p(v, m.bed_h))) } else { (map.to(p(0.0, v)), map.to(p(m.bed_w, v))) };
                pt.line_segment([a, b], Stroke::new(1.0, c));
                if major {
                    if vertical {
                        pt.text(a + vec2(0.0, 4.0), Align2::CENTER_TOP, n, text.clone(), ink);
                    } else {
                        pt.text(a - vec2(5.0, 0.0), Align2::RIGHT_CENTER, n, text.clone(), ink);
                    }
                }
            }
        }
        if zero != p(0.0, 0.0) {
            let (c, line) = (map.to(zero), Stroke::new(1.0, GOOD));
            pt.line_segment([pos2(c.x, bed.top()), pos2(c.x, bed.bottom())], line);
            pt.line_segment([pos2(bed.left(), c.y), pos2(bed.right(), c.y)], line);
            pt.circle_filled(c, 3.5, GOOD);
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
        let tab = self.draw_art(&map, &pt);
        self.draw_objects(&map, &pt, false);
        self.draw_guides(&map, &pt);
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
        let over_tab = |q: Pos2| tab.is_some_and(|t| t.contains(q));
        let over_knob = |q: Pos2| knob.is_some_and(|k| k.distance(q) < 11.0);

        if let Some(q) = hover.filter(|_| !self.click_to_move) {
            let guide = self.guide_at(&map, q).filter(|_| self.pick(map.from(q), 6.0 / zoom).is_none() && over_handle(q).is_none());
            if let Some(i) = guide {
                ui.ctx().set_cursor_icon(if self.project.guides[i].upright { CursorIcon::ResizeHorizontal } else { CursorIcon::ResizeVertical });
            } else if over_tab(q) {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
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
        let snapshot = |s: &Self| s.project.objects.iter().filter(|o| s.selection.contains(&o.id) && !o.locked).map(|o| (o.id, o.xf)).collect::<Vec<_>>();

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
                let (q, tenth) = (map.from(q), |v: f64| (v * 10.0).round() / 10.0);
                self.move_to(p(tenth(q.x), tenth(q.y)));
            }
        }
        // While pointing out places, nothing on the bed can be moved by accident.
        if resp.drag_started_by(PointerButton::Primary) && !space && !self.click_to_move {
            if let Some(q) = ui.input(|i| i.pointer.press_origin()) {
                let w = map.from(q);
                self.drag = Some(if over_knob(q) {
                    let c = sb.center();
                    Drag::Rotate { orig: snapshot(self), center: c, start: (w.y - c.y).atan2(w.x - c.x) }
                } else if let Some((hx, hy, _)) = over_handle(q) {
                    Drag::Scale { hx, hy, orig: snapshot(self), bbox: sb }
                } else {
                    let hit = self.pick(w, 6.0 / zoom);
                    let guide = self.guide_at(&map, q).filter(|_| hit.is_none());
                    if !alone {
                        self.select_whole_pieces();
                    }
                    let sb = self.selection_box();
                    let inside = !alone && !sb.is_empty() && sb.contains_pt(w) && hit.is_none_or(|h| self.selection.contains(&h));
                    match hit {
                        _ if over_tab(q) && self.project.art.is_some() => Drag::Art { from: w, orig: self.project.art.unwrap_or_default() },
                        _ if guide.is_some() => Drag::Guide(guide.unwrap_or(0)),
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
                let hits: Vec<u64> = self.project.objects.iter().filter(|o| o.visible && !o.locked && b.contains(&o.tight_bbox())).map(|o| o.id).collect();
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
            if let Some(Drag::Guide(i)) = self.drag {
                // Dragged off the bed: gone.
                let m = &self.settings.machine;
                if self.project.guides.get(i).is_some_and(|g| !(-1.0..=if g.upright { m.bed_w } else { m.bed_h } + 1.0).contains(&g.at)) {
                    self.project.guides.remove(i);
                }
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
        self.drag_clip(ui, &map, &pt);
        if self.click_to_move {
            self.aim(ui, &map, &pt, hover);
        } else if self.project.objects.is_empty() && self.project.art.is_none() {
            self.empty_state(ui, map.rect);
        }
    }

    /// Where a click would send the head.
    fn aim(&self, ui: &Ui, map: &Map, pt: &Painter, hover: Option<Pos2>) {
        let label = |at: Pos2, align: Align2, text: String| {
            let g = pt.layout_no_wrap(text, FontId::proportional(13.0), Color32::WHITE);
            let r = align.anchor_size(at, g.size());
            pt.rect_filled(r.expand2(vec2(8.0, 4.0)), 6.0, Color32::from_rgb(40, 43, 50));
            pt.galley(r.min, g, Color32::WHITE);
        };
        label(map.rect.center_bottom() - vec2(0.0, 10.0), Align2::CENTER_BOTTOM, "Click where the laser head should go. Press Esc when you are done.".into());
        let m = &self.settings.machine;
        let Some((at, q)) = hover.map(|h| (h, map.from(h))) else { return };
        if BBox::new(p(0.0, 0.0), p(m.bed_w, m.bed_h)).contains_pt(q) {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            let q = q - self.zero();
            label(at + vec2(18.0, 18.0), Align2::LEFT_TOP, format!("X {:.1}   Y {:.1}", q.x, q.y));
        } else {
            ui.ctx().set_cursor_icon(CursorIcon::NotAllowed);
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
                if self.settings.snap != free {
                    let ids: Vec<u64> = orig.iter().map(|o| o.0).collect();
                    let (bbox, b) = (*bbox, bbox.translated(d));
                    let t = self.targets(&ids, &b);
                    let tol = 6.0 / zoom;
                    let s = [t[0].snap_box(b.min.x, b.max.x, tol), t[1].snap_box(b.min.y, b.max.y, tol)];
                    d = d + p(s[0].as_ref().map_or(0.0, |s| s.by), s[1].as_ref().map_or(0.0, |s| s.by));
                    show_snaps(&s, &bbox.translated(d), map, pt);
                }
                let Some(Drag::Move { orig, .. }) = &mut self.drag else { return };
                let o = std::mem::take(orig);
                set(&mut self.project, &o, Affine::translate(d.x, d.y));
                if let Some(Drag::Move { orig, .. }) = &mut self.drag {
                    *orig = o;
                }
            }
            Some(Drag::Scale { hx, hy, orig, bbox }) => {
                let (hx, hy, b) = (*hx, *hy, *bbox);
                let c = b.center();
                let side = |h: f64, lo: f64, mid: f64, hi: f64| if h > 0.0 { lo } else if h < 0.0 { hi } else { mid };
                let fix = p(side(hx, b.min.x, c.x, b.max.x), side(hy, b.min.y, c.y, b.max.y));
                let f = |h: f64, at: f64, fix: f64, size: f64| if h == 0.0 || size < 1e-9 { 1.0 } else { ((at - fix) * h / size).max(0.5 / size.max(0.5)) };
                let (mut sx, mut sy) = (f(hx, w.x, fix.x, b.w()), f(hy, w.y, fix.y, b.h()));
                let ratio = self.settings.keep_ratio != shift;
                if self.settings.snap != free {
                    // The edge that is dragged snaps, too. With a fixed ratio only one of them can lead.
                    let ids: Vec<u64> = orig.iter().map(|o| o.0).collect();
                    let t = self.targets(&ids, &b);
                    let leads = |h: f64, mine: f64, other: f64| h != 0.0 && (!ratio || mine >= other);
                    let (lx, ly) = (leads(hx, sx, if hy == 0.0 { 0.0 } else { sy }), leads(hy, sy, if hx == 0.0 { 0.0 } else { sx }));
                    let s = [t[0].snap(&[w.x], 6.0 / zoom).filter(|_| lx), t[1].snap(&[w.y], 6.0 / zoom).filter(|_| ly)];
                    if let Some(q) = &s[0] {
                        sx = f(hx, q.at, fix.x, b.w());
                    }
                    if let Some(q) = &s[1] {
                        sy = f(hy, q.at, fix.y, b.h());
                    }
                    show_snaps(&s, &b, map, pt);
                }
                let Some(Drag::Scale { orig, .. }) = &self.drag else { return };
                if ratio {
                    // On a side handle only one direction follows the mouse; the other goes along with it.
                    let k = if hx == 0.0 { sy } else if hy == 0.0 { sx } else { sx.max(sy) };
                    (sx, sy) = (k, k);
                }
                let o = orig.clone();
                set(&mut self.project, &o, Affine::scale(sx, sy).around(fix));
            }
            Some(Drag::Art { from, orig }) => {
                let (mut a, d) = (*orig, w - *from);
                let (bw, bh) = (self.settings.machine.bed_w, self.settings.machine.bed_h);
                (a.x, a.y) = (a.x + d.x, a.y + d.y);
                if self.settings.snap != free {
                    let on_bed = |size: f64| Targets { lines: vec![(0.0, "Edge of the bed"), (size / 2.0, "Middle of the bed"), (size, "Edge of the bed")], others: vec![] };
                    let s = [on_bed(bw).snap_box(a.x, a.x + a.w, 6.0 / zoom), on_bed(bh).snap_box(a.y, a.y + a.h, 6.0 / zoom)];
                    a.x += s[0].as_ref().map_or(0.0, |s| s.by);
                    a.y += s[1].as_ref().map_or(0.0, |s| s.by);
                    show_snaps(&s, &a.bbox(), map, pt);
                }
                (a.x, a.y) = (a.x.clamp(0.0, (bw - a.w).max(0.0)), a.y.clamp(0.0, (bh - a.h).max(0.0)));
                self.project.set_art(a);
            }
            Some(Drag::Guide(i)) => {
                let i = *i;
                let Some(up) = self.project.guides.get(i).map(|g| g.upright) else { return };
                let mut at = if up { w.x } else { w.y };
                let mut lines = self.targets(&[], &BBox::EMPTY);
                let t = &mut lines[!up as usize];
                t.lines.retain(|l| l.1 != "Guide");
                let snap = if self.settings.snap != free { t.snap(&[at], 6.0 / zoom) } else { None };
                at = snap.as_ref().map_or((at * 10.0).round() / 10.0, |s| s.at);
                self.project.guides[i].at = at;
                let from = self.project.art.map_or(self.zero(), |a| p(a.x, a.y));
                tag(pt, map.to(w) + vec2(14.0, 14.0), &format!("{:.1} mm", at - if up { from.x } else { from.y }));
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
