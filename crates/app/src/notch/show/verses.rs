use super::sweep::Word;
use super::{flat, spot};
use crate::motion::{self, Move, SOFT};
use crate::notch::draw::{white, Painter};
use nacre_core::notch::lyrics::Lyrics;
use nacre_core::notch::soften::soften;
use nacre_core::notch::verse::{self, Piece, ROW, SIZE};
use nacre_platform::icons::Bitmap;
use std::collections::HashMap;
use std::time::Instant;
use windows::UI::Composition::{ContainerVisual, SpriteVisual, Visual};
use windows_core::Interface;
use windows_numerics::Vector2;

const WEIGHT: i32 = 750;
const LEAD: f32 = 10.0;
const SOFTLY: [f32; 2] = [1.25, 2.75];
const GLIDE: (f32, f32, f32, f32) = (0.3, 0.05, 0.12, 1.0);
const FADE_MS: u32 = 400;
const SCROLL_MS: u32 = 220;
const DRIFT_MS: i64 = 400;
const RISE: f32 = 1.5;
const HOVERED: f32 = 0.72;
const PEEKED: f32 = 0.62;
const LOOSE: f32 = 0.85;
const RESTING: f32 = 0.35;
const NEAR: f32 = 48.0;
const KEEP: usize = 10;
const DOT: f32 = 9.0;
const DOT_GAP: f32 = 7.0;
const BREATH: (f32, u32) = (1.18, 1700);
const FADE_IN: f32 = 0.18;
const FADE_OUT: f32 = 0.66;
const NOTCH_PT: f32 = 46.0;

#[derive(Clone, Copy, PartialEq)]
struct Want {
    y: f32,
    scale: f32,
    opacity: f32,
    mix: [f32; 3],
    sung: Option<bool>,
}

struct Drawn {
    c: ContainerVisual,
    sharp: ContainerVisual,
    words: Vec<(Word, usize)>,
    soft: Vec<SpriteVisual>,
    dots: Vec<SpriteVisual>,
    want: Option<Want>,
}

pub struct Verses {
    view: ContainerVisual,
    area: (f32, f32, f32, f32),
    pieces: Vec<Vec<Piece>>,
    drawn: Vec<Option<Drawn>>,
    tops: Vec<f32>,
    active: Option<usize>,
    lit: Option<usize>,
    synced: bool,
    run: Option<(i64, Instant, bool)>,
    scroll: f32,
}

fn mix(blur: f32) -> [f32; 3] {
    match blur {
        b if b <= 0.0 => [1.0, 0.0, 0.0],
        b if b <= SOFTLY[0] => [0.0, 1.0, 0.0],
        b if b <= 2.0 => [0.0, 0.5, 0.5],
        _ => [0.0, 0.0, 1.0],
    }
}

fn stamp(into: &mut Bitmap, b: &Bitmap, x: i32, y: i32) {
    for (row, line) in b.bgra.chunks_exact((b.w * 4) as usize).enumerate() {
        let ty = y + row as i32;
        if ty < 0 || ty >= into.h as i32 {
            continue;
        }
        for (col, px) in line.as_chunks::<4>().0.iter().enumerate() {
            let tx = x + col as i32;
            if tx < 0 || tx >= into.w as i32 {
                continue;
            }
            let at = ((ty as u32 * into.w + tx as u32) * 4) as usize;
            if let Some(d) = into.bgra.get_mut(at..at + 4) {
                d.iter_mut().zip(px).for_each(|(d, s)| *d = (*d).max(*s));
            }
        }
    }
}

impl Verses {
    pub fn new(p: &Painter, parent: &ContainerVisual, l: &Lyrics, area: (f32, f32, f32, f32)) -> windows_core::Result<Verses> {
        let area = (area.0.round(), area.1.round(), area.2.round(), area.3.round());
        let lead = p.px(LEAD).round();
        let size = Vector2 { X: area.2 + 2.0 * lead, Y: area.3 };
        let view = p.comp.CreateContainerVisual()?;
        view.SetSize(size)?;
        let film = p.comp.CreateVisualSurface()?;
        film.SetSourceVisual(&view)?;
        film.SetSourceSize(size)?;
        let shade = p.comp.CreateLinearGradientBrush()?;
        shade.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        shade.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        for (at, a) in [(0.0, 0), (FADE_IN, 255), (FADE_OUT, 255), (1.0, 0)] {
            shade.ColorStops()?.Append(&p.comp.CreateColorGradientStopWithOffsetAndColor(at, white(a))?)?;
        }
        let brush = p.comp.CreateMaskBrush()?;
        brush.SetSource(&p.comp.CreateSurfaceBrushWithSurface(&film)?)?;
        brush.SetMask(&shade)?;
        let shell = p.comp.CreateSpriteVisual()?;
        shell.SetSize(size)?;
        shell.SetOffset(spot(area.0 - lead, area.1))?;
        shell.SetBrush(&brush)?;
        parent.Children()?.InsertAtTop(&shell)?;

        let known = std::cell::RefCell::new(HashMap::<String, f32>::new());
        let measure = |s: &str| {
            let hit = known.borrow().get(s).copied();
            hit.unwrap_or_else(|| {
                let w = p.measure(s, SIZE, WEIGHT);
                known.borrow_mut().insert(s.to_string(), w);
                w
            })
        };
        let pieces: Vec<Vec<Piece>> = l.lines.iter().map(|line| verse::pieces(&line.text, area.2, measure)).collect();
        let drawn = pieces.iter().map(|_| None).collect();
        Ok(Verses { view, area, pieces, drawn, tops: Vec::new(), active: None, lit: None, synced: l.synced, run: None, scroll: 0.0 })
    }

    pub fn area(&self) -> (f32, f32, f32, f32) {
        self.area
    }

    fn rows(&self, i: usize) -> f32 {
        self.pieces.get(i).and_then(|l| l.last()).map_or(1.0, |last| last.row as f32 + 1.0)
    }

    fn heights(&self) -> Vec<f32> {
        (0..self.pieces.len()).map(|i| self.rows(i) * ROW).collect()
    }

    pub fn line_at(&self, x: f32, y: f32) -> Option<usize> {
        let (l, t, w, h) = self.area;
        if x < l || x >= l + w || y < t || y >= t + h {
            return None;
        }
        let per = if self.tops.is_empty() { return None } else { self.per() };
        self.tops.iter().enumerate().position(|(i, top)| {
            let at = t + top;
            y >= at - per * 4.0 && y < at + self.rows(i) * ROW * per + per * 4.0
        })
    }

    fn per(&self) -> f32 {
        self.area.3 / nacre_core::notch::scene::LYRICS_H
    }

    fn draw(&self, p: &mut Painter, i: usize) -> windows_core::Result<Drawn> {
        let list = self.pieces.get(i).map(Vec::as_slice).unwrap_or_default();
        let (c, sharp) = (p.comp.CreateContainerVisual()?, p.comp.CreateContainerVisual()?);
        let (lead, row, h) = (p.px(LEAD).round(), p.px(ROW), self.rows(i) * p.px(ROW));
        let size = Vector2 { X: self.area.2 + 2.0 * lead, Y: h };
        c.SetSize(size)?;
        let from_right = list.first().is_some_and(|x| verse::rtl(&x.text));
        c.SetCenterPoint(spot(if from_right { lead + self.area.2 } else { lead }, h / 2.0))?;
        self.view.Children()?.InsertAtTop(&c)?;
        let mut out = Drawn { c, sharp, words: Vec::new(), soft: Vec::new(), dots: Vec::new(), want: None };
        if list.is_empty() {
            let d = p.px(DOT).round();
            for k in 0..3 {
                let x = lead + k as f32 * (d + p.px(DOT_GAP)).round();
                if let Some(v) = p.rect(&out.sharp, x, ((h - d) / 2.0).round(), d, d, d / 2.0, white(255)) {
                    v.SetCenterPoint(spot(d / 2.0, d / 2.0))?;
                    out.dots.push(v);
                }
            }
            out.c.Children()?.InsertAtTop(&out.sharp)?;
            return Ok(out);
        }
        let mut whole = Bitmap { w: size.X as u32, h: (h + 2.0 * lead) as u32, bgra: vec![0; size.X as usize * (h + 2.0 * lead) as usize * 4] };
        for (k, one) in list.iter().enumerate() {
            let Some(b) = p.letters(&one.text, SIZE, WEIGHT) else { continue };
            let x = if from_right { lead + self.area.2 - one.x - one.w } else { lead + one.x };
            let y = one.row as f32 * row + (row - b.h as f32) / 2.0;
            stamp(&mut whole, &b, x.round() as i32, (y + lead).round() as i32);
            if let Some(w) = Word::new(p, &out.sharp, &one.text, (SIZE, WEIGHT), (x, y)) {
                out.words.push((w, k));
            }
        }
        let still = crate::prefs::get().reduce_motion;
        for r in SOFTLY {
            let b = if still { whole.bgra.clone() } else { soften(&whole.bgra, whole.w, whole.h, p.px(r)) };
            let s = p.gfx.surface_from_bgra(whole.w, whole.h, &b)?;
            if let Some(v) = p.place(&out.c, &s, 0.0, -lead, whole.w as f32, whole.h as f32, 0.0) {
                out.soft.push(v);
            }
        }
        out.c.Children()?.InsertAtTop(&out.sharp)?;
        Ok(out)
    }

    fn want(&self, i: usize) -> Want {
        let y = self.tops.get(i).copied().unwrap_or(0.0);
        let (now, dots) = (self.active == Some(i), self.pieces.get(i).is_none_or(|l| l.is_empty()));
        let sung = if now && self.synced { None } else { Some(true) };
        if dots {
            return Want { y, scale: 1.0, opacity: if now { 1.0 } else { RESTING }, mix: mix(0.0), sung: None };
        }
        if !self.synced || self.scroll != 0.0 {
            let opacity = if !self.synced { LOOSE } else if now { 1.0 } else { PEEKED };
            return Want { y, scale: 1.0, opacity, mix: mix(0.0), sung };
        }
        let away = self.active.map_or(i as i32 + 1, |a| i as i32 - a as i32);
        let pose = verse::pose(away);
        if self.lit == Some(i) && !now {
            return Want { y, scale: pose.scale, opacity: HOVERED, mix: mix(0.0), sung };
        }
        Want { y, scale: pose.scale, opacity: pose.opacity, mix: mix(pose.blur), sung }
    }

    fn arrange(&mut self, p: &mut Painter, by: Option<(u32, bool)>) {
        let tops = verse::tops(&self.heights(), self.active.unwrap_or(0));
        let before = std::mem::replace(&mut self.tops, tops.iter().map(|t| ((t + self.scroll) * p.dpi).round()).collect());
        let (h, near) = (self.area.3, p.px(NEAR));
        for i in 0..self.pieces.len() {
            let (top, tall) = (self.tops.get(i).copied().unwrap_or(0.0), self.rows(i) * p.px(ROW));
            let old = before.get(i).copied().unwrap_or(top);
            let seen = |y: f32| y + tall > -near && y < h + near;
            let shown = seen(top) || (by.is_some() && seen(old));
            if !shown {
                let far = self.active.map_or(i, |a| a.abs_diff(i)) > KEEP;
                if let Some(d) = self.drawn.get_mut(i).filter(|_| far).and_then(Option::take) {
                    let _ = self.view.Children().and_then(|k| k.Remove(&d.c));
                    continue;
                }
            }
            if shown && self.drawn.get(i).is_some_and(Option::is_none) {
                let made = self.draw(p, i).ok();
                if let Some(d) = &made {
                    let _ = d.c.SetOffset(spot(0.0, old));
                }
                if let Some(slot) = self.drawn.get_mut(i) {
                    *slot = made;
                }
            }
            let want = self.want(i);
            let away = self.active.map_or(0, |a| i as i32 - a as i32);
            if let Some(d) = self.drawn.get_mut(i).and_then(Option::as_mut) {
                settle(p, d, want, by, away);
            }
        }
    }

    pub fn sync(&mut self, p: &mut Painter, l: &Lyrics, pos: i64, playing: bool, mouse: Option<(f32, f32)>) {
        let first = self.tops.is_empty();
        let active = l.index_at(pos);
        let moved = active != self.active;
        self.active = active;
        self.lit = mouse.and_then(|(x, y)| self.line_at(x, y)).filter(|_| self.synced);
        self.arrange(p, if first { None } else if moved { Some((verse::MOVE_MS, true)) } else { Some((FADE_MS, false)) });
        let guess = self.run.map(|(at, when, on)| (at + if on { when.elapsed().as_millis() as i64 } else { 0 }, on));
        let stale = guess.is_none_or(|(at, on)| on != playing || (at - pos).abs() > DRIFT_MS);
        if moved || stale || first {
            self.run = Some((pos, Instant::now(), playing));
            self.sing(p, l, pos, playing);
        }
    }

    fn sing(&mut self, p: &Painter, l: &Lyrics, pos: i64, playing: bool) {
        let Some(i) = self.active else { return };
        let rise = p.px(RISE).round();
        let times = verse::timed(self.pieces.get(i).map(Vec::as_slice).unwrap_or_default(), &verse::spans(l, i));
        let Some(d) = self.drawn.get(i).and_then(Option::as_ref) else { return };
        for (w, k) in &d.words {
            match times.get(*k) {
                Some(span) => w.run(&p.comp, *span, pos, playing, rise),
                None => w.rest(true, 0.0),
            }
        }
        for (k, v) in d.dots.iter().enumerate() {
            if playing && !crate::prefs::get().reduce_motion {
                let _ = motion::sway(&p.comp, v, "Scale", flat(BREATH.0), flat(1.0 + 0.04 * k as f32), BREATH.1);
            } else {
                motion::stop(v, "Scale");
                let _ = v.SetScale(flat(1.0));
            }
        }
    }

    pub fn peek(&mut self, p: &mut Painter, notches: f32) {
        let heights = self.heights();
        let tops = verse::tops(&heights, self.active.unwrap_or(0));
        let (Some(top), Some(end)) = (tops.first(), tops.last().zip(heights.last()).map(|(t, h)| t + h)) else { return };
        let (up, down) = (verse::ANCHOR - top, (self.area.3 / p.dpi * 0.5 - end).min(0.0));
        self.scroll = (self.scroll + notches * NOTCH_PT).clamp(down, up.max(0.0));
        self.arrange(p, Some((SCROLL_MS, false)));
    }

    pub fn settle(&mut self, p: &mut Painter) {
        if self.synced && self.scroll != 0.0 {
            self.scroll = 0.0;
            self.arrange(p, Some((verse::MOVE_MS, true)));
        }
    }
}

fn settle(p: &Painter, d: &mut Drawn, want: Want, by: Option<(u32, bool)>, away: i32) {
    if d.want == Some(want) {
        return;
    }
    let was = d.want.replace(want);
    if let Some(sung) = want.sung.filter(|_| was.is_none_or(|w| w.sung != want.sung)) {
        d.words.iter().for_each(|(w, _)| w.rest(sung, 0.0));
    }
    if was.is_some() && want.opacity < 1.0 {
        for v in &d.dots {
            motion::stop(v, "Scale");
            let _ = v.SetScale(flat(1.0));
        }
    }
    let layers = || std::iter::once(d.sharp.cast::<Visual>()).chain(d.soft.iter().map(|s| s.cast::<Visual>())).flatten().zip(want.mix);
    let Some((ms, chained)) = by.filter(|_| was.is_some() || d.c.Offset().is_ok_and(|o| o.Y != want.y)) else {
        let _ = d.c.SetOffset(spot(0.0, want.y));
        let _ = d.c.SetScale(flat(want.scale));
        let _ = d.c.SetOpacity(want.opacity);
        layers().for_each(|(v, a)| drop(v.SetOpacity(a)));
        return;
    };
    let delay = if chained { verse::pose(away.max(0)).delay } else { 0 };
    let go = Move::new(ms, delay, if chained { GLIDE } else { SOFT });
    let fade = Move::new(FADE_MS.min(ms), delay, SOFT);
    if was.is_none_or(|w| w.y != want.y) {
        let _ = motion::scalar_by(&p.comp, &d.c, "Offset.Y", None, want.y, go);
    }
    if was.is_none_or(|w| w.scale != want.scale) {
        let _ = motion::vec3_by(&p.comp, &d.c, "Scale", None, flat(want.scale), go);
    }
    let _ = motion::scalar_by(&p.comp, &d.c, "Opacity", None, want.opacity, fade);
    layers().for_each(|(v, a)| drop(motion::scalar_by(&p.comp, &v, "Opacity", None, a, fade)));
}
