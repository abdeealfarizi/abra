use crate::page::{inside, Page, Rect};
use crate::popup::Popup;
use crate::prefs::{self, tr};
use nacre_core::quicklook::{fit, lines, size_label, window, TITLE};
use nacre_core::shot::downscale;
use nacre_platform::quicklook::{self as source, Body, Preview};
use nacre_platform::wins::tracker;
use nacre_platform::{desktopview, launch, log, monitors, process};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::GlassParams;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::w;
use windows::UI::Composition::{CompositionRoundedRectangleGeometry, Compositor, SpriteVisual};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_LWIN, VK_MENU, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::Vector2;

const WM_TOGGLE: u32 = WM_APP + 173;
const WM_READY: u32 = WM_APP + 174;
const WM_BROWSE: u32 = WM_APP + 175;
const WM_FRONT: u32 = WM_APP + 176;
const T_WATCH: usize = 1;
const T_HIDE: usize = 2;
const T_BROWSE: usize = 3;
const RADIUS: f32 = 22.0;
const TYPING_MS: u64 = 900;
const RIVAL_MS: u64 = 15_000;
const CODE_FACE: &str = "Consolas";

static CTL: AtomicIsize = AtomicIsize::new(0);
static ENABLED: AtomicBool = AtomicBool::new(false);
static RIVAL: AtomicBool = AtomicBool::new(false);
static OPEN: AtomicBool = AtomicBool::new(false);
static SWALLOWED: AtomicU32 = AtomicU32::new(0);
static TYPED_AT: AtomicU64 = AtomicU64::new(0);
static CHECKED_AT: AtomicU64 = AtomicU64::new(0);
static TICKET: AtomicU32 = AtomicU32::new(0);
static LOADED: Mutex<Option<(u32, Preview)>> = Mutex::new(None);

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Close,
    Open,
}

struct Look {
    popup: Popup,
    sprite: SpriteVisual,
    clip: CompositionRoundedRectangleGeometry,
    comp: Compositor,
    gfx: Gfx,
    dpi: f32,
    path: String,
    size: (u32, u32),
    down: Option<Hit>,
}

thread_local! {
    static LOOK: RefCell<Option<Look>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Look) -> R) -> Option<R> {
    LOOK.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

fn post(msg: u32, wp: usize) {
    unsafe {
        let _ = PostMessageW(Some(HWND(CTL.load(Relaxed) as *mut _)), msg, WPARAM(wp), LPARAM(0));
    }
}

fn plain_press() -> bool {
    unsafe { [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN].iter().all(|k| GetAsyncKeyState(k.0 as i32) >= 0) }
}

pub fn key(vk: u32, down: bool) -> bool {
    if !down {
        return SWALLOWED.compare_exchange(vk, 0, Relaxed, Relaxed).is_ok();
    }
    if SWALLOWED.load(Relaxed) == vk {
        return true;
    }
    if !ENABLED.load(Relaxed) || RIVAL.load(Relaxed) {
        return false;
    }
    let now = unsafe { GetTickCount64() };
    if matches!(vk, 0x30..=0x5A | 0xBA..=0xDF) {
        TYPED_AT.store(now, Relaxed);
        return false;
    }
    let open = OPEN.load(Relaxed);
    let code = vk as u16;
    if open && [VK_UP.0, VK_DOWN.0, VK_LEFT.0, VK_RIGHT.0].contains(&code) {
        post(WM_BROWSE, 0);
        return false;
    }
    let wanted = code == VK_SPACE.0 && now.saturating_sub(TYPED_AT.load(Relaxed)) > TYPING_MS || open && code == VK_ESCAPE.0;
    if !wanted || !plain_press() || !listening() {
        return false;
    }
    SWALLOWED.store(vk, Relaxed);
    post(WM_TOGGLE, 0);
    true
}

fn listening() -> bool {
    crate::finder::quick::listening().unwrap_or_else(source::list_has_focus)
}

fn picked() -> Option<String> {
    match crate::finder::quick::listening() {
        Some(_) => crate::finder::quick::path(),
        None => source::selected(),
    }
}

pub fn toggle() {
    post(WM_TOGGLE, 0);
}

fn front(event: u32, _: isize) {
    if event == tracker::EV_FOREGROUND {
        post(WM_FRONT, 0);
    }
}

fn check_rival() {
    let now = unsafe { GetTickCount64() };
    let last = CHECKED_AT.load(Relaxed);
    if last != 0 && now.saturating_sub(last) < RIVAL_MS {
        return;
    }
    CHECKED_AT.store(now.max(1), Relaxed);
    desktopview::with_com(|| {
        let found = std::env::var_os("NACRE_TEST_QUICKLOOK").is_none() && process::has_window("quicklook.exe");
        if RIVAL.swap(found, Relaxed) != found {
            log::line("quicklook", if found { "QuickLook.exe berjalan, tombol Spasi diserahkan kepadanya" } else { "tombol Spasi dipakai ABRA" });
        }
    });
}

pub fn init(comp: &Compositor) -> windows_core::Result<()> {
    let glass = prefs::apply(GlassParams::dark((10.0, 10.0), RADIUS), &prefs::readable());
    let popup = Popup::new(comp, w!("AbraQuickLook"), Some(proc), WINDOW_EX_STYLE(0), glass)?;
    let sprite = comp.CreateSpriteVisual()?;
    let round = comp.CreateRoundedRectangleGeometry()?;
    let clip = comp.CreateGeometricClip()?;
    clip.SetGeometry(&round)?;
    sprite.SetClip(&clip)?;
    popup.content.Children()?.InsertAtTop(&sprite)?;
    let hwnd = popup.hwnd;
    let look = Look { popup, sprite, clip: round, comp: comp.clone(), gfx: Gfx::shared(comp)?, dpi: 1.0, path: String::new(), size: (0, 0), down: None };
    LOOK.with(|c| *c.borrow_mut() = Some(look));
    CTL.store(hwnd.0 as isize, Relaxed);
    ENABLED.store(prefs::get().quick_look, Relaxed);
    prefs::listen(hwnd);
    tracker::install_fx(front);
    check_rival();
    Ok(())
}

fn request() {
    let ticket = TICKET.fetch_add(1, Relaxed) + 1;
    let work = monitors::under_cursor().work;
    let room = (work.w.max(work.h) as f32 * 0.7) as i32;
    desktopview::with_com(move || {
        let Some(path) = picked() else { return };
        let p = source::load(&path, room);
        *LOADED.lock().unwrap_or_else(|e| e.into_inner()) = Some((ticket, p));
        post(WM_READY, ticket as usize);
    });
}

impl Look {
    fn close_rect(&self) -> Rect {
        (14.0, 12.0, 20.0, 20.0)
    }

    fn open_rect(&self) -> Rect {
        (self.size.0 as f32 / self.dpi - 86.0, 9.0, 72.0, 26.0)
    }

    fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        let (x, y) = (x as f32 / self.dpi, y as f32 / self.dpi);
        if inside(self.close_rect(), x, y) {
            return Some(Hit::Close);
        }
        inside(self.open_rect(), x, y).then_some(Hit::Open)
    }

    fn present(&mut self, p: &Preview) {
        let first = !OPEN.load(Relaxed);
        let mon = monitors::under_cursor();
        self.dpi = mon.scale();
        let d = self.dpi;
        let work = mon.work.size();
        let body = match &p.body {
            Body::Picture(b) => fit((b.w, b.h), work, d),
            Body::Text(_) => ((620.0 * d) as u32, ((700.0 * d) as u32).min((work.1 as f32 * 0.72) as u32)),
            Body::Card(_) => ((470.0 * d) as u32, (196.0 * d) as u32),
        };
        self.size = window(body, d);
        self.path = p.path.clone();
        let look = prefs::readable();
        let ink = look.fg;
        let soft = if look.dark { [165, 165, 172] } else { [96, 96, 102] };
        let (w, h) = self.size;
        let wide = w as f32 / d;
        let mut page = Page::new(w, h, d);

        let c = self.close_rect();
        page.rounded(c, 10.0, ink, 0.14);
        page.line("\u{00D7}", 17.0, 500, ink, c.0 + 10.0, c.1 - 2.5, 0.5, 20.0);
        page.line(&p.name, 13.5, 600, ink, wide / 2.0, 12.0, 0.5, (wide - 200.0).max(80.0));
        let o = self.open_rect();
        page.rounded(o, 13.0, ink, 0.12);
        page.line(tr("Buka"), 12.5, 500, ink, o.0 + o.2 / 2.0, o.1 + 4.5, 0.5, o.2 - 12.0);

        match &p.body {
            Body::Picture(b) => {
                let scaled;
                let px = if (b.w, b.h) == body { &b.bgra } else { scaled = downscale(&b.bgra, b.w, b.h, body.0, body.1); &scaled };
                page.put(px, body.0, body.1, (w - body.0) as f32 / 2.0 / d, TITLE, None);
            }
            Body::Text(t) => {
                let tall = h as f32 / d - TITLE;
                page.rounded((0.0, TITLE, wide, tall), 0.0, if look.dark { [30, 30, 32] } else { [255, 255, 255] }, 1.0);
                let rows = ((tall - 28.0) / 17.0) as usize;
                for (i, l) in lines(t, 82, rows).iter().enumerate() {
                    page.line_in(CODE_FACE, l, 12.5, 400, ink, 20.0, TITLE + 14.0 + i as f32 * 17.0, 0.0, wide - 36.0);
                }
            }
            Body::Card(icon) => {
                if let Some(b) = icon {
                    let n = (120.0 * d) as u32;
                    let px = downscale(&b.bgra, b.w, b.h, n, n);
                    page.put(&px, n, n, 30.0, TITLE + 32.0, None);
                }
                let room = wide - 178.0 - 24.0;
                page.line(&p.name, 17.0, 700, ink, 178.0, TITLE + 52.0, 0.0, room);
                page.line(&p.kind, 12.5, 400, soft, 178.0, TITLE + 82.0, 0.0, room);
                let extra = match (p.bytes, p.items) {
                    (_, Some(n)) => format!("{n} {}", tr("item")),
                    (Some(b), _) => size_label(b),
                    _ => String::new(),
                };
                page.line(&extra, 12.5, 400, soft, 178.0, TITLE + 103.0, 0.0, room);
            }
        }
        let _ = self.popup.panel.set_params(prefs::apply(GlassParams::dark((10.0, 10.0), RADIUS * d), &look));
        let _ = self.popup.panel.set_radius(RADIUS * d);
        let _ = self.clip.SetSize(Vector2 { X: w as f32, Y: h as f32 });
        let _ = self.clip.SetCornerRadius(Vector2 { X: RADIUS * d, Y: RADIUS * d });
        let (cx, cy) = if first { (mon.work.x + work.0 / 2, mon.work.y + work.1 / 2) } else { (self.popup.rect.0 + self.popup.rect.2 / 2, self.popup.rect.1 + self.popup.rect.3 / 2) };
        let _ = self.popup.set_rect(cx - w as i32 / 2, cy - h as i32 / 2, w as i32, h as i32);
        if let Err(e) = page.show(&self.gfx, &self.comp, &self.sprite) {
            log::line("quicklook", &format!("gambar gagal: {e}"));
        }
        unsafe {
            let _ = KillTimer(Some(self.popup.hwnd), T_HIDE);
            let _ = SetWindowPos(self.popup.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            SetTimer(Some(self.popup.hwnd), T_WATCH, 350, None);
        }
        self.popup.show();
        if first {
            OPEN.store(true, Relaxed);
            self.popup.zoom_in(&self.comp);
        }
    }

    fn close(&mut self) {
        TICKET.fetch_add(1, Relaxed);
        if OPEN.swap(false, Relaxed) {
            self.popup.zoom_out(&self.comp);
            unsafe {
                let _ = KillTimer(Some(self.popup.hwnd), T_WATCH);
                SetTimer(Some(self.popup.hwnd), T_HIDE, 190, None);
            }
        }
    }
}

fn point(lp: LPARAM) -> (i32, i32) {
    ((lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_TOGGLE => {
            if OPEN.load(Relaxed) {
                with(|l| l.close());
            } else {
                request();
            }
            LRESULT(0)
        }
        WM_BROWSE => {
            SetTimer(Some(hwnd), T_BROWSE, 110, None);
            LRESULT(0)
        }
        WM_FRONT => {
            check_rival();
            LRESULT(0)
        }
        WM_READY => {
            let ready = LOADED.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some((_, p)) = ready.filter(|r| r.0 == TICKET.load(Relaxed)) {
                with(|l| l.present(&p));
            }
            LRESULT(0)
        }
        WM_TIMER => {
            let _ = match wp.0 {
                T_WATCH => {
                    if !listening() {
                        with(|l| l.close());
                    }
                    Ok(())
                }
                T_HIDE => {
                    with(|l| {
                        l.popup.hide();
                        let _ = l.sprite.SetBrush(None);
                    });
                    KillTimer(Some(hwnd), T_HIDE)
                }
                T_BROWSE => {
                    if OPEN.load(Relaxed) {
                        request();
                    }
                    KillTimer(Some(hwnd), T_BROWSE)
                }
                _ => Ok(()),
            };
            LRESULT(0)
        }
        WM_NCHITTEST => {
            let (x, y) = point(lp);
            let mut p = POINT { x, y };
            let _ = ScreenToClient(hwnd, &mut p);
            let drag = with(|l| l.hit(p.x, p.y).is_none() && (p.y as f32) < TITLE * l.dpi).unwrap_or(false);
            LRESULT(if drag { HTCAPTION } else { HTCLIENT } as isize)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = point(lp);
            with(|l| l.down = l.hit(x, y));
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = point(lp);
            with(|l| {
                let Some(h) = l.down.take().filter(|d| l.hit(x, y) == Some(*d)) else { return };
                if h == Hit::Open {
                    launch::open(&l.path);
                }
                l.close();
            });
            LRESULT(0)
        }
        m if m == prefs::WM_PREFS => {
            ENABLED.store(prefs::get().quick_look, Relaxed);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
