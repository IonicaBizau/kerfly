//! Starting points for common materials, scaled to the laser's power. Always labelled as such in the UI.
use crate::doc::*;
use serde::{Deserialize, Serialize};

pub struct Material {
    pub name: &'static str,
    /// speed (mm/min) and power (%) on a 10 W diode
    pub engrave: Option<(f64, f64)>,
    pub photo: Option<(f64, f64)>,
    pub score: Option<(f64, f64)>,
    /// speed at 100 % for a single pass on a 10 W diode
    pub cut: Option<f64>,
    pub note: &'static str,
    pub danger: bool,
}

const fn mat(name: &'static str, e: (f64, f64), ph: (f64, f64), s: (f64, f64), cut: Option<f64>, note: &'static str) -> Material {
    Material { name, engrave: Some(e), photo: Some(ph), score: Some(s), cut, note, danger: false }
}

pub const MATERIALS: &[Material] = &[
    mat("Plywood 3 mm", (5000., 45.), (4500., 38.), (3000., 35.), Some(260.), ""),
    mat("Plywood 5 mm", (5000., 45.), (4500., 38.), (3000., 35.), Some(130.), "Glue spots vary a lot between boards."),
    mat("Basswood 3 mm", (5000., 38.), (4500., 32.), (3000., 28.), Some(340.), ""),
    mat("MDF 3 mm", (5000., 50.), (4500., 42.), (3000., 38.), Some(180.), "Makes a lot of fine smoke. Ventilate well."),
    mat("Solid wood", (5000., 50.), (4500., 42.), (3000., 40.), None, "Every board differs. Run a material test on an offcut."),
    mat("Cardboard", (6000., 22.), (6000., 18.), (4000., 18.), Some(900.), "Catches fire easily. Never leave it alone."),
    mat("Paper / card", (6000., 12.), (6000., 10.), (5000., 10.), Some(2500.), "Catches fire easily. Never leave it alone."),
    mat("Leather 2 mm (vegetable tanned)", (5000., 30.), (5000., 25.), (3000., 25.), Some(300.), "Only vegetable tanned leather: chrome tanned leather gives off toxic fumes."),
    mat("Cork 3 mm", (5500., 30.), (5000., 25.), (3500., 25.), Some(500.), ""),
    mat("Felt 3 mm", (6000., 20.), (6000., 16.), (4000., 18.), Some(700.), ""),
    mat("Acrylic 3 mm, dark", (4000., 40.), (4000., 35.), (2500., 35.), Some(150.), "Dark, opaque acrylic only: blue diode light passes straight through clear sheets."),
    Material { name: "Slate", engrave: Some((3500., 70.)), photo: Some((3000., 65.)), score: Some((2000., 60.)), cut: None, note: "Turns lighter, not darker: switch on Invert for photos.", danger: false },
    Material { name: "Anodised aluminium", engrave: Some((3000., 80.)), photo: Some((3000., 75.)), score: Some((2000., 75.)), cut: None, note: "Turns lighter, not darker: switch on Invert for photos.", danger: false },
    Material { name: "Stainless steel", engrave: Some((1000., 100.)), photo: Some((1000., 95.)), score: Some((800., 100.)), cut: None, note: "Works best with 10 W or more. Shiny metal reflects: wear your goggles.", danger: false },
    Material { name: "PVC / vinyl", engrave: None, photo: None, score: None, cut: None, note: "Never laser PVC or vinyl. It releases chlorine gas, which harms your lungs and corrodes the machine.", danger: true },
];

impl Material {
    /// Fill in the steps for this laser. Returns false when nothing applies.
    pub fn apply(&self, steps: &mut [Step], m: &Machine) -> bool {
        let k = m.watts / 10.0;
        let mut any = false;
        for st in steps {
            let base = match st.kind {
                OpKind::Engrave => self.engrave,
                OpKind::Photo => self.photo,
                OpKind::Score => self.score,
                OpKind::Cut => {
                    let Some(v) = self.cut else { continue };
                    // Very slow cuts char the edge; several quicker passes look better.
                    let v = v * k;
                    let passes = (120.0 / v).ceil().max(1.0);
                    st.speed = (v * passes / 10.0).round() * 10.0;
                    st.power = 100.0;
                    st.passes = passes as u32;
                    st.air = true;
                    any = true;
                    continue;
                }
            };
            let Some((speed, power)) = base else { continue };
            // Same energy per millimetre: use more speed first, then less power.
            let top = m.max_feed[0].min(st_top(st.kind));
            let want = speed * k;
            let sp = want.min(top).max(600.0);
            st.speed = (sp / 50.0).round() * 50.0;
            st.power = (power * k.recip() * (st.speed / speed)).clamp(3.0, 100.0).round();
            st.passes = 1;
            any = true;
        }
        any
    }
}

fn st_top(k: OpKind) -> f64 {
    match k {
        OpKind::Engrave => 10000.0,
        OpKind::Photo => 7000.0,
        _ => 5000.0,
    }
}

/// Settings the user saved, usually from a material test.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub steps: Vec<Step>,
}

impl Preset {
    pub fn apply(&self, steps: &mut [Step]) {
        for st in steps {
            if let Some(q) = self.steps.iter().find(|q| q.kind == st.kind) {
                let (id, name, color, enabled) = (st.id, st.name.clone(), st.color, st.enabled);
                *st = Step { id, name, color, enabled, ..q.clone() };
            }
        }
    }
}
