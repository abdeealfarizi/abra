use crate::access;
use crate::page::{inside, Page, Rect, Rgb};
use crate::popup::Popup;
use crate::prefs::{self, tr};
use nacre_core::i18n::Lang;
use nacre_core::lights::{self, Button};
use nacre_core::settings::{Behavior, Settings, Theme};
use nacre_platform::consent::{self, Access, Board, Consent, States, ALL};
use nacre_platform::{launch, log, monitors};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::{GlassParams, Tier};
use std::cell::RefCell;
use windows::core::w;
use windows::UI::Color;
use windows::UI::Composition::{Compositor, SpriteVisual};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::Vector3;

const W: f32 = 640.0;
const H: f32 = 480.0;
const RADIUS: f32 = 26.0;
const LIGHTS_AT: (f32, f32) = (14.0, 12.0);
const NEXT: Rect = (W - 164.0, H - 58.0, 136.0, 34.0);
const BACK: Rect = (28.0, H - 58.0, 110.0, 34.0);
const ACCESS: u8 = 4;
const LAST: u8 = 5;
const DOT: f32 = 8.0;
const DOT_PITCH: f32 = 14.0;
const T_HELLO: usize = 1;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_ACCESS: u32 = WM_APP + 140;
const HELLO: [&str; 5] = ["Halo", "Hello", "Hola", "Bonjour", "Ciao"];
const KEYS: [(&str, &str); 5] = [
    ("Alt + `", "Pindah antarjendela satu aplikasi"),
    ("Ctrl + Alt + H", "Sembunyikan aplikasi"),
    ("Alt + Shift + 3", "Screenshot seluruh layar"),
    ("Alt + Shift + 4", "Screenshot area atau jendela"),
    ("Spasi", "Quick Look di Explorer"),
];

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Close,
    Next,
    Back,
    Speak(Lang),
    Paint(Theme),
    Flip(u8),
    Grant(Access),
}

struct Setup {
    popup: Popup,
    sprite: SpriteVisual,
    gfx: Gfx,
    comp: Compositor,
    dpi: f32,
    step: u8,
    word: usize,
    hover: bool,
    down: Option<Hit>,
    spots: Vec<(Rect, Hit)>,
    solo: bool,
    told: bool,
    board: Board,
    states: Option<States>,
}

thread_local! {
    static WIN: RefCell<Option<Setup>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Setup) -> R) -> Option<R> {
    WIN.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

pub fn open(comp: &Compositor) {
    let step = std::env::var("NACRE_TEST_SETUP").ok().and_then(|v| v.parse().ok()).unwrap_or(0u8).min(LAST);
    start(comp, step, false);
}

pub fn explain_access(comp: &Compositor) {
    start(comp, ACCESS, true);
}

fn start(comp: &Compositor, step: u8, solo: bool) {
    if let Some(h) = with(|a| a.popup.hwnd) {
        unsafe {
            let _ = SetForegroundWindow(h);
        }
        return;
    }
    if let Err(e) = create(comp, step, solo) {
        log::line("setup", &format!("gagal: {e}"));
    }
}

fn glass(dpi: f32) -> GlassParams {
    let look = prefs::look(prefs::Role::Themed);
    let mut g = prefs::apply(GlassParams::dark((10.0, 10.0), RADIUS * dpi), &look);
    g.solid = if look.dark { Color { A: 255, R: 36, G: 36, B: 39 } } else { Color { A: 255, R: 248, G: 248, B: 250 } };
    g
}

fn create(comp: &Compositor, step: u8, solo: bool) -> windows_core::Result<()> {
    let mon = monitors::under_cursor();
    let dpi = mon.scale();
    let mut popup = Popup::new_with(comp, w!("AbraSetup"), Some(proc), WINDOW_EX_STYLE(0), glass(dpi), true)?;
    popup.panel.set_tier(Tier::Solid)?;
    let (pw, ph) = ((W * dpi).round() as i32, (H * dpi).round() as i32);
    popup.set_rect(mon.area.x + (mon.area.w - pw) / 2, mon.area.y + (mon.area.h - ph) / 2, pw, ph)?;
    let sprite = comp.CreateSpriteVisual()?;
    popup.content.Children()?.InsertAtTop(&sprite)?;
    let hwnd = popup.hwnd;
    let gfx = Gfx::shared(comp)?;
    let target = hwnd.0 as isize;
    let board = consent::board(move || unsafe {
        let _ = PostMessageW(Some(HWND(target as *mut _)), WM_ACCESS, WPARAM(0), LPARAM(0));
    });
    WIN.with(|c| *c.borrow_mut() = Some(Setup { popup, sprite, gfx, comp: comp.clone(), dpi, step, word: 0, hover: false, down: None, spots: vec![], solo, told: false, board, states: None }));
    prefs::listen(hwnd);
    with(|a| {
        a.draw();
        a.popup.show_active();
        a.popup.zoom_in(&a.comp);
    });
    unsafe {
        SetTimer(Some(hwnd), T_HELLO, 1800, None);
    }
    log::line("setup", "dibuka");
    Ok(())
}

fn close() {
    let gone = WIN.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.take()));
    if let Some(a) = gone {
        prefs::unlisten(a.popup.hwnd);
        unsafe {
            let _ = DestroyWindow(a.popup.hwnd);
        }
        prefs::update(|s| s.access_told |= a.told);
    }
}

fn switches(s: &Settings) -> [(&'static str, &'static str, bool); 4] {
    [
        ("Deck selalu terlihat", "Matikan supaya Deck menyembunyikan diri saat tertutup jendela", s.dock == Behavior::Fixed),
        ("Menu bar di atas layar", "Rail menampilkan menu aplikasi, jam, dan Quick Panel", s.menubar),
        ("Visor", "Notch di tengah atas untuk musik, timer, dan notifikasi", s.notch_enabled),
        ("Sembunyikan taskbar Windows", "Taskbar kembali muncul saat ABRA ditutup", s.takeover),
    ]
}

pub struct Ink {
    pub main: Rgb,
    pub soft: Rgb,
    pub accent: Rgb,
    pub dark: bool,
}

impl Setup {
    fn draw(&mut self) {
        let d = self.dpi;
        let s = prefs::get();
        let dark = prefs::look(prefs::Role::Themed).dark;
        let ink = Ink { main: if dark { [245, 245, 247] } else { [29, 29, 31] }, soft: if dark { [160, 160, 166] } else { [110, 110, 115] }, accent: prefs::accent(), dark };
        let mut p = Page::new(self.popup.rect.2 as u32, self.popup.rect.3 as u32, d);
        self.spots.clear();
        let pressed = (self.down == Some(Hit::Close)).then_some(Button::Close);
        let (lw, lh, dots) = lights::render_some(d, self.hover, pressed, &[Button::Close], if dark { 84 } else { 214 });
        p.put(&dots, lw, lh, LIGHTS_AT.0, LIGHTS_AT.1, None);
        match self.step {
            0 => self.hello(&mut p, &ink, &s),
            1 => self.appearance(&mut p, &ink, &s),
            2 => self.surfaces(&mut p, &ink, &s),
            3 => self.shortcuts(&mut p, &ink, &s),
            ACCESS => self.access(&mut p, &ink),
            _ => self.done(&mut p, &ink),
        }
        self.footer(&mut p, &ink);
        if let Err(e) = p.show(&self.gfx, &self.comp, &self.sprite) {
            log::line("setup", &format!("gambar gagal: {e}"));
        }
    }

    fn title(&self, p: &mut Page, ink: &Ink, head: &str, sub: &str) {
        p.line(head, 27.0, 700, ink.main, W / 2.0, 54.0, 0.5, W - 80.0);
        p.line(sub, 13.5, 400, ink.soft, W / 2.0, 95.0, 0.5, W - 100.0);
    }

    fn hello(&mut self, p: &mut Page, ink: &Ink, s: &Settings) {
        p.line(HELLO[self.word % HELLO.len()], 86.0, 700, ink.accent, W / 2.0, 118.0, 0.5, W - 60.0);
        p.line(tr("Selamat datang di ABRA"), 17.0, 600, ink.main, W / 2.0, 252.0, 0.5, W - 100.0);
        for (i, (lang, name)) in [(Lang::Id, "Indonesia"), (Lang::En, "English"), (Lang::Es, "Español")].into_iter().enumerate() {
            let r = (W / 2.0 - 186.0 + i as f32 * 126.0, 306.0, 120.0, 34.0);
            let on = s.lang == lang;
            p.rounded(r, 17.0, if on { ink.accent } else { ink.main }, if on { 1.0 } else { 0.08 });
            p.line(name, 13.0, 500, if on { [255, 255, 255] } else { ink.main }, r.0 + 60.0, r.1 + 7.5, 0.5, 110.0);
            self.spots.push((r, Hit::Speak(lang)));
        }
    }

    fn appearance(&mut self, p: &mut Page, ink: &Ink, s: &Settings) {
        self.title(p, ink, tr("Pilih tampilan"), tr("Bisa diganti kapan saja di Pengaturan"));
        let (cw, ch) = (164.0, 110.0);
        for (i, (kind, name, theme)) in [(1u8, "Terang", Theme::Light), (2, "Gelap", Theme::Dark), (0, "Otomatis", Theme::Auto)].into_iter().enumerate() {
            let r = (W / 2.0 - cw * 1.5 - 24.0 + i as f32 * (cw + 24.0), 168.0, cw, ch);
            let (iw, ih) = ((cw * self.dpi) as u32, (ch * self.dpi) as u32);
            p.put(&nacre_core::preview::appearance(kind, iw, ih), iw, ih, r.0, r.1, None);
            let on = s.theme == theme;
            if on {
                p.ring((r.0 - 5.0, r.1 - 5.0, cw + 10.0, ch + 10.0), 20.0, ink.accent, 1.0, 3.0);
            }
            p.line(tr(name), 13.5, if on { 600 } else { 400 }, ink.main, r.0 + cw / 2.0, r.1 + ch + 14.0, 0.5, cw);
            self.spots.push(((r.0, r.1, cw, ch + 38.0), Hit::Paint(theme)));
        }
    }

    fn toggle(&mut self, p: &mut Page, ink: &Ink, x: f32, y: f32, on: bool) {
        p.rounded((x, y, 42.0, 24.0), 12.0, if on { ink.accent } else { ink.main }, if on { 1.0 } else { 0.2 });
        p.rounded((if on { x + 20.0 } else { x + 2.0 }, y + 2.0, 20.0, 20.0), 10.0, [255, 255, 255], 1.0);
    }

    fn surfaces(&mut self, p: &mut Page, ink: &Ink, s: &Settings) {
        self.title(p, ink, tr("Deck, Rail, dan Visor"), tr("Nyalakan yang kamu mau"));
        let card = (70.0, 138.0, W - 140.0, 4.0 * 60.0);
        p.rounded(card, 16.0, ink.main, if ink.dark { 0.07 } else { 0.045 });
        for (i, (name, about, on)) in switches(s).into_iter().enumerate() {
            let y = card.1 + i as f32 * 60.0;
            if i > 0 {
                p.rounded((card.0 + 18.0, y, card.2 - 36.0, 1.0), 0.0, ink.main, 0.09);
            }
            p.line(tr(name), 14.0, 500, ink.main, card.0 + 18.0, y + 10.0, 0.0, card.2 - 110.0);
            p.line(tr(about), 11.5, 400, ink.soft, card.0 + 18.0, y + 32.0, 0.0, card.2 - 110.0);
            self.toggle(p, ink, card.0 + card.2 - 60.0, y + 18.0, on);
            self.spots.push(((card.0, y, card.2, 60.0), Hit::Flip(i as u8)));
        }
    }

    fn shortcuts(&mut self, p: &mut Page, ink: &Ink, s: &Settings) {
        self.title(p, ink, tr("Pintasan ala Mac"), tr("Tombol Alt berperan sebagai Command"));
        let head = (70.0, 132.0, W - 140.0, 48.0);
        p.rounded(head, 16.0, ink.main, if ink.dark { 0.07 } else { 0.045 });
        p.line(tr("Pakai pintasan Mac"), 14.0, 500, ink.main, head.0 + 18.0, head.1 + 14.0, 0.0, head.2 - 110.0);
        self.toggle(p, ink, head.0 + head.2 - 60.0, head.1 + 12.0, s.mac_shortcuts);
        self.spots.push((head, Hit::Flip(4)));
        for (i, (keys, about)) in KEYS.iter().enumerate() {
            let y = 198.0 + i as f32 * 38.0;
            let cap = (88.0, y, 146.0, 28.0);
            p.rounded(cap, 8.0, ink.main, 0.09);
            p.line(tr(keys), 12.5, 600, ink.main, cap.0 + cap.2 / 2.0, y + 5.0, 0.5, cap.2 - 12.0);
            p.line(tr(about), 13.0, 400, ink.soft, 252.0, y + 4.5, 0.0, W - 330.0);
        }
    }

    fn access(&mut self, p: &mut Page, ink: &Ink) {
        self.told = true;
        self.title(p, ink, tr("Izin akses"), tr("Apa saja yang dipakai ABRA, dan untuk apa"));
        let spots = access::draw(p, ink, self.states.as_ref());
        self.spots.extend(spots.into_iter().map(|(r, a)| (r, Hit::Grant(a))));
    }

    fn done(&mut self, p: &mut Page, ink: &Ink) {
        let r = (W / 2.0 - 44.0, 116.0, 88.0, 88.0);
        p.rounded(r, 44.0, ink.accent, 1.0);
        let n = (46.0 * self.dpi) as u32;
        let tick = nacre_core::symbols::render(nacre_core::symbols::Sym::Check, n, [255, 255, 255]);
        p.put(&tick, n, n, r.0 + 21.0, r.1 + 21.0, None);
        p.line(tr("Semua siap"), 27.0, 700, ink.main, W / 2.0, 230.0, 0.5, W - 80.0);
        p.line(tr("Klik logo di kiri atas untuk membuka Pengaturan ABRA"), 13.5, 400, ink.soft, W / 2.0, 272.0, 0.5, W - 100.0);
    }

    fn footer(&mut self, p: &mut Page, ink: &Ink) {
        let press = |h: Hit| self.down == Some(h);
        let label = match self.step {
            _ if self.solo => "Selesai",
            0 => "Mulai",
            LAST => "Pakai ABRA",
            _ => "Lanjutkan",
        };
        p.rounded(NEXT, 17.0, ink.accent, if press(Hit::Next) { 0.75 } else { 1.0 });
        p.line(tr(label), 13.5, 600, [255, 255, 255], NEXT.0 + NEXT.2 / 2.0, NEXT.1 + 7.0, 0.5, NEXT.2 - 16.0);
        self.spots.push((NEXT, Hit::Next));
        if self.solo {
            return;
        }
        if self.step > 0 {
            p.rounded(BACK, 17.0, ink.main, if press(Hit::Back) { 0.2 } else { 0.09 });
            p.line(tr("Kembali"), 13.5, 500, ink.main, BACK.0 + BACK.2 / 2.0, BACK.1 + 7.0, 0.5, BACK.2 - 16.0);
            self.spots.push((BACK, Hit::Back));
        }
        for i in 0..=LAST {
            let on = i == self.step;
            let x = (W - DOT - LAST as f32 * DOT_PITCH) / 2.0 + i as f32 * DOT_PITCH;
            p.rounded((x, H - 45.0, DOT, DOT), DOT / 2.0, if on { ink.accent } else { ink.main }, if on { 1.0 } else { 0.22 });
        }
    }

    fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        let (x, y) = (x as f32 / self.dpi, y as f32 / self.dpi);
        if lights::hit(x - LIGHTS_AT.0, y - LIGHTS_AT.1, 1.0) == Some(Button::Close) {
            return Some(Hit::Close);
        }
        self.spots.iter().find(|s| inside(s.0, x, y)).map(|s| s.1)
    }

    fn go(&mut self, to: u8) {
        let right = to > self.step;
        self.step = to;
        self.draw();
        let from = Vector3 { X: if right { 46.0 } else { -46.0 } * self.dpi, Y: 0.0, Z: 0.0 };
        let _ = crate::motion::vec3(&self.comp, &self.sprite, "Offset", from, Vector3::default(), 260);
        let _ = crate::motion::scalar(&self.comp, &self.sprite, "Opacity", 0.0, 1.0, 220);
    }
}

fn act(h: Hit) {
    match h {
        Hit::Close => close(),
        Hit::Next => {
            if with(|a| a.solo || a.step >= LAST).unwrap_or(true) {
                close();
            } else {
                with(|a| a.go(a.step + 1));
            }
        }
        Hit::Back => {
            with(|a| a.go(a.step.saturating_sub(1)));
        }
        Hit::Grant(a) => grant(a),
        Hit::Speak(l) => prefs::update(|s| s.lang = l),
        Hit::Paint(t) => prefs::update(|s| s.theme = t),
        Hit::Flip(i) => prefs::update(|s| match i {
            0 => s.dock = if s.dock == Behavior::Fixed { Behavior::Smart } else { Behavior::Fixed },
            1 => s.menubar = !s.menubar,
            2 => s.notch_enabled = !s.notch_enabled,
            3 => s.takeover = !s.takeover,
            _ => s.mac_shortcuts = !s.mac_shortcuts,
        }),
    }
}

fn grant(access: Access) {
    let asked = with(|a| {
        let state = a.states.and_then(|s| ALL.iter().zip(s).find(|(x, _)| **x == access).map(|(_, c)| c));
        let ask = access == Access::Wifi && state == Some(Consent::Ask);
        if ask {
            a.board.ask_wifi();
        }
        ask
    });
    if asked == Some(false) {
        launch::open(access.page());
    }
}

fn point(lp: LPARAM) -> (i32, i32) {
    ((lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => {
            let (x, y) = point(lp);
            let mut p = POINT { x, y };
            let _ = ScreenToClient(hwnd, &mut p);
            let near_lights = |a: &Setup| (p.y as f32) < 40.0 * a.dpi && (p.x as f32) < 84.0 * a.dpi;
            let over = with(|a| a.hit(p.x, p.y).is_some() || near_lights(a)).unwrap_or(false);
            LRESULT(if over { HTCLIENT } else { HTCAPTION } as isize)
        }
        WM_MOUSEMOVE => {
            let (x, y) = point(lp);
            with(|a| {
                let near = (y as f32) < 40.0 * a.dpi && (x as f32) < 84.0 * a.dpi;
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                if near != a.hover {
                    a.hover = near;
                    a.draw();
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with(|a| {
                if a.hover || a.down.is_some() {
                    a.hover = false;
                    a.down = None;
                    a.draw();
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = point(lp);
            with(|a| {
                a.down = a.hit(x, y);
                a.draw();
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = point(lp);
            let hit = with(|a| {
                let h = a.down.take().filter(|d| a.hit(x, y) == Some(*d));
                a.draw();
                h
            });
            if let Some(h) = hit.flatten() {
                act(h);
            }
            LRESULT(0)
        }
        WM_KEYDOWN if wp.0 as u16 == VK_RETURN.0 => {
            act(Hit::Next);
            LRESULT(0)
        }
        WM_KEYDOWN if wp.0 as u16 == VK_ESCAPE.0 => {
            close();
            LRESULT(0)
        }
        WM_CLOSE => {
            close();
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if wp.0 & 0xFFFF != 0 {
                with(|a| a.board.recheck());
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_ACCESS => {
            with(|a| {
                let latest = a.board.states.try_iter().last();
                if latest.is_some() && latest != a.states {
                    a.states = latest;
                    if a.step == ACCESS {
                        a.draw();
                    }
                }
            });
            LRESULT(0)
        }
        WM_TIMER if wp.0 == T_HELLO => {
            with(|a| {
                if a.step == 0 && a.down.is_none() {
                    a.word += 1;
                    a.draw();
                }
            });
            LRESULT(0)
        }
        m if m == prefs::WM_PREFS => {
            with(|a| {
                let _ = a.popup.panel.set_params(glass(a.dpi));
                a.draw();
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
