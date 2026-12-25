use super::ink::{Tones, LEFT, MIDDLE, RIGHT};
use super::{col, Action, Choice, Flip, RowDef, Thumb, Win, ACCENT_KEEP, ACCENT_NAMES};
use crate::prefs;
use nacre_core::notch::typeset;
use nacre_core::prefpane as pane;
use nacre_core::settings::{Look, ACCENTS, ACCENT_MULTI};
use nacre_core::symbols::Sym;
use std::time::Instant;
use windows::UI::Color;
use windows::UI::Composition::ContainerVisual;

const TEXT: f32 = 13.0;
const SMALL: f32 = 11.0;
const LINE_ROW: f32 = 38.0;
const SWITCH: (f32, f32) = (36.0, 16.0);
const KNOB: (f32, f32) = (21.0, 14.0);
const WELL: f32 = 17.0;
const WELL_IN: f32 = 14.0;
const VALUE_GAP: f32 = 12.5;
const BUTTON_H: f32 = 24.0;
const BUTTON_PAD: f32 = 12.0;
const TRACK: (f32, f32) = (190.0, 6.0);
const HANDLE: (f32, f32) = (20.0, 16.0);
const READOUT: f32 = 58.0;
const FIELD: (f32, f32) = (200.0, 22.0);
const FLIP_MS: u32 = 200;
const MAIN: f32 = 0.85;
const DIM: f32 = 0.5;

struct Line {
    label: Vec<String>,
    high: f32,
}

impl Win {
    fn room(&self, r: &RowDef) -> f32 {
        let full = pane::CARD_W - 2.0 * pane::INSET;
        let beside = match r {
            RowDef::Toggle(..) => SWITCH.0,
            RowDef::Seg(_, opts, at) => opts.get(*at).map_or(0.0, |o| self.wide(o.0, TEXT, 400) / self.dpi) + WELL_IN + WELL + VALUE_GAP,
            RowDef::Pick(_, v, _) => (self.wide(v, TEXT, 400) / self.dpi + 2.0 * BUTTON_PAD).min(full * 0.6),
            RowDef::Slider(..) => TRACK.0 + READOUT,
            RowDef::Text(..) => FIELD.0,
            RowDef::Order(..) => SWITCH.0 + 2.0 * (WELL + 8.0),
            _ => return full,
        };
        full - beside - 12.0
    }

    fn plan(&self, r: &RowDef) -> Line {
        let one = match r {
            RowDef::Thumbs(_, opts, _) if matches!(opts.first().map(|o| o.1), Some(Thumb::Icon(_))) => return Line { label: Vec::new(), high: 72.0 },
            RowDef::Thumbs(..) => return Line { label: Vec::new(), high: 86.0 },
            RowDef::Swatches(..) => return Line { label: Vec::new(), high: 62.0 },
            RowDef::Radios(..) => return Line { label: Vec::new(), high: 34.0 },
            RowDef::Theme(..) => return Line { label: Vec::new(), high: 46.0 },
            _ => LINE_ROW,
        };
        let text = super::row_label(r);
        let room = self.room(r) * self.dpi;
        let label = if self.wide(text, TEXT, 400) <= room { vec![text.to_string()] } else { typeset::wrap(text, room, 3, |s| self.wide(s, TEXT, 400)) };
        let high = pane::row(one, label.len());
        Line { label, high }
    }

    pub fn card(&mut self, c: &ContainerVisual, y0: f32, rows: &[RowDef], look: &Look) -> f32 {
        let d = self.dpi;
        let tones = Tones::of(look);
        let (x0, cw) = (pane::CARD_X * d, pane::CARD_W * d);
        let lines: Vec<Line> = rows.iter().map(|r| self.plan(r)).collect();
        let total = lines.iter().map(|l| l.high).sum::<f32>() * d;
        self.rect(c, x0, y0, cw, total, pane::CARD_R * d, col(tones.card, 255));
        let (lx, rx) = (x0 + pane::INSET * d, x0 + cw - pane::INSET * d);
        let mut y = y0;
        for (i, (r, line)) in rows.iter().zip(&lines).enumerate() {
            let rh = line.high * d;
            if i > 0 && !matches!(r, RowDef::Radios(..)) {
                self.rect(c, lx, y, rx - lx, d.round().max(1.0), 0.0, col(look.fg, tones.line));
            }
            let mid = y + rh / 2.0;
            let up = (line.label.len().saturating_sub(1)) as f32 * pane::LINE * d / 2.0;
            for (k, t) in line.label.iter().enumerate() {
                self.cap(c, t, lx, mid - up + k as f32 * pane::LINE * d, TEXT, 400, look.fg, MAIN, LEFT);
            }
            match r {
                RowDef::Toggle(label, on, act) => self.switch(c, label, *on, rx, mid, *act, look, &tones),
                RowDef::Seg(_, opts, at) => self.choice(c, opts, *at, rx, mid, look, &tones),
                RowDef::Pick(_, value, act) => {
                    self.button(c, value, rx, mid, *act, look, &tones);
                }
                RowDef::Slider(_, value, id) => self.slider(c, *value, *id, rx, mid, look, &tones),
                RowDef::Text(_, value, hint, field) => self.field(c, value, hint, *field, rx, mid, look, &tones),
                RowDef::Order(label, on, idx, can_up, can_down) => self.order(c, label, *on, *idx, (*can_up, *can_down), rx, mid, look, &tones),
                RowDef::Swatches(label, at) => self.swatches(c, label, *at, y, look, &tones),
                RowDef::Thumbs(label, opts, at) => self.thumbs(c, label, opts, *at, y, look, &tones),
                RowDef::Radios(opts, at) => self.radios(c, opts, *at, rx, y + rh / 2.0 - 4.0 * d, look, &tones),
                RowDef::Theme(name, detail, state, act) => self.theme(c, name, detail, *state, *act, (lx, rx, mid), look, &tones),
            }
            y += rh;
        }
        total
    }

    fn slid(&mut self, label: &'static str, on: bool) -> Option<f32> {
        let now = Instant::now();
        let f = self.flips.entry(label).or_insert(Flip { on, at: None });
        if f.on != on {
            *f = Flip { on, at: Some(now) };
        }
        let ran = now.duration_since(f.at?).as_millis() as f32 / FLIP_MS as f32;
        (ran < 1.0 && !prefs::get().reduce_motion).then_some(ran)
    }

    #[allow(clippy::too_many_arguments)]
    fn switch(&mut self, c: &ContainerVisual, label: &'static str, on: bool, rx: f32, mid: f32, act: Action, look: &Look, tones: &Tones) {
        let d = self.dpi;
        let (tw, th) = (SWITCH.0 * d, SWITCH.1 * d);
        let (tx, ty) = (rx - tw, mid - th / 2.0);
        let (kw, kh) = (KNOB.0 * d, KNOB.1 * d);
        let spots = [tx + d, tx + tw - kw - d];
        let ran = self.slid(label, on);
        let live = self.press.is_some_and(|(px, py)| px >= tx && px < rx && (py + self.scroll - pane::TOP * d - mid).abs() < th && py > pane::TOP * d);
        self.rect(c, tx, ty, tw, th, th / 2.0, col(look.fg, tones.knob_well));
        if on || ran.is_some() {
            if let Some(v) = self.rect(c, tx, ty, tw, th, th / 2.0, col(prefs::accent(), 255)) {
                if let Some(t) = ran {
                    let (a, b) = if on { (t, 1.0) } else { (1.0 - t, 0.0) };
                    let _ = v.SetOpacity(b);
                    let _ = crate::motion::scalar(&self.comp, &v, "Opacity", a, b, self.left(t));
                }
            }
        }
        let to = spots[usize::from(on)];
        if live {
            let (w, h) = (kw + 5.0 * d, kh + 5.0 * d);
            self.glass_knob(c, to + (kw - w) / 2.0, mid - h / 2.0, w, h);
        } else if let Some(v) = self.puff(c, (to, mid - kh / 2.0, kw, kh), kh / 2.0, [255; 3], 0.22, 3.0 * d, d) {
            if let Some(t) = ran {
                let from = spots[usize::from(!on)];
                if let Ok(at) = v.Offset() {
                    let _ = crate::motion::scalar(&self.comp, &v, "Offset.X", at.X + (from - to) * (1.0 - t), at.X, self.left(t));
                }
            }
        }
        self.region(tx - 6.0 * d, mid - 14.0 * d, tw + 12.0 * d, 28.0 * d, act);
    }

    fn left(&self, ran: f32) -> u32 {
        ((1.0 - ran) * FLIP_MS as f32) as u32 + 1
    }

    #[allow(clippy::too_many_arguments)]
    fn well(&mut self, c: &ContainerVisual, cx: f32, cy: f32, marks: &[(Sym, f32)], look: &Look, tones: &Tones, alpha: f32) {
        let d = self.dpi;
        let r = WELL * d / 2.0;
        self.rect(c, cx - r, cy - r, 2.0 * r, 2.0 * r, r, col(look.fg, tones.button));
        for (s, dy) in marks {
            self.sym(c, *s, cx, cy + dy * d, 8.0, look.fg, alpha);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn choice(&mut self, c: &ContainerVisual, opts: &[(&'static str, Action)], at: usize, rx: f32, mid: f32, look: &Look, tones: &Tones) {
        let d = self.dpi;
        let cx = rx + (pane::INSET - WELL_IN - WELL / 2.0) * d;
        self.well(c, cx, mid, &[(Sym::ChevronUp, -3.2), (Sym::ChevronDown, 3.2)], look, tones, MAIN);
        let right = cx - (WELL / 2.0 + VALUE_GAP) * d;
        let value = opts.get(at).map_or("", |o| o.0);
        let w = self.cap(c, value, right, mid, TEXT, 400, look.fg, MAIN, RIGHT);
        let k = self.choices.len();
        self.choices.push(Choice { opts: opts.to_vec(), at, mid });
        self.region(right - w - 8.0 * d, mid - 14.0 * d, rx - right + w + 8.0 * d, 28.0 * d, Action::Choose(k as u8));
    }

    #[allow(clippy::too_many_arguments)]
    fn button(&mut self, c: &ContainerVisual, value: &str, rx: f32, mid: f32, act: Action, look: &Look, tones: &Tones) -> f32 {
        let d = self.dpi;
        let most = (pane::CARD_W - 2.0 * pane::INSET) * 0.6 * d;
        let shown = self.fit(value, TEXT, 400, most - 2.0 * BUTTON_PAD * d);
        let w = self.wide(&shown, TEXT, 400) + 2.0 * BUTTON_PAD * d;
        let h = BUTTON_H * d;
        let down = self.press.is_some_and(|(px, py)| px >= rx - w && px < rx && (py + self.scroll - pane::TOP * d - mid).abs() < h / 2.0 && py > pane::TOP * d);
        self.rect(c, rx - w, mid - h / 2.0, w, h, 6.0 * d, col(look.fg, if down { tones.button + 22 } else { tones.button }));
        self.cap(c, &shown, rx - w / 2.0, mid, TEXT, 400, look.fg, MAIN, MIDDLE);
        self.region(rx - w, mid - h / 2.0, w, h, act);
        w
    }

    #[allow(clippy::too_many_arguments)]
    fn slider(&mut self, c: &ContainerVisual, value: u8, id: u8, rx: f32, mid: f32, look: &Look, tones: &Tones) {
        let d = self.dpi;
        let (min, max, unit) = Self::spec(id);
        let frac = ((value as f32 - min) / (max - min)).clamp(0.0, 1.0);
        self.cap(c, &format!("{value}{unit}"), rx, mid, TEXT, 400, look.fg, DIM, RIGHT);
        let (tw, th) = (TRACK.0 * d, TRACK.1 * d);
        let tx = rx - READOUT * d - tw;
        let (hw, hh) = (HANDLE.0 * d, HANDLE.1 * d);
        let hx = tx + (tw - hw) * frac;
        self.rect(c, tx, mid - th / 2.0, tw, th, th / 2.0, col(look.fg, tones.track));
        self.rect(c, tx, mid - th / 2.0, hx - tx + hw / 2.0, th, th / 2.0, col(prefs::accent(), 255));
        if self.dragging.map(|(i, _, _)| i) == Some(id) {
            let (w, h) = (hw + 8.0 * d, hh + 6.0 * d);
            self.glass_knob(c, hx + (hw - w) / 2.0, mid - h / 2.0, w, h);
        } else {
            self.puff(c, (hx, mid - hh / 2.0, hw, hh), hh / 2.0, [255; 3], 0.24, 5.0 * d, d);
        }
        self.region(tx - 8.0 * d, mid - 14.0 * d, tw + 16.0 * d, 28.0 * d, Action::Slider(id, tx + hw / 2.0, tw - hw));
    }

    #[allow(clippy::too_many_arguments)]
    fn field(&mut self, c: &ContainerVisual, value: &str, hint: &str, field: u8, rx: f32, mid: f32, look: &Look, tones: &Tones) {
        let d = self.dpi;
        let (w, h) = (FIELD.0 * d, FIELD.1 * d);
        let (x, y) = (rx - w, mid - h / 2.0);
        let typing = self.edit == Some(field);
        if typing {
            self.rect(c, x - 3.0 * d, y - 3.0 * d, w + 6.0 * d, h + 6.0 * d, 9.0 * d, crate::prefs::accent_c(140));
            self.rect(c, x, y, w, h, 6.0 * d, col(tones.base, 255));
        } else {
            self.rect(c, x, y, w, h, 6.0 * d, col(look.fg, tones.button));
        }
        let room = w - 18.0 * d;
        if typing {
            let mut from = self.edit_buf.clone();
            while self.wide(&from, TEXT, 400) > room && !from.is_empty() {
                from.remove(0);
            }
            let end = self.cap(c, &from, x + 8.0 * d, mid, TEXT, 400, look.fg, MAIN, LEFT);
            self.caret(c, x + 8.0 * d + end, mid);
        } else {
            let (t, a) = if value.is_empty() { (hint, 0.26) } else { (value, MAIN) };
            let t = self.fit(t, TEXT, 400, room);
            self.cap(c, &t, x + 8.0 * d, mid, TEXT, 400, look.fg, a, LEFT);
        }
        self.region(x, mid - 14.0 * d, w, 28.0 * d, Action::EditText(field));
    }

    pub fn caret(&self, c: &ContainerVisual, x: f32, mid: f32) {
        let d = self.dpi;
        if let Some(v) = self.rect(c, x + d, mid - 8.0 * d, (1.5 * d).round().max(1.0), 16.0 * d, 0.0, crate::prefs::accent_c(255)) {
            let _ = crate::motion::blink(&self.comp, &v);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn order(&mut self, c: &ContainerVisual, label: &'static str, on: bool, idx: u8, can: (bool, bool), rx: f32, mid: f32, look: &Look, tones: &Tones) {
        let d = self.dpi;
        self.switch(c, label, on, rx, mid, Action::CapToggle(idx), look, tones);
        if !on {
            return;
        }
        let first = rx - (SWITCH.0 + 12.0 + WELL / 2.0) * d;
        for (k, (s, live, up)) in [(Sym::ChevronDown, can.1, false), (Sym::ChevronUp, can.0, true)].into_iter().enumerate() {
            let cx = first - k as f32 * (WELL + 8.0) * d;
            self.well(c, cx, mid, &[(s, 0.0)], look, tones, if live { MAIN } else { 0.26 });
            if live {
                self.region(cx - 12.0 * d, mid - 14.0 * d, 24.0 * d, 28.0 * d, Action::CapMove(idx, up));
            }
        }
    }

    fn swatches(&mut self, c: &ContainerVisual, label: &str, at: usize, y: f32, look: &Look, tones: &Tones) {
        let d = self.dpi;
        let x0 = pane::CARD_X * d;
        self.cap(c, label, x0 + pane::INSET * d, y + 18.5 * d, TEXT, 400, look.fg, MAIN, LEFT);
        let own = prefs::get().accent_rgb;
        let n = ACCENTS.len() + 1 + usize::from(own.is_some());
        let dia = 24.0 * d;
        for (i, x) in pane::spread(n, 24.0, 36.0, pane::CARD_W - pane::INSET).into_iter().enumerate() {
            let (x, top) = (x0 + x * d, y + 10.0 * d);
            if i == at {
                self.rect(c, x - 4.0 * d, top - 4.0 * d, dia + 8.0 * d, dia + 8.0 * d, dia / 2.0 + 4.0 * d, crate::prefs::accent_c(255));
                self.rect(c, x - d, top - d, dia + 2.0 * d, dia + 2.0 * d, dia / 2.0 + d, col(tones.card, 255));
                self.cap(c, prefs::tr(ACCENT_NAMES.get(i).copied().unwrap_or("Tema")), x + dia / 2.0, y + 44.5 * d, SMALL, 400, look.fg, DIM, MIDDLE);
            }
            let pick = match i.checked_sub(1) {
                None => {
                    let px = dia.round() as u32;
                    if let Some(s) = self.thumb_surface(format!("multi|{px}"), px, px, || nacre_core::preview::multicolor(px)) {
                        self.sprite(c, &s, x, top, dia, dia);
                    }
                    ACCENT_MULTI
                }
                Some(k) => match ACCENTS.get(k) {
                    Some(rgb) => {
                        self.rect(c, x, top, dia, dia, dia / 2.0, col(*rgb, 255));
                        k as u8
                    }
                    None => {
                        self.rect(c, x, top, dia, dia, dia / 2.0, col(own.unwrap_or([128; 3]), 255));
                        ACCENT_KEEP
                    }
                },
            };
            self.region(x - 6.0 * d, top - 6.0 * d, dia + 12.0 * d, dia + 12.0 * d, Action::Accent(pick));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn thumbs(&mut self, c: &ContainerVisual, label: &str, opts: &[(&'static str, Thumb, Action)], at: usize, y: f32, look: &Look, tones: &Tones) {
        let d = self.dpi;
        let x0 = pane::CARD_X * d;
        self.cap(c, label, x0 + pane::INSET * d, y + 18.5 * d, TEXT, 400, look.fg, MAIN, LEFT);
        let icons = matches!(opts.first().map(|o| o.1), Some(Thumb::Icon(_)));
        let (w, h, pitch, round, ring, name_at) = if icons { (29.0, 29.0, 51.0, 6.5, 4.5, 54.0) } else { (67.0, 44.0, 82.0, 5.0, 3.5, 69.0) };
        let (tw, th) = (w * d, h * d);
        let (dark, tint) = (prefs::icon_dark(), prefs::get().icon_tint);
        let names: Vec<f32> = opts.iter().enumerate().map(|(i, o)| self.wide(o.0, SMALL, if i == at { 700 } else { 400 }) / d).collect();
        let pitch = pane::pitch(pitch, &names);
        let over = names.last().map_or(0.0, |n| (n - w) / 2.0).max(4.0);
        let xs = pane::spread(opts.len(), w, pitch, pane::CARD_W - pane::INSET - over);
        for (i, ((name, kind, act), x)) in opts.iter().zip(xs).enumerate() {
            let (x, top) = (x0 + x * d, y + 13.5 * d);
            let on = i == at;
            if on {
                let gap = ring - 3.0;
                self.rect(c, x - ring * d, top - ring * d, tw + 2.0 * ring * d, th + 2.0 * ring * d, (round + ring) * d, crate::prefs::accent_c(255));
                self.rect(c, x - gap * d, top - gap * d, tw + 2.0 * gap * d, th + 2.0 * gap * d, (round + gap) * d, col(tones.card, 255));
            }
            let (pw, ph) = (tw.round() as u32, th.round() as u32);
            let surf = match *kind {
                Thumb::Appear(k) => self.thumb_surface(format!("appear|{k}|{pw}x{ph}"), pw, ph, || nacre_core::preview::appearance(k, pw, ph)),
                Thumb::Icon(st) => self.thumb_surface(format!("icon|{st:?}|{tint}|{dark}|{pw}"), pw, pw, || nacre_core::preview::icon_tile(st, tint, dark, pw)),
            };
            if let Some(s) = surf {
                self.sprite(c, &s, x, top, tw, th);
            }
            self.cap(c, name, x + tw / 2.0, y + name_at * d, SMALL, if on { 700 } else { 400 }, look.fg, if on { MAIN } else { DIM }, MIDDLE);
            self.region(x - 6.0 * d, y, tw + 12.0 * d, (name_at + 10.0) * d, *act);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn radios(&mut self, c: &ContainerVisual, opts: &[(&'static str, Action)], at: usize, rx: f32, mid: f32, look: &Look, tones: &Tones) {
        let d = self.dpi;
        let dia = 14.0 * d;
        let widths: Vec<f32> = opts.iter().map(|(t, _)| dia + 22.0 * d + self.wide(t, TEXT, 400)).collect();
        let mut x = rx - widths.iter().sum::<f32>() + 16.0 * d;
        for (i, ((t, act), w)) in opts.iter().zip(&widths).enumerate() {
            let top = mid - dia / 2.0;
            if i == at {
                self.rect(c, x, top, dia, dia, dia / 2.0, crate::prefs::accent_c(255));
                self.rect(c, x + 4.0 * d, top + 4.0 * d, 6.0 * d, 6.0 * d, 3.0 * d, Color { A: 255, R: 255, G: 255, B: 255 });
            } else {
                self.rect(c, x, top, dia, dia, dia / 2.0, col(look.fg, tones.knob_well));
            }
            self.cap(c, t, x + dia + 6.0 * d, mid, TEXT, 400, look.fg, MAIN, LEFT);
            self.region(x - 4.0 * d, mid - 13.0 * d, *w, 26.0 * d, *act);
            x += w;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn theme(&mut self, c: &ContainerVisual, name: &str, detail: &str, state: u8, act: Option<Action>, (lx, rx, mid): (f32, f32, f32), look: &Look, tones: &Tones) {
        let d = self.dpi;
        let up = if detail.is_empty() { 0.0 } else { 8.0 * d };
        self.cap(c, name, lx, mid - up, TEXT, 400, look.fg, MAIN, LEFT);
        if up > 0.0 {
            self.cap(c, detail, lx, mid + up, SMALL, 400, look.fg, DIM, LEFT);
        }
        let mut right = rx;
        if let Some(a) = act {
            right -= self.button(c, prefs::tr("Pakai"), rx, mid, a, look, tones) + 10.0 * d;
        }
        let (word, rgb) = match state {
            0 => ("Valid", [48, 209, 88]),
            1 => ("Sebagian", [255, 159, 10]),
            _ => ("Ditolak", [255, 69, 58]),
        };
        let word = prefs::tr(word);
        let w = self.cap(c, word, right, mid, SMALL, 400, look.fg, DIM, RIGHT);
        let r = 3.5 * d;
        self.rect(c, right - w - 6.0 * d - 2.0 * r, mid - r, 2.0 * r, 2.0 * r, r, col(rgb, 255));
    }
}
