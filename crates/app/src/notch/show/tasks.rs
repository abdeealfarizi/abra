use super::{flat, spot, Gone, Patch, Show};
use crate::motion::{self, Move, LIVELY, SOFT};
use crate::notch::draw::{white, Painter, WHITE};
use crate::notch::field;
use crate::notch::views::{hide, ink, line, rgb, Action, Data, Frame, Region, TodoRow, FILL, ORANGE, PINK, SECOND};
use crate::prefs::tr;
use nacre_core::notch::scene::{MAX_TASKS, TASK_ROW};
use nacre_core::symbols::Sym;
use windows::UI::Composition::{ContainerVisual, SpriteVisual};
use windows_numerics::Vector3;

const EDGE: f32 = 18.0;
const HEAD_Y: f32 = 32.0;
const TOP: f32 = 56.0;
const PAD: f32 = 8.0;
const ROUND: f32 = 13.0;
const RING: f32 = 23.0;
const RING_LINE: f32 = 2.0;
const GAP: f32 = 12.0;
const TEXT: f32 = 15.0;
const CHIP: (f32, f32) = (24.0, 10.0);
const CHIP_TEXT: f32 = 12.0;
const FIELD_H: f32 = 42.0;
const PALE: [u8; 3] = [255, 179, 194];
const PALE_LATE: [u8; 3] = [255, 214, 153];
const DONE: f32 = 1.12;
const MOVE_MS: u32 = 350;
const STRIKE_MS: u32 = 300;
const SLIDE: f32 = 24.0;
const MORE: u32 = u32::MAX;
const EMPTY: u32 = u32::MAX - 1;

struct Row {
    id: u32,
    key: String,
    c: ContainerVisual,
    y: f32,
    glow: Option<SpriteVisual>,
    done: bool,
}

pub struct Tasks {
    head: Patch,
    list: Patch,
    field: Patch,
    pen: Patch,
    pen_y: Option<f32>,
    rows: Vec<Row>,
    gone: Gone,
}

enum Item<'a> {
    Task(&'a TodoRow),
    Note(u32, String),
}

impl Item<'_> {
    fn id(&self) -> u32 {
        match self {
            Item::Task(t) => t.id,
            Item::Note(id, _) => *id,
        }
    }

    fn key(&self) -> String {
        match self {
            Item::Task(t) => format!("{}\u{1}{}\u{1}{}{}", t.text, t.due, t.done, t.late),
            Item::Note(_, s) => s.clone(),
        }
    }
}

impl Tasks {
    pub fn new(p: &mut Painter, root: &ContainerVisual) -> windows_core::Result<Tasks> {
        let (head, list, field) = (Patch::new(&p.comp, root)?, Patch::new(&p.comp, root)?, Patch::new(&p.comp, root)?);
        let pen = Patch::new(&p.comp, &field.c)?;
        Ok(Tasks { head, list, field, pen, pen_y: None, rows: Vec::new(), gone: Gone::default() })
    }

    fn arrange(&mut self, p: &mut Painter, d: &Data, f: Frame) -> usize {
        self.gone.sweep(&self.list.c);
        let first = self.pen_y.is_none();
        let (all, max) = (d.tasks.total, MAX_TASKS as usize);
        let seen = if all > max { max - 1 } else { d.tasks.rows.len() };
        let mut items: Vec<Item> = d.tasks.rows.iter().take(seen).map(Item::Task).collect();
        if all > seen {
            items.push(Item::Note(MORE, format!("+{} {}", all - seen, tr("lagi"))));
        }
        if items.is_empty() {
            items.push(Item::Note(EMPTY, tr("Beres semua. Nikmati harimu.").to_string()));
        }
        let left = (f.x0 + p.px(EDGE)).round();
        let (w, h) = ((f.w - p.px(2.0 * EDGE)).round(), p.px(TASK_ROW).round());
        let (stay, leave): (Vec<Row>, Vec<Row>) = self.rows.drain(..).partition(|r| items.iter().any(|i| i.id() == r.id));
        for r in leave {
            let by = Move::new(MOVE_MS, 0, SOFT);
            let _ = motion::scalar_by(&p.comp, &r.c, "Offset.X", None, left + p.px(SLIDE), by);
            let _ = motion::scalar_by(&p.comp, &r.c, "Opacity", None, 0.0, by);
            self.gone.push(r.c);
        }
        self.rows = stay;
        self.list.regions.clear();
        for (i, item) in items.iter().enumerate() {
            let y = (p.px(TOP) + i as f32 * p.px(TASK_ROW)).round();
            let key = item.key();
            let at = self.rows.iter().position(|r| r.id == item.id()).or_else(|| {
                let c = p.comp.CreateContainerVisual().ok()?;
                self.list.c.Children().and_then(|k| k.InsertAtTop(&c)).ok()?;
                let _ = c.SetOffset(spot(left, y));
                if !first {
                    let _ = motion::scalar_by(&p.comp, &c, "Opacity", Some(0.0), 1.0, Move::new(MOVE_MS, 60, SOFT));
                }
                self.rows.push(Row { id: item.id(), key: String::new(), c, y, glow: None, done: false });
                Some(self.rows.len() - 1)
            });
            let Some(r) = at.and_then(|k| self.rows.get_mut(k)) else { continue };
            if r.y != y {
                r.y = y;
                let _ = motion::scalar_by(&p.comp, &r.c, "Offset.Y", None, y, Move::new(MOVE_MS, 0, SOFT));
            }
            if r.key != key {
                r.key = key;
                let _ = r.c.Children().and_then(|k| k.RemoveAll());
                match item {
                    Item::Task(t) => {
                        let fresh = t.done && !r.done && !first;
                        r.done = t.done;
                        r.glow = paint(p, &r.c, t, (w, h), fresh);
                    }
                    Item::Note(id, s) => {
                        let x = if *id == MORE { PAD + RING + GAP } else { 4.0 };
                        line(p, &r.c, s, p.px(x), h / 2.0, w, ink(TEXT, 500, SECOND));
                    }
                }
            }
            if let Item::Task(t) = item {
                self.list.regions.push(Region { x: left, y, w, h, action: Action::TodoToggle(t.id), vis: None, fill: r.glow.clone() });
            }
        }
        items.len()
    }

    fn write(&mut self, p: &mut Painter, d: &Data, f: Frame, rows: usize) {
        let v = &d.field;
        let y = (p.px(TOP + PAD) + rows as f32 * p.px(TASK_ROW)).round();
        let key = format!("{}\u{1}{}{:?}{}{}{:?}", v.text, v.caret, v.marked, v.live, v.lit, v.hint);
        let w = f.w / p.dpi - 2.0 * EDGE;
        self.pen.draw(p, key, |p, c, regions| field::draw(p, c, f, (EDGE, 0.0, w, FIELD_H), v, regions));
        match self.pen_y.replace(y) {
            Some(old) if old != y => drop(motion::scalar_by(&p.comp, &self.pen.c, "Offset.Y", None, y, Move::new(MOVE_MS, 0, SOFT))),
            Some(_) => {}
            None => drop(self.pen.c.SetOffset(spot(0.0, y))),
        }
        self.field.regions = self.pen.regions.iter().map(|r| Region { y: r.y + y, ..r.clone() }).collect();
    }
}

fn paint(p: &mut Painter, c: &ContainerVisual, t: &TodoRow, (w, h): (f32, f32), fresh: bool) -> Option<SpriteVisual> {
    let cy = h / 2.0;
    let glow = p.rect(c, 0.0, 0.0, w, h, p.px(ROUND), white(FILL));
    hide(&glow);
    let (d, x) = (p.px(RING).round(), p.px(PAD).round());
    let mid = x + d / 2.0;
    if t.done {
        if let Ok(v) = p.comp.CreateContainerVisual() {
            let _ = c.Children().and_then(|k| k.InsertAtTop(&v));
            let _ = v.SetCenterPoint(spot(mid, cy));
            p.rect(&v, x, (cy - d / 2.0).round(), d, d, d / 2.0, rgb(PINK, 255));
            p.sym(&v, Sym::Check, mid, cy, 14.0, WHITE, 1.0);
            if fresh {
                let _ = motion::vec3_by(&p.comp, &v, "Scale", Some(flat(0.7)), flat(DONE), Move::new(MOVE_MS, 0, LIVELY));
            } else {
                let _ = v.SetScale(flat(DONE));
            }
        }
    } else {
        p.ring(c, mid, cy, (RING - RING_LINE) / 2.0, RING_LINE, 1.0, WHITE, 107);
    }
    let mut end = w - p.px(PAD);
    if !t.due.is_empty() {
        let (ch, cw) = (p.px(CHIP.0).round(), (p.measure(&t.due, CHIP_TEXT, 650) + p.px(2.0 * CHIP.1)).round());
        let (fill, text) = if t.late { (ORANGE, PALE_LATE) } else { (PINK, PALE) };
        p.rect(c, end - cw, (cy - ch / 2.0).round(), cw, ch, ch / 2.0, rgb(fill, 61));
        line(p, c, &t.due, end - cw / 2.0, cy, cw, ink(CHIP_TEXT, 650, 1.0).tint(text).center());
        end -= cw + p.px(GAP);
    }
    let tx = p.px(PAD + RING + GAP);
    let used = line(p, c, &t.text, tx, cy, end - tx, ink(TEXT, 500, if t.done { 0.5 } else { 1.0 }));
    if t.done {
        let strike = p.rect(c, tx, (cy + p.px(0.5)).round(), used, p.px(1.5).round().max(1.0), 0.0, white(150));
        if let Some(v) = strike.filter(|_| fresh) {
            let _ = motion::vec3_by(&p.comp, &v, "Scale", Some(Vector3 { X: 0.0, Y: 1.0, Z: 1.0 }), flat(1.0), Move::new(STRIKE_MS, 100, SOFT));
        }
    }
    glow
}

impl Show for Tasks {
    fn sync(&mut self, p: &mut Painter, d: &Data, f: Frame) {
        let done = d.tasks.done;
        self.head.draw(p, format!("{done}"), |p, c, _| {
            line(p, c, tr("Hari ini"), f.x0 + p.px(EDGE + 4.0), p.px(HEAD_Y), f.w, ink(22.0, 700, 1.0));
            if done > 0 {
                line(p, c, &format!("{done} {}", tr("selesai")), f.x0 + f.w - p.px(EDGE + 6.0), p.px(HEAD_Y + 2.0), f.w, ink(13.0, 500, 0.66).right());
            }
        });
        let rows = self.arrange(p, d, f);
        self.write(p, d, f, rows);
    }

    fn parts(&self) -> Vec<&Patch> {
        vec![&self.head, &self.list, &self.field]
    }
}
