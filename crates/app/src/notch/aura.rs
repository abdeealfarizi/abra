use super::body::{self, ONYX};
use super::views::rgb;
use crate::motion::{self, Move, SOFT};
use nacre_core::notch::glow::{self, Trio};
use nacre_ui::gfx::Gfx;
use windows::UI::Color;
use windows::UI::Composition::{CompositionColorBrush, CompositionColorGradientStop, CompositionStretch, Compositor, ContainerVisual, SpriteVisual};
use windows_core::Interface;
use windows_numerics::{Vector2, Vector3};

const DISC_PX: u32 = 256;
const SPREAD: f32 = 1.8;
const TINT_MS: u32 = 400;
const APPEAR_MS: u32 = 600;
const LEAVE_MS: u32 = 140;
const FOLLOW_MS: u32 = 500;
const SPARE: f32 = 24.0;
const GLASS_LIGHT: f32 = 0.75;
const DRIFT: [((f32, f32), f32, u32); 3] = [((130.0, -60.0), 1.15, 17_000), ((-150.0, -40.0), 1.2, 21_000), ((70.0, -90.0), 0.9, 25_000)];

#[derive(Clone, Copy, PartialEq)]
pub struct Room {
    pub x: f32,
    pub w: f32,
    pub h: f32,
    pub wide: bool,
}

struct Light {
    spot: ContainerVisual,
    disc: SpriteVisual,
    brush: CompositionColorBrush,
}

pub struct Aura {
    comp: Compositor,
    holder: ContainerVisual,
    lights: [Light; 3],
    veil: SpriteVisual,
    fade: SpriteVisual,
    edge: CompositionColorGradientStop,
    now: Option<(Trio, Room)>,
}

fn light(comp: &Compositor, gfx: &Gfx, parent: &ContainerVisual) -> windows_core::Result<Light> {
    let spot = comp.CreateContainerVisual()?;
    let disc = comp.CreateSpriteVisual()?;
    disc.SetAnchorPoint(Vector2 { X: 0.5, Y: 0.5 })?;
    let brush = comp.CreateColorBrushWithColor(rgb([0, 0, 0], 255))?;
    let shape = comp.CreateSurfaceBrushWithSurface(&gfx.surface_from_bgra(DISC_PX, DISC_PX, &glow::disc(DISC_PX))?)?;
    shape.SetStretch(CompositionStretch::Fill)?;
    let mask = comp.CreateMaskBrush()?;
    mask.SetSource(&brush)?;
    mask.SetMask(&shape)?;
    disc.SetBrush(&mask)?;
    spot.Children()?.InsertAtTop(&disc)?;
    parent.Children()?.InsertAtTop(&spot)?;
    Ok(Light { spot, disc, brush })
}

fn places(r: Room) -> [(f32, f32); 3] {
    if r.wide {
        [(120.0, -40.0), (r.w - 100.0, -40.0), (0.32 * r.w + 190.0, -40.0)]
    } else {
        [(80.0, 0.0), (r.w - 60.0, 0.0), (0.32 * r.w + 150.0, 65.0)]
    }
}

impl Aura {
    pub fn new(comp: &Compositor, gfx: &Gfx, clip: &ContainerVisual) -> windows_core::Result<Aura> {
        let holder = comp.CreateContainerVisual()?;
        holder.SetOpacity(0.0)?;
        holder.SetIsVisible(false)?;
        clip.Children()?.InsertAtBottom(&holder)?;
        let lights = [light(comp, gfx, &holder)?, light(comp, gfx, &holder)?, light(comp, gfx, &holder)?];
        let veil = comp.CreateSpriteVisual()?;
        veil.SetBrush(&comp.CreateColorBrushWithColor(rgb([0, 0, 0], 255))?)?;
        holder.Children()?.InsertAtTop(&veil)?;
        let fade = comp.CreateSpriteVisual()?;
        let grad = comp.CreateLinearGradientBrush()?;
        grad.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        grad.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        let dark = |a: u8| Color { A: a, R: ONYX.0, G: ONYX.1, B: ONYX.2 };
        let edge = comp.CreateColorGradientStopWithOffsetAndColor(0.8, dark(0))?;
        grad.ColorStops()?.Append(&comp.CreateColorGradientStopWithOffsetAndColor(0.0, dark(255))?)?;
        grad.ColorStops()?.Append(&edge)?;
        fade.SetBrush(&grad)?;
        holder.Children()?.InsertAtTop(&fade)?;
        Ok(Aura { comp: comp.clone(), holder, lights, veil, fade, edge, now: None })
    }

    pub fn show(&mut self, tint: Trio, room: Room, dpi: f32, springy: Option<(f32, u32)>) {
        if !crate::prefs::get().notch_glow {
            return self.rest();
        }
        if self.now == Some((tint, room)) {
            return;
        }
        let was = self.now.replace((tint, room));
        let _ = self.arrange(tint, room, was, dpi, springy);
    }

    fn arrange(&self, tint: Trio, room: Room, was: Option<(Trio, Room)>, dpi: f32, springy: Option<(f32, u32)>) -> windows_core::Result<()> {
        let still = crate::prefs::get().reduce_motion;
        let flat = Room { x: 0.0, w: room.w / dpi, h: room.h / dpi, wide: room.wide };
        let side = if room.wide { 380.0 } else { 300.0 } * SPREAD * dpi;
        for (i, l) in self.lights.iter().enumerate() {
            let (x, y) = places(flat)[i];
            let at = Vector3 { X: room.x + x * dpi, Y: room.h + y * dpi, Z: 0.0 };
            l.disc.SetSize(Vector2 { X: side, Y: side })?;
            l.disc.SetOpacity(if room.wide { 1.0 } else if i == 2 { 0.5 } else { 0.95 })?;
            if was.is_some() && !still {
                motion::vec3_by(&self.comp, &l.spot, "Offset", None, at, Move::new(FOLLOW_MS, 0, SOFT))?;
                motion::color(&self.comp, &l.brush, rgb(tint[i], 255), TINT_MS)?;
            } else {
                motion::stop(&l.spot, "Offset");
                motion::stop(&l.brush, "Color");
                l.spot.SetOffset(at)?;
                l.brush.SetColor(rgb(tint[i], 255))?;
            }
            if was.is_none() && !still {
                let ((dx, dy), grow, ms) = DRIFT[i];
                let one = Vector3 { X: 1.0, Y: 1.0, Z: 1.0 };
                motion::sway(&self.comp, &l.disc, "Offset", Vector3 { X: dx * dpi, Y: dy * dpi, Z: 0.0 }, Vector3::default(), ms)?;
                motion::sway(&self.comp, &l.disc, "Scale", Vector3 { X: grow, Y: grow, Z: 1.0 }, one, ms)?;
            }
        }
        let (spare, glide) = (SPARE * dpi, springy.filter(|_| was.is_some()));
        let (x, w) = (room.x - spare, room.w + 2.0 * spare);
        if was.map(|(_, r)| r) != Some(room) {
            super::fit(&self.comp, &self.veil, (x, 0.0, w, room.h + spare), glide);
            super::fit(&self.comp, &self.fade, (x, 0.0, w, room.h), glide);
            let edge = if room.wide { 0.46 } else { 0.8 };
            match glide {
                Some((ratio, period)) => super::spring(&self.comp, &self.edge.cast()?, "Offset", edge, ratio, period),
                None => {
                    motion::stop(&self.edge, "Offset");
                    self.edge.SetOffset(edge)?;
                }
            }
        }
        self.veil.SetOpacity(if room.wide { 0.36 } else { 0.34 })?;
        let black = body::is_black();
        self.fade.SetOpacity(if black { 1.0 } else { 0.0 })?;
        if was.is_none() {
            self.holder.SetIsVisible(true)?;
            motion::scalar_by(&self.comp, &self.holder, "Opacity", None, if black { 1.0 } else { GLASS_LIGHT }, Move::new(APPEAR_MS, 0, SOFT))?;
        }
        Ok(())
    }

    pub fn rest(&mut self) {
        if self.now.take().is_some() {
            let _ = motion::scalar_by(&self.comp, &self.holder, "Opacity", None, 0.0, Move::new(LEAVE_MS, 0, SOFT));
        }
    }

    pub fn park(&self) {
        if self.now.is_some() {
            return;
        }
        for l in &self.lights {
            motion::stop(&l.disc, "Offset");
            motion::stop(&l.disc, "Scale");
            let _ = l.disc.SetOffset(Vector3::default());
            let _ = l.disc.SetScale(Vector3 { X: 1.0, Y: 1.0, Z: 1.0 });
        }
        let _ = self.holder.SetIsVisible(false);
    }
}
