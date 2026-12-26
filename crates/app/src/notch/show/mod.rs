mod focus;
mod messages;
mod music;
mod shelf;
mod slab;
pub mod sweep;
mod tasks;
mod verses;
mod zones;

pub use shelf::{CODE, TURNED};

use super::draw::{white, Painter, WHITE};
use super::views::{group_since, hide, ink, kids, line, Action, Data, Frame, Region, FILL, INK, TRACK};
use crate::motion::{self, Move, BOUNCE, SOFT};
use nacre_core::notch::scene::{Rect, Scene};
use nacre_core::notch::state::View;
use nacre_core::symbols::Sym;
use std::time::Instant;
use windows::UI::Composition::{Compositor, ContainerVisual};
use windows_numerics::Vector3;

pub const BUTTON_H: f32 = 36.0;
pub const ICON: f32 = 38.0;
const BUTTON_PAD: f32 = 17.0;
const BUTTON_TEXT: (f32, i32) = (13.5, 650);
const ENTER_MS: u32 = 420;
const ENTER_DELAY_MS: u32 = 50;
const ENTER_STEP_MS: u32 = 45;
const ENTER_RISE: f32 = 12.0;
const ENTER_SCALE: f32 = 0.97;
const FLY_MS: u32 = 500;
const GONE_MS: u128 = 450;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entry {
    Fresh,
    Cover(Rect),
}

pub struct Patch {
    pub c: ContainerVisual,
    key: String,
    pub regions: Vec<Region>,
}

impl Patch {
    pub fn new(comp: &Compositor, parent: &ContainerVisual) -> windows_core::Result<Patch> {
        let c = comp.CreateContainerVisual()?;
        parent.Children()?.InsertAtTop(&c)?;
        Ok(Patch { c, key: String::new(), regions: Vec::new() })
    }

    pub fn draw(&mut self, p: &mut Painter, key: String, f: impl FnOnce(&mut Painter, &ContainerVisual, &mut Vec<Region>)) -> bool {
        if key == self.key {
            return false;
        }
        self.key = key;
        let _ = self.c.Children().and_then(|k| k.RemoveAll());
        self.regions.clear();
        f(p, &self.c, &mut self.regions);
        true
    }
}

#[derive(Default)]
pub struct Gone(Vec<(ContainerVisual, Instant)>);

impl Gone {
    pub fn push(&mut self, c: ContainerVisual) {
        self.0.push((c, Instant::now()));
    }

    pub fn sweep(&mut self, parent: &ContainerVisual) {
        self.0.retain(|(c, at)| {
            let keep = at.elapsed().as_millis() < GONE_MS;
            if !keep {
                let _ = parent.Children().and_then(|k| k.Remove(c));
            }
            keep
        });
    }
}

pub trait Show {
    fn sync(&mut self, p: &mut Painter, d: &Data, f: Frame);
    fn parts(&self) -> Vec<&Patch>;
    fn cover(&self) -> Option<(ContainerVisual, Rect)> {
        None
    }
    fn zone(&self, _x: f32, _y: f32) -> usize {
        0
    }
    fn pick(&self, _x: f32, _y: f32) -> Option<usize> {
        None
    }
    fn wheel(&mut self, _p: &mut Painter, _x: f32, _y: f32, _notches: f32) -> bool {
        false
    }
    fn settle(&mut self, _p: &mut Painter) {}
}

pub struct Canvas {
    pub view: View,
    span: (f32, f32),
    root: ContainerVisual,
    pub over: ContainerVisual,
    show: Box<dyn Show>,
}

impl Canvas {
    pub fn open(p: &mut Painter, parent: &ContainerVisual, view: View, d: &Data, f: Frame) -> Option<Canvas> {
        let go = |p: &mut Painter| -> windows_core::Result<Option<Canvas>> {
            let root = p.comp.CreateContainerVisual()?;
            let over = p.comp.CreateContainerVisual()?;
            parent.Children()?.InsertAtTop(&root)?;
            let show: Box<dyn Show> = match view {
                View::Drop => Box::new(zones::Zones::new(p, &root, d, f)?),
                View::Open(Scene::Music) => Box::new(music::Music::new(p, &root, d, f)?),
                View::Open(Scene::Focus) => Box::new(focus::Focus::new(p, &root)?),
                View::Open(Scene::Tasks) => Box::new(tasks::Tasks::new(p, &root)?),
                View::Open(Scene::Shelf) => Box::new(shelf::Shelf::new(p, &root)?),
                View::Open(Scene::Messages) => Box::new(messages::Messages::new(p, &root)?),
                View::Open(Scene::Download) => Box::new(slab::Load::new(p, &root)?),
                View::Open(Scene::Meeting) => Box::new(slab::Meet::new(p, &root)?),
                _ => {
                    parent.Children()?.Remove(&root)?;
                    return Ok(None);
                }
            };
            parent.Children()?.InsertAtTop(&over)?;
            Ok(Some(Canvas { view, span: (f.x0, f.w), root, over, show }))
        };
        go(p).ok().flatten()
    }

    pub fn fits(&self, view: View, f: Frame) -> bool {
        self.view == view && self.span == (f.x0, f.w)
    }

    pub fn sync(&mut self, p: &mut Painter, d: &Data, f: Frame) -> Vec<Region> {
        self.show.sync(p, d, f);
        let _ = self.over.Children().and_then(|k| k.RemoveAll());
        self.show.parts().into_iter().flat_map(|s| s.regions.iter().cloned()).collect()
    }

    pub fn show(&mut self) -> &mut dyn Show {
        self.show.as_mut()
    }

    pub fn cover(&self) -> Option<(ContainerVisual, Rect)> {
        self.show.cover()
    }

    pub fn enter(&self, comp: &Compositor, entry: Entry, f: Frame, dpi: f32) {
        let cover = self.show.cover();
        let flying = cover.clone().filter(|_| entry != Entry::Fresh);
        if let (Some((v, to)), Entry::Cover(from)) = (&flying, entry) {
            fly(comp, v, from, *to);
        }
        let mut step = 0;
        for part in self.show.parts() {
            if flying.as_ref().is_some_and(|(v, _)| *v == part.c) {
                continue;
            }
            let by = Move::new(ENTER_MS, ENTER_DELAY_MS + step * ENTER_STEP_MS, SOFT);
            step += 1;
            let _ = motion::scalar_by(comp, &part.c, "Opacity", Some(0.0), 1.0, by);
            if let Some((_, home)) = cover.as_ref().filter(|(v, _)| *v == part.c) {
                let _ = motion::scalar_by(comp, &part.c, "Offset.Y", Some(home.1 + ENTER_RISE * dpi), home.1, by);
                continue;
            }
            let _ = part.c.SetCenterPoint(Vector3 { X: f.x0 + f.w / 2.0, Y: f.h / 2.0, Z: 0.0 });
            let _ = motion::scalar_by(comp, &part.c, "Offset.Y", Some(ENTER_RISE * dpi), 0.0, by);
            let _ = motion::vec3_by(comp, &part.c, "Scale", Some(flat(ENTER_SCALE)), flat(1.0), by);
        }
    }

    pub fn close(&self) {
        let _ = self.root.Parent().and_then(|p| p.Children()).and_then(|k| k.Remove(&self.root));
        let _ = self.over.Parent().and_then(|p| p.Children()).and_then(|k| k.Remove(&self.over));
    }
}

pub fn flat(k: f32) -> Vector3 {
    Vector3 { X: k, Y: k, Z: 1.0 }
}

pub fn spot(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

pub fn fly(comp: &Compositor, v: &ContainerVisual, from: Rect, to: Rect) {
    if to.2 <= 0.0 {
        return;
    }
    let by = Move::new(FLY_MS, 0, BOUNCE);
    let rest = v.Offset().map(|o| (o.X, o.Y)).unwrap_or_default();
    let shift = ((from.0 + from.2 / 2.0) - (to.0 + to.2 / 2.0), (from.1 + from.3 / 2.0) - (to.1 + to.3 / 2.0));
    let scale = v.Scale().map(|s| s.X).unwrap_or(1.0);
    let _ = motion::scalar_by(comp, v, "Offset.X", Some(rest.0 + shift.0), rest.0, by);
    let _ = motion::scalar_by(comp, v, "Offset.Y", Some(rest.1 + shift.1), rest.1, by);
    let _ = motion::vec3_by(comp, v, "Scale", Some(flat(from.2 / to.2)), flat(scale), by);
}

pub fn button_w(p: &Painter, label: &str) -> f32 {
    p.measure(label, BUTTON_TEXT.0, BUTTON_TEXT.1) + 2.0 * p.px(BUTTON_PAD)
}

pub struct Look {
    pub fill: windows::UI::Color,
    pub ink: [u8; 3],
    pub glow: windows::UI::Color,
}

pub const fn plain() -> Look {
    Look { fill: white_at(28), ink: WHITE, glow: white_at(26) }
}

pub const fn main() -> Look {
    Look { fill: white_at(255), ink: INK, glow: windows::UI::Color { A: 23, R: 0, G: 0, B: 0 } }
}

const fn white_at(a: u8) -> windows::UI::Color {
    windows::UI::Color { A: a, R: 255, G: 255, B: 255 }
}

#[allow(clippy::too_many_arguments)]
pub fn button(p: &mut Painter, c: &ContainerVisual, label: &str, at: (f32, f32), least: f32, look: Look, action: Action, regions: &mut Vec<Region>) -> f32 {
    let (w, h) = (button_w(p, label).max(p.px(least)).round(), p.px(BUTTON_H).round());
    let (x, y) = (at.0.round(), at.1.round());
    let n0 = kids(c);
    p.rect(c, x, y, w, h, h / 2.0, look.fill);
    let glow = p.rect(c, x, y, w, h, h / 2.0, look.glow);
    hide(&glow);
    line(p, c, label, x + w / 2.0, y + h / 2.0, w, ink(BUTTON_TEXT.0, BUTTON_TEXT.1, 1.0).tint(look.ink).center());
    regions.push(Region { x, y, w, h, action, vis: group_since(c, n0), fill: glow });
    w
}

pub fn icon_button(p: &mut Painter, c: &ContainerVisual, (sym, size): (Sym, f32), (cx, cy): (f32, f32), filled: bool, action: Action, regions: &mut Vec<Region>) {
    let d = p.px(ICON).round();
    let (x, y) = ((cx - d / 2.0).round(), (cy - d / 2.0).round());
    let n0 = kids(c);
    if filled {
        p.rect(c, x, y, d, d, d / 2.0, white(28));
    }
    let glow = p.rect(c, x, y, d, d, d / 2.0, white(if filled { FILL } else { 31 }));
    hide(&glow);
    p.sym(c, sym, x + d / 2.0, y + d / 2.0, size, WHITE, 1.0);
    regions.push(Region { x, y, w: d, h: d, action, vis: group_since(c, n0), fill: glow });
}

pub fn track(p: &Painter, c: &ContainerVisual, x: f32, cy: f32, w: f32, tall: f32, part: f32) {
    let h = p.px(tall).round();
    let y = (cy - h / 2.0).round();
    p.rect(c, x, y, w, h, h / 2.0, white(TRACK));
    if part > 0.0 {
        p.rect(c, x, y, (w * part.clamp(0.0, 1.0)).max(h), h, h / 2.0, white(255));
    }
}
