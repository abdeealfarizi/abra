use crate::prefs;
use nacre_core::gamemode::{self, Change};
use nacre_core::notch::pills::Kind;
use nacre_platform::wins::overlap;
use nacre_platform::{log, monitors, process, sys};
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

const POLL_MS: u64 = 2000;
const NOTICE_MS: i64 = 4000;

static ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

fn fullscreen_game() -> Option<String> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        let (x, y, w, h) = nacre_platform::wins::snapshot::frame_rect(fg.0 as isize)?;
        let mon = monitors::at(x + w / 2, y + h / 2);
        if !overlap::evaluate(fg.0 as isize, std::process::id(), (0, 0, 0, 0), mon.area).fullscreen {
            return None;
        }
        let exe = process::image_name(pid)?;
        gamemode::is_game(&exe).then_some(exe)
    }
}

pub fn init() {
    let _ = std::thread::Builder::new().name("abra-gamemode".into()).spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
        let game = if prefs::get().game_mode { fullscreen_game() } else { None };
        match gamemode::step(active(), game.is_some()) {
            Change::Started => {
                ACTIVE.store(true, Ordering::Relaxed);
                let exe = game.unwrap_or_default();
                log::line("gamemode", &format!("aktif untuk {exe}"));
                crate::notch::push_pill(Kind::Info, "gamemode", prefs::tr("Mode Game aktif"), &gamemode::display_name(&exe), Some(NOTICE_MS));
                sys::trim_later(1500);
            }
            Change::Ended => {
                ACTIVE.store(false, Ordering::Relaxed);
                log::line("gamemode", "mati");
                crate::notch::dismiss_pill("gamemode");
            }
            Change::Same => {}
        }
    });
}
