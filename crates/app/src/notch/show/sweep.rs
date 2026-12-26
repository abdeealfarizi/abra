use super::spot;
use crate::motion::{self, Move, SOFT};
use crate::notch::draw::{white, Painter};
use crate::notch::views::ink;
use nacre_core::notch::verse;
use windows::UI::Composition::{CompositionColorGradientStop, Compositor, ContainerVisual, SpriteVisual};
use windows_numerics::Vector2;

const EDGE: f32 = 0.24;
const DIM: u8 = 107;
const LINEAR: (f32, f32, f32, f32) = (0.0, 0.0, 1.0, 1.0);
const RISE_MS: i64 = 420;

pub struct Word {
    pub v: SpriteVisual,
    lit: CompositionColorGradientStop,
    dim: CompositionColorGradientStop,
    y: f32,
}

impl Word {
    pub fn new(p: &mut Painter, parent: &ContainerVisual, text: &str, (size, weight): (f32, i32), at: (f32, f32)) -> Option<Word> {
        let bmp = p.letters(text, size, weight)?;
        let surface = p.gfx.surface_from_bgra(bmp.w, bmp.h, &bmp.bgra).ok()?;
        let go = || -> windows_core::Result<Word> {
            let ink = p.comp.CreateLinearGradientBrush()?;
            let (a, b) = if verse::rtl(text) { (1.0, 0.0) } else { (0.0, 1.0) };
            ink.SetStartPoint(Vector2 { X: a, Y: 0.0 })?;
            ink.SetEndPoint(Vector2 { X: b, Y: 0.0 })?;
            let lit = p.comp.CreateColorGradientStopWithOffsetAndColor(-EDGE, white(255))?;
            let dim = p.comp.CreateColorGradientStopWithOffsetAndColor(0.0, white(DIM))?;
            ink.ColorStops()?.Append(&lit)?;
            ink.ColorStops()?.Append(&dim)?;
            let brush = p.comp.CreateMaskBrush()?;
            brush.SetSource(&ink)?;
            brush.SetMask(&p.comp.CreateSurfaceBrushWithSurface(&surface)?)?;
            let v = p.comp.CreateSpriteVisual()?;
            v.SetBrush(&brush)?;
            v.SetSize(Vector2 { X: bmp.w as f32, Y: bmp.h as f32 })?;
            let y = at.1.round();
            v.SetOffset(spot(at.0.round(), y))?;
            parent.Children()?.InsertAtTop(&v)?;
            Ok(Word { v, lit, dim, y })
        };
        go().ok()
    }

    pub fn rest(&self, sung: bool, rise: f32) {
        let done = if sung { 1.0 } else { 0.0 };
        for (stop, from) in [(&self.lit, -EDGE), (&self.dim, 0.0)] {
            motion::stop(stop, "Offset");
            let _ = stop.SetOffset(from + (1.0 + EDGE) * done);
        }
        motion::stop(&self.v, "Offset.Y");
        if let Ok(o) = self.v.Offset() {
            let _ = self.v.SetOffset(spot(o.X, self.y - if sung { rise } else { 0.0 }));
        }
    }

    pub fn run(&self, comp: &Compositor, (from, to): (i64, i64), pos: i64, playing: bool, rise: f32) {
        if pos >= to || crate::prefs::get().reduce_motion {
            return self.rest(true, rise);
        }
        let span = (to - from).max(1);
        let part = ((pos - from) as f32 / span as f32).clamp(0.0, 1.0);
        let wait = (from - pos).max(0) as u32;
        let ms = (to - pos.max(from)).max(1) as u32;
        let lifted = part > 0.0;
        self.rest(false, rise);
        for (stop, base) in [(&self.lit, -EDGE), (&self.dim, 0.0)] {
            let now = base + (1.0 + EDGE) * part;
            let _ = stop.SetOffset(now);
            if playing {
                let _ = motion::scalar_by(comp, stop, "Offset", Some(now), base + 1.0 + EDGE, Move::new(ms, wait, LINEAR));
            }
        }
        if playing && !lifted {
            let _ = motion::scalar_by(comp, &self.v, "Offset.Y", Some(self.y), self.y - rise, Move::new(span.clamp(180, RISE_MS) as u32, wait, SOFT));
        } else if lifted {
            if let Ok(o) = self.v.Offset() {
                let _ = self.v.SetOffset(spot(o.X, self.y - rise));
            }
        }
    }
}

pub fn single(p: &mut Painter, parent: &ContainerVisual, (shown, spans): (&str, &[(i64, i64)]), (x, cy): (f32, f32), size: f32, pos: i64, playing: bool) -> Option<ContainerVisual> {
    let c = p.comp.CreateContainerVisual().ok()?;
    parent.Children().and_then(|k| k.InsertAtTop(&c)).ok()?;
    let top = cy - p.px(size) * 0.65;
    if spans.is_empty() || verse::rtl(shown) {
        let i = ink(size, 600, 1.0);
        p.text(&c, shown, x, top, i.size, i.weight, i.rgb, i.alpha, i.side, 4096.0);
        return Some(c);
    }
    let mut at = x;
    let space = p.measure("n n", size, 600) - 2.0 * p.measure("n", size, 600);
    for (i, word) in shown.split_whitespace().enumerate() {
        let span = spans.get(i).copied().unwrap_or((0, 1));
        let w = p.measure(word, size, 600);
        if let Some(v) = Word::new(p, &c, word, (size, 600), (at, top)) {
            v.run(&p.comp, span, pos, playing, 0.0);
        }
        at += w + space;
    }
    Some(c)
}
