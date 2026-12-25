use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

const FALLBACK: Duration = Duration::from_millis(15);

#[derive(Default)]
struct Shared {
    over: AtomicBool,
    due: AtomicBool,
}

pub struct Beat(Arc<Shared>);

impl Beat {
    pub fn start(hwnd: isize, msg: u32) -> Beat {
        let shared = Arc::new(Shared::default());
        let ours = shared.clone();
        std::thread::spawn(move || {
            while !ours.over.load(Relaxed) {
                if !ours.due.swap(true, Relaxed) {
                    unsafe {
                        let _ = PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0));
                    }
                }
                if unsafe { DwmFlush() }.is_err() {
                    std::thread::sleep(FALLBACK);
                }
            }
        });
        Beat(shared)
    }

    pub fn heard(&self) {
        self.0.due.store(false, Relaxed);
    }
}

impl Drop for Beat {
    fn drop(&mut self) {
        self.0.over.store(true, Relaxed);
    }
}
