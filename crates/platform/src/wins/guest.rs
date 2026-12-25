use std::sync::{Mutex, MutexGuard};

pub const NAME: &str = "Finder";

static GUESTS: Mutex<Vec<(isize, f32)>> = Mutex::new(Vec::new());

fn all() -> MutexGuard<'static, Vec<(isize, f32)>> {
    GUESTS.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn welcome(hwnd: isize, corner: f32) {
    leave(hwnd);
    all().push((hwnd, corner));
}

pub fn leave(hwnd: isize) {
    all().retain(|g| g.0 != hwnd);
}

pub fn is(hwnd: isize) -> bool {
    all().iter().any(|g| g.0 == hwnd)
}

pub fn corner(hwnd: isize) -> Option<f32> {
    all().iter().find(|g| g.0 == hwnd).map(|g| g.1)
}

pub fn outsider(hwnd: isize, pid: u32) -> bool {
    pid != std::process::id() || is(hwnd)
}

pub fn path() -> String {
    let root = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    format!("{root}\\explorer.exe")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guest_counts_as_an_outside_window_until_it_leaves() {
        let me = std::process::id();
        assert!(!outsider(-77, me) && outsider(-77, me + 1));
        welcome(-77, 26.0);
        welcome(-77, 39.0);
        assert!(outsider(-77, me));
        assert_eq!(corner(-77), Some(39.0));
        leave(-77);
        assert!(!is(-77) && corner(-77).is_none());
    }
}
