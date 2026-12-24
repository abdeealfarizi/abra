use crate::prefs;
use nacre_core::display::Area;
use nacre_core::shot;
use nacre_platform::screen::{self, Shot};
use nacre_platform::wins::snapshot;
use nacre_platform::{launch, log, monitors, time};
use nacre_ui::gfx::Gfx;
use nacre_ui::host::{attach, Host, Surface};
use std::cell::RefCell;
use std::path::PathBuf;
use windows::core::w;
use windows::UI::Composition::{CompositionStretch, Compositor, SpriteVisual};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AlphaBlend, BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateDIBSection, CreateSolidBrush, DeleteDC, DeleteObject, EndPaint, FrameRect,
    InvalidateRect, SelectObject, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, PAINTSTRUCT, SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, VK_ESCAPE, VK_SPACE};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::Vector2;

const THUMB_MAX: f32 = 200.0;
const THUMB_MARGIN: f32 = 18.0;
const THUMB_MS: u32 = 5000;
const T_THUMB: usize = 1;
const WM_TEST_SHOT: u32 = WM_APP + 163;

struct Select {
    hwnd: HWND,
    area: Area,
    frozen: Shot,
    bitmap: HBITMAP,
    start: Option<(i32, i32)>,
    now: (i32, i32),
    window_mode: bool,
    hovered: Option<(i32, i32, i32, i32)>,
}

struct Thumb {
    hwnd: HWND,
    comp: Compositor,
    gfx: Gfx,
    surface: Surface,
    sprite: SpriteVisual,
    path: Option<PathBuf>,
}

thread_local! {
    static SELECT: RefCell<Option<Select>> = const { RefCell::new(None) };
    static THUMB: RefCell<Option<Thumb>> = const { RefCell::new(None) };
}

pub fn init(host: &Host) -> windows_core::Result<()> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(thumb_proc), hInstance: hi, lpszClassName: w!("AbraShotThumb"), hCursor: LoadCursorW(None, IDC_HAND)?, ..Default::default() });
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(select_proc), hInstance: hi, lpszClassName: w!("AbraShotSelect"), hCursor: LoadCursorW(None, IDC_CROSS)?, ..Default::default() });
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("AbraShotThumb"),
            w!("abra-shot-thumb"),
            WS_POPUP,
            0, 0, 10, 10,
            None, None, Some(hi), None,
        )?;
        let surface = attach(&host.compositor, hwnd, (10.0, 10.0))?;
        let sprite = host.compositor.CreateSpriteVisual()?;
        surface.root.Children()?.InsertAtTop(&sprite)?;
        let gfx = Gfx::shared(&host.compositor)?;
        THUMB.with(|c| *c.borrow_mut() = Some(Thumb { hwnd, comp: host.compositor.clone(), gfx, surface, sprite, path: None }));
        if let Ok(mode) = std::env::var("NACRE_TEST_SHOT") {
            let h = hwnd.0 as isize;
            let _ = std::thread::Builder::new().name("abra-test-shot".into()).spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(3000));
                let _ = PostMessageW(Some(HWND(h as *mut _)), WM_TEST_SHOT, WPARAM(usize::from(mode == "area")), LPARAM(0));
            });
        }
    }
    Ok(())
}

fn now_stem() -> String {
    let t = time::local_now();
    shot::file_stem(prefs::get().lang, (t.year, t.month, t.day), (t.hour, t.minute, t.second))
}

fn save(w: u32, h: u32, bgra: &[u8]) -> Option<PathBuf> {
    let dir = std::env::var_os("NACRE_SHOT_DIR")
        .map(PathBuf::from)
        .or_else(screen::desktop_dir)
        .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Desktop")))?;
    let name = shot::unique_name(&now_stem(), |n| dir.join(n).exists());
    let path = dir.join(name);
    if screen::save_png(&path, w, h, bgra) {
        log::line("shot", &format!("disimpan {}x{}", w, h));
        Some(path)
    } else {
        log::line("shot", "gagal menyimpan");
        None
    }
}

pub fn full() {
    crate::sound::ui(nacre_core::chime::Chime::Shutter);
    let cursor = monitors::under_cursor();
    let mut last = None;
    for m in monitors::list() {
        if let Some(s) = screen::capture(m.area) {
            if let Some(p) = save(s.w, s.h, &s.bgra) {
                if m.area == cursor.area || last.is_none() {
                    last = Some((p, s));
                }
            }
        }
    }
    if let Some((p, s)) = last {
        show_thumb(p, &s.bgra, s.w, s.h, cursor.work);
    }
}

fn virtual_area() -> Area {
    let list = monitors::list();
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for m in &list {
        x0 = x0.min(m.area.x);
        y0 = y0.min(m.area.y);
        x1 = x1.max(m.area.right());
        y1 = y1.max(m.area.bottom());
    }
    if list.is_empty() {
        return Area::new(0, 0, 1, 1);
    }
    Area::new(x0, y0, x1 - x0, y1 - y0)
}

pub fn select() {
    if SELECT.with(|c| c.borrow().is_some()) {
        return;
    }
    let area = virtual_area();
    let Some(frozen) = screen::capture(area) else { return };
    unsafe {
        let Ok(hi) = GetModuleHandleW(None) else { return };
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            w!("AbraShotSelect"),
            w!("abra-shot-select"),
            WS_POPUP,
            area.x, area.y, area.w, area.h,
            None, None, Some(hi.into()), None,
        ) else {
            return;
        };
        let bitmap = to_bitmap(&frozen);
        SELECT.with(|c| {
            *c.borrow_mut() = Some(Select { hwnd, area, frozen, bitmap, start: None, now: (0, 0), window_mode: false, hovered: None });
        });
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
}

fn to_bitmap(s: &Shot) -> HBITMAP {
    unsafe {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: s.w as i32,
                biHeight: -(s.h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        match CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(b) if !bits.is_null() => {
                std::ptr::copy_nonoverlapping(s.bgra.as_ptr(), bits as *mut u8, s.bgra.len());
                b
            }
            _ => HBITMAP::default(),
        }
    }
}

fn window_under(x: i32, y: i32, own: HWND) -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let mut h = GetTopWindow(None).ok()?;
        loop {
            if h != own && IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() {
                let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
                let mut pid = 0u32;
                GetWindowThreadProcessId(h, Some(&mut pid));
                if ex & WS_EX_TOOLWINDOW.0 == 0 && pid != std::process::id() {
                    if let Some((fx, fy, fw, fh)) = snapshot::frame_rect(h.0 as isize) {
                        if x >= fx && x < fx + fw && y >= fy && y < fy + fh && fw > 40 && fh > 40 {
                            return Some((fx, fy, fw, fh));
                        }
                    }
                }
            }
            h = GetWindow(h, GW_HWNDNEXT).ok()?;
        }
    }
}

impl Select {
    fn rect(&self) -> Option<(i32, i32, i32, i32)> {
        if self.window_mode {
            return self.hovered.map(|(x, y, w, h)| (x - self.area.x, y - self.area.y, w, h));
        }
        self.start.map(|s| shot::normalize(s, self.now))
    }

    fn paint(&self) {
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(self.hwnd, &mut ps);
            let (w, h) = (self.area.w, self.area.h);
            let back = CreateCompatibleDC(Some(dc));
            let canvas = CreateCompatibleBitmap(dc, w, h);
            let old_canvas = SelectObject(back, canvas.into());
            let src = CreateCompatibleDC(Some(dc));
            let old_src = SelectObject(src, self.bitmap.into());
            let _ = BitBlt(back, 0, 0, w, h, Some(src), 0, 0, SRCCOPY);
            if let Some((x, y, rw, rh)) = self.rect().filter(|r| r.2 > 0 && r.3 > 0) {
                let tint = CreateCompatibleDC(Some(dc));
                let one = CreateCompatibleBitmap(dc, 1, 1);
                let old_tint = SelectObject(tint, one.into());
                let gray = CreateSolidBrush(COLORREF(0x00808080));
                let _ = windows::Win32::Graphics::Gdi::FillRect(tint, &RECT { left: 0, top: 0, right: 1, bottom: 1 }, gray);
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 70, AlphaFormat: 0 };
                let _ = AlphaBlend(back, x, y, rw, rh, tint, 0, 0, 1, 1, blend);
                let white = CreateSolidBrush(COLORREF(0x00FFFFFF));
                FrameRect(back, &RECT { left: x, top: y, right: x + rw, bottom: y + rh }, white);
                SelectObject(tint, old_tint);
                let _ = DeleteObject(one.into());
                let _ = DeleteObject(gray.into());
                let _ = DeleteObject(white.into());
                let _ = DeleteDC(tint);
            }
            let _ = BitBlt(dc, 0, 0, w, h, Some(back), 0, 0, SRCCOPY);
            SelectObject(src, old_src);
            SelectObject(back, old_canvas);
            let _ = DeleteObject(canvas.into());
            let _ = DeleteDC(src);
            let _ = DeleteDC(back);
            let _ = EndPaint(self.hwnd, &ps);
        }
    }

    fn finish(&self) -> Option<(PathBuf, Vec<u8>, u32, u32)> {
        let r = self.rect()?;
        crate::sound::ui(nacre_core::chime::Chime::Shutter);
        let (w, h, px) = shot::crop(&self.frozen.bgra, self.frozen.w, self.frozen.h, r)?;
        let p = save(w, h, &px)?;
        Some((p, px, w, h))
    }
}

fn close_select(save_it: bool) {
    let taken = SELECT.with(|c| c.borrow_mut().take());
    let Some(sel) = taken else { return };
    unsafe {
        let _ = ReleaseCapture();
        let _ = DestroyWindow(sel.hwnd);
        let _ = DeleteObject(sel.bitmap.into());
    }
    if save_it {
        if let Some((p, px, w, h)) = sel.finish() {
            let work = monitors::under_cursor().work;
            show_thumb(p, &px, w, h, work);
        }
    }
}

fn local(lp: LPARAM) -> (i32, i32) {
    ((lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32)
}

unsafe extern "system" fn select_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            SELECT.with(|c| {
                if let Some(s) = c.borrow().as_ref() {
                    s.paint();
                }
            });
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_LBUTTONDOWN => {
            let window_pick = SELECT.with(|c| c.borrow().as_ref().map(|s| s.window_mode).unwrap_or(false));
            if window_pick {
                close_select(true);
                return LRESULT(0);
            }
            SELECT.with(|c| {
                if let Some(s) = c.borrow_mut().as_mut() {
                    s.start = Some(local(lp));
                    s.now = local(lp);
                }
            });
            SetCapture(hwnd);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            SELECT.with(|c| {
                if let Some(s) = c.borrow_mut().as_mut() {
                    s.now = local(lp);
                    if s.window_mode {
                        let (x, y) = (s.now.0 + s.area.x, s.now.1 + s.area.y);
                        s.hovered = window_under(x, y, hwnd);
                    }
                }
            });
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let ready = SELECT.with(|c| c.borrow().as_ref().and_then(|s| s.rect()).is_some_and(|r| r.2 > 2 && r.3 > 2));
            close_select(ready);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wp.0 as u16 == VK_ESCAPE.0 {
                close_select(false);
            } else if wp.0 as u16 == VK_SPACE.0 {
                SELECT.with(|c| {
                    if let Some(s) = c.borrow_mut().as_mut() {
                        s.window_mode = !s.window_mode;
                        s.start = None;
                        let (x, y) = (s.now.0 + s.area.x, s.now.1 + s.area.y);
                        s.hovered = if s.window_mode { window_under(x, y, hwnd) } else { None };
                    }
                });
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            close_select(false);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn bordered(px: &[u8], w: u32, h: u32, b: u32) -> (u32, u32, Vec<u8>) {
    let (ow, oh) = (w + 2 * b, h + 2 * b);
    let mut out = vec![255u8; (ow * oh * 4) as usize];
    for y in 0..h {
        let s = (y * w * 4) as usize;
        let d = (((y + b) * ow + b) * 4) as usize;
        out[d..d + (w * 4) as usize].copy_from_slice(&px[s..s + (w * 4) as usize]);
    }
    (ow, oh, out)
}

fn show_thumb(path: PathBuf, px: &[u8], w: u32, h: u32, work: Area) {
    THUMB.with(|c| {
        let mut b = c.borrow_mut();
        let Some(t) = b.as_mut() else { return };
        let scale = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() }.max(96) as f32 / 96.0;
        let max = (THUMB_MAX * scale) as u32;
        let (tw, th) = shot::thumb_size(w, h, max, max);
        let small = shot::downscale(px, w, h, tw, th);
        let (bw, bh, img) = bordered(&small, tw, th, (2.0 * scale) as u32);
        let go = || -> windows_core::Result<()> {
            let s = t.gfx.surface_from_bgra(bw, bh, &img)?;
            let brush = t.comp.CreateSurfaceBrushWithSurface(&s)?;
            brush.SetStretch(CompositionStretch::None)?;
            t.sprite.SetBrush(&brush)?;
            t.sprite.SetSize(Vector2 { X: bw as f32, Y: bh as f32 })?;
            t.surface.root.SetSize(Vector2 { X: bw as f32, Y: bh as f32 })?;
            Ok(())
        };
        if go().is_err() {
            return;
        }
        let m = (THUMB_MARGIN * scale) as i32;
        let x = work.right() - bw as i32 - m;
        let y = work.bottom() - bh as i32 - m;
        unsafe {
            let _ = SetWindowPos(t.hwnd, Some(HWND_TOPMOST), x, y, bw as i32, bh as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            SetTimer(Some(t.hwnd), T_THUMB, THUMB_MS, None);
        }
        t.path = Some(path);
    });
}

unsafe extern "system" fn thumb_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONUP => {
            let path = THUMB.with(|c| c.borrow_mut().as_mut().and_then(|t| t.path.take()));
            let _ = ShowWindow(hwnd, SW_HIDE);
            let _ = KillTimer(Some(hwnd), T_THUMB);
            if let Some(p) = path {
                launch::open(&p.to_string_lossy());
            }
            LRESULT(0)
        }
        WM_TEST_SHOT => {
            if wp.0 == 1 {
                select();
                let sel = SELECT.with(|c| c.borrow().as_ref().map(|s| s.hwnd));
                if let Some(s) = sel {
                    let at = |x: i32, y: i32| LPARAM(((y as isize & 0xFFFF) << 16) | (x as isize & 0xFFFF));
                    let _ = SendMessageW(s, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(at(100, 100)));
                    let _ = SendMessageW(s, WM_MOUSEMOVE, Some(WPARAM(1)), Some(at(400, 300)));
                    let _ = SendMessageW(s, WM_LBUTTONUP, Some(WPARAM(0)), Some(at(400, 300)));
                }
            } else {
                full();
            }
            LRESULT(0)
        }
        WM_TIMER if wp.0 == T_THUMB => {
            let _ = KillTimer(Some(hwnd), T_THUMB);
            let _ = ShowWindow(hwnd, SW_HIDE);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
