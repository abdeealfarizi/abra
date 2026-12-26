use super::views::Action;
use super::{timer, Notch, WM_ESCAPE};
use nacre_core::island::timer::Phase;
use nacre_core::notch::{deck, dial};
use nacre_core::notch::scene::{self, Scene};
use nacre_core::notch::state::Mode;
use nacre_platform::media::Command;
use std::time::Instant;
use windows_numerics::Vector3;

pub const WM_ARROW: u32 = WM_ESCAPE + 1;
const PRESS: f32 = 0.94;
const PRESS_ICON: f32 = 0.84;
const DIAL_CORE: f32 = 24.0;
const ARROWS: [u16; 4] = [0x25, 0x26, 0x27, 0x28];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grab {
    Seek { x: f32, w: f32, part: f32 },
    Orb(Scene),
    Press(Action),
    Dial { raw: f32, angle: f32 },
    File { i: usize, x: f32, y: f32 },
    News { id: u32, x: f32, dx: f32, moved: bool },
}

impl Notch {
    pub(super) fn on_down(&mut self, x: f32, y: f32) -> bool {
        if let Some(s) = self.orbs.as_ref().and_then(|o| o.at(x, y)) {
            if let Some(o) = &self.orbs {
                o.press(Some(s), true);
            }
            self.grab = Some(Grab::Orb(s));
            return true;
        }
        match self.regions.iter().find(|r| r.hit(x, y)).map(|r| r.action) {
            Some(Action::Seek(sx, w)) => {
                self.grab = Some(Grab::Seek { x: sx, w, part: ((x - sx) / w).clamp(0.0, 1.0) });
                self.render();
                true
            }
            Some(Action::Dial) => {
                self.hold_dial(x, y);
                true
            }
            Some(Action::ShelfItem(i)) if self.mode == Mode::Open => {
                self.grab = Some(Grab::File { i, x, y });
                true
            }
            Some(Action::News(id)) if self.mode == Mode::Open => {
                self.grab = Some(Grab::News { id, x, dx: 0.0, moved: false });
                true
            }
            Some(a) if self.mode == Mode::Open && a != Action::Field => {
                self.grab = Some(Grab::Press(a));
                self.squeeze(a, true);
                true
            }
            _ => false,
        }
    }

    pub(super) fn on_drag(&mut self, x: f32, y: f32) {
        let spin = self.spin(x, y);
        let slack = deck::DRAG_START * self.dpi;
        match self.grab.as_mut() {
            Some(Grab::Seek { x: sx, w, part }) => {
                *part = ((x - *sx) / *w).clamp(0.0, 1.0);
                self.render();
            }
            Some(Grab::Dial { raw, angle }) => {
                let Some(to) = spin else { return };
                *raw = dial::turned(*raw, *angle, to);
                *angle = to;
                let minutes = dial::shown(*raw);
                self.set_minutes(minutes);
            }
            Some(Grab::File { i, x: x0, y: y0 }) => {
                let (i, far) = (*i, (x - *x0).hypot(y - *y0) > slack);
                if far {
                    self.lift_file(i);
                }
            }
            Some(Grab::News { x: x0, dx, moved, .. }) => {
                *dx = x - *x0;
                *moved |= dx.abs() > slack;
                if *moved {
                    self.render();
                }
            }
            _ => {}
        }
    }

    fn spin(&self, x: f32, y: f32) -> Option<f32> {
        let r = self.regions.iter().find(|r| r.action == Action::Dial)?;
        let (dx, dy) = (x - r.x - r.w / 2.0, y - r.y - r.h / 2.0);
        (dx.hypot(dy) >= DIAL_CORE * self.dpi).then(|| dial::angle(dx, dy))
    }

    fn hold_dial(&mut self, x: f32, y: f32) {
        self.held = true;
        self.watch_outside();
        let Some(angle) = self.spin(x, y) else { return };
        let raw = dial::minutes_at(angle);
        self.grab = Some(Grab::Dial { raw, angle });
        self.set_minutes(dial::shown(raw));
    }

    fn set_minutes(&mut self, minutes: u8) {
        let now = self.now_ms();
        let running = self.timer.phase == Phase::Running;
        if !running && self.timer.remaining_ms(now) == minutes as i64 * 60_000 {
            return;
        }
        self.timer.dialed(minutes as i64, now);
        self.sync_tick();
        self.refresh();
    }

    pub(super) fn nudge(&mut self, minutes: i64) {
        self.timer.nudge(minutes, self.now_ms());
        self.save_focus();
        self.refresh();
    }

    pub(super) fn over_dial(&self, x: f32, y: f32) -> bool {
        self.regions.iter().any(|r| r.action == Action::Dial && r.hit(x, y))
    }

    pub(super) fn on_up(&mut self, x: f32, y: f32) -> bool {
        match self.grab.take() {
            Some(Grab::Orb(s)) => {
                let same = self.orbs.as_ref().and_then(|o| o.at(x, y)) == Some(s);
                if let Some(o) = &self.orbs {
                    o.press(Some(s), false);
                }
                if same {
                    self.held = true;
                    self.watch_outside();
                    self.go(s);
                }
                true
            }
            Some(Grab::Seek { part, .. }) => {
                if self.dur_ms > 0 {
                    let ms = (self.dur_ms as f32 * part) as i64;
                    let _ = self.media.commands.send(Command::SeekMs(ms));
                    self.pos_ms = ms;
                    self.pos_at = Instant::now();
                }
                self.render();
                self.schedule_lyric();
                true
            }
            Some(Grab::Dial { .. }) => {
                self.save_focus();
                self.refresh();
                true
            }
            Some(Grab::File { i, .. }) => {
                self.held = true;
                self.watch_outside();
                self.tap_file(i);
                true
            }
            Some(Grab::News { id, dx, moved, .. }) => {
                self.held = true;
                self.watch_outside();
                let inside = self.regions.iter().any(|r| r.action == Action::News(id) && r.hit(x, y));
                match deck::let_go(dx / self.dpi, moved, inside) {
                    deck::Fate::Open => self.open_news(id),
                    deck::Fate::Toss => self.toss_news(id),
                    deck::Fate::Back => self.render(),
                }
                true
            }
            Some(Grab::Press(a)) => {
                self.squeeze(a, false);
                let same = self.regions.iter().find(|r| r.hit(x, y)).is_some_and(|r| r.action == a);
                !same
            }
            None => false,
        }
    }

    fn squeeze(&mut self, a: Action, down: bool) {
        if self.canvas.is_some() {
            self.render();
        }
        let Some(r) = self.regions.iter().find(|r| r.action == a) else { return };
        let Some(v) = &r.vis else { return };
        let round = (r.w - r.h).abs() < 1.0;
        let to = match (down, self.hover_act == Some(a)) {
            (true, _) if round => PRESS_ICON,
            (true, _) => PRESS,
            (false, true) => super::hover_scale(a),
            (false, false) => 1.0,
        };
        let _ = crate::motion::hover_pop(&self.paint.comp, v, Vector3 { X: r.x + r.w / 2.0, Y: r.y + r.h / 2.0, Z: 0.0 }, to);
    }

    pub(super) fn go(&mut self, s: Scene) {
        if s != Scene::Tasks {
            self.drop_keys();
        }
        self.scene = Some(s);
        self.refresh();
    }

    pub(super) fn on_arrow(&mut self, vk: u16) {
        if self.mode != Mode::Open || self.sheet.is_some() || self.grab.is_some() {
            return;
        }
        self.held = true;
        self.watch_outside();
        match ARROWS.iter().position(|a| *a == vk) {
            Some(i @ (0 | 2)) => {
                let list = scene::scenes(&self.feed_now());
                let from = self.scene.unwrap_or(Scene::Tasks);
                self.go(scene::turn(&list, from, if i == 0 { -1 } else { 1 }));
            }
            Some(i) if self.scene == Some(Scene::Focus) => self.nudge(if i == 1 { 1 } else { -1 }),
            _ => {}
        }
    }

    pub(super) fn keep_region(&self) {
        timer(self.hwnd, super::T_REGION, 700);
    }
}
