use super::rows::{RKind, Run};
use super::{hit, Filter, HitKind, Rect, Spot, Token, BUTTONS};
use nacre_core::spotlayout as lay;
use nacre_core::spotlight::{self as model, Mode, ACTIONS};
use nacre_platform::clipboard;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const NOTCH: f32 = 72.0;
const KEY_LEN: usize = 6;

fn held(k: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(k.0 as i32) < 0 }
}

pub fn ctrl() -> bool {
    held(VK_CONTROL) && !held(VK_MENU)
}

pub fn shift() -> bool {
    held(VK_SHIFT)
}

impl Spot {
    fn typed(&mut self) {
        self.keyed = !self.field.is_empty();
        if matches!(self.mode, Mode::Search | Mode::Files) {
            self.request_files();
        }
        self.rebuild_rows();
        self.render();
    }

    pub(super) fn letter(&mut self, ch: char) {
        if self.editing.is_some() {
            if ch.is_ascii_alphanumeric() && self.edit_buf.len() < KEY_LEN {
                self.edit_buf.push(ch.to_ascii_lowercase());
                self.render();
            }
            return;
        }
        self.field.insert(&ch.to_string());
        self.typed();
    }

    pub(super) fn key(&mut self, vk: u16) -> Run {
        let vk = VIRTUAL_KEY(vk);
        if self.editing.is_some() {
            match vk {
                VK_ESCAPE => self.finish_edit_key(false),
                VK_RETURN => self.finish_edit_key(true),
                VK_BACK => {
                    self.edit_buf.pop();
                    self.render();
                }
                _ => {}
            }
            return Run::Nothing;
        }
        let (word, keep) = (ctrl(), shift());
        if word && self.command(vk) {
            return Run::Nothing;
        }
        match vk {
            VK_ESCAPE => return self.step_back(),
            VK_RETURN => return self.take_run(),
            VK_TAB if matches!(self.mode, Mode::Actions | Mode::Search) => self.start_edit_key(),
            VK_BACK => self.erase(word),
            VK_DELETE => self.erase_ahead(word),
            VK_DOWN => self.move_sel(0, 1),
            VK_UP => self.move_sel(0, -1),
            VK_LEFT | VK_RIGHT if self.as_grid() && !word && !keep => self.move_sel(if vk == VK_LEFT { -1 } else { 1 }, 0),
            VK_LEFT => {
                self.field.left(word, keep);
                self.render();
            }
            VK_RIGHT => {
                self.field.right(word, keep);
                self.render();
            }
            VK_HOME => {
                self.field.home(keep);
                self.render();
            }
            VK_END => {
                self.field.end(keep);
                self.render();
            }
            _ => {}
        }
        Run::Nothing
    }

    fn command(&mut self, vk: VIRTUAL_KEY) -> bool {
        match vk {
            VK_1 | VK_2 | VK_3 | VK_4 => {
                if let Some(m) = Mode::from_digit((vk.0 - VK_0.0) as u32) {
                    self.set_mode(m);
                }
            }
            VK_A => {
                self.field.select_all();
                self.render();
            }
            VK_C => self.copy_choice(),
            VK_X => {
                if self.field.selection().is_some() {
                    clipboard::copy_text(&self.field.selected());
                    self.field.backspace(false);
                    self.typed();
                }
            }
            VK_V => {
                if let Some(t) = clipboard::paste_text() {
                    self.field.insert(&t);
                    self.typed();
                }
            }
            _ => return false,
        }
        true
    }

    fn copy_choice(&self) {
        if self.field.selection().is_some() {
            clipboard::copy_text(&self.field.selected());
        } else if let Some(r) = self.rows.get(self.sel).filter(|r| r.kind == RKind::Calc) {
            clipboard::copy_text(r.title.trim_start_matches(['=', ' ']));
        }
    }

    fn step_back(&mut self) -> Run {
        if !self.field.is_empty() || self.token.is_some() {
            self.field.clear();
            self.token = None;
            self.typed();
            return Run::Nothing;
        }
        if self.mode != Mode::Search {
            self.set_mode(Mode::Search);
            return Run::Nothing;
        }
        Run::Close
    }

    fn erase(&mut self, word: bool) {
        if self.field.backspace(word) || self.field.is_empty() && self.token.take().is_some() {
            self.typed();
        } else if self.field.is_empty() && self.mode != Mode::Search {
            self.set_mode(Mode::Search);
        }
    }

    fn erase_ahead(&mut self, word: bool) {
        if self.field.delete(word) {
            self.typed();
            return;
        }
        let Some(RKind::Task(id)) = self.rows.get(self.sel).map(|r| r.kind.clone()) else { return };
        crate::tasks::with(|l| l.remove(id));
        crate::notch::dismiss_pill(&format!("todo:{id}"));
        crate::tasks::changed();
        self.rebuild_keeping();
        self.render();
    }

    fn move_sel(&mut self, dx: i32, dy: i32) {
        if self.rows.is_empty() {
            return;
        }
        if self.as_grid() && !self.keyed {
            self.keyed = true;
        } else {
            self.sel = lay::step(&self.plan.cells, self.sel, dx, dy);
        }
        let first = self.plan.cells.first().map_or(0.0, |c| c.y);
        if let Some(cell) = self.plan.cells.get(self.sel) {
            let bottom = self.panel_h();
            self.scroll = if cell.y <= first { 0.0 } else { lay::reveal(self.scroll, cell, self.view_top(), bottom, lay::scroll_max(self.plan.end, bottom)) };
        }
        self.render();
    }

    fn start_edit_key(&mut self) {
        let Some(RKind::Action(i)) = self.rows.get(self.sel).map(|r| r.kind.clone()) else { return };
        let Some(a) = ACTIONS.get(i) else { return };
        self.edit_buf = model::key_of(a, &self.quick).to_string();
        self.editing = Some(i);
        self.render();
    }

    fn finish_edit_key(&mut self, save: bool) {
        if let Some(a) = self.editing.filter(|_| save).and_then(|i| ACTIONS.get(i)) {
            self.quick.insert(a.id.to_string(), self.edit_buf.trim().to_lowercase());
            let _ = std::fs::write(super::quick_file(), model::quick_keys_to_text(&self.quick));
        }
        self.editing = None;
        self.edit_buf.clear();
        self.rebuild_keeping();
        self.render();
    }

    pub(super) fn wheel(&mut self, y: f32, turn: f32, sideways: bool) {
        if self.compact() {
            return;
        }
        let over_chips = !self.chip_items().is_empty() && y >= lay::BAR * self.dpi && y < self.view_top() * self.dpi;
        if sideways || over_chips {
            self.chip_scroll += if sideways { turn } else { -turn } * NOTCH;
        } else {
            self.scroll = (self.scroll - turn * NOTCH).clamp(0.0, lay::scroll_max(self.plan.end, self.panel_h()));
        }
        self.render();
    }

    pub(super) fn over_text(&self, x: f32, y: f32) -> bool {
        let right = if self.compact() && self.buttons { lay::SMALL_BAR } else { lay::TOP_ICON_X - 20.0 };
        y >= 0.0 && y < lay::BAR * self.dpi && x >= self.field_at.0 - 6.0 * self.dpi && x < right * self.dpi
    }

    fn caret_near(&self, x: f32) -> usize {
        let at = x - self.field_at.0 + self.field_at.1;
        let far = |s: &f32| (s - at).abs();
        self.stops.iter().enumerate().min_by(|(_, a), (_, b)| far(a).total_cmp(&far(b))).map_or(0, |(i, _)| i)
    }

    pub(super) fn press(&mut self, x: f32, y: f32) -> bool {
        if self.field.is_empty() || !self.over_text(x, y) {
            return false;
        }
        self.field.place(self.caret_near(x), shift());
        self.dragging = true;
        self.render();
        true
    }

    fn at(&self, x: f32, y: f32, wanted: impl Fn(&HitKind) -> bool) -> Option<HitKind> {
        self.hits.iter().find(|(r, k): &&(Rect, HitKind)| hit(*r, x, y) && wanted(k)).map(|(_, k)| *k)
    }

    pub(super) fn hover(&mut self, x: f32, y: f32) {
        if self.dragging {
            self.field.place(self.caret_near(x), true);
            self.render();
            return;
        }
        if self.mouse == (x, y) {
            return;
        }
        self.mouse = (x, y);
        if self.compact() {
            let over = self.at(x, y, |k| matches!(k, HitKind::Mode(_)));
            let mode = if let Some(HitKind::Mode(m)) = over { Some(m) } else { None };
            if !self.buttons || mode != self.hover_mode {
                self.buttons = true;
                self.hover_mode = mode;
                self.render();
                self.show_glow();
            }
            return;
        }
        let woke = !std::mem::replace(&mut self.awake, true);
        let over = self.at(x, y, |k| matches!(k, HitKind::Pickable(_)));
        let moved = match over {
            Some(HitKind::Pickable(i)) if i != self.sel || (self.keyed && self.as_grid()) => {
                self.sel = i;
                self.keyed = false;
                true
            }
            _ => false,
        };
        if woke || moved {
            self.render();
        }
    }

    pub(super) fn leave(&mut self) {
        self.tracking = false;
        let was = std::mem::replace(&mut self.awake, false);
        if self.compact() && self.buttons {
            self.buttons = false;
            self.hover_mode = None;
            self.render();
        } else if was {
            self.render();
        }
    }

    pub(super) fn click(&mut self, x: f32, y: f32) -> Run {
        let Some(k) = self.at(x, y, |_| true) else { return Run::Nothing };
        match k {
            HitKind::Mode(m) => self.set_mode(m),
            HitKind::Pick(t) => {
                self.token = Some(t);
                self.chip_scroll = 0.0;
                if matches!(t, Token::Filter(Filter::Files) | Token::Type(_)) {
                    self.request_recents();
                }
                self.rebuild_rows();
                self.render();
            }
            HitKind::More => self.open_more(),
            HitKind::Pickable(i) => {
                self.sel = i;
                self.keyed = true;
                return self.take_run();
            }
            HitKind::CopyRow(i) => {
                return match self.rows.get(i).map(|r| (r.kind.clone(), r.path.clone())) {
                    Some((RKind::ClipImage(id, ..), _)) => Run::CopyImage(id),
                    Some((_, text)) => Run::Copy(text),
                    None => Run::Nothing,
                };
            }
            HitKind::PinRow(i) => {
                let Some(r) = self.rows.get(i) else { return Run::Nothing };
                let e = match r.kind {
                    RKind::ClipImage(id, w, h) => clipboard::Entry { at: 0, text: String::new(), image: Some((id, w, h)) },
                    _ => clipboard::Entry { at: 0, text: r.path.clone(), image: None },
                };
                clipboard::toggle_pin(&e);
                self.rebuild_keeping();
                self.render();
            }
        }
        Run::Nothing
    }

    pub(super) fn button_hits(&mut self) {
        let d = self.dpi;
        for (i, m) in BUTTONS.into_iter().enumerate() {
            let c = lay::button(i);
            self.hits.push(((c.x * d, c.y * d, c.w * d, c.h * d), HitKind::Mode(m)));
        }
    }
}
