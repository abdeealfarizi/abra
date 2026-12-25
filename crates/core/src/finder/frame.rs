use super::{scope, Area, View};

pub const WIDTH: f32 = 977.0;
pub const HEIGHT: f32 = 633.0;
pub const LEAST_W: f32 = 480.0;
pub const LEAST_H: f32 = 300.0;
pub const RADIUS: f32 = 26.0;
pub const BAR: f32 = 52.0;
pub const SIDE: f32 = 169.0;
pub const SIDE_LEAST: f32 = 140.0;
pub const SIDE_MOST: f32 = 320.0;
pub const SIDE_INSET: f32 = 8.0;
pub const SIDE_RADIUS: f32 = 18.0;
pub const LIGHT: f32 = 14.0;
pub const LIGHT_PITCH: f32 = 23.0;
pub const LIGHT_AT: (f32, f32) = (26.0, 26.5);
pub const PILL: f32 = 36.0;
pub const PATH_H: f32 = 28.0;
pub const STATUS_H: f32 = 27.0;
pub const PICKED: (f32, f32) = (32.0, 28.0);

const TOP: f32 = 8.0;
const EDGE: f32 = 8.0;
const NAV_W: f32 = 73.0;
const NAV_BARE: f32 = 96.0;
const TITLE_GAP: f32 = 12.5;
const ROUND: f32 = 37.0;
const FIELD: f32 = 189.0;
const MORE_W: f32 = 110.0;
const GROUP_W: f32 = 47.0;
const VIEWS_W: f32 = 148.0;
const GAP: f32 = 18.0;
const VIEWS_GAP: f32 = 16.0;
const SEGMENT: f32 = 36.2;
const AIR: f32 = 12.0;
const TITLE_LEAST: f32 = 60.0;
const TITLE_CALM: f32 = 200.0;
const GRIP: f32 = 4.0;
const PULL: f32 = 6.0;
const PULL_TOP: f32 = 4.0;
const PULL_CORNER: f32 = 14.0;

pub fn pull((w, h): (f32, f32), x: f32, y: f32) -> Option<(i8, i8)> {
    let side = |at: f32, end: f32, near: f32, far: f32| if at < near { -1 } else if at >= end - far { 1 } else { 0 };
    let corner = (side(x, w, PULL_CORNER, PULL_CORNER), side(y, h, PULL_CORNER, PULL_CORNER));
    if corner.0 != 0 && corner.1 != 0 {
        return Some(corner);
    }
    let out = (side(x, w, PULL, PULL), side(y, h, PULL_TOP, PULL));
    (out != (0, 0)).then_some(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Back,
    Forward,
    View(View),
    Group,
    Share,
    Tag,
    More,
    Search,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Light(usize),
    Tool(Tool),
    Drag,
    Side,
    Splitter,
    Body,
    Path,
    Status,
    Scope,
    Nowhere,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Shape {
    pub side: Option<f32>,
    pub title: f32,
    pub searching: bool,
    pub path: bool,
    pub status: bool,
    pub scope: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub size: (f32, f32),
    pub side: Option<Area>,
    pub nav: Area,
    pub title: Area,
    pub views: Option<Area>,
    pub group: Option<Area>,
    pub more: Option<Area>,
    pub search: Area,
    pub field: bool,
    pub scope: Option<Area>,
    pub body: Area,
    pub path: Option<Area>,
    pub status: Option<Area>,
}

struct Tools {
    views: Option<Area>,
    group: Option<Area>,
    more: Option<Area>,
    search: Area,
    left: f32,
}

fn tools(w: f32, field: bool, views: bool, group: bool, more: f32) -> Tools {
    let pill = |right: f32, w: f32| Area::new(right - w, TOP, w, PILL);
    let search = pill(w - EDGE, if field { FIELD } else { ROUND });
    let more = pill(search.x - GAP, more);
    let group = group.then(|| pill(more.x - GAP, GROUP_W));
    let views = views.then(|| pill(group.map_or(more.x, |g| g.x) - VIEWS_GAP, VIEWS_W));
    let left = views.or(group).unwrap_or(more).x;
    Tools { views, group, more: Some(more), search, left }
}

impl Frame {
    pub fn lay(w: f32, h: f32, s: &Shape) -> Frame {
        let side = s.side.map(|wide| Area::new(SIDE_INSET, SIDE_INSET, wide, h - 2.0 * SIDE_INSET));
        let left = side.map_or(0.0, |a| a.right());
        let nav = Area::new(side.map_or(NAV_BARE, |a| a.right() + EDGE), TOP, NAV_W, PILL);
        let title_x = nav.right() + TITLE_GAP;
        let room = |t: &Tools| t.left - AIR - title_x;
        let calm = room(&tools(w, true, true, true, MORE_W)) >= TITLE_CALM.max(s.title);
        let field = s.searching || calm;
        let tries = [(true, true, MORE_W), (true, false, MORE_W), (true, false, ROUND), (false, false, ROUND)];
        let mut pick = tools(w, field, true, true, MORE_W);
        for (views, group, more) in tries {
            pick = tools(w, field, views, group, more);
            if room(&pick) >= TITLE_LEAST {
                break;
            }
        }
        let status = s.status.then(|| Area::new(left, h - STATUS_H, w - left, STATUS_H));
        let low = status.map_or(h, |a| a.y);
        let path = s.path.then(|| Area::new(left, low - PATH_H, w - left, PATH_H));
        let low = path.map_or(low, |a| a.y);
        let down = if s.scope { scope::HEIGHT } else { 0.0 };
        Frame {
            size: (w, h),
            side,
            nav,
            title: Area::new(title_x, TOP, room(&pick).max(0.0), PILL),
            views: pick.views,
            group: pick.group,
            more: pick.more,
            search: pick.search,
            field,
            scope: s.scope.then(|| Area::new(left, BAR, w - left, scope::HEIGHT)),
            body: Area::new(left, down, w - left, (low - down).max(0.0)),
            path,
            status,
        }
    }

    pub fn light(i: usize) -> Area {
        Area::around(LIGHT_AT.0 + LIGHT_PITCH * i as f32, LIGHT_AT.1, LIGHT, LIGHT)
    }

    pub fn segment(&self, i: usize) -> Option<Area> {
        self.views.map(|v| Area::new(v.x + (VIEWS_W - 4.0 * SEGMENT) / 2.0 + SEGMENT * i as f32, v.y, SEGMENT, v.h))
    }

    pub fn more_slots(&self) -> Vec<(Tool, Area)> {
        let Some(m) = self.more else { return Vec::new() };
        if m.w <= ROUND {
            return vec![(Tool::More, m)];
        }
        let wide = m.w / 3.0;
        [Tool::Share, Tool::Tag, Tool::More].into_iter().enumerate().map(|(i, t)| (t, Area::new(m.x + wide * i as f32, m.y, wide, m.h))).collect()
    }

    fn tool(&self, x: f32, y: f32) -> Option<Tool> {
        if self.nav.holds(x, y) {
            return Some(if x < self.nav.cx() { Tool::Back } else { Tool::Forward });
        }
        if self.search.holds(x, y) {
            return Some(Tool::Search);
        }
        if self.group.is_some_and(|g| g.holds(x, y)) {
            return Some(Tool::Group);
        }
        if let Some((t, _)) = self.more_slots().into_iter().find(|(_, a)| a.holds(x, y)) {
            return Some(t);
        }
        self.views.filter(|v| v.holds(x, y)).map(|v| Tool::View(View::ALL[(((x - v.x) / (v.w / 4.0)) as usize).min(3)]))
    }

    pub fn spot(&self, x: f32, y: f32) -> Spot {
        if !Area::new(0.0, 0.0, self.size.0, self.size.1).holds(x, y) {
            return Spot::Nowhere;
        }
        if let Some(i) = (0..3).find(|i| Frame::light(*i).inset(-2.0, -2.0).holds(x, y)) {
            return Spot::Light(i);
        }
        if let Some(t) = self.tool(x, y) {
            return Spot::Tool(t);
        }
        if y < BAR {
            return Spot::Drag;
        }
        if let Some(s) = self.side {
            if (x - s.right()).abs() <= GRIP {
                return Spot::Splitter;
            }
            if x < s.right() {
                return Spot::Side;
            }
        }
        if self.scope.is_some_and(|a| a.holds(x, y)) {
            return Spot::Scope;
        }
        if self.path.is_some_and(|a| a.holds(x, y)) {
            return Spot::Path;
        }
        if self.status.is_some_and(|a| a.holds(x, y)) {
            return Spot::Status;
        }
        Spot::Body
    }
}
