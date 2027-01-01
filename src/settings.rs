//! Everything remembered between sessions.
use crate::doc::*;
use crate::materials::{MATERIALS, Preset};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Placement {
    /// Burn exactly where things are drawn on the bed.
    Bed,
    /// Only in settings of older versions: burn wherever the head is, and not where it is drawn.
    Head,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub machine: Machine,
    pub presets: Vec<Preset>,
    /// The cut and engrave settings last used for each material.
    pub memory: Vec<Remembered>,
    /// The material used last.
    pub material: Option<String>,
    pub dark: bool,
    pub mm_per_sec: bool,
    pub placement: Placement,
    pub recent: Vec<PathBuf>,
    pub last_port: Option<String>,
    pub zoom: f32,
    /// Size of the material that pieces are arranged on. Off: the whole bed.
    pub sheet_on: bool,
    pub sheet: (f64, f64),
    /// Resizing keeps the proportions; holding Shift does the opposite.
    pub keep_ratio: bool,
    /// The place on the bed that coordinates are counted from, in mm from its front left corner. Only for reading and typing
    /// them: the machine and its jobs always count from the corner.
    pub zero: (f64, f64),
    /// One of 3 x 3 points of the bed instead of `zero`: (0, 0) is front left, (1, 1) the centre. It follows the bed size.
    pub origin: Option<(u8, u8)>,
    /// The point of a drawing that its X and Y tell, and that stays in place when its size is typed. 3 x 3 as above.
    pub measure: (u8, u8),
    /// The point of the design that is put on the origin. 3 x 3 as above.
    pub anchor: (u8, u8),
    /// The origin was set with the laser head: new designs are put there, too.
    pub at_head: bool,
    /// Edges, middles, guides and equal gaps attract what is moved.
    pub snap: bool,
    /// Ask how it turned out after each job.
    pub ask_quality: bool,
    /// How earlier burns turned out, newest first.
    pub tries: Vec<crate::quality::Try>,
    /// How long finished burns took, newest first.
    pub burns: Vec<crate::timing::Burn>,
    pub donate: Donate,
}

/// The question for a donation after a job.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Donate {
    pub off: bool,
    /// Finished jobs on a real laser
    pub jobs: u32,
    /// Seconds since 1970
    pub quiet_until: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            machine: Machine::default(),
            presets: vec![],
            memory: vec![],
            material: None,
            dark: false,
            mm_per_sec: false,
            placement: Placement::Bed,
            recent: vec![],
            last_port: None,
            zoom: 1.0,
            sheet_on: false,
            sheet: (300.0, 200.0),
            keep_ratio: true,
            zero: (0.0, 0.0),
            origin: None,
            measure: (0, 0),
            anchor: (0, 0),
            at_head: false,
            snap: true,
            ask_quality: true,
            tries: vec![],
            burns: vec![],
            donate: Donate::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Remembered {
    pub material: String,
    /// Settings for a 10 W laser are wrong for a 40 W one.
    pub watts: f64,
    pub steps: Vec<Step>,
}

/// KERFLY_HOME overrides the location (portable use and tests).
pub fn home() -> PathBuf {
    if let Some(h) = std::env::var_os("KERFLY_HOME") {
        return h.into();
    }
    dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("Kerfly")
}

impl Settings {
    pub fn load() -> Settings {
        let f = home().join("settings.json");
        let Ok(data) = std::fs::read(&f) else { return Settings::default() };
        match serde_json::from_slice::<Settings>(&data) {
            Ok(mut s) => {
                s.machine.sanitize();
                s.memory.iter_mut().flat_map(|q| &mut q.steps).for_each(Step::sanitize);
                s.burns.retain(|b| b.real.is_finite() && b.real > 0.0 && b.calc.iter().all(|c| c.is_finite() && *c >= 0.0) && b.calc.iter().sum::<f64>() > 0.0);
                s.tries.iter_mut().for_each(|t| t.step.sanitize());
                let side = |v: f64| if v.is_finite() { v.clamp(10.0, 5000.0) } else { 300.0 };
                for a in [&mut s.measure, &mut s.anchor].into_iter().chain(&mut s.origin) {
                    *a = (a.0.min(2), a.1.min(2));
                }
                s.sheet = (side(s.sheet.0), side(s.sheet.1));
                s.zoom = if s.zoom.is_finite() { s.zoom.clamp(0.6, 2.0) } else { 1.0 };
                s
            }
            Err(_) => {
                // Keep the damaged file for inspection and start fresh rather than refusing to open.
                let _ = std::fs::rename(&f, f.with_extension("damaged.json"));
                Settings::default()
            }
        }
    }
    pub fn save(&self) {
        if let Ok(d) = serde_json::to_vec_pretty(self) {
            let _ = write_atomic(&home().join("settings.json"), &d);
        }
    }
    /// Remember steps for a material. With `before`, only the kinds of step that really changed are updated, so a small
    /// edit in an old project does not bring back all of its old values.
    pub fn learn(&mut self, material: &str, now: &[Step], before: Option<&[Step]>) {
        if MATERIALS.iter().any(|q| q.danger && q.name == material) {
            return;
        }
        let on = |s: &Step| Step { enabled: true, ..s.clone() };
        let mut steps: Vec<Step> = match (before, self.recall(material)) {
            (Some(_), Some(known)) => known.clone(),
            _ => now.iter().map(on).collect(),
        };
        if let Some(before) = before {
            let changed: Vec<Step> = now.iter().map(on).filter(|s| before.iter().find(|q| q.id == s.id).map(on).as_ref() != Some(s)).collect();
            if changed.is_empty() {
                return;
            }
            for c in changed {
                match steps.iter_mut().find(|s| s.kind == c.kind) {
                    Some(s) => *s = c,
                    None => steps.push(c),
                }
            }
        }
        let watts = self.machine.watts;
        self.memory.retain(|q| q.material != material || q.watts != watts);
        self.memory.insert(0, Remembered { material: material.into(), watts, steps });
        self.memory.truncate(100);
        self.material = Some(material.into());
    }
    pub fn recall(&self, material: &str) -> Option<&Vec<Step>> {
        self.memory.iter().find(|q| q.material == material && q.watts == self.machine.watts).map(|q| &q.steps)
    }
    /// An empty project that starts with the settings used last time.
    pub fn fresh_project(&self) -> Project {
        let mut q = Project::default();
        if let Some((m, st)) = self.material.as_ref().and_then(|m| Some((m, self.recall(m)?))) {
            if !st.is_empty() {
                (q.material, q.steps) = (m.clone(), st.clone());
            }
        }
        q
    }
    pub fn remember(&mut self, f: &std::path::Path) {
        self.recent.retain(|q| q != f);
        self.recent.insert(0, f.into());
        self.recent.truncate(8);
    }
}
