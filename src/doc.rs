//! The document: objects on the bed, the steps the laser performs, and the machine they run on.
use crate::designer::{Art, Guide, Pin};
use crate::geom::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OpKind {
    /// Fill an area by sweeping back and forth.
    Engrave,
    /// Same motion as Engrave, tuned separately because photos need gentler power.
    Photo,
    /// Follow the outline lightly.
    Score,
    /// Follow the outline and go all the way through.
    Cut,
}

impl OpKind {
    pub const ALL: [OpKind; 4] = [OpKind::Engrave, OpKind::Photo, OpKind::Score, OpKind::Cut];
    pub fn label(self) -> &'static str {
        match self {
            OpKind::Engrave => "Engrave",
            OpKind::Photo => "Photo",
            OpKind::Score => "Draw line",
            OpKind::Cut => "Cut out",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            OpKind::Engrave => "Darkens the whole area inside the shape",
            OpKind::Photo => "Burns a picture with shades of grey",
            OpKind::Score => "Traces the outline lightly on the surface",
            OpKind::Cut => "Cuts through the material along the outline",
        }
    }
    pub fn is_raster(self) -> bool {
        matches!(self, OpKind::Engrave | OpKind::Photo)
    }
    /// Pictures and fills first, cuts last, so parts cannot shift before they are finished.
    pub fn order(self) -> u8 {
        match self {
            OpKind::Photo => 0,
            OpKind::Engrave => 1,
            OpKind::Score => 2,
            OpKind::Cut => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScanDir {
    Auto,
    Horizontal,
    Vertical,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step {
    pub id: u32,
    pub name: String,
    pub kind: OpKind,
    pub color: [u8; 3],
    pub enabled: bool,
    /// mm per minute
    pub speed: f64,
    /// percent
    pub power: f64,
    /// percent, the lightest grey in grayscale pictures
    pub power_min: f64,
    pub passes: u32,
    /// mm between engraved lines
    pub interval: f64,
    pub scan: ScanDir,
    pub air: bool,
    /// width of the cut, compensated so parts come out at the drawn size
    pub kerf: f64,
    /// lower the head by this much after each pass (motorised Z only)
    pub z_step: f64,
    pub tabs: u32,
    pub tab_width: f64,
    /// mm to go on past the closing point of a closed outline, so its start and end leave no gap; 0 = off
    pub overcut: f64,
}

pub const OVERCUT: f64 = 2.0;

impl Default for Step {
    fn default() -> Self {
        Step::new(0, OpKind::Engrave)
    }
}

impl Step {
    pub fn new(id: u32, kind: OpKind) -> Self {
        let (color, speed, power, air) = match kind {
            OpKind::Engrave => ([64, 124, 255], 4000.0, 40.0, false),
            OpKind::Photo => ([155, 95, 235], 3500.0, 35.0, false),
            OpKind::Score => ([24, 160, 110], 2500.0, 30.0, false),
            OpKind::Cut => ([232, 66, 66], 300.0, 100.0, true),
        };
        Step {
            id,
            name: kind.label().into(),
            kind,
            color,
            enabled: true,
            speed,
            power,
            power_min: 0.0,
            passes: 1,
            interval: 0.1,
            scan: ScanDir::Auto,
            air,
            kerf: 0.0,
            z_step: 0.0,
            tabs: 0,
            tab_width: 0.5,
            overcut: OVERCUT,
        }
    }
}

/// One filled/outlined region. Imported drawings are a painter's stack of these.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sub {
    pub paths: Vec<Path>,
    /// true: even-odd fill, false: non-zero
    pub even_odd: bool,
    /// White paint on top of something dark: removes engraving below it.
    pub erase: bool,
    /// For thick pen strokes: the inked area, used when engraving.
    pub ink: Option<Vec<Path>>,
}

impl Sub {
    pub fn fill_paths(&self) -> &[Path] {
        self.ink.as_deref().unwrap_or(&self.paths)
    }
    pub fn bbox(&self) -> BBox {
        self.paths.iter().chain(self.ink.iter().flatten()).fold(BBox::EMPTY, |b, q| b.union(&q.bbox()))
    }
}

/// 8-bit luminance picture. Local coordinates: 1 unit per pixel, Y up.
#[derive(Debug)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub luma: Vec<u8>,
}

impl Serialize for Picture {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use base64::Engine;
        let mut png = vec![];
        image::write_buffer_with_format(
            &mut std::io::Cursor::new(&mut png),
            &self.luma,
            self.w as u32,
            self.h as u32,
            image::ExtendedColorType::L8,
            image::ImageFormat::Png,
        )
        .map_err(serde::ser::Error::custom)?;
        s.serialize_str(&base64::engine::general_purpose::STANDARD.encode(png))
    }
}
impl<'de> Deserialize<'de> for Picture {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use base64::Engine;
        use serde::de::Error;
        let s = String::deserialize(d)?;
        let raw = base64::engine::general_purpose::STANDARD.decode(s).map_err(D::Error::custom)?;
        crate::import::decode_picture(&raw).map_err(D::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tone {
    /// Error diffusion with a wide kernel: smooth photos, very forgiving on wood.
    Photo,
    /// Floyd-Steinberg: more detail, grainier.
    Fine,
    /// Classic round halftone dots, very robust on uneven material.
    Dots,
    /// Varies laser power continuously.
    Grayscale,
    /// Pure black and white, for logos and line art.
    LineArt,
}

impl Tone {
    pub const ALL: [Tone; 5] = [Tone::Photo, Tone::Fine, Tone::Dots, Tone::Grayscale, Tone::LineArt];
    pub fn label(self) -> &'static str {
        match self {
            Tone::Photo => "Photo, smooth",
            Tone::Fine => "Photo, fine detail",
            Tone::Dots => "Newspaper dots",
            Tone::Grayscale => "Variable power",
            Tone::LineArt => "Logo / line art",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Adjust {
    pub tone: Tone,
    pub brightness: f32,
    pub contrast: f32,
    pub gamma: f32,
    pub sharpen: f32,
    pub threshold: u8,
    pub invert: bool,
    pub auto_levels: bool,
}

impl Default for Adjust {
    fn default() -> Self {
        Adjust {
            tone: Tone::Photo,
            brightness: 0.0,
            contrast: 0.0,
            gamma: 1.0,
            sharpen: 0.6,
            threshold: 128,
            invert: false,
            auto_levels: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum TextAlign {
    #[default]
    Left,
    Middle,
    Right,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextSpec {
    pub text: String,
    pub font: String,
    pub size: f64,
    pub bold: bool,
    pub italic: bool,
    pub align: TextAlign,
    /// Extra room between letters, in letter sizes
    pub spacing: f64,
    /// From line to line, in letter sizes
    pub leading: f64,
    /// Bent around a circle, in degrees. Above 0 the middle is high, below 0 it is low.
    pub arc: f64,
}

impl Default for TextSpec {
    fn default() -> Self {
        TextSpec { text: String::new(), font: String::new(), size: 15.0, bold: false, italic: false, align: TextAlign::Left, spacing: 0.0, leading: 1.25, arc: 0.0 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Shape {
    Vector(Arc<Vec<Sub>>),
    Text(TextSpec, Arc<Vec<Sub>>),
    Picture(Arc<Picture>, Adjust),
}

impl PartialEq for Shape {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Shape::Vector(a), Shape::Vector(b)) => Arc::ptr_eq(a, b),
            (Shape::Text(s, a), Shape::Text(t, b)) => s == t && Arc::ptr_eq(a, b),
            (Shape::Picture(a, s), Shape::Picture(b, t)) => Arc::ptr_eq(a, b) && s == t,
            _ => false,
        }
    }
}

impl Shape {
    pub fn subs(&self) -> Option<&Arc<Vec<Sub>>> {
        match self {
            Shape::Vector(s) | Shape::Text(_, s) => Some(s),
            Shape::Picture(..) => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: u64,
    pub name: String,
    pub step: u32,
    pub xf: Affine,
    pub shape: Shape,
    pub visible: bool,
    /// Objects with the same number form one piece and move together. 0: on its own.
    #[serde(default)]
    pub group: u64,
    /// Which sheet of material this piece is cut from, counted from 0.
    #[serde(default)]
    pub sheet: u32,
    /// The clipart it came from. Empty: something else.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub clip: String,
    /// Cannot be selected or moved on the bed.
    #[serde(default)]
    pub locked: bool,
    /// The border or edge of the artwork: drawn again whenever that changes.
    #[serde(default)]
    pub part: bool,
    /// Held on the artwork, across and front to back.
    #[serde(default)]
    pub pin: [Pin; 2],
    #[serde(skip, default = "empty_box")]
    pub local: LocalBox,
}

/// Cached local bounds: recomputed on load, constant for a given shape.
pub type LocalBox = [f64; 4];
fn empty_box() -> LocalBox {
    [0.0; 4]
}

impl Object {
    pub fn new(name: impl Into<String>, step: u32, xf: Affine, shape: Shape) -> Self {
        let mut o = Object { id: 0, name: name.into(), step, xf, shape, visible: true, group: 0, sheet: 0, clip: String::new(), locked: false, part: false, pin: [Pin::Free; 2], local: empty_box() };
        o.refresh();
        o
    }
    pub fn refresh(&mut self) {
        let b = match &self.shape {
            Shape::Vector(s) | Shape::Text(_, s) => s.iter().fold(BBox::EMPTY, |b, q| b.union(&q.bbox())),
            Shape::Picture(i, _) => BBox::new(p(0.0, 0.0), p(i.w as f64, i.h as f64)),
        };
        self.local = if b.is_empty() { [0.0; 4] } else { [b.min.x, b.min.y, b.max.x, b.max.y] };
    }
    pub fn local_box(&self) -> BBox {
        BBox { min: p(self.local[0], self.local[1]), max: p(self.local[2], self.local[3]) }
    }
    pub fn corners(&self) -> [P; 4] {
        self.local_box().corners().map(|c| self.xf.apply(c))
    }
    pub fn bbox(&self) -> BBox {
        BBox::of(self.corners())
    }
    /// Tight bounds; only differs from `bbox` for rotated drawings.
    pub fn tight_bbox(&self) -> BBox {
        let rotated = self.xf.b.abs() > 1e-9 || self.xf.c.abs() > 1e-9;
        match (rotated, self.shape.subs()) {
            (true, Some(s)) => BBox::of(
                s.iter()
                    .flat_map(|s| s.paths.iter().chain(s.ink.iter().flatten()))
                    .flat_map(|q| q.pts.iter())
                    .map(|q| self.xf.apply(*q)),
            ),
            _ => self.bbox(),
        }
    }
    pub fn is_picture(&self) -> bool {
        matches!(self.shape, Shape::Picture(..))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    pub objects: Vec<Object>,
    pub steps: Vec<Step>,
    pub next_id: u64,
    #[serde(default)]
    pub material: String,
    /// Burn with M3 (same power at any speed) instead of M4.
    #[serde(default)]
    pub constant_power: bool,
    /// The area of the engraving designer.
    #[serde(default)]
    pub art: Option<Art>,
    #[serde(default)]
    pub guides: Vec<Guide>,
}

impl Default for Project {
    fn default() -> Self {
        Project {
            version: 1,
            objects: vec![],
            steps: OpKind::ALL.iter().enumerate().map(|(i, k)| Step::new(i as u32 + 1, *k)).collect(),
            next_id: 1,
            material: String::new(),
            constant_power: false,
            art: None,
            guides: vec![],
        }
    }
}

impl Project {
    pub fn add(&mut self, mut o: Object) -> u64 {
        o.id = self.next_id;
        self.next_id += 1;
        let id = o.id;
        self.objects.push(o);
        id
    }
    pub fn get(&self, id: u64) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }
    pub fn get_mut(&mut self, id: u64) -> Option<&mut Object> {
        self.objects.iter_mut().find(|o| o.id == id)
    }
    pub fn step(&self, id: u32) -> Option<&Step> {
        self.steps.iter().find(|s| s.id == id)
    }
    pub fn step_for(&self, kind: OpKind) -> u32 {
        self.steps.iter().find(|s| s.kind == kind).or(self.steps.first()).map(|s| s.id).unwrap_or(1)
    }
    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        let data = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        write_atomic(path, &data)
    }
    pub fn load(path: &std::path::Path) -> Result<Project, String> {
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        let mut q: Project =
            serde_json::from_slice(&data).map_err(|e| format!("This file is not a Kerfly project, or it is damaged ({e})"))?;
        if q.steps.is_empty() {
            q.steps = Project::default().steps;
        }
        let fallback = q.steps[0].id;
        let ids: Vec<u32> = q.steps.iter().map(|s| s.id).collect();
        q.objects.retain(|o| o.xf.is_finite());
        for (i, o) in q.objects.iter_mut().enumerate() {
            o.id = i as u64 + 1;
            if !ids.contains(&o.step) {
                o.step = fallback;
            }
            o.refresh();
        }
        for s in &mut q.steps {
            s.sanitize();
        }
        q.art.iter_mut().for_each(|a| a.sanitize());
        q.guides.retain(|g| g.at.is_finite());
        q.next_id = q.objects.iter().map(|o| o.group).fold(q.objects.len() as u64, u64::max) + 1;
        Ok(q)
    }
}

impl Step {
    /// Clamp everything to values the toolpath code can always handle.
    pub fn sanitize(&mut self) {
        let fix = |v: &mut f64, lo: f64, hi: f64, def: f64| {
            *v = if v.is_finite() { v.clamp(lo, hi) } else { def };
        };
        fix(&mut self.speed, 10.0, 60000.0, 1000.0);
        fix(&mut self.power, 0.0, 100.0, 10.0);
        fix(&mut self.power_min, 0.0, 100.0, 0.0);
        fix(&mut self.interval, 0.03, 2.0, 0.1);
        fix(&mut self.kerf, 0.0, 2.0, 0.0);
        fix(&mut self.z_step, 0.0, 10.0, 0.0);
        fix(&mut self.tab_width, 0.05, 10.0, 0.5);
        fix(&mut self.overcut, 0.0, 50.0, OVERCUT);
        self.passes = self.passes.clamp(1, 50);
        self.tabs = self.tabs.min(50);
    }
}

/// Write to a temporary file and rename, so a crash or full disk never destroys the previous version.
pub fn write_atomic(path: &std::path::Path, data: &[u8]) -> Result<(), String> {
    use std::io::Write;
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    let run = || -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    };
    run().map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Could not save {}: {e}", path.display())
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    FrontLeft,
    FrontRight,
    BackLeft,
    BackRight,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Machine {
    pub name: String,
    pub bed_w: f64,
    pub bed_h: f64,
    pub watts: f64,
    pub co2: bool,
    pub origin: Origin,
    pub s_max: f64,
    pub max_feed: [f64; 2],
    pub accel: [f64; 2],
    /// Laser spot diameter when perfectly focused, mm.
    pub spot: f64,
    pub has_z: bool,
    pub baud: u32,
    /// M4 scales power with real speed, which gives clean corners. Every GRBL 1.1 supports it.
    pub dynamic_power: bool,
    /// (speed mm/min, shift mm) pairs measured with the alignment test.
    pub scan_offset: Vec<(f64, f64)>,
    /// Power (percent) for the visible dot when framing and focusing.
    pub pointer_power: f64,
    pub setup_done: bool,
}

impl Default for Machine {
    fn default() -> Self {
        Machine {
            name: "10 W diode laser".into(),
            bed_w: 400.0,
            bed_h: 400.0,
            watts: 10.0,
            co2: false,
            origin: Origin::FrontLeft,
            s_max: 1000.0,
            max_feed: [10000.0, 10000.0],
            accel: [500.0, 500.0],
            spot: 0.08,
            has_z: false,
            baud: 115200,
            dynamic_power: true,
            scan_offset: vec![],
            pointer_power: 1.0,
            setup_done: false,
        }
    }
}

impl Machine {
    pub fn sanitize(&mut self) {
        let fix = |v: &mut f64, lo: f64, hi: f64, def: f64| {
            *v = if v.is_finite() { v.clamp(lo, hi) } else { def };
        };
        fix(&mut self.bed_w, 20.0, 5000.0, 400.0);
        fix(&mut self.bed_h, 20.0, 5000.0, 400.0);
        fix(&mut self.watts, 0.1, 500.0, 10.0);
        fix(&mut self.s_max, 1.0, 65000.0, 1000.0);
        fix(&mut self.spot, 0.01, 1.0, 0.08);
        fix(&mut self.pointer_power, 0.1, 5.0, 1.0);
        for i in 0..2 {
            fix(&mut self.max_feed[i], 100.0, 60000.0, 6000.0);
            fix(&mut self.accel[i], 10.0, 30000.0, 500.0);
        }
        self.scan_offset.retain(|(a, b)| a.is_finite() && b.is_finite() && b.abs() < 5.0);
    }
    /// Shift for right-to-left sweeps at this speed, interpolated from the calibration.
    pub fn offset_at(&self, feed: f64) -> f64 {
        let mut t: Vec<(f64, f64)> = std::iter::once((0.0, 0.0)).chain(self.scan_offset.iter().copied()).collect();
        t.sort_by(|a, b| a.0.total_cmp(&b.0));
        for w in t.windows(2) {
            if feed <= w[1].0 {
                let k = (feed - w[0].0) / (w[1].0 - w[0].0).max(1e-9);
                return w[0].1 + (w[1].1 - w[0].1) * k;
            }
        }
        // Beyond the last measurement the delay is constant, so the shift grows with speed.
        let last = t[t.len() - 1];
        if last.0 > 0.0 { last.1 * feed / last.0 } else { 0.0 }
    }
    /// Bed coordinates (origin front-left) to what the controller expects. The mapping is its own inverse.
    pub fn to_machine(&self, q: P) -> P {
        let fx = matches!(self.origin, Origin::FrontRight | Origin::BackRight);
        let fy = matches!(self.origin, Origin::BackLeft | Origin::BackRight);
        p(if fx { self.bed_w - q.x } else { q.x }, if fy { self.bed_h - q.y } else { q.y })
    }
}
