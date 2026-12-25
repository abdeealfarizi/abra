use super::{serve, GUARD};
use nacre_core::finder::door::{asked, Ask};
use nacre_platform::wins::tracker;
use nacre_platform::{desktopview, explorer, launch, log};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use windows::Win32::System::SystemInformation::GetTickCount64;

const PATIENCE: Duration = Duration::from_millis(900);
const PASS_MS: u64 = 5000;

static KNOWN: Mutex<Vec<isize>> = Mutex::new(Vec::new());
static PASS_UNTIL: AtomicU64 = AtomicU64::new(0);

fn known() -> MutexGuard<'static, Vec<isize>> {
    KNOWN.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn init() {
    *known() = explorer::windows();
    tracker::install_fx(stirred);
}

pub fn original(folder: &str) {
    PASS_UNTIL.store(unsafe { GetTickCount64() } + PASS_MS, Relaxed);
    launch::explorer(folder);
}

fn first_seen(hwnd: isize) -> bool {
    let mut all = known();
    let fresh = !all.contains(&hwnd);
    if fresh {
        all.push(hwnd);
    }
    fresh
}

fn stirred(event: u32, hwnd: isize) {
    if event == tracker::EV_DESTROY {
        known().retain(|h| *h != hwnd);
        return;
    }
    if event != tracker::EV_SHOW || !explorer::is_window(hwnd) || !first_seen(hwnd) || !GUARD.load(Relaxed) {
        return;
    }
    if PASS_UNTIL.swap(0, Relaxed) > unsafe { GetTickCount64() } {
        return;
    }
    explorer::hide(hwnd);
    desktopview::with_com(move || judge(hwnd));
}

fn judge(hwnd: isize) {
    let seen = explorer::look(hwnd, PATIENCE);
    let ask = seen.as_ref().and_then(|s| asked(&s.place, &super::is_folder));
    let Some(ask) = ask else {
        explorer::show(hwnd);
        log::line("finder", "jendela Explorer dibiarkan");
        return;
    };
    explorer::close(hwnd);
    match (ask, seen.and_then(|s| s.pick)) {
        (Ask::Place(_), Some(pick)) => super::reveal(&pick),
        (ask, _) => serve(ask),
    }
    log::line("finder", "jendela Explorer dialihkan");
}
