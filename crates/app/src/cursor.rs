use crate::{paths, prefs};
use nacre_platform::shell::guard_spawn;
use nacre_platform::{cursors, log};
use std::path::PathBuf;
use std::sync::Mutex;

static BUSY: Mutex<bool> = Mutex::new(false);

fn flag() -> PathBuf {
    paths::config_dir().join("cursors_replaced.flag")
}

fn wanted() -> bool {
    prefs::get().mac_pointer && std::env::var_os("NACRE_NO_POINTER").is_none()
}

pub fn init() {
    let seen = paths::config_dir().join("cursor_checked.txt");
    if !seen.exists() {
        let _ = std::fs::create_dir_all(paths::config_dir());
        let _ = std::fs::write(&seen, b"1");
        if prefs::get().mac_pointer && cursors::chosen_by_user() {
            log::line("cursor", "pengguna memakai kursor sendiri, kursor ABRA dimatikan");
            prefs::update(|s| s.mac_pointer = false);
        }
    }
    sync();
}

pub fn sync() {
    set(false);
}

pub fn refresh() {
    set(true);
}

fn set(again: bool) {
    let _ = std::thread::Builder::new().name("abra-kursor".into()).spawn(move || {
        let mut on = BUSY.lock().unwrap_or_else(|e| e.into_inner());
        let want = wanted();
        if want == *on && !(again && want) {
            return;
        }
        if !want {
            cursors::restore(&flag());
            *on = false;
            log::line("cursor", "kursor Windows dikembalikan");
            return;
        }
        if let Err(e) = guard_spawn::spawn_once(&paths::guard_exe(), std::process::id(), &paths::marker()) {
            log::line("cursor", &format!("penjaga tidak jalan, kursor dibiarkan: {e}"));
            return;
        }
        match cursors::apply(&paths::config_dir().join("kursor"), &flag()) {
            Ok(n) => {
                *on = true;
                log::line("cursor", &format!("{n} kursor dipasang"));
            }
            Err(e) => log::line("cursor", &format!("gagal: {e}")),
        }
    });
}

pub fn release() {
    let on = *BUSY.lock().unwrap_or_else(|e| e.into_inner());
    if on || cursors::flagged(&flag()) {
        cursors::restore(&flag());
        log::line("exit", "kursor ok");
    }
}
