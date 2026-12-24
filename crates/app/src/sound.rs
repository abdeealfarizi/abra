use crate::prefs;
use nacre_core::chime::Chime;
use nacre_platform::sound;

fn allowed() -> bool {
    std::env::var_os("NACRE_NO_SOUND").is_none()
}

pub fn ui(kind: Chime) {
    if prefs::get().ui_sounds && allowed() {
        sound::play(kind);
    }
}

pub fn volume() {
    if prefs::get().volume_sound && allowed() {
        sound::play(Chime::Pop);
    }
}

pub fn hello() {
    if prefs::get().start_sound && allowed() {
        sound::play(Chime::Hello);
    }
}
