use crate::prefs;
use nacre_platform::wins::{enumerate, focus, guest, tracker};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct App {
    pub path: String,
    pub name: String,
    windows: Vec<(i64, isize)>,
}

impl App {
    pub fn alive(&self) -> bool {
        self.windows.is_empty() || self.windows.iter().any(|w| shown(w.1))
    }

    pub fn quits(&self) -> bool {
        !self.windows.is_empty()
    }

    pub fn quit(&self) {
        for (_, h) in &self.windows {
            focus::request_close(*h);
        }
    }

    pub fn hide(&self) {
        for (_, h) in self.windows.iter().filter(|w| !focus::is_minimized(w.1)) {
            unsafe {
                let _ = ShowWindowAsync(HWND(*h as *mut _), SW_MINIMIZE);
            }
        }
    }

    pub fn bring(&self) {
        let Some((_, front)) = self.windows.first() else {
            focus_desktop();
            return;
        };
        if prefs::get().stage {
            crate::stage::bring_app(&self.path);
            return;
        }
        for (_, h) in self.windows.iter().skip(1).rev().filter(|w| !focus::is_minimized(w.1)) {
            unsafe {
                let _ = SetWindowPos(HWND(*h as *mut _), Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            }
        }
        focus::force_foreground(*front);
    }
}

fn shown(h: isize) -> bool {
    focus::is_alive(h) && unsafe { IsWindowVisible(HWND(h as *mut _)).as_bool() }
}

fn focus_desktop() {
    unsafe {
        let _ = SetForegroundWindow(GetShellWindow());
    }
}

fn desktop_in_front() -> bool {
    let mut class = [0u16; 32];
    let n = unsafe { GetClassNameW(GetForegroundWindow(), &mut class) };
    let name = String::from_utf16_lossy(class.get(..n.max(0) as usize).unwrap_or_default());
    name == "Progman" || name == "WorkerW"
}

fn rehearsal() -> Option<Vec<App>> {
    let list = std::env::var("NACRE_TEST_SWITCHER").ok()?;
    Some(list.split('|').map(|p| App { path: p.to_string(), name: nacre_platform::wins::names::friendly(p), windows: Vec::new() }).collect())
}

pub fn running() -> Vec<App> {
    if let Some(fake) = rehearsal() {
        return fake;
    }
    let mut apps: Vec<App> = Vec::new();
    for w in enumerate::list(std::process::id()) {
        if w.path.is_empty() {
            continue;
        }
        let seat = (tracker::recent(w.hwnd), w.hwnd);
        match apps.iter_mut().find(|a| a.path.eq_ignore_ascii_case(&w.path)) {
            Some(a) => a.windows.push(seat),
            None => {
                let name = if w.name.is_empty() { nacre_core::dock::items::name_from_path(&w.path) } else { w.name };
                apps.push(App { path: w.path, name, windows: vec![seat] });
            }
        }
    }
    for a in &mut apps {
        a.windows.sort_by_key(|w| std::cmp::Reverse(w.0));
    }
    apps.sort_by_key(|a| std::cmp::Reverse(a.windows.first().map_or(0, |w| w.0)));
    if prefs::get().finder {
        let home = guest::path();
        let seat = apps.iter().position(|a| a.path.eq_ignore_ascii_case(&home));
        if desktop_in_front() {
            let finder = seat.map(|i| apps.remove(i)).unwrap_or_else(|| resting_finder(&home));
            apps.insert(0, finder);
        } else if seat.is_none() {
            apps.push(resting_finder(&home));
        }
    }
    apps
}

fn resting_finder(path: &str) -> App {
    App { path: path.to_string(), name: guest::NAME.to_string(), windows: Vec::new() }
}
