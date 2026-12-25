use nacre_core::display::Area;
use nacre_platform::wallpaper;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

static DARK_INK: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static SEEN: Mutex<String> = Mutex::new(String::new());

pub fn dark_ink() -> bool {
    DARK_INK.load(Ordering::Relaxed)
}

pub fn refresh(screen: Area, height: i32, hwnd: HWND, msg: u32) {
    if BUSY.swap(true, Ordering::Relaxed) {
        return;
    }
    let target = hwnd.0 as isize;
    let started = std::thread::Builder::new().name("abra-bartone".into()).spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let stamp = format!("{screen:?}|{}", wallpaper::stamp(screen));
        let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        if *seen != stamp {
            let strip = wallpaper::crop(screen, Area { h: height, ..screen });
            let bright_test = std::env::var_os("NACRE_TEST_BRIGHT_WALL").is_some();
            let dark = bright_test || strip.is_some_and(|b| nacre_core::menubar::ink_is_dark(&b.bgra));
            *seen = stamp;
            if DARK_INK.swap(dark, Ordering::Relaxed) != dark {
                unsafe {
                    let _ = PostMessageW(Some(HWND(target as *mut _)), msg, WPARAM(0), LPARAM(0));
                }
            }
        }
        drop(seen);
        if com {
            unsafe { CoUninitialize() };
        }
        BUSY.store(false, Ordering::Relaxed);
    });
    if started.is_err() {
        BUSY.store(false, Ordering::Relaxed);
    }
}
