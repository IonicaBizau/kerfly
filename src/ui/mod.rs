//! The application window.
pub mod canvas;
pub mod check;
pub mod clips;
pub use clips::Pick;
pub mod gallery;
mod pieces;
pub mod donate;
pub mod quality;
mod side;
pub mod studio;
pub mod theme;
pub mod tests_tab;

use crate::doc::*;
use crate::geom::*;
use crate::grbl::{Cmd, Conn, Laser, Phase, Start, State, Target};
use crate::import::{self, Imported};
use crate::job::*;
use crate::raster::*;
use crate::settings::{Placement, Settings, home};
use crate::worker::{Out, Planner};
use canvas::{Drag, Tex, View};
use egui::{
    Align, Align2, Color32, FontId, Frame, Key, KeyboardShortcut, Layout, Margin, Modal, Modifiers, Panel, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2,
};
use std::collections::HashMap;
use std::path::{Path as FsPath, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use theme::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Design,
    Preview,
    Tests,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SideTab {
    Job,
    Move,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Dialog {
    None,
    Welcome,
    Connect,
    Start,
    Setup,
    Unsaved(After),
    CloseWhileBurning,
    Recover,
    SavePreset(String),
    /// Ready-made designs.
    Designs,
    Clipart,
    /// Templates of the engraving designer.
    Designer,
    /// How a material turned out, and better settings for it.
    Quality,
    Licences,
}

#[derive(Clone, PartialEq, Debug)]
pub enum After {
    New,
    /// A new project with the design chosen in the gallery.
    Design,
    /// A new project with the template chosen in the engraving designer.
    Designer,
    Open,
    Load(PathBuf),
    Quit,
}

/// What is needed to continue an interrupted burn.
#[derive(Clone)]
struct LastBurn {
    job: Arc<Job>,
    shift: P,
    label: String,
    park: P,
    z0: f64,
}

struct Toast {
    text: String,
    color: Color32,
    until: Instant,
}

type Loaded = (String, Result<Imported, String>, Option<P>);

/// What the Start button will burn: the design, or a test pattern.
#[derive(Clone, PartialEq, Debug)]
pub enum Burn {
    Design,
    Test { label: String, at: P, pass: usize },
}

pub struct App {
    pub settings: Settings,
    saved_settings: Settings,
    pub project: Project,
    committed: Project,
    undo: Vec<Project>,
    redo: Vec<Project>,
    pub selection: Vec<u64>,
    pub view: View,
    pub tab: Tab,
    auto_view: bool,
    rendering: bool,
    pub side: SideTab,
    pub dialog: Dialog,
    pub laser: Laser,
    planner: Planner,
    plan_id: u64,
    pub planning: bool,
    pub job: Arc<Job>,
    planned_for: Option<Machine>,
    render_id: u64,
    preview: Option<(egui::TextureHandle, BBox)>,
    preview_at: f64,
    preview_wanted: Option<(usize, usize, usize)>,
    textures: HashMap<u64, Tex>,
    drag: Option<Drag>,
    /// A click on the bed moves the laser head there.
    pub click_to_move: bool,
    toasts: Vec<Toast>,
    file: Option<PathBuf>,
    clean: Project,
    last_autosave: Instant,
    autosaved: Project,
    loads: (std::sync::mpsc::Sender<Loaded>, Receiver<Loaded>),
    loading: usize,
    fonts: Vec<String>,
    jog_step: f64,
    /// Bed coordinates typed in under Move laser.
    pub target: P,
    console: String,
    ports: Vec<(String, String)>,
    ports_at: Option<Instant>,
    net_addr: String,
    seen_settings: u32,
    last_phase: Option<Phase>,
    last_burn: Option<LastBurn>,
    /// A project to open once the restore question is answered.
    pending: Option<PathBuf>,
    /// Laser power the current settings were made for.
    watts: f64,
    last_edit: Instant,
    /// Columns, rows and gap for "copies in a grid".
    pub grid: (u32, u32, f64),
    /// Engraving can be moved without its piece.
    pub loose_engraving: bool,
    pub piece_gap: f64,
    pub turn_pieces: crate::nest::Turn,
    /// Pieces are being fitted together in the background.
    pub nesting: Option<pieces::Nesting>,
    /// Do pieces overlap? Worked out when asked, forgotten when the design changes.
    overlap: std::cell::Cell<Option<bool>>,
    /// Which corner of the job sits under the laser head, 0..=2 each way.
    pub tests: tests_tab::Tests,
    burn: Burn,
    crashes: Vec<Instant>,
    quitting: bool,
    themed: Option<(bool, f32)>,
    clipboard: Vec<Object>,
    pub gallery: gallery::Gallery,
    pub clips: clips::Clips,
    pub studio: studio::Studio,
    /// "Show all" shows the artwork instead of the whole bed.
    near_art: bool,
    /// The design that is burning, until it is done
    burnt: Option<quality::Burnt>,
    /// A finished burn whose quality is asked for
    pub ask: Option<quality::Burnt>,
    /// A donation is still to be asked for, and since when the question is on the screen.
    pub thanks_due: bool,
    pub thanks_since: Option<Instant>,
    /// What is typed to switch that question off.
    pledge: String,
    pub review: Option<quality::Review>,
    /// The running burn went from start to end at normal speed on a real machine, so its time can be learned from.
    fair: bool,
    /// It did not begin part-way.
    whole: bool,
    /// The last jobs that were looked at, and what recognises them
    print: std::cell::RefCell<Vec<(std::sync::Weak<Job>, u64)>>,
}

impl App {
    pub fn new(ctx: &egui::Context) -> App {
        let mut settings = Settings::load();
        // Older versions could burn somewhere else than drawn. Say that this is over, or the next job surprises.
        let was_at_head = std::mem::replace(&mut settings.placement, Placement::Bed) == Placement::Head;
        let (c1, c2) = (ctx.clone(), ctx.clone());
        // Fonts take a moment to scan on slow disks: do it now, in the background.
        std::thread::spawn(|| import::font_families().len());
        let project = settings.fresh_project();
        let watts = settings.machine.watts;
        let recover = home().join("recovery.kerfly");
        let dialog = if recover.exists() {
            Dialog::Recover
        } else if !settings.machine.setup_done {
            Dialog::Welcome
        } else {
            Dialog::None
        };
        let mut app = App {
            saved_settings: settings.clone(),
            tests: tests_tab::Tests::new(&settings.machine),
            settings,
            committed: project.clone(),
            clean: project.clone(),
            autosaved: project.clone(),
            project,
            undo: vec![],
            redo: vec![],
            selection: vec![],
            view: View { center: p(0.0, 0.0), zoom: 0.0 },
            tab: Tab::Design,
            auto_view: true,
            rendering: false,
            side: SideTab::Job,
            dialog,
            laser: Laser::new(move || c1.request_repaint()),
            planner: Planner::new(move || c2.request_repaint()),
            plan_id: 0,
            planning: false,
            job: Default::default(),
            planned_for: None,
            render_id: 0,
            preview: None,
            preview_at: 1.0,
            preview_wanted: None,
            textures: Default::default(),
            drag: None,
            click_to_move: false,
            toasts: vec![],
            file: None,
            last_autosave: Instant::now(),
            loads: channel(),
            loading: 0,
            fonts: vec![],
            jog_step: 10.0,
            target: p(0.0, 0.0),
            console: String::new(),
            ports: vec![],
            ports_at: None,
            net_addr: String::new(),
            seen_settings: 0,
            last_phase: None,
            last_burn: None,
            pending: None,
            watts,
            last_edit: Instant::now(),
            grid: (2, 1, 2.0),
            loose_engraving: false,
            piece_gap: 2.0,
            turn_pieces: crate::nest::Turn::Half,
            nesting: None,
            overlap: Default::default(),
            burn: Burn::Design,
            crashes: vec![],
            quitting: false,
            themed: None,
            clipboard: vec![],
            gallery: Default::default(),
            clips: Default::default(),
            studio: Default::default(),
            near_art: false,
            burnt: None,
            ask: None,
            thanks_due: false,
            thanks_since: None,
            pledge: String::new(),
            review: None,
            fair: false,
            whole: true,
            print: Default::default(),
        };
        if was_at_head {
            app.saved_settings.placement = Placement::Head; // so that it is saved and said only once
            app.toast(WARN, "New: jobs always burn where they are drawn. To burn at the laser head, press Origin at the laser next to Start.");
        }
        app
    }

    pub fn toast(&mut self, color: Color32, text: impl Into<String>) {
        let text = text.into();
        self.toasts.retain(|t| t.text != text);
        let secs = 4 + text.len() as u64 / 18;
        self.toasts.push(Toast { text, color, until: Instant::now() + Duration::from_secs(secs) });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    // ------------------------------------------------------------ files

    pub fn open_path(&mut self, path: &FsPath, at: Option<P>, ctx: &egui::Context) {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if ext == "kerfly" {
            if self.dialog == Dialog::Recover {
                self.pending = Some(path.into());
            } else {
                self.guarded(After::Load(path.into()), ctx);
            }
            return;
        }
        self.settings.remember(path);
        self.loading += 1;
        let (tx, path, ctx) = (self.loads.0.clone(), path.to_path_buf(), ctx.clone());
        std::thread::spawn(move || {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file").to_string();
            let r = std::panic::catch_unwind(|| import::open(&path)).unwrap_or_else(|_| Err("This file is damaged in a way Kerfly cannot handle.".into()));
            let _ = tx.send((name, r, at));
            ctx.request_repaint();
        });
    }

    fn load_project(&mut self, path: &FsPath) {
        match Project::load(path) {
            Ok(q) => {
                self.replace(q);
                self.tidy_sheets();
                forget_recovery();
                self.file = Some(path.into());
                self.settings.remember(path);
            }
            Err(e) => self.toast(BAD, e),
        }
    }

    /// Keep changed cut and engrave settings for next time.
    fn learn(&mut self) {
        let same = self.project.material == self.committed.material;
        if !same || self.project.steps != self.committed.steps {
            self.settings.learn(&self.project.material, &self.project.steps, same.then_some(&self.committed.steps[..]));
        }
    }

    pub fn place(&mut self, got: Imported, at: Option<P>) {
        let b = got.objects.iter().fold(BBox::EMPTY, |b, o| b.union(&o.1.bbox()));
        let m = &self.settings.machine;
        let mut k = 1.0;
        let room = (m.bed_w / b.w().max(1e-6)).min(m.bed_h / b.h().max(1e-6));
        if room < 0.9999 {
            k = room;
        }
        let c = at.unwrap_or(self.new_spot());
        let fresh = at.is_none() && self.project.objects.is_empty();
        self.selection.clear();
        let (sheet, mut groups) = (self.sheets().0, HashMap::new());
        for (kind, mut o) in got.objects {
            o.step = self.project.step_for(kind);
            o.sheet = sheet;
            self.new_group(&mut o, &mut groups);
            o.xf = o.xf.then(Affine::scale(k, k)).then(Affine::translate(c.x - b.center().x * k, c.y - b.center().y * k));
            let id = self.project.add(o);
            self.selection.push(id);
        }
        if fresh && self.settings.at_head {
            self.to_origin();
        }
        if k < 1.0 {
            self.toast(WARN, format!("The drawing is larger than the bed, so it was shrunk to {:.0} %. Parts that must fit together will be too small.", k * 100.0));
        }
        if let Some(t) = got.summary {
            self.toast(GOOD, t);
        }
        for n in got.notes {
            self.toast(WARN, n);
        }
        self.tab = Tab::Design;
        self.side = SideTab::Job;
    }

    fn replace(&mut self, q: Project) {
        self.project = q.clone();
        self.committed = q.clone();
        self.autosaved = q.clone();
        self.clean = q;
        self.undo.clear();
        self.redo.clear();
        self.selection.clear();
        self.file = None;
        self.planned_for = None;
        self.drag = None;
    }

    pub fn save(&mut self, ask: bool) -> bool {
        let path = match (&self.file, ask) {
            (Some(f), false) => f.clone(),
            _ => match rfd::FileDialog::new().add_filter("Kerfly project", &["kerfly"]).set_file_name("My project.kerfly").save_file() {
                Some(f) if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("kerfly")) => f,
                Some(f) => {
                    // Some systems leave the ending out. Then nobody has asked yet whether to replace a file.
                    let mut name = f.into_os_string();
                    name.push(".kerfly");
                    let f = PathBuf::from(name);
                    if f.exists() {
                        self.toast(WARN, "There already is a project with this name. Choose another one.");
                        return false;
                    }
                    f
                }
                None => return false,
            },
        };
        match self.project.save(&path) {
            Ok(()) => {
                self.settings.remember(&path);
                self.file = Some(path);
                self.clean = self.project.clone();
                self.autosaved = self.project.clone();
                let _ = std::fs::remove_file(home().join("recovery.kerfly"));
                self.toast(GOOD, "Saved");
                true
            }
            Err(e) => {
                self.toast(BAD, e);
                false
            }
        }
    }

    fn unsaved(&self) -> bool {
        self.project != self.clean && !self.project.objects.is_empty()
    }

    fn after(&mut self, a: After, ctx: &egui::Context) {
        self.dialog = Dialog::None;
        match a {
            After::New => {
                self.replace(Project { steps: self.project.steps.clone(), material: self.project.material.clone(), ..Default::default() });
                forget_recovery();
            }
            After::Design => {
                self.after(After::New, ctx);
                self.use_design(true);
                // Closing an untouched design does not need a question.
                self.clean = self.project.clone();
            }
            After::Designer => {
                self.after(After::New, ctx);
                self.use_template();
                self.clean = self.project.clone();
            }
            After::Open => self.ask_open(ctx, true),
            After::Load(f) => self.load_project(&f),
            After::Quit => {
                self.quitting = true;
                let _ = std::fs::remove_file(home().join("recovery.kerfly"));
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn guarded(&mut self, a: After, ctx: &egui::Context) {
        if self.unsaved() { self.dialog = Dialog::Unsaved(a) } else { self.after(a, ctx) }
    }

    pub fn ask_open(&mut self, ctx: &egui::Context, project: bool) {
        let d = rfd::FileDialog::new();
        let d = if project {
            d.add_filter("Kerfly project", &["kerfly"])
        } else {
            d.add_filter("Pictures and drawings", &["svg", "svgz", "dxf", "png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff"])
        };
        for f in d.pick_files().unwrap_or_default().into_iter().take(if project { 1 } else { 50 }) {
            if project { self.load_project(&f) } else { self.open_path(&f, None, ctx) }
        }
    }

    fn export_gcode(&mut self) {
        use std::io::Write;
        let Some(f) = rfd::FileDialog::new().add_filter("G-code", &["gcode", "nc"]).set_file_name("job.gcode").save_file() else { return };
        let run = || -> std::io::Result<()> {
            let mut w = std::io::BufWriter::new(std::fs::File::create(&f)?);
            for l in self.job.gcode(&self.settings.machine, p(0.0, 0.0), 0) {
                writeln!(w, "{l}")?;
            }
            w.flush()
        };
        match run() {
            Ok(()) => self.toast(GOOD, "G-code saved"),
            Err(e) => self.toast(BAD, format!("Could not save the G-code: {e}")),
        }
    }

    // ------------------------------------------------------------ editing

    pub fn add_text(&mut self) {
        let spec = TextSpec { text: "Your text".into(), font: import::default_font(), align: TextAlign::Middle, ..Default::default() };
        let subs = Arc::new(import::text(&spec));
        let o = Object::new("Text", self.project.step_for(OpKind::Engrave), Affine::IDENTITY, Shape::Text(spec, subs));
        self.add_new(o);
    }

    pub fn add_shape(&mut self, path: Path, name: &str) {
        let s = Sub { paths: vec![path], ..Default::default() };
        let o = Object::new(name, self.project.step_for(OpKind::Cut), Affine::IDENTITY, Shape::Vector(Arc::new(vec![s])));
        self.add_new(o);
    }

    fn add_new(&mut self, mut o: Object) {
        o.sheet = self.sheets().0;
        let (c, mid) = (o.bbox().center(), self.new_spot());
        let fresh = self.project.objects.is_empty();
        // Step aside when something already sits in the middle.
        let n = self.project.objects.iter().filter(|q| q.bbox().center().dist(mid) < 30.0).count() as f64;
        o.xf = o.xf.then(Affine::translate(mid.x - c.x + n * 8.0, mid.y - c.y - n * 8.0));
        self.selection = vec![self.project.add(o)];
        if fresh && self.settings.at_head {
            self.to_origin();
        }
    }

    /// Where new things go: the middle of the bed, or of the design when that was put at the laser head.
    pub(super) fn new_spot(&self) -> P {
        let m = &self.settings.machine;
        let b = self.project.objects.iter().filter(|o| o.visible).fold(BBox::EMPTY, |b, o| b.union(&o.tight_bbox()));
        if self.settings.at_head && !b.is_empty() { b.center() } else { p(m.bed_w / 2.0, m.bed_h / 2.0) }
    }

    pub fn delete_selected(&mut self) {
        let s = std::mem::take(&mut self.selection);
        self.project.objects.retain(|o| !s.contains(&o.id) || o.locked);
    }

    /// A copied piece is a piece of its own.
    fn new_group(&mut self, o: &mut Object, seen: &mut HashMap<u64, u64>) {
        if o.group != 0 {
            o.group = *seen.entry(o.group).or_insert_with(|| {
                self.project.next_id += 1;
                self.project.next_id - 1
            });
        }
    }

    fn insert_copies(&mut self, src: Vec<Object>, d: P) {
        self.selection.clear();
        let (sheet, mut groups) = (self.sheets().0, HashMap::new());
        for mut o in src {
            self.new_group(&mut o, &mut groups);
            (o.sheet, o.visible, o.locked, o.part) = (sheet, true, false, false);
            // Held copies would all end up in the same place.
            o.pin = Default::default();
            o.xf = o.xf.then(Affine::translate(d.x, d.y));
            let id = self.project.add(o);
            self.selection.push(id);
        }
    }

    fn selected(&self) -> Vec<Object> {
        self.project.objects.iter().filter(|o| self.selection.contains(&o.id)).cloned().collect()
    }

    pub fn duplicate(&mut self) {
        let v = self.selected();
        self.insert_copies(v, p(5.0, -5.0));
    }

    pub fn transform_selected(&mut self, t: Affine) {
        let sel = self.selection.clone();
        for o in self.project.objects.iter_mut().filter(|o| sel.contains(&o.id) && !o.locked) {
            let n = o.xf.then(t);
            if n.is_finite() && n.det().abs() > 1e-9 {
                o.xf = n;
            }
        }
    }

    /// What is gone or on another sheet must not be moved or deleted unseen.
    fn unselect_hidden(&mut self) {
        let live: std::collections::HashSet<u64> = self.project.objects.iter().filter(|o| o.visible).map(|o| o.id).collect();
        self.selection.retain(|id| live.contains(id));
    }

    pub fn undo(&mut self) {
        if let Some(q) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.project, q));
            self.learn();
            self.committed = self.project.clone();
            self.planned_for = None; // or Start would burn the design from before
            self.unselect_hidden();
        }
    }
    pub fn redo(&mut self) {
        if let Some(q) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.project, q));
            self.learn();
            self.committed = self.project.clone();
            self.planned_for = None; // or Start would burn the design from before
            self.unselect_hidden();
        }
    }

    fn shortcuts(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if self.dialog != Dialog::None {
            return;
        }
        let hit = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)));
        let cmd = Modifiers::COMMAND;
        if hit(cmd | Modifiers::SHIFT, Key::S) {
            self.save(true);
        }
        if hit(cmd, Key::S) {
            self.save(false);
        }
        if hit(cmd, Key::O) {
            self.guarded(After::Open, &ctx);
        }
        if hit(cmd, Key::I) {
            self.ask_open(&ctx, false);
        }
        if hit(cmd, Key::N) {
            self.guarded(After::New, &ctx);
        }
        if !ctx.egui_wants_keyboard_input() && self.laser.view().busy() && hit(Modifiers::NONE, Key::Space) {
            let paused = self.laser.view().progress.as_ref().is_some_and(|q| q.phase == Phase::Paused);
            self.laser.send(if paused { Cmd::Resume } else { Cmd::Pause });
        }
        // Everything below would fight with typing in a text box.
        if ctx.egui_wants_keyboard_input() || self.tab == Tab::Tests {
            return;
        }
        if hit(cmd | Modifiers::SHIFT, Key::Z) || hit(cmd, Key::Y) {
            self.redo();
        }
        if hit(cmd, Key::Z) {
            self.undo();
        }
        if self.tab != Tab::Design {
            return;
        }
        if hit(cmd, Key::A) {
            self.selection = self.project.objects.iter().filter(|o| o.visible && !o.locked).map(|o| o.id).collect();
        }
        if hit(cmd, Key::D) {
            self.duplicate();
        }
        let (copy, cut, paste) = ctx.input(|i| {
            let has = |f: fn(&egui::Event) -> bool| i.events.iter().any(f);
            (has(|e| matches!(e, egui::Event::Copy)), has(|e| matches!(e, egui::Event::Cut)), has(|e| matches!(e, egui::Event::Paste(_))))
        });
        if copy || cut {
            self.clipboard = self.selected();
        }
        if cut {
            self.delete_selected();
        }
        if paste && !self.clipboard.is_empty() {
            let v = self.clipboard.clone();
            self.insert_copies(v, p(5.0, -5.0));
        }
        if hit(Modifiers::NONE, Key::Delete) || hit(Modifiers::NONE, Key::Backspace) {
            self.delete_selected();
        }
        if hit(Modifiers::NONE, Key::Escape) {
            self.selection.clear();
            self.click_to_move = false;
        }
        if hit(Modifiers::NONE, Key::F) {
            self.fit_view();
        }
        if hit(Modifiers::NONE, Key::L) && !self.selection.is_empty() {
            let ids = self.selection.clone();
            let on = self.selected().iter().any(|o| !o.locked);
            self.set_locked(&ids, on);
        }
        for (k, x, y) in [(Key::ArrowLeft, -1., 0.), (Key::ArrowRight, 1., 0.), (Key::ArrowUp, 0., 1.), (Key::ArrowDown, 0., -1.)] {
            if hit(Modifiers::NONE, k) {
                self.transform_selected(Affine::translate(x, y));
            }
            if hit(Modifiers::SHIFT, k) {
                self.transform_selected(Affine::translate(x * 10.0, y * 10.0));
            }
            if hit(Modifiers::ALT, k) {
                self.transform_selected(Affine::translate(x * 0.1, y * 0.1));
            }
        }
    }

    // ------------------------------------------------------------ machine

    pub fn head(&self) -> P {
        let w = self.laser.view().wpos();
        self.settings.machine.to_machine(w)
    }

    /// The place on the bed that coordinates are counted from.
    pub fn zero(&self) -> P {
        let ((x, y), m) = (self.settings.zero, &self.settings.machine);
        if let Some(a) = self.settings.origin {
            return point_of(&BBox::new(p(0.0, 0.0), p(m.bed_w, m.bed_h)), a);
        }
        if x.is_finite() && y.is_finite() { p(x.clamp(0.0, m.bed_w), y.clamp(0.0, m.bed_h)) } else { p(0.0, 0.0) }
    }
    /// What is burnt on one sheet; on a hidden sheet, what would be.
    fn drawn(&self, sheet: u32) -> BBox {
        let all: Vec<&Object> = self.project.objects.iter().filter(|o| o.sheet == sheet && self.project.step(o.step).is_some_and(|s| s.enabled)).collect();
        let shown = all.iter().any(|o| o.visible);
        all.iter().filter(|o| o.visible || !shown).fold(BBox::EMPTY, |b, o| b.union(&o.tight_bbox()))
    }

    /// Put the design on the origin with its chosen point, everything on a sheet together.
    fn to_origin(&mut self) {
        let (zero, now) = (self.zero(), self.sheets().0);
        let mut sheets: Vec<u32> = self.project.objects.iter().map(|o| o.sheet).collect();
        sheets.sort();
        sheets.dedup();
        for sheet in sheets {
            let b = self.drawn(sheet);
            if b.is_empty() {
                continue;
            }
            let d = zero - point_of(&b, self.settings.anchor);
            for o in self.project.objects.iter_mut().filter(|o| o.sheet == sheet) {
                o.xf = o.xf.then(Affine::translate(d.x, d.y));
            }
            if sheet == now {
                if let Some(a) = &mut self.project.art {
                    (a.x, a.y) = (a.x + d.x, a.y + d.y);
                }
                for g in &mut self.project.guides {
                    g.at += if g.upright { d.x } else { d.y };
                }
                let m = &self.settings.machine;
                if !BBox::new(p(0.0, 0.0), p(m.bed_w, m.bed_h)).grow(0.05, 0.05).contains(&b.translated(d)) {
                    self.toast(WARN, "From there the design sticks out of the laser's work area. Move the head, or choose another point of the design next to Start.");
                }
            }
        }
    }

    /// X 0, Y 0 is where the head is now, and the design goes there: it burns where it is shown.
    /// The machine keeps its own zero in the corner, or it would no longer know the bed.
    pub fn origin_at_head(&mut self) {
        let (ready, lost) = {
            let s = self.laser.view();
            (s.state == State::Idle && !s.busy(), s.lost)
        };
        if !ready {
            return self.toast(WARN, "The laser is not ready. Wait until the head stands still.");
        }
        let (mut q, m) = (self.head(), &self.settings.machine);
        if lost {
            // Nobody knows where on the bed this is. Take a place where the design fits and tell the machine.
            let b = self.drawn(self.sheets().0);
            let (w, h) = if b.is_empty() { (0.0, 0.0) } else { (b.w(), b.h()) };
            let fit = |v: f64, size: f64, a: u8, bed: f64| {
                let before = size * a as f64 / 2.0;
                v.min(bed - size + before).max(before).clamp(0.0, bed)
            };
            q = p(fit(q.x, w, self.settings.anchor.0, m.bed_w), fit(q.y, h, self.settings.anchor.1, m.bed_h));
            self.laser.send(Cmd::Line(zero_at(m.to_machine(q))));
        }
        // Belts stop within a fraction of a millimetre, also at the edge.
        if !BBox::new(p(-0.5, -0.5), p(m.bed_w + 0.5, m.bed_h + 0.5)).contains_pt(q) {
            self.toast(WARN, "The head is outside the laser's work area, so its position cannot be right. Home it or correct the zero point first.");
            return;
        }
        self.settings.zero = (q.x, q.y);
        self.settings.origin = None;
        self.settings.at_head = true;
        self.target = self.zero();
        if lost {
            self.toast(WARN, "The origin is here now. The laser had lost its position, so the edges of the bed on the screen may not be right: check with Show outline.");
        } else {
            self.toast(GOOD, if self.project.objects.is_empty() { "The origin is here now. What you add goes here." } else { "The origin is here now, and the design burns where it is shown" });
        }
        self.to_origin();
    }
    /// Which of the 3 x 3 points of the bed is X 0, Y 0, if it is one of them.
    fn origin(&self) -> Option<(u8, u8)> {
        self.settings.origin.or_else(|| (self.zero() == p(0.0, 0.0)).then_some((0, 0)))
    }
    /// Choose the place that coordinates are counted from. Nothing moves, and jobs burn where they are drawn.
    fn origin_picker(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let now = self.origin();
            if let Some(a) = anchor_picker(ui, now, "Origin of the bed", "Click the corner, edge or centre of the bed that is X 0, Y 0. The rulers and all coordinates count from there. Nothing moves.") {
                self.settings.origin = Some(a);
                self.settings.at_head = false;
            }
            ui.vertical(|ui| {
                ui.label(now.map_or("Where you set it", bed_point));
                let z = self.zero();
                small(ui, &format!("{:.1} mm from the left, {:.1} mm from the front", z.x, z.y));
            });
        });
    }

    pub fn go_to(&mut self, q: P) {
        let m = &self.settings.machine;
        let q = p(q.x.clamp(0.0, m.bed_w), q.y.clamp(0.0, m.bed_h));
        if self.zero_blocks(BBox::new(q, q)) {
            return;
        }
        let m = &self.settings.machine;
        let q = m.to_machine(q);
        self.laser.send(Cmd::Goto { x: q.x, y: q.y, feed: m.max_feed[0].min(m.max_feed[1]) * 0.8 });
    }

    /// The user points at a place: go there with the laser off, unless the machine is busy or not ready.
    pub fn move_to(&mut self, q: P) {
        let (on, state, busy, pointer) = {
            let s = self.laser.view();
            (s.connected(), s.state, s.busy(), s.pointer)
        };
        let m = &self.settings.machine;
        if !on {
            self.dialog = Dialog::Connect;
        } else if busy {
            self.toast(WARN, "The laser is working. Move the head when the job is finished.");
        } else if !matches!(state, State::Idle | State::Jog) {
            self.toast(WARN, "The laser is not ready to move. See Move laser on the right.");
        } else if !BBox::new(p(0.0, 0.0), p(m.bed_w, m.bed_h)).contains_pt(q) {
            self.toast(WARN, "That is outside the laser's work area.");
        } else {
            if pointer {
                self.toggle_pointer(false);
            }
            self.target = q;
            self.go_to(q);
        }
    }

    pub fn connect(&mut self, t: Target) {
        if let Target::Serial(s) = &t {
            self.settings.last_port = Some(s.clone());
        }
        self.laser.send(Cmd::Connect(t, self.settings.machine.baud));
    }

    pub fn launch(&mut self, job: Arc<Job>, shift: P, from: usize, label: String) {
        let (park, z0) = match (from > 0, &self.last_burn) {
            (true, Some(b)) => (b.park, b.z0),
            _ => {
                let s = self.laser.view();
                (s.wpos(), s.z())
            }
        };
        self.last_burn = Some(LastBurn { job: job.clone(), shift, label: label.clone(), park, z0 });
        self.note_burn(&label, from);
        self.whole = from == 0;
        self.fair = from == 0 && !passing(&label) && !self.practising();
        // Forget the previous job first, or its "finished" would be taken for this one's.
        self.laser.view().progress = None;
        self.last_phase = None;
        self.laser.send(Cmd::Start(Box::new(Start {
            job,
            machine: self.settings.machine.clone(),
            shift,
            from,
            label,
            park: Some(park),
            z0: Some(z0),
        })));
    }

    /// Trace the outline of what is about to burn, with a dim visible dot.
    pub fn frame_job(&mut self, job: &Job, shift: P, exact: bool) {
        let m = &self.settings.machine;
        let Some(b) = job.burn else { return };
        let mut pts = if exact { job.hull.clone() } else { b.corners().to_vec() };
        for q in &mut pts {
            let v = *q + shift;
            *q = p(v.x.clamp(0.0, m.bed_w), v.y.clamp(0.0, m.bed_h));
        }
        let Some(first) = pts.first().copied() else { return };
        pts.push(first);
        let mut j = Job::default();
        j.event(Event::Step { name: "Outline".into(), kind: OpKind::Score, dynamic: false, air: false });
        let f = m.max_feed[0].min(m.max_feed[1]).min(6000.0);
        let s = crate::cam::power(m.pointer_power);
        for (i, q) in pts.iter().enumerate() {
            j.push(*q, f, if i == 0 { RAPID } else { s });
        }
        j.finish(m);
        let keep = self.last_burn.take();
        self.launch(Arc::new(j), p(0.0, 0.0), 0, "Outline".into());
        self.last_burn = keep;
    }

    /// After homing the controller knows the true position. If the work coordinates then put the job outside the
    /// machine's travel, returns the command that puts zero back on the bed corner.
    fn zero_fix(&self, s: &crate::grbl::Shared, b: BBox) -> Option<String> {
        let travel = [*s.settings.get(&130)?, *s.settings.get(&131)?];
        if !s.homed || travel.iter().any(|t| *t < 10.0) {
            return None;
        }
        let m = &self.settings.machine;
        let (a, c) = (m.to_machine(b.min), m.to_machine(b.max));
        let spans = [(a.x.min(c.x), a.x.max(c.x)), (a.y.min(c.y), a.y.max(c.y))];
        let mut wrong = false;
        let zero: [f64; 2] = std::array::from_fn(|i| {
            // Many machines count from 0 down to minus the travel after homing.
            let lo = if s.mpos[i] < -0.5 { -travel[i] } else { 0.0 };
            wrong |= spans[i].0 + s.wco[i] < lo - 0.5 || spans[i].1 + s.wco[i] > lo + travel[i] + 0.5;
            lo
        });
        wrong.then(|| format!("G92.1\nG10L2P1X{:.3}Y{:.3}", zero[0], zero[1]))
    }

    /// Is the zero point so wrong that going there would run into the frame? Says so if it is.
    fn zero_blocks(&mut self, b: BBox) -> bool {
        let wrong = self.zero_fix(&self.laser.view(), b).is_some();
        if wrong {
            self.side = SideTab::Move;
            self.toast(WARN, "The laser's zero point is not at the corner of the bed. Correct it under Move laser first.");
        }
        wrong
    }

    /// Problems to show before burning: (blocking, message).
    pub fn checks(&self, job: &Job, shift: P, on_bed: bool) -> Vec<(bool, String)> {
        let m = &self.settings.machine;
        let mut v = vec![];
        let s = self.laser.view();
        if !s.connected() {
            v.push((true, "The laser is not connected.".to_string()));
        } else if s.state == State::Alarm {
            v.push((true, crate::grbl::alarm_text(s.alarm.unwrap_or(0)).into()));
        } else if matches!(s.state, State::Hold | State::Door) && !s.busy() {
            v.push((true, "The laser is paused, or its lid is open.".into()));
        } else if s.state == State::Jog {
            v.push((true, "The head is still moving.".into()));
        }
        if s.lost && s.connected() {
            v.push((false, "The laser may have lost its position, so the job could end up in the wrong place. Home it, or move the head to where the design should start and press Origin at the laser.".into()));
        }
        if self.planning && matches!(self.burn, Burn::Design) {
            v.push((true, "Still preparing the job…".into()));
        }
        if self.nesting.is_some() && matches!(self.burn, Burn::Design) {
            v.push((true, "The pieces are still being fitted together.".into()));
        }
        if let Some(b) = job.burn {
            let bed = BBox::new(p(0.0, 0.0), p(m.bed_w, m.bed_h)).grow(0.05, 0.05);
            if !bed.contains(&b.translated(shift)) {
                v.push((true, "Part of the job lies outside the laser's work area. Move or shrink it.".into()));
            } else if !on_bed && job.travel.is_some_and(|t| !bed.contains(&t.translated(shift))) {
                v.push((true, "The job is so close to the edge that the head has no room to speed up. Move it inwards by about a centimetre, or engrave slower.".into()));
            }
        } else {
            v.push((true, "There is nothing to burn yet.".into()));
        }
        if s.laser_mode_off() {
            // Without it the head stops with the beam on at every change of power.
            let raster = job.events.iter().any(|e| matches!(&e.1, Event::Step { kind, .. } if kind.is_raster()));
            v.push((raster, "Laser mode is switched off in your laser's settings ($32 is not 1). The beam would burn dark spots.".into()));
        } else if s.connected() && s.settings_rev > 0 && s.settings.get(&32) != Some(&1.0) {
            v.push((false, "Your laser did not confirm that laser mode is on ($32=1). Without it the beam can stay on while the head stands still.".into()));
        }
        if !m.dynamic_power || (matches!(self.burn, Burn::Design) && self.project.constant_power) {
            v.push((false, "Constant power (M3): if the head stalls or stops, the beam can stay on and start a fire. Never leave the laser alone.".into()));
        }
        if self.pieces_overlap() && matches!(self.burn, Burn::Design) {
            v.push((false, "Some pieces overlap and would be cut through. Move them apart first.".into()));
        }
        if job.burn.is_some_and(|b| self.zero_fix(&s, b.translated(shift)).is_some()) {
            v.push((false, "The laser's zero point is not at the corner of the bed, probably set by another program. The job would end up in the wrong place.".into()));
        }
        if crate::materials::MATERIALS.iter().any(|q| q.danger && q.name == self.project.material) {
            v.push((true, "Never laser this material: it releases poisonous gas.".into()));
        }
        v.extend(job.notes.iter().map(|n| (false, n.clone())));
        v
    }

    fn watch_laser(&mut self) {
        let (rev, notices, phase) = {
            let mut s = self.laser.view();
            (s.settings_rev, s.notices.drain(..).collect::<Vec<_>>(), s.progress.as_ref().map(|q| (q.phase.clone(), q.label.clone())))
        };
        if let (Some(b), Some((Phase::Running, _))) = (&mut self.burnt, &phase) {
            b.over = self.laser.view().over;
        }
        if phase.as_ref().is_some_and(|q| q.0 == Phase::Running) {
            let s = self.laser.view();
            // The first reports may still tell what an earlier job was set to.
            let begun = s.progress.as_ref().is_some_and(|q| q.started.elapsed() > Duration::from_secs(2));
            self.fair &= !begun || matches!(s.over[0], 0 | 100);
        }
        for n in notices {
            self.toast(WARN, n);
        }
        if rev != self.seen_settings {
            self.seen_settings = rev;
            self.adopt_settings();
        }
        let ph = phase.as_ref().map(|q| q.0.clone());
        if ph != self.last_phase {
            self.last_phase = ph.clone();
            let label = phase.map(|q| q.1).unwrap_or_default();
            match ph {
                Some(Phase::Done) if !passing(&label) => {
                    self.learn_time();
                    let (now, count) = self.sheets();
                    if label == "Design" && now + 1 < count {
                        self.toast(GOOD, format!("Sheet {} of {count} is finished. Put in the next one and switch to it under Pieces.", now + 1));
                    } else {
                        self.toast(GOOD, format!("{label} is finished"));
                    }
                    if label == "Design" {
                        // The practice laser burns nothing, so there is nothing to give thanks for.
                        if !self.practising() {
                            self.job_went_well();
                        }
                        self.ask_quality();
                    } else if let Burn::Test { pass, .. } = &self.burn {
                        self.tests.finished(*pass);
                    }
                }
                Some(Phase::Failed(e)) => self.toast(BAD, e),
                _ => {}
            }
        }
    }

    /// Take over what the controller knows about itself, so nobody has to type it in.
    fn adopt_settings(&mut self) {
        let s = self.laser.view().settings.clone();
        let m = &mut self.settings.machine;
        let old = (m.bed_w, m.bed_h);
        let get = |k: u32, lo: f64, hi: f64| s.get(&k).copied().filter(|v| (lo..=hi).contains(v));
        if let Some(v) = get(30, 1.0, 65000.0) {
            m.s_max = v;
        }
        for i in 0..2 {
            if let Some(v) = get(110 + i as u32, 100.0, 60000.0) {
                m.max_feed[i] = v;
            }
            if let Some(v) = get(120 + i as u32, 10.0, 30000.0) {
                m.accel[i] = v;
            }
        }
        if let (Some(w), Some(h)) = (get(130, 50.0, 3000.0), get(131, 50.0, 3000.0)) {
            (m.bed_w, m.bed_h) = (w, h);
        }
        if old != (m.bed_w, m.bed_h) {
            let t = format!("Your laser reports a work area of {:.0} × {:.0} mm. Kerfly now uses that size.", m.bed_w, m.bed_h);
            self.toast(GOOD, t);
            self.fit_view();
        }
    }

    // ------------------------------------------------------------ frame

    pub fn show(&mut self, ui: &mut Ui) {
        let want = (self.settings.dark, self.settings.zoom);
        if self.themed != Some(want) {
            apply(ui.ctx(), want.0);
            ui.ctx().set_zoom_factor(want.1);
            self.themed = Some(want);
        }
        // One faulty widget or file must not end the program, least of all during a burn.
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.frame(ui)));
        if r.is_err() {
            let now = Instant::now();
            self.crashes.retain(|t| now.duration_since(*t) < Duration::from_secs(10));
            self.crashes.push(now);
            self.drag = None;
            self.dialog = Dialog::None;
            self.selection.clear();
            self.textures.clear();
            self.project = if self.crashes.len() > 3 { self.undo.pop().unwrap_or_default() } else { self.committed.clone() };
            if self.crashes.len() > 8 {
                let _ = self.committed.save(&home().join("recovery.kerfly"));
                self.laser.send(Cmd::Stop);
                self.tab = Tab::Design;
            }
            self.toast(BAD, "Something went wrong. Your design was kept, and a report was written to crash.log.");
            ui.ctx().request_repaint();
        }
    }

    fn frame(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.watch_laser();
        self.watch_check(&ctx);
        self.receive(&ctx);
        self.handle_close(&ctx);
        self.shortcuts(ui);
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            self.open_path(f.path(), None, &ctx);
        }
        let bar = Frame::new().fill(ui.visuals().panel_fill).inner_margin(Margin::symmetric(12, 8));
        Panel::top("top").frame(bar).show(ui, |ui| self.top_bar(ui));
        Panel::bottom("bottom").frame(bar.inner_margin(Margin::symmetric(12, 10))).show(ui, |ui| self.bottom_bar(ui));
        if self.tab == Tab::Design {
            Panel::left("tools").resizable(false).exact_size(76.0).frame(bar.inner_margin(Margin::symmetric(6, 8))).show(ui, |ui| self.palette(ui));
        }
        self.project.hold();
        let side = bar.inner_margin(Margin::symmetric(10, 10));
        Panel::right("side").resizable(false).exact_size(332.0).frame(side).show(ui, |ui| {
            ui.set_width(312.0);
            // Moving the head is needed all the time, so it never scrolls away.
            Panel::bottom("move pad").resizable(false).frame(Frame::new().inner_margin(Margin { left: 0, right: 0, top: 8, bottom: 0 })).show(ui, |ui| self.move_pad(ui));
            if self.tab == Tab::Tests {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.tests_side(ui));
            } else {
                segmented(ui, &mut self.side, &[(SideTab::Job, "Job", "What to burn and how"), (SideTab::Move, "Move laser", "Position the laser head")]);
                egui::ScrollArea::vertical().id_salt(self.side as u8).auto_shrink([false, false]).show(ui, |ui| match self.side {
                    SideTab::Job => self.job_side(ui),
                    SideTab::Move => self.move_side(ui),
                });
            }
        });
        egui::CentralPanel::no_frame().show(ui, |ui| match self.tab {
            Tab::Design => self.design_canvas(ui),
            Tab::Preview => self.preview_canvas(ui),
            Tab::Tests => self.tests_canvas(ui),
        });
        self.project.hold();
        self.quality_question(&ctx);
        self.donation_question(&ctx);
        self.dialogs(&ctx);
        self.show_toasts(&ctx);
        self.housekeeping(&ctx);
    }

    fn receive(&mut self, ctx: &egui::Context) {
        while let Ok((name, r, at)) = self.loads.1.try_recv() {
            self.loading = self.loading.saturating_sub(1);
            match r {
                Ok(g) => self.place(g, at),
                Err(e) => self.toast(BAD, format!("{name}: {e}")),
            }
        }
        self.receive_nest(ctx);
        while let Ok(o) = self.planner.rx.try_recv() {
            match o {
                Out::Planned(g, j) if g == self.plan_id => {
                    self.job = j;
                    self.planning = false;
                    self.preview_wanted = None;
                    self.preview = None;
                    self.rendering = false;
                }
                Out::Rendered(g, q) if g == self.render_id => {
                    self.rendering = false;
                    let px = q.burn.iter().map(|v| Color32::from_rgba_unmultiplied(58, 32, 16, *v)).collect();
                    let t = ctx.load_texture("preview", egui::ColorImage::new([q.w, q.h], px), egui::TextureOptions::LINEAR);
                    self.preview = Some((t, q.area));
                }
                _ => {}
            }
        }
    }

    fn handle_close(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            if self.laser.view().busy() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.dialog = Dialog::CloseWhileBurning;
            } else if self.unsaved() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.dialog = Dialog::Unsaved(After::Quit);
            } else if self.dialog != Dialog::Recover {
                forget_recovery();
            }
        }
    }

    /// Called when the window is really closing: leave the machine dark and still.
    pub fn shutdown(&mut self) {
        self.settings.save();
        if self.laser.view().connected() {
            self.laser.send(Cmd::Disconnect);
            let t = Instant::now();
            while self.laser.view().connected() && t.elapsed() < Duration::from_secs(4) {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    fn housekeeping(&mut self, ctx: &egui::Context) {
        let idle = self.drag.is_none() && !ctx.input(|i| i.pointer.any_down());
        if idle && self.watts != self.settings.machine.watts {
            self.watts = self.settings.machine.watts;
            if !self.project.material.is_empty() {
                self.use_material(self.project.material.clone());
                self.toast(GOOD, format!("Speeds and powers now suit a {} W laser", self.watts));
            }
        }
        if idle && self.project != self.committed {
            self.tidy_sheets();
            self.fit_clips();
            self.learn();
            // A typed word or a series of nudges is one step to undo, not twenty.
            let arrows = [Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown];
            let typing = ctx.egui_wants_keyboard_input() || ctx.input(|i| arrows.iter().any(|k| i.key_down(*k)));
            let old = std::mem::replace(&mut self.committed, self.project.clone());
            if !typing || self.last_edit.elapsed() > Duration::from_millis(1200) || self.undo.is_empty() {
                self.undo.push(old);
            }
            self.last_edit = Instant::now();
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.planned_for = None;
        }
        let stale = self.planned_for.as_ref() != Some(&self.settings.machine);
        if idle && stale {
            self.overlap.set(None);
            self.plan_id = self.planner.plan(&self.committed, &self.settings.machine, true);
            self.planned_for = Some(self.settings.machine.clone());
            self.planning = true;
        }
        if idle && self.settings != self.saved_settings {
            self.settings.save();
            self.saved_settings = self.settings.clone();
        }
        if self.last_autosave.elapsed() > Duration::from_secs(20) && self.dialog != Dialog::Recover {
            self.last_autosave = Instant::now();
            if self.committed != self.autosaved && self.unsaved() {
                self.autosaved = self.committed.clone();
                let q = self.committed.clone();
                std::thread::spawn(move || q.save(&home().join("recovery.kerfly")));
            }
        }
        if self.committed != self.autosaved {
            ctx.request_repaint_after(Duration::from_secs(21));
        }
    }

    // ------------------------------------------------------------ bars

    fn top_bar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new("Kerfly").strong().size(19.0).color(ACCENT));
            ui.add_space(8.0);
            if ui.add(icon_btn(Icon::New, "New project")).clicked() {
                self.guarded(After::New, &ctx);
            }
            if ui.add(icon_btn(Icon::Open, "Open project")).clicked() {
                self.guarded(After::Open, &ctx);
            }
            if ui.add(icon_btn(Icon::Save, "Save project")).clicked() {
                self.save(false);
            }
            ui.add_space(6.0);
            if ui.add_enabled(!self.undo.is_empty(), icon_btn(Icon::Undo, "Undo")).clicked() {
                self.undo();
            }
            if ui.add_enabled(!self.redo.is_empty(), icon_btn(Icon::Redo, "Redo")).clicked() {
                self.redo();
            }
            ui.add_space(14.0);
            for (t, n) in [(Tab::Design, "Design"), (Tab::Preview, "Preview"), (Tab::Tests, "Focus & tests")] {
                let b = Btn { icon: None, text: n, tip: "", size: vec2(if t == Tab::Tests { 118.0 } else { 86.0 }, 32.0), fill: None, on: self.tab == t, stacked: false };
                if ui.add(b).clicked() {
                    self.tab = t;
                    self.fit_view();
                    self.selection.clear();
                    self.click_to_move = false;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(icon_btn(Icon::Gear, "Settings")).clicked() {
                    self.dialog = Dialog::Setup;
                }
                self.donate_button(ui);
                let (color, text) = {
                    let s = self.laser.view();
                    match (&s.conn, s.state) {
                        (Conn::Off, _) => (Color32::GRAY, "Connect laser".to_string()),
                        (Conn::Lost(_), _) => (BAD, "Not connected".into()),
                        (Conn::Connecting(n), _) => (WARN, format!("Looking at {}…", short(n))),
                        (_, State::Alarm) => (BAD, "Locked".into()),
                        (_, State::Idle) => (GOOD, "Laser ready".into()),
                        (_, State::Hold) => (WARN, "Paused".into()),
                        (_, State::Unknown) => (WARN, "Connecting…".into()),
                        (_, State::Door) => (WARN, "Lid open".into()),
                        _ => (ACCENT, if s.busy() { "Burning".into() } else { "Moving".into() }),
                    }
                };
                if pill(ui, color, &text).clicked() {
                    self.dialog = Dialog::Connect;
                }
                if self.loading > 0 || self.planning {
                    ui.spinner();
                }
            });
        });
    }

    fn palette(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.spacing_mut().item_spacing.y = 4.0;
        let tool = |ui: &mut Ui, icon, text, tip| ui.add(Btn { icon: Some(icon), text, tip, size: vec2(64.0, 54.0), fill: None, on: false, stacked: true }).clicked();
        if tool(ui, Icon::Import, "Import", "Add a picture or drawing (SVG, DXF, PNG, JPG…)") {
            self.ask_open(&ctx, false);
        }
        if tool(ui, Icon::Designs, "Designs", "Start from a ready-made design") {
            self.open_gallery();
        }
        if tool(ui, Icon::Designer, "Designer", "Design an engraving: templates, quotes, borders, and an area of an exact size") {
            self.open_studio();
        }
        if tool(ui, Icon::Clipart, "Clipart", "Add a line drawing: corners, wreaths, flowers, animals…") {
            self.dialog = Dialog::Clipart;
        }
        if tool(ui, Icon::Text, "Text", "Add text") {
            self.add_text();
        }
        if tool(ui, Icon::Rect, "Box", "Add a rectangle") {
            self.add_shape(Path::rect(0.0, 0.0, 50.0, 30.0), "Box");
        }
        if tool(ui, Icon::Circle, "Circle", "Add a circle") {
            self.add_shape(Path::ellipse(p(20.0, 20.0), 20.0, 20.0), "Circle");
        }
        ui.separator();
        let tip = "Click on the bed and the laser head goes there, with the laser off";
        if ui.add(Btn { icon: Some(Icon::Dot), text: "Move to", tip, size: vec2(64.0, 54.0), fill: None, on: self.click_to_move, stacked: true }).clicked() {
            self.click_to_move = !self.click_to_move;
            if self.click_to_move {
                self.selection.clear();
                self.side = SideTab::Move;
            }
        }
        if tool(ui, Icon::Fit, "Show all", "Show the whole bed (F)") {
            self.fit_view();
        }
    }

    fn bottom_bar(&mut self, ui: &mut Ui) {
        let q = self.laser.view().progress.clone();
        match q {
            Some(q) if q.active() || (!matches!(q.phase, Phase::Done) && self.last_burn.is_some() && !passing(&q.label)) => self.progress_bar(ui, q),
            _ => self.start_bar(ui),
        }
    }

    pub(super) fn practising(&self) -> bool {
        matches!(&self.laser.view().conn, Conn::On(n) if n.starts_with("Practice"))
    }

    /// The burn is done: keep how long it took.
    fn learn_time(&mut self) {
        let worked = self.laser.view().progress.as_ref().map(|q| q.worked().as_secs_f64());
        if let (true, Some(b), Some(t)) = (std::mem::take(&mut self.fair), &self.last_burn, worked) {
            crate::timing::remember(&mut self.settings.burns, &b.job, t);
        }
    }

    /// How long a job will take, by what earlier burns took.
    pub fn time_for(&self, job: &Arc<Job>) -> crate::timing::Estimate {
        let mut known = self.print.borrow_mut();
        let print = match known.iter().find(|q| std::ptr::eq(q.0.as_ptr(), Arc::as_ptr(job))) {
            Some(q) => q.1,
            None => {
                let v = crate::timing::print(job);
                known.insert(0, (Arc::downgrade(job), v));
                known.truncate(4);
                v
            }
        };
        crate::timing::estimate(&self.settings.burns, job, print)
    }

    fn progress_bar(&mut self, ui: &mut Ui, q: crate::grbl::Progress) {
        let job = if passing(&q.label) { None } else { self.last_burn.as_ref().map(|b| b.job.clone()) };
        let frac = match &job {
            Some(j) if j.seconds > 0.0 => (j.time_at(q.index) / j.seconds).clamp(0.0, 1.0),
            _ => q.index as f64 / q.total.max(1) as f64,
        };
        ui.horizontal(|ui| {
            let head = match &q.phase {
                Phase::Running => q.label.clone(),
                Phase::Paused => "Paused".into(),
                Phase::Stopping => "Stopping…".into(),
                Phase::Stopped => format!("{} was stopped", q.label),
                _ => format!("{} did not finish", q.label),
            };
            ui.vertical(|ui| {
                ui.set_width(230.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(head).strong());
                let left = job.as_ref().filter(|_| q.active()).map(|j| {
                    let total = self.time_for(j).seconds;
                    // A burn that continues an earlier one has no pace of its own yet.
                    let worked = if self.whole { q.worked().as_secs_f64() } else { j.time_at(q.index) * total / j.seconds.max(1e-9) };
                    crate::timing::left((j.time_at(q.index), j.seconds), total, worked)
                });
                small(ui, &match left {
                    Some(s) => format!("{:.0} %, about {} left", frac * 100.0, duration(s)),
                    None => format!("{:.0} % done", frac * 100.0),
                });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if q.active() {
                    if ui.add(big_btn(Icon::Stop, "Stop", BAD)).clicked() {
                        self.laser.send(Cmd::Stop);
                    }
                    if q.phase == Phase::Paused {
                        if ui.add(big_btn(Icon::Play, "Continue", GOOD)).clicked() {
                            self.laser.send(Cmd::Resume);
                        }
                    } else if ui.add(big_btn(Icon::Pause, "Pause", Color32::from_rgb(92, 99, 112))).clicked() {
                        self.laser.send(Cmd::Pause);
                    }
                    if !passing(&q.label) {
                        let over = self.laser.view().over;
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (i, text, reset) in [(1, "Power", 0x99u8), (0, "Speed", 0x90)] {
                            ui.add_space(8.0);
                            if ui.button("+").on_hover_text(format!("{text} up 10 %")).clicked() {
                                self.laser.send(Cmd::Adjust(reset + 1));
                            }
                            let v = if over[i] == 0 { 100 } else { over[i] };
                            if ui.add(egui::Label::new(format!("{text} {v} %")).sense(Sense::click())).on_hover_text("Adjusts the burn while it runs. Click to go back to 100 %").clicked() {
                                self.laser.send(Cmd::Adjust(reset));
                            }
                            if ui.button("−").on_hover_text(format!("{text} down 10 %")).clicked() {
                                self.laser.send(Cmd::Adjust(reset + 2));
                            }
                        }
                    }
                } else {
                    if ui.add(Btn { icon: None, ..big_btn(Icon::Stop, "Done", Color32::from_rgb(92, 99, 112)) }).clicked() {
                        self.laser.view().progress = None;
                    }
                    let (state, unsure, planner) = {
                        let s = self.laser.view();
                        (s.state, s.unsure, s.planner)
                    };
                    if state == State::Alarm {
                        self.unlock_buttons(ui);
                    }
                    if unsure {
                        ui.add(egui::Label::new("The exact position was lost, so this burn cannot be continued.").wrap());
                    } else if let (Some(b), true) = (self.last_burn.clone(), state == State::Idle && q.index > 0) {
                        let tip = "Continues where it stopped. Only use this if the material has not moved.";
                        if ui.add(big_btn(Icon::Play, "Continue burn", GOOD).size(150.0, 40.0)).on_hover_text(tip).clicked() {
                            // Moves the controller had accepted but not carried out are gone; a few more hide the seam.
                            let from = q.index.saturating_sub(planner.max(15) + 3).max(1);
                            self.launch(b.job, b.shift, from, b.label);
                        }
                    }
                }
                ui.add_space(8.0);
                let w = ui.available_width() - 8.0;
                ui.add(egui::ProgressBar::new(frac as f32).desired_width(w.max(40.0)).desired_height(14.0).fill(if q.active() { ACCENT } else { Color32::GRAY }));
            });
        });
        if q.active() {
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }
    }

    fn start_bar(&mut self, ui: &mut Ui) {
        let (job, shift) = match self.tab {
            Tab::Tests => match self.tests.current(&self.settings.machine) {
                Some((j, at)) => (j, at),
                None => (Arc::new(Job::default()), p(0.0, 0.0)),
            },
            _ => (self.job.clone(), p(0.0, 0.0)),
        };
        let wide = ui.available_width() > 940.0;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width(if wide { 210.0 } else { 130.0 });
                ui.spacing_mut().item_spacing.y = 2.0;
                match job.burn {
                    Some(b) => {
                        let e = self.time_for(&job);
                        let (how, tip) = match e.source {
                            crate::timing::Source::Calculated => ("", "Calculated from the speeds. After the first burns, Kerfly knows how long your laser really takes.".to_string()),
                            crate::timing::Source::Same(n) => (", timed before", format!("You burnt exactly this {}. This is how long it took then.", if n == 1 { "once before".into() } else { format!("{n} times or more") })),
                            crate::timing::Source::Others(n) => (", learned", format!("Learned from your last {n} burn{}. Once you have burnt this design, its own time is used.", if n == 1 { "" } else { "s" })),
                        };
                        ui.label(RichText::new(format!("About {}", duration(e.seconds))).strong()).on_hover_text(&tip);
                        small(ui, &format!("{:.0} × {:.0} mm{}", b.w(), b.h(), if wide { how } else { "" }));
                    }
                    None => {
                        ui.label(RichText::new("Nothing to burn yet").strong());
                        small(ui, if self.tab == Tab::Tests { "Follow the steps on the right" } else { "Import a file or add text to begin" });
                    }
                }
            });
            if self.tab != Tab::Tests {
                let s = self.laser.view().clone();
                let free = s.connected() && s.state == State::Idle && !s.busy();
                if let Some(a) = ui.add_enabled_ui(!s.busy(), |ui| anchor_picker(ui, Some(self.settings.anchor), "Point of the design at the origin", "Which corner, edge or middle of the design sits on the origin")).inner {
                    self.settings.anchor = a;
                    if self.settings.at_head {
                        self.to_origin();
                    }
                }
                ui.vertical(|ui| {
                    ui.set_width(150.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let tip = "Makes the place where the head is now the origin (X 0, Y 0) and puts the design there. The laser does not move.";
                    if ui.add_enabled(free, egui::Button::new("Origin at the laser")).on_hover_text(tip).on_disabled_hover_text("Connect the laser and wait until it stands still").clicked() {
                        self.origin_at_head();
                    }
                    ui.label(RichText::new("Burns where it is drawn").small().weak()).on_hover_text("What you see on the bed is where the laser burns. Drag the design to burn it elsewhere.");
                });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let ready = !job.is_empty();
                if ui.add_enabled(ready, big_btn(Icon::Play, "Start", GOOD)).clicked() {
                    self.burn = if self.tab == Tab::Tests {
                        Burn::Test { label: self.tests.title().into(), at: shift, pass: self.tests.pass }
                    } else {
                        Burn::Design
                    };
                    self.dialog = if self.laser.view().connected() { Dialog::Start } else { Dialog::Connect };
                }
                let ok = ready && self.laser.view().connected() && self.laser.view().state == State::Idle;
                let b = Btn { fill: None, tip: "The laser draws a box around the job with a dim dot, so you can place your material", ..big_btn(Icon::Frame, "Show outline", ACCENT).size(140.0, 40.0) };
                if ui.add_enabled(ok, b).clicked() {
                    let exact = ui.input(|i| i.modifiers.shift);
                    if !job.burn.is_some_and(|b| self.zero_blocks(b.translated(shift))) {
                        self.frame_job(&job, shift, exact);
                    }
                }
            });
        });
    }

    // ------------------------------------------------------------ preview tab

    fn preview_canvas(&mut self, ui: &mut Ui) {
        let job = self.job.clone();
        let live = {
            let s = self.laser.view();
            s.progress.as_ref().filter(|q| q.active() && q.label == "Design").map(|q| (q.index, q.shift))
        };
        if live.is_none() {
            Panel::bottom("timeline").frame(Frame::new().fill(ui.visuals().panel_fill).inner_margin(Margin::symmetric(14, 8))).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let total = self.time_for(&job).seconds;
                    ui.label(duration(total * self.preview_at));
                    ui.spacing_mut().slider_width = (ui.available_width() - 90.0).max(60.0);
                    ui.add(egui::Slider::new(&mut self.preview_at, 0.0..=1.0).show_value(false)).on_hover_text("Drag to see the order in which things are burnt");
                    ui.label(duration(total));
                });
            });
        }
        let (map, _, pt) = self.bed(ui);
        let upto = match live {
            Some((i, _)) => i / 64 * 64,
            None if self.preview_at >= 1.0 => job.moves.len(),
            None => job.index_at(job.seconds * self.preview_at),
        };
        if live.is_some() {
            self.draw_objects(&map, &pt, true);
        }
        // Match the picture to the screen, in steps of two: thin cuts vanish when a large picture is shrunk.
        let per_mm = (self.view.zoom * ui.ctx().pixels_per_point()).clamp(0.25, 10.0).log2().round().exp2() as f64;
        let size = job.burn.map_or(0.0, |b| b.w().max(b.h()) + 2.0) * per_mm;
        let px = (size as usize).clamp(64, 2000);
        let want = (upto, Arc::as_ptr(&job) as usize, px);
        // One at a time: during a burn the target keeps moving, and restarting would never finish a picture.
        if !job.is_empty() && self.preview_wanted != Some(want) && !self.rendering {
            self.rendering = true;
            self.preview_wanted = Some(want);
            self.render_id = self.planner.render(&job, upto, px);
        }
        if let (Some((t, a)), false) = (&self.preview, job.is_empty()) {
            let shift = live.map(|l| l.1).unwrap_or(p(0.0, 0.0));
            canvas::quad(&pt, t.id(), a.translated(shift).corners().map(|c| map.to(c)), Color32::WHITE);
        }
        if job.is_empty() {
            pt.text(map.rect.center(), Align2::CENTER_CENTER, "Your finished burn will appear here", FontId::proportional(17.0), Color32::from_gray(120));
        } else if self.preview_at < 1.0 && live.is_none() {
            if let Some(m) = job.moves.get(upto.min(job.moves.len() - 1)) {
                pt.circle_filled(map.to(m.p()), 5.0, BAD);
            }
        }
        self.head_marker(&map, &pt);
    }

    pub fn empty_state(&mut self, ui: &mut Ui, rect: egui::Rect) {
        let r = egui::Rect::from_center_size(rect.center(), vec2(330.0, 274.0));
        ui.painter().rect_filled(r, 14.0, ui.visuals().window_fill);
        ui.painter().rect_stroke(r, 14.0, Stroke::new(1.0, Color32::from_gray(200)), egui::StrokeKind::Inside);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(18.0)).layout(Layout::top_down(Align::Center)));
        c.label(RichText::new("Drop a picture or drawing here").size(18.0).strong());
        small(&mut c, "SVG, DXF, PNG, JPG and more");
        c.add_space(8.0);
        if c.add(big_btn(Icon::Import, "Choose a file", ACCENT).size(180.0, 42.0)).clicked() {
            let ctx = ui.ctx().clone();
            self.ask_open(&ctx, false);
        }
        c.add_space(4.0);
        if c.add(Btn { fill: None, ..big_btn(Icon::Designs, "Ready-made designs", ACCENT).size(180.0, 38.0) }).clicked() {
            self.open_gallery();
        }
        c.add_space(2.0);
        if c.add(Btn { fill: None, ..big_btn(Icon::Designer, "Engraving designer", ACCENT).size(180.0, 38.0) }).clicked() {
            self.open_studio();
        }
        c.add_space(2.0);
        if c.button("Add some text").clicked() {
            self.add_text();
        }
    }

    // ------------------------------------------------------------ dialogs

    fn dialogs(&mut self, ctx: &egui::Context) {
        let d = self.dialog.clone();
        if d == Dialog::None {
            return;
        }
        let frame = Frame::new().fill(ctx.global_style().visuals.window_fill).corner_radius(14).inner_margin(Margin::same(20));
        let r = Modal::new(egui::Id::unique("dialog")).frame(frame).show(ctx, |ui| {
            let wide = (ctx.content_rect().width() - 80.0).clamp(560.0, 980.0);
            ui.set_width(if matches!(d, Dialog::Designs | Dialog::Clipart | Dialog::Designer) { wide } else { 440.0 });
            match d {
                Dialog::Designs => self.gallery_dialog(ui, ctx),
                Dialog::Clipart => self.clips_dialog(ui, ctx),
                Dialog::Designer => self.studio_dialog(ui, ctx),
                Dialog::Quality => self.quality_dialog(ui),
                Dialog::Licences => self.licences(ui),
                Dialog::Welcome => self.welcome(ui),
                Dialog::Connect => self.connect_dialog(ui),
                Dialog::Start => self.start_dialog(ui),
                Dialog::Setup => self.setup_dialog(ui),
                Dialog::Unsaved(a) => {
                    title(ui, "Save your changes?");
                    ui.label("This project has changes that are not saved yet.");
                    ui.horizontal(|ui| {
                        if ui.add(Btn { icon: None, ..big_btn(Icon::Save, "Save", GOOD) }).clicked() && self.save(false) {
                            self.after(a.clone(), ctx);
                        }
                        if ui.add(Btn { icon: None, ..big_btn(Icon::Trash, "Don't save", Color32::from_rgb(92, 99, 112)) }).clicked() {
                            self.after(a.clone(), ctx);
                        }
                        if ui.button("Cancel").clicked() {
                            self.dialog = Dialog::None;
                        }
                    });
                }
                Dialog::CloseWhileBurning => {
                    title(ui, "The laser is still burning");
                    ui.label("Closing Kerfly now stops the job and switches the laser off.");
                    ui.horizontal(|ui| {
                        if ui.add(big_btn(Icon::Play, "Keep burning", GOOD).size(150.0, 40.0)).clicked() {
                            self.dialog = Dialog::None;
                        }
                        if ui.add(big_btn(Icon::Stop, "Stop and close", BAD).size(160.0, 40.0)).clicked() {
                            self.laser.send(Cmd::Stop);
                            self.guarded(After::Quit, ctx);
                        }
                    });
                }
                Dialog::Recover => {
                    title(ui, "Restore your last design?");
                    ui.label("Kerfly was closed unexpectedly, but your work was kept.");
                    ui.horizontal(|ui| {
                        let f = home().join("recovery.kerfly");
                        let next = if self.settings.machine.setup_done { Dialog::None } else { Dialog::Welcome };
                        if ui.add(big_btn(Icon::Undo, "Restore", GOOD)).clicked() {
                            match Project::load(&f) {
                                Ok(q) => {
                                    self.replace(q);
                                    self.clean = Project::default();
                                }
                                Err(e) => self.toast(BAD, e),
                            }
                            self.dialog = next;
                            if self.pending.take().is_some() {
                                self.toast(WARN, "Your restored design is open. Save it, then open the other file again.");
                            }
                        } else if ui.button("Start fresh").clicked() {
                            let _ = std::fs::remove_file(f);
                            self.dialog = next;
                            if let Some(f) = self.pending.take() {
                                self.load_project(&f);
                            }
                        }
                    });
                }
                Dialog::SavePreset(mut n) => {
                    title(ui, "Save these settings");
                    small(ui, "They will appear in the material list.");
                    ui.add(egui::TextEdit::singleline(&mut n).hint_text("For example: Birch plywood 4 mm").desired_width(f32::INFINITY));
                    self.dialog = Dialog::SavePreset(n.clone());
                    ui.horizontal(|ui| {
                        let name = n.trim().to_string();
                        if ui.add_enabled(!name.is_empty(), Btn { icon: None, ..big_btn(Icon::Save, "Save", GOOD) }).clicked() {
                            self.settings.presets.retain(|q| q.name != name);
                            self.settings.presets.push(crate::materials::Preset { name: name.clone(), steps: self.project.steps.clone() });
                            self.project.material = name;
                            self.dialog = Dialog::None;
                        }
                        if ui.button("Cancel").clicked() {
                            self.dialog = Dialog::None;
                        }
                    });
                }
                Dialog::None => {}
            }
        });
        let must_answer = matches!(self.dialog, Dialog::Welcome | Dialog::Recover);
        if r.should_close() && !must_answer {
            self.dialog = Dialog::None;
        }
    }

    fn welcome(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Welcome to Kerfly").size(22.0).strong());
        ui.label("Two quick questions and you are ready.");
        ui.add_space(4.0);
        ui.strong("How strong is your laser?");
        ui.horizontal(|ui| {
            for w in [5.0, 10.0, 20.0, 40.0] {
                let on = !self.settings.machine.co2 && self.settings.machine.watts == w;
                let t = format!("{w:.0} W");
                if ui.add(Btn { icon: None, text: &t, tip: "Optical power of the diode, not the power of the adapter", size: vec2(76.0, 36.0), fill: None, on, stacked: false }).clicked() {
                    self.settings.machine.watts = w;
                    self.settings.machine.co2 = false;
                    self.settings.machine.name = format!("{w:.0} W diode laser");
                }
            }
            ui.add(egui::DragValue::new(&mut self.settings.machine.watts).range(0.5..=200.0).speed(0.5).suffix(" W"));
        });
        ui.strong("How large is its work area?");
        self.bed_size(ui);
        small(ui, "Not sure? Leave it: most lasers tell Kerfly their size when you connect.");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.add(big_btn(Icon::Dot, "Connect my laser", ACCENT).size(180.0, 42.0)).clicked() {
                self.settings.machine.setup_done = true;
                self.dialog = Dialog::Connect;
                self.connect(Target::Auto);
            }
            if ui.button("Later").clicked() {
                self.settings.machine.setup_done = true;
                self.dialog = Dialog::None;
            }
        });
    }

    fn bed_size(&mut self, ui: &mut Ui) {
        let m = &mut self.settings.machine;
        let old = (m.bed_w, m.bed_h);
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut m.bed_w).range(20.0..=3000.0).suffix(" mm").prefix("Width "));
            ui.label("×");
            ui.add(egui::DragValue::new(&mut m.bed_h).range(20.0..=3000.0).suffix(" mm").prefix("Depth "));
        });
        if old != (m.bed_w, m.bed_h) {
            self.fit_view();
        }
    }

    fn connect_dialog(&mut self, ui: &mut Ui) {
        if self.ports_at.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            self.ports_at = Some(Instant::now());
            self.ports = crate::grbl::ports();
        }
        ui.ctx().request_repaint_after(Duration::from_secs(2));
        let (conn, version) = {
            let s = self.laser.view();
            (s.conn.clone(), s.version.clone())
        };
        title(ui, "Your laser");
        match &conn {
            Conn::On(n) => {
                note(ui, GOOD, &format!("Connected to {} ({})", short(n), version.split('[').next().unwrap_or("").trim()));
                ui.horizontal(|ui| {
                    if ui.add(Btn { icon: None, ..big_btn(Icon::Dot, "Great", GOOD) }).clicked() {
                        self.dialog = Dialog::None;
                    }
                    if ui.button("Disconnect").clicked() {
                        self.laser.send(Cmd::Disconnect);
                    }
                });
                return;
            }
            Conn::Connecting(n) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("Trying {}…", short(n)));
                });
                return;
            }
            Conn::Lost(e) => note(ui, BAD, e),
            Conn::Off => {
                ui.label("Plug in the USB cable and switch the laser on.");
            }
        }
        if ui.add(big_btn(Icon::Dot, "Find my laser", ACCENT).size(400.0, 44.0)).clicked() {
            self.connect(Target::Auto);
        }
        for (name, desc) in self.ports.clone() {
            if ui.button(format!("{desc}  ({})", short(&name))).clicked() {
                self.connect(Target::Serial(name));
            }
        }
        ui.collapsing("More ways to connect", |ui| {
            ui.horizontal(|ui| {
                ui.label("Wi-Fi address");
                ui.add(egui::TextEdit::singleline(&mut self.net_addr).hint_text("192.168.1.50").desired_width(150.0));
                if ui.add_enabled(!self.net_addr.trim().is_empty(), egui::Button::new("Connect")).clicked() {
                    self.connect(Target::Network(self.net_addr.trim().into()));
                }
            });
            ui.horizontal(|ui| {
                ui.label("USB speed");
                let c = egui::ComboBox::from_id_salt("baud").selected_text(self.settings.machine.baud.to_string()).show_ui(ui, |ui| {
                    for b in [115200u32, 230400, 250000, 460800, 921600] {
                        ui.selectable_value(&mut self.settings.machine.baud, b, b.to_string());
                    }
                });
                name(c.response, "USB speed");
            });
            if ui.button("Use the practice laser").on_hover_text("A simulated machine: try everything without burning anything").clicked() {
                self.connect(Target::Practice(5.0));
            }
        });
    }

    fn start_dialog(&mut self, ui: &mut Ui) {
        let (job, shift, label, on_bed) = match self.burn.clone() {
            Burn::Design => (self.job.clone(), p(0.0, 0.0), "Design".to_string(), true),
            Burn::Test { label, .. } => match self.tests.current(&self.settings.machine) {
                Some((j, at)) => (j, at, label, false),
                None => {
                    self.dialog = Dialog::None;
                    return;
                }
            },
        };
        title(ui, "Ready to burn?");
        if matches!(self.burn, Burn::Design) {
            ui.checkbox(&mut self.project.constant_power, "Constant power for this job (M3)")
                .on_hover_text("Normally off: the power then follows the real speed (M4), which keeps corners clean.");
        }
        let checks = self.checks(&job, shift, on_bed);
        let blocked = checks.iter().any(|c| c.0);
        for (stop, t) in &checks {
            note(ui, if *stop { BAD } else { WARN }, t);
        }
        if self.laser.view().laser_mode_off() && ui.button("Switch laser mode on (recommended)").clicked() {
            self.laser.send(Cmd::Line("$32=1\n$$".into()));
        }
        self.wake_buttons(ui);
        let fix = job.burn.and_then(|b| self.zero_fix(&self.laser.view(), b.translated(shift)));
        self.locate_buttons(ui);
        if let Some(g) = fix {
            if ui.button("Put zero back at the bed corner (recommended)").clicked() {
                self.laser.send(Cmd::Line(g));
            }
        }
        ui.label(format!("This takes about {}.", duration(self.time_for(&job).seconds)));
        for t in ["Goggles on, for everyone in the room", "Material lies flat and the laser is focused", "Air can escape, and you stay nearby until it is done"] {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, ACCENT);
                ui.label(t);
            });
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.add_enabled(!blocked, big_btn(Icon::Play, "Start burning", GOOD).size(170.0, 44.0)).clicked() {
                self.dialog = Dialog::None;
                if self.burn == Burn::Design && self.tab == Tab::Design {
                    self.tab = Tab::Preview;
                    self.preview_at = 1.0;
                }
                self.launch(job, shift, 0, label);
            }
            if ui.button("Not yet").clicked() {
                self.dialog = Dialog::None;
            }
        });
    }

    /// When the position got lost: ways to find it again.
    fn locate_buttons(&mut self, ui: &mut Ui) {
        let s = self.laser.view().clone();
        if !s.lost || s.state != State::Idle {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if s.settings.get(&22).is_some_and(|v| *v != 0.0) && ui.button("Home the laser").clicked() {
                self.laser.send(Cmd::Home);
            }
            if ui.button("The head is at the front left corner now").clicked() {
                self.set_zero_here();
            }
        });
    }

    fn set_zero_here(&mut self) {
        let q = self.settings.machine.to_machine(p(0.0, 0.0));
        self.laser.send(Cmd::Line(zero_at(q)));
    }

    /// Get a locked or paused laser going again.
    fn wake_buttons(&mut self, ui: &mut Ui) {
        let (state, busy) = {
            let s = self.laser.view();
            (s.state, s.busy())
        };
        if state == State::Alarm {
            self.unlock_buttons(ui);
        } else if matches!(state, State::Hold | State::Door) && !busy {
            note(ui, WARN, "The laser is paused, or its lid is open. Close the lid, then continue.");
            if ui.button("Continue").clicked() {
                self.laser.send(Cmd::Resume);
            }
        }
    }

    fn unlock_buttons(&mut self, ui: &mut Ui) {
        let homing = self.laser.view().settings.get(&22).is_some_and(|v| *v != 0.0);
        ui.horizontal(|ui| {
            if homing && ui.button("Home the laser").clicked() {
                self.laser.send(Cmd::Home);
            }
            if ui.button("Unlock").clicked() {
                self.laser.send(Cmd::Unlock);
            }
        });
    }

    fn licences(&mut self, ui: &mut Ui) {
        const PARTS: [(&str, &str); 4] = [
            ("Kerfly", include_str!("../../LICENSE")),
            ("Icons and logos", include_str!("../../clipart/ICONS-LICENSE.txt")),
            ("Fonts", include_str!("../../assets/fonts/LICENSES.txt")),
            ("Libraries", include_str!("../../assets/LIBRARIES.txt")),
        ];
        title(ui, "Licences");
        let tall = (ui.ctx().content_rect().height() - 190.0).clamp(120.0, 460.0);
        egui::ScrollArea::vertical().max_height(tall).auto_shrink([false, false]).show(ui, |ui| {
            for (n, t) in PARTS {
                egui::CollapsingHeader::new(n).show(ui, |ui| {
                    // The texts are long: only the lines in sight are laid out.
                    let lines: Vec<&str> = t.lines().collect();
                    let high = ui.text_style_height(&egui::TextStyle::Small);
                    egui::ScrollArea::both().id_salt(n).max_height(tall - 40.0).show_rows(ui, high, lines.len(), |ui, seen| {
                        for l in &lines[seen] {
                            ui.add(egui::Label::new(RichText::new(*l).small()).extend());
                        }
                    });
                });
            }
        });
        if ui.button("Close").clicked() {
            self.dialog = Dialog::Setup;
        }
    }

    fn setup_dialog(&mut self, ui: &mut Ui) {
        title(ui, "Settings");
        let tall = (ui.ctx().content_rect().height() - 190.0).clamp(120.0, 460.0);
        egui::ScrollArea::vertical().max_height(tall).min_scrolled_height(tall).show(ui, |ui| {
            ui.strong("Machine");
            row(ui, "Laser power", "Optical power, used to suggest settings", |ui| {
                ui.add(egui::DragValue::new(&mut self.settings.machine.watts).range(0.5..=200.0).speed(0.5).suffix(" W"))
            });
            row(ui, "Work area", "", |ui| self.bed_size(ui));
            let m = &mut self.settings.machine;
            row(ui, "Zero corner", "The corner where the machine counts from. If everything comes out mirrored, change this.", |ui| {
                let name = |o| match o {
                    Origin::FrontLeft => "Front left (usual)",
                    Origin::FrontRight => "Front right",
                    Origin::BackLeft => "Back left",
                    Origin::BackRight => "Back right",
                };
                egui::ComboBox::from_id_salt("origin").selected_text(name(m.origin)).show_ui(ui, |ui| {
                    for o in [Origin::FrontLeft, Origin::FrontRight, Origin::BackLeft, Origin::BackRight] {
                        ui.selectable_value(&mut m.origin, o, name(o));
                    }
                })
            });
            row(ui, "Beam width", "Diameter of the focused spot. Used to keep dark areas crisp.", |ui| {
                ui.add(egui::DragValue::new(&mut m.spot).range(0.02..=0.5).speed(0.005).fixed_decimals(2).suffix(" mm"))
            });
            row(ui, "Pointer", "Brightness of the dot used for outlines and focusing. Keep it as low as you can still see.", |ui| {
                ui.add(egui::Slider::new(&mut m.pointer_power, 0.1..=5.0).suffix(" %").fixed_decimals(1))
            });
            ui.checkbox(&mut m.has_z, "The head moves up and down by motor (Z axis)");
            ui.checkbox(&mut m.dynamic_power, "Adjust power to real speed (recommended)").on_hover_text("Uses M4. Switch off only if your controller never fires the laser.");
            egui::CollapsingHeader::new("Speed limits (read from the laser when connected)").show(ui, |ui| {
                for (i, a) in ["Sideways", "Front to back"].iter().enumerate() {
                    row(ui, a, "", |ui| {
                        ui.add(egui::DragValue::new(&mut m.max_feed[i]).range(100.0..=60000.0).speed(50).suffix(" mm/min"));
                        ui.add(egui::DragValue::new(&mut m.accel[i]).range(10.0..=30000.0).speed(10).suffix(" mm/s²"));
                    });
                }
                row(ui, "Full power is", "The $30 setting", |ui| ui.add(egui::DragValue::new(&mut m.s_max).range(1.0..=65000.0).prefix("S")));
            });
            ui.separator();
            ui.strong("Program");
            ui.checkbox(&mut self.settings.dark, "Dark colours");
            ui.checkbox(&mut self.settings.ask_quality, "Ask how it turned out after each job");
            ui.checkbox(&mut self.settings.mm_per_sec, "Show speeds in mm/s instead of mm/min");
            row(ui, "Text size", "", |ui| {
                for (z, n) in [(0.85, "Small"), (1.0, "Normal"), (1.2, "Large"), (1.45, "Huge")] {
                    ui.selectable_value(&mut self.settings.zoom, z, n);
                }
            });
            ui.horizontal(|ui| {
                if ui.add_enabled(!self.job.is_empty(), egui::Button::new("Export G-code…")).clicked() {
                    self.export_gcode();
                }
                if ui.button("Licences").on_hover_text("Of Kerfly and of the fonts, icons and libraries in it").clicked() {
                    self.dialog = Dialog::Licences;
                }
            });
            self.donation_settings(ui);
            small(ui, &format!("Kerfly {}", env!("CARGO_PKG_VERSION")));
        });
        if ui.add(Btn { icon: None, ..big_btn(Icon::Gear, "Done", GOOD) }).clicked() {
            self.dialog = Dialog::None;
        }
    }

    fn show_toasts(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.toasts.retain(|t| t.until > now);
        let Some(next) = self.toasts.iter().map(|t| t.until).min() else { return };
        ctx.request_repaint_after(next - now);
        let mut gone = None;
        egui::Area::new(egui::Id::unique("toasts")).anchor(Align2::CENTER_TOP, vec2(0.0, 58.0)).order(egui::Order::Tooltip).show(ctx, |ui| {
            for (i, t) in self.toasts.iter().enumerate() {
                let r = Frame::new().fill(t.color).corner_radius(9).inner_margin(Margin::symmetric(14, 9)).show(ui, |ui| {
                    ui.set_max_width(520.0);
                    ui.add(egui::Label::new(RichText::new(&t.text).color(Color32::WHITE)).wrap());
                });
                if r.response.interact(Sense::click()).on_hover_text("Click to dismiss").clicked() {
                    gone = Some(i);
                }
            }
        });
        if let Some(i) = gone {
            self.toasts.remove(i);
        }
    }
}

/// Movements that burn nothing and are over once they end.
fn passing(label: &str) -> bool {
    label == "Outline" || label == check::LABEL
}

fn forget_recovery() {
    let _ = std::fs::remove_file(home().join("recovery.kerfly"));
}

fn short(n: &str) -> &str {
    n.rsplit('/').next().unwrap_or(n)
}

fn pill(ui: &mut Ui, color: Color32, text: &str) -> egui::Response {
    let g = ui.painter().layout_no_wrap(text.into(), FontId::proportional(14.0), ui.visuals().text_color());
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 40.0, 32.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let v = ui.visuals();
    ui.painter().rect_filled(r, 16.0, if resp.hovered() { v.widgets.hovered.weak_bg_fill } else { v.widgets.inactive.weak_bg_fill });
    ui.painter().circle_filled(pos2(r.left() + 17.0, r.center().y), 5.0, color);
    ui.painter().galley(pos2(r.left() + 28.0, r.center().y - g.size().y / 2.0), g, v.text_color());
    resp
}

/// One of the 3 x 3 points of a box: (0, 0) is front left, (1, 1) the centre.
/// Tells the machine that the head is at these coordinates.
fn zero_at(q: P) -> String {
    format!("G10L20P1X{:.3}Y{:.3}", q.x, q.y)
}
fn point_of(b: &BBox, a: (u8, u8)) -> P {
    p(b.min.x + b.w() * a.0 as f64 / 2.0, b.min.y + b.h() * a.1 as f64 / 2.0)
}
fn bed_point(a: (u8, u8)) -> &'static str {
    match a {
        (0, 0) => "Front left corner",
        (1, 0) => "Middle of the front edge",
        (_, 0) => "Front right corner",
        (0, 1) => "Middle of the left edge",
        (1, 1) => "Centre of the bed",
        (_, 1) => "Middle of the right edge",
        (0, _) => "Back left corner",
        (1, _) => "Middle of the back edge",
        _ => "Back right corner",
    }
}

/// 3 × 3 dots to choose a point of a box. Returns the one that was clicked.
fn anchor_picker(ui: &mut Ui, now: Option<(u8, u8)>, name: &str, tip: &str) -> Option<(u8, u8)> {
    let mut new = None;
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let at = |x: u8, y: u8| pos2(r.left() + 7.0 + x as f32 * 12.0, r.bottom() - 7.0 - y as f32 * 12.0);
    let pt = ui.painter();
    pt.rect_stroke(r.shrink(6.0), 2.0, Stroke::new(1.0, Color32::GRAY), egui::StrokeKind::Middle);
    for x in 0..3 {
        for y in 0..3 {
            let on = now == Some((x, y));
            pt.circle_filled(at(x, y), if on { 5.0 } else { 2.5 }, if on { ACCENT } else { Color32::GRAY });
        }
    }
    if let (true, Some(q)) = (resp.clicked(), resp.interact_pointer_pos()) {
        let f = |v: f32| (v / 12.0).round().clamp(0.0, 2.0) as u8;
        new = Some((f(q.x - r.left() - 7.0), f(r.bottom() - 7.0 - q.y)));
    }
    resp.on_hover_text(tip);
    new
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        crate::startup::healthy(ui.ctx().cumulative_frame_nr());
        self.show(ui);
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.shutdown();
    }
}
