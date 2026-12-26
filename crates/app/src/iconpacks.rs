use crate::{paths, prefs};
use nacre_core::i18n::Lang;
use nacre_platform::{iconpack, launch};

const HELP_ID: &str = "https://github.com/abdeealfarizi/abra/blob/main/docs/PANDUAN.md#paket-ikon";
const HELP_EN: &str = "https://github.com/abdeealfarizi/abra/blob/main/docs/GUIDE.md#icon-packs";

pub fn open_folder() {
    let dir = paths::config_dir().join("iconpack");
    let _ = std::fs::create_dir_all(&dir);
    launch::open(&dir.to_string_lossy());
}

pub fn open_help() {
    launch::open(if prefs::get().lang == Lang::Id { HELP_ID } else { HELP_EN });
}

pub fn look_again() {
    if !prefs::get().icon_pack {
        return;
    }
    let _ = std::thread::Builder::new().name("abra-iconpack".into()).spawn(|| {
        if iconpack::rescan() {
            prefs::broadcast();
        }
    });
}
