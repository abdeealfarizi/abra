use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForMultipleObjects, EVENT_MODIFY_STATE, INFINITE,
};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_COMMAND};

pub const WM_WAKE: u32 = 0x8000 + 2;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Toggle,
    Quit,
}

pub enum Role {
    Primary(HANDLE, HANDLE, HANDLE),
    Secondary,
}

fn suffix() -> String {
    match std::env::var("NACRE_CONFIG_DIR") {
        Ok(d) if !d.is_empty() => {
            let mut h = 0xcbf29ce484222325u64;
            for b in d.to_lowercase().bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
            format!("_{h:016x}")
        }
        _ => String::new(),
    }
}

pub fn signal_quit() -> bool {
    unsafe {
        let sfx = suffix();
        let quit_name = windows::core::HSTRING::from(format!("Local\\NacreQuit{sfx}"));
        if let Ok(ev) = OpenEventW(EVENT_MODIFY_STATE, false, &quit_name) {
            let _ = SetEvent(ev);
            let _ = CloseHandle(ev);
            return true;
        }
        if let Ok(h) = FindWindowW(w!("NacreMain"), None) {
            if !h.0.is_null() {
                let _ = PostMessageW(Some(h), WM_COMMAND, WPARAM(crate::mainwin::ID_QUIT), LPARAM(0));
                return true;
            }
        }
        false
    }
}

pub fn acquire(mode: Mode) -> Role {
    if mode == Mode::Quit {
        let _ = signal_quit();
        return Role::Secondary;
    }
    unsafe {
        let sfx = suffix();
        let mutex_name = windows::core::HSTRING::from(format!("Local\\NacreSingleInstance{sfx}"));
        let wake_name = windows::core::HSTRING::from(format!("Local\\NacreWake{sfx}"));
        let quit_name = windows::core::HSTRING::from(format!("Local\\NacreQuit{sfx}"));
        let mutex = CreateMutexW(None, true, &mutex_name);
        let already = GetLastError() == ERROR_ALREADY_EXISTS;
        if already || mutex.is_err() {
            if mode == Mode::Toggle {
                let _ = signal_quit();
            } else if let Ok(ev) = OpenEventW(EVENT_MODIFY_STATE, false, &wake_name) {
                let _ = SetEvent(ev);
                let _ = CloseHandle(ev);
            }
            if let Ok(m) = mutex {
                let _ = CloseHandle(m);
            }
            return Role::Secondary;
        }
        let wake_ev = CreateEventW(None, false, false, &wake_name).unwrap_or_default();
        let quit_ev = CreateEventW(None, false, false, &quit_name).unwrap_or_default();
        Role::Primary(mutex.unwrap_or_default(), wake_ev, quit_ev)
    }
}

pub fn listen(wake_event: HANDLE, quit_event: HANDLE, main_hwnd: HWND) {
    if wake_event.is_invalid() && quit_event.is_invalid() {
        return;
    }
    let (w, q, hw) = (wake_event.0 as isize, quit_event.0 as isize, main_hwnd.0 as isize);
    let _ = std::thread::Builder::new()
        .name("abra-single".into())
        .stack_size(128 * 1024)
        .spawn(move || loop {
            let handles = [HANDLE(w as *mut _), HANDLE(q as *mut _)];
            let r = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
            if r == WAIT_OBJECT_0 {
                unsafe {
                    let _ = PostMessageW(Some(HWND(hw as *mut _)), WM_WAKE, WPARAM(0), LPARAM(0));
                }
            } else if r.0 == WAIT_OBJECT_0.0 + 1 {
                unsafe {
                    let _ = PostMessageW(Some(HWND(hw as *mut _)), WM_COMMAND, WPARAM(crate::mainwin::ID_QUIT), LPARAM(0));
                }
                return;
            } else {
                return;
            }
        });
}
