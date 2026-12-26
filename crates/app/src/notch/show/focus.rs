use super::{button, icon_button, main, Patch, Show, BUTTON_H, ICON};
use crate::motion::{self, Move, SOFT};
use crate::notch::draw::{white, Painter};
use crate::notch::views::{ink, line, rgb, Action, Data, Frame, Region, FILL_STRONG, ORANGE};
use crate::prefs::tr;
use nacre_core::focus::{Stage, ROUNDS};
use nacre_core::i18n::Lang;
use nacre_core::island::timer::Phase;
use nacre_core::notch::dial::{self, SIDE};
use nacre_core::symbols::Sym;
use windows::UI::Composition::{ContainerVisual, SpriteVisual};

const EDGE: f32 = 20.0;
const TIME: f32 = 42.0;
const TIME_SMALL: f32 = 34.0;
const RIGHT: f32 = 216.0;
const HEAD_Y: f32 = 41.0;
const SUB_Y: f32 = 66.0;
const DOTS_Y: f32 = 88.0;
const DOT: (f32, f32) = (22.0, 5.0);
const DOT_GAP: f32 = 6.0;
const KEYS_Y: f32 = 111.0;
const LEAST: f32 = 96.0;
const TURN_MS: u32 = 200;

pub struct Focus {
    face: Patch,
    time: Patch,
    names: Patch,
    keys: Patch,
    marks: Option<SpriteVisual>,
    lit: Option<u8>,
}

fn verb(phase: Phase) -> &'static str {
    match phase {
        Phase::Running => tr("Jeda"),
        Phase::Paused => tr("Lanjutkan"),
        _ => tr("Mulai"),
    }
}

fn ending(d: &Data, left: i64) -> String {
    let at = crate::notch::due_text(crate::tasks::now_minutes() + (left + 59) / 60);
    let (n, rest) = (d.focus.round, d.focus.stage == Stage::Break);
    match (crate::prefs::get().lang, rest) {
        (Lang::Id, false) => format!("Selesai {at}, sesi {n} dari {ROUNDS}"),
        (Lang::En, false) => format!("Ends {at}, session {n} of {ROUNDS}"),
        (Lang::Es, false) => format!("Termina {at}, sesión {n} de {ROUNDS}"),
        (Lang::Id, true) => format!("Selesai {at}"),
        (Lang::En, true) => format!("Ends {at}"),
        (Lang::Es, true) => format!("Termina {at}"),
    }
}

fn fresh(d: &Data) -> bool {
    d.focus.stage == Stage::Focus && !matches!(d.timer.phase, Phase::Running | Phase::Paused)
}

impl Focus {
    pub fn new(p: &mut Painter, root: &ContainerVisual) -> windows_core::Result<Focus> {
        let make = |p: &Painter| Patch::new(&p.comp, root);
        Ok(Focus { face: make(p)?, time: make(p)?, names: make(p)?, keys: make(p)?, marks: None, lit: None })
    }

    fn turn(&mut self, p: &mut Painter, f: Frame, lit: u8) {
        if self.lit == Some(lit) {
            return;
        }
        let first = self.lit.replace(lit).is_none();
        let side = p.px(SIDE).round();
        let (x, y) = ((f.x0 + p.px(EDGE)).round(), p.px(EDGE).round());
        let Ok(s) = p.gfx.surface_from_bgra(side as u32, side as u32, &dial::paint(side as u32, lit, ORANGE)) else { return };
        let old = self.marks.take();
        let _ = self.face.c.Children().and_then(|k| k.RemoveAll());
        if let Some(v) = old.filter(|_| !crate::prefs::get().reduce_motion) {
            let _ = self.face.c.Children().and_then(|k| k.InsertAtTop(&v));
            let _ = motion::scalar_by(&p.comp, &v, "Opacity", Some(1.0), 0.0, Move::new(TURN_MS, 0, SOFT));
        }
        let v = p.place(&self.face.c, &s, x, y, side, side, 1.0);
        if let Some(v) = v.as_ref().filter(|_| !first) {
            let _ = motion::scalar_by(&p.comp, v, "Opacity", Some(0.0), 1.0, Move::new(TURN_MS / 2, 0, SOFT));
        }
        self.marks = v;
        self.face.regions = vec![Region { x, y, w: side, h: side, action: Action::Dial, vis: None, fill: None }];
    }
}

impl Show for Focus {
    fn sync(&mut self, p: &mut Painter, d: &Data, f: Frame) {
        let left = d.timer.remaining_secs(d.now_ms);
        self.turn(p, f, dial::lit(left.max(0) as u32));
        let mid = p.px(EDGE + SIDE / 2.0);
        let text = dial::face(left);
        self.time.draw(p, text.clone(), |p, c, _| {
            let size = if text.len() > 5 { TIME_SMALL } else { TIME };
            line(p, c, &text, f.x0 + mid, mid, p.px(SIDE), ink(size, 600, 1.0).center());
        });
        let (x, right) = ((f.x0 + p.px(RIGHT)).round(), f.x0 + f.w - p.px(EDGE));
        let head = match (d.focus.stage, d.timer.phase) {
            (Stage::Break, _) => tr("Istirahat"),
            (_, Phase::Running) => tr("Sedang fokus"),
            _ => tr("Mau fokus?"),
        };
        let earlier = nacre_core::focus::today_label(d.focus.today, crate::prefs::get().lang).filter(|_| fresh(d));
        let (sub, round) = (earlier.unwrap_or_else(|| ending(d, left)), d.focus.round);
        self.names.draw(p, format!("{head}{sub}{round}"), |p, c, _| {
            line(p, c, head, x, p.px(HEAD_Y), right - x, ink(22.0, 700, 1.0));
            line(p, c, &sub, x, p.px(SUB_Y), right - x, ink(12.5, 500, 0.66));
            let (w, h) = (p.px(DOT.0).round(), p.px(DOT.1).round());
            for i in 0..ROUNDS {
                let fill = if i < round { rgb(ORANGE, 255) } else { white(FILL_STRONG) };
                p.rect(c, x + i as f32 * (w + p.px(DOT_GAP).round()), p.px(DOTS_Y).round(), w, h, h / 2.0, fill);
            }
        });
        let label = verb(d.timer.phase);
        self.keys.draw(p, label.to_string(), |p, c, regions| {
            let w = button(p, c, label, (x, p.px(KEYS_Y)), LEAST, main(), Action::FocusToggle, regions);
            icon_button(p, c, (Sym::Restart, 18.0), (x + w + p.px(8.0 + ICON / 2.0), p.px(KEYS_Y + BUTTON_H / 2.0)), true, Action::FocusStop, regions);
        });
    }

    fn parts(&self) -> Vec<&Patch> {
        vec![&self.face, &self.time, &self.names, &self.keys]
    }
}
