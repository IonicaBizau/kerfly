//! Background planning: the UI never waits for toolpaths or previews.
use crate::cam;
use crate::doc::*;
use crate::geom::*;
use crate::job::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

pub struct Preview {
    pub w: usize,
    pub h: usize,
    /// 0 = untouched, 255 = fully burnt
    pub burn: Vec<u8>,
    pub area: BBox,
}

enum Req {
    Plan(u64, Box<Project>, Box<Machine>, bool, Arc<AtomicBool>),
    Render(u64, Arc<Job>, usize, usize),
}

pub enum Out {
    Planned(u64, Arc<Job>),
    Rendered(u64, Preview),
}

pub struct Planner {
    tx: Sender<Req>,
    pub rx: Receiver<Out>,
    cancel: Arc<Mutex<Arc<AtomicBool>>>,
    next: u64,
}

impl Planner {
    pub fn new(wake: impl Fn() + Send + 'static) -> Planner {
        let (tx, rx) = channel::<Req>();
        let (otx, orx) = channel();
        std::thread::Builder::new()
            .name("planner".into())
            .stack_size(8 << 20)
            .spawn(move || {
                while let Ok(first) = rx.recv() {
                    // Only the newest request of each kind matters.
                    let (mut plan, mut draw) = (None, None);
                    for r in std::iter::once(first).chain(rx.try_iter()) {
                        match r {
                            Req::Plan(..) => plan = Some(r),
                            Req::Render(..) => draw = Some(r),
                        }
                    }
                    for r in [plan, draw].into_iter().flatten() {
                        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match &r {
                            Req::Plan(g, q, m, bed, stop) => cam::build(q, m, *bed, stop).ok().map(|j| Out::Planned(*g, Arc::new(j))),
                            Req::Render(g, j, upto, px) => render(j, *upto, *px).map(|q| Out::Rendered(*g, q)),
                        }));
                        let out = match (out, r) {
                            (Ok(o), _) => o,
                            (Err(_), Req::Plan(g, ..)) => {
                                let notes = vec!["This design could not be prepared. Try removing the object you added last.".into()];
                                Some(Out::Planned(g, Arc::new(Job { notes, ..Default::default() })))
                            }
                            _ => None,
                        };
                        if let Some(o) = out {
                            if otx.send(o).is_err() {
                                return;
                            }
                            wake();
                        }
                    }
                }
            })
            .expect("can start a thread");
        Planner { tx, rx: orx, cancel: Default::default(), next: 0 }
    }
    pub fn plan(&mut self, q: &Project, m: &Machine, on_bed: bool) -> u64 {
        self.next += 1;
        let stop = Arc::new(AtomicBool::new(false));
        let old = std::mem::replace(&mut *self.cancel.lock().unwrap_or_else(|e| e.into_inner()), stop.clone());
        old.store(true, Ordering::Relaxed);
        let _ = self.tx.send(Req::Plan(self.next, Box::new(q.clone()), Box::new(m.clone()), on_bed, stop));
        self.next
    }
    pub fn render(&mut self, j: &Arc<Job>, upto: usize, max_px: usize) -> u64 {
        self.next += 1;
        let _ = self.tx.send(Req::Render(self.next, j.clone(), upto, max_px));
        self.next
    }
}

/// Paint what the material will look like after the first `upto` moves.
pub fn render(j: &Job, upto: usize, max_px: usize) -> Option<Preview> {
    let b = j.burn?.grow(1.0, 1.0);
    let px = (b.w().max(b.h()) / (max_px as f64 - 2.0)).max(0.1);
    let (w, h) = ((b.w() / px).ceil() as usize + 1, (b.h() / px).ceil() as usize + 1);
    let mut acc = vec![0u16; w * h];
    let mut ev = j.events.iter().peekable();
    let mut solid = false;
    let mut prev = j.moves.first()?.p();
    let step = px * 0.7;
    for (i, m) in j.moves.iter().take(upto).enumerate() {
        while let Some((_, e)) = ev.next_if(|e| e.0 <= i) {
            if let Event::Step { kind, .. } = e {
                solid = !kind.is_raster();
            }
        }
        let q = m.p();
        if m.power() > 0.0 {
            let l = prev.dist(q);
            // Outlines are drawn solid; fills accumulate by the area each sample stands for.
            let n = (l / step).ceil().max(1.0);
            let ink = if solid { 200.0 } else { 255.0 * (0.35 + 0.65 * m.power().sqrt()) * (l / n) * 0.1 / (px * px) };
            let ink = ink.min(255.0);
            for k in 0..n as usize {
                let v = prev.lerp(q, (k as f64 + 0.5) / n);
                // Share each sample between its four nearest pixels, or engraved areas would show false stripes.
                let (fx, fy) = ((v.x - b.min.x) / px - 0.5, (b.max.y - v.y) / px - 0.5);
                let (x, y) = (fx.max(0.0) as usize, fy.max(0.0) as usize);
                let (fx, fy) = ((fx - x as f64).clamp(0.0, 1.0), (fy - y as f64).clamp(0.0, 1.0));
                if x + 1 < w && y + 1 < h {
                    let i = y * w + x;
                    for (i, k) in [(i, (1.0 - fx) * (1.0 - fy)), (i + 1, fx * (1.0 - fy)), (i + w, (1.0 - fx) * fy), (i + w + 1, fx * fy)] {
                        acc[i] = acc[i].saturating_add((ink * k * 64.0) as u16);
                    }
                }
            }
        }
        prev = q;
    }
    let area = BBox { min: p(b.min.x, b.max.y - h as f64 * px), max: p(b.min.x + w as f64 * px, b.max.y) };
    Some(Preview { w, h, burn: acc.into_iter().map(|v| (v / 64).min(255) as u8).collect(), area })
}
