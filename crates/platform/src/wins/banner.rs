use crate::{monitors, process};
use nacre_core::notices::{banner_spot, rests_like_banner};
use std::sync::atomic::{AtomicI32, AtomicIsize, AtomicU32, AtomicU64, Ordering::Relaxed};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowRect, GetWindowThreadProcessId, IsWindow, SetWindowPos, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_UNCLOAKED, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOSIZE,
    SWP_NOZORDER, WINEVENT_OUTOFCONTEXT,
};

const HOST: &str = "ShellExperienceHost.exe";
const MOVES_PER_SECOND: u32 = 12;

static BANNER: AtomicIsize = AtomicIsize::new(0);
static BAR: AtomicI32 = AtomicI32::new(0);
static MOVES: AtomicU32 = AtomicU32::new(0);
static SINCE: AtomicU64 = AtomicU64::new(0);

pub struct Keeper(Vec<HWINEVENTHOOK>);

impl Drop for Keeper {
    fn drop(&mut self) {
        for h in self.0.drain(..) {
            unsafe {
                let _ = UnhookWinEvent(h);
            }
        }
        BANNER.store(0, Relaxed);
    }
}

impl Keeper {
    pub fn alive(&self) -> bool {
        unsafe { IsWindow(Some(HWND(BANNER.load(Relaxed) as *mut _))).as_bool() }
    }
}

fn rect(h: HWND) -> Option<(i32, i32, i32, i32)> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r) }.ok()?;
    Some((r.left, r.top, r.right - r.left, r.bottom - r.top))
}

fn cloaked(h: HWND) -> bool {
    let mut v = 0u32;
    unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut v as *mut u32 as *mut _, 4) }.is_ok() && v != 0
}

fn owner(h: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}

fn find() -> Option<(HWND, u32)> {
    let mut at: Option<HWND> = None;
    loop {
        let h = unsafe { FindWindowExW(None, at, w!("Windows.UI.Core.CoreWindow"), PCWSTR::null()) }.ok().filter(|h| !h.0.is_null())?;
        at = Some(h);
        let fits = rect(h).is_some_and(|r| rests_like_banner(cloaked(h), r.2, r.3));
        let pid = owner(h);
        if fits && process::image_name(pid).is_some_and(|n| n.to_ascii_lowercase().ends_with(&HOST.to_ascii_lowercase())) {
            return Some((h, pid));
        }
    }
}

fn may_move() -> bool {
    let now = unsafe { GetTickCount64() };
    if now.saturating_sub(SINCE.load(Relaxed)) > 1000 {
        SINCE.store(now, Relaxed);
        MOVES.store(0, Relaxed);
    }
    MOVES.fetch_add(1, Relaxed) < MOVES_PER_SECOND
}

fn settle(h: HWND) {
    let Some(r) = rect(h) else { return };
    let area = monitors::at(r.0 + r.2 / 2, r.1 + r.3 / 2).area;
    if let Some((x, y)) = banner_spot(r, area, BAR.load(Relaxed)).filter(|_| may_move()) {
        unsafe {
            let _ = SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}

unsafe extern "system" fn moved(_: HWINEVENTHOOK, _: u32, hwnd: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object == 0 && hwnd.0 as isize == BANNER.load(Relaxed) {
        settle(hwnd);
    }
}

pub fn under(bar: i32) {
    BAR.store(bar, Relaxed);
}

pub fn keep() -> Option<Keeper> {
    let (h, pid) = find()?;
    let mut keeper = Keeper(Vec::new());
    for ev in [EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_UNCLOAKED] {
        let hook = unsafe { SetWinEventHook(ev, ev, None, Some(moved), pid, 0, WINEVENT_OUTOFCONTEXT) };
        if !hook.is_invalid() {
            keeper.0.push(hook);
        }
    }
    BANNER.store(h.0 as isize, Relaxed);
    Some(keeper)
}
