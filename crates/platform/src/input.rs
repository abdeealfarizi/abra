use crate::hookthread::{HookThread, Kind};
use std::sync::atomic::{AtomicI32, AtomicIsize, AtomicU32, Ordering};
use std::sync::Mutex;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, PostMessageW, MSLLHOOKSTRUCT, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_RBUTTONDOWN, WM_XBUTTONDOWN,
};

static HOOK: Mutex<Option<HookThread>> = Mutex::new(None);
static TARGET: AtomicIsize = AtomicIsize::new(0);
static MSG: AtomicU32 = AtomicU32::new(0);
const LEVELS: usize = 5;
static RECTS: [[AtomicI32; 4]; LEVELS] = [const { [const { AtomicI32::new(0) }; 4] }; LEVELS];

fn covers(r: &[AtomicI32; 4], x: i32, y: i32) -> bool {
    let v = |i: usize| r[i].load(Ordering::Relaxed);
    x >= v(0) && x < v(2) && y >= v(1) && y < v(3)
}

pub fn cover(level: usize, rect: (i32, i32, i32, i32)) {
    if let Some(r) = RECTS.get(level) {
        for (slot, v) in r.iter().zip([rect.0, rect.1, rect.2, rect.3]) {
            slot.store(v, Ordering::Relaxed);
        }
    }
}

pub fn uncover_from(level: usize) {
    for i in level..LEVELS {
        cover(i, (0, 0, 0, 0));
    }
}

unsafe extern "system" fn proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let m = wp.0 as u32;
        if matches!(m, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN) {
            let pt = (*(lp.0 as *const MSLLHOOKSTRUCT)).pt;
            if !RECTS.iter().any(|r| covers(r, pt.x, pt.y)) {
                let packed = ((pt.y as i16 as u16 as u32) << 16) | (pt.x as i16 as u16 as u32);
                let _ = PostMessageW(Some(HWND(TARGET.load(Ordering::Relaxed) as *mut _)), MSG.load(Ordering::Relaxed), WPARAM(0), LPARAM(packed as isize));
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

pub fn begin_dismiss(rect: (i32, i32, i32, i32), target: isize, msg: u32) {
    end_dismiss();
    uncover_from(1);
    cover(0, rect);
    TARGET.store(target, Ordering::Relaxed);
    MSG.store(msg, Ordering::Relaxed);
    let h = HookThread::start(Kind::Mouse, Some(proc));
    *HOOK.lock().unwrap_or_else(|e| e.into_inner()) = h;
}

pub fn end_dismiss() {
    let h = HOOK.lock().unwrap_or_else(|e| e.into_inner()).take();
    drop(h);
}
