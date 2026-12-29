//! "How did it turn out?": turns what somebody sees on the finished piece into better settings for the next one, and keeps
//! every try, so that the search narrows down instead of going back and forth.
use crate::doc::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    Great,
    AlmostThrough,
    NotThrough,
    Charred,
    WrongSize,
    Moved,
    TooLight,
    TooDark,
    Stripes,
    Blurry,
    Jagged,
}
use Verdict::*;

/// What can be said about a kind of step, in everyday words.
pub fn answers(k: OpKind) -> &'static [(Verdict, &'static str)] {
    match k {
        OpKind::Cut => &[(Great, "Clean and through"), (AlmostThrough, "Almost through"), (NotThrough, "Far from through"), (Charred, "Burnt edges"), (WrongSize, "Wrong size"), (Moved, "Parts moved")],
        OpKind::Score => &[(Great, "Just right"), (TooLight, "Too faint"), (TooDark, "Too dark or deep"), (Blurry, "Blurry or too wide")],
        _ => &[(Great, "Just right"), (TooLight, "Too light"), (TooDark, "Too dark or deep"), (Stripes, "Visible lines"), (Blurry, "Blurry"), (Jagged, "Jagged edges")],
    }
}

impl Verdict {
    pub fn label(self, k: OpKind) -> &'static str {
        answers(k).iter().find(|a| a.0 == self).map_or("", |a| a.1)
    }
    /// -1: it needs more energy, 1: less
    fn lean(self) -> i32 {
        match self {
            AlmostThrough | NotThrough | TooLight => -1,
            Charred | TooDark => 1,
            _ => 0,
        }
    }
}

/// One burn that was looked at.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Try {
    pub material: String,
    pub watts: f64,
    pub step: Step,
    pub verdict: Verdict,
}

/// Energy per millimetre. Two settings with the same value burn about equally dark or deep.
pub fn strength(s: &Step) -> f64 {
    let lines = if s.kind.is_raster() { 0.1 / s.interval.max(0.01) } else { 1.0 };
    s.power * s.passes.max(1) as f64 / s.speed.max(1.0) * lines
}

/// A test that finds the cause when other settings cannot help
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Test {
    Focus,
    Sweeps,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Advice {
    pub step: Step,
    /// What changes and why
    pub say: Vec<String>,
    pub test: Option<Test>,
}

const SLOWEST_CUT: f64 = 100.0;
const MOST_PASSES: u32 = 12;

fn tidy_speed(v: f64) -> f64 {
    let step = if v < 400.0 { 5.0 } else if v < 2000.0 { 10.0 } else { 50.0 };
    (v / step).round() * step
}

/// Gives a step another strength, in the way that harms the quality least.
fn with_strength(s: &Step, target: f64, m: &Machine) -> Step {
    let mut q = s.clone();
    let k = target / strength(s).max(1e-9);
    let top = m.max_feed[0].min(m.max_feed[1]).max(100.0);
    if s.kind == OpKind::Cut {
        // Full power and a suitable speed cut best. Instead of crawling, go round once more.
        q.power = if k > 1.0 { 100.0 } else { s.power };
        let mut speed = q.power * q.passes.max(1) as f64 / target;
        while speed < SLOWEST_CUT && q.passes < MOST_PASSES {
            q.passes = q.passes.max(1) + 1;
            speed = q.power * q.passes as f64 / target;
        }
        q.speed = tidy_speed(speed.clamp(20.0, top));
        return q;
    }
    // Power first, as it does not cost time; speed takes what is left.
    let power = (s.power * k).clamp(6.0, s.power.max(85.0)).round();
    let rest = k * s.power / power;
    (q.power, q.speed) = (power, tidy_speed((s.speed / rest).clamp(top.min(200.0), top)));
    q
}

/// The strongest try that was too weak, and the weakest that was too strong
fn bounds(tries: &[&Try]) -> (Option<f64>, Option<f64>) {
    let of = |lean: i32| tries.iter().filter(move |t| t.verdict.lean() == lean).map(|t| strength(&t.step));
    (of(-1).reduce(f64::max), of(1).reduce(f64::min))
}

/// Better settings after a burn with `s`. `tries`: earlier ones on this material with this kind of step, newest first.
/// `real`: for the wrong size, the size it should have and the size it has.
pub fn improve(s: &Step, v: Verdict, tries: &[&Try], real: Option<(f64, f64)>, m: &Machine) -> Advice {
    let mut a = Advice { step: s.clone(), say: vec![], test: None };
    let now = strength(s);
    match v {
        Great => a.say.push("These settings are kept for this material.".into()),
        AlmostThrough | NotThrough | TooLight | Charred | TooDark => {
            let up = v.lean() < 0;
            let mut k = match v {
                AlmostThrough => 1.2,
                NotThrough => 1.7,
                TooLight => 1.25,
                Charred => 0.85,
                _ => 0.8,
            };
            if v == Charred && !s.air {
                a.step.air = true;
                a.say.push("Air assist on: it blows the flame and the smoke off the edge.".into());
                k = 0.95;
            }
            let mut target = now * k;
            // Something in between, if it is known what is too much or too little.
            let (weak, strong) = bounds(tries);
            if let (true, Some(b)) = (up, strong.filter(|b| *b > now && *b <= target * 1.02)) {
                target = (now * b).sqrt();
                a.say.push("Between this burn and an earlier one that was too strong.".into());
            } else if let (false, Some(b)) = (up, weak.filter(|b| *b < now && *b >= target * 0.98)) {
                target = (now * b).sqrt();
                a.say.push("Between this burn and an earlier one that was too weak.".into());
            }
            a.step = with_strength(&a.step, target, m);
            let got = strength(&a.step);
            if (got / now - 1.0).abs() < 0.02 {
                a.say.push(if up { "The laser is already at its limit. Clean the lens and check the focus, or use thinner material." } else { "It can hardly be made weaker. Check the focus instead." }.into());
                a.test = Some(Test::Focus);
            } else if up && s.kind == OpKind::Cut {
                a.say.push("Check the focus, too: a sharp dot cuts much deeper.".into());
            }
        }
        WrongSize => match real {
            Some((want, is)) if want > 0.0 && is > 0.0 => {
                // The beam takes half its width off each side.
                a.step.kerf = ((s.kerf + want - is) * 100.0).round() / 100.0;
                if !(0.0..=1.0).contains(&a.step.kerf) {
                    a.step.kerf = a.step.kerf.clamp(0.0, 1.0);
                    a.say.push("That is more than the width of a beam. Check the exact size of the machine under Focus & tests first.".into());
                } else {
                    a.say.push("The cut width is allowed for, so parts come out at the drawn size.".into());
                }
            }
            _ => a.say.push("Measure an outer edge of a part and enter both sizes.".into()),
        },
        Moved => {
            a.step.tabs = s.tabs.max(1) + if s.tabs == 0 { 1 } else { 2 };
            a.step.tab_width = s.tab_width.max(0.5);
            a.say.push("Small holding tabs keep the parts in the sheet until you press them out.".into());
        }
        Stripes => {
            a.step.interval = ((s.interval * 0.8).max(0.05) * 1000.0).round() / 1000.0;
            // Closer lines burn darker, so take the power down as much.
            a.step = with_strength(&a.step, now, m);
            a.say.push("Lines closer together, with a little less power, so it stays as dark as before.".into());
            if a.step.interval == s.interval {
                a.say = vec!["The lines are already as close as they can be. A focus test helps more.".into()];
                a.test = Some(Test::Focus);
            }
        }
        Blurry => {
            a.say.push("Other settings do not help here: find the focus again, or look for warped material.".into());
            a.test = Some(Test::Focus);
        }
        Jagged => {
            a.say.push("Lines burnt to the left and to the right do not meet. \"Sharpen engravings\" measures and corrects that.".into());
            a.test = Some(Test::Sweeps);
        }
    }
    a
}

/// What differs, for example "Speed 260 to 225 mm/min".
pub fn changes(a: &Step, b: &Step) -> Vec<String> {
    let mut v = vec![];
    let n = |x: f64| format!("{}", (x * 1000.0).round() / 1000.0);
    for (what, x, y, unit) in [("Speed", a.speed, b.speed, " mm/min"), ("Power", a.power, b.power, " %"), ("Passes", a.passes as f64, b.passes as f64, ""), ("Line spacing", a.interval, b.interval, " mm"), ("Cut width", a.kerf, b.kerf, " mm"), ("Holding tabs", a.tabs as f64, b.tabs as f64, "")] {
        if (x - y).abs() > 1e-9 {
            v.push(format!("{what} {} to {}{unit}", n(x), n(y)));
        }
    }
    if a.air != b.air {
        v.push(format!("Air assist {}", if b.air { "on" } else { "off" }));
    }
    v
}

/// Takes over everything that decides about the quality; name, colour and the like stay.
pub fn take(to: &mut Step, from: &Step) {
    let (id, name, color, enabled) = (to.id, to.name.clone(), to.color, to.enabled);
    *to = Step { id, name, color, enabled, ..from.clone() };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(speed: f64, passes: u32) -> Step {
        Step { speed, power: 100.0, passes, ..Step::new(1, OpKind::Cut) }
    }
    fn tried(step: Step, verdict: Verdict) -> Try {
        Try { material: "Plywood 3 mm".into(), watts: 10.0, step, verdict }
    }

    #[test]
    fn answers_change_the_settings_in_the_right_direction() {
        let m = Machine::default();
        for k in OpKind::ALL {
            for (v, label) in answers(k) {
                for (speed, power) in [(300.0, 100.0), (3000.0, 40.0), (5000.0, 90.0), (900.0, 8.0)] {
                    let s = Step { speed, power, ..Step::new(1, k) };
                    let a = improve(&s, *v, &[], Some((20.0, 19.8)), &m);
                    let (old, new) = (strength(&s), strength(&a.step));
                    let what = format!("{k:?} {label} {speed} {power}: {:?}", a.step);
                    assert!((!a.say.is_empty() || !changes(&s, &a.step).is_empty()) && !label.is_empty(), "{what}");
                    assert!((1.0..=100.0).contains(&a.step.power) && a.step.speed >= 20.0 && a.step.speed <= m.max_feed[0] && a.step.passes <= MOST_PASSES, "{what}");
                    match v.lean() {
                        -1 => assert!(new > old * 1.04, "{what}"),
                        1 => assert!(new < old * 0.99 || a.test.is_some(), "{what}"),
                        _ => assert!((new / old - 1.0).abs() < 0.08, "{what}"),
                    }
                }
            }
        }
    }

    #[test]
    fn slow_machines_get_advice_too() {
        let m = Machine { max_feed: [150.0, 100.0], ..Default::default() };
        for k in OpKind::ALL {
            for (v, _) in answers(k) {
                let a = improve(&Step { speed: 120.0, ..Step::new(1, k) }, *v, &[], None, &m);
                assert!(a.step.speed >= 20.0 && a.step.speed <= 120.0, "{k:?} {v:?} {:?}", a.step);
            }
        }
    }

    #[test]
    fn slow_cuts_get_another_pass_instead() {
        let a = improve(&cut(110.0, 1), NotThrough, &[], None, &Machine::default());
        assert!(a.step.passes == 2 && a.step.speed >= SLOWEST_CUT, "{:?}", a.step);
    }

    /// Somebody who answers truthfully ends up with a good setting after a few burns, wherever they begin.
    #[test]
    fn the_search_narrows_down() {
        let m = Machine::default();
        for kind in [OpKind::Cut, OpKind::Engrave, OpKind::Photo] {
            for start in [0.25, 0.5, 0.9, 1.6, 3.0] {
                // It is good within 6 % of this strength.
                let good = if kind == OpKind::Cut { 0.45 } else { 0.012 };
                let first = Step { power: if kind == OpKind::Cut { 100.0 } else { 45.0 }, air: true, ..Step::new(1, kind) };
                let mut s = with_strength(&first, good * start, &m);
                let mut tries: Vec<Try> = vec![];
                let mut n = 0;
                while (strength(&s) / good - 1.0).abs() > 0.06 {
                    n += 1;
                    assert!(n < 14, "{kind:?} from {start}: {s:?} {} instead of {good}", strength(&s));
                    let weak = strength(&s) < good;
                    let v = match (kind, weak) {
                        (OpKind::Cut, true) => AlmostThrough,
                        (OpKind::Cut, false) => Charred,
                        (_, true) => TooLight,
                        _ => TooDark,
                    };
                    let next = improve(&s, v, &tries.iter().collect::<Vec<_>>(), None, &m).step;
                    tries.insert(0, tried(s, v));
                    s = next;
                }
            }
        }
    }

    #[test]
    fn a_measured_part_gives_the_width_of_the_beam() {
        let a = improve(&cut(260.0, 1), WrongSize, &[], Some((50.0, 49.85)), &Machine::default());
        assert!((a.step.kerf - 0.15).abs() < 1e-9 && changes(&cut(260.0, 1), &a.step) == ["Cut width 0 to 0.15 mm"]);
        assert_eq!(improve(&cut(260.0, 1), WrongSize, &[], None, &Machine::default()).step, cut(260.0, 1));
        assert_eq!(improve(&cut(260.0, 1), WrongSize, &[], Some((50.0, 40.0)), &Machine::default()).step.kerf, 1.0);
    }
}
