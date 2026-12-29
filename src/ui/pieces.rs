//! Taking a drawing apart into the pieces that will fall out of the material, and moving those around.
use super::*;
use crate::arrange;
use crate::nest::{self, Ask, Part, Put, Turn};
use egui::DragValue;
use std::sync::atomic::{AtomicBool, Ordering};

/// How long to look for a better fit. Few pieces are done sooner.
const NEST_TIME: Duration = Duration::from_secs(10);

/// Pieces being fitted together, and what is needed to move them when that is done.
pub struct Nesting {
    ids: Vec<Vec<u64>>,
    /// The design as it was: the answer is worthless for any other.
    objects: Vec<Object>,
    area: P,
    /// Distance from the corner of the sheet; none without a sheet.
    corner: Option<f64>,
    old: P,
    /// Plain rows, to compare with.
    rows: Option<Vec<Put>>,
    stop: Arc<AtomicBool>,
    rx: std::sync::mpsc::Receiver<Option<Vec<Put>>>,
}

impl Drop for Nesting {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The part of a name in brackets, such as "red lines".
pub fn role(name: &str) -> &str {
    name.rsplit_once(" (").map_or(name, |q| q.1.trim_end_matches(')'))
}

/// Is most of this drawing inside the outline?
fn holds(outer: &Path, inner: &[Path]) -> bool {
    let n: usize = inner.iter().map(|q| q.pts.len()).sum();
    let every = (n / 40).max(1);
    let (mut inside, mut seen) = (0, 0);
    for q in inner.iter().flat_map(|q| &q.pts).step_by(every) {
        seen += 1;
        inside += outer.contains(*q) as usize;
    }
    inside * 2 > seen
}

/// Where an object lies: its lines, or points all over a picture.
fn traces(o: &Object) -> Vec<Path> {
    match (&o.shape, o.shape.subs()) {
        (Shape::Vector(_), Some(s)) => s.iter().flat_map(|s| &s.paths).map(|q| q.transformed(&o.xf)).collect(),
        _ => vec![all_over(o)],
    }
}

/// Points spread evenly over the area of an object.
fn all_over(o: &Object) -> Path {
    let b = o.local_box();
    let at = |i: usize| (i as f64 + 0.5) / 7.0;
    Path::new((0..49).map(|i| o.xf.apply(p(b.min.x + b.w() * at(i % 7), b.min.y + b.h() * at(i / 7)))).collect(), false)
}

impl App {
    pub fn kind_of(&self, o: &Object) -> OpKind {
        self.project.step(o.step).map_or(OpKind::Engrave, |s| s.kind)
    }

    /// The outer edge of a piece, on the bed.
    fn outline(&self, group: u64) -> Option<Path> {
        let size = |q: &Path| q.bbox().w() * q.bbox().h();
        let cuts = self.project.objects.iter().filter(|o| o.group == group && self.kind_of(o) == OpKind::Cut);
        let paths = cuts.filter_map(|o| Some((o, o.shape.subs()?))).flat_map(|(o, s)| s.iter().flat_map(|s| &s.paths).filter(|q| q.closed).map(|q| q.transformed(&o.xf)));
        paths.max_by(|a, b| size(a).total_cmp(&size(b)))
    }

    fn rests_on(&self, o: &Object, group: u64) -> bool {
        self.outline(group).is_some_and(|e| self.lies_in(o, &e))
    }

    fn lies_in(&self, o: &Object, edge: &Path) -> bool {
        if !edge.bbox().intersects(&o.bbox()) {
            return false;
        }
        // Engraving may be a little larger than its piece, so that it reaches the edge everywhere.
        holds(edge, &traces(o)) || (self.kind_of(o) != OpKind::Cut && holds(edge, &[all_over(o)]))
    }

    /// Everything that is selected together with this object.
    pub fn mates(&self, id: u64) -> Vec<u64> {
        let Some(o) = self.project.get(id) else { return vec![] };
        let cut = self.kind_of(o) == OpKind::Cut;
        if o.group == 0 || (self.loose_engraving && !cut) {
            return vec![id];
        }
        let edge = self.project.objects.iter().any(|q| q.group == 0 && q.visible).then(|| self.outline(o.group)).flatten();
        let joins = |q: &&Object| {
            let q_cut = self.kind_of(q) == OpKind::Cut;
            if q.group == o.group {
                return !self.loose_engraving || q_cut;
            }
            // Text, pictures or holes added later lie loosely on the piece and travel along.
            q.group == 0 && (q_cut || !self.loose_engraving) && q.visible && edge.as_ref().is_some_and(|e| self.lies_in(q, e))
        };
        self.project.objects.iter().filter(joins).map(|q| q.id).collect()
    }

    pub fn select_whole_pieces(&mut self) {
        for id in self.selection.clone().into_iter().flat_map(|id| self.mates(id)).collect::<Vec<_>>() {
            if !self.selection.contains(&id) {
                self.selection.push(id);
            }
        }
    }

    /// Engraving that was moved on its own now belongs to the piece it lies on.
    pub fn reattach(&mut self, only: Option<&[u64]>) {
        let mut groups: Vec<(u64, u32, String)> = vec![];
        for o in self.project.objects.iter().filter(|o| o.group != 0 && self.kind_of(o) == OpKind::Cut) {
            if groups.iter().all(|g| g.0 != o.group) {
                groups.push((o.group, o.sheet, o.name.split(" (").next().unwrap_or("Piece").to_string()));
            }
        }
        let mut change = vec![];
        for o in self.project.objects.iter().filter(|o| only.is_none_or(|v| v.contains(&o.id))) {
            let cuttable = groups.iter().any(|g| g.0 == o.group);
            if self.kind_of(o) == OpKind::Cut || !cuttable || self.rests_on(o, o.group) {
                continue;
            }
            let on = groups.iter().find(|g| g.1 == o.sheet && self.rests_on(o, g.0));
            change.push((o.id, on.map_or(0, |g| g.0), on.map(|g| format!("{} ({})", g.2, role(&o.name)))));
        }
        for (id, group, name) in change {
            if let Some(o) = self.project.get_mut(id) {
                o.group = group;
                o.name = name.unwrap_or_else(|| role(&o.name).to_string());
            }
        }
    }

    /// Could the selected drawing hold several pieces?
    pub fn has_pieces(&self) -> bool {
        let sel: Vec<&Object> = self.project.objects.iter().filter(|o| self.selection.contains(&o.id)).collect();
        let lines = |o: &&&Object| matches!(o.shape, Shape::Vector(_)) && !self.kind_of(o).is_raster();
        sel.iter().all(|o| o.group == 0) && sel.iter().filter(lines).filter_map(|o| o.shape.subs()).map(|s| s.len()).sum::<usize>() > 1
    }

    /// Split the selected objects into pieces. A piece is an outline with its holes and everything drawn on it.
    pub fn split_pieces(&mut self) {
        struct Atom {
            obj: usize,
            sub: Sub,
            /// On the bed.
            paths: Vec<Path>,
            area: f64,
            line: bool,
            erase: bool,
            piece: Option<usize>,
        }
        // Also look at what is not selected: engraving belongs to its piece even if only the outlines were clicked.
        let src: Vec<Object> = self.project.objects.iter().filter(|o| self.selection.contains(&o.id) || (o.group == 0 && o.visible)).cloned().collect();
        let kinds: Vec<OpKind> = src.iter().map(|o| self.kind_of(o)).collect();
        let vector = |o: &Object| matches!(o.shape, Shape::Vector(_));
        let picked = |i: usize| self.selection.contains(&src[i].id);
        // Pieces are made by cutting. In a drawing without cuts, its lines are the next best thing.
        let cuts = |i: &usize| vector(&src[*i]) && kinds[*i] == OpKind::Cut;
        let base = if (0..src.len()).any(|i| cuts(&i)) { OpKind::Cut } else { OpKind::Score };
        let any_cut_picked = (0..src.len()).filter(cuts).any(picked);
        let makes_pieces: Vec<bool> = (0..src.len()).map(|i| kinds[i] == base && (picked(i) || (base == OpKind::Cut && !any_cut_picked))).collect();
        let mut atoms: Vec<Atom> = vec![];
        for (i, o) in src.iter().enumerate().filter(|q| vector(q.1)) {
            for s in o.shape.subs().into_iter().flat_map(|s| s.iter()) {
                let paths: Vec<Path> = s.paths.iter().map(|q| q.transformed(&o.xf)).collect();
                let b = s.bbox();
                let area = b.w() * b.h() * o.xf.det().abs();
                atoms.push(Atom { obj: i, sub: s.clone(), paths, area, line: makes_pieces[i], erase: s.erase, piece: None });
            }
        }
        if atoms.len() > 5000 {
            return self.toast(WARN, "This drawing has too many parts to take apart.");
        }
        // The outer edge of every shape that could be a piece, largest first.
        let mut outers: Vec<(usize, Path, BBox)> = vec![];
        for (i, a) in atoms.iter().enumerate().filter(|a| a.1.line) {
            let size = |q: &&Path| q.bbox().w() * q.bbox().h();
            if let Some(q) = a.paths.iter().filter(|q| q.closed).max_by(|x, y| size(x).total_cmp(&size(y))) {
                outers.push((i, q.clone(), q.bbox()));
            }
        }
        outers.sort_by(|a, b| atoms[b.0].area.total_cmp(&atoms[a.0].area));
        let home = |paths: &[Path], area: f64, me: usize| -> Option<usize> {
            let b = paths.iter().fold(BBox::EMPTY, |b, q| b.union(&q.bbox()));
            outers.iter().take_while(|o| atoms[o.0].area > area).find(|o| o.0 != me && o.2.intersects(&b) && holds(&o.1, paths)).map(|o| o.0)
        };
        let found: Vec<Option<usize>> = atoms
            .iter()
            .enumerate()
            .map(|(i, a)| {
                // Engraving may cover its piece completely, so its size does not matter.
                let on = home(&a.paths, if kinds[a.obj] == base { a.area } else { 0.0 }, i);
                on.or(a.line.then_some(i))
            })
            .collect();
        let on_piece: Vec<Option<usize>> = src
            .iter()
            .map(|o| (!vector(o)).then(|| home(&[all_over(o)], 0.0, usize::MAX)).flatten())
            .collect();
        for (a, f) in atoms.iter_mut().zip(found) {
            a.piece = f;
        }
        // White shapes stay with the dark shape they cut into.
        for i in 0..atoms.len() {
            if atoms[i].erase {
                let b = atoms[i].sub.bbox();
                if let Some(j) = (0..i).rev().find(|j| atoms[*j].obj == atoms[i].obj && !atoms[*j].erase && atoms[*j].sub.bbox().intersects(&b)) {
                    atoms[i].piece = atoms[j].piece;
                }
            }
        }
        let mut pieces: Vec<usize> = atoms.iter().filter_map(|a| a.piece).collect();
        pieces.sort();
        pieces.dedup();
        if pieces.len() < 2 {
            return self.toast(WARN, "This drawing is a single piece.");
        }

        // Leave alone what has nothing to do with these pieces.
        let used: Vec<bool> = (0..src.len()).map(|i| picked(i) || on_piece[i].is_some() || atoms.iter().any(|a| a.obj == i && a.piece.is_some())).collect();
        let gone: Vec<u64> = src.iter().zip(&used).filter(|q| *q.1).map(|q| q.0.id).collect();
        self.project.objects.retain(|o| !gone.contains(&o.id));
        self.selection.clear();
        let mut parts: HashMap<(Option<usize>, usize), Vec<Sub>> = HashMap::new();
        for a in atoms {
            parts.entry((a.piece, a.obj)).or_default().push(a.sub);
        }
        for (n, piece) in pieces.iter().enumerate() {
            let group = self.project.next_id;
            self.project.next_id += 1;
            for (i, o) in src.iter().enumerate() {
                if on_piece[i] == Some(*piece) {
                    self.project.add(Object { group, ..o.clone() });
                }
                if let Some(subs) = parts.remove(&(Some(*piece), i)) {
                    let what = if kinds[i].is_raster() { "engraving" } else { role(&o.name) };
                    let q = Object::new(format!("Piece {} ({what})", n + 1), o.step, o.xf, Shape::Vector(Arc::new(subs)));
                    self.project.add(Object { group, visible: o.visible, sheet: o.sheet, ..q });
                }
            }
        }
        // Whatever lies beside all pieces stays as it was.
        for (i, o) in src.iter().enumerate().filter(|q| used[q.0]) {
            if let Some(rest) = parts.remove(&(None, i)) {
                self.project.add(Object { visible: o.visible, sheet: o.sheet, ..Object::new(o.name.clone(), o.step, o.xf, Shape::Vector(Arc::new(rest))) });
            } else if !vector(o) && on_piece[i].is_none() {
                self.project.add(o.clone());
            }
        }
        self.toast(GOOD, format!("{} pieces: drag one to move it", pieces.len()));
    }

    /// Pieces as lists of object ids. Loose things lying on a piece travel with it; those beside all pieces count as
    /// pieces themselves, so nothing is put on top of them.
    fn units(&self) -> Vec<(Vec<u64>, BBox, Option<Path>)> {
        struct Unit {
            group: u64,
            ids: Vec<u64>,
            area: BBox,
            sheet: u32,
            edge: Option<Path>,
        }
        let size = |b: &BBox| b.w() * b.h();
        let mut v: Vec<Unit> = vec![];
        let mut rest: Vec<(bool, &Object)> = vec![];
        for o in &self.project.objects {
            let cut = self.kind_of(o) == OpKind::Cut;
            // While engraving moves on its own it may be anywhere.
            if o.group == 0 || (self.loose_engraving && !cut) {
                rest.push((!cut, o));
                continue;
            }
            match v.iter_mut().find(|q| q.group == o.group) {
                Some(q) => {
                    q.ids.push(o.id);
                    q.area = q.area.union(&o.tight_bbox());
                }
                None => v.push(Unit { group: o.group, ids: vec![o.id], area: o.tight_bbox(), sheet: o.sheet, edge: self.outline(o.group) }),
            }
        }
        // Outlines first and the largest of them first, so that holes find what they belong to.
        rest.sort_by(|a, b| a.0.cmp(&b.0).then(size(&b.1.bbox()).total_cmp(&size(&a.1.bbox()))));
        for (loose, o) in rest {
            let mut best: Option<usize> = None;
            for (i, q) in v.iter().enumerate() {
                if q.sheet == o.sheet && best.is_none_or(|b| size(&q.area) < size(&v[b].area)) && q.edge.as_ref().is_some_and(|e| self.lies_in(o, e)) {
                    best = Some(i);
                }
            }
            match best {
                Some(i) => {
                    v[i].ids.push(o.id);
                    v[i].area = v[i].area.union(&o.tight_bbox());
                }
                None => {
                    let edge = if loose { None } else { traces(o).into_iter().filter(|q| q.closed).max_by(|a, b| size(&a.bbox()).total_cmp(&size(&b.bbox()))) };
                    v.push(Unit { group: 0, ids: vec![o.id], area: o.tight_bbox(), sheet: o.sheet, edge });
                }
            }
        }
        v.into_iter().filter(|q| !q.area.is_empty()).map(|q| (q.ids, q.area, q.edge)).collect()
    }

    /// Leave no gaps in the numbers of the sheets, and never show an empty one while there is something on another.
    pub fn tidy_sheets(&mut self) {
        let mut used: Vec<u32> = self.project.objects.iter().map(|o| o.sheet).collect();
        used.sort();
        used.dedup();
        for o in &mut self.project.objects {
            o.sheet = used.binary_search(&o.sheet).unwrap_or(0) as u32;
        }
        if !used.is_empty() && self.project.objects.iter().all(|o| !o.visible) {
            self.show_sheet(0);
        }
    }

    /// The material to arrange on: at the front left corner of the bed.
    pub fn sheet(&self) -> Option<BBox> {
        let (m, s) = (&self.settings.machine, &self.settings);
        s.sheet_on.then(|| BBox::new(p(0.0, 0.0), p(s.sheet.0.min(m.bed_w), s.sheet.1.min(m.bed_h))))
    }

    /// (sheet shown now, number of sheets)
    pub fn sheets(&self) -> (u32, u32) {
        let last = self.project.objects.iter().map(|o| o.sheet).max().unwrap_or(0);
        let now = self.project.objects.iter().filter(|o| o.visible && (o.group != 0 || o.sheet > 0)).map(|o| o.sheet).max().unwrap_or(0);
        (now, last + 1)
    }

    /// Only the pieces of this sheet are shown and burnt.
    pub fn show_sheet(&mut self, n: u32) {
        for o in &mut self.project.objects {
            o.visible = o.sheet == n;
        }
        self.selection.clear();
    }

    /// The material a piece takes up, for fitting others around it and into its holes.
    fn part_of(&self, ids: &[u64], edge: Option<&Path>, holes: bool) -> Part {
        let near = |a: &BBox, b: &BBox| a.min.dist(b.min).max(a.max.dist(b.max)) < 0.5;
        let quad = |o: &Object| vec![Path::new(o.corners().to_vec(), true)];
        let of: Vec<&Object> = self.project.objects.iter().filter(|o| ids.contains(&o.id)).collect();
        let on_bed = |o: &Object, q: &Path| q.transformed(&o.xf);
        // The outline first, then what is cut out of it.
        let mut cuts: Vec<Path> = edge.cloned().into_iter().collect();
        let mut part = Part::default();
        if edge.is_none() {
            // Text, pictures and loose lines keep their whole rectangle.
            let b = of.iter().fold(BBox::EMPTY, |b, o| b.union(&o.tight_bbox()));
            return Part { areas: vec![vec![Path::rect(b.min.x, b.min.y, b.w(), b.h())]], lines: vec![] };
        }
        for o in of.iter().filter(|o| self.kind_of(o) == OpKind::Cut) {
            for q in o.shape.subs().into_iter().flat_map(|s| s.iter()).flat_map(|s| &s.paths).map(|q| on_bed(o, q)) {
                if !q.closed {
                    part.lines.push(q);
                } else if edge != Some(&q) {
                    // An outline drawn twice must not turn the piece into a hole.
                    let twice = cuts.iter().any(|c| near(&c.bbox(), &q.bbox()));
                    if twice || !holes { part.areas.push(vec![q]) } else { cuts.push(q) }
                }
            }
        }
        let mut detail = 0;
        for o in of.iter().filter(|o| self.kind_of(o) != OpKind::Cut) {
            let Some(subs) = o.shape.subs() else {
                part.areas.push(quad(o));
                continue;
            };
            for s in subs.iter().filter(|s| !s.erase) {
                let v: Vec<Path> = s.paths.iter().chain(s.ink.iter().flatten()).map(|q| on_bed(o, q)).collect();
                let inside = edge.is_some_and(|e| v.iter().flat_map(|q| &q.pts).all(|q| e.contains(*q)) && !arrange::cross(std::slice::from_ref(e), &v));
                if inside && cuts.len() < 2 {
                    continue;
                }
                detail += v.iter().map(|q| q.pts.len()).sum::<usize>();
                for q in v {
                    // Whatever is burnt in a hole or beside the piece needs its place as well.
                    if q.closed { part.areas.push(vec![q]) } else { part.lines.push(q) }
                }
            }
        }
        // Very fine engraving would take too long to look at line by line.
        if detail > 5000 {
            let hull = |q: &Path| Path::new(convex_hull(q.pts.clone()), true);
            part.areas = part.areas.iter().flatten().map(|q| vec![hull(q)]).collect();
            part.lines = part.lines.iter().map(hull).collect();
        }
        if !cuts.is_empty() {
            part.areas.push(cuts);
        }
        part
    }

    /// Move all pieces close together, on as few sheets as possible. Rectangles are done at once, other shapes take a while.
    pub fn arrange_pieces(&mut self) {
        if self.nesting.is_some() {
            return;
        }
        let units = self.units();
        let sheet = self.sheet();
        // On a sheet the gap is also kept to the edges, which are rarely perfectly straight or placed.
        let edge = if sheet.is_some() { self.piece_gap } else { 0.0 };
        let area = sheet.map_or(p(self.settings.machine.bed_w, self.settings.machine.bed_h), |s| s.max);
        // What lies in a hole must be cut before the hole, which is certain only within one step. Loose things would stick
        // to the piece around them.
        let mut cutting: Vec<u32> = self.project.objects.iter().filter(|o| self.kind_of(o) == OpKind::Cut).map(|o| o.step).collect();
        cutting.sort();
        cutting.dedup();
        let one = cutting.len() == 1 && self.project.step(cutting[0]).is_some_and(|s| s.enabled);
        let holes = one && self.project.objects.iter().all(|o| o.group != 0);
        let parts = units.iter().map(|u| self.part_of(&u.0, u.2.as_ref(), holes)).collect();
        let ask = Ask { parts, sheet: (area.x - 2.0 * edge, area.y - 2.0 * edge), gap: self.piece_gap, turn: self.turn_pieces };
        let old = units.iter().fold(BBox::EMPTY, |b, u| b.union(&u.1)).min;
        let (stop, (tx, rx)) = (Arc::new(AtomicBool::new(false)), std::sync::mpsc::channel());
        let work = Nesting {
            ids: units.into_iter().map(|u| u.0).collect(),
            objects: self.project.objects.clone(),
            area,
            corner: if sheet.is_some() { Some(edge) } else { None },
            old,
            rows: nest::boxes(&ask),
            stop: stop.clone(),
            rx,
        };
        if !nest::worth(&ask) && work.rows.is_some() {
            let rows = work.rows.clone();
            return self.put_pieces(&work, rows);
        }
        std::thread::spawn(move || {
            let _ = tx.send(nest::nest(&ask, &stop, NEST_TIME));
        });
        self.nesting = Some(work);
    }

    pub fn receive_nest(&mut self, ctx: &egui::Context) {
        let Some(work) = self.nesting.take() else { return };
        match work.rx.try_recv() {
            Ok(v) => self.put_pieces(&work, v),
            // Only a bug ends the search without an answer; the rows are still good.
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                let rows = work.rows.clone();
                self.put_pieces(&work, rows);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) if self.project.objects != work.objects => {
                work.stop.store(true, Ordering::Relaxed);
                self.toast(WARN, "Arranging was stopped because the design changed.");
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                self.nesting = Some(work);
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
    }

    fn put_pieces(&mut self, work: &Nesting, found: Option<Vec<Put>>) {
        if self.project.objects != work.objects {
            return self.toast(WARN, "Arranging was stopped because the design changed.");
        }
        let Some(spots) = found else {
            let what = if work.corner.is_some() { "sheet" } else { "bed" };
            return self.toast(WARN, format!("At least one piece is larger than the {what}. A smaller gap or letting pieces turn may help."));
        };
        let size = spots.iter().fold(p(0.0, 0.0), |m, s| p(m.x.max(s.area.max.x), m.y.max(s.area.max.y)));
        // Without a sheet, keep the front left corner where it is, as far as the bed allows.
        let corner = match work.corner {
            Some(edge) => p(edge, edge),
            None => p(work.old.x.min(work.area.x - size.x).max(0.0), work.old.y.min(work.area.y - size.y).max(0.0)),
        };
        for (ids, s) in work.ids.iter().zip(&spots) {
            let t = s.xf.then(Affine::translate(corner.x, corner.y));
            for o in self.project.objects.iter_mut().filter(|o| ids.contains(&o.id)) {
                o.xf = o.xf.then(t);
                o.sheet = s.sheet;
            }
        }
        self.show_sheet(0);
        let (last, used) = nest::score(&spots);
        let saved = work.rows.as_ref().map(|r| nest::score(r)).filter(|r| r.0 == last).map_or(0.0, |r| (1.0 - used / r.1) * 100.0);
        if last > 0 {
            self.toast(GOOD, format!("The pieces need {} sheets. You see the first one; switch under Pieces.", last + 1));
        } else if saved >= 1.0 {
            self.toast(GOOD, format!("All pieces now fit on {:.0} × {:.0} mm, {saved:.0}% less than side by side", size.x, size.y));
        } else {
            self.toast(GOOD, format!("All pieces now fit on {:.0} × {:.0} mm", size.x, size.y));
        }
    }

    /// Would cutting one piece run through another?
    pub fn pieces_overlap(&self) -> bool {
        if let Some(v) = self.overlap.get() {
            return v;
        }
        let v: Vec<(u64, BBox, Vec<Path>)> = self
            .project
            .objects
            .iter()
            .filter(|o| o.visible && o.group != 0 && self.kind_of(o) == OpKind::Cut)
            .filter_map(|o| Some((o.group, o.tight_bbox(), o.shape.subs()?.iter().flat_map(|s| &s.paths).map(|q| q.transformed(&o.xf)).collect())))
            .collect();
        let hit = (0..v.len()).any(|i| (0..i).any(|j| v[i].0 != v[j].0 && v[i].1.intersects(&v[j].1) && arrange::cross(&v[i].2, &v[j].2)));
        self.overlap.set(Some(hit));
        hit
    }

    pub fn pieces_card(&mut self, ui: &mut Ui) {
        if self.project.objects.iter().all(|o| o.group == 0) {
            return;
        }
        card(ui, |ui| {
            title(ui, "Pieces");
            small(ui, "Drag a piece to move it, or turn it with the round handle.");
            if self.pieces_overlap() {
                note(ui, WARN, "Some pieces overlap and would be cut through.");
            }
            let (now, count) = self.sheets();
            if count > 1 {
                ui.horizontal(|ui| {
                    if ui.add_enabled(now > 0, icon_btn(Icon::Left, "Previous sheet")).clicked() {
                        self.show_sheet(now - 1);
                    }
                    ui.strong(format!("Sheet {} of {count}", now + 1));
                    if ui.add_enabled(now + 1 < count, icon_btn(Icon::Right, "Next sheet")).clicked() {
                        self.show_sheet(now + 1);
                    }
                });
                small(ui, "Only the sheet you see is burnt.");
            }
            if ui.checkbox(&mut self.loose_engraving, "Move engraving separately").on_hover_text("Off: engraving stays on its piece. You can also hold Alt and drag to move just one part.").changed() {
                // What was selected under the old rule must not be dragged under the new one.
                self.selection.clear();
                if !self.loose_engraving {
                    self.reattach(None);
                }
            }
            ui.horizontal(|ui| {
                let (w, h) = (self.settings.machine.bed_w, self.settings.machine.bed_h);
                let s = &mut self.settings;
                ui.checkbox(&mut s.sheet_on, "Sheet size").on_hover_text("The size of your material. Lay it in the front left corner of the bed.");
                if s.sheet_on {
                    name(ui.add(DragValue::new(&mut s.sheet.0).range(10.0..=w).speed(0.5).max_decimals(1)), "Sheet width");
                    ui.label("×");
                    name(ui.add(DragValue::new(&mut s.sheet.1).range(10.0..=h).speed(0.5).max_decimals(1).suffix(" mm")), "Sheet depth");
                }
            });
            ui.horizontal(|ui| {
                if ui.add_enabled(self.nesting.is_none(), egui::Button::new("Arrange to save material")).clicked() {
                    self.arrange_pieces();
                }
                name(ui.add(DragValue::new(&mut self.piece_gap).range(0.0..=50.0).speed(0.05).max_decimals(1).prefix("gap ").suffix(" mm")), "Gap between pieces");
            });
            ui.horizontal(|ui| {
                ui.label("Turn pieces");
                let tip = "More freedom saves more material. Half turns keep the direction of the wood grain.";
                let r = egui::ComboBox::from_id_salt("turn pieces").width(190.0).selected_text(self.turn_pieces.label()).show_ui(ui, |ui| {
                    for t in Turn::ALL {
                        ui.selectable_value(&mut self.turn_pieces, t, t.label());
                    }
                });
                name(r.response.on_hover_text(tip), "Turn pieces when arranging");
            });
            if let Some(n) = &self.nesting {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Fitting the pieces together…");
                    if ui.button("Stop").on_hover_text("Use the best arrangement found so far").clicked() {
                        n.stop.store(true, Ordering::Relaxed);
                    }
                });
            }
        });
    }
}
