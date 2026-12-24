use crate::dock::menu::{Item as MItem, Menu, MENU_CLOSE, MENU_PICK};
use crate::prefs;
use nacre_core::lights::{self, Button, Layer, Tile};
use nacre_ui::glass::Tier;
use nacre_platform::log;
use nacre_platform::text::{self, Style};
use nacre_platform::wins::{focus, snapshot, tracker};
use nacre_ui::gfx::Gfx;
use nacre_ui::host::{attach, Host, Surface};
use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::w;
use windows::UI::Composition::{CompositionStretch, Compositor, SpriteVisual};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CAPTION_BUTTON_BOUNDS};
use windows::Win32::Graphics::Gdi::{ClientToScreen, GetDC, GetPixel, ReleaseDC};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::Vector2;

const WM_LIGHTS: u32 = WM_APP + 162;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_POPUPSYSTEMMENU: u32 = 0x0313;
const SC_DRAGMOVE: u32 = 0xF012;
const T_WATCH: usize = 1;
const T_SETTLE: usize = 2;
const T_TILE: usize = 3;
const TILE_HOVER_MS: u32 = 650;
const TILE_ID: usize = 100;
const TILE_GAP: f32 = 8.0;
const CORNER: f32 = 8.0;
const TITLE_PX: f32 = 13.0;

static LIGHTS_HWND: AtomicIsize = AtomicIsize::new(0);

#[derive(Clone, PartialEq)]
struct Bar {
    w: i32,
    h: i32,
    frame_w: i32,
    bg: [u8; 3],
    title: String,
    scale: f32,
    buttons: (i32, i32),
}

struct Lights {
    hwnd: HWND,
    comp: Compositor,
    gfx: Gfx,
    surface: Surface,
    sprite: SpriteVisual,
    target: isize,
    bar: Option<Bar>,
    bg_for: isize,
    bg: [u8; 3],
    hover: bool,
    down: Option<Button>,
    drawn: Option<(Bar, bool, Option<Button>)>,
    shown: bool,
    skipped: isize,
    menu: Option<Menu>,
    tile_armed: bool,
}

thread_local! {
    static LIGHTS: RefCell<Option<Lights>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Lights) -> R) -> Option<R> {
    LIGHTS.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

fn hook(event: u32, hwnd: isize) {
    let h = LIGHTS_HWND.load(Ordering::Relaxed);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), WM_LIGHTS, WPARAM(event as usize), LPARAM(hwnd));
        }
    }
}

fn noop() {}

pub fn init(host: &Host) -> windows_core::Result<()> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("AbraLights");
        RegisterClassW(&WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(proc),
            hInstance: hi,
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        });
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            w!("abra-lights"),
            WS_POPUP,
            0, 0, 60, 20,
            None, None, Some(hi), None,
        )?;
        let surface = attach(&host.compositor, hwnd, (60.0, 20.0))?;
        let sprite = host.compositor.CreateSpriteVisual()?;
        surface.root.Children()?.InsertAtTop(&sprite)?;
        let gfx = Gfx::shared(&host.compositor)?;
        LIGHTS_HWND.store(hwnd.0 as isize, Ordering::Relaxed);
        LIGHTS.with(|c| {
            *c.borrow_mut() = Some(Lights {
                hwnd,
                comp: host.compositor.clone(),
                gfx,
                surface,
                sprite,
                target: 0,
                bar: None,
                bg_for: 0,
                bg: [255, 255, 255],
                hover: false,
                down: None,
                drawn: None,
                shown: false,
                skipped: 0,
                menu: None,
                tile_armed: false,
            })
        });
        prefs::listen(hwnd);
        tracker::install(noop);
        tracker::install_fx(hook);
        with(|l| l.retarget(focus::foreground()));
        log::line("lights", "siap");
    }
    Ok(())
}

fn enabled() -> bool {
    prefs::get().traffic_lights
}

fn eligible(h: isize) -> bool {
    unsafe {
        let hw = HWND(h as *mut _);
        if h == 0 || !IsWindow(Some(hw)).as_bool() || !IsWindowVisible(hw).as_bool() || IsIconic(hw).as_bool() {
            return false;
        }
        let style = GetWindowLongPtrW(hw, GWL_STYLE) as u32;
        let ex = GetWindowLongPtrW(hw, GWL_EXSTYLE) as u32;
        if style & WS_CAPTION.0 != WS_CAPTION.0 || style & WS_SYSMENU.0 == 0 || ex & WS_EX_TOOLWINDOW.0 != 0 || ex & WS_EX_TOPMOST.0 != 0 {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hw, Some(&mut pid));
        pid != std::process::id()
    }
}

struct Geometry {
    x: i32,
    y: i32,
    frame_w: i32,
    caption_h: i32,
    buttons_left: i32,
    scale: f32,
}

fn geometry(h: isize) -> Option<Geometry> {
    let (fx, fy, fw, _) = snapshot::frame_rect(h)?;
    unsafe {
        let hw = HWND(h as *mut _);
        let dpi = GetDpiForWindow(hw).max(96);
        let scale = dpi as f32 / 96.0;
        let caption = GetSystemMetricsForDpi(SM_CYCAPTION, dpi);
        let mut client = POINT::default();
        if !ClientToScreen(hw, &mut client).as_bool() {
            return None;
        }
        let caption_h = client.y - fy;
        if caption_h < caption * 3 / 4 || caption_h > caption * 3 {
            return None;
        }
        let mut win = RECT::default();
        GetWindowRect(hw, &mut win).ok()?;
        let mut b = RECT::default();
        let buttons_left = if DwmGetWindowAttribute(hw, DWMWA_CAPTION_BUTTON_BOUNDS, &mut b as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).is_ok() && b.right > b.left {
            win.left + b.left
        } else {
            fx + fw - (138.0 * scale) as i32
        };
        Some(Geometry { x: fx, y: fy, frame_w: fw, caption_h, buttons_left: buttons_left.min(fx + fw), scale })
    }
}

fn sample(x: i32, y: i32) -> Option<[u8; 3]> {
    unsafe {
        let dc = GetDC(None);
        let c = GetPixel(dc, x, y);
        ReleaseDC(None, dc);
        (c.0 != u32::MAX).then(|| [(c.0 & 0xFF) as u8, ((c.0 >> 8) & 0xFF) as u8, ((c.0 >> 16) & 0xFF) as u8])
    }
}

fn title_of(h: isize) -> String {
    unsafe {
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(HWND(h as *mut _), &mut buf);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

impl Lights {
    fn hide(&mut self) {
        if self.shown {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.shown = false;
        }
        self.hover = false;
        self.down = None;
    }

    fn retarget(&mut self, h: isize) {
        if h == self.hwnd.0 as isize {
            return;
        }
        if !enabled() || !eligible(h) {
            self.target = 0;
            self.hide();
            return;
        }
        if h != self.target {
            self.hover = false;
            self.down = None;
            self.bg_for = 0;
        }
        self.target = h;
        self.place(true);
        unsafe {
            SetTimer(Some(self.hwnd), T_WATCH, 300, None);
        }
    }

    fn place(&mut self, resample: bool) {
        let h = self.target;
        if !enabled() || !eligible(h) {
            self.hide();
            return;
        }
        let Some(g) = geometry(h) else {
            if self.skipped != h {
                log::line("lights", &format!("hwnd={h} tanpa title bar standar, dilewati"));
                self.skipped = h;
            }
            self.hide();
            return;
        };
        let (bw, bh) = lights::size(g.scale);
        let w = g.buttons_left - g.x;
        if w < bw as i32 * 2 {
            self.hide();
            return;
        }
        let cy = g.caption_h / 2;
        if resample || self.bg_for != h {
            if let Some(c) = sample(g.buttons_left + (3.0 * g.scale) as i32, g.y + cy) {
                self.bg = c;
                self.bg_for = h;
            }
        }
        let buttons = (((lights::LEFT - lights::PAD) * g.scale).round() as i32, cy - bh as i32 / 2);
        let bar = Bar { w, h: g.caption_h, frame_w: g.frame_w, bg: self.bg, title: title_of(h), scale: g.scale, buttons };
        self.bar = Some(bar);
        self.draw();
        unsafe {
            let hw = HWND(h as *mut _);
            let prev = GetWindow(hw, GW_HWNDPREV).unwrap_or_default();
            let above_target = !prev.0.is_null() && prev != self.hwnd && (GetWindowLongPtrW(prev, GWL_EXSTYLE) as u32) & WS_EX_TOPMOST.0 == 0;
            let after = if above_target { prev } else { HWND_TOP };
            let _ = SetWindowPos(self.hwnd, Some(after), g.x, g.y, w, g.caption_h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        self.shown = true;
    }

    fn draw(&mut self) {
        let Some(bar) = self.bar.clone() else { return };
        let glyphs = self.hover || self.down.is_some();
        let key = (bar.clone(), glyphs, self.down);
        if self.drawn.as_ref() == Some(&key) {
            return;
        }
        let (bw, bh, buttons) = lights::render(bar.scale, glyphs, self.down);
        let style = Style { px: (TITLE_PX * bar.scale).round() as i32, weight: 600 };
        let pad = (8.0 * bar.scale) as i32;
        let left_limit = bar.buttons.0 + bw as i32 + pad;
        let room = bar.w - pad - left_limit;
        let mut label = bar.title.clone();
        let mut tw = text::measure(&label, &style).0;
        while tw > room && !label.is_empty() {
            label.pop();
            let cut = format!("{}…", label.trim_end());
            tw = text::measure(&cut, &style).0;
            if tw <= room {
                label = cut;
                break;
            }
        }
        let th = (style.px as f32 * 1.4).ceil() as i32;
        let mask = lights::title_x(bar.frame_w, tw, left_limit, bar.w - pad).and_then(|x| text::render(&label, &style, tw + 2, th).map(|m| (x, m)));
        let mut layers = vec![Layer { bgra: &buttons, w: bw, h: bh, x: bar.buttons.0, y: bar.buttons.1, tint: None }];
        if let Some((x, m)) = &mask {
            layers.push(Layer { bgra: &m.bgra, w: m.w, h: m.h, x: *x, y: (bar.h - th) / 2, tint: Some(lights::title_color(bar.bg)) });
        }
        let px = lights::compose(bar.w as u32, bar.h as u32, bar.bg, CORNER * bar.scale, &layers);
        let go = || -> windows_core::Result<()> {
            let s = self.gfx.surface_from_bgra(bar.w as u32, bar.h as u32, &px)?;
            let brush = self.comp.CreateSurfaceBrushWithSurface(&s)?;
            brush.SetStretch(CompositionStretch::None)?;
            self.sprite.SetBrush(&brush)?;
            self.sprite.SetSize(Vector2 { X: bar.w as f32, Y: bar.h as f32 })?;
            self.surface.root.SetSize(Vector2 { X: bar.w as f32, Y: bar.h as f32 })?;
            Ok(())
        };
        if go().is_ok() {
            self.drawn = Some(key);
        }
    }

    fn local(lp: LPARAM) -> (f32, f32) {
        ((lp.0 & 0xFFFF) as i16 as f32, ((lp.0 >> 16) & 0xFFFF) as i16 as f32)
    }

    fn button_at(&self, lp: LPARAM) -> Option<Button> {
        let bar = self.bar.as_ref()?;
        let (x, y) = Self::local(lp);
        lights::hit(x - bar.buttons.0 as f32, y - bar.buttons.1 as f32, bar.scale)
    }

    fn over_cluster(&self, lp: LPARAM) -> bool {
        let Some(bar) = self.bar.as_ref() else { return false };
        let (w, h) = lights::size(bar.scale);
        let (x, y) = Self::local(lp);
        x >= bar.buttons.0 as f32 && x < (bar.buttons.0 + w as i32) as f32 && y >= bar.buttons.1 as f32 && y < (bar.buttons.1 + h as i32) as f32
    }

    fn on_move(&mut self, lp: LPARAM) {
        unsafe {
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
        }
        let over = self.over_cluster(lp);
        if over != self.hover {
            self.hover = over;
            self.draw();
        }
        let on_zoom = self.button_at(lp) == Some(Button::Zoom) && self.down.is_none();
        if on_zoom != self.tile_armed {
            self.tile_armed = on_zoom;
            unsafe {
                if on_zoom {
                    SetTimer(Some(self.hwnd), T_TILE, TILE_HOVER_MS, None);
                } else {
                    let _ = KillTimer(Some(self.hwnd), T_TILE);
                }
            }
        }
    }

    fn show_tiles(&mut self) {
        let Some(bar) = self.bar.clone() else { return };
        if self.target == 0 || !self.shown {
            return;
        }
        if self.menu.is_none() {
            self.menu = Menu::new(&self.comp, self.hwnd, bar.scale, Tier::Full).ok();
        }
        let mut items = vec![MItem::heading(prefs::tr("Pindahkan & Ubah Ukuran"))];
        for (i, t) in Tile::ALL.iter().enumerate() {
            if *t == Tile::TopLeft {
                items.push(MItem::separator());
                items.push(MItem::heading(prefs::tr("Isi & Atur")));
            }
            items.push(MItem::action(TILE_ID + i, prefs::tr(t.label()), true));
        }
        let mut origin = POINT::default();
        unsafe {
            let _ = ClientToScreen(self.hwnd, &mut origin);
        }
        let (cx, _) = lights::center(Button::Zoom, bar.scale);
        let x = origin.x + bar.buttons.0 + cx as i32;
        let y = origin.y + bar.h;
        let comp = self.comp.clone();
        let gfx = self.gfx.clone();
        if let Some(m) = self.menu.as_mut() {
            let _ = m.show_below(&comp, &gfx, items, x, y);
        }
    }

    fn hide_menu(&self) {
        if let Some(m) = &self.menu {
            m.hide();
        }
    }

    fn apply_tile(&mut self, tile: Tile) {
        let h = self.target;
        if h == 0 {
            return;
        }
        let t = HWND(h as *mut _);
        unsafe {
            if IsZoomed(t).as_bool() {
                let _ = ShowWindow(t, SW_RESTORE);
            }
        }
        let Some((fx, fy, fw, fh)) = snapshot::frame_rect(h) else { return };
        let mut win = RECT::default();
        if unsafe { GetWindowRect(t, &mut win) }.is_err() {
            return;
        }
        let mon = nacre_platform::monitors::at(fx + fw / 2, fy + fh / 2);
        let scale = unsafe { GetDpiForWindow(t) }.max(96) as f32 / 96.0;
        let work = (mon.work.x, mon.work.y, mon.work.w, mon.work.h);
        let (x, y, w, ht) = lights::tile_rect(tile, work, (TILE_GAP * scale) as i32, (fw, fh));
        let (ml, mt) = (fx - win.left, fy - win.top);
        let (mr, mb) = (win.right - (fx + fw), win.bottom - (fy + fh));
        unsafe {
            let _ = SetWindowPos(t, None, x - ml, y - mt, w + ml + mr, ht + mt + mb, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        log::line("lights", &format!("tile {tile:?} hwnd={h} -> ({x},{y},{w},{ht})"));
        self.place(true);
    }

    fn on_leave(&mut self) {
        if self.tile_armed {
            self.tile_armed = false;
            unsafe {
                let _ = KillTimer(Some(self.hwnd), T_TILE);
            }
        }
        if self.hover {
            self.hover = false;
            self.draw();
        }
    }

    fn on_down(&mut self, lp: LPARAM) {
        self.hide_menu();
        self.tile_armed = false;
        unsafe {
            let _ = KillTimer(Some(self.hwnd), T_TILE);
        }
        self.down = self.button_at(lp);
        if self.down.is_some() {
            unsafe {
                SetCapture(self.hwnd);
            }
            self.draw();
            return;
        }
        unsafe {
            let _ = ReleaseCapture();
            let _ = PostMessageW(Some(HWND(self.target as *mut _)), WM_SYSCOMMAND, WPARAM(SC_DRAGMOVE as usize), LPARAM(0));
        }
    }

    fn on_up(&mut self, lp: LPARAM) {
        let Some(pressed) = self.down.take() else { return };
        unsafe {
            let _ = ReleaseCapture();
        }
        self.draw();
        if self.button_at(lp) == Some(pressed) {
            self.act(pressed);
        }
    }

    fn on_double(&mut self, lp: LPARAM) {
        if self.button_at(lp).is_none() {
            self.act(Button::Zoom);
        }
    }

    fn on_right(&mut self, lp: LPARAM) {
        let (x, y) = Self::local(lp);
        let mut p = POINT { x: x as i32, y: y as i32 };
        unsafe {
            let _ = ClientToScreen(self.hwnd, &mut p);
            let packed = ((p.y as u32 & 0xFFFF) << 16) | (p.x as u32 & 0xFFFF);
            let _ = PostMessageW(Some(HWND(self.target as *mut _)), WM_POPUPSYSTEMMENU, WPARAM(0), LPARAM(packed as isize));
        }
    }

    fn act(&mut self, b: Button) {
        let t = HWND(self.target as *mut _);
        let cmd = match b {
            Button::Close => SC_CLOSE,
            Button::Minimize => SC_MINIMIZE,
            Button::Zoom => {
                if unsafe { IsZoomed(t) }.as_bool() {
                    SC_RESTORE
                } else {
                    SC_MAXIMIZE
                }
            }
        };
        let ok = unsafe { PostMessageW(Some(t), WM_SYSCOMMAND, WPARAM(cmd as usize), LPARAM(0)) }.is_ok();
        log::line("lights", &format!("{b:?} hwnd={} ok={ok}", self.target));
        if b != Button::Zoom {
            self.hide();
        }
        unsafe {
            SetTimer(Some(self.hwnd), T_SETTLE, 250, None);
        }
    }

    fn on_event(&mut self, ev: u32, h: isize) {
        match ev {
            tracker::EV_FOREGROUND => self.retarget(h),
            tracker::EV_SHOW | tracker::EV_UNCLOAKED if h != self.target && h == focus::foreground() => self.retarget(h),
            tracker::EV_LOCATION if h == self.target => self.place(false),
            tracker::EV_MOVESIZE_END if h == self.target => self.place(true),
            tracker::EV_MINIMIZE_START | tracker::EV_DESTROY if h == self.target => {
                self.target = 0;
                self.hide();
            }
            tracker::EV_MINIMIZE_END => self.retarget(focus::foreground()),
            _ => {}
        }
    }

    fn watch(&mut self) {
        if self.target == 0 {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), T_WATCH);
            }
            return;
        }
        if self.down.is_none() {
            self.place(true);
        }
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_LIGHTS => {
            with(|l| l.on_event(wp.0 as u32, lp.0));
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            with(|l| l.on_move(lp));
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with(|l| l.on_leave());
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            with(|l| l.on_down(lp));
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            with(|l| l.on_up(lp));
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            with(|l| l.on_double(lp));
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            with(|l| l.on_right(lp));
            LRESULT(0)
        }
        WM_TIMER => {
            match wp.0 {
                T_WATCH => {
                    with(|l| l.watch());
                }
                T_SETTLE => {
                    let _ = KillTimer(Some(hwnd), T_SETTLE);
                    with(|l| l.retarget(focus::foreground()));
                }
                T_TILE => {
                    let _ = KillTimer(Some(hwnd), T_TILE);
                    with(|l| {
                        l.tile_armed = false;
                        l.show_tiles();
                    });
                }
                _ => {}
            }
            LRESULT(0)
        }
        m if m == MENU_PICK => {
            let id = wp.0;
            with(|l| {
                l.hide_menu();
                if let Some(t) = id.checked_sub(TILE_ID).and_then(|i| Tile::ALL.get(i)) {
                    l.apply_tile(*t);
                }
            });
            LRESULT(0)
        }
        m if m == MENU_CLOSE => {
            with(|l| l.hide_menu());
            LRESULT(0)
        }
        prefs::WM_PREFS => {
            with(|l| {
                l.drawn = None;
                l.retarget(focus::foreground());
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
