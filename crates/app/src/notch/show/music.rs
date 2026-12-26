use super::verses::Verses;
use super::{flat, icon_button, spot, track, Patch, Show, ICON};
use crate::motion::{self, Move, LIVELY, SOFT};
use crate::notch::draw::{white, Painter, WHITE};
use crate::notch::grab::Grab;
use crate::notch::views::{ink, line, within, Action, Data, Frame, Region, SECOND};
use crate::prefs::tr;
use nacre_core::notch::scene::{panel_size, Rect, Scene, LYRICS_H};
use nacre_core::symbols::Sym;
use windows::UI::Color;
use windows::UI::Composition::ContainerVisual;
use windows_core::Interface;
use windows_numerics::{Vector2, Vector3};

const EDGE: f32 = 18.0;
const ART: f32 = 150.0;
const ART_ROUND: f32 = 14.0;
const PAUSED: f32 = 0.88;
const PRESSED: f32 = 0.95;
const LYRICS: (f32, f32, f32) = (192.0, 10.0, LYRICS_H);
const KEYS: f32 = 186.0;
const KEYS_Y: f32 = 197.0;
const KEY_STEP: f32 = 40.0;
const THIN: f32 = 5.0;
const THICK: f32 = 11.0;
const TIMES: f32 = 11.5;
const SILENT: &str = "\u{1}";
const ZONE_TIME: usize = 1;
const ZONE_LINE: usize = 2;

pub struct Music {
    art: Patch,
    names: Patch,
    keys: Patch,
    time: Patch,
    words: Patch,
    verses: Option<Verses>,
    rect: Rect,
    bar: Rect,
    size: f32,
    thick: bool,
}

pub fn clock(ms: i64) -> String {
    let s = (ms.max(0) + 500) / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

impl Music {
    pub fn new(p: &mut Painter, root: &ContainerVisual, d: &Data, f: Frame) -> windows_core::Result<Music> {
        let words = Patch::new(&p.comp, root)?;
        let (art, names, keys, time) = (Patch::new(&p.comp, root)?, Patch::new(&p.comp, root)?, Patch::new(&p.comp, root)?, Patch::new(&p.comp, root)?);
        let roomy = f.w > p.px(panel_size(Scene::Music, false, 0).0) + 1.0;
        let verses = d.lyrics.lines.filter(|_| roomy).and_then(|l| {
            let area = (f.x0 + p.px(LYRICS.0), p.px(LYRICS.1), f.w - p.px(LYRICS.0 + EDGE), p.px(LYRICS.2));
            Verses::new(p, &words.c, l, area).ok()
        });
        let side = p.px(ART).round();
        let rect = ((f.x0 + p.px(EDGE)).round(), p.px(EDGE).round(), side, side);
        art.c.SetSize(Vector2 { X: side, Y: side })?;
        art.c.SetOffset(spot(rect.0, rect.1))?;
        art.c.SetCenterPoint(spot(side / 2.0, side / 2.0))?;
        Ok(Music { art, names, keys, time, words, verses, rect, bar: Rect::default(), size: 0.0, thick: false })
    }

    fn picture(&mut self, p: &mut Painter, d: &Data) {
        let Some(m) = &d.media else { return };
        let (side, at) = (self.rect.2, self.rect);
        let art = m.art.cloned();
        self.art.draw(p, format!("{:?}", art.as_ref().map(|a| a.as_raw())), |p, c, regions| {
            let _ = shade(p, c, side);
            match &art {
                Some(a) => {
                    let (w, h) = within(a, side, side);
                    p.rect(c, 0.0, 0.0, side, side, p.px(ART_ROUND), white(20));
                    let round = if w >= side && h >= side { p.px(ART_ROUND) } else { 0.0 };
                    p.image(c, a, ((side - w) / 2.0).round(), ((side - h) / 2.0).round(), w, h, round);
                }
                None => {
                    p.rect(c, 0.0, 0.0, side, side, p.px(ART_ROUND), white(36));
                    p.sym(c, Sym::Note, side / 2.0, side / 2.0, 56.0, WHITE, 0.8);
                }
            }
            regions.push(Region { x: at.0, y: at.1, w: side, h: side, action: Action::Cover, vis: None, fill: None });
        });
        let size = if matches!(d.grab, Some(Grab::Press(Action::Cover))) { PRESSED } else { 1.0 } * if m.playing { 1.0 } else { PAUSED };
        if size != self.size {
            let first = self.size == 0.0;
            self.size = size;
            if first {
                let _ = self.art.c.SetScale(flat(size));
            } else {
                let _ = motion::vec3_by(&p.comp, &self.art.c, "Scale", None, flat(size), Move::new(450, 0, LIVELY));
            }
        }
    }

    fn silence(&mut self, p: &mut Painter, f: Frame) {
        let at = self.rect;
        self.art.draw(p, SILENT.into(), |p, c, _| {
            p.rect(c, 0.0, 0.0, at.2, at.2, p.px(ART_ROUND), white(28));
            p.sym(c, Sym::Note, at.2 / 2.0, at.2 / 2.0, 56.0, WHITE, 0.5);
        });
        self.names.draw(p, SILENT.into(), |p, c, _| {
            let x = at.0 + at.2 + p.px(20.0);
            line(p, c, tr("Tidak Diputar"), x, at.1 + at.3 / 2.0, f.x0 + f.w - p.px(EDGE) - x, ink(17.0, 650, 1.0));
        });
        for patch in [&mut self.keys, &mut self.time] {
            patch.draw(p, SILENT.into(), |_, _, _| {});
        }
        self.bar = Rect::default();
    }

    fn timeline(&mut self, p: &mut Painter, d: &Data, f: Frame) {
        let Some(m) = &d.media else { return };
        let (left, cy) = if self.verses.is_some() { (f.x0 + p.px(KEYS + 3.0 * KEY_STEP + 8.0), p.px(KEYS_Y)) } else { (f.x0 + p.px(EDGE), p.px(200.0)) };
        let right = f.x0 + f.w - p.px(EDGE);
        let drag = match d.grab {
            Some(Grab::Seek { part, .. }) => Some(part),
            _ => None,
        };
        let part = drag.unwrap_or(if m.dur_ms > 0 { m.pos_ms as f32 / m.dur_ms as f32 } else { 0.0 }).clamp(0.0, 1.0);
        let at = if drag.is_some() { (m.dur_ms as f32 * part) as i64 } else { m.pos_ms };
        let live = m.can_seek && m.dur_ms > 0;
        let thick = live && (drag.is_some() || d.mouse.is_some_and(|(x, y)| self.over_bar(p, x, y)));
        let (from, to) = (clock(at), format!("-{}", clock(m.dur_ms - at)));
        let widest = p.measure(&clock(m.dur_ms.max(600_000)).replace(|c: char| c.is_ascii_digit(), "0"), TIMES, 500);
        let w0 = widest + p.px(1.0);
        let w1 = widest + p.measure("-", TIMES, 500) + p.px(1.0);
        let (x, w) = ((left + w0 + p.px(9.0)).round(), (right - left - w0 - w1 - p.px(18.0)).round());
        self.bar = (x, cy, w, p.px(15.0));
        let key = format!("{from}{to}{thick}{}", (w * part).round());
        let drawn = self.time.draw(p, key, |p, c, regions| {
            line(p, c, &from, x - p.px(9.0), cy, w0 + p.px(4.0), ink(TIMES, 500, SECOND).right());
            line(p, c, &to, right, cy, w1 + p.px(4.0), ink(TIMES, 500, SECOND).right());
            if let Ok(rail) = p.comp.CreateContainerVisual() {
                let _ = c.Children().and_then(|k| k.InsertAtTop(&rail));
                let _ = rail.SetCenterPoint(spot(0.0, cy));
                track(p, &rail, x, cy, w, if thick { THICK } else { THIN }, part);
            }
            if live {
                regions.push(Region { x: x - p.px(4.0), y: cy - p.px(15.0), w: w + p.px(8.0), h: p.px(30.0), action: Action::Seek(x, w), vis: None, fill: None });
            }
        });
        if drawn && thick != self.thick {
            self.thick = thick;
            let from = if thick { THIN / THICK } else { THICK / THIN };
            if let Some(rail) = self.time.c.Children().ok().and_then(|k| k.into_iter().last()) {
                let _ = motion::vec3_by(&p.comp, &rail, "Scale", Some(Vector3 { X: 1.0, Y: from, Z: 1.0 }), flat(1.0), Move::new(200, 0, SOFT));
            }
        }
    }

    fn over_bar(&self, p: &Painter, x: f32, y: f32) -> bool {
        let b = self.bar;
        x >= b.0 - p.px(4.0) && x < b.0 + b.2 + p.px(4.0) && (y - b.1).abs() <= b.3
    }
}

fn shade(p: &Painter, c: &ContainerVisual, side: f32) -> windows_core::Result<()> {
    let v = p.comp.CreateSpriteVisual()?;
    let drop = p.comp.CreateDropShadow()?;
    drop.SetBlurRadius(p.px(30.0))?;
    drop.SetOffset(Vector3 { X: 0.0, Y: p.px(10.0), Z: 0.0 })?;
    drop.SetOpacity(0.45)?;
    drop.SetColor(Color { A: 255, R: 0, G: 0, B: 0 })?;
    v.SetSize(Vector2 { X: side, Y: side })?;
    v.SetShadow(&drop)?;
    c.Children()?.InsertAtBottom(&v)
}

impl Show for Music {
    fn sync(&mut self, p: &mut Painter, d: &Data, f: Frame) {
        let Some(m) = &d.media else { return self.silence(p, f) };
        let wide = self.verses.is_some();
        self.picture(p, d);
        let (title, artist) = (m.title.to_string(), m.artist.to_string());
        let side = self.rect;
        self.names.draw(p, format!("{title}\u{1}{artist}"), |p, c, _| {
            if wide {
                let max = p.px(ART + 8.0);
                line(p, c, &title, f.x0 + p.px(20.0), p.px(189.0), max, ink(15.0, 650, 1.0));
                line(p, c, &artist, f.x0 + p.px(20.0), p.px(207.5), max, ink(12.5, 500, 0.66));
            } else {
                let x = side.0 + side.2 + p.px(20.0);
                let max = f.x0 + f.w - p.px(EDGE) - x;
                line(p, c, if title.is_empty() { tr("Tidak Diputar") } else { &title }, x, p.px(62.0), max, ink(17.0, 650, 1.0));
                line(p, c, &artist, x, p.px(84.0), max, ink(13.5, 500, 0.66));
            }
        });
        let playing = m.playing;
        self.keys.draw(p, format!("{playing}"), |p, c, regions| {
            let (x, cy) = if wide {
                (f.x0 + p.px(KEYS + ICON / 2.0), p.px(KEYS_Y))
            } else {
                let left = side.0 + side.2 + p.px(20.0);
                ((left + f.x0 + f.w - p.px(EDGE)) / 2.0 - p.px(KEY_STEP + 8.0), p.px(132.0))
            };
            let step = p.px(if wide { KEY_STEP } else { KEY_STEP + 8.0 });
            let list = [(Sym::Backward, 22.0, Action::Prev), (if playing { Sym::Pause } else { Sym::Play }, 26.0, Action::PlayPause), (Sym::Forward, 22.0, Action::Next)];
            for (i, (sym, size, action)) in list.into_iter().enumerate() {
                icon_button(p, c, (sym, size), (x + step * i as f32, cy), false, action, regions);
            }
        });
        self.timeline(p, d, f);
        if let (Some(v), Some(l)) = (self.verses.as_mut(), d.lyrics.lines) {
            v.sync(p, l, m.pos_ms, m.playing, d.mouse);
            if self.words.regions.is_empty() && m.can_seek && l.synced {
                let a = v.area();
                self.words.regions.push(Region { x: a.0, y: a.1, w: a.2, h: a.3, action: Action::Verse, vis: None, fill: None });
            }
        }
    }

    fn parts(&self) -> Vec<&Patch> {
        vec![&self.art, &self.words, &self.names, &self.keys, &self.time]
    }

    fn cover(&self) -> Option<(ContainerVisual, Rect)> {
        Some((self.art.c.clone(), self.rect))
    }

    fn zone(&self, x: f32, y: f32) -> usize {
        let b = self.bar;
        if x >= b.0 && x < b.0 + b.2 && (y - b.1).abs() <= b.3 {
            return ZONE_TIME;
        }
        self.pick(x, y).map_or(0, |i| ZONE_LINE + i)
    }

    fn pick(&self, x: f32, y: f32) -> Option<usize> {
        self.verses.as_ref().and_then(|v| v.line_at(x, y))
    }

    fn wheel(&mut self, p: &mut Painter, x: f32, y: f32, notches: f32) -> bool {
        let Some(v) = self.verses.as_mut() else { return false };
        let a = v.area();
        if x < a.0 || x >= a.0 + a.2 || y < a.1 || y >= a.1 + a.3 {
            return false;
        }
        v.peek(p, notches);
        true
    }

    fn settle(&mut self, p: &mut Painter) {
        if let Some(v) = self.verses.as_mut() {
            v.settle(p);
        }
    }
}
