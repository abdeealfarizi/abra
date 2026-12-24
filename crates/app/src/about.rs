use crate::page::{inside, Page};
use crate::popup::Popup;
use crate::prefs::{self, tr};
use nacre_core::about::{device, Specs};
use nacre_core::lights::{self, Button};
use nacre_platform::{launch, log, monitors};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::{GlassParams, Tier};
use std::cell::RefCell;
use std::sync::Mutex;
use windows::core::w;
use windows::UI::Color;
use windows::UI::Composition::{Compositor, SpriteVisual};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 320.0;
const H: f32 = 452.0;
const RADIUS: f32 = 26.0;
const LIGHTS_AT: (f32, f32) = (14.0, 12.0);
const BUTTON: (f32, f32, f32, f32) = (98.0, 372.0, 124.0, 28.0);
const WM_SPECS: u32 = WM_APP + 171;
const WM_MOUSELEAVE: u32 = 0x02A3;

static SPECS: Mutex<Option<Specs>> = Mutex::new(None);

struct About {
    popup: Popup,
    sprite: SpriteVisual,
    gfx: Gfx,
    comp: Compositor,
    dpi: f32,
    hover: bool,
    down: Option<Hit>,
}

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Close,
    More,
}

thread_local! {
    static WIN: RefCell<Option<About>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut About) -> R) -> Option<R> {
    WIN.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

pub fn open(comp: &Compositor) {
    if let Some(h) = with(|a| a.popup.hwnd) {
        unsafe {
            let _ = SetForegroundWindow(h);
        }
        return;
    }
    if let Err(e) = create(comp) {
        log::line("about", &format!("gagal: {e}"));
    }
}

fn base(dark: bool) -> Color {
    if dark { Color { A: 255, R: 40, G: 40, B: 43 } } else { Color { A: 255, R: 246, G: 246, B: 248 } }
}

fn create(comp: &Compositor) -> windows_core::Result<()> {
    let mon = monitors::under_cursor();
    let dpi = mon.scale();
    let look = prefs::look(prefs::Role::Themed);
    let mut glass = prefs::apply(GlassParams::dark((10.0, 10.0), RADIUS * dpi), &look);
    glass.solid = base(look.dark);
    let mut popup = Popup::new_with(comp, w!("AbraAbout"), Some(proc), WINDOW_EX_STYLE(0), glass, true)?;
    popup.panel.set_tier(Tier::Solid)?;
    let (pw, ph) = ((W * dpi).round() as i32, (H * dpi).round() as i32);
    popup.set_rect(mon.area.x + (mon.area.w - pw) / 2, mon.area.y + (mon.area.h - ph) * 2 / 5, pw, ph)?;
    let sprite = comp.CreateSpriteVisual()?;
    popup.content.Children()?.InsertAtTop(&sprite)?;
    let hwnd = popup.hwnd;
    let about = About { popup, sprite, gfx: Gfx::shared(comp)?, comp: comp.clone(), dpi, hover: false, down: None };
    WIN.with(|c| *c.borrow_mut() = Some(about));
    prefs::listen(hwnd);
    if SPECS.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
        let target = hwnd.0 as isize;
        let _ = std::thread::Builder::new().name("abra-about".into()).spawn(move || {
            let s = if std::env::var_os("NACRE_TEST_ABOUT").is_some() {
                Specs { model: "Contoh Laptop 14".into(), code: "X1400".into(), cpu: "Intel Core i5-1335U".into(), memory: "16 GB".into(), gpu: "Intel Iris Xe Graphics".into(), serial: "CONTOH123456".into(), windows: "11 Home 25H2".into(), laptop: true }
            } else {
                nacre_platform::about::specs()
            };
            *SPECS.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
            unsafe {
                let _ = PostMessageW(Some(HWND(target as *mut _)), WM_SPECS, WPARAM(0), LPARAM(0));
            }
        });
    }
    with(|a| {
        a.draw();
        a.popup.show_active();
        a.popup.zoom_in(&a.comp);
    });
    Ok(())
}

fn close() {
    let gone = WIN.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.take()));
    if let Some(a) = gone {
        prefs::unlisten(a.popup.hwnd);
        unsafe {
            let _ = DestroyWindow(a.popup.hwnd);
        }
    }
}

impl About {
    fn draw(&mut self) {
        let d = self.dpi;
        let dark = prefs::look(prefs::Role::Themed).dark;
        let ink = if dark { [245, 245, 247] } else { [29, 29, 31] };
        let soft = if dark { [160, 160, 166] } else { [110, 110, 115] };
        let (pw, ph) = (self.popup.rect.2 as u32, self.popup.rect.3 as u32);
        let mut p = Page::new(pw, ph, d);
        let s = SPECS.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default();

        let pressed = (self.down == Some(Hit::Close)).then_some(Button::Close);
        let (lw, lh, dots) = lights::render_some(d, self.hover, pressed, &[Button::Close], if dark { 84 } else { 214 });
        let (iw, ih) = ((160.0 * d) as u32, (100.0 * d) as u32);
        let art = device(iw, ih, s.laptop);
        p.put(&dots, lw, lh, LIGHTS_AT.0, LIGHTS_AT.1, None);
        p.put(&art, iw, ih, (W - 160.0) / 2.0, 46.0, None);
        p.line(&s.model, 21.0, 700, ink, W / 2.0, 164.0, 0.5, W - 36.0);
        p.line(&s.code, 12.0, 400, soft, W / 2.0, 193.0, 0.5, W - 60.0);
        let rows = [("Prosesor", &s.cpu), ("Memori", &s.memory), ("Grafis", &s.gpu), ("Nomor seri", &s.serial), ("Windows", &s.windows)];
        for (i, (label, value)) in rows.iter().filter(|r| !r.1.is_empty()).enumerate() {
            let y = 228.0 + i as f32 * 25.0;
            p.line(tr(label), 12.0, 600, ink, 116.0, y, 1.0, 100.0);
            p.line(value, 12.0, 400, soft, 124.0, y, 0.0, W - 124.0 - 16.0);
        }
        let press = self.down == Some(Hit::More);
        p.rounded(BUTTON, BUTTON.3 / 2.0, if dark { [255, 255, 255] } else { [0, 0, 0] }, match (dark, press) { (true, false) => 0.14, (true, true) => 0.24, (false, false) => 0.07, (false, true) => 0.14 });
        p.line(tr("Info Lainnya…"), 12.5, 500, ink, W / 2.0, BUTTON.1 + 5.5, 0.5, BUTTON.2 - 12.0);
        p.line(&format!("ABRA {}", env!("CARGO_PKG_VERSION")), 10.5, 400, soft, W / 2.0, 416.0, 0.5, W - 40.0);

        if let Err(e) = p.show(&self.gfx, &self.comp, &self.sprite) {
            log::line("about", &format!("gambar gagal: {e}"));
        }
    }

    fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        let (x, y) = (x as f32 / self.dpi, y as f32 / self.dpi);
        if lights::hit(x - LIGHTS_AT.0, y - LIGHTS_AT.1, 1.0) == Some(Button::Close) {
            return Some(Hit::Close);
        }
        inside(BUTTON, x, y).then_some(Hit::More)
    }

    fn retheme(&mut self) {
        let look = prefs::look(prefs::Role::Themed);
        let mut glass = prefs::apply(GlassParams::dark((10.0, 10.0), RADIUS * self.dpi), &look);
        glass.solid = base(look.dark);
        let _ = self.popup.panel.set_params(glass);
        self.draw();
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
            let over = with(|a| a.hit(p.x, p.y).is_some() || (p.y as f32) < 40.0 * a.dpi && (p.x as f32) < 84.0 * a.dpi).unwrap_or(false);
            LRESULT(if over { HTCLIENT } else { HTCAPTION } as isize)
        }
        WM_MOUSEMOVE => {
            with(|a| {
                if !a.hover {
                    a.hover = true;
                    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    let _ = TrackMouseEvent(&mut t);
                    a.draw();
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with(|a| {
                a.hover = false;
                a.down = None;
                a.draw();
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
            let done = with(|a| {
                let hit = a.down.take().filter(|d| a.hit(x, y) == Some(*d));
                a.draw();
                hit
            });
            match done.flatten() {
                Some(Hit::Close) => close(),
                Some(Hit::More) => launch::open("ms-settings:about"),
                None => {}
            }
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
        WM_SPECS => {
            with(|a| a.draw());
            LRESULT(0)
        }
        m if m == prefs::WM_PREFS => {
            with(|a| a.retheme());
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
