//! macOS-style confirmation for Restart, Shut Down and Sign Out, with a countdown, plus
//! immediate Sleep. `ABRA_POWER_DRYRUN=1` turns every final action into a log line.

use crate::dock::menu::{rounded, tint};
use crate::popup::Popup;
use crate::prefs;
use nacre_core::symbols::Sym;
use nacre_platform::text::{measure, render, Style};
use nacre_platform::{launch, log, sys};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::{GlassParams, Tier};
use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::UI::Color;
use windows::UI::Composition::{CompositionColorBrush, CompositionStretch, Compositor, ContainerVisual, SpriteVisual};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::{Interface, Result};
use windows_numerics::{Vector2, Vector3};

const WM_MOUSELEAVE: u32 = 0x02A3;
const COUNTDOWN_SECS: u64 = 60;
const T_TICK: usize = 1;
const T_HIDE: usize = 2;
const CANCEL: usize = 0;
const PRIMARY: usize = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    ShutDown,
    Restart,
    SignOut,
}

impl Action {
    fn name(self) -> &'static str {
        match self {
            Action::ShutDown => "shutdown",
            Action::Restart => "restart",
            Action::SignOut => "signout",
        }
    }

    fn sym(self) -> Sym {
        match self {
            Action::ShutDown => Sym::Power,
            Action::Restart => Sym::Restart,
            Action::SignOut => Sym::SignOut,
        }
    }

    fn title(self) -> &'static str {
        prefs::tr(match self {
            Action::ShutDown => "Yakin ingin mematikan komputer sekarang?",
            Action::Restart => "Yakin ingin memulai ulang komputer sekarang?",
            Action::SignOut => "Yakin ingin keluar dari akun sekarang?",
        })
    }

    fn countdown(self, n: u64) -> String {
        let (many, one) = match self {
            Action::ShutDown => (
                "Jika tidak ada tindakan, komputer akan mati otomatis dalam {n} detik.",
                "Jika tidak ada tindakan, komputer akan mati otomatis dalam 1 detik.",
            ),
            Action::Restart => (
                "Jika tidak ada tindakan, komputer akan dimulai ulang otomatis dalam {n} detik.",
                "Jika tidak ada tindakan, komputer akan dimulai ulang otomatis dalam 1 detik.",
            ),
            Action::SignOut => (
                "Jika tidak ada tindakan, Anda akan keluar otomatis dalam {n} detik.",
                "Jika tidak ada tindakan, Anda akan keluar otomatis dalam 1 detik.",
            ),
        };
        if n == 1 {
            prefs::tr(one).to_string()
        } else {
            prefs::tr(many).replace("{n}", &n.to_string())
        }
    }

    fn button(self) -> &'static str {
        prefs::tr(match self {
            Action::ShutDown => "Matikan",
            Action::Restart => "Mulai Ulang",
            Action::SignOut => "Keluar",
        })
    }

    /// Non-forced commands, so Windows still warns about apps with unsaved work.
    fn command(self) -> (&'static str, &'static str) {
        match self {
            Action::ShutDown => ("shutdown.exe", "/s /t 0"),
            Action::Restart => ("shutdown.exe", "/r /t 0"),
            Action::SignOut => ("shutdown.exe", "/l"),
        }
    }
}

/// True when ABRA was started with `ABRA_POWER_DRYRUN=1`.
pub fn dry_run() -> bool {
    static DRY: OnceLock<bool> = OnceLock::new();
    *DRY.get_or_init(|| std::env::var("ABRA_POWER_DRYRUN").is_ok_and(|v| v.trim() == "1"))
}

/// Sleep right away, without asking, off the UI thread.
pub fn sleep() {
    if dry_run() {
        log::line("power", "dry-run: sleep skipped");
        return;
    }
    log::line("power", "sleep");
    std::thread::spawn(move || {
        // Let the menu disappear before the screen goes dark.
        std::thread::sleep(Duration::from_millis(150));
        if let Err(e) = nacre_platform::power::suspend(false) {
            log::line("power", &format!("sleep failed: {e}"));
        }
    });
}

struct Button {
    rect: (f32, f32, f32, f32),
    brush: CompositionColorBrush,
    base: Color,
    hover: Color,
    down: Color,
}

struct Dlg {
    act: Action,
    popup: Popup,
    comp: Compositor,
    gfx: Gfx,
    dpi: f32,
    ink: [u8; 3],
    width: f32,
    line_box: ContainerVisual,
    deadline: Instant,
    shown: u64,
    buttons: [Button; 2],
    hover: Option<usize>,
    pressed: Option<usize>,
}

thread_local! {
    static DLG: RefCell<Option<Dlg>> = const { RefCell::new(None) };
    static CLOSING: RefCell<Option<Popup>> = const { RefCell::new(None) };
}

/// Runs `f` on the open dialog; does nothing while the state is already borrowed (re-entrant
/// window messages sent by Win32 calls made under the borrow).
fn with<R>(f: impl FnOnce(&mut Dlg) -> R) -> Option<R> {
    DLG.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

fn destroy(p: Popup) {
    let h = p.hwnd;
    unsafe {
        let _ = KillTimer(Some(h), T_HIDE);
    }
    drop(p);
    unsafe {
        let _ = DestroyWindow(h);
    }
}

fn finish_closing() {
    if let Some(p) = CLOSING.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.take())) {
        destroy(p);
    }
}

/// Opens the confirmation for `act`, replacing any dialog already open.
pub fn ask(comp: &Compositor, act: Action) {
    finish_closing();
    if let Some(old) = DLG.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.take())) {
        log::line("power", &format!("dialog replaced: {} -> {}", old.act.name(), act.name()));
        unsafe {
            let _ = KillTimer(Some(old.popup.hwnd), T_TICK);
        }
        destroy(old.popup);
    }
    match build(comp, act) {
        Ok(d) => {
            let hwnd = d.popup.hwnd;
            DLG.with(|c| *c.borrow_mut() = Some(d));
            show(hwnd);
            log::line("power", &format!("dialog open: {}{}", act.name(), if dry_run() { " (dry-run)" } else { "" }));
        }
        Err(e) => log::line("power", &format!("dialog failed: {e}")),
    }
}

fn show(hwnd: HWND) {
    let Some(comp) = with(|d| d.comp.clone()) else { return };
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
    }
    nacre_platform::wins::focus::force_foreground(hwnd.0 as isize);
    with(|d| d.popup.zoom_in(&comp));
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        SetTimer(Some(hwnd), T_TICK, 200, None);
    }
}

/// Closes the open dialog with a zoom-out; with `fire`, then performs its action.
fn finish(fire: bool) {
    let Some(d) = DLG.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.take())) else { return };
    let h = d.popup.hwnd;
    unsafe {
        let _ = KillTimer(Some(h), T_TICK);
        let _ = ReleaseCapture();
    }
    d.popup.zoom_out(&d.comp);
    unsafe {
        SetTimer(Some(h), T_HIDE, 190, None);
    }
    finish_closing();
    CLOSING.with(|c| *c.borrow_mut() = Some(d.popup));
    let act = d.act;
    if !fire {
        log::line("power", &format!("dialog cancelled: {}", act.name()));
        return;
    }
    let (file, args) = act.command();
    if dry_run() {
        log::line("power", &format!("dry-run: {} skipped ({file} {args})", act.name()));
    } else {
        log::line("power", &format!("fire: {} ({file} {args})", act.name()));
        launch::run(file, args);
    }
}

fn text_sprite(comp: &Compositor, gfx: &Gfx, label: &str, st: &Style, rgb: [u8; 3]) -> Result<Option<(SpriteVisual, f32, f32)>> {
    let (tw, th) = measure(label, st);
    let tw = tw + 2;
    let Some(bmp) = render(label, st, tw, th) else { return Ok(None) };
    let surface = gfx.surface_from_bgra(bmp.w, bmp.h, &tint(&bmp.bgra, rgb))?;
    let brush = comp.CreateSurfaceBrushWithSurface(&surface)?;
    brush.SetStretch(CompositionStretch::None)?;
    let s = comp.CreateSpriteVisual()?;
    s.SetBrush(&brush)?;
    s.SetSize(Vector2 { X: tw as f32, Y: th as f32 })?;
    Ok(Some((s, tw as f32, th as f32)))
}

/// Greedy word wrap to `max` pixels.
fn wrap(text: &str, st: &Style, max: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if !cur.is_empty() && measure(&next, st).0 as f32 > max {
            lines.push(std::mem::replace(&mut cur, word.to_string()));
        } else {
            cur = next;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Centred, wrapped lines into `parent` from `top`; returns the height used.
#[allow(clippy::too_many_arguments)]
fn centered_lines(comp: &Compositor, gfx: &Gfx, parent: &ContainerVisual, text: &str, st: &Style, rgb: [u8; 3], width: f32, max: f32, top: f32, gap: f32, opacity: f32) -> Result<f32> {
    let mut y = top;
    for (i, l) in wrap(text, st, max).iter().enumerate() {
        if i > 0 {
            y += gap;
        }
        if let Some((s, tw, th)) = text_sprite(comp, gfx, l, st, rgb)? {
            s.SetOffset(Vector3 { X: ((width - tw) / 2.0).round(), Y: y.round(), Z: 0.0 })?;
            s.SetOpacity(opacity)?;
            parent.Children()?.InsertAtTop(&s)?;
            y += th;
        }
    }
    Ok(y - top)
}

fn mix(c: Color, to: [u8; 3], t: f32) -> Color {
    let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color { A: c.A, R: m(c.R, to[0]), G: m(c.G, to[1]), B: m(c.B, to[2]) }
}

fn line_style(d: f32) -> Style {
    Style { px: (12.0 * d).round() as i32, weight: 400 }
}

fn build(comp: &Compositor, act: Action) -> Result<Dlg> {
    let mon = nacre_platform::monitors::under_cursor();
    let d = mon.scale() * prefs::ui_scale();
    let radius = 22.0 * d;
    let look = prefs::look(prefs::Role::Themed);
    let glass = prefs::apply(GlassParams::dark((10.0, 10.0), radius), &look);
    let mut popup = Popup::new_with(comp, w!("AbraPowerDialog"), Some(proc), WINDOW_EX_STYLE(0), glass, true)?;
    let c = sys::conditions();
    let _ = popup.panel.set_tier(if !c.transparency || c.battery_saver || c.remote_session { Tier::Solid } else { Tier::Full });
    let gfx = Gfx::shared(comp)?;
    let ink: [u8; 3] = if look.dark { [255, 255, 255] } else { [24, 24, 28] };
    let (w, pad) = (280.0 * d, 20.0 * d);
    let max = w - 2.0 * pad;
    let content = &popup.content;

    let mut y = 22.0 * d;
    let disc = 54.0 * d;
    let dx = ((w - disc) / 2.0).round();
    content.Children()?.InsertAtTop(&rounded(comp, (dx, y, disc, disc), disc / 2.0, prefs::accent_c(255))?)?;
    let n = (28.0 * d).round() as u32;
    let surface = gfx.surface_from_bgra(n, n, &nacre_core::symbols::render(act.sym(), n, [255, 255, 255]))?;
    let brush = comp.CreateSurfaceBrushWithSurface(&surface)?;
    brush.SetStretch(CompositionStretch::None)?;
    let icon = comp.CreateSpriteVisual()?;
    icon.SetBrush(&brush)?;
    icon.SetSize(Vector2 { X: n as f32, Y: n as f32 })?;
    icon.SetOffset(Vector3 { X: (dx + (disc - n as f32) / 2.0).round(), Y: (y + (disc - n as f32) / 2.0).round(), Z: 0.0 })?;
    content.Children()?.InsertAtTop(&icon)?;
    y += disc + 14.0 * d;

    let title = Style { px: (14.0 * d).round() as i32, weight: 700 };
    y += centered_lines(comp, &gfx, content, act.title(), &title, ink, w, max, y, 2.0 * d, 1.0)?;
    y += 6.0 * d;

    // Room for the longest countdown text, so the card never resizes while it ticks.
    let ls = line_style(d);
    let sample = wrap(&act.countdown(COUNTDOWN_SECS), &ls, max);
    let lh = measure("Ag", &ls).1 as f32;
    let line_h = sample.len().max(1) as f32 * lh + (sample.len().max(1) - 1) as f32 * 2.0 * d;
    let line_box = comp.CreateContainerVisual()?;
    line_box.SetOffset(Vector3 { X: 0.0, Y: y, Z: 0.0 })?;
    content.Children()?.InsertAtTop(&line_box)?;
    y += line_h + 20.0 * d;

    let (gap, bh) = (10.0 * d, 28.0 * d);
    let bw = (max - gap) / 2.0;
    let br = 8.0 * d;
    let gray = Color { A: if look.dark { 46 } else { 30 }, R: ink[0], G: ink[1], B: ink[2] };
    let accent = prefs::accent_c(255);
    let bstyle = Style { px: (13.0 * d).round() as i32, weight: 500 };
    let button = |bx: f32, base: Color, hover: Color, down: Color, label: &str, fg: [u8; 3]| -> Result<Button> {
        let v = rounded(comp, (bx, y, bw, bh), br, base)?;
        content.Children()?.InsertAtTop(&v)?;
        let brush: CompositionColorBrush = v.Brush()?.cast()?;
        if let Some((s, tw, th)) = text_sprite(comp, &gfx, label, &bstyle, fg)? {
            s.SetOffset(Vector3 { X: (bx + (bw - tw) / 2.0).round(), Y: (y + (bh - th) / 2.0).round(), Z: 0.0 })?;
            content.Children()?.InsertAtTop(&s)?;
        }
        Ok(Button { rect: (bx, y, bw, bh), brush, base, hover, down })
    };
    let buttons = [
        button(pad, gray, Color { A: gray.A + 24, ..gray }, Color { A: gray.A + 48, ..gray }, prefs::tr("Batal"), ink)?,
        button(pad + bw + gap, accent, mix(accent, [255, 255, 255], 0.14), mix(accent, [0, 0, 0], 0.18), act.button(), [255, 255, 255])?,
    ];
    y += bh + 18.0 * d;

    let (wi, hi) = (w.ceil() as i32, y.ceil() as i32);
    let work = mon.work;
    popup.set_rect(work.x + (work.w - wi) / 2, work.y + (work.h - hi) / 2, wi, hi)?;
    popup.panel.set_radius(radius)?;
    // Hidden until zoom_in fades it in, so the first frame does not flash at full size.
    popup.root().SetOpacity(0.0)?;
    let mut dlg = Dlg {
        act,
        popup,
        comp: comp.clone(),
        gfx,
        dpi: d,
        ink,
        width: w,
        line_box,
        deadline: Instant::now() + Duration::from_secs(COUNTDOWN_SECS),
        shown: 0,
        buttons,
        hover: None,
        pressed: None,
    };
    dlg.tick();
    Ok(dlg)
}

impl Dlg {
    fn remaining(&self) -> u64 {
        let left = self.deadline.saturating_duration_since(Instant::now());
        (left.as_millis() as u64).div_ceil(1000)
    }

    /// Updates the countdown line; returns true when time is up.
    fn tick(&mut self) -> bool {
        let n = self.remaining();
        if n == 0 {
            return true;
        }
        if n != self.shown {
            self.shown = n;
            let d = self.dpi;
            let _ = self.line_box.Children().and_then(|k| k.RemoveAll());
            let text = self.act.countdown(n);
            let max = self.width - 40.0 * d;
            let _ = centered_lines(&self.comp, &self.gfx, &self.line_box, &text, &line_style(d), self.ink, self.width, max, 0.0, 2.0 * d, 0.72);
        }
        false
    }

    fn button_at(&self, x: f32, y: f32) -> Option<usize> {
        self.buttons.iter().position(|b| x >= b.rect.0 && x < b.rect.0 + b.rect.2 && y >= b.rect.1 && y < b.rect.1 + b.rect.3)
    }

    fn paint_buttons(&self) {
        for (i, b) in self.buttons.iter().enumerate() {
            let c = match (self.pressed, self.hover) {
                (Some(p), Some(h)) if p == i && h == i => b.down,
                (Some(_), _) => b.base,
                (None, Some(h)) if h == i => b.hover,
                _ => b.base,
            };
            let _ = b.brush.SetColor(c);
        }
    }
}

fn xy(lp: LPARAM) -> (f32, f32) {
    ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32)
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_TIMER if wp.0 == T_HIDE => {
            let _ = KillTimer(Some(h), T_HIDE);
            let mine = CLOSING.with(|c| c.try_borrow().ok().is_some_and(|b| b.as_ref().is_some_and(|p| p.hwnd == h)));
            if mine {
                finish_closing();
            }
            LRESULT(0)
        }
        WM_TIMER if wp.0 == T_TICK => {
            if with(|d| d.tick()).unwrap_or(false) {
                finish(true);
            }
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let repeat = lp.0 & (1 << 30) != 0;
            let vk = wp.0 as u16;
            if !repeat && vk == VK_RETURN.0 {
                finish(true);
                return LRESULT(0);
            }
            if !repeat && vk == VK_ESCAPE.0 {
                finish(false);
                return LRESULT(0);
            }
            DefWindowProcW(h, m, wp, lp)
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
            with(|d| {
                let hit = d.button_at(x, y);
                if hit != d.hover {
                    d.hover = hit;
                    d.paint_buttons();
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with(|d| {
                if d.hover.is_some() {
                    d.hover = None;
                    d.paint_buttons();
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = xy(lp);
            let hit = with(|d| {
                d.pressed = d.button_at(x, y);
                d.hover = d.pressed;
                d.paint_buttons();
                d.pressed.is_some()
            });
            if hit == Some(true) {
                let _ = SetCapture(h);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = xy(lp);
            let picked = with(|d| {
                let p = d.pressed.take();
                let over = d.button_at(x, y);
                d.hover = over;
                d.paint_buttons();
                p.filter(|p| Some(*p) == over)
            })
            .flatten();
            let _ = ReleaseCapture();
            match picked {
                Some(PRIMARY) => finish(true),
                Some(CANCEL) => finish(false),
                _ => {}
            }
            LRESULT(0)
        }
        // Alt+F4 counts as Cancel instead of destroying the window under the state.
        WM_CLOSE => {
            finish(false);
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            with(|d| {
                if d.pressed.take().is_some() {
                    d.paint_buttons();
                }
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
