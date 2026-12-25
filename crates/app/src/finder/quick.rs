use nacre_platform::wins::focus;
use std::sync::{Mutex, MutexGuard};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Note {
    hwnd: isize,
    ready: bool,
    path: Option<String>,
}

static NOTES: Mutex<Vec<Note>> = Mutex::new(Vec::new());

fn notes() -> MutexGuard<'static, Vec<Note>> {
    NOTES.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn note(hwnd: isize, ready: bool, path: Option<String>) {
    let fresh = Note { hwnd, ready, path };
    let mut all = notes();
    match all.iter_mut().find(|n| n.hwnd == hwnd) {
        Some(n) => *n = fresh,
        None => all.push(fresh),
    }
}

pub fn forget(hwnd: isize) {
    notes().retain(|n| n.hwnd != hwnd);
}

fn front() -> Option<Note> {
    let h = focus::foreground();
    notes().iter().find(|n| n.hwnd == h).cloned()
}

pub fn listening() -> Option<bool> {
    front().map(|n| n.ready && n.path.is_some())
}

pub fn path() -> Option<String> {
    front().and_then(|n| n.path)
}
