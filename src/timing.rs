//! Learns how long burns really take. The planner works out a time from the machine's speeds; this compares it with what
//! the clock said for finished burns, for the same design first and otherwise for engraving and outlines in general.
use crate::job::Job;
use serde::{Deserialize, Serialize};

/// A burn that ran from start to end at normal speed, pauses not counted
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Burn {
    /// Recognises the same design, wherever it lies on the bed
    pub print: u64,
    /// Calculated seconds of engraving and of outlines
    pub calc: [f64; 2],
    pub real: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    /// Nothing burnt yet
    Calculated,
    /// This design was burnt this many times.
    Same(usize),
    /// Other designs, this many
    Others(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    pub seconds: f64,
    pub source: Source,
}

const KEEP: usize = 300;

/// The same shapes with the same speeds give the same number. Power does not matter for the time.
pub fn print(job: &Job) -> u64 {
    let Some(first) = job.moves.first() else { return 0 };
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut add = |v: i64| h = (h ^ v as u64).wrapping_mul(0x100_0000_01b3).rotate_left(23);
    for m in &job.moves {
        // Hundredths of a millimetre, so rounding does not matter when the design was moved.
        add(((m.x as f64 - first.x as f64) * 50.0).round() as i64);
        add(((m.y as f64 - first.y as f64) * 50.0).round() as i64);
        add(if m.is_rapid() { -1 } else { m.feed as i64 });
    }
    add(job.moves.len() as i64);
    h
}

pub fn remember(burns: &mut Vec<Burn>, job: &Job, real: f64) {
    let calc: f64 = job.parts.iter().sum();
    // Something else happened if it is far off, such as a computer that went to sleep.
    if !(calc > 1.0 && real.is_finite() && (0.4..6.0).contains(&(real / calc))) {
        return;
    }
    burns.insert(0, Burn { print: print(job), calc: job.parts, real });
    burns.truncate(KEEP);
}

pub fn estimate(burns: &[Burn], job: &Job, print: u64) -> Estimate {
    let calc: f64 = job.parts.iter().sum();
    let same: Vec<&Burn> = burns.iter().filter(|b| b.print == print).take(5).collect();
    if !same.is_empty() {
        // The newest counts most. If the machine's settings changed since, the calculated times tell by how much.
        let (mut sum, mut weight) = (0.0, 0.0);
        for (i, b) in same.iter().enumerate() {
            let w = 0.6f64.powi(i as i32);
            sum += w * b.real / b.calc.iter().sum::<f64>().max(1e-9);
            weight += w;
        }
        return Estimate { seconds: calc * sum / weight, source: Source::Same(same.len()) };
    }
    if burns.is_empty() {
        return Estimate { seconds: calc, source: Source::Calculated };
    }
    let (k, extra) = factors(burns);
    let learnt = job.parts[0] * k[0] + job.parts[1] * k[1] + extra;
    Estimate { seconds: if calc > 0.0 { learnt } else { 0.0 }, source: Source::Others(burns.len().min(60)) }
}

/// How much longer engraving and outlines take than calculated, and seconds that every job needs besides. Least squares on
/// the relative error, held near "as calculated" until there are enough burns to know better.
fn factors(burns: &[Burn]) -> ([f64; 2], f64) {
    let mut a = [[0.0f64; 4]; 3];
    let start = [1.0, 1.0, 0.0];
    for (i, hold) in [0.15, 0.15, 0.002].into_iter().enumerate() {
        a[i][i] = hold;
        a[i][3] = hold * start[i];
    }
    for (age, b) in burns.iter().take(60).enumerate() {
        let w = 0.95f64.powi(age as i32) / b.real.max(1.0).powi(2);
        let x = [b.calc[0], b.calc[1], 1.0];
        for i in 0..3 {
            for j in 0..3 {
                a[i][j] += w * x[i] * x[j];
            }
            a[i][3] += w * x[i] * b.real;
        }
    }
    // The matrix is positive definite, so no pivots are needed.
    for i in 0..3 {
        for j in 0..3 {
            if i != j {
                let k = a[j][i] / a[i][i];
                for c in i..4 {
                    a[j][c] -= k * a[i][c];
                }
            }
        }
    }
    let v = |i: usize| a[i][3] / a[i][i];
    ([v(0).clamp(0.5, 5.0), v(1).clamp(0.5, 5.0)], v(2).clamp(0.0, 30.0))
}

/// Seconds left while it burns: `calc` is the calculated time up to now and in all, `total` the estimate for the whole job.
/// The pace of this very burn counts more and more.
pub fn left(calc: (f64, f64), total: f64, elapsed: f64) -> f64 {
    let (now, all) = (calc.0.min(calc.1), calc.1.max(1e-9));
    let expected = total / all;
    let trust = 20.0 + all * 0.1;
    let pace = (elapsed + trust * expected) / (now + trust);
    (all - now) * pace
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::{Machine, OpKind};
    use crate::geom::p;
    use crate::job::Event;

    fn job(rows: usize, cuts: usize, at: f64) -> Job {
        let mut j = Job::default();
        j.event(Event::Step { name: "Engrave".into(), kind: OpKind::Engrave, dynamic: true, air: false });
        for i in 0..rows {
            let x = if i % 2 == 0 { 0.0 } else { 100.0 };
            j.push(p(at + x, at + i as f64 * 0.1), 3000.0, crate::job::RAPID);
            j.push(p(at + 100.0 - x, at + i as f64 * 0.1), 3000.0, 5000);
        }
        j.event(Event::Step { name: "Cut".into(), kind: OpKind::Cut, dynamic: false, air: false });
        for i in 0..cuts {
            j.push(p(at + 50.0 * (i % 2) as f64, at + i as f64), 300.0, 10000);
        }
        j.finish(&Machine::default());
        j
    }
    /// A machine that is slower than calculated, by a different amount for each kind of work
    fn clock(j: &Job) -> f64 {
        j.parts[0] * 1.35 + j.parts[1] * 1.04 + 4.0
    }

    #[test]
    fn the_same_design_takes_as_long_as_last_time() {
        let (a, moved) = (job(200, 10, 5.0), job(200, 10, 81.37));
        assert!((a.parts[0] + a.parts[1] - a.seconds).abs() < 1e-6 && a.parts[0] > 60.0 && a.parts[1] > 60.0, "{:?} {}", a.parts, a.seconds);
        assert_eq!(print(&a), print(&moved), "moving it on the bed changes nothing");
        assert_ne!(print(&a), print(&job(200, 11, 5.0)));
        let mut b = vec![];
        let e = estimate(&b, &a, print(&a));
        assert!((e.seconds - a.seconds).abs() < 1e-6 && e.source == Source::Calculated, "{e:?}");
        remember(&mut b, &a, 300.0);
        let e = estimate(&b, &moved, print(&moved));
        assert!((e.seconds - 300.0).abs() < 1.0 && e.source == Source::Same(1), "{e:?}");
        // The newest burn counts most, and nonsense is not kept.
        remember(&mut b, &a, 310.0);
        remember(&mut b, &a, 90_000.0);
        let e = estimate(&b, &a, print(&a));
        assert!(e.source == Source::Same(2) && e.seconds > 305.0 && e.seconds < 310.0, "{e:?}");
    }

    #[test]
    fn other_designs_get_better_with_every_burn() {
        let new = job(700, 40, 0.0);
        let off = |b: &[Burn]| (estimate(b, &new, print(&new)).seconds / clock(&new) - 1.0).abs();
        let mut b = vec![];
        let first = off(&b);
        for (rows, cuts) in [(300, 5), (20, 60), (500, 2), (100, 30), (0, 25), (400, 0), (250, 20), (60, 10)] {
            let j = job(rows, cuts, 0.0);
            remember(&mut b, &j, clock(&j));
        }
        assert!(first > 0.1 && off(&b) < 0.03, "{first} -> {}", off(&b));
        // One single burn already helps, and one odd one does no harm to speak of.
        assert!(off(&b[..1]) < first);
        b.insert(0, Burn { print: 1, calc: [100.0, 100.0], real: 400.0 });
        assert!(off(&b) < 0.3, "{}", off(&b));
    }

    #[test]
    fn the_time_left_follows_the_pace() {
        assert!((left((0.0, 600.0), 700.0, 0.0) - 700.0).abs() < 1e-6);
        assert!(left((600.0, 600.0), 700.0, 900.0) == 0.0);
        // Half way, and it takes twice as long as thought: the rest will, too.
        let l = left((300.0, 600.0), 600.0, 600.0);
        assert!(l > 500.0 && l < 600.0, "{l}");
    }
}
