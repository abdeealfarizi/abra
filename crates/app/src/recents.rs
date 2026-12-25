use crate::dock::menu::Item;
use crate::prefs::tr;
use nacre_platform::{launch, recent};
use std::sync::Mutex;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

pub const FIRST: usize = 130;
pub const CLEAR: usize = 150;
const SHOWN: usize = 10;

static FILES: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

fn files() -> std::sync::MutexGuard<'static, Vec<(String, String)>> {
    FILES.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn refresh() {
    let _ = std::thread::Builder::new().name("abra-recents".into()).spawn(|| {
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let list = recent::list(SHOWN);
        *files() = list;
        if com {
            unsafe { CoUninitialize() };
        }
    });
}

pub fn menu() -> Item {
    let mut sub: Vec<Item> = files().iter().enumerate().map(|(i, (name, _))| Item::action(FIRST + i, name, true)).collect();
    let any = !sub.is_empty();
    if any {
        sub.insert(0, Item::heading(tr("Dokumen")));
        sub.push(Item::separator());
        sub.push(Item::action(CLEAR, tr("Bersihkan Menu"), true));
    }
    Item::action(107, tr("Item Terbaru"), any).with_sub(sub)
}

pub fn pick(cmd: usize) -> bool {
    if cmd == CLEAR {
        recent::clear();
        files().clear();
        return true;
    }
    let path = cmd.checked_sub(FIRST).and_then(|i| files().get(i).map(|f| f.1.clone()));
    if let Some(p) = &path {
        launch::open(p);
    }
    path.is_some()
}
