use super::draw::{white, Anchor, Painter, WHITE};
use super::views::{ink, line, rgb, Action, Frame, Region, FILL, FILL_STRONG, INK, SECOND};
use super::{kill, timer, Notch, T_CARET, T_LEAVE};
use crate::prefs::tr;
use nacre_core::i18n::Lang;
use nacre_core::notch::entry::{self, Entry};
use nacre_core::notch::scene::{takes_arrow, Rect, Scene};
use nacre_core::notch::state::{motion, Event, Mode};
use nacre_core::spotfield::Field;
use nacre_core::symbols::Sym;
use nacre_platform::clipboard;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::ContainerVisual;
use windows_numerics::{Vector2, Vector3};

const TEXT: f32 = 14.5;
const LEFT: f32 = 42.0;
const HINT: (f32, i32) = (12.5, 650);
const HINT_PAD: f32 = 24.0;
const RIGHT: f32 = 14.0;
const HINT_H: f32 = 28.0;
const HINT_EDGE: f32 = 7.0;
const CARET_H: f32 = 18.0;
const CARET_W: f32 = 1.5;
const BLINK_MS: u32 = 530;
const MAX_CHARS: usize = 160;

static WANTS_ESC: AtomicBool = AtomicBool::new(false);
static ATE_ESC: AtomicBool = AtomicBool::new(false);
static WANTS_ARROW: AtomicBool = AtomicBool::new(false);
static ATE_ARROW: AtomicU8 = AtomicU8::new(0);

pub fn key(vk: u32, down: bool) -> bool {
    if (VK_LEFT.0 as u32..=VK_DOWN.0 as u32).contains(&vk) {
        return arrow(vk as u16, down);
    }
    if vk != VK_ESCAPE.0 as u32 {
        return false;
    }
    if !down {
        return ATE_ESC.swap(false, Ordering::Relaxed);
    }
    let wanted = WANTS_ESC.load(Ordering::Relaxed);
    if wanted {
        ATE_ESC.store(true, Ordering::Relaxed);
        super::post(super::NOTCH_HWND.load(Ordering::Relaxed), super::WM_ESCAPE);
    }
    wanted || ATE_ESC.load(Ordering::Relaxed)
}

fn arrow(vk: u16, down: bool) -> bool {
    let bit = 1u8 << (vk - VK_LEFT.0);
    if !down {
        return ATE_ARROW.fetch_and(!bit, Ordering::Relaxed) & bit != 0;
    }
    let pressed = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) < 0 });
    if !takes_arrow(WANTS_ARROW.load(Ordering::Relaxed), false, true, pressed) {
        return ATE_ARROW.load(Ordering::Relaxed) & bit != 0;
    }
    ATE_ARROW.fetch_or(bit, Ordering::Relaxed);
    super::post_w(super::NOTCH_HWND.load(Ordering::Relaxed), super::grab::WM_ARROW, vk as usize);
    true
}

#[derive(Default)]
pub struct Typing {
    pub text: Field,
    pub live: bool,
    pub lit: bool,
    pub ring: Option<Action>,
    prev: isize,
    high: Option<u16>,
}

pub struct FieldView {
    pub text: String,
    pub caret: usize,
    pub marked: Option<(usize, usize)>,
    pub live: bool,
    pub lit: bool,
    pub hint: Option<String>,
}

impl Typing {
    pub fn view(&self) -> FieldView {
        let here = self.live && self.ring.is_none();
        FieldView {
            text: self.text.text().to_string(),
            caret: self.text.caret(),
            marked: self.text.selection().filter(|_| here),
            live: here,
            lit: self.lit,
            hint: hint(self.text.text()),
        }
    }
}

fn hint(text: &str) -> Option<String> {
    let lang = crate::tasks::lang();
    let now = crate::tasks::now();
    Some(match entry::read(text, now)? {
        Entry::Focus(m) => match lang {
            Lang::Id => format!("Timer {m} menit"),
            Lang::En => format!("{m} min timer"),
            Lang::Es => format!("Timer {m} min"),
        },
        Entry::Task { due: Some(at), .. } => format!("{} {}", tr("Ingatkan"), super::due_text(at)),
        Entry::Task { due: None, .. } => tr("Tugas baru").to_string(),
    })
}

fn upto(p: &Painter, text: &str, n: usize) -> f32 {
    p.measure(&text.chars().take(n).collect::<String>(), TEXT, 400)
}

fn room(p: &Painter, w: f32, v: &FieldView) -> f32 {
    let right = v.hint.as_ref().map_or(p.px(RIGHT), |h| p.measure(h, HINT.0, HINT.1) + p.px(HINT_PAD + HINT_EDGE + 8.0));
    (w - p.px(LEFT) - right).max(p.px(20.0))
}

fn shift(p: &Painter, room: f32, v: &FieldView) -> f32 {
    (upto(p, &v.text, v.caret) + p.px(CARET_W) - room).max(0.0)
}

pub fn draw(p: &mut Painter, c: &ContainerVisual, f: Frame, r: Rect, v: &FieldView, regions: &mut Vec<Region>) {
    let (x, y, w, h) = (f.x0 + p.px(r.0), p.px(r.1), p.px(r.2), p.px(r.3));
    let cy = y + h / 2.0;
    p.rect(c, x, y, w, h, h / 2.0, white(if v.live { FILL_STRONG } else { FILL }));
    p.sym(c, Sym::Plus, x + p.px(23.0), cy, 18.0, WHITE, SECOND);
    let left = x + p.px(LEFT);
    if let Some(hint) = &v.hint {
        let (tw, th) = (p.measure(hint, HINT.0, HINT.1) + p.px(HINT_PAD), p.px(HINT_H));
        let hx = x + w - p.px(HINT_EDGE) - tw;
        p.rect(c, hx, cy - th / 2.0, tw, th, th / 2.0, white(255));
        line(p, c, hint, hx + tw / 2.0, cy, tw, ink(HINT.0, HINT.1, 1.0).tint(INK).center());
    }
    regions.push(Region { x, y, w, h, action: Action::Field, vis: None, fill: None });
    let room = room(p, w, v);
    if v.text.is_empty() {
        line(p, c, tr("Tambah tugas, atau 25m untuk timer"), left + p.px(2.0), cy, room, ink(TEXT, 400, SECOND));
    }
    let width = |p: &Painter, n: usize| upto(p, &v.text, n);
    let at = width(p, v.caret);
    let shift = shift(p, room, v);
    let inner = || -> windows_core::Result<ContainerVisual> {
        let b = p.comp.CreateContainerVisual()?;
        b.SetOffset(Vector3 { X: left, Y: y, Z: 0.0 })?;
        b.SetSize(Vector2 { X: room, Y: h })?;
        b.SetClip(&p.comp.CreateInsetClip()?)?;
        c.Children()?.InsertAtTop(&b)?;
        Ok(b)
    };
    let Ok(b) = inner() else { return };
    if let Some((from, to)) = v.marked {
        let (a, z) = (width(p, from) - shift, width(p, to) - shift);
        p.rect(&b, a, h / 2.0 - p.px(CARET_H / 2.0 + 1.0), z - a, p.px(CARET_H + 2.0), p.px(3.0), rgb(crate::prefs::accent(), 150));
    }
    if !v.text.is_empty() {
        let all = p.measure(&v.text, TEXT, 400);
        p.text(&b, &v.text, -shift, h / 2.0 - p.px(TEXT) * 0.65, TEXT, 400, WHITE, 1.0, Anchor::Left, all + p.px(6.0));
    }
    if v.live && v.lit && v.marked.is_none() {
        p.rect(&b, at - shift, h / 2.0 - p.px(CARET_H / 2.0), p.px(CARET_W), p.px(CARET_H), 0.0, white(240));
    }
}

fn held(k: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(k.0 as i32) < 0 }
}

impl Notch {
    pub(super) fn sync_escape(&self) {
        let open = self.shown && self.mode == Mode::Open;
        WANTS_ESC.store(open && !self.typing.live, Ordering::Relaxed);
        WANTS_ARROW.store(takes_arrow(open, self.typing.live, self.tracking, false), Ordering::Relaxed);
    }

    pub(super) fn on_escape(&mut self) {
        self.held = false;
        self.dispatch(Event::Escape);
    }

    pub(super) fn place_caret(&mut self, x: f32) {
        let Some((left, w)) = self.regions.iter().find(|r| r.action == Action::Field).map(|r| (r.x + self.paint.px(LEFT), r.w)) else { return };
        let v = self.typing.view();
        let want = x - left + shift(&self.paint, room(&self.paint, w, &v), &v);
        let near = |n: usize| (upto(&self.paint, &v.text, n) - want).abs();
        let at = (0..=v.text.chars().count()).min_by(|a, b| near(*a).total_cmp(&near(*b))).unwrap_or(0);
        self.typing.text.place(at, false);
        self.render();
    }

    pub(super) fn take_keys(&mut self) {
        self.scene = Some(Scene::Tasks);
        if self.mode != Mode::Open {
            self.sheet = None;
            self.dispatch(Event::Click);
        }
        self.held = true;
        kill(self.hwnd, T_LEAVE);
        self.typing.ring = None;
        self.typing.lit = true;
        self.typing.high = None;
        if !self.typing.live {
            self.typing.live = true;
            unsafe {
                let fg = GetForegroundWindow();
                self.typing.prev = if fg == self.hwnd { 0 } else { fg.0 as isize };
                let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex & !(WS_EX_NOACTIVATE.0 as isize));
                let _ = SetForegroundWindow(self.hwnd);
                let _ = SetFocus(Some(self.hwnd));
            }
            self.update_visibility();
        }
        timer(self.hwnd, T_CARET, BLINK_MS);
        self.refresh();
    }

    pub(super) fn drop_keys(&mut self) {
        if !self.typing.live {
            return;
        }
        self.typing.live = false;
        self.typing.ring = None;
        kill(self.hwnd, T_CARET);
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE.0 as isize);
            let prev = HWND(std::mem::take(&mut self.typing.prev) as *mut _);
            if GetForegroundWindow() == self.hwnd && !prev.is_invalid() && IsWindow(Some(prev)).as_bool() {
                let _ = SetForegroundWindow(prev);
            }
        }
        if !self.tracking && self.mode == Mode::Open {
            self.held = false;
            timer(self.hwnd, T_LEAVE, motion::LEAVE_GRACE_MS);
        }
        self.refresh();
    }

    pub(super) fn blink(&mut self) {
        if self.typing.live {
            self.typing.lit = !self.typing.lit;
            timer(self.hwnd, T_CARET, BLINK_MS);
            self.render();
        }
    }

    fn typed(&mut self) {
        self.typing.lit = true;
        timer(self.hwnd, T_CARET, BLINK_MS);
        self.refresh();
    }

    fn insert(&mut self, text: &str) {
        let room = MAX_CHARS.saturating_sub(self.typing.text.text().chars().count());
        let clean: String = text.chars().take(room).collect();
        self.typing.text.insert(&clean);
        self.typed();
    }

    pub(super) fn on_char(&mut self, unit: u16) {
        if !self.typing.live || self.typing.ring.is_some() {
            return;
        }
        match unit {
            13 => self.submit(),
            0xD800..=0xDBFF => self.typing.high = Some(unit),
            0xDC00..=0xDFFF => {
                if let Some(s) = self.typing.high.take().and_then(|hi| String::from_utf16(&[hi, unit]).ok()) {
                    self.insert(&s);
                }
            }
            u if u >= 32 && u != 127 => {
                if let Some(ch) = char::from_u32(u as u32) {
                    self.insert(&ch.to_string());
                }
            }
            _ => {}
        }
    }

    fn submit(&mut self) {
        let Some(e) = entry::read(self.typing.text.text(), crate::tasks::now()) else { return };
        match e {
            Entry::Focus(minutes) => {
                self.typing.text.clear();
                self.start_focus(Some(minutes as i64));
            }
            Entry::Task { .. } => {
                let text = self.typing.text.text().to_string();
                if crate::tasks::with(|l| l.add(&text, crate::tasks::now())).is_none() {
                    return;
                }
                self.typing.text.clear();
                self.scene = Some(Scene::Tasks);
                crate::tasks::changed();
            }
        }
        self.typed();
    }

    pub(super) fn on_key(&mut self, vk: u16) {
        if !self.typing.live {
            return;
        }
        let (vk, word, keep) = (VIRTUAL_KEY(vk), held(VK_CONTROL) && !held(VK_MENU), held(VK_SHIFT));
        match (vk, self.typing.ring) {
            (VK_ESCAPE, _) => {
                self.drop_keys();
                self.on_escape();
            }
            (VK_TAB, _) => self.step_ring(keep),
            (VK_RETURN | VK_SPACE, Some(a)) => self.press(a, None),
            (VK_RIGHT | VK_DOWN, Some(_)) => self.step_ring(false),
            (VK_LEFT | VK_UP, Some(_)) => self.step_ring(true),
            (_, Some(_)) => {}
            (VK_BACK, None) => {
                self.typing.text.backspace(word);
                self.typed();
            }
            (VK_DELETE, None) => {
                self.typing.text.delete(word);
                self.typed();
            }
            (VK_LEFT, None) => {
                self.typing.text.left(word, keep);
                self.typed();
            }
            (VK_RIGHT, None) => {
                self.typing.text.right(word, keep);
                self.typed();
            }
            (VK_HOME, None) => {
                self.typing.text.home(keep);
                self.typed();
            }
            (VK_END, None) => {
                self.typing.text.end(keep);
                self.typed();
            }
            (VK_A, None) if word => {
                self.typing.text.select_all();
                self.typed();
            }
            (VK_C | VK_X, None) if word && self.typing.text.selection().is_some() => {
                clipboard::copy_text(&self.typing.text.selected());
                if vk == VK_X {
                    self.typing.text.backspace(false);
                    self.typed();
                }
            }
            (VK_V, None) if word => {
                if let Some(t) = clipboard::paste_text() {
                    self.insert(&t);
                }
            }
            _ => {}
        }
    }

    fn step_ring(&mut self, back: bool) {
        let mut stops: Vec<(f32, f32, Action)> = self.regions.iter().filter(|r| !matches!(r.action, Action::Seek(..))).map(|r| ((r.y + r.h / 2.0).round(), r.x, r.action)).collect();
        stops.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let n = stops.len();
        if n == 0 {
            return;
        }
        let here = self.typing.ring.unwrap_or(Action::Field);
        let at = stops.iter().position(|s| s.2 == here).unwrap_or(0);
        let next = stops[(at + if back { n - 1 } else { 1 }) % n].2;
        self.typing.ring = (next != Action::Field).then_some(next);
        self.typed();
    }
}
