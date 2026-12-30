//! Look and feel: colours, spacing, and a handful of reusable widgets.
use egui::*;

pub const ACCENT: Color32 = Color32::from_rgb(234, 96, 24);
pub const GOOD: Color32 = Color32::from_rgb(30, 142, 88);
pub const BAD: Color32 = Color32::from_rgb(208, 48, 48);
pub const HEART: Color32 = Color32::from_rgb(200, 40, 92);
pub const WARN: Color32 = Color32::from_rgb(200, 130, 10);

pub fn apply(ctx: &Context, dark: bool) {
    ctx.set_theme(if dark { Theme::Dark } else { Theme::Light });
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(10.0, 6.0);
        s.spacing.interact_size = vec2(40.0, 28.0);
        s.spacing.slider_width = 116.0;
        s.spacing.combo_width = 150.0;
        s.spacing.icon_width = 18.0;
        s.interaction.tooltip_delay = 0.35;
        s.interaction.selectable_labels = false;
        s.animation_time = 0.08;
        for (t, z) in [(TextStyle::Body, 14.5), (TextStyle::Button, 14.5), (TextStyle::Small, 12.0), (TextStyle::Heading, 19.0), (TextStyle::Monospace, 12.5)] {
            if let Some(f) = s.text_styles.get_mut(&t) {
                f.size = z;
            }
        }
        let v = &mut s.visuals;
        let r = CornerRadius::same(7);
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = r;
            w.expansion = 0.0;
        }
        v.window_corner_radius = CornerRadius::same(12);
        v.menu_corner_radius = CornerRadius::same(9);
        v.selection.bg_fill = if v.dark_mode { Color32::from_rgb(140, 62, 22) } else { Color32::from_rgb(255, 214, 190) };
        v.selection.stroke = Stroke::new(1.0, if v.dark_mode { Color32::WHITE } else { Color32::from_rgb(150, 55, 8) });
        v.slider_trailing_fill = true;
        if v.dark_mode {
            v.panel_fill = Color32::from_rgb(30, 32, 37);
            v.window_fill = Color32::from_rgb(38, 41, 47);
            v.extreme_bg_color = Color32::from_rgb(20, 22, 26);
            v.widgets.inactive.weak_bg_fill = Color32::from_rgb(52, 56, 64);
            v.widgets.inactive.bg_fill = Color32::from_rgb(62, 67, 76);
            v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(222, 225, 230);
            v.widgets.inactive.fg_stroke.color = Color32::from_rgb(232, 234, 238);
        } else {
            v.panel_fill = Color32::from_rgb(250, 250, 251);
            v.window_fill = Color32::WHITE;
            v.extreme_bg_color = Color32::WHITE;
            v.text_edit_bg_color = Some(Color32::from_rgb(240, 242, 245));
            v.widgets.inactive.weak_bg_fill = Color32::from_rgb(234, 236, 240);
            v.widgets.inactive.bg_fill = Color32::from_rgb(214, 218, 225);
            v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(44, 48, 56);
            v.widgets.inactive.fg_stroke.color = Color32::from_rgb(36, 40, 48);
            v.weak_text_color = Some(Color32::from_rgb(98, 104, 116));
        }
    });
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    New,
    Open,
    Save,
    Undo,
    Redo,
    Import,
    Text,
    Rect,
    Circle,
    Trash,
    Copy,
    RotL,
    FlipH,
    FlipV,
    Fit,
    Gear,
    Play,
    Pause,
    Stop,
    Frame,
    Up,
    Down,
    Left,
    Right,
    Home,
    Dot,
    Designs,
    Clipart,
    Split,
    Merge,
    Center,
    Designer,
    Lock,
    Unlock,
    AlignL,
    AlignC,
    AlignR,
    AlignT,
    AlignM,
    AlignB,
    ShareH,
    ShareV,
    Heart,
}

impl Icon {
    /// Polylines on a 24 × 24 grid.
    fn strokes(self) -> &'static [&'static [(i8, i8)]] {
        use Icon::*;
        match self {
            New => &[&[(6, 3), (14, 3), (19, 8), (19, 21), (6, 21), (6, 3)], &[(14, 3), (14, 8), (19, 8)]],
            Open => &[&[(3, 19), (3, 5), (9, 5), (11, 8), (19, 8), (19, 11)], &[(3, 19), (6, 11), (22, 11), (19, 19), (3, 19)]],
            Save => &[&[(4, 4), (17, 4), (20, 7), (20, 20), (4, 20), (4, 4)], &[(8, 4), (8, 9), (15, 9), (15, 4)], &[(7, 20), (7, 13), (17, 13), (17, 20)]],
            Undo => &[&[(8, 4), (3, 9), (8, 14)], &[(3, 9), (15, 9), (20, 12), (20, 17), (15, 20), (9, 20)]],
            Redo => &[&[(16, 4), (21, 9), (16, 14)], &[(21, 9), (9, 9), (4, 12), (4, 17), (9, 20), (15, 20)]],
            Import => &[&[(12, 3), (12, 15)], &[(7, 10), (12, 15), (17, 10)], &[(4, 16), (4, 20), (20, 20), (20, 16)]],
            Text => &[&[(5, 8), (5, 4), (19, 4), (19, 8)], &[(12, 4), (12, 20)], &[(9, 20), (15, 20)]],
            Rect => &[&[(4, 6), (20, 6), (20, 18), (4, 18), (4, 6)]],
            Circle => &[&[(12, 4), (16, 5), (19, 8), (20, 12), (19, 16), (16, 19), (12, 20), (8, 19), (5, 16), (4, 12), (5, 8), (8, 5), (12, 4)]],
            Trash => &[&[(4, 6), (20, 6)], &[(9, 6), (9, 3), (15, 3), (15, 6)], &[(6, 6), (7, 21), (17, 21), (18, 6)], &[(10, 10), (10, 17)], &[(14, 10), (14, 17)]],
            Copy => &[&[(8, 8), (20, 8), (20, 20), (8, 20), (8, 8)], &[(16, 8), (16, 4), (4, 4), (4, 16), (8, 16)]],
            RotL => &[&[(4, 4), (4, 10), (10, 10)], &[(4, 10), (7, 6), (12, 4), (17, 6), (20, 11), (18, 17), (13, 20), (8, 19)]],
            FlipH => &[&[(12, 3), (12, 21)], &[(9, 7), (9, 17), (3, 17), (9, 7)], &[(15, 7), (15, 17), (21, 17), (15, 7)]],
            FlipV => &[&[(3, 12), (21, 12)], &[(7, 9), (17, 9), (17, 3), (7, 9)], &[(7, 15), (17, 15), (17, 21), (7, 15)]],
            Fit => &[&[(3, 8), (3, 3), (8, 3)], &[(16, 3), (21, 3), (21, 8)], &[(21, 16), (21, 21), (16, 21)], &[(8, 21), (3, 21), (3, 16)]],
            Gear => &[&[(4, 7), (20, 7)], &[(4, 12), (20, 12)], &[(4, 17), (20, 17)], &[(8, 5), (8, 9)], &[(15, 10), (15, 14)], &[(10, 15), (10, 19)]],
            Play => &[&[(7, 4), (19, 12), (7, 20), (7, 4)]],
            Pause => &[&[(8, 5), (8, 19)], &[(16, 5), (16, 19)]],
            Stop => &[&[(6, 6), (18, 6), (18, 18), (6, 18), (6, 6)]],
            Frame => &[&[(4, 4), (8, 4)], &[(11, 4), (15, 4)], &[(18, 4), (20, 4), (20, 7)], &[(20, 10), (20, 14)], &[(20, 17), (20, 20), (17, 20)], &[(13, 20), (9, 20)], &[(6, 20), (4, 20), (4, 17)], &[(4, 13), (4, 8)]],
            Up => &[&[(6, 14), (12, 8), (18, 14)]],
            Down => &[&[(6, 10), (12, 16), (18, 10)]],
            Left => &[&[(14, 6), (8, 12), (14, 18)]],
            Right => &[&[(10, 6), (16, 12), (10, 18)]],
            Home => &[&[(3, 12), (12, 4), (21, 12)], &[(6, 10), (6, 20), (18, 20), (18, 10)]],
            Dot => &[&[(12, 2), (12, 8)], &[(12, 16), (12, 22)], &[(2, 12), (8, 12)], &[(16, 12), (22, 12)], &[(11, 11), (13, 11), (13, 13), (11, 13), (11, 11)]],
            Designs => &[&[(4, 4), (10, 4), (10, 10), (4, 10), (4, 4)], &[(14, 4), (20, 4), (20, 10), (14, 10), (14, 4)], &[(4, 14), (10, 14), (10, 20), (4, 20), (4, 14)], &[(17, 13), (18, 16), (21, 17), (18, 18), (17, 21), (16, 18), (13, 17), (16, 16), (17, 13)]],
            Clipart => &[&[(4, 20), (9, 14), (14, 10), (20, 4)], &[(9, 14), (5, 12), (4, 7), (8, 9), (9, 14)], &[(14, 10), (11, 7), (11, 3), (15, 5), (14, 10)], &[(9, 14), (13, 18), (18, 18), (15, 14), (9, 14)], &[(14, 10), (17, 13), (21, 12), (19, 9), (14, 10)]],
            Split => &[&[(3, 5), (9, 5), (9, 19), (3, 19), (3, 5)], &[(15, 5), (21, 5), (21, 19), (15, 19), (15, 5)]],
            Merge => &[&[(4, 6), (14, 6), (14, 18), (4, 18), (4, 6)], &[(10, 6), (20, 6), (20, 18), (10, 18)]],
            Designer => &[&[(3, 5), (21, 5), (21, 19), (3, 19), (3, 5)], &[(8, 15), (12, 8), (16, 15)], &[(9, 13), (15, 13)]],
            Lock => &[&[(5, 11), (19, 11), (19, 21), (5, 21), (5, 11)], &[(8, 11), (8, 7), (10, 4), (14, 4), (16, 7), (16, 11)], &[(12, 15), (12, 17)]],
            Unlock => &[&[(5, 11), (19, 11), (19, 21), (5, 21), (5, 11)], &[(8, 11), (8, 6), (10, 3), (14, 3), (16, 6)]],
            AlignL => &[&[(4, 3), (4, 21)], &[(7, 6), (20, 6), (20, 10), (7, 10), (7, 6)], &[(7, 14), (14, 14), (14, 18), (7, 18), (7, 14)]],
            AlignC => &[&[(12, 3), (12, 21)], &[(5, 6), (19, 6), (19, 10), (5, 10), (5, 6)], &[(8, 14), (16, 14), (16, 18), (8, 18), (8, 14)]],
            AlignR => &[&[(20, 3), (20, 21)], &[(17, 6), (4, 6), (4, 10), (17, 10), (17, 6)], &[(17, 14), (10, 14), (10, 18), (17, 18), (17, 14)]],
            AlignT => &[&[(3, 4), (21, 4)], &[(6, 7), (6, 20), (10, 20), (10, 7), (6, 7)], &[(14, 7), (14, 14), (18, 14), (18, 7), (14, 7)]],
            AlignM => &[&[(3, 12), (21, 12)], &[(6, 5), (6, 19), (10, 19), (10, 5), (6, 5)], &[(14, 8), (14, 16), (18, 16), (18, 8), (14, 8)]],
            AlignB => &[&[(3, 20), (21, 20)], &[(6, 17), (6, 4), (10, 4), (10, 17), (6, 17)], &[(14, 17), (14, 10), (18, 10), (18, 17), (14, 17)]],
            ShareH => &[&[(4, 4), (4, 20)], &[(20, 4), (20, 20)], &[(10, 7), (14, 7), (14, 17), (10, 17), (10, 7)]],
            ShareV => &[&[(4, 4), (20, 4)], &[(4, 20), (20, 20)], &[(7, 10), (17, 10), (17, 14), (7, 14), (7, 10)]],
            Heart => &[&[(12, 20), (4, 12), (3, 8), (5, 5), (8, 4), (10, 5), (12, 8), (14, 5), (16, 4), (19, 5), (21, 8), (20, 12), (12, 20)]],
            Center => &[&[(12, 3), (12, 21)], &[(3, 12), (21, 12)], &[(7, 7), (17, 7), (17, 17), (7, 17), (7, 7)]],
        }
    }
    pub fn paint(self, painter: &Painter, r: Rect, color: Color32) {
        let k = r.width().min(r.height()) / 24.0;
        let o = r.center() - vec2(12.0, 12.0) * k;
        for s in self.strokes() {
            let pts: Vec<Pos2> = s.iter().map(|q| o + vec2(q.0 as f32, q.1 as f32) * k).collect();
            if matches!(self, Icon::Play | Icon::Stop) {
                painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
            } else {
                painter.add(Shape::line(pts, Stroke::new((1.7 * k).max(1.2), color)));
            }
        }
    }
}

pub struct Btn<'a> {
    pub icon: Option<Icon>,
    pub text: &'a str,
    /// Shown on hover and read by screen readers.
    pub tip: &'a str,
    pub size: Vec2,
    pub fill: Option<Color32>,
    pub on: bool,
    pub stacked: bool,
}

pub fn icon_btn<'a>(icon: Icon, tip: &'a str) -> Btn<'a> {
    Btn { icon: Some(icon), text: "", tip, size: vec2(32.0, 30.0), fill: None, on: false, stacked: false }
}
pub fn big_btn<'a>(icon: Icon, text: &'a str, fill: Color32) -> Btn<'a> {
    Btn { icon: Some(icon), text, tip: "", size: vec2(112.0, 40.0), fill: Some(fill), on: false, stacked: false }
}

impl Btn<'_> {
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.size = vec2(w, h);
        self
    }
}

impl Widget for Btn<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let font = FontId::proportional(if self.stacked { 11.5 } else { 14.5 });
        let (rect, resp) = ui.allocate_exact_size(self.size, Sense::click());
        let label = if self.text.is_empty() { self.tip } else { self.text };
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
        if ui.is_rect_visible(rect) {
            let v = ui.style().interact_selectable(&resp, self.on);
            let hot = resp.hovered() || resp.has_focus();
            let (bg, fg) = match self.fill {
                Some(c) if ui.is_enabled() => (if resp.is_pointer_button_down_on() { c.gamma_multiply(0.8) } else if hot { c.lerp_to_gamma(Color32::WHITE, 0.12) } else { c }, Color32::WHITE),
                _ if self.on => (ui.visuals().selection.bg_fill, ui.visuals().selection.stroke.color),
                _ if hot => (v.weak_bg_fill, v.fg_stroke.color),
                _ if self.text.is_empty() || self.stacked => (Color32::TRANSPARENT, ui.visuals().text_color()),
                _ => (ui.visuals().widgets.inactive.weak_bg_fill, ui.visuals().text_color()),
            };
            let pt = ui.painter();
            pt.rect_filled(rect, 7.0, bg);
            if resp.has_focus() {
                pt.rect_stroke(rect, 7.0, Stroke::new(1.5, ACCENT), StrokeKind::Inside);
            }
            if self.stacked {
                if let Some(i) = self.icon {
                    i.paint(pt, Rect::from_center_size(rect.center() - vec2(0.0, 8.0), Vec2::splat(22.0)), fg);
                }
                pt.text(pos2(rect.center().x, rect.bottom() - 6.0), Align2::CENTER_BOTTOM, self.text, font, fg);
            } else {
                let g = pt.layout_no_wrap(self.text.into(), font, fg);
                let iw = if self.icon.is_some() { 18.0 } else { 0.0 };
                let gap = if iw > 0.0 && !self.text.is_empty() { 7.0 } else { 0.0 };
                let x = rect.center().x - (iw + gap + g.size().x) / 2.0;
                if let Some(i) = self.icon {
                    i.paint(pt, Rect::from_min_size(pos2(x, rect.center().y - 9.0), Vec2::splat(18.0)), fg);
                }
                pt.galley(pos2(x + iw + gap, rect.center().y - g.size().y / 2.0), g, fg);
            }
        }
        if self.tip.is_empty() { resp } else { resp.on_hover_text(self.tip) }
    }
}

/// Equal-width choice buttons. Returns true when the choice changed.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, cur: &mut T, items: &[(T, &str, &str)]) -> bool {
    let old = *cur;
    let gap = 4.0;
    let w = ((ui.available_width() - gap * (items.len() - 1) as f32) / items.len() as f32).floor();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (v, text, tip) in items {
            let b = Btn { icon: None, text, tip, size: vec2(w, 30.0), fill: None, on: *cur == *v, stacked: false };
            if ui.add(b).clicked() {
                *cur = *v;
            }
        }
    });
    old != *cur
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let (fill, line) = if ui.visuals().dark_mode {
        (Color32::from_rgb(38, 41, 47), Color32::from_rgb(56, 60, 68))
    } else {
        (Color32::WHITE, Color32::from_rgb(226, 229, 234))
    };
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, line))
        .corner_radius(10)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn title(ui: &mut Ui, t: &str) {
    ui.label(RichText::new(t).strong().size(15.5));
}

pub fn small(ui: &mut Ui, t: &str) {
    ui.add(Label::new(RichText::new(t).small().weak()).wrap());
}

/// A coloured message box.
pub fn note(ui: &mut Ui, color: Color32, t: &str) {
    Frame::new().fill(color.gamma_multiply(0.13)).corner_radius(8).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let c = if ui.visuals().dark_mode { color.lerp_to_gamma(Color32::WHITE, 0.45) } else { color.lerp_to_gamma(Color32::BLACK, 0.25) };
        ui.add(Label::new(RichText::new(t).color(c)).wrap());
    });
}

/// Things `row` can tie its label to, so screen readers announce "Speed" instead of just a number.
pub trait Labelled {
    fn labelled(self, _by: Id) -> Self
    where
        Self: Sized,
    {
        self
    }
}
impl Labelled for () {}
impl Labelled for Response {
    fn labelled(self, by: Id) -> Self {
        self.labelled_by(by)
    }
}
impl<R> Labelled for InnerResponse<R> {
    fn labelled(self, by: Id) -> Self {
        InnerResponse { response: self.response.labelled_by(by), inner: self.inner }
    }
}

/// Label on the left, control on the right.
pub fn row<R: Labelled>(ui: &mut Ui, label: &str, tip: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let r = ui
            .allocate_ui_with_layout(vec2(92.0, 24.0), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_width(92.0);
                ui.label(label)
            })
            .inner;
        let id = r.id;
        if !tip.is_empty() {
            r.on_hover_text(tip);
        }
        add(ui).labelled(id)
    })
    .inner
}

pub fn name(r: Response, text: &str) -> Response {
    r.ctx.accesskit_node_builder(r.id, |b| b.set_label(text));
    r
}

pub fn duration(s: f64) -> String {
    let m = (s / 60.0).round() as u64;
    match s {
        s if s < 50.0 => format!("{} sec", s.ceil().max(1.0)),
        _ if m < 60 => format!("{} min", m.max(1)),
        _ => format!("{} h {:02} min", m / 60, m % 60),
    }
}
