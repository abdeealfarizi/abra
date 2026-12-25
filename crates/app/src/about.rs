use crate::lift::Lift;
use crate::page::{inside, Page, Rect};
use crate::popup::Popup;
use crate::prefs::{self, tr};
use nacre_core::about::{button_width, device, plate, row, split, Plate, Specs, CODE_Y, NAME_Y, PICTURE, PLATE_W};
use nacre_core::lights::{self, Button};
use nacre_platform::{launch, log, monitors};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::GlassParams;
use std::cell::RefCell;
use std::sync::Mutex;
use windows::core::w;
use windows::UI::Composition::{Compositor, SpriteVisual};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::*;

const RADIUS: f32 = 17.0;
const LIGHTS_AT: (f32, f32) = (16.0, 16.0);
const LIGHTS_PITCH: f32 = 23.0;
const BUTTON_RADIUS: f32 = 6.0;
const HOME: &str = "https://github.com/abdeealfarizi/abra";
const WM_SPECS: u32 = WM_APP + 171;
const WM_MOUSELEAVE: u32 = 0x02A3;

static SPECS: Mutex<Option<Specs>> = Mutex::new(None);

struct About {
    popup: Popup,
    lift: Option<Lift>,
    link: (f32, f32),
    more: f32,
    sprite: SpriteVisual,
    gfx: Gfx,
    comp: Compositor,
    dpi: f32,
    down: Option<Hit>,
}

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Close,
    More,
    Home,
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

type Row = (&'static str, String);

fn rows(s: &Specs) -> Vec<Row> {
    [("Prosesor", &s.cpu), ("Grafis", &s.gpu), ("Memori", &s.memory), ("Nomor seri", &s.serial), ("Windows", &s.windows)]
        .into_iter()
        .filter(|r| !r.1.is_empty())
        .map(|(label, value)| (label, value.clone()))
        .collect()
}

fn specs() -> Specs {
    SPECS.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

fn sheet(s: &Specs) -> Plate {
    let n = rows(s).len();
    plate(if n == 0 { 5 } else { n })
}

fn create(comp: &Compositor) -> windows_core::Result<()> {
    let mon = monitors::under_cursor();
    let dpi = mon.scale();
    let glass = prefs::apply(GlassParams::dark((10.0, 10.0), RADIUS * dpi), &prefs::sheet_look());
    let mut popup = Popup::new_with(comp, w!("AbraAbout"), Some(proc), WINDOW_EX_STYLE(0), glass, true)?;
    let (pw, ph) = ((PLATE_W * dpi).round() as i32, (sheet(&specs()).h * dpi).round() as i32);
    popup.set_rect(mon.area.x + (mon.area.w - pw) / 2, mon.area.y + (mon.area.h - ph) * 2 / 5, pw, ph)?;
    let sprite = comp.CreateSpriteVisual()?;
    popup.content.Children()?.InsertAtTop(&sprite)?;
    let hwnd = popup.hwnd;
    let about = About { popup, lift: Lift::window(comp).ok(), link: (0.0, 0.0), more: button_width(0.0), sprite, gfx: Gfx::shared(comp)?, comp: comp.clone(), dpi, down: None };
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
        a.shade(true);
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
    fn shade(&mut self, fade: bool) {
        let (hwnd, rect, d) = (self.popup.hwnd, self.popup.rect, self.dpi);
        if let Some(l) = &mut self.lift {
            let _ = l.show(&self.gfx, hwnd, rect, RADIUS, d, fade);
        }
    }

    fn settle(&mut self) {
        let h = (sheet(&specs()).h * self.dpi).round() as i32;
        let (x, y, w, old) = self.popup.rect;
        if h != old {
            let _ = self.popup.set_rect(x, y, w, h);
            self.shade(false);
        }
        self.draw();
    }

    fn draw(&mut self) {
        let d = self.dpi;
        let dark = prefs::sheet_look().dark;
        let ink = if dark { [255; 3] } else { [0; 3] };
        let (main, soft, faint) = if dark { ((ink, 0.85), (ink, 0.55), (ink, 0.26)) } else { ((ink, 0.85), (ink, 0.5), (ink, 0.26)) };
        let mut p = Page::new(self.popup.rect.2 as u32, self.popup.rect.3 as u32, d);
        let s = specs();
        let at = sheet(&s);

        for b in Button::ALL {
            let live = b == Button::Close;
            let cx = LIGHTS_AT.0 + b.index() as f32 * LIGHTS_PITCH;
            if live {
                let (n, dot) = lights::dot(b, d, self.down == Some(Hit::Close), None);
                let half = n as f32 / 2.0 / d;
                p.put(&dot, n, n, cx - half, LIGHTS_AT.1 - half, None);
            } else {
                p.dab(cx, LIGHTS_AT.1, lights::BIG / 2.0, (ink, 0.16), |x, y| x.hypot(y) <= lights::BIG / 2.0);
            }
        }
        let (iw, ih) = ((PICTURE.2 * d).round() as u32, (PICTURE.3 * d).round() as u32);
        p.put(&device(iw, ih, s.laptop), iw, ih, PICTURE.0, PICTURE.1, None);
        let middle = PLATE_W / 2.0;
        p.cap(&s.model, 24.0, 700, main, middle, NAME_Y, 0.5, PLATE_W - 32.0);
        p.cap(&s.code, 11.0, 400, faint, middle, CODE_Y, 0.5, PLATE_W - 60.0);

        let list = rows(&s);
        let widest = |all: &mut dyn Iterator<Item = f32>| all.fold(0.0f32, f32::max);
        let labels = widest(&mut list.iter().map(|r| p.width(tr(r.0), 11.0, 400)));
        let values = widest(&mut list.iter().map(|r| p.width(&r.1, 11.0, 400)));
        let (edge, from, room) = split(labels, values);
        for (i, (label, value)) in list.iter().enumerate() {
            p.cap(tr(label), 11.0, 400, main, edge, row(i), 1.0, labels + 1.0);
            p.cap(value, 11.0, 400, soft, from, row(i), 0.0, room + 1.0);
        }

        self.more = button_width(p.width(tr("Info Lainnya…"), 13.0, 400));
        let more = self.more_rect();
        let press = self.down == Some(Hit::More);
        p.rounded(more, BUTTON_RADIUS, ink, match (dark, press) { (false, false) => 0.06, (false, true) => 0.14, (true, false) => 0.12, (true, true) => 0.22 });
        p.cap(tr("Info Lainnya…"), 13.0, 400, main, middle, more.1 + more.3 / 2.0, 0.5, more.2 - 10.0);

        let wide = p.cap(tr("Kode Sumber dan Lisensi"), 11.0, 400, faint, middle, at.foot[0], 0.5, PLATE_W - 32.0);
        self.link = (middle - wide / 2.0, wide);
        p.rounded((self.link.0, at.foot[0] + 6.0, wide, 1.0), 0.0, ink, 0.26);
        p.cap(&format!("ABRA {}", env!("CARGO_PKG_VERSION")), 11.0, 400, faint, middle, at.foot[1], 0.5, PLATE_W - 32.0);
        p.cap("\u{00A9} 2026 Abdee Alfarizi", 11.0, 400, faint, middle, at.foot[2], 0.5, PLATE_W - 32.0);

        if let Err(e) = p.show(&self.gfx, &self.comp, &self.sprite) {
            log::line("about", &format!("gambar gagal: {e}"));
        }
    }

    fn more_rect(&self) -> Rect {
        let (y, h) = sheet(&specs()).button;
        ((PLATE_W - self.more) / 2.0, y, self.more, h)
    }

    fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        let (x, y) = (x as f32 / self.dpi, y as f32 / self.dpi);
        if (x - LIGHTS_AT.0).hypot(y - LIGHTS_AT.1) <= lights::BIG / 2.0 + 1.0 {
            return Some(Hit::Close);
        }
        if inside((self.link.0, sheet(&specs()).foot[0] - 8.0, self.link.1, 16.0), x, y) {
            return Some(Hit::Home);
        }
        inside(self.more_rect(), x, y).then_some(Hit::More)
    }

    fn retheme(&mut self) {
        let _ = self.popup.panel.set_params(prefs::apply(GlassParams::dark((10.0, 10.0), RADIUS * self.dpi), &prefs::sheet_look()));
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
            let over = with(|a| a.hit(p.x, p.y).is_some() || (p.y as f32) < 32.0 * a.dpi && (p.x as f32) < 72.0 * a.dpi).unwrap_or(false);
            LRESULT(if over { HTCLIENT } else { HTCAPTION } as isize)
        }
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with(|a| {
                if a.down.take().is_some() {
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
            let done = with(|a| {
                let hit = a.down.take().filter(|d| a.hit(x, y) == Some(*d));
                a.draw();
                hit
            });
            match done.flatten() {
                Some(Hit::Close) => close(),
                Some(Hit::More) => launch::open("ms-settings:about"),
                Some(Hit::Home) => launch::open(HOME),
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
            with(|a| a.settle());
            LRESULT(0)
        }
        WM_MOVE => {
            let (x, y) = point(lp);
            with(|a| {
                a.popup.rect.0 = x;
                a.popup.rect.1 = y;
                a.shade(false);
            });
            LRESULT(0)
        }
        m if m == prefs::WM_PREFS => {
            with(|a| a.retheme());
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
