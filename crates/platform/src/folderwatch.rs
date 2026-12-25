use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{
    FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_DIR_NAME,
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, WaitForSingleObject, INFINITE};

const CALM_MS: u32 = 120;

struct Bell(HANDLE);

unsafe impl Send for Bell {}
unsafe impl Sync for Bell {}

impl Drop for Bell {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub struct Watch {
    stop: std::sync::Arc<Bell>,
}

impl Watch {
    pub fn new(path: &str, notify: impl Fn() + Send + 'static) -> Option<Watch> {
        let stop = std::sync::Arc::new(Bell(unsafe { CreateEventW(None, true, false, None) }.ok()?));
        let (path, bell) = (HSTRING::from(path), stop.clone());
        std::thread::Builder::new().name("abra-folder".into()).spawn(move || listen(&path, &bell, &notify)).ok()?;
        Some(Watch { stop })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = SetEvent(self.stop.0);
        }
    }
}

fn listen(path: &HSTRING, stop: &Bell, notify: &dyn Fn()) {
    let what = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_ATTRIBUTES;
    unsafe {
        let Ok(change) = FindFirstChangeNotificationW(path, false, what) else { return };
        while WaitForMultipleObjects(&[stop.0, change], false, INFINITE).0 == WAIT_OBJECT_0.0 + 1 {
            if WaitForSingleObject(stop.0, CALM_MS) == WAIT_OBJECT_0 {
                break;
            }
            let more = FindNextChangeNotification(change).is_ok();
            notify();
            if !more {
                break;
            }
        }
        let _ = FindCloseChangeNotification(change);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    const PATIENCE: Duration = Duration::from_secs(5);

    #[test]
    fn a_new_file_rings_the_bell_until_the_watch_is_dropped() {
        let dir = std::env::temp_dir().join(format!("abra-watch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (tx, rx) = channel();
        let watch = Watch::new(&dir.to_string_lossy(), move || tx.send(()).unwrap_or(())).unwrap();
        std::thread::sleep(Duration::from_millis(80));
        std::fs::write(dir.join("a.txt"), b"1").unwrap();
        assert!(rx.recv_timeout(PATIENCE).is_ok());
        drop(watch);
        while rx.recv_timeout(PATIENCE).is_ok() {}
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_missing_folder_is_quiet() {
        let (tx, rx) = channel::<()>();
        let _w = Watch::new("Z:\\tidak\\ada\\sama sekali", move || tx.send(()).unwrap_or(()));
        assert!(rx.recv_timeout(Duration::from_millis(400)).is_err());
    }
}
