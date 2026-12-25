//! Notification-area icons drawn in the Rail (opt-in: `rail_tray`).
//!
//! The icons come from `nacre_platform::shell::tray`, which owns ABRA's
//! `Shell_TrayWnd` and forwards everything to Explorer. Each icon lives either
//! in the Rail or in the flyout behind the chevron; the choice and the order
//! are kept in `tray.txt` (see `nacre_core::tray::Store`). Icons are moved by
//! dragging them between the Rail and the flyout, as on Windows 11, because
//! every click belongs to the app. Settings › Rail has the same choice as a
//! list of switches.

use super::*;
use nacre_core::tray::{self as model, Button, Phase, Store};
use nacre_platform::shell::tray as host;
use crate::dock::tooltip::Tooltip;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetDoubleClickTime, ReleaseCapture, SetCapture};

pub(super) const TRAY0: u32 = 400;
const TRAY_MAX: u32 = 160;
pub(super) const TRAY_MORE: u32 = 16;
pub(super) const WM_TRAYCHG: u32 = WM_APP + 77;
/// Timer on the control window that coalesces bursts of icon changes.
pub(super) const T_TRAYCHG: usize = 18;
/// Timer on the Rail window: show the name of the icon under the cursor.
pub(super) const T_TRAYTIP: usize = 19;
/// Timer on the control window: try to start the tray host again later.
pub(super) const T_TRAYWAIT: usize = 21;
/// Explorer runs the startup programs within its first seconds; starting the
/// host before that is over makes it skip them (seen after sign-out/sign-in).
const EXPLORER_SETTLE_MS: u64 = 60_000;
/// The same wait when Explorer restarts later in the session: the startup
/// programs already ran, it only needs its own taskbar up first.
const RESTART_SETTLE_MS: u64 = 10_000;
static RAN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const TIP_DELAY_MS: u32 = 400;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Src {
    Rail,
    Fly,
}

#[derive(Clone, Copy)]
struct Press {
    /// Hash of the icon's identity, not its index: the list can change under
    /// the cursor while the button is held (an app re-adding its icon).
    icon: u32,
    src: Src,
    button: Button,
    start: (i32, i32),
    dragging: bool,
    double: bool,
}

struct Fly {
    popup: Popup,
    layer: ContainerVisual,
    /// `(icon index, centre x, centre y)` in client pixels.
    cells: Vec<(usize, f32, f32)>,
    cell: f32,
    tracking: bool,
}

/// The name label under a tray icon (the Deck's tooltip, hanging down).
struct Tip(Tooltip);

impl Drop for Tip {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0.hwnd());
        }
    }
}

impl Drop for Fly {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.popup.hwnd);
        }
    }
}

#[derive(Default)]
pub(super) struct RailTray {
    /// Every drawable icon, in the user's order (left to right).
    icons: Vec<host::Icon>,
    /// Indices into `icons` shown in the Rail, left to right.
    rail: Vec<usize>,
    /// Indices into `icons` that live in the flyout (hidden or not fitting).
    fly: Vec<usize>,
    flyout: Option<Fly>,
    press: Option<Press>,
    last_down: Option<(u32, u32, i32, i32)>,
    tip: Option<Tip>,
    /// Icon (identity hash) under the cursor and where: the tooltip's target.
    hover: Option<(Src, u32)>,
}

thread_local! {
    static STORE: RefCell<Option<Store>> = const { RefCell::new(None) };
}

fn store_path() -> std::path::PathBuf {
    crate::paths::config_dir().join("tray.txt")
}

fn with_store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    STORE.with(|c| {
        let mut c = c.borrow_mut();
        let s = c.get_or_insert_with(|| Store::parse(&std::fs::read_to_string(store_path()).unwrap_or_default()));
        f(s)
    })
}

fn save_store() {
    let text = with_store(|s| s.serialize());
    let path = store_path();
    let tmp = path.with_extension("tmp");
    let _ = std::fs::create_dir_all(crate::paths::config_dir());
    match std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &path)) {
        Ok(()) => {}
        Err(e) => log::line("menubar", &format!("tray.txt gagal disimpan: {e}")),
    }
}

fn hash(id: &str) -> u32 {
    let mut h: u32 = 0x811C_9DC5;
    for b in id.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

/// Known tray apps for Settings › Rail: `(id hash, label, visible)`.
pub(super) fn apps() -> Vec<(u32, String, bool)> {
    with_store(|s| s.items.iter().map(|i| (hash(&i.id), if i.label.is_empty() { i.id.clone() } else { i.label.clone() }, i.visible)).collect())
}

/// Flips one app from Settings and redraws the Rail.
pub(super) fn toggle_app(h: u32) {
    let changed = with_store(|s| {
        let Some(id) = s.items.iter().find(|i| hash(&i.id) == h).map(|i| i.id.clone()) else { return false };
        let vis = !s.visible(&id);
        s.set_visible(&id, vis)
    });
    if changed {
        save_store();
        with_bar(|b| {
            b.relayout();
            b.render();
            b.refresh_flyout();
        });
        prefs::broadcast();
    }
}

pub(super) fn is_tray(id: u32) -> bool {
    (TRAY0..TRAY0 + TRAY_MAX).contains(&id) || id == TRAY_MORE
}

/// Starts or stops the tray host so it runs exactly while the Rail is on and
/// the option is enabled. The host lives outside `Bar`, so recreating the Rail
/// (new DPI or monitor) does not re-announce the taskbar.
pub(super) fn sync() {
    let p = prefs::get();
    let want = p.menubar && p.rail_tray;
    if want && !host::is_running() {
        let ctl = BAR_CTL.load(std::sync::atomic::Ordering::Relaxed);
        let settle = if RAN.load(std::sync::atomic::Ordering::Relaxed) { RESTART_SETTLE_MS } else { EXPLORER_SETTLE_MS };
        let wait = match host::explorer_age_ms() {
            None => Some(5_000),
            Some(age) if age < settle => Some(settle - age),
            Some(_) => None,
        };
        if let Some(ms) = wait {
            log::line("menubar", &format!("tray menunggu Explorer {ms} ms"));
            unsafe {
                SetTimer(Some(HWND(ctl as *mut _)), T_TRAYWAIT, ms as u32, None);
            }
            return;
        }
        let px = with_bar(|b| (16.0 * b.dpi).round() as u32).unwrap_or(16);
        host::set_icon_px(px);
        let ok = host::start(move || unsafe {
            let _ = PostMessageW(Some(HWND(ctl as *mut _)), WM_TRAYCHG, WPARAM(0), LPARAM(0));
        });
        if ok {
            RAN.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        log::line("menubar", &format!("tray {}", if ok { "aktif" } else { "gagal" }));
    } else if !want && host::is_running() {
        host::stop();
        with_bar(|b| {
            b.tray = RailTray::default();
            b.relayout();
            b.render();
        });
    }
}

/// `WM_TRAYCHG` on the control window: redraw a moment later, once.
pub(super) fn changed(ctl: HWND) {
    unsafe {
        SetTimer(Some(ctl), T_TRAYCHG, 60, None);
    }
}

fn cursor() -> (i32, i32) {
    let mut pt = windows::Win32::Foundation::POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    (pt.x, pt.y)
}

fn window_rect(h: HWND) -> (i32, i32, i32, i32) {
    let mut r = windows::Win32::Foundation::RECT::default();
    unsafe {
        let _ = GetWindowRect(h, &mut r);
    }
    (r.left, r.top, r.right, r.bottom)
}

fn inside(r: (i32, i32, i32, i32), p: (i32, i32)) -> bool {
    p.0 >= r.0 && p.0 < r.2 && p.1 >= r.1 && p.1 < r.3
}

/// Name for the hover label: the first line of the icon's own tooltip, as
/// Windows shows it (Explorer's volume and Bluetooth icons only have that),
/// else the exe's product name, else the exe name.
fn tip_name(icon: &host::Icon) -> String {
    let tip = icon.tip.lines().next().unwrap_or("").trim();
    if !tip.is_empty() {
        return tip.chars().take(80).collect();
    }
    let f = if icon.exe.is_empty() { String::new() } else { nacre_platform::wins::names::friendly(&icon.exe) };
    if f.trim().is_empty() { icon.label() } else { f.trim().to_string() }
}

impl Bar {
    /// Rebuilds the icon list in the user's order and appends the Rail part
    /// (and the chevron) to the right side, within the width both sides leave.
    pub(super) fn tray_items(&mut self, left: &mut [LItem], right: &mut Vec<LItem>) {
        let mut icons = if host::is_running() { host::icons() } else { vec![] };
        icons.truncate(TRAY_MAX as usize);
        let mut dirty = false;
        let live_ids: Vec<String> = icons.iter().map(|i| i.id.clone()).collect();
        let live: Vec<&str> = live_ids.iter().map(String::as_str).collect();
        with_store(|s| {
            for i in &icons {
                if s.rank(&i.id) == usize::MAX {
                    dirty |= s.see_among(&i.id, &i.label(), &live);
                }
            }
            dirty |= s.drop_twins(&live);
            icons.sort_by_key(|i| s.rank(&i.id));
        });
        if dirty {
            save_store();
        }
        let visible: Vec<usize> = (0..icons.len()).filter(|i| with_store(|s| s.visible(&icons[*i].id))).collect();
        self.tray.icons = icons;
        if self.tray.hover.is_some_and(|(_, h)| self.idx_of(h).is_none()) {
            // The hovered icon is gone (its app quit): drop its name label.
            self.tray_unhover();
        }
        if self.tray.icons.is_empty() {
            self.tray.rail.clear();
            self.tray.fly.clear();
            self.close_flyout();
            return;
        }
        let d = self.dpi;
        let margin = 6.0 * d;
        let sum = |v: &[LItem]| v.iter().map(|i| i.width).sum::<f32>();
        let budget = match services::notch_on(self.area) {
            Some((_, r, _)) => self.screen.0 as f32 - r as f32 - 2.0 * margin - sum(&right[..]) - 8.0 * d,
            None => self.screen.0 as f32 - 2.0 * margin - sum(&left[..]) - sum(&right[..]) - 24.0 * d,
        };
        let (slot, chevron) = (26.0 * d, 22.0 * d);
        let dragging_rail = self.tray.press.is_some_and(|p| p.dragging && p.src == Src::Rail);
        let hidden = visible.len() < self.tray.icons.len();
        let room = if hidden || dragging_rail { budget - chevron } else { budget };
        let (shown, _) = model::fit(visible.len(), slot, chevron, room.max(0.0));
        let cut = visible.len() - shown;
        self.tray.rail = visible[cut..].to_vec();
        let mut fly: Vec<usize> = (0..self.tray.icons.len()).filter(|i| !self.tray.rail.contains(i)).collect();
        fly.sort();
        self.tray.fly = fly;
        for &i in self.tray.rail.iter().rev() {
            right.push(LItem { id: TRAY0 + i as u32, width: slot });
        }
        if !self.tray.fly.is_empty() || dragging_rail {
            right.push(LItem { id: TRAY_MORE, width: chevron });
        }
        if self.tray.fly.is_empty() {
            self.close_flyout();
        }
    }

    /// The icon's bitmap: one colour (`rgb`) like the other Rail items, or the
    /// app's own colours when the user asked for them.
    fn tray_surface(&mut self, idx: usize, rgb: [u8; 3]) -> Option<(CompositionDrawingSurface, i32, i32)> {
        let icon = self.tray.icons.get(idx)?;
        let mono = (!prefs::get().rail_tray_color).then_some(rgb);
        let key = format!("tray|{:?}|{}|{mono:?}", icon.key, icon.stamp);
        if let Some(v) = self.cache.get(&key).cloned() {
            return Some(v);
        }
        let s = match mono {
            Some(rgb) => self.gfx.surface_from_bgra(icon.image.w, icon.image.h, &model::single_colour(&icon.image.bgra, rgb)),
            None => self.gfx.surface_from_bgra(icon.image.w, icon.image.h, &icon.image.bgra),
        }
        .ok()?;
        let v = (s, icon.image.w as i32, icon.image.h as i32);
        self.cache.insert(key, v.clone());
        Some(v)
    }

    fn dragged(&self) -> Option<usize> {
        self.tray.press.filter(|p| p.dragging).and_then(|p| self.idx_of(p.icon))
    }

    pub(super) fn draw_tray(&mut self, id: u32, x: f32, w: f32) {
        if id == TRAY_MORE {
            let open = self.tray.flyout.as_ref().is_some_and(|f| f.popup.is_visible());
            self.draw_glyph(if open { "\u{E70E}" } else { "\u{E70D}" }, x + w / 2.0, 10.0, 0.9);
            return;
        }
        let idx = (id - TRAY0) as usize;
        let Some((surf, iw, ih)) = self.tray_surface(idx, self.fg()) else { return };
        let op = if self.dragged() == Some(idx) { 0.35 } else { 1.0 };
        let layer = self.layer.clone();
        let (ix, iy) = ((x + (w - iw as f32) / 2.0).round(), ((self.h as f32 - ih as f32) / 2.0).round());
        self.sprite(&layer, &surf, ix, iy, iw as f32, ih as f32, op);
    }

    fn open_flyout(&mut self) {
        if self.tray.fly.is_empty() {
            return;
        }
        if self.tray.flyout.is_none() {
            let glass = prefs::glass((10.0, 10.0), 10.0 * self.dpi, prefs::Role::Dark);
            let made = Popup::new(&self.comp, w!("AbraTrayFlyout"), Some(fly_proc), WINDOW_EX_STYLE(0), glass).and_then(|popup| {
                let layer = self.comp.CreateContainerVisual()?;
                popup.content.Children()?.InsertAtTop(&layer)?;
                Ok(Fly { popup, layer, cells: vec![], cell: 32.0 * self.dpi, tracking: false })
            });
            match made {
                Ok(f) => self.tray.flyout = Some(f),
                Err(e) => {
                    log::line("menubar", &format!("tray flyout gagal: {e}"));
                    return;
                }
            }
        }
        self.close_menu();
        self.refresh_flyout();
        if let Some(f) = &self.tray.flyout {
            f.popup.show();
            f.popup.fade_in(&self.comp, true);
            unsafe {
                let _ = SetWindowPos(f.popup.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
        self.render();
    }

    pub(super) fn close_flyout(&mut self) {
        if self.tray.hover.is_some_and(|(src, _)| src == Src::Fly) {
            self.tray_unhover();
        }
        let was = self.tray.flyout.as_ref().is_some_and(|f| f.popup.is_visible());
        if let Some(f) = &self.tray.flyout {
            f.popup.hide();
        }
        if was {
            self.render();
        }
    }

    /// Lays out and draws the open flyout (grid under the chevron).
    pub(super) fn refresh_flyout(&mut self) {
        if self.tray.flyout.is_none() {
            return;
        }
        if self.tray.fly.is_empty() {
            self.close_flyout();
            return;
        }
        let d = self.dpi;
        let n = self.tray.fly.len();
        let cols = n.min(6);
        let rows = n.div_ceil(cols);
        let cell = 32.0 * d;
        let pad = 8.0 * d;
        let (w, h) = ((cols as f32 * cell + 2.0 * pad).round() as i32, (rows as f32 * cell + 2.0 * pad).round() as i32);
        let anchor = self.rect_of(TRAY_MORE).map(|(x, w)| x + w).unwrap_or(self.screen.0 as f32);
        let x = (self.area.x + anchor as i32 - w).clamp(self.area.x, self.area.right() - w);
        let y = self.area.y + self.h + (4.0 * d) as i32;
        let cells: Vec<(usize, f32, f32)> = self
            .tray
            .fly
            .iter()
            .enumerate()
            .map(|(k, &i)| (i, pad + (k % cols) as f32 * cell + cell / 2.0, pad + (k / cols) as f32 * cell + cell / 2.0))
            .collect();
        let dragged = self.dragged();
        let mut draws = Vec::new();
        for &(i, cx, cy) in &cells {
            // The flyout is always dark glass, whatever colour the Rail text has.
            if let Some(s) = self.tray_surface(i, [255, 255, 255]) {
                draws.push((s, cx, cy, if dragged == Some(i) { 0.35 } else { 1.0 }));
            }
        }
        let Some(f) = self.tray.flyout.as_mut() else { return };
        let _ = f.popup.set_rect(x, y, w, h);
        f.cells = cells;
        f.cell = cell;
        let layer = f.layer.clone();
        if let Ok(k) = layer.Children() {
            let _ = k.RemoveAll();
        }
        for ((surf, iw, ih), cx, cy, op) in draws {
            self.sprite(&layer, &surf, (cx - iw as f32 / 2.0).round(), (cy - ih as f32 / 2.0).round(), iw as f32, ih as f32, op);
        }
    }

    fn fly_hit(&self, x: f32, y: f32) -> Option<usize> {
        let f = self.tray.flyout.as_ref()?;
        let half = f.cell / 2.0;
        f.cells.iter().find(|(_, cx, cy)| (x - cx).abs() <= half && (y - cy).abs() <= half).map(|(i, _, _)| *i)
    }

    fn src_hwnd(&self, src: Src) -> Option<HWND> {
        match src {
            Src::Rail => Some(self.popup.hwnd),
            Src::Fly => self.tray.flyout.as_ref().map(|f| f.popup.hwnd),
        }
    }

    fn idx_of(&self, icon: u32) -> Option<usize> {
        self.tray.icons.iter().position(|i| hash(&i.id) == icon)
    }

    fn send_to(&self, icon: u32, button: Button, phase: Phase) {
        if let Some(idx) = self.idx_of(icon) {
            self.send(idx, button, phase);
        }
    }

    fn send(&self, idx: usize, button: Button, phase: Phase) {
        if let Some(icon) = self.tray.icons.get(idx) {
            if !host::click(icon.key, button, phase) {
                log::line("menubar", &format!("tray: klik {phase:?} ke {} tidak terkirim", icon.label()));
            }
        }
    }

    /// Cursor moved over the Rail (`id` = item under it) or the flyout
    /// (`(x, y)` in its client pixels): (re)arms the name tooltip.
    pub(super) fn tray_hover(&mut self, src: Src, id: Option<u32>, x: f32, y: f32) {
        if self.tray.press.is_some() {
            return;
        }
        let idx = match src {
            Src::Rail => id.filter(|i| is_tray(*i) && *i != TRAY_MORE).map(|i| (i - TRAY0) as usize),
            Src::Fly => self.fly_hit(x, y),
        };
        let target = idx.and_then(|i| self.tray.icons.get(i)).map(|i| (src, hash(&i.id)));
        if target == self.tray.hover {
            return;
        }
        let was_shown = self.tip_visible();
        self.tray_unhover();
        self.tray.hover = target;
        if target.is_some() {
            if was_shown {
                // Moving along the icons: follow at once, as the Deck does.
                self.show_tray_tip();
            } else {
                unsafe {
                    SetTimer(Some(self.popup.hwnd), T_TRAYTIP, TIP_DELAY_MS, None);
                }
            }
        }
    }

    /// Cursor left the icons (or a button went down): hide the tooltip.
    pub(super) fn tray_unhover(&mut self) {
        self.tray.hover = None;
        unsafe {
            let _ = KillTimer(Some(self.popup.hwnd), T_TRAYTIP);
        }
        if let Some(t) = &self.tray.tip {
            t.0.hide();
        }
    }

    /// Cursor left the flyout window.
    pub(super) fn fly_leave(&mut self) {
        if let Some(f) = self.tray.flyout.as_mut() {
            f.tracking = false;
        }
        if self.tray.hover.is_some_and(|(src, _)| src == Src::Fly) {
            self.tray_unhover();
        }
    }

    fn tip_visible(&self) -> bool {
        self.tray.tip.as_ref().is_some_and(|t| unsafe { IsWindowVisible(t.0.hwnd()).as_bool() })
    }

    /// The icons changed: redraw the name label in place while it is up, so
    /// a tooltip that changes under the cursor (Explorer's volume % does on
    /// every step) shows the new text without leaving and hovering again.
    pub(super) fn refresh_tray_tip(&mut self) {
        if self.tip_visible() {
            self.show_tray_tip();
        }
    }

    /// `T_TRAYTIP`: shows the program's name under the hovered icon.
    pub(super) fn show_tray_tip(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.popup.hwnd), T_TRAYTIP);
        }
        let Some((src, icon)) = self.tray.hover else { return };
        if self.tray.press.is_some() {
            return;
        }
        let Some(idx) = self.idx_of(icon) else { return };
        let name = tip_name(&self.tray.icons[idx]);
        let gap = (3.0 * self.dpi) as i32;
        let anchor = match src {
            Src::Rail => self.rect_of(TRAY0 + idx as u32).map(|(x, w)| (self.area.x + (x + w / 2.0) as i32, self.area.y + self.h + gap)),
            Src::Fly => self.tray.flyout.as_ref().filter(|f| f.popup.is_visible()).and_then(|f| {
                let (cx, cy) = f.cells.iter().find(|(i, _, _)| *i == idx).map(|(_, cx, cy)| (*cx, *cy))?;
                let r = window_rect(f.popup.hwnd);
                Some((r.0 + cx as i32, r.1 + (cy + f.cell / 2.0) as i32 + gap))
            }),
        };
        let Some((cx, top)) = anchor else { return };
        if self.tray.tip.is_none() {
            match Tooltip::new(&self.comp, self.dpi) {
                Ok(t) => self.tray.tip = Some(Tip(t)),
                Err(e) => {
                    log::line("menubar", &format!("tray tooltip gagal: {e}"));
                    return;
                }
            }
        }
        let Some(t) = self.tray.tip.as_mut() else { return };
        if let Err(e) = t.0.show_below(&self.comp, &self.gfx, &name, cx, top) {
            log::line("menubar", &format!("tray tooltip gagal: {e}"));
            return;
        }
        unsafe {
            let _ = SetWindowPos(t.0.hwnd(), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    /// Button press on the Rail or the flyout. Returns false when the point is
    /// not on a tray item, so the normal Rail click runs.
    pub(super) fn tray_down(&mut self, src: Src, x: f32, y: f32, button: Button) -> bool {
        self.tray_unhover();
        let idx = match src {
            Src::Rail => match self.id_at(x).filter(|id| is_tray(*id)) {
                None => return false,
                Some(TRAY_MORE) => {
                    if button == Button::Left {
                        if self.tray.flyout.as_ref().is_some_and(|f| f.popup.is_visible()) {
                            self.close_flyout();
                        } else {
                            self.open_flyout();
                        }
                    }
                    return true;
                }
                Some(id) => (id - TRAY0) as usize,
            },
            Src::Fly => match self.fly_hit(x, y) {
                Some(i) => i,
                None => return true,
            },
        };
        if src == Src::Rail {
            self.close_menu();
        }
        let start = cursor();
        let icon = hash(&self.tray.icons[idx].id);
        if button == Button::Left {
            let t = unsafe { GetMessageTime() } as u32;
            let slop = unsafe { (GetSystemMetrics(SM_CXDOUBLECLK), GetSystemMetrics(SM_CYDOUBLECLK)) };
            let double = model::is_double(self.tray.last_down, icon, t, start.0, start.1, unsafe { GetDoubleClickTime() }, slop);
            self.tray.last_down = if double { None } else { Some((icon, t, start.0, start.1)) };
            self.tray.press = Some(Press { icon, src, button, start, dragging: false, double });
            if let Some(h) = self.src_hwnd(src) {
                unsafe {
                    SetCapture(h);
                }
            }
        } else {
            // Right and middle clicks never start a drag: they go straight to the app.
            self.tray.press = Some(Press { icon, src, button, start, dragging: false, double: false });
            self.send(idx, button, Phase::Down);
        }
        true
    }

    /// Mouse move while a left button press is held: starts the drag past the
    /// system drag threshold.
    pub(super) fn tray_move(&mut self) {
        let Some(mut p) = self.tray.press.filter(|p| p.button == Button::Left && !p.dragging) else { return };
        let now = cursor();
        let (tx, ty) = unsafe { (GetSystemMetrics(SM_CXDRAG), GetSystemMetrics(SM_CYDRAG)) };
        if (now.0 - p.start.0).abs() <= tx && (now.1 - p.start.1).abs() <= ty {
            return;
        }
        p.dragging = true;
        self.tray.press = Some(p);
        self.tray_unhover();
        self.relayout();
        self.render();
        self.refresh_flyout();
    }

    /// Button release. Plain clicks reach the app now (the left press was held
    /// back in case it became a drag); a drag moves the icon.
    pub(super) fn tray_up(&mut self, button: Button) -> bool {
        let Some(p) = self.tray.press.filter(|p| p.button == button) else { return false };
        self.tray.press = None;
        if button == Button::Left {
            unsafe {
                let _ = ReleaseCapture();
            }
            if p.dragging {
                if let Some(idx) = self.idx_of(p.icon) {
                    self.drop_icon(idx);
                }
            } else if p.double {
                self.send_to(p.icon, button, Phase::Double);
                self.send_to(p.icon, button, Phase::UpAfterDouble);
            } else {
                self.send_to(p.icon, button, Phase::Down);
                self.send_to(p.icon, button, Phase::Up);
            }
        } else {
            self.send_to(p.icon, button, Phase::Up);
        }
        true
    }

    /// Capture lost (another window grabbed the mouse): forget the drag.
    pub(super) fn tray_cancel(&mut self) {
        if self.tray.press.take().is_some_and(|p| p.dragging) {
            self.relayout();
            self.render();
            self.refresh_flyout();
        }
    }

    fn drop_icon(&mut self, idx: usize) {
        let Some(id) = self.tray.icons.get(idx).map(|i| i.id.clone()) else { return };
        let pt = cursor();
        let rail = window_rect(self.popup.hwnd);
        let fly_open = self.tray.flyout.as_ref().filter(|f| f.popup.is_visible()).map(|f| window_rect(f.popup.hwnd));
        let on_chevron = inside(rail, pt)
            && self.rect_of(TRAY_MORE).is_some_and(|(x, w)| {
                let cx = (pt.0 - self.area.x) as f32;
                cx >= x && cx < x + w
            });
        if fly_open.is_some_and(|r| inside(r, pt)) || on_chevron {
            with_store(|s| s.place(&id, false, None));
            log::line("menubar", &format!("tray: {} ke menu", self.tray.icons[idx].label()));
        } else if inside(rail, pt) {
            let cx = (pt.0 - self.area.x) as f32;
            let mut centers: Vec<(f32, String)> = self
                .right
                .iter()
                .filter(|p| p.id >= TRAY0 && p.id < TRAY0 + TRAY_MAX && (p.id - TRAY0) as usize != idx)
                .filter_map(|p| self.tray.icons.get((p.id - TRAY0) as usize).map(|i| (p.x + p.w / 2.0, i.id.clone())))
                .collect();
            centers.sort_by(|a, b| a.0.total_cmp(&b.0));
            let refs: Vec<(f32, &str)> = centers.iter().map(|(c, s)| (*c, s.as_str())).collect();
            let before = model::drop_before(&refs, cx);
            with_store(|s| s.place(&id, true, before.as_deref()));
            log::line("menubar", &format!("tray: {} ke Rail", self.tray.icons[idx].label()));
        } else {
            self.relayout();
            self.render();
            self.refresh_flyout();
            return;
        }
        save_store();
        self.relayout();
        self.render();
        self.refresh_flyout();
        prefs::broadcast();
    }
}

unsafe extern "system" fn fly_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
            let (x, y) = xy(lp);
            let b = if msg == WM_LBUTTONDOWN { Button::Left } else { Button::Right };
            with_bar(|bar| bar.tray_down(Src::Fly, x, y, b));
            LRESULT(0)
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            let b = if msg == WM_LBUTTONUP { Button::Left } else { Button::Right };
            with_bar(|bar| bar.tray_up(b));
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            with_bar(|bar| {
                bar.tray_move();
                if let Some(f) = bar.tray.flyout.as_mut() {
                    if !f.tracking {
                        let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                        f.tracking = TrackMouseEvent(&mut t).is_ok();
                    }
                }
                bar.tray_hover(Src::Fly, None, x, y);
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_bar(|bar| bar.fly_leave());
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            if lp.0 != hwnd.0 as isize {
                with_bar(|bar| bar.tray_cancel());
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
