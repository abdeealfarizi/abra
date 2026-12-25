use super::icons::Icons;
use super::list::{flatten, Line};
use super::order::{find, sort, Key, Order};
use super::pick::Pick;
use super::trail::{parent, Trail};
use super::{Entry, View};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Only,
    Toggle,
    Extend,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pane {
    pub place: String,
    pub items: Vec<Entry>,
    pub picked: Option<usize>,
    pub ready: bool,
}

#[derive(Clone, Debug)]
pub struct Desk {
    trail: Trail,
    view: View,
    order: Order,
    pick: Pick,
    open: HashSet<String>,
    kids: HashMap<String, Vec<Entry>>,
    found: Option<Vec<Entry>>,
    shown: Vec<Line>,
    panes: Vec<Pane>,
    pane: usize,
    way: Vec<String>,
    wish: Vec<String>,
}

fn seat(all: &[Entry], path: &str) -> Option<usize> {
    all.iter().position(|e| e.path == path)
}

impl Desk {
    pub fn new(place: &str, view: View) -> Desk {
        let mut d = Desk {
            trail: Trail::new(place),
            view,
            order: Order::default(),
            pick: Pick::default(),
            open: HashSet::new(),
            kids: HashMap::new(),
            found: None,
            shown: Vec::new(),
            panes: Vec::new(),
            pane: 0,
            way: Vec::new(),
            wish: Vec::new(),
        };
        d.rebuild();
        d
    }

    pub fn place(&self) -> &str {
        self.trail.here()
    }

    pub fn view(&self) -> View {
        self.view
    }

    pub fn order(&self) -> Order {
        self.order
    }

    pub fn pick(&self) -> &Pick {
        &self.pick
    }

    pub fn panes(&self) -> &[Pane] {
        &self.panes
    }

    pub fn pane(&self) -> usize {
        self.pane
    }

    pub fn can_back(&self) -> bool {
        self.trail.can_back()
    }

    pub fn can_forward(&self) -> bool {
        self.trail.can_forward()
    }

    pub fn searching(&self) -> bool {
        self.found.is_some()
    }

    pub fn ready(&self) -> bool {
        self.found.is_some() || self.kids.contains_key(self.place())
    }

    fn in_columns(&self) -> bool {
        self.view == View::Columns
    }

    pub fn len(&self) -> usize {
        if self.in_columns() { self.panes.get(self.pane).map_or(0, |p| p.items.len()) } else { self.shown.len() }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn entry(&self, i: usize) -> Option<&Entry> {
        if self.in_columns() { self.panes.get(self.pane)?.items.get(i) } else { self.shown.get(i).map(|l| &l.entry) }
    }

    pub fn line(&self, i: usize) -> Option<&Line> {
        self.shown.get(i)
    }

    pub fn chosen(&self) -> Vec<&Entry> {
        self.pick.items().into_iter().filter_map(|i| self.entry(i)).collect()
    }

    pub fn target(&self) -> String {
        if !self.in_columns() {
            return self.place().to_string();
        }
        match self.chosen().as_slice() {
            [one] if one.dir => one.path.clone(),
            _ => self.panes.get(self.pane).map_or_else(|| self.place().to_string(), |p| p.place.clone()),
        }
    }

    fn reset(&mut self) {
        self.pick.clear();
        self.open.clear();
        self.kids.clear();
        self.way.clear();
        self.wish.clear();
        self.found = None;
        self.pane = 0;
        self.rebuild();
    }

    pub fn go(&mut self, place: &str) {
        self.trail.go(place);
        self.reset();
    }

    fn walk(&mut self, step: fn(&mut Trail) -> bool) -> bool {
        let old = self.place().to_string();
        if !step(&mut self.trail) {
            return false;
        }
        self.reset();
        if parent(&old).as_deref() == Some(self.place()) {
            self.wish = vec![old];
        }
        true
    }

    pub fn back(&mut self) -> bool {
        self.walk(Trail::back)
    }

    pub fn forward(&mut self) -> bool {
        self.walk(Trail::forward)
    }

    pub fn up(&mut self) -> bool {
        let old = self.place().to_string();
        let Some(above) = parent(&old) else { return false };
        self.go(&above);
        self.wish = vec![old];
        true
    }

    pub fn wanted(&self) -> Vec<String> {
        self.watched().into_iter().filter(|p| !self.kids.contains_key(p)).collect()
    }

    pub fn watched(&self) -> Vec<String> {
        let mut out = vec![self.place().to_string()];
        if self.found.is_some() {
            return out;
        }
        match self.view {
            View::List => out.extend(self.shown.iter().filter(|l| l.open).map(|l| l.entry.path.clone())),
            View::Columns => out.extend(self.panes.iter().skip(1).map(|p| p.place.clone())),
            _ => {}
        }
        out
    }

    pub fn arrive(&mut self, place: &str, mut entries: Vec<Entry>) {
        if !self.watched().iter().any(|p| p == place) {
            return;
        }
        sort(&mut entries, self.order);
        self.kids.insert(place.to_string(), entries);
        self.rebuild();
    }

    pub fn lose(&mut self, place: &str) {
        self.open.remove(place);
        self.arrive(place, Vec::new());
    }

    pub fn found(&mut self, hits: Option<Vec<Entry>>) {
        if hits.is_none() && self.found.is_none() {
            return;
        }
        self.pick.clear();
        self.way.clear();
        self.pane = 0;
        self.found = hits.map(|mut all| {
            sort(&mut all, self.order);
            all
        });
        self.rebuild();
    }

    pub fn wish(&mut self, paths: Vec<String>) {
        self.wish = paths;
        self.grant();
    }

    pub fn sort_by(&mut self, key: Key) {
        self.order = self.order.chosen(key);
        self.resort();
    }

    pub fn set_order(&mut self, order: Order) {
        self.order = order;
        self.resort();
    }

    fn resort(&mut self) {
        let order = self.order;
        self.kids.values_mut().chain(self.found.as_mut()).for_each(|all| sort(all, order));
        self.rebuild();
    }

    pub fn show(&mut self, view: View) {
        if view == self.view {
            return;
        }
        let kept: Vec<String> = self.chosen().into_iter().map(|e| e.path.clone()).collect();
        if let Some(p) = self.panes.get(self.pane).filter(|_| self.in_columns() && self.pane > 0) {
            self.trail.go(&p.place.clone());
        }
        self.view = view;
        self.pick.clear();
        self.way.clear();
        self.pane = 0;
        self.rebuild();
        self.wish(kept);
        self.wish.clear();
    }

    fn rebuild(&mut self) {
        let kept: Vec<(usize, String)> = self.pick.items().into_iter().filter_map(|i| Some((i, self.entry(i)?.path.clone()))).collect();
        if self.in_columns() {
            self.shown.clear();
            self.panes.clear();
            self.chain();
        } else {
            self.panes.clear();
            self.shown = match &self.found {
                Some(all) => all.iter().map(|e| Line { entry: e.clone(), depth: 0, open: false }).collect(),
                None if self.view == View::List => flatten(self.place(), &self.kids, &self.open, self.order),
                None => self.kids.get(self.place()).into_iter().flatten().map(|e| Line { entry: e.clone(), depth: 0, open: false }).collect(),
            };
        }
        if !kept.is_empty() {
            let seats: HashMap<&str, usize> = (0..self.len()).filter_map(|i| Some((self.entry(i)?.path.as_str(), i))).collect();
            let moves: HashMap<usize, usize> = kept.iter().filter_map(|(i, path)| Some((*i, *seats.get(path.as_str())?))).collect();
            self.pick.remap(|i| moves.get(&i).copied());
        }
        self.grant();
    }

    fn chain(&mut self) {
        loop {
            let at = self.panes.len();
            let place = match self.panes.last() {
                None => self.place().to_string(),
                Some(p) => match p.picked.and_then(|i| p.items.get(i)).filter(|e| e.dir && self.found.is_none()) {
                    Some(e) => e.path.clone(),
                    None => break,
                },
            };
            let items = match &self.found {
                Some(all) => Some(all.clone()),
                None => self.kids.get(&place).cloned(),
            };
            let ready = items.is_some();
            let items = items.unwrap_or_default();
            let picked = self.way.get(at).and_then(|path| seat(&items, path));
            if picked.is_none() {
                self.way.truncate(at);
            }
            self.panes.push(Pane { place, items, picked, ready });
        }
        if self.pane >= self.panes.len() {
            self.pane = self.panes.len().saturating_sub(1);
            self.pick.clear();
        }
    }

    fn grant(&mut self) {
        let Some(first) = self.wish.first() else { return };
        if self.in_columns() {
            let Some(p) = self.panes.iter().position(|p| seat(&p.items, first).is_some()) else { return };
            self.pane = p;
        }
        let wanted: HashSet<&str> = self.wish.iter().map(String::as_str).collect();
        let hits: Vec<usize> = (0..self.len()).filter(|i| self.entry(*i).is_some_and(|e| wanted.contains(e.path.as_str()))).collect();
        if hits.is_empty() {
            return;
        }
        self.wish.clear();
        self.pick.band(&Pick::default(), &hits, false);
        self.settle();
    }

    fn settle(&mut self) {
        if !self.in_columns() {
            return;
        }
        let one = self.pick.lead().filter(|_| self.pick.len() == 1);
        self.way.truncate(self.pane);
        self.way.extend(one.and_then(|i| self.entry(i)).map(|e| e.path.clone()));
        self.panes.truncate(self.pane + 1);
        if let Some(p) = self.panes.get_mut(self.pane) {
            p.picked = one;
        }
        self.chain();
    }

    pub fn select(&mut self, i: usize, how: How) {
        if i >= self.len() {
            return;
        }
        match how {
            How::Only => self.pick.click(i),
            How::Toggle => self.pick.toggle(i),
            How::Extend => self.pick.extend(i),
        }
        self.settle();
    }

    pub fn select_in(&mut self, pane: usize, i: usize, how: How) {
        let panes = if self.in_columns() { self.panes.len() } else { 1 };
        if pane >= panes {
            return;
        }
        if pane != self.pane {
            self.pane = pane;
            self.pick.clear();
        }
        self.select(i, how);
    }

    pub fn focus(&mut self, pane: usize) {
        if pane < self.panes.len() && pane != self.pane {
            self.pane = pane;
            self.pick.clear();
            self.settle();
        }
    }

    pub fn select_none(&mut self) {
        self.pick.clear();
        self.settle();
    }

    pub fn select_all(&mut self) {
        self.pick.all(self.len());
        self.settle();
    }

    pub fn band(&mut self, before: &Pick, caught: &[usize], flip: bool) {
        self.pick.band(before, caught, flip);
        self.settle();
    }

    pub fn typed(&mut self, text: &str) {
        let all: Vec<&Entry> = (0..self.len()).filter_map(|i| self.entry(i)).collect();
        if let Some(i) = find(&all, text) {
            self.select(i, How::Only);
        }
    }

    pub fn toggle(&mut self, i: usize) {
        let Some(e) = self.line(i).map(|l| &l.entry).filter(|e| e.dir && self.found.is_none()) else { return };
        let path = e.path.clone();
        if !self.open.remove(&path) {
            self.open.insert(path);
        }
        self.rebuild();
    }

    pub fn step(&mut self, dx: i32, dy: i32, extend: bool, cols: usize) {
        let n = self.len();
        let how = if extend { How::Extend } else { How::Only };
        let Some(from) = self.pick.lead().filter(|i| *i < n) else {
            let sideways = dy == 0 && matches!(self.view, View::List | View::Columns);
            if n > 0 && !sideways {
                self.select(if dx + dy > 0 { 0 } else { n - 1 }, How::Only);
            }
            return;
        };
        match self.view {
            View::List if dx != 0 => self.fold(from, dx > 0),
            View::Columns if dx != 0 => self.cross(dx > 0),
            View::Icons => self.select(Icons { n, cols: cols.max(1) }.step(from, dx, dy), how),
            _ => self.select((from as i64 + (dx + dy) as i64).clamp(0, n as i64 - 1) as usize, how),
        }
    }

    fn fold(&mut self, i: usize, opening: bool) {
        let Some(l) = self.line(i) else { return };
        let depth = l.depth;
        if l.entry.dir && l.open != opening {
            self.toggle(i);
        } else if !opening && depth > 0 {
            if let Some(up) = (0..i).rev().find(|k| self.line(*k).is_some_and(|l| l.depth < depth)) {
                self.select(up, How::Only);
            }
        }
    }

    fn cross(&mut self, ahead: bool) {
        if ahead {
            if self.panes.get(self.pane + 1).is_some_and(|p| !p.items.is_empty()) {
                self.select_in(self.pane + 1, 0, How::Only);
            }
        } else if self.pane > 0 {
            let before = self.pane - 1;
            if let Some(i) = self.panes.get(before).and_then(|p| p.picked) {
                self.select_in(before, i, How::Only);
            }
        }
    }
}
