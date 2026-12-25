pub mod cargo;
pub mod columns;
pub mod desk;
pub mod door;
#[cfg(test)]
mod desk_tests;
pub mod frame;
pub mod gallery;
pub mod habits;
pub mod icons;
pub mod list;
pub mod order;
pub mod pick;
pub mod rename;
pub mod scope;
pub mod side;
pub mod tones;
#[cfg(test)]
mod tones_tests;
pub mod trail;
pub mod words;

#[cfg(test)]
mod tests;

pub const RECENTS: &str = "recents:";
pub const APPS: &str = "apps:";
pub const TRASH: &str = "trash:";
pub const COMPUTER: &str = "computer:";
pub const NETWORK: &str = "network:";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub dir: bool,
    pub size: u64,
    pub changed: i64,
    pub hidden: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Icons,
    List,
    Columns,
    Gallery,
}

impl View {
    pub const ALL: [View; 4] = [View::Icons, View::List, View::Columns, View::Gallery];
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Area {
        Area { x, y, w, h }
    }

    pub fn around(cx: f32, cy: f32, w: f32, h: f32) -> Area {
        Area { x: cx - w / 2.0, y: cy - h / 2.0, w, h }
    }

    pub fn between(a: (f32, f32), b: (f32, f32)) -> Area {
        Area { x: a.0.min(b.0), y: a.1.min(b.1), w: (a.0 - b.0).abs(), h: (a.1 - b.1).abs() }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }

    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }

    pub fn holds(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    pub fn meets(&self, o: &Area) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }

    pub fn moved(&self, dx: f32, dy: f32) -> Area {
        Area { x: self.x + dx, y: self.y + dy, ..*self }
    }

    pub fn inset(&self, dx: f32, dy: f32) -> Area {
        Area { x: self.x + dx, y: self.y + dy, w: (self.w - 2.0 * dx).max(0.0), h: (self.h - 2.0 * dy).max(0.0) }
    }
}
