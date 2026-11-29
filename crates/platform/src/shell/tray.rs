use super::taskbar;
use nacre_core::display::Area;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationInvokePattern, IUIAutomationTogglePattern, TreeScope_Descendants,
    UIA_ButtonControlTypeId, UIA_ControlTypePropertyId, UIA_InvokePatternId, UIA_TogglePatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowRect, IsWindowVisible, SetForegroundWindow, SetWindowPos, ShowWindowAsync, HWND_TOPMOST, SWP_NOSIZE,
    SWP_SHOWWINDOW, SW_HIDE, SW_SHOW,
};

static GEN: AtomicU64 = AtomicU64::new(0);
static OPEN_HINT: AtomicBool = AtomicBool::new(false);

fn find_overflow() -> Option<HWND> {
    unsafe {
        FindWindowW(w!("TopLevelWindowForOverflowXamlIsland"), None)
            .ok()
            .filter(|h| !h.0.is_null())
            .or_else(|| FindWindowW(w!("NotifyIconOverflowWindow"), None).ok().filter(|h| !h.0.is_null()))
    }
}

pub fn is_open() -> bool {
    OPEN_HINT.load(Ordering::Relaxed)
        || find_overflow().is_some_and(|h| unsafe { IsWindowVisible(h).as_bool() })
}

pub fn close() {
    GEN.fetch_add(1, Ordering::AcqRel);
    OPEN_HINT.store(false, Ordering::Relaxed);
    if let Some(h) = find_overflow() {
        unsafe {
            let _ = ShowWindowAsync(h, SW_HIDE);
        }
    }
    taskbar::allow_offscreen(false);
}

pub fn switch_input_language() {
    crate::keys::chord(&[crate::keys::WIN, 0x20]);
}

pub fn open_touch_keyboard() {
    let base = std::env::var("CommonProgramFiles").unwrap_or_else(|_| r"C:\Program Files\Common Files".into());
    let path = format!(r"{base}\microsoft shared\ink\TabTip.exe");
    crate::launch::run(&path, "");
}

fn is_chevron_name(name: &str) -> bool {
    let n = name.to_lowercase();
    n.contains("hidden icon")
        || n.contains("biểu tượng ẩn")
        || n.contains("ikon tersembunyi")
        || n.contains("iconos ocultos")
        || n.contains("overflow")
}

fn invoke_chevron_uia(shell_tray: HWND) -> bool {
    unsafe {
        let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let ok = (|| -> windows_core::Result<bool> {
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let root = uia.ElementFromHandle(shell_tray)?;
            let cond = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0 as i32))?;
            let list = root.FindAll(TreeScope_Descendants, &cond)?;
            let len = list.Length()?;

            let mut exact = None;
            let mut fallback: Option<(i32, windows::Win32::UI::Accessibility::IUIAutomationElement)> = None;

            for i in 0..len {
                let Ok(el) = list.GetElement(i) else { continue };
                let name = el.CurrentName().map(|b| b.to_string()).unwrap_or_default();
                let aid = el.CurrentAutomationId().map(|b| b.to_string()).unwrap_or_default();
                let cls = el.CurrentClassName().map(|b| b.to_string()).unwrap_or_default();
                if cls.contains("Chevron")
                    || aid.eq_ignore_ascii_case("ChevronButton")
                    || aid.eq_ignore_ascii_case("NotificationChevron")
                    || is_chevron_name(&name)
                {
                    exact = Some(el);
                    break;
                }
                if aid == "SystemTrayIcon" {
                    let left = el.CurrentBoundingRectangle().map(|r| r.left).unwrap_or(i32::MAX);
                    if fallback.as_ref().is_none_or(|(best, _)| left < *best) {
                        fallback = Some((left, el));
                    }
                }
            }

            let Some(target) = exact.or_else(|| fallback.map(|(_, e)| e)) else {
                return Ok(false);
            };
            if let Ok(inv) = target.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
                if inv.Invoke().is_ok() {
                    return Ok(true);
                }
            }
            if let Ok(tog) = target.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
                if tog.Toggle().is_ok() {
                    return Ok(true);
                }
            }
            Ok(false)
        })()
        .unwrap_or(false);
        if com {
            CoUninitialize();
        }
        ok
    }
}

fn place_overflow(ov: HWND, anchor_x: i32, anchor_y: i32, area: Area, dpi: f32) -> Option<(i32, i32)> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(ov, &mut r).ok()? };
    let (ow, oh) = (r.right - r.left, r.bottom - r.top);
    if ow < 24 || oh < 24 {
        return None;
    }
    let pad = (8.0 * dpi).round() as i32;
    let max_x = (area.right() - ow - pad).max(area.x + pad);
    let max_y = (area.bottom() - oh - pad).max(area.y + pad);
    let x = (anchor_x - ow / 2).clamp(area.x + pad, max_x);
    let y = (anchor_y + (6.0 * dpi).round() as i32).clamp(area.y + pad, max_y);
    unsafe {
        let _ = SetWindowPos(ov, Some(HWND_TOPMOST), x, y, 0, 0, SWP_NOSIZE | SWP_SHOWWINDOW);
        let _ = SetForegroundWindow(ov);
    }
    Some((x, y))
}

pub fn toggle_below(anchor_x: i32, anchor_y: i32, area: Area, dpi: f32, on_change: impl Fn() + Send + 'static) {
    if is_open() {
        close();
        on_change();
        return;
    }
    let gen = GEN.fetch_add(1, Ordering::AcqRel) + 1;
    let _ = std::thread::Builder::new()
        .name("abra-tray".into())
        .stack_size(256 * 1024)
        .spawn(move || {
            let Some(shell_tray) = taskbar::show_primary_offscreen() else {
                crate::log::line("tray", "Shell_TrayWnd tidak ditemukan");
                return;
            };
            let invoked = invoke_chevron_uia(shell_tray);
            let mut ov = None;
            let start = Instant::now();
            while start.elapsed() < Duration::from_millis(160) {
                if GEN.load(Ordering::Acquire) != gen {
                    taskbar::allow_offscreen(false);
                    return;
                }
                if let Some(h) = find_overflow().filter(|h| unsafe { IsWindowVisible(*h).as_bool() }) {
                    ov = Some(h);
                    break;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            if ov.is_none() {
                if !invoked {
                    crate::keys::chord(&[crate::keys::WIN, b'B' as u16]);
                    std::thread::sleep(Duration::from_millis(85));
                    crate::keys::chord(&[0x20]);
                } else if let Some(h) = find_overflow() {
                    unsafe {
                        let _ = ShowWindowAsync(h, SW_SHOW);
                    }
                }
                let start2 = Instant::now();
                while start2.elapsed() < Duration::from_millis(320) {
                    if GEN.load(Ordering::Acquire) != gen {
                        taskbar::allow_offscreen(false);
                        return;
                    }
                    if let Some(h) = find_overflow().filter(|h| unsafe { IsWindowVisible(*h).as_bool() }) {
                        ov = Some(h);
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(15));
                }
            }
            let Some(ov) = ov else {
                crate::log::line("tray", "jendela ikon tersembunyi belum muncul");
                taskbar::allow_offscreen(false);
                return;
            };

            let mut target = None;
            for _ in 0..10 {
                if let Some(pos) = place_overflow(ov, anchor_x, anchor_y, area, dpi) {
                    target = Some(pos);
                    break;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            OPEN_HINT.store(true, Ordering::Relaxed);
            on_change();

            // Re-assert top-bar anchor briefly in case XAML re-lays out once after first show
            if let Some((tx, ty)) = target {
                for wait in [30u64, 50, 80, 110] {
                    std::thread::sleep(Duration::from_millis(wait));
                    if GEN.load(Ordering::Acquire) != gen || !unsafe { IsWindowVisible(ov).as_bool() } {
                        break;
                    }
                    let mut r = RECT::default();
                    if unsafe { GetWindowRect(ov, &mut r).is_ok() } && ((r.left - tx).abs() > 4 || (r.top - ty).abs() > 4) {
                        let _ = place_overflow(ov, anchor_x, anchor_y, area, dpi);
                    }
                }
            }

            // Watch until user closes/clicks away, then immediately re-hide offscreen taskbar
            let watch_start = Instant::now();
            while watch_start.elapsed() < Duration::from_secs(180) {
                if GEN.load(Ordering::Acquire) != gen {
                    break;
                }
                if !unsafe { IsWindowVisible(ov).as_bool() } {
                    break;
                }
                std::thread::sleep(Duration::from_millis(120));
            }
            if GEN.load(Ordering::Acquire) == gen {
                OPEN_HINT.store(false, Ordering::Relaxed);
                taskbar::allow_offscreen(false);
                on_change();
            }
        });
}
