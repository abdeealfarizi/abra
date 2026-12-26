use super::{button, button_w, flat, main, plain, spot, Gone, Patch, Show};
use crate::motion::{self, Move, BOUNCE, SOFT};
use crate::notch::draw::{clip, white, Painter};
use crate::notch::grab::Grab;
use crate::notch::views::{ink, line, picture, rgb, Action, Data, Frame, NewsView, Region};
use crate::prefs::tr;
use nacre_core::i18n::Lang;
use nacre_core::notch::{deck, typeset};
use nacre_core::symbols::Sym;
use windows::UI::Composition::ContainerVisual;
use windows_numerics::Vector2;

const INSET: f32 = 16.0;
const HEIGHT: f32 = 138.0;
const ROUND: f32 = 22.0;
const PAD: (f32, f32) = (16.0, 15.0);
const LOGO: f32 = 38.0;
const GAP: f32 = 11.0;
const TEXT: f32 = 15.0;
const LEAD: f32 = 20.25;
const EDGE: f32 = 18.0;
const FOOT: f32 = 16.0;
const SEEN: usize = 3;
const MOVE_MS: u32 = 420;
const AWAY_MS: u32 = 320;
const FADE_MS: u32 = 300;

struct Slip {
    id: u32,
    key: String,
    c: ContainerVisual,
    face: ContainerVisual,
    inner: ContainerVisual,
    depth: Option<usize>,
    dx: f32,
}

pub struct Messages {
    deck: Patch,
    foot: Patch,
    slips: Vec<Slip>,
    gone: Gone,
    order: Vec<u32>,
}

impl Slip {
    fn new(p: &Painter, id: u32, at: (f32, f32), w: f32) -> windows_core::Result<Slip> {
        let h = p.px(HEIGHT).round();
        let c = p.comp.CreateContainerVisual()?;
        c.SetSize(Vector2 { X: w, Y: h })?;
        c.SetOffset(spot(at.0, at.1))?;
        c.SetCenterPoint(spot(w / 2.0, h / 2.0))?;
        let face = p.comp.CreateContainerVisual()?;
        face.SetClip(&clip(&p.comp, w, h, p.px(ROUND))?)?;
        c.Children()?.InsertAtTop(&face)?;
        let inner = p.comp.CreateContainerVisual()?;
        c.Children()?.InsertAtTop(&inner)?;
        Ok(Slip { id, key: String::new(), c, face, inner, depth: None, dx: 0.0 })
    }

    fn paint(&mut self, p: &mut Painter, n: &NewsView, w: f32) {
        let key = format!("{}\u{1}{}\u{1}{}\u{1}{}\u{1}{:?}{}", n.title, n.sub, n.body, n.age, n.tint, n.logo.is_some());
        if key == self.key {
            return;
        }
        self.key = key;
        for v in [&self.face, &self.inner] {
            let _ = v.Children().and_then(|k| k.RemoveAll());
        }
        let h = p.px(HEIGHT).round();
        let edge = p.dpi.round().max(1.0);
        let fill = deck::shade(n.tint);
        p.rect(&self.face, 0.0, 0.0, w, h, 0.0, rgb(fill, 255));
        p.rect(&self.face, 0.0, 0.0, w, h, p.px(ROUND), white(20));
        p.rect(&self.face, 0.0, edge, w, h, p.px(ROUND), rgb(fill, 255));
        let c = self.inner.clone();
        let (left, end) = (p.px(PAD.0), w - p.px(PAD.0));
        let cy = p.px(PAD.1 + LOGO / 2.0);
        picture(p, &c, n.logo, Sym::Bell, (left.round(), p.px(PAD.1).round()), LOGO, 0.0);
        let used = line(p, &c, &n.age, end, cy - p.px(9.0), w * 0.3, ink(12.5, 500, 0.66).right());
        let x = left + p.px(LOGO + GAP);
        line(p, &c, &n.title, x, cy - p.px(9.0), end - used - p.px(10.0) - x, ink(TEXT, 650, 1.0));
        line(p, &c, &n.sub, x, cy + p.px(10.0), end - x, ink(12.5, 500, 0.66));
        let top = p.px(PAD.1 + LOGO + 9.0 + LEAD / 2.0);
        for (i, l) in typeset::wrap(&n.body, end - left, 2, |s| p.measure(s, TEXT, 500)).iter().enumerate() {
            line(p, &c, l, left, top + i as f32 * p.px(LEAD), end - left + p.px(8.0), ink(TEXT, 500, 1.0));
        }
    }

    fn lay(&mut self, p: &Painter, depth: usize, home: (f32, f32), drag: Option<f32>) {
        if let Some(dx) = drag {
            self.dx = dx;
            for prop in ["Offset.X", "RotationAngleInDegrees"] {
                motion::stop(&self.c, prop);
            }
            let y = self.c.Offset().map_or(home.1, |o| o.Y);
            let _ = self.c.SetOffset(spot(home.0 + dx, y));
            let _ = self.c.SetRotationAngleInDegrees(deck::tilt(dx / p.dpi));
        } else if self.dx != 0.0 {
            self.dx = 0.0;
            let by = Move::new(MOVE_MS, 0, BOUNCE);
            let _ = motion::scalar_by(&p.comp, &self.c, "Offset.X", None, home.0, by);
            let _ = motion::scalar_by(&p.comp, &self.c, "RotationAngleInDegrees", None, 0.0, by);
        }
        if self.depth == Some(depth) {
            return;
        }
        let fresh = self.depth.replace(depth).is_none();
        let (y, scale, alpha) = deck::back(depth);
        let seen = if depth == 0 { 1.0 } else { 0.0 };
        if fresh {
            let _ = self.c.SetOffset(spot(home.0, home.1 + p.px(y)));
            let _ = self.c.SetScale(flat(scale));
            let _ = self.inner.SetOpacity(seen);
            let _ = motion::scalar_by(&p.comp, &self.c, "Opacity", Some(0.0), alpha, Move::new(FADE_MS, 0, SOFT));
            return;
        }
        let by = Move::new(MOVE_MS, 0, BOUNCE);
        let fade = Move::new(FADE_MS, 0, SOFT);
        let _ = motion::scalar_by(&p.comp, &self.c, "Offset.Y", None, home.1 + p.px(y), by);
        let _ = motion::vec3_by(&p.comp, &self.c, "Scale", None, flat(scale), by);
        let _ = motion::scalar_by(&p.comp, &self.c, "Opacity", None, alpha, fade);
        let _ = motion::scalar_by(&p.comp, &self.inner, "Opacity", None, seen, fade);
    }

    fn leave(self, p: &Painter, home: (f32, f32), gone: &mut Gone) {
        let by = Move::new(AWAY_MS, 0, SOFT);
        if let Some(to) = deck::release(self.dx / p.dpi) {
            let _ = motion::scalar_by(&p.comp, &self.c, "Offset.X", None, home.0 + p.px(to), by);
        } else {
            let _ = motion::vec3_by(&p.comp, &self.c, "Scale", None, flat(0.94), by);
        }
        let _ = motion::scalar_by(&p.comp, &self.c, "Opacity", None, 0.0, by);
        gone.push(self.c);
    }
}

fn total_text(n: usize) -> String {
    match crate::prefs::get().lang {
        Lang::Id => format!("{n} pesan"),
        Lang::En => format!("{n} {}", if n == 1 { "message" } else { "messages" }),
        Lang::Es => format!("{n} {}", if n == 1 { "mensaje" } else { "mensajes" }),
    }
}

impl Messages {
    pub fn new(p: &mut Painter, root: &ContainerVisual) -> windows_core::Result<Messages> {
        Ok(Messages { deck: Patch::new(&p.comp, root)?, foot: Patch::new(&p.comp, root)?, slips: Vec::new(), gone: Gone::default(), order: Vec::new() })
    }

    fn pile(&mut self, p: &mut Painter, d: &Data, f: Frame) {
        let home = ((f.x0 + p.px(INSET)).round(), p.px(INSET).round());
        let w = (f.w - p.px(2.0 * INSET)).round();
        let shown = d.deck.cards.get(..SEEN.min(d.deck.cards.len())).unwrap_or(&[]);
        self.gone.sweep(&self.deck.c);
        let (stay, leave): (Vec<Slip>, Vec<Slip>) = self.slips.drain(..).partition(|s| shown.iter().any(|n| n.id == s.id));
        self.slips = stay;
        for s in leave {
            s.leave(p, home, &mut self.gone);
        }
        for (depth, n) in shown.iter().enumerate() {
            if !self.slips.iter().any(|s| s.id == n.id) {
                let Ok(s) = Slip::new(p, n.id, home, w) else { continue };
                let _ = self.deck.c.Children().and_then(|k| k.InsertAtBottom(&s.c));
                self.slips.push(s);
            }
            let Some(s) = self.slips.iter_mut().find(|s| s.id == n.id) else { continue };
            let drag = match d.grab {
                Some(Grab::News { id, dx, moved: true, .. }) if id == n.id => Some(dx),
                _ => None,
            };
            s.paint(p, n, w);
            s.lay(p, depth, home, drag);
        }
        let order: Vec<u32> = shown.iter().map(|n| n.id).collect();
        if order != self.order {
            if let Ok(k) = self.deck.c.Children() {
                for id in &order {
                    if let Some(s) = self.slips.iter().find(|s| s.id == *id) {
                        let _ = k.Remove(&s.c);
                        let _ = k.InsertAtBottom(&s.c);
                    }
                }
            }
            self.order = order;
        }
        self.deck.regions.clear();
        if let Some(n) = shown.first() {
            self.deck.regions.push(Region { x: home.0, y: home.1, w, h: p.px(HEIGHT), action: Action::News(n.id), vis: None, fill: None });
        }
    }

    fn write(&mut self, p: &mut Painter, d: &Data, f: Frame) {
        let Some(top) = d.deck.cards.first() else { return };
        let (id, reply, copied, total) = (top.id, d.deck.reply, d.deck.copied, d.deck.total);
        let code = top.code.as_ref().map(|c| if copied { tr("Tersalin").to_string() } else { format!("{} {c}", tr("Salin")) });
        self.foot.draw(p, format!("{id} {reply} {total} {code:?}"), |p, c, regions| {
            let y = f.h - p.px(FOOT + super::BUTTON_H);
            let mut x = f.x0 + p.px(EDGE);
            let first = match &code {
                Some(label) => Some((label.as_str(), Action::NewsCode(id))),
                None if reply => Some((tr("Balas"), Action::NewsReply(id))),
                None => None,
            };
            let alone = first.is_none();
            if let Some((label, action)) = first {
                let least = if matches!(action, Action::NewsCode(_)) { button_w(p, tr("Tersalin")) / p.dpi } else { 0.0 };
                x += button(p, c, label, (x, y), least, main(), action, regions) + p.px(8.0);
            }
            button(p, c, tr("Buka"), (x, y), 0.0, if alone { main() } else { plain() }, Action::NewsOpen(id), regions);
            line(p, c, &total_text(total), f.x0 + f.w - p.px(EDGE), y + p.px(super::BUTTON_H / 2.0), f.w * 0.4, ink(12.5, 500, 0.66).right());
        });
    }
}

impl Show for Messages {
    fn sync(&mut self, p: &mut Painter, d: &Data, f: Frame) {
        self.pile(p, d, f);
        self.write(p, d, f);
    }

    fn parts(&self) -> Vec<&Patch> {
        vec![&self.deck, &self.foot]
    }
}
