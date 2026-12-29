//! The clipart browser: categories, small pictures, a search box, and a drawing that is added with a click or a drag.
//! It shows the line drawings and the grey pictures of Kerfly, the engravings of the engraving designer, and the icons and
//! logos of Font Awesome, all in the same categories.
use super::canvas::{Map, coverage, polyline, quad};
use super::*;
use crate::clipart::{Drawing, Piece, Shade, TIGHT, find, library, shades, svg};
use crate::icons::{self, icons};
use egui::{Painter, Rect, Response, TextureHandle};
use std::sync::LazyLock;

/// One thing to choose, by its number in its own list
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pick {
    Line(usize),
    Shade(usize),
    Icon(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Show {
    All,
    Lines,
    Shaded,
    Engravings,
    Icons,
}

/// Groups of categories, in the order they are shown. Icons bring some more, which come after these.
const GROUPS: &[(&str, &[&str])] = &[
    ("Occasions", &["Religious", "Christmas", "Easter", "Halloween", "Wedding and love", "Baby and family", "Celebrations"]),
    ("Nature", &["Animals", "Flowers", "Branches", "Bouquets", "Woodland", "Landscapes", "Sea", "Sky"]),
    ("Kitchen", &["Kitchen", "Food", "Vegetables", "Drinks", "Grill"]),
    ("Leisure and home", &["Hobbies and sport", "Travel and outdoors", "Home and tools"]),
    ("Decoration", &["Wreaths", "Corners", "Borders", "Frames", "Name frames", "Emblems", "Ornaments", "Mandalas"]),
    ("Brands", &[icons::LOGOS]),
];

/// Where the categories of the icons and engravings belong.
const SAME: &[(&str, &str)] = &[
    ("Religious motifs", "Religious"),
    ("Religion", "Religious"),
    ("Holidays", "Celebrations"),
    ("Keepsakes", "Celebrations"),
    ("Wedding & love", "Wedding and love"),
    ("Baby & family", "Baby and family"),
    ("Childhood", "Baby and family"),
    ("Botanical & sky", "Flowers"),
    ("Astronomy", "Sky"),
    ("Weather", "Sky"),
    ("Maritime", "Sea"),
    ("Food & home", "Food"),
    ("Food + Beverage", "Food"),
    ("Fruits + Vegetables", "Vegetables"),
    ("Arts & craft", "Hobbies and sport"),
    ("Sports + Fitness", "Hobbies and sport"),
    ("Music + Audio", "Hobbies and sport"),
    ("Gaming", "Hobbies and sport"),
    ("Travel & adventure", "Travel and outdoors"),
    ("Travel + Hotel", "Travel and outdoors"),
    ("Camping", "Travel and outdoors"),
    ("Household", "Home and tools"),
    ("Construction", "Home and tools"),
    ("Decorative marks", "Ornaments"),
    ("Dividers & flourishes", "Borders"),
    ("Frames & borders", "Frames"),
];

struct Item {
    pick: Pick,
    show: Show,
    categories: Vec<&'static str>,
    /// Everything it can be found by, in small letters
    text: String,
}

fn items() -> &'static [Item] {
    static ALL: LazyLock<Vec<Item>> = LazyLock::new(|| {
        let item = |pick, show, name: &str, cats: &mut dyn Iterator<Item = &'static str>, words: &str| {
            let mut categories: Vec<&'static str> = vec![];
            for c in cats {
                let c = SAME.iter().find(|s| s.0 == c).map_or(c, |s| s.1);
                // The signs of the zodiac are listed under religion, too.
                if !categories.contains(&c) && !(c == "Religious" && categories.contains(&"Sky")) {
                    categories.push(c);
                }
            }
            let text = format!("{name} {} {words}", categories.join(" ")).to_lowercase();
            Item { pick, show, categories, text }
        };
        let mut v: Vec<Item> = library().iter().enumerate().map(|(i, q)| item(Pick::Line(i), Show::Lines, &q.name, &mut q.categories(), &format!("{} line drawing", q.words))).collect();
        v.extend(shades().iter().enumerate().map(|(i, q)| item(Pick::Shade(i), Show::Shaded, &q.name, &mut q.categories(), &format!("{} shaded grey gray gradient relief 3d", q.words))));
        // The engravings before the icons
        for studio in [true, false] {
            v.extend(icons().iter().enumerate().filter(|q| q.1.is_studio() == studio).map(|(i, q)| {
                let show = if studio { Show::Engravings } else { Show::Icons };
                item(Pick::Icon(i), show, q.name, &mut q.groups.iter().copied(), &format!("{} {} {}", q.words(), q.groups.join(" "), if studio { "engraving" } else { "icon" }))
            }));
        }
        v
    });
    &ALL
}

pub struct Clips {
    pub show: Show,
    pub category: Option<&'static str>,
    pub search: String,
    pub pick: Pick,
    /// Longest side in mm
    pub size: f64,
    pub flip_h: bool,
    pub flip_v: bool,
    /// Being dragged from the browser to the bed
    dragging: bool,
    small: HashMap<usize, Vec<Path>>,
    /// The chosen piece in the detail that suits the size: piece, made for, lines.
    large: Option<(usize, f64, Vec<Path>)>,
    /// Pictures of icons and grey pictures, by size in pixels, with their width and height (the longest is 1).
    pictures: HashMap<(Pick, usize), (TextureHandle, (f64, f64))>,
    /// How many grey pictures may still be unpacked in this frame, so that scrolling stays smooth
    budget: usize,
    shape: Option<(usize, Arc<Vec<Sub>>)>,
}

impl Default for Clips {
    fn default() -> Self {
        Clips { show: Show::All, category: None, search: String::new(), pick: Pick::Line(0), size: 75.0, flip_h: false, flip_v: false, dragging: false, small: HashMap::new(), large: None, pictures: HashMap::new(), budget: 0, shape: None }
    }
}

impl Clips {
    fn listed(&self) -> impl Iterator<Item = &'static Item> {
        let words: Vec<String> = self.search.to_lowercase().split_whitespace().map(String::from).collect();
        let show = self.show;
        items().iter().filter(move |q| (show == Show::All || q.show == show) && words.iter().all(|w| q.text.contains(w)))
    }
    /// What is shown now, in this order
    pub fn found(&self) -> Vec<Pick> {
        self.listed().filter(|q| self.category.is_none_or(|c| q.categories.contains(&c))).map(|q| q.pick).collect()
    }
    /// The chosen icon, 1 mm large.
    fn icon_shape(&mut self, icon: usize) -> Arc<Vec<Sub>> {
        match &self.shape {
            Some((i, v)) if *i == icon => v.clone(),
            _ => {
                let v = Arc::new(icons()[icon].shape());
                self.shape = Some((icon, v.clone()));
                v
            }
        }
    }
    fn icon_xf(&self, c: P) -> Affine {
        let turn = |on: bool| if on { -self.size } else { self.size };
        Affine::scale(turn(self.flip_h), turn(self.flip_v)).then(Affine::translate(c.x, c.y))
    }
    /// An icon or a grey picture
    fn paint_picture(&mut self, pt: &Painter, r: Rect, i: Pick, px: usize, flip: (bool, bool)) {
        if self.pictures.len() > 800 {
            self.pictures.clear();
        }
        if !self.pictures.contains_key(&(i, px)) {
            let got = match i {
                Pick::Icon(i) => {
                    let v = icons()[i].shape();
                    let b = v.iter().fold(BBox::EMPTY, |b, s| b.union(&s.bbox()));
                    let size = [b.w(), b.h()].map(|v| ((v * px as f64) as usize).max(2));
                    let img = egui::ColorImage::new(size, if b.is_empty() { vec![Color32::TRANSPARENT; size[0] * size[1]] } else { coverage(&v, &b, size[0], size[1]).into_iter().map(Color32::from_white_alpha).collect() });
                    (img, (b.w(), b.h()))
                }
                Pick::Shade(i) => {
                    if self.budget == 0 {
                        return pt.ctx().request_repaint();
                    }
                    self.budget -= 1;
                    let Some(q) = grey(&shades()[i]) else { return };
                    let long = q.w.max(q.h);
                    let (w, h) = ((q.w * px / long).max(1), (q.h * px / long).max(1));
                    let img: image::ImageBuffer<image::Luma<u8>, Vec<u8>> = image::ImageBuffer::from_raw(q.w as u32, q.h as u32, q.luma).expect("size matches");
                    let img = image::imageops::thumbnail(&img, w as u32, h as u32).into_raw();
                    (egui::ColorImage::new([w, h], img.into_iter().map(|v| Color32::from_white_alpha(255 - v)).collect()), (q.w as f64 / long as f64, q.h as f64 / long as f64))
                }
                Pick::Line(_) => return,
            };
            let t = pt.ctx().load_texture(format!("{i:?}"), got.0, egui::TextureOptions::LINEAR);
            self.pictures.insert((i, px), (t, got.1));
        }
        let (t, (w, h)) = &self.pictures[&(i, px)];
        let mut ink = pt.ctx().global_style().visuals.text_color();
        if matches!(i, Pick::Shade(_)) {
            // Light and shade would be the wrong way round on a dark background.
            if pt.ctx().global_style().visuals.dark_mode {
                pt.rect_filled(r.expand(4.0), 6.0, Color32::from_gray(232));
            }
            ink = Color32::from_rgb(40, 24, 14);
        }
        let map = Map { rect: r, view: View { center: p(0.0, 0.0), zoom: r.width().min(r.height()) } };
        let turn = Affine::scale(if flip.0 { -1.0 } else { 1.0 }, if flip.1 { -1.0 } else { 1.0 });
        let b = BBox::new(p(-*w / 2.0, -*h / 2.0), p(*w / 2.0, *h / 2.0));
        quad(pt, t.id(), b.corners().map(|c| map.to(turn.apply(c))), ink);
    }
    fn piece(&self) -> Option<(&'static Piece, &'static Drawing)> {
        let Pick::Line(i) = self.pick else { return None };
        let q = library().get(i)?;
        Some((q, q.at(self.size)))
    }
    /// From the drawing's own millimetres to its place, with its middle at `c`.
    fn xf(&self, d: &Drawing, c: P) -> Affine {
        let k = self.size / d.size;
        let turn = |on: bool| if on { -k } else { k };
        Affine::translate(-d.area.0 / 2.0, -d.area.1 / 2.0).then(Affine::scale(turn(self.flip_h), turn(self.flip_v))).then(Affine::translate(c.x, c.y))
    }
    fn load(&mut self) {
        let Some((_, d)) = self.piece() else { return };
        let Pick::Line(i) = self.pick else { return };
        if !self.large.as_ref().is_some_and(|l| (l.0, l.1) == (i, d.size)) {
            self.large = Some((i, d.size, d.paths()));
        }
    }
    /// The chosen drawing or icon as a file, exactly as it would be added.
    pub fn as_svg(&self) -> Option<String> {
        if let Pick::Icon(i) = self.pick {
            return Some(icons().get(i)?.file(self.size, (self.flip_h, self.flip_v)));
        }
        let (_, d) = self.piece()?;
        let k = self.size / d.size;
        let area = (d.area.0 * k, d.area.1 * k);
        let t = self.xf(d, p(area.0 / 2.0, area.1 / 2.0));
        Some(svg(&d.paths().iter().map(|q| q.transformed(&t)).collect::<Vec<_>>(), area))
    }
}

/// Unpacks a grey picture.
fn grey(q: &Shade) -> Option<Picture> {
    let mut pic = crate::import::decode_picture(&q.file).ok()?;
    // Packing leaves faint specks on the white paper, which would be burnt.
    pic.luma.iter_mut().filter(|v| **v >= 243).for_each(|v| *v = 255);
    Some(pic)
}

fn paint(pt: &Painter, r: Rect, paths: &[Path], area: (f64, f64), t: &Affine, width: f32, color: Color32) {
    let zoom = (r.width() as f64 / area.0.max(1.0)).min(r.height() as f64 / area.1.max(1.0)) as f32;
    let map = Map { rect: r, view: View { center: p(0.0, 0.0), zoom } };
    for q in paths {
        polyline(pt, &map, q, t, Stroke::new(width, color));
    }
}

impl App {
    pub fn clips_dialog(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let height = (ctx.content_rect().height() - 170.0).clamp(260.0, 560.0);
        ui.horizontal(|ui| {
            title(ui, "Clipart");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    self.dialog = Dialog::None;
                }
                let r = ui.add(egui::TextEdit::singleline(&mut self.clips.search).hint_text("Search, for example: rose wreath").desired_width(240.0));
                name(r, "Search clipart");
            });
        });
        self.clips.budget = 4;
        let all = [
            (Show::All, "Everything", "All kinds together"),
            (Show::Lines, "Line drawings", "Drawn with thin lines"),
            (Show::Shaded, "Shaded", "Grey pictures with soft gradients, burnt like a photo"),
            (Show::Engravings, "Engravings", "Filled drawings, corners, frames and dividers of the engraving designer"),
            (Show::Icons, "Icons and logos", "Filled shapes that are engraved, from Font Awesome"),
        ];
        if segmented(ui, &mut self.clips.show, &all) {
            // Stay in the category if there is something in it.
            if self.clips.found().is_empty() {
                self.clips.category = None;
            }
            if let Some(q) = self.clips.found().first() {
                self.clips.pick = *q;
            }
        }
        ui.add_space(4.0);
        let height = height - 40.0;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(166.0, height), Layout::top_down(Align::Min), |ui| {
                ui.set_width(166.0);
                egui::ScrollArea::vertical().id_salt("clip categories").auto_shrink([false, false]).show(ui, |ui| self.clip_categories(ui));
            });
            let side = 250.0;
            ui.allocate_ui_with_layout(vec2(ui.available_width() - side - 16.0, height), Layout::top_down(Align::Min), |ui| {
                let salt = ("clips", self.clips.show, self.clips.category, self.clips.search.clone());
                egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).show(ui, |ui| self.clip_cards(ui));
            });
            ui.add_space(6.0);
            ui.allocate_ui_with_layout(vec2(side, height), Layout::top_down(Align::Min), |ui| {
                ui.set_width(side);
                egui::ScrollArea::vertical().id_salt("clip details").auto_shrink([false, false]).show(ui, |ui| self.clip_details(ui));
            });
        });
    }

    fn clip_categories(&mut self, ui: &mut Ui) {
        let mut count: HashMap<&'static str, usize> = HashMap::new();
        let mut total = 0;
        for q in self.clips.listed() {
            total += 1;
            q.categories.iter().for_each(|c| *count.entry(c).or_default() += 1);
        }
        let mut entry = |ui: &mut Ui, c: Option<&'static str>, n: usize| {
            if ui.selectable_label(self.clips.category == c, format!("{}  {n}", c.unwrap_or("All"))).clicked() {
                self.clips.category = c;
            }
        };
        entry(ui, None, total);
        let known: Vec<&str> = GROUPS.iter().flat_map(|g| g.1).copied().collect();
        let mut more: Vec<&'static str> = count.keys().copied().filter(|c| !known.contains(c)).collect();
        more.sort();
        for (head, list) in GROUPS.iter().map(|g| (g.0, g.1)).chain([("More icons", &more[..])]) {
            if !list.iter().any(|c| count.contains_key(c)) {
                continue;
            }
            ui.add_space(6.0);
            small(ui, head);
            for c in list {
                if let Some(n) = count.get(c) {
                    entry(ui, Some(c), *n);
                }
            }
        }
    }

    fn clip_cards(&mut self, ui: &mut Ui) {
        const GAP: f32 = 8.0;
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        let cols = ((ui.available_width() + GAP) / 122.0).floor().max(1.0);
        let w = ((ui.available_width() - 8.0 + GAP) / cols - GAP).floor();
        let list = self.clips.found();
        if list.is_empty() {
            small(ui, "Nothing found. Try another word, or choose All.");
        }
        for line in list.chunks(cols as usize) {
            // Rows that cannot be seen only take their place.
            let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), w + 20.0));
            if !ui.is_rect_visible(row) && !line.contains(&self.clips.pick) {
                ui.allocate_space(row.size());
                continue;
            }
            ui.horizontal(|ui| {
                for i in line {
                    let r = self.clip_card(ui, *i, vec2(w, w + 20.0));
                    if r.clicked() || r.drag_started() {
                        self.clips.pick = *i;
                    }
                    if r.double_clicked() {
                        self.add_clip(None);
                    }
                    if r.drag_started() {
                        // The browser makes way for the bed; the pointer still holds the drawing.
                        self.clips.dragging = true;
                        self.dialog = Dialog::None;
                        self.tab = Tab::Design;
                    }
                }
            });
        }
    }

    fn clip_card(&mut self, ui: &mut Ui, i: Pick, size: Vec2) -> Response {
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let on = self.clips.pick == i;
        let text = match i {
            Pick::Line(i) => library()[i].name.as_str(),
            Pick::Shade(i) => shades()[i].name.as_str(),
            Pick::Icon(i) => icons()[i].name,
        };
        resp.widget_info(|| egui::WidgetInfo::selected(egui::accesskit::Role::Button, true, on, text));
        if ui.is_rect_visible(rect) {
            let v = ui.visuals();
            let pt = ui.painter_at(rect);
            let hot = resp.hovered() || resp.has_focus();
            pt.rect_filled(rect, 9.0, if on { v.selection.bg_fill.gamma_multiply(0.45) } else { v.widgets.inactive.weak_bg_fill.gamma_multiply(if hot { 1.0 } else { 0.55 }) });
            pt.rect_stroke(rect, 9.0, Stroke::new(if on || resp.has_focus() { 2.0 } else { 0.0 }, ACCENT), egui::StrokeKind::Inside);
            let picture = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.max.y - 20.0)).shrink(8.0);
            match i {
                Pick::Icon(_) => self.clips.paint_picture(&pt, picture.shrink(10.0), i, 128, (false, false)),
                Pick::Shade(_) => self.clips.paint_picture(&pt, picture, i, 192, (false, false)),
                Pick::Line(i) => {
                let d = &library()[i].sizes[0];
                let lines = self.clips.small.entry(i).or_insert_with(|| d.paths().iter().map(|q| q.simplified(0.12)).collect());
                paint(&pt, picture, lines, d.area, &Affine::translate(-d.area.0 / 2.0, -d.area.1 / 2.0), 0.8, v.text_color());
                }
            }
            let mut job = egui::text::LayoutJob::simple_singleline(text.into(), FontId::proportional(12.0), v.text_color());
            job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 8.0);
            let g = ui.fonts_mut(|f| f.layout_job(job));
            pt.galley(pos2(rect.center().x - g.size().x / 2.0, rect.bottom() - 6.0 - g.size().y), g, v.text_color());
        }
        resp.on_hover_text(format!("{text}\nClick to choose, or drag it onto the bed"))
    }

    fn shade_details(&mut self, ui: &mut Ui, i: usize) {
        let Some(q) = shades().get(i) else { return };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 230.0), Sense::hover());
        ui.painter().rect_filled(rect, 9.0, ui.visuals().widgets.inactive.weak_bg_fill.gamma_multiply(0.4));
        let (pt, flip) = (ui.painter_at(rect), (self.clips.flip_h, self.clips.flip_v));
        // The large one always comes first.
        self.clips.budget += 1;
        self.clips.paint_picture(&pt, rect.shrink(12.0), Pick::Shade(i), 420, flip);
        ui.strong(&q.name);
        row(ui, "Size", "The longest side", |ui| ui.add(egui::DragValue::new(&mut self.clips.size).range(20.0..=600.0).speed(0.5).max_decimals(1).suffix(" mm")));
        ui.checkbox(&mut self.clips.flip_h, "Mirror left/right");
        ui.checkbox(&mut self.clips.flip_v, "Mirror up/down");
        small(ui, "It has soft shades of grey and is burnt like a photo. Under Job you can choose dots or variable power.");
        if self.clips.size > 200.0 {
            small(ui, "Larger than 200 mm, its edges get a little soft.");
        }
        ui.add_space(4.0);
        if ui.add(Btn { icon: None, ..big_btn(Icon::Import, "Add to canvas", ACCENT).size(ui.available_width(), 40.0) }).clicked() {
            self.add_clip(None);
        }
        if ui.button("Export picture…").clicked() {
            self.export_file(&q.id, ("Picture", "jpg"), &q.file);
        }
    }

    fn icon_details(&mut self, ui: &mut Ui, i: usize) {
        let Some(q) = icons().get(i) else { return };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 200.0), Sense::hover());
        ui.painter().rect_filled(rect, 9.0, ui.visuals().widgets.inactive.weak_bg_fill.gamma_multiply(0.4));
        let (pt, flip) = (ui.painter_at(rect), (self.clips.flip_h, self.clips.flip_v));
        self.clips.paint_picture(&pt, rect.shrink(16.0), Pick::Icon(i), 400, flip);
        ui.strong(q.name);
        row(ui, "Size", "The longest side", |ui| ui.add(egui::DragValue::new(&mut self.clips.size).range(5.0..=600.0).speed(0.5).max_decimals(1).suffix(" mm")));
        ui.checkbox(&mut self.clips.flip_h, "Mirror left/right");
        ui.checkbox(&mut self.clips.flip_v, "Mirror up/down");
        small(ui, "It is engraved. Under Job you can choose Draw line or Cut instead.");
        if q.is_logo() {
            small(ui, "Logos are trademarks of their owners. Ask them before you sell things with one.");
        }
        ui.add_space(4.0);
        if ui.add(Btn { icon: None, ..big_btn(Icon::Import, "Add to canvas", ACCENT).size(ui.available_width(), 40.0) }).clicked() {
            self.add_clip(None);
        }
        if ui.button("Export SVG…").clicked() {
            self.export_clip(q.id.rsplit('/').next().unwrap_or("icon"));
        }
        if !q.is_studio() {
            small(ui, icons::CREDIT);
        }
    }

    fn clip_details(&mut self, ui: &mut Ui) {
        match self.clips.pick {
            Pick::Icon(i) => return self.icon_details(ui, i),
            Pick::Shade(i) => return self.shade_details(ui, i),
            Pick::Line(_) => {}
        }
        self.clips.size = self.clips.size.max(20.0);
        self.clips.load();
        let Some((q, _)) = self.clips.piece() else { return small(ui, "The clipart library is damaged. Install Kerfly again.") };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 230.0), Sense::hover());
        ui.painter().rect_filled(rect, 9.0, ui.visuals().widgets.inactive.weak_bg_fill.gamma_multiply(0.4));
        if let (Some((_, _, lines)), Some((_, d))) = (&self.clips.large, self.clips.piece()) {
            let k = self.clips.size / d.size;
            let t = self.clips.xf(d, p(0.0, 0.0));
            paint(&ui.painter_at(rect), rect.shrink(12.0), lines, (d.area.0 * k, d.area.1 * k), &t, 1.0, ui.visuals().text_color());
        }
        ui.strong(&q.name);
        row(ui, "Size", "The longest side", |ui| ui.add(egui::DragValue::new(&mut self.clips.size).range(20.0..=600.0).speed(0.5).max_decimals(1).suffix(" mm")));
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.clips.flip_h, "Mirror left/right");
        });
        ui.checkbox(&mut self.clips.flip_v, "Mirror up/down");
        let size = self.clips.size;
        let d = q.at(size);
        let k = size / d.size;
        small(ui, &format!("{:.0} × {:.0} mm, {} lines, {:.1} m to burn", d.area.0 * k, d.area.1 * k, d.count, d.burn * k / 1000.0));
        if q.closest(size) < TIGHT - 0.005 {
            note(ui, WARN, &format!("Some lines are only {:.2} mm apart and may burn together. Choose a larger size.", q.closest(size)));
        }
        ui.add_space(4.0);
        if ui.add(Btn { icon: None, ..big_btn(Icon::Import, "Add to canvas", ACCENT).size(ui.available_width(), 40.0) }).clicked() {
            self.add_clip(None);
        }
        if ui.button("Export SVG…").clicked() {
            self.export_clip(&q.id);
        }
    }

    fn export_clip(&mut self, id: &str) {
        if let Some(text) = self.clips.as_svg() {
            self.export_file(id, ("SVG drawing", "svg"), text.as_bytes());
        }
    }

    fn export_file(&mut self, id: &str, (kind, end): (&str, &str), data: &[u8]) {
        let Some(mut f) = rfd::FileDialog::new().add_filter(kind, &[end]).set_file_name(format!("{id}.{end}")).save_file() else { return };
        if f.extension().is_none() {
            // Some systems leave the ending out. Then nobody has asked yet whether to replace a file.
            f.set_extension(end);
            if f.exists() {
                return self.toast(WARN, "There already is a drawing with this name. Choose another one.");
            }
        }
        match std::fs::write(&f, data) {
            Ok(()) => self.toast(GOOD, "The drawing was saved"),
            Err(e) => self.toast(BAD, format!("The drawing could not be saved: {e}")),
        }
    }

    /// Put the chosen piece on the bed as an ordinary object: "Draw line" for a drawing, "Engrave" for an icon, "Photo" for a
    /// grey picture.
    /// None: wherever there is room.
    pub fn add_clip(&mut self, at: Option<P>) {
        let (kind, o) = if let Pick::Icon(i) = self.clips.pick {
            let Some(q) = icons().get(i) else { return };
            (OpKind::Engrave, Object::new(q.name, 0, self.clips.icon_xf(p(0.0, 0.0)), Shape::Vector(self.clips.icon_shape(i))))
        } else if let Pick::Shade(i) = self.clips.pick {
            let Some((q, pic)) = shades().get(i).and_then(|q| Some((q, grey(q)?))) else { return };
            let k = 1.0 / pic.w.max(pic.h) as f64;
            let xf = Affine::translate(-(pic.w as f64) / 2.0, -(pic.h as f64) / 2.0).then(Affine::scale(k, k)).then(self.clips.icon_xf(p(0.0, 0.0)));
            // Its greys are already spread from white to dark.
            let adjust = Adjust { tone: Tone::Photo, auto_levels: false, ..Default::default() };
            (OpKind::Photo, Object::new(q.name.clone(), 0, xf, Shape::Picture(Arc::new(pic), adjust)))
        } else {
            let Some((q, d)) = self.clips.piece() else { return };
            let s = Sub { paths: d.paths(), ..Default::default() };
            let mut o = Object::new(q.name.clone(), 0, self.clips.xf(d, p(0.0, 0.0)), Shape::Vector(Arc::new(vec![s])));
            o.clip = q.id.clone();
            (OpKind::Score, o)
        };
        self.dialog = Dialog::None;
        let b = o.bbox();
        let at = at.or_else(|| {
            let taken: Vec<BBox> = self.project.objects.iter().filter(|o| o.visible).map(|o| o.tight_bbox()).collect();
            self.free_spot(&taken, b.w(), b.h())
        });
        self.place(Imported { objects: vec![(kind, o)], notes: vec![], summary: None }, at);
    }

    /// Follows the pointer from the browser to the bed.
    pub(super) fn drag_clip(&mut self, ui: &Ui, map: &Map, pt: &Painter) {
        if !self.clips.dragging {
            return;
        }
        self.clips.load();
        let (at, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.any_down()));
        let over = at.filter(|q| map.rect.contains(*q)).map(|q| map.from(q));
        if !down {
            self.clips.dragging = false;
            if let Some(at) = over {
                self.add_clip(Some(at));
            }
        } else if let (Some(c), Pick::Shade(i)) = (over, self.clips.pick) {
            let half = self.clips.size / 2.0;
            let r = map.rect_of(&BBox::new(c - p(half, half), c + p(half, half)));
            self.clips.budget = 1;
            self.clips.paint_picture(pt, r, Pick::Shade(i), 420, (self.clips.flip_h, self.clips.flip_v));
        } else if let (Some(c), Pick::Icon(i)) = (over, self.clips.pick) {
            let t = self.clips.icon_xf(c);
            for q in self.clips.icon_shape(i).iter().filter(|s| !s.erase).flat_map(|s| s.fill_paths()) {
                polyline(pt, map, q, &t, Stroke::new(1.0, ACCENT));
            }
        } else if let (Some(c), Some((_, d)), Some((_, _, lines))) = (over, self.clips.piece(), &self.clips.large) {
            let t = self.clips.xf(d, c);
            for q in lines {
                polyline(pt, map, q, &t, Stroke::new(1.0, ACCENT));
            }
        }
    }

    /// After a change of size: use the drawing whose shading was made for it, so that it does not burn into one dark spot.
    pub(super) fn fit_clips(&mut self) {
        let mut tight = false;
        for o in &mut self.project.objects {
            let (Some(q), Shape::Vector(subs)) = (if o.clip.is_empty() { None } else { find(&o.clip) }, &o.shape) else { continue };
            let b = o.local_box();
            let long = b.w().max(b.h());
            // Only if nobody has taken the drawing apart
            let [s] = subs.as_slice() else { continue };
            let Some(d) = q.sizes.iter().find(|d| d.count == s.paths.len() && (long / d.size - 1.0).abs() < 0.1) else { continue };
            let size = d.size * o.xf.scale_x().min(o.xf.scale_y());
            let old = self.committed.objects.iter().find(|q| q.id == o.id).map(|q| (q.xf.scale_x(), q.xf.scale_y()));
            if old == Some((o.xf.scale_x(), o.xf.scale_y())) {
                continue;
            }
            tight |= q.closest(size) < TIGHT - 0.005;
            let new = q.at(size);
            if new.size != d.size {
                let k = d.size / new.size;
                o.xf = Affine::translate(-new.area.0 / 2.0, -new.area.1 / 2.0).then(Affine::scale(k, k)).then(Affine::translate(d.area.0 / 2.0, d.area.1 / 2.0)).then(o.xf);
                o.shape = Shape::Vector(Arc::new(vec![Sub { paths: new.paths(), ..Default::default() }]));
                o.refresh();
            }
        }
        if tight {
            self.toast(WARN, format!("At this size some lines of the clipart are less than {TIGHT} mm apart and may burn together."));
        }
    }
}
