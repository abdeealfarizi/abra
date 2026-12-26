use super::body;
use super::draw::{white, Painter, WHITE};
use super::views::{self, focus_part, ink, line, picture, rgb, Data, BLUE, GREEN, INK, ORANGE, PINK};
use crate::motion::{self, Move, BOUNCE, LIVELY, SOFT};
use crate::prefs::tr;
use nacre_core::island::timer::Phase;
use nacre_core::notch::scene::{self, Idle, Rect, Scene, LOOSE, ORB};
use nacre_core::notch::state::motion as pace;
use nacre_core::notch::trail::Trail;
use nacre_core::quick::When;
use nacre_core::symbols::Sym;
use nacre_ui::glass::{GlassPanel, Tier};
use windows::UI::Composition::{CompositionDrawingSurface, Compositor, ContainerVisual};
use windows_core::Interface;
use windows_numerics::Vector3;

const LABEL: (f32, i32) = (13.5, 650);
const LABEL_BACK: f32 = 3.0;
const STAGGER_MS: u32 = 30;
const APPEAR_MS: u32 = 450;
const LOOSE_MS: u32 = 400;
const LEAVE_MS: u32 = 150;
const HOVER_MS: u32 = 300;
const HOVER: f32 = 1.12;
const PRESS: f32 = 0.92;
const DROP: f32 = 30.0;
const TIP_GAP: f32 = 7.0;
const TIP_H: f32 = 23.0;
const TIP_PAD: f32 = 10.0;
const REACH: f32 = 4.0;
const TEAL: [u8; 3] = [64, 200, 224];
const TEAL_INK: [u8; 3] = [0, 38, 46];
const RED: [u8; 3] = [255, 69, 58];

pub struct Area {
    pub rect: Rect,
    pub round: f32,
}

struct Ball {
    holder: ContainerVisual,
    skin: GlassPanel,
    face: ContainerVisual,
    key: String,
    rect: Rect,
    trail: Trail,
    lit: bool,
    shown: bool,
    leaving: bool,
}

pub struct Orbs {
    comp: Compositor,
    root: ContainerVisual,
    tier: Tier,
    balls: Vec<(Scene, Ball)>,
    loose: [Option<(Scene, Ball)>; 2],
    tip: ContainerVisual,
    tip_at: Option<Rect>,
    active: Option<Scene>,
    over: Option<Scene>,
}

pub fn name(s: Scene) -> &'static str {
    tr(match s {
        Scene::Music => "Musik",
        Scene::Focus => "Fokus",
        Scene::Tasks => "Tugas",
        Scene::Shelf => "Rak",
        Scene::Messages => "Pesan",
        Scene::Download => "Unduhan",
        Scene::Meeting => "Rapat",
    })
}

fn at(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

fn zoom(k: f32) -> Vector3 {
    Vector3 { X: k, Y: k, Z: 1.0 }
}

impl Ball {
    fn new(comp: &Compositor, root: &ContainerVisual, tier: Tier, r: Rect, lit: bool) -> windows_core::Result<Ball> {
        let holder = comp.CreateContainerVisual()?;
        holder.SetOpacity(0.0)?;
        root.Children()?.InsertAtTop(&holder)?;
        let skin = GlassPanel::new(comp, &holder, body::glass_params(r.3 / 2.0))?;
        skin.set_rect(0.0, 0.0, r.2, r.3)?;
        let face = comp.CreateContainerVisual()?;
        holder.Children()?.InsertAtTop(&face)?;
        let mut b = Ball { holder, skin, face, key: String::new(), rect: r, trail: Trail::default(), lit, shown: false, leaving: false };
        b.dress(tier);
        b.settle(r);
        Ok(b)
    }

    fn dress(&mut self, tier: Tier) {
        let mut g = body::glass_params(self.rect.3 / 2.0);
        if self.lit {
            g.solid = white(255);
        } else if body::is_black() {
            g.solid.A = 255;
        }
        let plain = self.lit || body::is_black();
        let _ = self.skin.set_params(g);
        let _ = self.skin.set_tier(if plain { Tier::Solid } else { tier });
    }

    fn settle(&mut self, r: Rect) {
        self.rect = r;
        self.trail.rest(r);
        motion::stop(&self.holder, "Offset.X");
        motion::stop(&self.holder, "Offset.Y");
        let _ = self.holder.SetOffset(at(r.0, r.1));
        let _ = self.holder.SetCenterPoint(at(r.2 / 2.0, r.3 / 2.0));
        let _ = self.skin.set_radius(r.3 / 2.0);
        let _ = self.skin.set_rect(0.0, 0.0, r.2, r.3);
    }

    fn go(&mut self, comp: &Compositor, r: Rect, lit: bool, tier: Tier, springy: bool) {
        if lit != self.lit {
            self.lit = lit;
            self.key.clear();
            self.dress(tier);
        }
        if r == self.rect {
            return;
        }
        if !springy {
            return self.settle(r);
        }
        self.rect = r;
        self.trail.step(r);
        let (ratio, period) = (pace::SWAP_RATIO, pace::SWAP_PERIOD_MS);
        if let Ok(o) = self.holder.cast() {
            super::spring(comp, &o, "Offset.X", r.0, ratio, period);
            super::spring(comp, &o, "Offset.Y", r.1, ratio, period);
        }
        let _ = self.holder.SetCenterPoint(at(r.2 / 2.0, r.3 / 2.0));
        let _ = self.skin.animate_rect(0.0, 0.0, r.2, r.3, r.3 / 2.0, ratio, period);
    }

    fn appear(&mut self, comp: &Compositor, delay: u32, ms: u32, drop: f32) {
        (self.shown, self.leaving) = (true, false);
        let (x, y) = (self.rect.0, self.rect.1);
        let _ = self.holder.SetOffset(at(x, y));
        let _ = motion::scalar_by(comp, &self.holder, "Opacity", Some(0.0), 1.0, Move::new(120, delay, SOFT));
        let _ = motion::vec3_by(comp, &self.holder, "Scale", Some(zoom(0.0)), zoom(1.0), Move::new(ms, delay, LIVELY));
        if drop != 0.0 {
            let _ = motion::scalar_by(comp, &self.holder, "Offset.Y", Some(y - drop), y, Move::new(ms, delay, BOUNCE));
        }
    }

    fn vanish(&mut self, comp: &Compositor) {
        if !self.shown {
            return;
        }
        (self.shown, self.leaving) = (false, true);
        let by = Move::new(LEAVE_MS, 0, SOFT);
        let _ = motion::vec3_by(comp, &self.holder, "Scale", None, zoom(0.3), by);
        let _ = motion::scalar_by(comp, &self.holder, "Opacity", None, 0.0, by);
    }

    fn redraw(&mut self, key: String) -> bool {
        if key == self.key {
            return false;
        }
        self.key = key;
        let _ = self.face.Children().and_then(|k| k.RemoveAll());
        true
    }
}

impl Orbs {
    pub fn new(comp: &Compositor, stage: &ContainerVisual, tier: Tier) -> windows_core::Result<Orbs> {
        let root = comp.CreateContainerVisual()?;
        stage.Children()?.InsertAtTop(&root)?;
        let tip = comp.CreateContainerVisual()?;
        tip.SetOpacity(0.0)?;
        root.Children()?.InsertAtTop(&tip)?;
        Ok(Orbs { comp: comp.clone(), root, tier, balls: Vec::new(), loose: [None, None], tip, tip_at: None, active: None, over: None })
    }

    pub fn restyle(&mut self, tier: Tier) {
        self.tier = tier;
        for (_, b) in self.balls.iter_mut().chain(self.loose.iter_mut().flatten()) {
            b.key.clear();
            b.dress(tier);
        }
    }

    pub fn forget(&mut self) {
        for (_, b) in self.balls.drain(..).chain(self.loose.iter_mut().filter_map(|l| l.take())) {
            let _ = self.root.Children().and_then(|k| k.Remove(&b.holder));
        }
        (self.active, self.over) = (None, None);
        self.hide_tip();
    }

    pub fn open(&mut self, p: &Painter, list: &[Scene], active: Scene, mid: f32, panel_h: f32, springy: bool) {
        for (_, b) in self.loose.iter_mut().flatten() {
            b.vanish(&self.comp);
        }
        let here = list.iter().position(|s| *s == active).unwrap_or(0);
        let label = p.measure(name(active), LABEL.0, LABEL.1) / p.dpi;
        let rects = scene::orbs(list.len(), here, label, panel_h / p.dpi);
        let fresh = self.active.is_none();
        for (i, (s, r)) in list.iter().zip(rects).enumerate() {
            let r = (p.px(r.0) + mid, p.px(r.1), p.px(r.2), p.px(r.3));
            let r = (r.0.round(), r.1.round(), r.2.round(), r.3.round());
            let lit = *s == active;
            let slot = match self.balls.iter().position(|(have, _)| have == s) {
                Some(n) => n,
                None => {
                    let Ok(b) = Ball::new(&self.comp, &self.root, self.tier, r, lit) else { continue };
                    self.balls.push((*s, b));
                    self.balls.len() - 1
                }
            };
            let b = &mut self.balls[slot].1;
            let hidden = !b.shown;
            b.go(&self.comp, r, lit, self.tier, springy && !hidden);
            if hidden {
                let delay = if fresh { i as u32 * STAGGER_MS } else { 0 };
                b.appear(&self.comp, delay, if springy { APPEAR_MS } else { 1 }, p.px(DROP));
            }
        }
        for (s, b) in self.balls.iter_mut() {
            if !list.contains(s) {
                b.vanish(&self.comp);
            }
        }
        if self.active != Some(active) {
            self.over = None;
            self.hide_tip();
        }
        self.active = Some(active);
    }

    pub fn close(&mut self) {
        for (_, b) in self.balls.iter_mut() {
            b.vanish(&self.comp);
        }
        (self.active, self.over) = (None, None);
        self.hide_tip();
    }

    pub fn satellites(&mut self, p: &Painter, idle: Idle, mid: f32, rest_w: f32, island: bool, springy: bool) {
        for (i, want) in [idle.left, idle.right].into_iter().enumerate() {
            let r = scene::satellite(rest_w / p.dpi, i == 0, island);
            let r = ((mid + p.px(r.0)).round(), p.px(r.1).round(), p.px(r.2).round(), p.px(r.3).round());
            let Some(s) = want else {
                if let Some((_, b)) = self.loose[i].as_mut() {
                    b.vanish(&self.comp);
                }
                continue;
            };
            if self.loose[i].is_none() {
                self.loose[i] = Ball::new(&self.comp, &self.root, self.tier, r, false).ok().map(|b| (s, b));
            }
            let Some((was, b)) = self.loose[i].as_mut() else { continue };
            *was = s;
            let hidden = !b.shown;
            b.go(&self.comp, r, false, self.tier, springy && !hidden);
            if hidden {
                b.appear(&self.comp, 0, if springy { LOOSE_MS } else { 1 }, 0.0);
            }
        }
    }

    pub fn rects(&self) -> Vec<Rect> {
        self.balls.iter().filter(|(_, b)| b.shown).map(|(_, b)| b.rect).collect()
    }

    pub fn list(&self) -> Vec<(Scene, Rect)> {
        self.balls.iter().filter(|(_, b)| b.shown).map(|(s, b)| (*s, b.rect)).collect()
    }

    pub fn areas(&self, dpi: f32, moving: bool) -> Vec<Area> {
        let pad = REACH * dpi;
        let wide = |r: Rect, (px, py): (f32, f32), round: f32| Area { rect: (r.0 - px, r.1 - py, r.2 + 2.0 * px, r.3 + 2.0 * py), round };
        let ball = |b: &Ball| {
            let grown = |side: f32| pad + side * (HOVER - 1.0) / 2.0;
            let by = (grown(b.rect.2), grown(b.rect.3));
            wide(b.trail.swept().filter(|_| moving).unwrap_or(b.rect), by, b.rect.3 + 2.0 * by.1)
        };
        let every = self.balls.iter().chain(self.loose.iter().flatten());
        let mut out: Vec<Area> = every.filter(|(_, b)| b.shown || (moving && b.leaving)).map(|(_, b)| ball(b)).collect();
        out.extend(self.tip_at.map(|r| wide(r, (pad, pad), 0.0)));
        out
    }

    pub fn settled(&mut self) {
        for (_, b) in self.balls.iter_mut().chain(self.loose.iter_mut().flatten()) {
            b.leaving = false;
            b.trail.rest(b.rect);
        }
    }

    pub fn at(&self, x: f32, y: f32) -> Option<Scene> {
        let list = self.list();
        scene::at(&list.iter().map(|(_, r)| *r).collect::<Vec<_>>(), x, y).and_then(|i| list.get(i)).map(|(s, _)| *s)
    }

    pub fn loose_at(&self, x: f32, y: f32) -> Option<Scene> {
        self.loose.iter().flatten().find(|(_, b)| b.shown && scene::at(&[b.rect], x, y).is_some()).map(|(s, _)| *s)
    }

    fn scale(&self, s: Option<Scene>, k: f32) {
        if let Some((_, b)) = self.balls.iter().find(|(have, b)| Some(*have) == s && b.shown) {
            let _ = motion::vec3_by(&self.comp, &b.holder, "Scale", None, zoom(k), Move::new(HOVER_MS, 0, LIVELY));
        }
    }

    pub fn press(&self, s: Option<Scene>, down: bool) {
        self.scale(s, if down { PRESS } else if s == self.over { HOVER } else { 1.0 });
    }

    pub fn hover(&mut self, p: &mut Painter, s: Option<Scene>, room: f32) -> bool {
        if s == self.over {
            return false;
        }
        self.scale(self.over, 1.0);
        self.over = s;
        self.scale(s, HOVER);
        self.hide_tip();
        let Some((scene, r)) = s.filter(|s| Some(*s) != self.active).and_then(|s| self.list().into_iter().find(|(have, _)| *have == s)) else { return true };
        let label = name(scene);
        let w = p.measure(label, 12.0, 600) + p.px(2.0 * TIP_PAD);
        let x = (r.0 + r.2 / 2.0 - w / 2.0).clamp(0.0, (room - w).max(0.0)).round();
        let (y, h) = ((r.1 + r.3 + p.px(TIP_GAP)).round(), p.px(TIP_H).round());
        p.rect(&self.tip, x, y, w, h, p.px(9.0), rgb([0, 0, 0], 184));
        line(p, &self.tip, label, x + w / 2.0, y + h / 2.0, w, ink(12.0, 600, 1.0).center());
        let _ = motion::scalar_by(&self.comp, &self.tip, "Opacity", Some(0.0), 1.0, Move::new(150, 0, SOFT));
        self.tip_at = Some((x, y, w, h));
        true
    }

    fn hide_tip(&mut self) {
        self.tip_at = None;
        let _ = self.tip.Children().and_then(|k| k.RemoveAll());
    }

    pub fn paint(&mut self, p: &mut Painter, d: &Data) {
        for (s, b) in self.balls.iter_mut().filter(|(_, b)| b.shown) {
            let f = face(*s, d);
            let key = format!("{}|{}|{:?}", b.lit, f.key(), b.rect.3);
            if !b.redraw(key) {
                continue;
            }
            let (mid, tint) = (p.px(ORB / 2.0), if b.lit { INK } else { WHITE });
            f.draw(p, &b.face, mid, tint, false, d.now_ms);
            if b.lit {
                let x = p.px(ORB - LABEL_BACK);
                line(p, &b.face, name(*s), x, mid, p.px(scene::LABEL_MAX + 4.0), ink(LABEL.0, LABEL.1, 1.0).tint(INK));
            } else if let Some((text, fill, tint)) = &f.badge {
                let h = p.px(17.0);
                let w = (p.measure(text, 11.0, 700) + p.px(8.0)).max(h);
                let x = p.px(ORB - 2.0) - w;
                p.rect(&b.face, x, p.px(2.0), w, h, h / 2.0, rgb(*fill, 255));
                line(p, &b.face, text, x + w / 2.0, p.px(2.0) + h / 2.0, w, ink(11.0, 700, 1.0).tint(*tint).center());
            }
        }
        for (s, b) in self.loose.iter_mut().flatten().filter(|(_, b)| b.shown) {
            let f = face(*s, d);
            if b.redraw(f.key()) {
                f.draw(p, &b.face, p.px(LOOSE / 2.0), WHITE, true, d.now_ms);
            }
        }
    }
}

enum Mark {
    Plain(Sym),
    Ring { part: Option<f32>, tint: [u8; 3], text: String, sym: Option<Sym> },
    Picture { art: Option<CompositionDrawingSurface>, spare: Sym, side: (f32, f32), radius: f32 },
}

struct Face {
    mark: Mark,
    badge: Option<(String, [u8; 3], [u8; 3])>,
}

fn count(n: usize, fill: [u8; 3], tint: [u8; 3]) -> Option<(String, [u8; 3], [u8; 3])> {
    (n > 0).then(|| (if n > 99 { "99+".to_string() } else { n.to_string() }, fill, tint))
}

fn face(s: Scene, d: &Data) -> Face {
    let plain = |sym| Face { mark: Mark::Plain(sym), badge: None };
    match s {
        Scene::Music => match d.media.as_ref().and_then(|m| m.art) {
            Some(a) => Face { mark: Mark::Picture { art: Some(a.clone()), spare: Sym::Note, side: (30.0, 19.0), radius: 8.0 }, badge: None },
            None => plain(Sym::Note),
        },
        Scene::Focus if matches!(d.timer.phase, Phase::Running | Phase::Paused) => {
            let left = d.timer.remaining_secs(d.now_ms);
            Face { mark: Mark::Ring { part: Some(focus_part(d)), tint: ORANGE, text: ((left + 59) / 60).to_string(), sym: None }, badge: None }
        }
        Scene::Focus => plain(Sym::Stopwatch),
        Scene::Tasks => Face { mark: Mark::Plain(Sym::Check), badge: count(d.tasks.open, PINK, WHITE) },
        Scene::Shelf => Face { mark: Mark::Plain(Sym::Tray), badge: count(d.shelf.len(), TEAL, TEAL_INK) },
        Scene::Messages => {
            let art = d.apps.first().and_then(|a| a.logo).cloned();
            let all = d.apps.iter().map(|a| a.count).sum();
            Face { mark: Mark::Picture { art, spare: Sym::Bell, side: (28.0, 19.0), radius: 0.0 }, badge: count(all, RED, WHITE) }
        }
        Scene::Download => {
            let (part, done, up) = d.download.as_ref().map_or((None, false, false), |v| (v.frac, v.done, v.up));
            let sym = if done { Sym::Check } else if up { Sym::ArrowUp } else { Sym::ArrowDown };
            Face { mark: Mark::Ring { part: if done { Some(1.0) } else { part }, tint: BLUE, text: String::new(), sym: Some(sym) }, badge: None }
        }
        Scene::Meeting => match d.meeting.as_ref().map(|m| m.when) {
            Some(When::Soon(m)) => Face { mark: Mark::Ring { part: Some((m as f32 / 10.0).clamp(0.05, 1.0)), tint: GREEN, text: m.to_string(), sym: None }, badge: None },
            _ => plain(Sym::Camera),
        },
    }
}

impl Face {
    fn key(&self) -> String {
        let mark = match &self.mark {
            Mark::Plain(s) => format!("{s:?}"),
            Mark::Ring { part, tint, text, sym } => format!("{:?}{tint:?}{text}{sym:?}", part.map(|v| (v * 120.0) as i32)),
            Mark::Picture { art, .. } => format!("{:?}", art.as_ref().map(|a| a.as_raw())),
        };
        format!("{mark}{:?}", self.badge)
    }

    fn draw(&self, p: &mut Painter, c: &ContainerVisual, mid: f32, tint: [u8; 3], small: bool, now_ms: i64) {
        match &self.mark {
            Mark::Plain(s) => p.sym(c, *s, mid, mid, if small { 14.0 } else { 21.0 }, tint, 1.0),
            Mark::Ring { part, tint: hue, text, sym } => {
                let (r, w) = if small { (11.75, 2.5) } else { (16.5, 3.0) };
                p.ring(c, mid, mid, r, w, 1.0, tint, 46);
                let drawn = p.ring(c, mid, mid, r, w, part.unwrap_or(0.28), *hue, 255);
                if let (None, Some((v, n))) = (part, drawn) {
                    views::spin(p, &v, n, now_ms);
                }
                if let Some(s) = sym {
                    p.sym(c, *s, mid, mid, if small { 12.0 } else { 16.0 }, tint, 1.0);
                }
                let size = if small { 11.0 } else { 12.5 };
                line(p, c, text, mid, mid, p.px(30.0), ink(size, 700, 1.0).tint(tint).center());
            }
            Mark::Picture { art: None, spare, .. } => p.sym(c, *spare, mid, mid, if small { 14.0 } else { 21.0 }, tint, 1.0),
            Mark::Picture { art, spare, side, radius } => {
                let side = if small { side.1 } else { side.0 };
                let half = p.px(side / 2.0);
                picture(p, c, art.as_ref(), *spare, (mid - half, mid - half), side, *radius);
            }
        }
    }
}
