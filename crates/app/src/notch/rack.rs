use super::{kill, post, show, timer, Notch, T_NOTE, WM_CARRY};
use nacre_core::notch::fan;
use nacre_core::notch::state::{Event, Mode};
use nacre_platform::icons::Bitmap;
use std::time::Instant;
use windows::UI::Composition::CompositionDrawingSurface;

pub const NOTE_MS: u32 = 2200;
const TWICE_MS: u128 = 500;
const GHOST: f32 = 84.0;

pub struct Thumb {
    pub surface: CompositionDrawingSurface,
    pub full: bool,
    pub bitmap: Bitmap,
}

#[derive(Default)]
pub struct Rack {
    pick: Option<String>,
    pub flip: bool,
    pub lost: bool,
    tapped: Option<(usize, Instant)>,
    parcel: Option<String>,
    pub away: bool,
}

pub type Parcel = (String, Option<(Bitmap, (i32, i32))>);

impl Notch {
    pub(super) fn rack_pick(&self) -> Option<usize> {
        let items = self.shelf.items();
        self.rack.pick.as_ref().and_then(|p| items.iter().position(|i| i.path == *p)).or((!items.is_empty()).then_some(0))
    }

    pub(super) fn picked_path(&self) -> Option<String> {
        self.rack_pick().and_then(|i| self.shelf.items().get(i)).map(|i| i.path.clone())
    }

    pub(super) fn pick_file(&mut self, i: usize) {
        if self.rack_pick() == Some(i) {
            return;
        }
        self.rack.pick = self.shelf.items().get(i).map(|i| i.path.clone());
        self.send_err = false;
        if self.rack.flip {
            self.stop_send();
        }
        self.refresh();
    }

    pub(super) fn tap_file(&mut self, i: usize) {
        let again = self.rack.tapped.replace((i, Instant::now())).is_some_and(|(k, at)| k == i && at.elapsed().as_millis() < TWICE_MS);
        if again {
            if let Some(f) = self.shelf.items().get(i) {
                nacre_platform::launch::open(&f.path);
            }
        } else {
            self.pick_file(i);
        }
    }

    pub(super) fn leaf_through(&mut self, step: i64) {
        let last = self.shelf.len() as i64 - 1;
        if let Some(i) = self.rack_pick().filter(|_| last > 0) {
            self.pick_file((i as i64 + step).clamp(0, last) as usize);
        }
    }

    pub(super) fn turn_card(&mut self) {
        if self.rack.flip {
            return self.stop_send();
        }
        let Some(path) = self.picked_path() else { return };
        self.rack.flip = self.prepare_send(vec![path], show::CODE * show::TURNED);
        self.held = true;
        self.watch_outside();
        self.refresh();
    }

    pub(super) fn drop_file(&mut self, path: &str) {
        let at = self.rack_pick();
        let own = self.picked_path().as_deref() == Some(path);
        self.shelf.remove(path);
        self.shelf_icons.remove(path);
        self.shelf_asked.remove(path);
        if own {
            if self.rack.flip {
                self.stop_send();
            }
            self.rack.pick = fan::keep(at, self.shelf.len()).and_then(|i| self.shelf.items().get(i)).map(|i| i.path.clone());
        }
        self.refresh();
    }

    pub(super) fn lift_file(&mut self, i: usize) {
        self.grab = None;
        self.rack.parcel = self.shelf.items().get(i).map(|i| i.path.clone());
        self.held = true;
        post(self.hwnd.0 as isize, WM_CARRY);
    }

    pub(super) fn take_parcel(&mut self) -> Option<Parcel> {
        let path = self.rack.parcel.take()?;
        self.rack.away = true;
        let ghost = self.shelf_icons.get(&path).map(|t| {
            let b = &t.bitmap;
            let k = (GHOST * self.dpi / b.w.max(b.h).max(1) as f32).min(1.0);
            let (w, h) = (((b.w as f32 * k) as u32).max(1), ((b.h as f32 * k) as u32).max(1));
            (Bitmap { w, h, bgra: nacre_core::shot::downscale(&b.bgra, b.w, b.h, w, h) }, (w as i32 / 2, h as i32 / 2))
        });
        Some((path, ghost))
    }

    pub(super) fn carried(&mut self, path: &str, gone: bool, dropped: bool) {
        if gone {
            self.rack.lost = !dropped;
            timer(self.hwnd, T_NOTE, NOTE_MS);
            self.drop_file(path);
        }
    }

    pub(super) fn landed(&mut self) {
        self.rack.away = false;
        if self.mode == Mode::Open && !self.tracking && !self.rack.lost {
            self.held = false;
            self.dispatch(Event::Leave);
        } else {
            self.watch_outside();
        }
    }

    pub(super) fn forget_note(&mut self) {
        kill(self.hwnd, T_NOTE);
        self.rack.lost = false;
        self.alerts.uncopy();
        self.refresh();
    }
}
