use super::window::{After, Focus, Win, T_NAME, T_ROLL, T_SEARCH, T_TYPED};
use super::ink::pen;
use nacre_core::finder::desk::How;
use nacre_core::finder::frame::{Spot, Tool, SIDE_INSET, SIDE_LEAST, SIDE_MOST};
use nacre_core::finder::list::{self, header_at};
use nacre_core::finder::order::Key;
use nacre_core::finder::pick::Pick;
use nacre_core::finder::{columns, gallery, icons, rename, Area, View, APPS, COMPUTER, NETWORK, RECENTS};
use nacre_platform::files::{self, Known};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWHEELSCROLLLINES, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};

const FAR: f32 = 4.0;
const LINE_STEP: f32 = 20.0;
const EDGE_ROLL: f32 = 12.0;
const TYPED_MS: u32 = 1000;
const SEARCH_MS: u32 = 260;
const HEAD_GRIP: f32 = 4.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hover {
    pub spot: Option<Spot>,
    pub at: (f32, f32),
    tracking: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Hold {
    None,
    Light(usize),
    Tool(Tool),
    Item { roll: usize, i: usize, from: (f32, f32), alone: bool, renames: bool },
    Band { from: (f32, f32), before: Pick, flip: bool },
    Split(f32),
    Head(Key),
    Wide { col: usize, from: f32, was: list::Widths },
    Thumb { roll: usize, grip: f32 },
    Side(usize),
    Eject(usize),
    Scope(usize),
    Text(bool),
}

pub fn down(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(vk.0 as i32) < 0 }
}

fn wheel_lines() -> f32 {
    let mut n = 3u32;
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, Some(&mut n as *mut u32 as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    n.clamp(1, 12) as f32
}

impl Win {
    fn track(&mut self) {
        if self.hover.tracking {
            return;
        }
        let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
        self.hover.tracking = unsafe { TrackMouseEvent(&mut t) }.is_ok();
    }

    fn spot(&self, x: f32, y: f32) -> Spot {
        match self.frame.spot(x, y) {
            Spot::Drag if self.lights_area().holds(x, y) => Spot::Light(9),
            s => s,
        }
    }

    fn lights_area(&self) -> Area {
        Area::new(17.0, 17.0, 64.0, 19.0)
    }

    pub fn wants_wide_cursor(&self) -> bool {
        let (x, y) = self.hover.at;
        matches!(self.hover.spot, Some(Spot::Splitter)) || matches!(self.hold, Hold::Split(_) | Hold::Wide { .. }) || self.hover.spot == Some(Spot::Body) && self.head_edge(x - self.frame.body.x, y - self.frame.body.y).is_some()
    }

    pub fn moved(&mut self, x: i32, y: i32) {
        self.track();
        let (x, y) = self.points(x, y);
        self.hover.at = (x, y);
        let spot = self.spot(x, y);
        self.hover.spot = Some(spot);
        self.hot_tool = match (spot, &self.hold) {
            (Spot::Tool(t), Hold::None) => Some(t),
            (Spot::Tool(t), Hold::Tool(h)) if t == *h => Some(t),
            _ => None,
        };
        let b = self.frame.body;
        let (bx, by) = (x - b.x, y - b.y);
        match self.hold.clone() {
            Hold::None => {
                if let Some((roll, _, track)) = self.bar_at {
                    if spot == Spot::Body && track.holds(bx, by) {
                        self.draw_bars(roll);
                    }
                }
            }
            Hold::Split(grip) => self.side_w = (x - SIDE_INSET - grip).clamp(SIDE_LEAST, SIDE_MOST.min(self.size.0 * 0.5)),
            Hold::Thumb { roll, grip } => self.drag_thumb(roll, by - grip),
            Hold::Wide { col, from, was } => {
                let by = bx - from;
                let fit = |v: f32| v.clamp(50.0, 420.0);
                match col {
                    0 => self.widths.date = fit(was.date - by),
                    1 => (self.widths.date, self.widths.size) = (fit(was.date + by), fit(was.size - by)),
                    _ => (self.widths.size, self.widths.kind) = (fit(was.size + by), fit(was.kind - by)),
                }
            }
            Hold::Item { from, i, .. } if (x - from.0).hypot(y - from.1) > FAR => {
                self.quiet(T_NAME);
                if !self.desk.pick().has(i) {
                    self.desk.select(i, How::Only);
                }
                self.begin_drag();
            }
            Hold::Band { .. } => self.band_moved(),
            Hold::Text(search) => {
                let at = self.text_index(search, x, y);
                if let Some(f) = self.open_field(search) {
                    f.place(at, true);
                }
            }
            _ => {}
        }
    }

    pub fn left(&mut self) {
        self.hover = Hover::default();
        self.hot_tool = None;
    }

    pub fn let_go(&mut self) {
        if matches!(self.hold, Hold::Band { .. }) {
            self.end_band();
        }
        self.hold = Hold::None;
    }

    fn grab(&mut self, hold: Hold) {
        self.hold = hold;
        unsafe {
            SetCapture(self.hwnd);
        }
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        let (bx, y) = (x - self.frame.body.x, y - self.frame.body.y);
        let view = self.desk.view();
        match view {
            View::Icons => self.icon_grid().hit(bx, y + self.stage.roll(0)).map(|i| (0, i)),
            View::List if y < list::FIRST - 5.0 => None,
            View::List => list::Lines { n: self.desk.len() }.hit(y + self.stage.roll(0)).map(|i| (0, i)),
            View::Columns => {
                let pane = self.panes().hit(bx, self.stage.across)?;
                let n = self.desk.panes().get(pane)?.items.len();
                columns::hit(y + self.stage.roll(pane), n).map(|i| (pane, i))
            }
            View::Gallery => self.strip().hit(bx, y, self.stage.roll(0)).filter(|_| bx < self.strip().w).map(|i| (0, i)),
        }
    }

    pub fn roll_under(&self, x: f32) -> usize {
        if self.desk.view() == View::Columns { self.panes().hit(x - self.frame.body.x, self.stage.across).unwrap_or(0) } else { 0 }
    }

    fn head_edge(&self, bx: f32, y: f32) -> Option<usize> {
        if self.desk.view() != View::List || !(list::HEAD_TOP..list::HEAD_TOP + list::HEAD_H).contains(&y) {
            return None;
        }
        let c = self.widths.lay(self.frame.body.w);
        [c.date, c.size, c.kind].iter().position(|at| at.is_some_and(|a| (a - bx).abs() <= HEAD_GRIP))
    }

    pub fn pressed(&mut self, x: i32, y: i32, keys: usize, twice: bool) {
        let (x, y) = self.points(x, y);
        self.hover.at = (x, y);
        let spot = self.spot(x, y);
        self.hover.spot = Some(spot);
        self.quiet(T_NAME);
        if self.focus == Focus::Name && !self.name_area().is_some_and(|a| a.holds(x, y)) {
            self.end_naming(true);
        }
        let (ctrl, shift) = (keys & 0x8 != 0, keys & 0x4 != 0);
        match spot {
            Spot::Light(i) if i < 3 => self.grab(Hold::Light(i)),
            Spot::Tool(Tool::Search) => self.press_search(x),
            Spot::Tool(t) => {
                self.grab(Hold::Tool(t));
                self.hot_tool = Some(t);
            }
            Spot::Side => {
                if let Some(i) = self.eject_at(x, y) {
                    self.grab(Hold::Eject(i));
                } else if let Some(i) = self.side_hit(y) {
                    self.grab(Hold::Side(i));
                }
            }
            Spot::Splitter => {
                let edge = self.frame.side.map_or(0.0, |a| a.right());
                self.grab(Hold::Split(x - edge));
            }
            Spot::Path => {
                if twice {
                    if let Some(p) = self.crumb(x) {
                        self.open_path(p, ctrl);
                    }
                }
            }
            Spot::Body => self.press_body(x, y, ctrl, shift, twice),
            Spot::Scope => {
                if let Some(i) = self.scope_at(x, y) {
                    self.grab(Hold::Scope(i));
                }
            }
            _ => {}
        }
        if !matches!(spot, Spot::Tool(Tool::Search) | Spot::Scope) && self.focus == Focus::Search {
            self.focus = Focus::Body;
        }
    }

    fn crumb(&self, x: f32) -> Option<String> {
        self.foot.spots.iter().find(|s| x >= s.0 && x < s.1).map(|s| s.2.clone())
    }

    fn press_search(&mut self, x: f32) {
        if self.frame.field && !self.search.is_empty() && x > self.frame.search.right() - 28.0 {
            self.search.clear();
            self.reach.scope = Default::default();
            self.desk.found(None);
            return;
        }
        let was = self.focus == Focus::Search;
        self.focus = Focus::Search;
        if was {
            let at = self.text_index(true, x, 0.0);
            self.search.place(at, down(VK_SHIFT));
            self.grab(Hold::Text(true));
        } else {
            self.search.select_all();
        }
    }

    fn press_body(&mut self, x: f32, y: f32, ctrl: bool, shift: bool, twice: bool) {
        let (bx, by) = (x - self.frame.body.x, y - self.frame.body.y);
        if self.focus == Focus::Name {
            let at = self.text_index(false, x, y);
            if let Some(f) = self.open_field(false) {
                f.place(at, shift);
            }
            self.grab(Hold::Text(false));
            return;
        }
        if let Some((roll, thumb, track)) = self.bar_at {
            if track.holds(bx, by) {
                let grip = if thumb.holds(bx, by) { by - thumb.y } else { thumb.h / 2.0 };
                self.grab(Hold::Thumb { roll, grip });
                self.drag_thumb(roll, by - grip);
                return;
            }
        }
        if let Some(col) = self.head_edge(bx, by) {
            self.grab(Hold::Wide { col, from: bx, was: self.widths });
            return;
        }
        if self.desk.view() == View::List && by < list::FIRST - 5.0 {
            self.grab(Hold::Head(header_at(&self.widths.lay(self.frame.body.w), bx)));
            return;
        }
        let Some((roll, i)) = self.hit(x, y) else {
            self.press_empty(x, y, ctrl, shift);
            return;
        };
        if self.desk.view() == View::List && !self.desk.searching() {
            let folder = self.desk.line(i).filter(|l| l.entry.dir).map(|l| list::TRIANGLE_X + list::INDENT * l.depth as f32);
            if folder.is_some_and(|t| (bx - t).abs() < 8.0) {
                self.desk.toggle(i);
                return;
            }
        }
        if twice && !ctrl && !shift {
            self.open_chosen();
            return;
        }
        let was = roll == self.desk.pane() && self.desk.pick().has(i);
        let many = self.desk.pick().len() > 1;
        let how = if ctrl { How::Toggle } else if shift { How::Extend } else { How::Only };
        if how != How::Only || !was {
            self.desk.select_in(roll, i, how);
            self.settle_columns();
        }
        let renames = was && !many && how == How::Only && self.on_name(roll, i, x, y);
        self.grab(Hold::Item { roll, i, from: (x, y), alone: was && many && how == How::Only, renames });
    }

    fn on_name(&self, roll: usize, i: usize, x: f32, y: f32) -> bool {
        self.name_spot(roll, i).is_some_and(|a| a.holds(x, y))
    }

    fn name_spot(&self, roll: usize, i: usize) -> Option<Area> {
        let b = self.frame.body;
        Some(match self.desk.view() {
            View::Icons => {
                let (cx, cy) = self.icon_grid().label(i);
                Area::around(cx + b.x, b.y + cy - self.stage.roll(0), icons::LABEL_W, icons::LABEL_H + 4.0)
            }
            View::List => {
                let dx = self.desk.line(i).map_or(0.0, |l| list::INDENT * l.depth as f32);
                let room = self.widths.lay(b.w).name - dx;
                Area::new(b.x + list::NAME_X + dx, b.y + list::FIRST + list::ROW * i as f32 - self.stage.roll(0), room, list::ROW)
            }
            View::Columns => {
                let r = columns::row(i);
                let left = b.x + self.panes().left(roll, self.stage.across);
                Area::new(left + columns::NAME_X, b.y + r.y - self.stage.roll(roll), columns::WIDTH - columns::NAME_X - 24.0, r.h)
            }
            View::Gallery => {
                let t = self.strip().thumb(i, self.stage.roll(0));
                Area::around(b.x + t.cx(), b.y + t.cy() + 38.0, 94.0, 18.0)
            }
        })
    }

    pub fn name_area(&self) -> Option<Area> {
        let i = self.naming.as_ref()?.0;
        self.name_spot(self.desk.pane(), i).map(|a| a.inset(-6.0, -3.0))
    }

    fn open_field(&mut self, search: bool) -> Option<&mut nacre_core::spotfield::Field> {
        if search { Some(&mut self.search) } else { self.naming.as_mut().map(|n| &mut n.1) }
    }

    fn text_index(&mut self, search: bool, x: f32, _y: f32) -> usize {
        let (left, size, room) = if search {
            (self.frame.search.x + 31.0, 13.0, f32::MAX)
        } else {
            let Some(a) = self.name_area() else { return 0 };
            let centred = match self.desk.view() {
                View::Icons => Some((icons::LABEL_W, icons::TEXT)),
                View::Gallery => Some((gallery::LABEL_W, list::HEAD_TEXT)),
                _ => None,
            };
            match centred {
                Some((most, size)) => {
                    let wide = self.name_wide(most, size);
                    (a.cx() - wide / 2.0 + rename::FIELD_PAD, size, wide - 2.0 * rename::FIELD_PAD)
                }
                None => (a.x + 6.0, list::TEXT, f32::MAX),
            }
        };
        let Some((text, caret)) = self.open_field(search).map(|f| (f.text().to_string(), f.caret())) else { return 0 };
        let stops = self.ink.marks(&text, pen(size, 400, [0; 3]));
        let want = x - left + rename::slide(stops.get(caret).copied().unwrap_or(0.0), room);
        stops.iter().enumerate().min_by(|a, b| (a.1 - want).abs().total_cmp(&(b.1 - want).abs())).map_or(0, |(i, _)| i)
    }

    fn press_empty(&mut self, x: f32, y: f32, ctrl: bool, shift: bool) {
        let view = self.desk.view();
        if view == View::Columns {
            if let Some(p) = self.panes().hit(x - self.frame.body.x, self.stage.across).filter(|p| *p < self.desk.panes().len()) {
                self.desk.focus(p);
                self.desk.select_none();
            }
            return;
        }
        if !ctrl && !shift {
            self.desk.select_none();
        }
        if view == View::Icons || view == View::List {
            let from = (x - self.frame.body.x, y - self.frame.body.y + self.stage.roll(0));
            let before = self.desk.pick().clone();
            self.grab(Hold::Band { from, before, flip: ctrl });
        }
    }

    fn band_moved(&mut self) {
        let Hold::Band { from, before, flip } = self.hold.clone() else { return };
        let b = self.frame.body;
        let (x, y) = (self.hover.at.0.clamp(b.x, b.right()) - b.x, (self.hover.at.1 - b.y).clamp(0.0, b.h));
        let band = Area::between(from, (x, y + self.stage.roll(0)));
        let caught = if self.desk.view() == View::Icons {
            self.icon_grid().caught(band)
        } else {
            let l = list::Lines { n: self.desk.len() };
            l.seen(band.y, band.h).filter(|i| band.y < l.row(*i).bottom() && band.bottom() > l.row(*i).y).collect()
        };
        self.desk.band(&before, &caught, flip);
        self.draw_band(band.moved(0.0, -self.stage.roll(0)));
        let y = self.hover.at.1 - b.y;
        if y < super::window::top_edge(self.desk.view()) || y > b.h - EDGE_ROLL {
            self.alarm(T_ROLL, 16);
        }
    }

    pub fn band_roll(&mut self) {
        if !matches!(self.hold, Hold::Band { .. }) {
            return;
        }
        let y = self.hover.at.1 - self.frame.body.y;
        let top = super::window::top_edge(self.desk.view());
        let by = if y < top { (y - top) / 3.0 } else { ((y - self.frame.body.h + EDGE_ROLL) / 3.0).max(0.0) };
        if by.abs() > 0.1 {
            self.scroll_to(0, self.stage.roll(0) + by.clamp(-18.0, 18.0), false);
            self.band_moved();
        }
    }

    fn draw_band(&mut self, band: Area) {
        let layer = self.layers.over.clone();
        if let Ok(kids) = layer.Children() {
            let _ = kids.RemoveAll();
        }
        let b = self.frame.body;
        let Ok(clip) = self.ink.group(&layer, b, true) else { return };
        let rgb = if self.tones.dark { [255; 3] } else { [110; 3] };
        self.ink.rect(&clip, band, 0.0, rgb, 0.18);
        for edge in [Area { h: 0.5, ..band }, Area { y: band.bottom() - 1.0, h: 0.5, ..band }, Area { w: 0.5, ..band }, Area { x: band.right() - 1.0, w: 0.5, ..band }] {
            let a = if edge.w > edge.h { Area { h: 1.0, ..edge } } else { Area { w: 1.0, ..edge } };
            self.ink.rect(&clip, a, 0.0, rgb, 0.45);
        }
    }

    fn end_band(&mut self) {
        self.quiet(T_ROLL);
        if let Ok(kids) = self.layers.over.Children() {
            let _ = kids.RemoveAll();
        }
    }

    fn drag_thumb(&mut self, roll: usize, y: f32) {
        let Some((_, thumb, track)) = self.bar_at else { return };
        let room = (track.h - thumb.h).max(1.0);
        let to = ((y - track.y) / room).clamp(0.0, 1.0) * self.most(roll);
        self.scroll_to(roll, to, false);
    }

    pub fn released(&mut self, x: i32, y: i32) {
        let (x, y) = self.points(x, y);
        self.hover.at = (x, y);
        let spot = self.spot(x, y);
        let hold = std::mem::replace(&mut self.hold, Hold::None);
        if matches!(hold, Hold::Band { .. }) {
            self.end_band();
        }
        unsafe {
            let _ = ReleaseCapture();
        }
        match hold {
            Hold::Light(i) if spot == Spot::Light(i) => self.after.push([After::Close, After::Minimize, After::Zoom][i.min(2)].clone()),
            Hold::Tool(t) if spot == Spot::Tool(t) => self.use_tool(t),
            Hold::Eject(i) if self.eject_at(x, y) == Some(i) => self.eject(i),
            Hold::Scope(i) if self.scope_at(x, y) == Some(i) => self.use_scope(i),
            Hold::Side(i) if self.side_hit(y) == Some(i) && spot == Spot::Side => {
                if let Some(p) = self.side.rows.get(i).map(|r| r.place.clone()) {
                    self.open_path(p, down(VK_CONTROL));
                }
            }
            Hold::Head(key) if y - self.frame.body.y < list::FIRST - 5.0 => self.desk.sort_by(key),
            Hold::Item { roll, i, alone, renames, .. } => {
                if alone {
                    self.desk.select_in(roll, i, How::Only);
                    self.settle_columns();
                } else if renames {
                    self.alarm(T_NAME, unsafe { GetDoubleClickTime() } + 80);
                }
            }
            _ => {}
        }
    }

    pub fn right_click(&mut self, x: i32, y: i32) {
        let (sx, sy) = (x, y);
        let (x, y) = self.points(x, y);
        self.quiet(T_NAME);
        if self.focus == Focus::Name {
            self.end_naming(true);
        }
        match self.spot(x, y) {
            Spot::Body => {
                match self.hit(x, y) {
                    Some((roll, i)) => {
                        if roll != self.desk.pane() || !self.desk.pick().has(i) {
                            self.desk.select_in(roll, i, How::Only);
                            self.settle_columns();
                        }
                        self.item_menu(sx, sy);
                    }
                    None => {
                        self.desk.select_none();
                        self.empty_menu(sx, sy);
                    }
                }
            }
            Spot::Side => {
                if let Some(p) = self.side_hit(y).and_then(|i| self.side.rows.get(i)).map(|r| r.place.clone()) {
                    self.side_menu(p, sx, sy);
                }
            }
            _ => {}
        }
    }

    pub fn wheel(&mut self, x: i32, y: i32, by: i32, flat: bool) {
        let (x, y) = self.points(x, y);
        let step = by as f32 / 120.0 * wheel_lines() * LINE_STEP;
        let smooth = by % 120 == 0;
        match self.frame.spot(x, y) {
            Spot::Side => self.scroll_side(-step),
            Spot::Body | Spot::Tool(_) | Spot::Drag => {
                if self.desk.view() == View::Columns && flat {
                    let to = self.stage.across - step;
                    self.scroll_across(to);
                    return;
                }
                let roll = self.roll_under(x);
                let to = self.stage.roll(roll) - step;
                self.scroll_to(roll, to, smooth);
            }
            _ => {}
        }
    }

    pub fn reveal(&mut self) {
        let Some(i) = self.desk.pick().lead() else { return };
        let h = self.frame.body.h;
        let roll = if self.desk.view() == View::Columns { self.desk.pane() } else { 0 };
        let at = self.stage.roll(roll);
        let (top, bottom) = match self.desk.view() {
            View::Icons => {
                let g = self.icon_grid();
                (g.frame(i).y - 10.0, g.label(i).1 + 30.0)
            }
            View::List => {
                let r = list::Lines { n: self.desk.len() }.row(i);
                (r.y, r.bottom() + 4.0)
            }
            View::Columns => (columns::row(i).y, columns::row(i).bottom() + 4.0),
            View::Gallery => {
                let to = self.strip().reveal(i, at);
                self.scroll_to(0, to, true);
                return;
            }
        };
        let head = super::window::top_edge(self.desk.view());
        if top - at < head {
            self.scroll_to(roll, top - head, true);
        } else if bottom - at > h {
            self.scroll_to(roll, bottom - h, true);
        }
    }

    pub fn settle_columns(&mut self) {
        if self.desk.view() == View::Columns {
            self.fetch();
            let last = self.panes().n.saturating_sub(1);
            let to = self.panes().reveal(last, self.stage.across);
            self.scroll_across(to);
        }
    }

    pub fn walk(&mut self, back: bool) {
        if if back { self.desk.back() } else { self.desk.forward() } {
            self.clear_search();
            self.landed();
        }
    }

    fn arrow(&mut self, dx: i32, dy: i32) {
        let cols = self.icon_grid().cols;
        self.desk.step(dx, dy, down(VK_SHIFT), cols);
        self.settle_columns();
        self.reveal();
    }

    fn page(&mut self, by: f32) {
        let roll = if self.desk.view() == View::Columns { self.desk.pane() } else { 0 };
        let h = self.frame.body.h - super::window::top_edge(self.desk.view());
        self.scroll_to(roll, self.stage.roll(roll) + by * h, true);
    }

    pub fn key_down(&mut self, vk: u16) -> bool {
        let (ctrl, shift, alt) = (down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU));
        let vk = VIRTUAL_KEY(vk);
        if self.focus != Focus::Body && self.field_key(vk, ctrl, shift) {
            return true;
        }
        if ctrl && self.chord(vk, shift, alt) {
            return true;
        }
        if alt {
            match vk {
                VK_UP => self.climb(),
                VK_LEFT => self.walk(true),
                VK_RIGHT => self.walk(false),
                VK_RETURN => self.show_info(),
                _ => return false,
            }
            return true;
        }
        match vk {
            VK_LEFT => self.arrow(-1, 0),
            VK_RIGHT => self.arrow(1, 0),
            VK_UP => self.arrow(0, -1),
            VK_DOWN => self.arrow(0, 1),
            VK_HOME => self.scroll_to(0, 0.0, true),
            VK_END => self.scroll_to(0, f32::MAX, true),
            VK_PRIOR => self.page(-1.0),
            VK_NEXT => self.page(1.0),
            VK_RETURN | VK_F2 => self.start_naming(),
            VK_DELETE => self.trash(),
            VK_BACK => self.walk(true),
            VK_F5 => self.reload(),
            VK_ESCAPE => {
                self.cut.clear();
                self.desk.select_none();
            }
            _ => return false,
        }
        true
    }

    fn visit(&mut self, which: Known) {
        if let Some(p) = files::known(which) {
            self.open_path(p, false);
        }
    }

    fn chord(&mut self, vk: VIRTUAL_KEY, shift: bool, alt: bool) -> bool {
        match vk {
            VK_F if shift => self.open_path(RECENTS.into(), false),
            VK_A if shift => self.open_path(APPS.into(), false),
            VK_C if shift => self.open_path(COMPUTER.into(), false),
            VK_K if shift => self.open_path(NETWORK.into(), false),
            VK_O if shift => self.visit(Known::Documents),
            VK_D if shift => self.visit(Known::Desktop),
            VK_H if shift => self.visit(Known::Home),
            VK_L if alt => self.visit(Known::Downloads),
            VK_Y => crate::quicklook::toggle(),
            VK_1 => self.set_view(View::Icons),
            VK_2 => self.set_view(View::List),
            VK_3 => self.set_view(View::Columns),
            VK_4 => self.set_view(View::Gallery),
            VK_UP => self.climb(),
            VK_DOWN | VK_O => self.open_chosen(),
            VK_LEFT | VK_RIGHT if self.desk.view() == View::List => {
                self.desk.step(if vk == VK_RIGHT { 1 } else { -1 }, 0, false, 1);
            }
            VK_OEM_4 => self.walk(true),
            VK_OEM_6 => self.walk(false),
            VK_A => self.desk.select_all(),
            VK_C => self.copy(false),
            VK_X => self.copy(true),
            VK_V => self.paste(),
            VK_D => self.duplicate(),
            VK_BACK | VK_DELETE => self.trash(),
            VK_N if shift => self.new_folder(),
            VK_N => self.after.push(After::Window(super::home())),
            VK_W => self.after.push(After::Close),
            VK_M => self.after.push(After::Minimize),
            VK_I => self.show_info(),
            VK_R => self.reload(),
            VK_Z => self.undo_last(),
            VK_F => {
                self.focus = Focus::Search;
                self.search.select_all();
            }
            VK_S if alt => self.side_on = !self.side_on,
            VK_P if alt => self.path_on = !self.path_on,
            VK_OEM_2 => self.status_on = !self.status_on,
            VK_OEM_PERIOD if shift => {
                self.hidden = !self.hidden;
                self.reload();
            }
            _ => return false,
        }
        true
    }

    fn field_key(&mut self, vk: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let search = self.focus == Focus::Search;
        if vk == VK_RETURN {
            if search {
                self.run_search();
                self.focus = Focus::Body;
                self.desk.step(0, 1, false, 1);
            } else {
                self.end_naming(true);
            }
            return true;
        }
        if vk == VK_ESCAPE {
            if search {
                self.clear_search();
            } else {
                self.end_naming(false);
            }
            return true;
        }
        if vk == VK_TAB && !search {
            self.end_naming(true);
            return true;
        }
        if vk == VK_DOWN && search {
            self.focus = Focus::Body;
            self.desk.step(0, 1, false, 1);
            return true;
        }
        let Some(f) = self.open_field(search) else { return false };
        let mut changed = false;
        match vk {
            VK_LEFT => f.left(ctrl, shift),
            VK_RIGHT => f.right(ctrl, shift),
            VK_HOME | VK_UP => f.home(shift),
            VK_END | VK_DOWN => f.end(shift),
            VK_BACK => changed = f.backspace(ctrl),
            VK_DELETE => changed = f.delete(ctrl),
            VK_A if ctrl => f.select_all(),
            VK_C | VK_X if ctrl => {
                let text = f.selected();
                if !text.is_empty() {
                    nacre_platform::clipboard::copy_text(&text);
                    if vk == VK_X {
                        changed = f.backspace(false);
                    }
                }
            }
            VK_V if ctrl => {
                if let Some(t) = nacre_platform::clipboard::paste_text() {
                    f.insert(&t);
                    changed = true;
                }
            }
            _ => return ctrl,
        }
        if changed && search {
            self.search_soon();
        }
        true
    }

    fn search_soon(&mut self) {
        if self.search.is_empty() {
            self.desk.found(None);
        } else {
            self.alarm(T_SEARCH, SEARCH_MS);
        }
    }

    pub fn letter(&mut self, code: u32) {
        let Some(c) = char::from_u32(code).filter(|c| !c.is_control()) else { return };
        if down(VK_CONTROL) && !down(VK_MENU) {
            return;
        }
        let search = self.focus == Focus::Search;
        if self.focus != Focus::Body {
            if let Some(f) = self.open_field(search) {
                f.insert(&c.to_string());
            }
            if search {
                self.search_soon();
            }
            return;
        }
        if c == ' ' && self.typed.is_empty() {
            return;
        }
        self.typed.push(c);
        self.alarm(T_TYPED, TYPED_MS);
        let typed = self.typed.clone();
        self.desk.typed(&typed);
        self.settle_columns();
        self.reveal();
    }
}
