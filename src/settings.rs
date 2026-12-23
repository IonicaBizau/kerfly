//! Everything remembered between sessions.
use crate::doc::*;
use crate::materials::Preset;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Placement {
    /// Burn exactly where things are drawn on the bed.
    Bed,
    /// Burn relative to wherever the head is right now.
    Head,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub machine: Machine,
    pub presets: Vec<Preset>,
    pub dark: bool,
    pub mm_per_sec: bool,
    pub placement: Placement,
    pub recent: Vec<PathBuf>,
    pub last_port: Option<String>,
    pub zoom: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            machine: Machine::default(),
            presets: vec![],
            dark: false,
            mm_per_sec: false,
            placement: Placement::Bed,
            recent: vec![],
            last_port: None,
            zoom: 1.0,
        }
    }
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
    pub fn remember(&mut self, f: &std::path::Path) {
        self.recent.retain(|q| q != f);
        self.recent.insert(0, f.into());
        self.recent.truncate(8);
    }
}
