use crate::dock::menu::{Item, Menu, MENU_CLOSE, MENU_PICK};
use crate::lift::Lift;
use crate::page::{Page, Rgb};
use crate::popup::Popup;
use crate::prefs::{self, tr};
use nacre_core::quicklook::{fill, fit, lines, size_label, stage, turned, window, Bar, Spot, DOT, DOTS, INNER_RADIUS, NAME_AT, OPEN_PAD, RADIUS, TITLE};
use nacre_core::shot::downscale;
use nacre_core::symbols::Sym;
use nacre_platform::wins::tracker;
use nacre_platform::icons::Bitmap;
use nacre_platform::quicklook::{self as source, Body, Preview};
use nacre_platform::{clipboard, desktopview, fileops, launch, log, monitors, process};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::{GlassParams, Tier};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::w;
use windows::UI::Composition::{CompositionRoundedRectangleGeometry, Compositor, SpriteVisual};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_LWIN, VK_MENU, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::Vector2;

const WM_TOGGLE: u32 = WM_APP + 173;
const WM_READY: u32 = WM_APP + 174;
const WM_BROWSE: u32 = WM_APP + 175;
const WM_FRONT: u32 = WM_APP + 176;
const T_WATCH: usize = 1;
const T_HIDE: usize = 2;
const T_BROWSE: usize = 3;
const WM_MOUSELEAVE: u32 = 0x02A3;
const PICK_COPY: usize = 1;
const PICK_PATH: usize = 2;
const TYPING_MS: u64 = 900;
const RIVAL_MS: u64 = 15_000;
const CODE_FACE: &str = "Consolas";
const FULL_BAR: Rgb = [36, 36, 38];

static CTL: AtomicIsize = AtomicIsize::new(0);
static ENABLED: AtomicBool = AtomicBool::new(false);
static RIVAL: AtomicBool = AtomicBool::new(false);
static OPEN: AtomicBool = AtomicBool::new(false);
static SWALLOWED: AtomicU32 = AtomicU32::new(0);
static TYPED_AT: AtomicU64 = AtomicU64::new(0);
static CHECKED_AT: AtomicU64 = AtomicU64::new(0);
static TICKET: AtomicU32 = AtomicU32::new(0);
static LOADED: Mutex<Option<(u32, Preview)>> = Mutex::new(None);

struct Look {
    popup: Popup,
    lift: Option<Lift>,
    menu: Option<Menu>,
    sprite: SpriteVisual,
    bar_sprite: SpriteVisual,
    clip: CompositionRoundedRectangleGeometry,
    comp: Compositor,
    gfx: Gfx,
    dpi: f32,
    shown: Option<Preview>,
    bar: Bar,
    full: bool,
    size: (u32, u32),
    hover: Option<Spot>,
    down: Option<Spot>,
    drag: Option<(i32, i32)>,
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
    let bar_sprite = comp.CreateSpriteVisual()?;
    let round = comp.CreateRoundedRectangleGeometry()?;
    let clip = comp.CreateGeometricClip()?;
    clip.SetGeometry(&round)?;
    sprite.SetClip(&clip)?;
    popup.content.Children()?.InsertAtTop(&sprite)?;
    popup.content.Children()?.InsertAtTop(&bar_sprite)?;
    let hwnd = popup.hwnd;
    let look = Look {
        popup,
        lift: Lift::window(comp).ok(),
        menu: None,
        sprite,
        bar_sprite,
        clip: round,
        comp: comp.clone(),
        gfx: Gfx::shared(comp)?,
        dpi: 1.0,
        shown: None,
        bar: Bar::default(),
        full: false,
        size: (0, 0),
        hover: None,
        down: None,
        drag: None,
    };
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
    let area = monitors::under_cursor().area;
    let room = area.w.max(area.h);
    desktopview::with_com(move || {
        let Some(path) = picked() else { return };
        let p = source::load(&path, room);
        *LOADED.lock().unwrap_or_else(|e| e.into_inner()) = Some((ticket, p));
        post(WM_READY, ticket as usize);
    });
}

struct Tones {
    ink: Rgb,
    page: Rgb,
}

impl Tones {
    fn of(full: bool) -> Tones {
        if full || prefs::readable().dark { Tones { ink: [255; 3], page: [30, 30, 32] } } else { Tones { ink: [0; 3], page: [255; 3] } }
    }

    fn at(&self, alpha: f32) -> (Rgb, f32) {
        (self.ink, alpha)
    }
}

fn segment(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - a.0 - t * dx).hypot(y - a.1 - t * dy)
}

fn cross(x: f32, y: f32) -> bool {
    segment(x, y, (-2.5, -2.5), (2.5, 2.5)).min(segment(x, y, (-2.5, 2.5), (2.5, -2.5))) <= 1.0
}

fn corners(x: f32, y: f32) -> bool {
    let wedge = |x: f32, y: f32| x >= -3.0 && y >= -3.0 && x + y <= -1.67;
    wedge(x, y) || wedge(-x, -y)
}

fn tools(body: &Body) -> &'static [Sym] {
    match body {
        Body::Picture(_) => &[Sym::Nib, Sym::QuarterTurn, Sym::ShareUp],
        _ => &[Sym::ShareUp],
    }
}

fn open_label(p: &Preview) -> String {
    match &p.app {
        Some(app) => format!("{} {app}", tr("Buka dengan")),
        None => tr("Buka").to_string(),
    }
}

impl Look {
    fn hit(&self, x: i32, y: i32) -> Option<Spot> {
        self.bar.hit(x as f32 / self.dpi, y as f32 / self.dpi)
    }

    fn body_size(&self, body: &Body, screen: (i32, i32)) -> (u32, u32) {
        let d = self.dpi;
        match body {
            Body::Picture(b) if self.full => fill((b.w, b.h), screen, d),
            Body::Picture(b) => fit((b.w, b.h), screen, d),
            Body::Text(_) => ((620.0 * d) as u32, ((700.0 * d) as u32).min((screen.1 as f32 * 0.72) as u32)),
            Body::Card(_) => ((470.0 * d) as u32, (196.0 * d) as u32),
        }
    }

    fn present(&mut self, p: Preview) {
        self.shown = Some(p);
        self.lay();
    }

    fn lay(&mut self) {
        let Some(p) = self.shown.take() else { return };
        let first = !OPEN.load(Relaxed);
        let mon = if first { monitors::under_cursor() } else { monitors::at(self.popup.rect.0 + self.popup.rect.2 / 2, self.popup.rect.1 + self.popup.rect.3 / 2) };
        self.dpi = mon.scale();
        let d = self.dpi;
        let screen = mon.area.size();
        let body = self.body_size(&p.body, screen);
        self.size = if self.full { (mon.area.w.max(1) as u32, mon.area.h.max(1) as u32) } else { window(body, d) };
        let (w, h) = self.size;
        self.draw_stage(&p, body);
        self.shown = Some(p);
        self.draw_bar();

        let radius = if self.full { 0.0 } else { RADIUS * d };
        let _ = self.popup.panel.set_params(prefs::apply(GlassParams::dark((10.0, 10.0), radius), &prefs::readable()));
        let _ = self.popup.panel.set_radius(radius);
        let _ = self.clip.SetSize(Vector2 { X: w as f32, Y: h as f32 });
        let _ = self.clip.SetCornerRadius(Vector2 { X: radius, Y: radius });
        let work = mon.work;
        let (cx, cy) = if first || self.full { (work.x + work.w / 2, work.y + work.h / 2) } else { (self.popup.rect.0 + self.popup.rect.2 / 2, self.popup.rect.1 + self.popup.rect.3 / 2) };
        let at = if self.full { (mon.area.x, mon.area.y) } else { (cx - w as i32 / 2, (cy - h as i32 / 2).max(mon.area.y)) };
        let _ = self.popup.set_rect(at.0, at.1, w as i32, h as i32);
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
        self.shade(first);
    }

    fn shade(&mut self, fade: bool) {
        let (hwnd, rect, d, full) = (self.popup.hwnd, self.popup.rect, self.dpi, self.full);
        let Some(l) = &mut self.lift else { return };
        if full {
            l.hide();
        } else {
            let _ = l.show(&self.gfx, hwnd, rect, RADIUS, d, fade);
        }
    }

    fn draw_stage(&self, p: &Preview, body: (u32, u32)) {
        let d = self.dpi;
        let (w, h) = self.size;
        let tones = Tones::of(self.full);
        let mut page = Page::new(w, h, d);
        let (sx, sy, sw, sh) = if self.full { (0, (TITLE * d).round() as i32, w, h.saturating_sub((TITLE * d).round() as u32)) } else { stage(self.size, d) };
        let inner = if self.full { 0.0 } else { INNER_RADIUS };
        let (x, y, wide, tall) = (sx as f32 / d, sy as f32 / d, sw as f32 / d, sh as f32 / d);
        if self.full {
            page.rounded((0.0, 0.0, wide, y), 0.0, FULL_BAR, 1.0);
            page.rounded((x, y, wide, tall), 0.0, [0; 3], 1.0);
        }
        match &p.body {
            Body::Picture(b) => {
                let px = if (b.w, b.h) == body { b.bgra.clone() } else { downscale(&b.bgra, b.w, b.h, body.0, body.1) };
                let at = (sx as f32 + ((sw - body.0.min(sw)) / 2) as f32, sy as f32 + ((sh - body.1.min(sh)) / 2) as f32);
                page.put_round(px, body, (at.0 / d, at.1 / d), if body == (sw, sh) { inner } else { 0.0 });
            }
            Body::Text(t) => {
                page.rounded((x, y, wide, tall), inner, tones.page, 1.0);
                let rows = ((tall - 28.0) / 17.0).max(0.0) as usize;
                let columns = ((wide - 36.0) / 7.0).max(1.0) as usize;
                let ink = if tones.ink[0] == 0 { [38; 3] } else { [230; 3] };
                for (i, l) in lines(t, columns, rows).iter().enumerate() {
                    page.line_in(CODE_FACE, l, 12.5, 400, ink, x + 18.0, y + 14.0 + i as f32 * 17.0, 0.0, wide - 28.0);
                }
            }
            Body::Card(icon) => {
                let mid = y + tall / 2.0;
                let left = x + (wide - 470.0).max(0.0) / 2.0;
                if let Some(b) = icon {
                    let n = (128.0 * d).round() as u32;
                    page.put(&downscale(&b.bgra, b.w, b.h, n, n), n, n, left + 28.0, mid - 64.0, None);
                }
                let room = 470.0 - 180.0 - 24.0;
                let extra = match (p.bytes, p.items) {
                    (_, Some(n)) => format!("{n} {}", tr("item")),
                    (Some(b), _) => size_label(b),
                    _ => String::new(),
                };
                page.cap(&p.name, 17.0, 700, tones.at(0.85), left + 180.0, mid - 22.0, 0.0, room);
                page.cap(&p.kind, 12.0, 400, tones.at(0.5), left + 180.0, mid + 2.0, 0.0, room);
                page.cap(&extra, 12.0, 400, tones.at(0.5), left + 180.0, mid + 20.0, 0.0, room);
            }
        }
        if let Err(e) = page.show(&self.gfx, &self.comp, &self.sprite) {
            log::line("quicklook", &format!("gambar gagal: {e}"));
        }
    }

    fn draw_bar(&mut self) {
        let Some(p) = &self.shown else { return };
        let d = self.dpi;
        let tones = Tones::of(self.full);
        let wide = self.size.0 as f32 / d;
        let mut page = Page::new(self.size.0, (TITLE * d).round() as u32, d);
        let (label, icons) = (open_label(p), tools(&p.body));
        let bar = Bar::new(wide, page.width(&label, 13.0, 400).min(wide * 0.4) + 2.0 * OPEN_PAD, icons.len());
        let mid = TITLE / 2.0;
        let r = DOT / 2.0;
        let dark = |s: Spot| if self.down == Some(s) { 0.8 } else { 0.55 };
        page.dab(DOTS[0], mid, r, tones.at(dark(Spot::Close)), |x, y| x.hypot(y) <= r && !cross(x, y));
        page.dab(DOTS[1], mid, r, tones.at(dark(Spot::Full)), |x, y| x.hypot(y) <= r && !corners(x, y));
        page.cap(&p.name, 13.0, 700, tones.at(0.78), NAME_AT, mid, 0.0, bar.title_room().max(20.0));
        for (i, (sym, cx)) in icons.iter().zip(&bar.tools).enumerate() {
            let spot = Some(Spot::Tool(i));
            let glow = if self.down == spot { 0.14 } else if self.hover == spot { 0.07 } else { 0.0 };
            if glow > 0.0 {
                page.rounded((cx - 15.0, mid - 11.0, 30.0, 22.0), 11.0, tones.ink, glow);
            }
            page.sym(*sym, *cx, mid, if *sym == Sym::Nib { 13.0 } else { 14.0 }, tones.at(0.55));
        }
        let o = bar.open;
        page.rounded(o, o.3 / 2.0, tones.ink, if self.down == Some(Spot::Open) { 0.2 } else { 0.09 });
        page.cap(&label, 13.0, 400, tones.at(0.88), o.0 + o.2 / 2.0, mid, 0.5, o.2 - 2.0 * OPEN_PAD + 2.0);
        self.bar = bar;
        if let Err(e) = page.show(&self.gfx, &self.comp, &self.bar_sprite) {
            log::line("quicklook", &format!("gambar gagal: {e}"));
        }
    }

    fn point_at(&mut self, spot: Option<Spot>) {
        if self.hover != spot {
            self.hover = spot;
            self.draw_bar();
        }
    }

    fn grab(&mut self, y: i32) {
        if !self.full && (y as f32) < TITLE * self.dpi {
            let at = monitors::cursor();
            self.drag = Some((at.0 - self.popup.rect.0, at.1 - self.popup.rect.1));
            unsafe {
                SetCapture(self.popup.hwnd);
            }
        }
    }

    fn carry(&mut self) -> bool {
        let Some((dx, dy)) = self.drag else { return false };
        let at = monitors::cursor();
        let (x, y) = (at.0 - dx, at.1 - dy);
        if (x, y) != (self.popup.rect.0, self.popup.rect.1) {
            let (w, h) = (self.popup.rect.2, self.popup.rect.3);
            let _ = self.popup.set_rect(x, y, w, h);
            self.shade(false);
        }
        true
    }

    fn turn(&mut self) {
        if let Some(Preview { body: Body::Picture(b), .. }) = &mut self.shown {
            let (bgra, w, h) = turned(&b.bgra, b.w, b.h);
            *b = Bitmap { bgra, w, h };
            self.lay();
        }
    }

    fn share(&mut self, at: f32) {
        let (x, y) = (self.popup.rect.0 + (at * self.dpi) as i32, self.popup.rect.1 + (TITLE * self.dpi) as i32);
        if self.menu.is_none() {
            self.menu = Menu::new(&self.comp, self.popup.hwnd, self.dpi, Tier::Full).ok();
        }
        let Some(m) = &mut self.menu else { return };
        m.set_dpi(self.dpi);
        let items = vec![Item::action(PICK_COPY, tr("Salin"), true).with_sym(Some(Sym::Copy)), Item::action(PICK_PATH, tr("Salin sebagai Path"), true).with_sym(Some(Sym::Doc))];
        let _ = m.show_below(&self.comp, &self.gfx, items, x, y);
    }

    fn picked(&self, id: usize) {
        let Some(p) = &self.shown else { return };
        match id {
            PICK_COPY => {
                fileops::copy(self.popup.hwnd.0 as isize, std::slice::from_ref(&p.path), false);
            }
            PICK_PATH => {
                clipboard::copy_text(&p.path);
            }
            _ => {}
        }
    }

    fn press(&mut self, spot: Spot) {
        let Some(p) = &self.shown else { return };
        let (path, icon) = (p.path.clone(), match spot {
            Spot::Tool(i) => tools(&p.body).get(i).copied(),
            _ => None,
        });
        match (spot, icon) {
            (Spot::Close, _) => self.close(),
            (Spot::Full, _) => {
                self.full = !self.full;
                self.lay();
            }
            (Spot::Open, _) => {
                launch::open(&path);
                self.close();
            }
            (_, Some(Sym::Nib)) => {
                launch::edit_picture(&path);
                self.close();
            }
            (_, Some(Sym::QuarterTurn)) => self.turn(),
            (Spot::Tool(i), _) => {
                let at = self.bar.tools.get(i).copied().unwrap_or_default();
                self.share(at);
            }
        }
    }

    fn close(&mut self) {
        TICKET.fetch_add(1, Relaxed);
        if OPEN.swap(false, Relaxed) {
            self.full = false;
            (self.hover, self.down, self.drag) = (None, None, None);
            if let Some(m) = &self.menu {
                m.hide();
            }
            if let Some(l) = &self.lift {
                l.hide();
            }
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
                with(|l| l.present(p));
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
                        let _ = l.bar_sprite.SetBrush(None);
                        l.shown = None;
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
        WM_MOUSEMOVE => {
            let (x, y) = point(lp);
            with(|l| {
                if !l.carry() {
                    let spot = l.hit(x, y);
                    l.point_at(spot);
                }
            });
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with(|l| {
                l.down = None;
                l.hover = None;
                l.draw_bar();
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = point(lp);
            with(|l| {
                l.down = l.hit(x, y);
                if l.down.is_none() {
                    l.grab(y);
                }
                l.draw_bar();
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = point(lp);
            let _ = ReleaseCapture();
            with(|l| {
                l.drag = None;
                let spot = l.down.take().filter(|d| l.hit(x, y) == Some(*d));
                l.draw_bar();
                if let Some(s) = spot {
                    l.press(s);
                }
            });
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            with(|l| l.drag = None);
            LRESULT(0)
        }
        MENU_PICK => {
            with(|l| l.picked(wp.0));
            LRESULT(0)
        }
        MENU_CLOSE => {
            with(|l| {
                if let Some(m) = &l.menu {
                    m.hide();
                }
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
