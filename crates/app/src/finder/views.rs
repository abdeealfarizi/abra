use super::ink::{extent, pen, point, Pen};
use super::window::{Focus, Win};
use crate::prefs::{self, tr};
use crate::spotlight::pics::{Look, Picture};
use nacre_core::finder::frame::BAR;
use nacre_core::finder::order::Key;
use nacre_core::finder::{columns, gallery, icons, list, rename, trail, Area, Entry, View};
use nacre_core::foldericon;
use nacre_core::i18n::Lang;
use nacre_core::symbols::Sym;
use nacre_core::fileinfo;
use nacre_platform::files::{self, Known};
use nacre_platform::{agenda, time};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use windows::UI::Composition::ContainerVisual;

const HEAD_LINE: f32 = 78.0;
const SMALL: f32 = 16.0;

struct Cell {
    v: ContainerVisual,
    look: u64,
    hungry: bool,
}

pub struct Roll {
    pub clip: ContainerVisual,
    inner: ContainerVisual,
    cells: HashMap<usize, Cell>,
    pub at: f32,
}

#[derive(Default)]
pub struct Stage {
    pub rolls: Vec<Roll>,
    pub across: f32,
    built: String,
    extra: Option<(ContainerVisual, String)>,
    glide: Option<Range<f32>>,
}

const KNOWN: [Known; 6] = [Known::Desktop, Known::Documents, Known::Downloads, Known::Pictures, Known::Music, Known::Movies];

pub fn face(e: &Entry) -> Look {
    if !e.dir {
        let app = e.path.starts_with("shell:") || [".exe", ".lnk", ".appref-ms"].iter().any(|t| e.path.to_ascii_lowercase().ends_with(t)) || !e.path.contains('\\');
        if app {
            return Look::App;
        }
        return if matches!(fileinfo::kind(&e.name, false), "Berkas Gambar" | "Film" | "Dokumen PDF") { Look::Photo } else { Look::File };
    }
    if e.path.len() <= 3 && e.path.contains(':') {
        return Look::File;
    }
    let mark = foldericon::mark_for(trail::leaf(&e.path)).filter(|_| KNOWN.iter().any(|k| files::known(*k).is_some_and(|p| p.eq_ignore_ascii_case(&e.path))));
    Look::Folder(mark)
}

pub fn dated(changed: i64) -> String {
    let Some((day, minutes)) = u64::try_from(changed).ok().filter(|t| *t > 0).and_then(agenda::local_ticks) else { return "--".into() };
    let (now, p) = (time::local_now(), prefs::get());
    fileinfo::moment((day.0, day.1, day.2, minutes / 60, minutes % 60), (now.year, now.month, now.day), p.lang, p.clock_24h)
}

pub fn sized(e: &Entry) -> String {
    if e.dir && e.size == 0 { "--".into() } else { fileinfo::size(e.size, prefs::get().lang != Lang::En) }
}

impl Stage {
    pub fn roll(&self, i: usize) -> f32 {
        self.rolls.get(i).map_or(0.0, |r| r.at)
    }

    pub fn reset(&mut self) {
        self.rolls.iter_mut().for_each(|r| r.at = 0.0);
        self.across = 0.0;
        self.glide = None;
    }

    pub fn forget(&mut self) {
        self.built.clear();
    }
}

struct Seen {
    range: Range<usize>,
    n: usize,
}

impl Win {
    pub fn body_size(&self) -> (f32, f32) {
        (self.frame.body.w, self.frame.body.h)
    }

    pub fn icon_grid(&self) -> icons::Icons {
        icons::Icons::lay(self.body_size().0, self.desk.len())
    }

    pub fn strip(&self) -> gallery::Strip {
        let (w, h) = self.body_size();
        gallery::Strip { n: self.desk.len(), w: (w - self.info_wide()).max(1.0), h }
    }

    pub fn info_wide(&self) -> f32 {
        if self.desk.view() == View::Gallery && self.body_size().0 > 2.0 * gallery::INFO { gallery::INFO } else { 0.0 }
    }

    pub fn panes(&self) -> columns::Panes {
        columns::Panes { n: self.desk.panes().len() + usize::from(self.previews()), w: self.body_size().0 }
    }

    fn previews(&self) -> bool {
        self.desk.view() == View::Columns && matches!(self.desk.chosen().as_slice(), [e] if !e.dir)
    }

    pub fn long(&self, roll: usize) -> f32 {
        match self.desk.view() {
            View::Icons => self.icon_grid().height(),
            View::List => list::Lines { n: self.desk.len() }.height(),
            View::Columns => columns::height(self.desk.panes().get(roll).map_or(0, |p| p.items.len())),
            View::Gallery => self.strip().most() + self.strip().w,
        }
    }

    pub fn most(&self, roll: usize) -> f32 {
        let room = if self.desk.view() == View::Gallery { self.strip().w } else { self.body_size().1 };
        (self.long(roll) - room).max(0.0)
    }

    pub fn scroll_to(&mut self, roll: usize, to: f32, smooth: bool) {
        let to = to.clamp(0.0, self.most(roll));
        let flat = self.desk.view() == View::Gallery;
        let Some(r) = self.stage.rolls.get_mut(roll) else { return };
        let from = std::mem::replace(&mut r.at, to);
        let smooth = smooth && !prefs::get().reduce_motion && (from - to).abs() > 1.0;
        let end = -(to * self.ink.d).round();
        if smooth {
            self.stage.glide = Some(match self.stage.glide.take() {
                Some(g) => g.start.min(from).min(to)..g.end.max(from).max(to),
                None => from.min(to)..from.max(to),
            });
            self.draw_body();
            if let Some(r) = self.stage.rolls.get(roll) {
                let _ = crate::motion::glide(&self.comp, &r.inner, if flat { "Offset.X" } else { "Offset.Y" }, end, super::window::GLIDE_MS);
            }
            self.after_glide();
        } else {
            self.stage.glide = None;
            if let Some(r) = self.stage.rolls.get(roll) {
                let _ = r.inner.SetOffset(if flat { point(end, 0.0) } else { point(0.0, end) });
            }
            self.draw_body();
        }
        self.draw_bars(roll);
    }

    pub fn glide_done(&mut self) {
        self.stage.glide = None;
        self.draw_body();
    }

    pub fn scroll_across(&mut self, to: f32) {
        self.stage.across = to.clamp(0.0, self.panes().most());
        self.draw_body();
    }

    fn build_rolls(&mut self, n: usize) {
        let (w, h) = self.body_size();
        let look = format!("{:?}{w}{h}{}{:?}{}", self.desk.view(), self.ink.d, self.tones.base, self.desk.place());
        let fresh = look != self.stage.built;
        if fresh {
            self.stage.built = look;
            let kept: Vec<f32> = self.stage.rolls.iter().map(|r| r.at).collect();
            self.stage.rolls.clear();
            self.stage.extra = None;
            self.stage.glide = None;
            for l in [&self.layers.body, &self.layers.cover] {
                if let Ok(kids) = l.Children() {
                    let _ = kids.RemoveAll();
                }
            }
            self.old_ats = kept;
        }
        while self.stage.rolls.len() > n {
            if let Some(r) = self.stage.rolls.pop() {
                if let Ok(kids) = self.layers.body.Children() {
                    let _ = kids.Remove(&r.clip);
                }
            }
        }
        while self.stage.rolls.len() < n {
            let i = self.stage.rolls.len();
            let made = || -> windows_core::Result<Roll> {
                let clip = self.ink.group(&self.layers.body, Area::new(0.0, 0.0, 1.0, 1.0), true)?;
                let inner = self.ink.layer(&clip)?;
                Ok(Roll { clip, inner, cells: HashMap::new(), at: self.old_ats.get(i).copied().unwrap_or(0.0) })
            };
            let Ok(r) = made() else { return };
            self.stage.rolls.push(r);
        }
        self.old_ats.clear();
    }

    pub fn draw_body(&mut self) {
        let view = self.desk.view();
        let n = if view == View::Columns { self.desk.panes().len() } else { 1 };
        self.build_rolls(n);
        self.stage.across = self.stage.across.min(self.panes().most()).max(0.0);
        let (w, h) = self.body_size();
        for i in 0..self.stage.rolls.len() {
            let most = self.most(i);
            let area = match view {
                View::Columns => Area::new(self.panes().left(i, self.stage.across), 0.0, columns::WIDTH, h),
                View::Gallery => Area::new(0.0, 0.0, self.strip().w, h),
                _ => Area::new(0.0, 0.0, w, h),
            };
            let Some(r) = self.stage.rolls.get_mut(i) else { return };
            if r.at > most {
                r.at = most;
            }
            let end = -(r.at * self.ink.d).round();
            let _ = self.ink.place(&r.clip, area);
            if self.stage.glide.is_none() {
                let _ = r.inner.SetOffset(if view == View::Gallery { point(end, 0.0) } else { point(0.0, end) });
            }
            self.draw_cells(i, h);
        }
        self.draw_extra();
    }

    fn seen(&self, roll: usize, h: f32) -> Seen {
        let at = self.stage.roll(roll);
        let (from, to) = match &self.stage.glide {
            Some(g) => (g.start.min(at), g.end.max(at)),
            None => (at, at),
        };
        let reach = h + to - from;
        let n = self.desk.panes().get(roll).map_or(0, |p| p.items.len());
        match self.desk.view() {
            View::Icons => Seen { range: self.icon_grid().seen(from, reach), n: self.desk.len() },
            View::List => {
                let l = list::Lines { n: self.desk.len() };
                let fill = ((h - list::FIRST) / list::ROW).ceil().max(0.0) as usize;
                Seen { range: list::Lines { n: l.n.max(fill) }.seen(from, reach), n: l.n }
            }
            View::Columns => Seen { range: columns::seen(from, reach, n), n },
            View::Gallery => {
                let s = self.strip();
                Seen { range: gallery::Strip { w: s.w + to - from, ..s }.seen(from), n: s.n }
            }
        }
    }

    pub fn cell_entry(&self, roll: usize, i: usize) -> Option<&Entry> {
        if self.desk.view() == View::Columns { self.desk.panes().get(roll)?.items.get(i) } else { self.desk.entry(i) }
    }

    fn cell_on(&self, roll: usize, i: usize) -> bool {
        match self.desk.view() {
            View::Columns if roll != self.desk.pane() => self.desk.panes().get(roll).is_some_and(|p| p.picked == Some(i)),
            _ => self.desk.pick().has(i),
        }
    }

    pub fn renaming(&self, i: usize) -> bool {
        self.focus == Focus::Name && self.naming.as_ref().is_some_and(|n| n.0 == i)
    }

    fn cell_look(&self, roll: usize, i: usize, n: usize) -> u64 {
        let mut k = DefaultHasher::new();
        let here = roll == self.desk.pane();
        (i < n, self.cell_on(roll, i), here, self.key, self.tones.dark, self.tones.pick).hash(&mut k);
        if let Some(e) = self.cell_entry(roll, i) {
            (&e.name, &e.path, e.dir, e.size, e.changed, self.dimmed(&e.path)).hash(&mut k);
        }
        match self.desk.view() {
            View::List => {
                (i > 0 && self.cell_on(0, i - 1), self.cell_on(0, i + 1)).hash(&mut k);
                if let Some(l) = self.desk.line(i) {
                    (l.depth, l.open).hash(&mut k);
                }
            }
            View::Icons => self.icon_grid().cols.hash(&mut k),
            _ => {}
        }
        if here && self.renaming(i) {
            format!("{:?}", self.naming).hash(&mut k);
        }
        (self.drop_on.as_ref() == self.cell_entry(roll, i).map(|e| &e.path)).hash(&mut k);
        k.finish()
    }

    fn draw_cells(&mut self, roll: usize, h: f32) {
        let seen = self.seen(roll, h);
        let looks: Vec<(usize, u64)> = seen.range.clone().map(|i| (i, self.cell_look(roll, i, seen.n))).collect();
        let Some(r) = self.stage.rolls.get_mut(roll) else { return };
        let inner = r.inner.clone();
        let Ok(kids) = inner.Children() else { return };
        let fed = self.fed;
        r.cells.retain(|i, c| {
            let keep = seen.range.contains(i) && looks.iter().any(|(k, l)| k == i && *l == c.look) && !(fed && c.hungry);
            if !keep {
                let _ = kids.Remove(&c.v);
            }
            keep
        });
        let missing: Vec<(usize, u64)> = looks.into_iter().filter(|(i, _)| !r.cells.contains_key(i)).collect();
        for (i, look) in missing {
            let Ok(v) = self.ink.layer(&inner) else { continue };
            self.hungry = false;
            match self.desk.view() {
                View::Icons => self.draw_icon(&v, i),
                View::List => self.draw_line(&v, i),
                View::Columns => self.draw_column_row(&v, roll, i),
                View::Gallery => self.draw_thumb(&v, i),
            }
            let hungry = self.hungry;
            if let Some(r) = self.stage.rolls.get_mut(roll) {
                r.cells.insert(i, Cell { v, look, hungry });
            }
        }
    }

    pub fn picture(&mut self, e: &Entry, side: f32) -> Option<Picture> {
        let px = (side * self.ink.d).round() as i32;
        let look = face(e);
        let got = self.pics.get(&self.ink.gfx, &e.path, px, look);
        if got.is_none() {
            self.hungry = true;
            if look == Look::Photo {
                return self.pics.get(&self.ink.gfx, &e.path, px, Look::File);
            }
        }
        got
    }

    pub fn put(&mut self, v: &ContainerVisual, e: &Entry, cx: f32, cy: f32, side: f32) {
        let Some((s, w, h)) = self.picture(e, side) else { return };
        let d = self.ink.d;
        let k = (side * d / w.max(h).max(1.0)).min(1.0);
        let (w, h) = (w * k, h * k);
        let alpha = if self.dimmed(&e.path) || e.hidden { 0.5 } else { 1.0 };
        self.ink.image(v, &s, (cx * d - w / 2.0, cy * d - h / 2.0), (w, h), alpha);
    }

    fn dimmed(&self, path: &str) -> bool {
        self.cut.iter().any(|p| p == path)
    }

    fn draw_label(&mut self, v: &ContainerVisual, name: &str, (cx, top): (f32, f32), wide: f32, on: bool, p: Pen) {
        let lines = self.ink.wrap(name, p.size, p.weight, wide - 2.0);
        let t = self.tones;
        if on {
            let most = lines.iter().map(|l| self.ink.width(l, p.size, p.weight)).fold(0.0, f32::max);
            let tall = icons::LABEL_H * lines.len() as f32;
            self.ink.rect(v, Area::new(cx - most / 2.0 - 4.0, top - icons::LABEL_H / 2.0, most + 8.0, tall), 4.0, t.pick, 1.0);
        }
        let rgb = if on { t.pick_ink } else { p.rgb };
        for (i, l) in lines.iter().enumerate() {
            self.ink.text_mid(v, l, cx, top + icons::LABEL_H * i as f32, Pen { rgb, ..p }, wide);
        }
    }

    fn draw_icon(&mut self, v: &ContainerVisual, i: usize) {
        let Some(e) = self.desk.entry(i).cloned() else { return };
        let g = self.icon_grid();
        let on = self.desk.pick().has(i);
        let t = self.tones;
        if on || self.drop_on.as_ref() == Some(&e.path) {
            self.ink.rect(v, g.frame(i), icons::BOX_RADIUS, t.frame, 1.0);
        }
        let a = g.icon(i);
        self.put(v, &e, a.cx(), a.cy(), icons::ICON);
        let (x, y) = g.label(i);
        if self.renaming(i) {
            self.name_box_around(v, (x, y), (icons::LABEL_W, icons::LABEL_H + 2.0), icons::TEXT);
            return;
        }
        self.draw_label(v, &e.name, (x, y), icons::LABEL_W, on, pen(icons::TEXT, 400, t.ink));
    }

    pub fn name_wide(&mut self, most: f32, size: f32) -> f32 {
        let text = self.naming.as_ref().map(|n| n.1.text().to_string()).unwrap_or_default();
        let whole = self.ink.marks(&text, pen(size, 400, [0; 3])).last().copied().unwrap_or(0.0);
        rename::hug(whole, most)
    }

    fn name_box_around(&mut self, v: &ContainerVisual, at: (f32, f32), room: (f32, f32), size: f32) {
        let wide = self.name_wide(room.0, size);
        self.name_box(v, Area::around(at.0, at.1, wide, room.1), size);
    }

    fn name_box(&mut self, v: &ContainerVisual, a: Area, size: f32) {
        let Some((_, f)) = self.naming.clone() else { return };
        let t = self.tones;
        self.ink.ring(v, a, 3.0, t.accent);
        self.ink.rect(v, a, 3.0, t.base, 1.0);
        self.ink.field(v, a.inset(rename::FIELD_PAD, 0.0), (&f, true), pen(size, 400, t.ink), ("", t.soft), t.pick);
    }

    fn block(&self, v: &ContainerVisual, a: Area, r: f32, rgb: [u8; 3], joined: (bool, bool)) {
        self.ink.rect(v, a, r, rgb, 1.0);
        if joined.0 {
            self.ink.rect(v, Area { h: r + 1.0, ..a }, 0.0, rgb, 1.0);
        }
        if joined.1 {
            self.ink.rect(v, Area { y: a.bottom() - r - 1.0, h: r + 1.0, ..a }, 0.0, rgb, 1.0);
        }
    }

    fn draw_line(&mut self, v: &ContainerVisual, i: usize) {
        let t = self.tones;
        let w = self.body_size().0;
        let y = list::FIRST + list::ROW * i as f32;
        let row = Area::new(list::INSET, y, w - 2.0 * list::INSET, list::ROW);
        let on = self.desk.pick().has(i);
        if on {
            let joined = (i > 0 && self.desk.pick().has(i - 1), self.desk.pick().has(i + 1));
            self.block(v, row, list::ROW_RADIUS, t.pick, joined);
        } else if i % 2 == 1 {
            self.ink.rect(v, row, list::ROW_RADIUS, t.stripe, 1.0);
        }
        let Some(l) = self.desk.line(i).cloned() else { return };
        let e = &l.entry;
        let dropping = self.drop_on.as_ref() == Some(&e.path);
        if dropping {
            self.block(v, row, list::ROW_RADIUS, t.pick, (false, false));
        }
        let lit = on || dropping;
        let (ink, soft) = if lit { (t.pick_ink, t.pick_ink) } else { (t.ink, t.soft) };
        let dx = list::INDENT * l.depth as f32;
        let cy = row.cy();
        if e.dir && !self.desk.searching() {
            self.ink.sym(v, if l.open { Sym::ChevronDown } else { Sym::ChevronRight }, list::TRIANGLE_X + dx, cy, 8.0, soft);
        }
        self.put(v, e, list::ICON_X + dx, cy, SMALL);
        let cells = self.widths.lay(w);
        let room = cells.name - dx;
        if self.renaming(i) {
            self.name_box(v, Area::new(list::NAME_X + dx - 4.0, y + 1.0, room.min(260.0), list::ROW - 2.0), list::TEXT);
        } else {
            let name = self.ink.middle(&e.name, list::TEXT, 400, room);
            self.ink.text(v, &name, list::NAME_X + dx, cy, pen(list::TEXT, 400, ink), room + 3.0);
        }
        let quiet = pen(list::TEXT, 400, soft);
        if let Some(x) = cells.date {
            self.ink.text(v, &dated(e.changed), x + list::CELL_PAD, cy, quiet, self.widths.date - 2.0 * list::CELL_PAD + 4.0);
        }
        if let Some(x) = cells.size {
            self.ink.text_end(v, &sized(e), x + self.widths.size - list::CELL_PAD, cy, quiet, self.widths.size - list::CELL_PAD);
        }
        if let Some(x) = cells.kind {
            let kind = self.ink.middle(tr(fileinfo::kind(&e.name, e.dir)), list::TEXT, 400, w - x - 2.0 * list::CELL_PAD);
            self.ink.text(v, &kind, x + list::CELL_PAD, cy, quiet, w - x);
        }
    }

    fn draw_column_row(&mut self, v: &ContainerVisual, roll: usize, i: usize) {
        let Some(e) = self.cell_entry(roll, i).cloned() else { return };
        let t = self.tones;
        let a = columns::row(i);
        let on = self.cell_on(roll, i);
        let here = roll == self.desk.pane();
        let dropping = self.drop_on.as_ref() == Some(&e.path);
        let lit = (on && here) || dropping;
        if lit {
            self.ink.rect(v, a, columns::ROW_RADIUS, t.pick, 1.0);
        } else if on {
            self.ink.rect(v, a, columns::ROW_RADIUS, t.parent, 1.0);
        }
        let (ink, soft) = if lit { (t.pick_ink, t.pick_ink) } else { (t.ink, t.soft) };
        self.put(v, &e, columns::ICON_X, a.cy(), SMALL);
        let room = columns::WIDTH - columns::NAME_X - columns::INSET - if e.dir { 22.0 } else { 8.0 };
        if here && self.renaming(i) {
            self.name_box(v, Area::new(columns::NAME_X - 4.0, a.y + 2.0, room + 4.0, a.h - 4.0), list::TEXT);
            return;
        }
        let name = self.ink.middle(&e.name, list::TEXT, 400, room);
        self.ink.text(v, &name, columns::NAME_X, a.cy(), pen(list::TEXT, 400, ink), room + 3.0);
        if e.dir {
            self.ink.sym(v, Sym::ChevronRight, columns::WIDTH - columns::ARROW_IN, a.cy(), 8.0, soft);
        }
    }

    fn draw_thumb(&mut self, v: &ContainerVisual, i: usize) {
        let Some(e) = self.desk.entry(i).cloned() else { return };
        let a = self.strip().thumb(i, 0.0);
        let on = self.desk.pick().has(i);
        if on {
            self.ink.rect(v, a, icons::BOX_RADIUS, self.tones.frame, 1.0);
        }
        self.put(v, &e, a.cx(), a.cy(), gallery::THUMB);
        if self.renaming(i) {
            self.name_box_around(v, (a.cx(), a.cy() + gallery::LABEL_DOWN), (gallery::LABEL_W, icons::LABEL_H), list::HEAD_TEXT);
            return;
        }
        let ink = self.tones.ink;
        self.draw_label(v, &e.name, (a.cx(), a.cy() + gallery::LABEL_DOWN), gallery::LABEL_W + 6.0, on, pen(list::HEAD_TEXT, 400, ink));
    }

    fn draw_extra(&mut self) {
        let empty = self.desk.is_empty() && self.desk.ready();
        let big = self.desk.chosen().first().map(|e| (e.path.clone(), e.changed));
        let view = self.desk.view();
        let look = match view {
            View::List => format!("{:?}{:?}{}{empty}{}", self.desk.order(), self.widths, self.key, self.trouble.is_some()),
            View::Columns => format!("{}{}{empty}{}{:?}", self.desk.panes().len(), self.stage.across, self.trouble.is_some(), big.as_ref().filter(|_| self.previews())),
            View::Gallery => format!("{big:?}{}{empty}{}{}", self.key, self.trouble.is_some(), self.desk.pick().len()),
            View::Icons => format!("{empty}{}", self.trouble.is_some()),
        };
        let hungry = self.fed && (view == View::Gallery || self.previews());
        if !hungry && self.stage.extra.as_ref().is_some_and(|(_, l)| *l == look) {
            return;
        }
        let parent = self.layers.cover.clone();
        if let Some((old, _)) = self.stage.extra.take() {
            if let Ok(kids) = parent.Children() {
                let _ = kids.Remove(&old);
            }
        }
        let Ok(v) = self.ink.layer(&parent) else { return };
        match view {
            View::List => self.draw_heads(&v),
            View::Columns => self.draw_dividers(&v),
            View::Gallery => self.draw_stage(&v),
            View::Icons => {}
        }
        let (w, h) = self.body_size();
        let note = match (&self.trouble, empty) {
            (Some(t), _) => Some(*t),
            (None, true) if self.desk.searching() => Some(tr("Tidak ada hasil")),
            _ => None,
        };
        if let Some(note) = note {
            let soft = self.tones.soft;
            self.ink.text_mid(&v, note, w / 2.0, (h + BAR) / 2.0, pen(15.0, 500, soft), w - 40.0);
        }
        self.stage.extra = Some((v, look));
    }

    fn draw_heads(&mut self, v: &ContainerVisual) {
        let w = self.body_size().0;
        let t = self.tones;
        self.ink.rect(v, Area::new(0.0, 0.0, w, HEAD_LINE), 0.0, t.base, 1.0);
        self.ink.hair(v, Area::new(0.0, HEAD_LINE, w, 1.0), t.line);
        let cells = self.widths.lay(w);
        let order = self.desk.order();
        let cy = list::HEAD_TOP + list::HEAD_H / 2.0 - 0.6;
        let all = [(Key::Name, Some(0.0), tr("Nama"), 47.0), (Key::Changed, cells.date, tr("Tanggal Diubah"), list::CELL_PAD), (Key::Size, cells.size, tr("Finder:Ukuran"), list::CELL_PAD), (Key::Kind, cells.kind, tr("Jenis"), list::CELL_PAD)];
        for (n, (key, at, name, pad)) in all.into_iter().enumerate() {
            let Some(x) = at else { continue };
            if n > 0 {
                self.ink.hair(v, Area::new(x, list::HEAD_TOP + 4.0, 1.0, list::HEAD_H - 8.0), t.divider);
            }
            let end = all.iter().skip(n + 1).find_map(|c| c.1).unwrap_or(w);
            let on = order.key == key;
            let rgb = if on && self.key { t.ink } else { t.soft };
            self.ink.text(v, name, x + pad, cy, pen(list::HEAD_TEXT, if on { 700 } else { 400 }, rgb), (end - x - pad - 20.0).max(20.0));
            if on {
                self.ink.sym(v, if order.down { Sym::ChevronDown } else { Sym::ChevronUp }, end - 12.0, cy, 7.0, rgb);
            }
        }
    }

    fn draw_dividers(&mut self, v: &ContainerVisual) {
        let h = self.body_size().1;
        let t = self.tones;
        for i in 0..self.desk.panes().len() {
            let x = self.panes().left(i + 1, self.stage.across) - 1.0;
            self.ink.hair(v, Area::new(x, BAR, 1.0, h - BAR), t.divider);
        }
        if self.previews() {
            if let Some(e) = self.desk.chosen().first().map(|e| (*e).clone()) {
                self.draw_preview(v, &e);
            }
        }
    }

    fn draw_preview(&mut self, v: &ContainerVisual, e: &Entry) {
        let (w, h) = self.body_size();
        let x = self.panes().left(self.desk.panes().len(), self.stage.across);
        let wide = (w - x).max(columns::WIDTH);
        let side = (wide - 48.0).min((h - BAR) * 0.45).clamp(32.0, 260.0);
        let top = BAR + 18.0;
        self.put(v, e, x + wide / 2.0, top + side / 2.0, side);
        self.draw_facts(v, e, x + 16.0, x + wide - 16.0, top + side + 26.0);
    }

    fn draw_stage(&mut self, v: &ContainerVisual) {
        let Some(e) = self.desk.chosen().first().map(|e| (*e).clone()) else { return };
        let a = self.strip().stage();
        let side = a.w.min(a.h).max(16.0);
        let d = self.ink.d;
        self.hungry = false;
        if let Some((s, w, h)) = self.picture(&e, side) {
            let k = (a.w * d / w).min(a.h * d / h).min(1.0);
            self.ink.image(v, &s, (a.cx() * d - w * k / 2.0, a.cy() * d - h * k / 2.0), (w * k, h * k), 1.0);
        }
        let wide = self.info_wide();
        if wide > 0.0 {
            self.draw_info(v, &e, self.body_size().0 - wide, wide);
        }
    }

    fn draw_info(&mut self, v: &ContainerVisual, e: &Entry, x: f32, wide: f32) {
        let t = self.tones;
        let h = self.body_size().1;
        self.ink.rect(v, Area::new(x, BAR, wide, h - BAR), 0.0, t.side, 1.0);
        self.ink.hair(v, Area::new(x, BAR, 1.0, h - BAR), t.divider);
        self.put(v, e, x + 33.0, BAR + 36.0, 42.0);
        self.draw_facts(v, e, x + 12.0, x + wide - 12.0, BAR + 76.0);
    }

    fn draw_facts(&mut self, v: &ContainerVisual, e: &Entry, left: f32, right: f32, top: f32) {
        let t = self.tones;
        let room = right - left;
        let name = self.ink.middle(&e.name, 15.0, 600, room);
        self.ink.text(v, &name, left, top, pen(15.0, 600, t.ink), room + 3.0);
        let kind = tr(fileinfo::kind(&e.name, e.dir));
        let sub = if e.dir { kind.to_string() } else { format!("{kind} - {}", sized(e)) };
        self.ink.text(v, &sub, left, top + 19.0, pen(13.0, 400, t.soft), room);
        self.ink.text(v, tr("Informasi"), left, top + 46.0, pen(13.0, 700, t.ink), room);
        let facts = [(tr("Diubah"), dated(e.changed)), (tr("Lokasi"), trail::parent(&e.path).map(|p| super::bar::name_of(&p)).unwrap_or_default())];
        let mut y = top + 69.0;
        for (k, value) in facts {
            self.ink.text(v, k, left, y, pen(11.0, 500, t.soft), room);
            let value = self.ink.middle(&value, 11.0, 500, room - 70.0);
            self.ink.text_end(v, &value, right, y, pen(11.0, 500, t.ink), room);
            self.ink.hair(v, Area::new(left, y + 11.5, room, 1.0), t.divider);
            y += 23.0;
        }
    }

    pub fn draw_bars(&mut self, roll: usize) {
        let view = self.desk.view();
        if view == View::Gallery {
            return;
        }
        let most = self.most(roll);
        let h = self.body_size().1;
        let Some(r) = self.stage.rolls.get(roll) else { return };
        if most < 1.0 {
            return;
        }
        let top = if view == View::List { HEAD_LINE + 2.0 } else { BAR };
        let track = h - top - 4.0;
        let tall = (track * h / (h + most)).max(28.0);
        let y = top + (track - tall) * (r.at / most);
        let right = if view == View::Columns { self.panes().left(roll + 1, self.stage.across) } else { self.body_size().0 };
        self.bar_at = Some((roll, Area::new(right - 11.0, y, 7.0, tall), Area::new(right - 14.0, top, 14.0, track)));
        let a = Area::new(self.frame.body.x + right - 10.0, self.frame.body.y + y, 7.0, tall);
        let (x, y) = (self.ink.px(a.x), self.ink.px(a.y));
        let v = &self.layers.thumb;
        let _ = v.SetOffset(point(x, y));
        let size = extent(self.ink.px(7.0), self.ink.px(tall));
        let _ = v.SetSize(size);
        let _ = self.layers.thumb_shape.SetSize(size);
        self.show_thumb();
    }
}
