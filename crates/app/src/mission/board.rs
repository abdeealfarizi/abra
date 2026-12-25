use super::pane::{Feel, Pane};
use super::spaces::{outline, Desks, Spaces};
use crate::label::Label;
use crate::prefs;
use nacre_core::display::{Area, Monitor};
use nacre_core::lift::WINDOW_BACK;
use nacre_core::mission::{arrange, between, beside, mix, seat, squeeze, Bar, Rect, Run, Spot, WINDOW_GAP};
use nacre_platform::text::Style;
use nacre_platform::wins::thumbnail::Live;
use nacre_ui::gfx::Gfx;
use std::time::Instant;
use windows::core::w;
use windows::UI::Composition::{CompositionNineGridBrush, Compositor, ContainerVisual, SpriteVisual};
use windows::Win32::UI::WindowsAndMessaging::WNDPROC;
use windows_core::Result;
use windows_numerics::{Vector2, Vector3};

const GROW_MS: f32 = 220.0;
const CORNER: f32 = 8.0;
const MARK: f32 = 4.0;
const TITLE_PX: f32 = 13.0;
const TITLE_WEIGHT: i32 = 600;
const TITLE_DROP: f32 = 15.0;
const TITLE_ROOM: f32 = 320.0;
const TITLE_BLUR: f32 = 6.0;

pub struct Window {
    pub hwnd: isize,
    pub path: String,
    pub title: String,
    pub frame: Area,
}

struct Tile {
    window: Window,
    live: Option<Live>,
    shade: SpriteVisual,
    home: Rect,
    at_home: bool,
    shut: Rect,
    open: Rect,
}

pub struct Board {
    tiles: Vec<Tile>,
    _backdrop: Vec<Live>,
    spaces: Option<Spaces>,
    pub front: Pane,
    stage: Pane,
    wall: Pane,
    comp: Compositor,
    gfx: Gfx,
    pub area: Area,
    dpi: f32,
    margin: f32,
    marks: ContainerVisual,
    pub hover: Option<usize>,
    space_hover: Option<usize>,
    grow: Run,
    grow_at: Instant,
    opened: f32,
}

fn local(a: Area, screen: Area) -> Rect {
    Rect { x: (a.x - screen.x) as f32, y: (a.y - screen.y) as f32, w: a.w as f32, h: a.h as f32 }
}

fn pixels(r: Rect) -> Area {
    let (l, t) = (r.x.round() as i32, r.y.round() as i32);
    Area::new(l, t, ((r.x + r.w).round() as i32 - l).max(1), ((r.y + r.h).round() as i32 - t).max(1))
}

impl Board {
    pub fn new(comp: &Compositor, proc: WNDPROC, mon: &Monitor, windows: Vec<Window>, desks: Option<Desks>, keys: bool, floor: Option<i32>) -> Result<Board> {
        let (area, dpi) = (mon.area, mon.scale());
        let gfx = Gfx::shared(comp)?;
        let wall = Pane::new(comp, w!("AbraMissionWall"), proc, Feel::Still)?;
        let stage = Pane::new(comp, w!("AbraMissionStage"), proc, Feel::Still)?;
        let front = Pane::new(comp, w!("AbraMission"), proc, if keys { Feel::Keys } else { Feel::Still })?;
        for p in [&wall, &stage, &front] {
            p.place(area)?;
        }
        let mut backdrop = Vec::new();
        if let Some(live) = Live::desktop(wall.id(), area) {
            live.place(Area { x: 0, y: 0, ..area }, 255);
            backdrop.push(live);
        }
        for hwnd in crate::widgets::windows() {
            if let Some((at, live)) = Live::whole(wall.id(), hwnd) {
                live.place(Area { x: at.x - area.x, y: at.y - area.y, ..at }, 255);
                backdrop.push(live);
            }
        }
        let marks = comp.CreateContainerVisual()?;
        front.root()?.Children()?.InsertAtTop(&marks)?;
        let (brush, margin) = crate::lift::shade(comp, &gfx, CORNER, dpi, &WINDOW_BACK)?;
        let screen = Rect { x: 0.0, y: 0.0, w: area.w as f32, h: area.h as f32 };
        let mut tiles = Vec::new();
        for w in windows.into_iter().rev() {
            let (home, at_home) = seat(local(w.frame, area), screen);
            let Some(live) = Live::of(stage.id(), w.hwnd, Some(w.frame)) else { continue };
            let shade = shadow(comp, &stage, &brush)?;
            tiles.push(Tile { window: w, live: Some(live), shade, home, at_home, shut: home, open: home });
        }
        let floor = floor.map(|y| (y - area.y) as f32).filter(|y| *y > 0.0 && *y <= screen.h);
        let homes: Vec<Rect> = tiles.iter().map(|t| t.home).collect();
        let brow = crate::notch::brow(area);
        let bar = desks.map(|d| Bar::new(screen.w / dpi, screen.w / screen.h.max(1.0), d.names.len(), true).under(brow));
        let room = |roof: f32| between((screen.w, screen.h), roof, floor, dpi);
        let shut = arrange(&homes, room(bar.map_or(brow, |b| b.shut().height())), WINDOW_GAP * dpi);
        let open = squeeze(&shut, room(bar.map_or(brow, |b| b.height())));
        for ((t, a), b) in tiles.iter_mut().zip(shut).zip(open) {
            (t.shut, t.open) = (a, b);
        }
        let spaces = match bar.zip(desks) {
            Some((bar, desks)) => Some(Spaces::new(comp, &gfx, &front, area, dpi, bar, &desks)?),
            None => None,
        };
        let board = Board {
            tiles,
            _backdrop: backdrop,
            spaces,
            front,
            stage,
            wall,
            comp: comp.clone(),
            gfx,
            area,
            dpi,
            margin: margin as f32,
            marks,
            hover: None,
            space_hover: None,
            grow: Run::still(0.0),
            grow_at: Instant::now(),
            opened: 0.0,
        };
        Ok(board)
    }

    pub fn show(&self) {
        for p in [&self.wall, &self.stage, &self.front] {
            p.show(None);
        }
    }

    fn grown(&self) -> f32 {
        self.grow.at(self.grow_at.elapsed().as_secs_f32() * 1000.0)
    }

    pub fn calm(&self) -> bool {
        self.grow.done(self.grow_at.elapsed().as_secs_f32() * 1000.0)
    }

    fn spot(&self, t: &Tile) -> Rect {
        mix(t.home, mix(t.shut, t.open, self.grown()), self.opened)
    }

    pub fn pose(&mut self, opened: f32) {
        self.opened = opened;
        let grown = self.grown();
        for t in &self.tiles {
            let r = self.spot(t);
            let seen = if t.at_home { 1.0 } else { opened };
            if let Some(l) = &t.live {
                l.place(pixels(r), (seen * 255.0).round() as u8);
            }
            let m = self.margin;
            let _ = t.shade.SetOffset(Vector3 { X: r.x - m, Y: r.y - m, Z: 0.0 });
            let _ = t.shade.SetSize(Vector2 { X: r.w + 2.0 * m, Y: r.h + 2.0 * m });
            let _ = t.shade.SetOpacity(seen);
        }
        if let Some(s) = self.spaces.as_mut() {
            let _ = s.pose(grown, 1.0 - opened);
        }
        let _ = self.mark();
    }

    fn mark(&self) -> Result<()> {
        let kids = self.marks.Children()?;
        kids.RemoveAll()?;
        let Some(t) = self.hover.and_then(|i| self.tiles.get(i)).filter(|_| self.opened >= 1.0) else { return Ok(()) };
        let d = self.dpi;
        let r = pixels(self.spot(t));
        let r = Rect { x: r.x as f32, y: r.y as f32, w: r.w as f32, h: r.h as f32 };
        kids.InsertAtTop(&outline(&self.comp, r.grown(MARK * d), (CORNER + MARK) * d, MARK * d, prefs::accent_c(255))?)?;
        let style = Style { px: (TITLE_PX * d).round() as i32, weight: TITLE_WEIGHT };
        if let Some(l) = Label::new(&self.comp, &self.gfx, &t.window.title, &style, [255, 255, 255], r.w.max(TITLE_ROOM * d)) {
            let half = l.w / 2.0;
            let cx = (r.x + r.w / 2.0).clamp(half, (self.area.w as f32 - half).max(half));
            l.centered(cx, r.y + r.h + TITLE_DROP * d)?;
            l.shaded(&self.comp, TITLE_BLUR * d)?;
            kids.InsertAtTop(&l.sprite)?;
        }
        Ok(())
    }

    pub fn point(&mut self, x: f32, y: f32) -> bool {
        let stirred = self.spaces.as_ref().is_some_and(|s| s.wakes(y));
        if stirred {
            if let Some(s) = self.spaces.as_mut() {
                s.bar.open = true;
            }
            let ms = if prefs::get().reduce_motion { 0.0 } else { GROW_MS };
            self.grow = Run::new(self.grown(), 1.0, ms);
            self.grow_at = Instant::now();
        }
        let over = match self.spot_at(x, y) {
            Some(Spot::Space(i)) | Some(Spot::Bin(i)) => Some(i),
            _ => None,
        };
        if over != self.space_hover {
            self.space_hover = over;
            if let Some(s) = &self.spaces {
                s.point_bin(over);
            }
        }
        self.choose(self.window_at(x, y));
        stirred
    }

    pub fn choose(&mut self, i: Option<usize>) {
        if i != self.hover {
            self.hover = i;
            let _ = self.mark();
        }
    }

    pub fn walk(&mut self, dx: i32, dy: i32) {
        let spots: Vec<Rect> = self.tiles.iter().map(|t| self.spot(t)).collect();
        self.choose(beside(&spots, self.hover, dx, dy));
    }

    pub fn spot_at(&self, x: f32, y: f32) -> Option<Spot> {
        self.spaces.as_ref().and_then(|s| s.hit(x, y, self.space_hover))
    }

    pub fn window_at(&self, x: f32, y: f32) -> Option<usize> {
        self.tiles.iter().rposition(|t| self.spot(t).has(x, y))
    }

    pub fn pick(&mut self, i: usize) -> Option<(isize, String)> {
        if i >= self.tiles.len() {
            return None;
        }
        let mut t = self.tiles.remove(i);
        t.live = None;
        t.live = Live::of(self.stage.id(), t.window.hwnd, Some(t.window.frame));
        let chosen = (t.window.hwnd, t.window.path.clone());
        self.hover = None;
        self.tiles.push(t);
        Some(chosen)
    }

    pub fn leave(&mut self) {
        self.choose(None);
        self.space_hover = None;
        if let Some(s) = &self.spaces {
            s.point_bin(None);
        }
    }
}

fn shadow(comp: &Compositor, stage: &Pane, brush: &CompositionNineGridBrush) -> Result<SpriteVisual> {
    let v = comp.CreateSpriteVisual()?;
    v.SetBrush(brush)?;
    stage.root()?.Children()?.InsertAtTop(&v)?;
    Ok(v)
}
