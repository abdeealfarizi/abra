use super::order::{sort, Key, Order};
use super::{Area, Entry};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

pub const ROW: f32 = 20.0;
pub const ROW_RADIUS: f32 = 5.0;
pub const INSET: f32 = 10.0;
pub const HEAD_TOP: f32 = 52.0;
pub const HEAD_H: f32 = 26.0;
pub const FIRST: f32 = 84.2;
pub const TRIANGLE_X: f32 = 18.0;
pub const ICON_X: f32 = 34.6;
pub const NAME_X: f32 = 47.0;
pub const INDENT: f32 = 15.0;
pub const CELL_PAD: f32 = 7.0;
pub const TEXT: f32 = 13.0;
pub const HEAD_TEXT: f32 = 11.0;
const FOOT: f32 = 8.0;
const NAME_LEAST: f32 = 150.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub entry: Entry,
    pub depth: u8,
    pub open: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Lines {
    pub n: usize,
}

impl Lines {
    pub fn row(&self, i: usize) -> Area {
        Area::new(0.0, FIRST + ROW * i as f32, 0.0, ROW)
    }

    pub fn height(&self) -> f32 {
        FIRST + ROW * self.n as f32 + FOOT
    }

    pub fn seen(&self, scroll: f32, h: f32) -> Range<usize> {
        let at = |y: f32| ((y - FIRST) / ROW).floor().max(0.0) as usize;
        at(scroll).min(self.n)..(at(scroll + h) + 1).min(self.n)
    }

    pub fn hit(&self, y: f32) -> Option<usize> {
        let at = ((y - FIRST) / ROW).floor();
        (at >= 0.0 && (at as usize) < self.n).then_some(at as usize)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Widths {
    pub date: f32,
    pub size: f32,
    pub kind: f32,
}

impl Default for Widths {
    fn default() -> Widths {
        Widths { date: 180.0, size: 97.0, kind: 129.0 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cells {
    pub name: f32,
    pub date: Option<f32>,
    pub size: Option<f32>,
    pub kind: Option<f32>,
}

impl Widths {
    pub fn lay(&self, w: f32) -> Cells {
        let name = |from: f32| from - NAME_X - CELL_PAD;
        let full = w - self.date - self.size - self.kind;
        if name(full) >= NAME_LEAST {
            return Cells { name: name(full), date: Some(full), size: Some(full + self.date), kind: Some(full + self.date + self.size) };
        }
        let two = w - self.date - self.size;
        if name(two) >= NAME_LEAST {
            return Cells { name: name(two), date: Some(two), size: Some(two + self.date), kind: None };
        }
        let one = w - self.date;
        if name(one) >= NAME_LEAST {
            return Cells { name: name(one), date: Some(one), size: None, kind: None };
        }
        Cells { name: name(w).max(NAME_LEAST), ..Cells::default() }
    }
}

pub fn header_at(c: &Cells, x: f32) -> Key {
    let past = |at: Option<f32>| at.is_some_and(|a| x >= a);
    if past(c.kind) {
        Key::Kind
    } else if past(c.size) {
        Key::Size
    } else if past(c.date) {
        Key::Changed
    } else {
        Key::Name
    }
}

pub fn flatten(root: &str, kids: &HashMap<String, Vec<Entry>>, open: &HashSet<String>, order: Order) -> Vec<Line> {
    let mut out = Vec::new();
    let mut seen = HashSet::from([root.to_string()]);
    pour(root, 0, kids, open, order, &mut seen, &mut out);
    out
}

fn pour(at: &str, depth: u8, kids: &HashMap<String, Vec<Entry>>, open: &HashSet<String>, order: Order, seen: &mut HashSet<String>, out: &mut Vec<Line>) {
    let Some(list) = kids.get(at) else { return };
    let mut list = list.clone();
    sort(&mut list, order);
    for entry in list {
        let opened = entry.dir && depth < u8::MAX && open.contains(&entry.path) && seen.insert(entry.path.clone());
        let path = entry.path.clone();
        out.push(Line { entry, depth, open: opened });
        if opened {
            pour(&path, depth + 1, kids, open, order, seen, out);
        }
    }
}
