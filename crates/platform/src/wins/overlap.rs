use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetTopWindow, GetWindow, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, IsZoomed, GWL_EXSTYLE, GWL_STYLE, GW_HWNDNEXT, GW_OWNER, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

const EDGE_SLACK: i32 = 2;

pub fn covers(r: (i32, i32, i32, i32), screen: (i32, i32)) -> bool {
    r.0 <= EDGE_SLACK && r.1 <= EDGE_SLACK && r.2 >= screen.0 - EDGE_SLACK && r.3 >= screen.1 - EDGE_SLACK
}

pub fn exceeds(r: (i32, i32, i32, i32), work: (i32, i32, i32, i32)) -> bool {
    r.0 < work.0 - EDGE_SLACK || r.1 < work.1 - EDGE_SLACK || r.2 > work.2 + EDGE_SLACK || r.3 > work.3 + EDGE_SLACK
}

pub fn is_fullscreen(frame: (i32, i32, i32, i32), screen: (i32, i32), work: (i32, i32, i32, i32), zoomed: bool, caption: bool) -> bool {
    covers(frame, screen) && (!zoomed || !caption || exceeds(frame, work))
}

fn work_area(h: HWND) -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let m = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(m, &mut mi).as_bool().then(|| (mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Overlap {
    pub overlapped: bool,
    pub fullscreen: bool,
}

fn class_of(h: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

fn is_shell_class(c: &str) -> bool {
    matches!(
        c,
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow" | "SimpleWindow"
    )
}

fn frame_rect(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut RECT as *mut c_void, std::mem::size_of::<RECT>() as u32)
            .is_ok()
        {
            return Some(r);
        }
        GetWindowRect(h, &mut r).ok()?;
    }
    Some(r)
}

/// Keputusan murni untuk satu jendela; semua koordinat relatif terhadap area monitor.
pub fn decide(frame: (i32, i32, i32, i32), screen: (i32, i32), work: (i32, i32, i32, i32), zoomed: bool, caption: bool, exclusive: bool, dock: (i32, i32, i32, i32)) -> Overlap {
    let (l, t, r, b) = frame;
    let (cx, cy) = ((l + r) / 2, (t + b) / 2);
    if cx < 0 || cy < 0 || cx >= screen.0 || cy >= screen.1 {
        return Overlap::default();
    }
    let fullscreen = is_fullscreen(frame, screen, work, zoomed, caption) || exclusive;
    if fullscreen || zoomed {
        return Overlap { overlapped: true, fullscreen };
    }
    let hit = b > dock.1 && t < dock.3 && r > dock.0 && l < dock.2;
    Overlap { overlapped: hit, fullscreen: false }
}

/// Jendela yang sedang dipulihkan dari Deck (lihat `tracker::expect_foreground`) dinilai
/// seperti jendela fokus, memakai kotak akhirnya, bila kotak itu berada di `area`.
fn incoming_on(dock: (i32, i32, i32, i32), area: nacre_core::display::Area) -> Option<Overlap> {
    let i = super::tracker::incoming()?;
    let (x, y, w, hh) = i.rect;
    if !area.contains(x + w / 2, y + hh / 2) {
        return None;
    }
    let screen = area.size();
    let h = HWND(i.hwnd as *mut _);
    let caption = unsafe { GetWindowLongW(h, GWL_STYLE) } as u32 & WS_CAPTION.0 == WS_CAPTION.0;
    let work = work_area(h).map(|w| (w.0 - area.x, w.1 - area.y, w.2 - area.x, w.3 - area.y)).unwrap_or((0, 0, screen.0, screen.1));
    let frame = (x - area.x, y - area.y, x + w - area.x, y + hh - area.y);
    let dock = (dock.0 - area.x, dock.1 - area.y, dock.2 - area.x, dock.3 - area.y);
    Some(decide(frame, screen, work, i.zoomed, caption, exclusive_fullscreen(), dock))
}

pub fn evaluate(fg: isize, own_pid: u32, dock: (i32, i32, i32, i32), area: nacre_core::display::Area) -> Overlap {
    if let Some(o) = incoming_on(dock, area) {
        return o;
    }
    judge(fg, own_pid, dock, area, true)
}

/// Seperti `evaluate`, tetapi per monitor: bila jendela fokus tidak berada di `area`,
/// yang dinilai adalah jendela teratas (z-order) di monitor itu, bukan jendela fokus.
pub fn evaluate_on(fg: isize, own_pid: u32, dock: (i32, i32, i32, i32), area: nacre_core::display::Area) -> Overlap {
    if let Some(o) = incoming_on(dock, area) {
        return o;
    }
    if fg != 0 && fg_on(fg, own_pid, area) {
        return judge(fg, own_pid, dock, area, true);
    }
    match topmost_on(own_pid, area) {
        Some(h) => judge(h, own_pid, dock, area, false),
        None => Overlap::default(),
    }
}

fn fg_on(fg: isize, own_pid: u32, area: nacre_core::display::Area) -> bool {
    let h = HWND(fg as *mut _);
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == own_pid || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 || is_shell_class(&class_of(h)) {
            return false;
        }
    }
    frame_rect(h).is_some_and(|r| area.contains((r.left + r.right) / 2, (r.top + r.bottom) / 2))
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Cand {
    pub frame: (i32, i32, i32, i32),
    pub topmost: bool,
    pub owned: bool,
    pub skip: bool,
}

/// Indeks kandidat pertama (urutan z-order, teratas dulu) yang berada di layar `screen`;
/// `frame` relatif terhadap area monitor. Jendela TOPMOST atau milik jendela lain yang tidak
/// menutupi layar (PiP, panggilan, dialog) dilewati.
pub fn pick(cands: &[Cand], screen: (i32, i32)) -> Option<usize> {
    cands.iter().position(|c| {
        let (l, t, r, b) = c.frame;
        let (cx, cy) = ((l + r) / 2, (t + b) / 2);
        !c.skip && r > l && b > t && cx >= 0 && cy >= 0 && cx < screen.0 && cy < screen.1 && (!(c.topmost || c.owned) || covers(c.frame, screen))
    })
}

fn topmost_on(own_pid: u32, area: nacre_core::display::Area) -> Option<isize> {
    let mut hs = Vec::new();
    let mut cands = Vec::new();
    unsafe {
        let mut h = GetTopWindow(None).ok();
        let mut n = 0;
        while let Some(w) = h {
            n += 1;
            if n > 4096 {
                break;
            }
            let ex = GetWindowLongW(w, GWL_EXSTYLE) as u32;
            let mut skip = !IsWindowVisible(w).as_bool()
                || IsIconic(w).as_bool()
                || ex & (WS_EX_TOOLWINDOW.0 | WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0) != 0;
            let owned = ex & WS_EX_APPWINDOW.0 == 0 && GetWindow(w, GW_OWNER).is_ok_and(|o| !o.0.is_null());
            let mut frame = (0, 0, 0, 0);
            if !skip {
                let mut pid = 0u32;
                GetWindowThreadProcessId(w, Some(&mut pid));
                skip = pid == own_pid;
            }
            if !skip {
                match frame_rect(w) {
                    Some(r) => frame = (r.left - area.x, r.top - area.y, r.right - area.x, r.bottom - area.y),
                    None => skip = true,
                }
            }
            if !skip {
                let mut cloaked = 0u32;
                skip = (DwmGetWindowAttribute(w, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut c_void, 4).is_ok() && cloaked != 0)
                    || is_shell_class(&class_of(w));
            }
            hs.push(w.0 as isize);
            cands.push(Cand { frame, topmost: ex & WS_EX_TOPMOST.0 != 0, owned, skip });
            h = GetWindow(w, GW_HWNDNEXT).ok().filter(|n| !n.0.is_null());
        }
    }
    pick(&cands, area.size()).map(|i| hs[i])
}

fn judge(fg: isize, own_pid: u32, dock: (i32, i32, i32, i32), area: nacre_core::display::Area, d3d: bool) -> Overlap {
    let screen = area.size();
    let none = Overlap::default();
    let h = HWND(fg as *mut _);
    unsafe {
        if fg == 0 || !IsWindow(Some(h)).as_bool() || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return none;
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut c_void, 4).is_ok() && cloaked != 0 {
            return none;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == own_pid || is_shell_class(&class_of(h)) {
            return none;
        }
        if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 {
            return none;
        }
        let Some(mut r) = frame_rect(h) else { return none };
        r.left -= area.x;
        r.right -= area.x;
        r.top -= area.y;
        r.bottom -= area.y;
        let dock = (dock.0 - area.x, dock.1 - area.y, dock.2 - area.x, dock.3 - area.y);
        let frame = (r.left, r.top, r.right, r.bottom);
        let zoomed = IsZoomed(h).as_bool();
        let caption = GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
        let work = work_area(h).map(|w| (w.0 - area.x, w.1 - area.y, w.2 - area.x, w.3 - area.y)).unwrap_or((0, 0, screen.0, screen.1));
        decide(frame, screen, work, zoomed, caption, d3d && exclusive_fullscreen(), dock)
    }
}

fn exclusive_fullscreen() -> bool {
    use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN};
    unsafe { SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (i32, i32) = (1920, 1080);
    const FULL_WORK: (i32, i32, i32, i32) = (0, 0, 1920, 1080);
    const RESERVED_WORK: (i32, i32, i32, i32) = (0, 30, 1920, 1000);

    #[test]
    fn browser_fullscreen_one_pixel_short_counts() {
        assert!(is_fullscreen((0, 0, 1920, 1079), SCREEN, FULL_WORK, false, false));
    }

    #[test]
    fn fullscreen_from_maximized_without_title_bar_counts() {
        assert!(is_fullscreen((0, 0, 1920, 1080), SCREEN, FULL_WORK, true, false));
    }

    #[test]
    fn maximized_window_beyond_reserved_work_area_counts() {
        assert!(is_fullscreen((0, 0, 1920, 1080), SCREEN, RESERVED_WORK, true, true));
    }

    #[test]
    fn plain_maximized_window_is_not_fullscreen() {
        assert!(!is_fullscreen((0, 0, 1920, 1080), SCREEN, FULL_WORK, true, true));
        assert!(!is_fullscreen((0, 30, 1920, 1000), SCREEN, RESERVED_WORK, true, true));
    }

    #[test]
    fn an_incoming_window_hides_bars_it_will_cover() {
        let (screen, work) = ((1600, 900), (0, 0, 1600, 900));
        let visor = (650, 0, 950, 40);
        let maxed = decide((0, 0, 1600, 900), screen, work, true, true, false, visor);
        assert_eq!(maxed, Overlap { overlapped: true, fullscreen: false });
        assert!(decide((600, 20, 1000, 320), screen, work, false, true, false, visor).overlapped);
        assert!(!decide((100, 300, 500, 600), screen, work, false, true, false, visor).overlapped);
        assert_eq!(decide((1700, 0, 3300, 900), screen, work, true, true, false, visor), Overlap::default());
        assert!(decide((0, 0, 1600, 900), screen, work, false, false, false, visor).fullscreen);
    }

    #[test]
    fn small_window_is_not_fullscreen() {
        assert!(!is_fullscreen((100, 100, 900, 700), SCREEN, FULL_WORK, false, true));
    }

    fn cand(frame: (i32, i32, i32, i32)) -> Cand {
        Cand { frame, ..Default::default() }
    }

    #[test]
    fn pick_skips_small_topmost_pip_above_fullscreen() {
        let pip = Cand { topmost: true, ..cand((1500, 800, 1900, 1060)) };
        assert_eq!(pick(&[pip, cand((0, 0, 1920, 1080))], SCREEN), Some(1));
    }

    #[test]
    fn pick_keeps_fullscreen_topmost() {
        let game = Cand { topmost: true, ..cand((0, 0, 1920, 1080)) };
        assert_eq!(pick(&[game, cand((100, 100, 900, 700))], SCREEN), Some(0));
    }

    #[test]
    fn pick_skips_small_owned_dialog_but_keeps_owned_fullscreen() {
        let dialog = Cand { owned: true, ..cand((600, 300, 1300, 800)) };
        let surface = Cand { owned: true, ..cand((0, 0, 1920, 1080)) };
        assert_eq!(pick(&[dialog, surface, cand((100, 100, 900, 700))], SCREEN), Some(1));
    }

    #[test]
    fn pick_takes_normal_window_above_fullscreen() {
        assert_eq!(pick(&[cand((100, 100, 900, 700)), cand((0, 0, 1920, 1080))], SCREEN), Some(0));
    }

    #[test]
    fn pick_ignores_windows_on_other_monitor() {
        let other = cand((1920, 0, 3840, 1080));
        let straddle = cand((1800, 0, 2900, 600));
        assert_eq!(pick(&[other, straddle, cand((0, 0, 1920, 1080))], SCREEN), Some(2));
        assert_eq!(pick(&[cand((-1920, 0, 0, 1080))], SCREEN), None);
    }

    #[test]
    fn pick_skips_flagged_and_empty() {
        let hidden = Cand { skip: true, ..cand((0, 0, 1920, 1080)) };
        assert_eq!(pick(&[hidden, cand((50, 50, 50, 50))], SCREEN), None);
    }
}
