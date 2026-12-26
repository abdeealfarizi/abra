use crate::{monitors, process};
use nacre_core::notices::{banner_away, banner_spot, rests_like_banner};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::OnceLock;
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
static CLAIMED: AtomicBool = AtomicBool::new(false);
static GIVEN: AtomicBool = AtomicBool::new(false);
static ANSWERED: AtomicBool = AtomicBool::new(false);
static PERMITTED: AtomicBool = AtomicBool::new(true);
static TELL: OnceLock<fn()> = OnceLock::new();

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

fn visible(h: HWND) -> bool {
    !cloaked(h) && rect(h).is_some_and(|r| r.3 > 0)
}

fn top_of_screens() -> i32 {
    monitors::list().iter().map(|m| m.area.y).min().unwrap_or(0)
}

fn settle(h: HWND) {
    let Some(r) = rect(h) else { return };
    let to = if CLAIMED.load(Relaxed) && PERMITTED.load(Relaxed) && !GIVEN.load(Relaxed) {
        banner_away(r, top_of_screens())
    } else {
        let area = if r.1 < top_of_screens() { monitors::primary().area } else { monitors::at(r.0 + r.2 / 2, r.1 + r.3 / 2).area };
        banner_spot(r, area, BAR.load(Relaxed))
    };
    if let Some((x, y)) = to.filter(|_| may_move()) {
        unsafe {
            let _ = SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}

unsafe extern "system" fn moved(_: HWINEVENTHOOK, _: u32, hwnd: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object != 0 || hwnd.0 as isize != BANNER.load(Relaxed) {
        return;
    }
    if rect(hwnd).is_some_and(|r| r.3 == 0) {
        GIVEN.store(false, Relaxed);
        ANSWERED.store(false, Relaxed);
    }
    settle(hwnd);
    if let Some(tell) = TELL.get().filter(|_| visible(hwnd)) {
        tell();
    }
}

pub fn showing() -> Option<HWND> {
    let h = HWND(BANNER.load(Relaxed) as *mut _);
    (!h.0.is_null() && visible(h)).then_some(h)
}

pub fn claim(on: bool) {
    CLAIMED.store(on, Relaxed);
    if !on {
        give_back();
    }
}

pub fn give_back() {
    if let Some(h) = showing() {
        GIVEN.store(true, Relaxed);
        settle(h);
    }
}

pub fn permit(on: bool) {
    PERMITTED.store(on, Relaxed);
    if !on {
        give_back();
    }
}

pub fn answer() {
    ANSWERED.store(true, Relaxed);
}

pub fn answered() -> bool {
    ANSWERED.load(Relaxed)
}

pub fn under(bar: i32) {
    BAR.store(bar, Relaxed);
}

pub fn keep(tell: fn()) -> Option<Keeper> {
    let _ = TELL.set(tell);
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
