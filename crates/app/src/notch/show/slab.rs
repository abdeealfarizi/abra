use super::{button, button_w, main, plain, Look, Patch, Show, BUTTON_H};
use crate::motion::{self, Move, SOFT};
use crate::notch::draw::{clip, Painter};
use crate::notch::views::{ink, line, rgb, Action, Data, DownloadView, Frame, BLUE, GREEN};
use crate::prefs::tr;
use nacre_core::i18n::Lang;
use nacre_core::notch::scene::RADIUS;
use nacre_core::notch::typeset;
use nacre_core::quick::When;
use nacre_core::symbols::Sym;
use windows::UI::Color;
use windows::UI::Composition::ContainerVisual;
use windows_numerics::{Vector2, Vector3};

const LEFT: f32 = 22.0;
const RIGHT: f32 = 20.0;
const BOTTOM: f32 = 18.0;
const GAP: f32 = 16.0;
const BIG: f32 = 54.0;
const NOW: f32 = 30.0;
const UNIT: f32 = 22.0;
const NAME: f32 = 16.0;
const SUB: f32 = 12.5;
const SUB_LINE: f32 = 16.5;
const NAME_LINE: f32 = 20.0;
const REST: f32 = 3.0;
const RISE: (f32, f32) = (0.55, 0.34);
const EDGE: f32 = 2.0;
const EDGE_TINT: [u8; 3] = [140, 198, 255];
const DEEP_GREEN: [u8; 3] = [4, 33, 12];
const FLOW_MS: u32 = 500;
const STEADY: (f32, f32, f32, f32) = (0.0, 0.0, 1.0, 1.0);

struct Big<'a> {
    text: &'a str,
    size: f32,
    unit: &'a str,
}

fn number(p: &mut Painter, c: &ContainerVisual, f: Frame, big: &Big) -> f32 {
    let x = f.x0 + p.px(LEFT);
    let foot = f.h - p.px(BOTTOM);
    if big.text.is_empty() {
        p.sym(c, Sym::ArrowDown, x + p.px(BIG * 0.4), foot - p.px(BIG * 0.42), BIG * 0.8, crate::notch::draw::WHITE, 1.0);
        return x + p.px(BIG * 0.8);
    }
    let w = line(p, c, big.text, x, foot - p.px(big.size * 0.5), f.w, ink(big.size, 700, 1.0));
    if big.unit.is_empty() {
        return x + w;
    }
    let at = x + w + p.px(5.0);
    at + line(p, c, big.unit, at, foot - p.px(UNIT * 0.72), f.w, ink(UNIT, 700, 1.0))
}

fn words(p: &mut Painter, c: &ContainerVisual, f: Frame, from: f32, to: f32, name: &str, sub: &str) {
    let room = to - from;
    let lines = match sub.split_once(", ") {
        Some((a, b)) if p.measure(sub, SUB, 500) > room => vec![a.to_string(), b.to_string()],
        _ => typeset::wrap(sub, room, 2, |s| p.measure(s, SUB, 500)),
    };
    let foot = f.h - p.px(BOTTOM + REST);
    for (i, l) in lines.iter().rev().enumerate() {
        line(p, c, l, from, foot - p.px(SUB_LINE * (i as f32 + 0.5)), room, ink(SUB, 500, 0.72));
    }
    line(p, c, name, from, foot - p.px(SUB_LINE * lines.len() as f32 + NAME_LINE * 0.5), room, ink(NAME, 700, 1.0));
}

struct Water {
    slide: ContainerVisual,
    part: f32,
}

impl Water {
    fn new(p: &Painter, c: &ContainerVisual, f: Frame) -> windows_core::Result<Water> {
        let slide = p.comp.CreateContainerVisual()?;
        let shade = |stops: &[(f32, Color)]| -> windows_core::Result<_> {
            let b = p.comp.CreateLinearGradientBrush()?;
            b.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            b.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
            for (at, c) in stops {
                b.ColorStops()?.Append(&p.comp.CreateColorGradientStopWithOffsetAndColor(*at, *c)?)?;
            }
            Ok(b)
        };
        let fill = p.comp.CreateSpriteVisual()?;
        fill.SetBrush(&shade(&[(0.0, rgb(BLUE, 0)), (RISE.0, rgb(BLUE, 140)), (1.0, rgb(BLUE, 230))])?)?;
        fill.SetSize(Vector2 { X: f.w, Y: f.h })?;
        slide.Children()?.InsertAtTop(&fill)?;
        let edge = p.comp.CreateSpriteVisual()?;
        let (w, y) = (p.px(EDGE).round().max(1.0), (f.h * RISE.1).round());
        edge.SetBrush(&shade(&[(0.0, rgb(EDGE_TINT, 0)), (1.0, rgb(EDGE_TINT, 255))])?)?;
        edge.SetSize(Vector2 { X: w, Y: f.h - y })?;
        edge.SetOffset(Vector3 { X: f.w - w, Y: y, Z: 0.0 })?;
        slide.Children()?.InsertAtTop(&edge)?;
        let basin = p.comp.CreateContainerVisual()?;
        let brim = if crate::prefs::get().notch_island { 0.0 } else { p.px(RADIUS) };
        basin.SetClip(&clip(&p.comp, f.w, f.h + brim, p.px(RADIUS))?)?;
        basin.SetOffset(Vector3 { X: f.x0, Y: -brim, Z: 0.0 })?;
        c.Children()?.InsertAtTop(&basin)?;
        basin.Children()?.InsertAtTop(&slide)?;
        slide.SetOffset(Vector3 { X: -f.w, Y: brim, Z: 0.0 })?;
        Ok(Water { slide, part: 0.0 })
    }

    fn rise(&mut self, p: &Painter, f: Frame, part: f32, first: bool) {
        if self.part == part {
            return;
        }
        self.part = part;
        let to = (f.w * (part.clamp(0.0, 1.0) - 1.0)).round();
        let by = if first { Move::new(FLOW_MS, 0, SOFT) } else { Move::new(FLOW_MS, 0, STEADY) };
        let _ = motion::scalar_by(&p.comp, &self.slide, "Offset.X", None, to, by);
    }
}

pub struct Load {
    fill: Patch,
    face: Patch,
    water: Option<Water>,
}

impl Load {
    pub fn new(p: &mut Painter, root: &ContainerVisual) -> windows_core::Result<Load> {
        Ok(Load { fill: Patch::new(&p.comp, root)?, face: Patch::new(&p.comp, root)?, water: None })
    }

    fn face(&mut self, p: &mut Painter, f: Frame, v: &DownloadView) {
        let key = format!("{}|{}|{}|{}|{}", v.name, v.big.0, v.detail, v.done, v.up);
        self.face.draw(p, key, |p, c, regions| {
            let from = number(p, c, f, &Big { text: &v.big.0, size: BIG, unit: v.big.1 }) + p.px(GAP);
            let mut to = f.x0 + f.w - p.px(RIGHT);
            if !v.up {
                let (label, look, act) = if v.done { (tr("Buka"), main(), Action::DownloadFile) } else { (tr("Buka folder"), plain(), Action::DownloadOpen) };
                to -= button_w(p, label).round();
                button(p, c, label, (to, f.h - p.px(BOTTOM + BUTTON_H)), 0.0, look, act, regions);
                to -= p.px(GAP);
            }
            words(p, c, f, from, to, &v.name, &v.detail);
        });
    }
}

impl Show for Load {
    fn sync(&mut self, p: &mut Painter, d: &Data, f: Frame) {
        let Some(v) = &d.download else { return };
        if let Some(part) = v.frac {
            let first = self.water.is_none();
            if first {
                self.water = Water::new(p, &self.fill.c, f).ok();
            }
            if let Some(w) = self.water.as_mut() {
                w.rise(p, f, part, first);
            }
        }
        self.face(p, f, v);
    }

    fn parts(&self) -> Vec<&Patch> {
        vec![&self.face]
    }
}

pub struct Meet {
    face: Patch,
}

impl Meet {
    pub fn new(p: &mut Painter, root: &ContainerVisual) -> windows_core::Result<Meet> {
        Ok(Meet { face: Patch::new(&p.comp, root)? })
    }
}

const fn join() -> Look {
    Look { fill: Color { A: 255, R: GREEN[0], G: GREEN[1], B: GREEN[2] }, ink: DEEP_GREEN, glow: Color { A: 38, R: 255, G: 255, B: 255 } }
}

impl Show for Meet {
    fn sync(&mut self, p: &mut Painter, d: &Data, f: Frame) {
        let Some(m) = &d.meeting else { return };
        self.face.draw(p, format!("{}|{:?}|{}|{}", m.title, m.when, m.span, m.link), |p, c, regions| {
            let unit = if crate::prefs::get().lang == Lang::Id { "mnt" } else { "min" };
            let left = match m.when {
                When::Soon(n) if n > 0 => Some(n.to_string()),
                _ => None,
            };
            let big = match &left {
                Some(n) => Big { text: n, size: BIG, unit },
                None => Big { text: tr("Sekarang"), size: NOW, unit: "" },
            };
            let from = number(p, c, f, &big) + p.px(GAP);
            let mut to = f.x0 + f.w - p.px(RIGHT);
            if m.link {
                to -= button_w(p, tr("Gabung")).round();
                button(p, c, tr("Gabung"), (to, f.h - p.px(BOTTOM + BUTTON_H)), 0.0, join(), Action::MeetingJoin, regions);
                to -= p.px(GAP);
            }
            words(p, c, f, from, to, &m.title, &m.span);
        });
    }

    fn parts(&self) -> Vec<&Patch> {
        vec![&self.face]
    }
}
