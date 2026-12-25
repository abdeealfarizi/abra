use nacre_core::finder::Entry;
use nacre_platform::fileops::{self, Job, Report};
use nacre_platform::files::{self, Drive, Trouble};
use nacre_platform::{filesearch, log};
use std::path::PathBuf;
use std::os::windows::process::CommandExt;
use std::sync::Mutex;
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_NEWS: u32 = WM_APP + 301;
pub const WM_STIR: u32 = WM_APP + 302;
pub const WM_PICS: u32 = WM_APP + 303;

const SEARCH_MS: u64 = 4000;
const MOST_HITS: usize = 400;
const DEEPEST: usize = 9;
const NO_WINDOW: u32 = 0x0800_0000;

pub enum News {
    Folder { ticket: u32, place: String, all: Result<Vec<Entry>, Trouble> },
    Found { ticket: u32, hits: Vec<Entry> },
    Done { report: Report, undoable: bool },
    Room(String, Option<(u64, u64)>),
    Drives(Vec<Drive>),
}

static MAIL: Mutex<Vec<(isize, News)>> = Mutex::new(Vec::new());

fn mail() -> std::sync::MutexGuard<'static, Vec<(isize, News)>> {
    MAIL.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn post(hwnd: isize, msg: u32) {
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0));
    }
}

fn send(hwnd: isize, news: News) {
    mail().push((hwnd, news));
    post(hwnd, WM_NEWS);
}

pub fn take(hwnd: isize) -> Vec<News> {
    let mut all = mail();
    let (mine, rest): (Vec<_>, Vec<_>) = all.drain(..).partition(|(h, _)| *h == hwnd);
    *all = rest;
    mine.into_iter().map(|(_, n)| n).collect()
}

pub fn off(f: impl FnOnce() + Send + 'static) {
    let made = std::thread::Builder::new().name("abra-finder".into()).spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        f();
        if com {
            unsafe { CoUninitialize() };
        }
    });
    if let Err(e) = made {
        log::line("finder", &format!("thread gagal: {e}"));
    }
}

pub fn read(hwnd: isize, ticket: u32, place: String, hidden: bool) {
    off(move || {
        let all = files::read(&place, hidden);
        send(hwnd, News::Folder { ticket, place, all });
    });
}

pub fn drives(hwnd: isize) {
    off(move || send(hwnd, News::Drives(files::drives())));
}

pub fn room(hwnd: isize, place: String) {
    off(move || {
        let free = files::space(&place);
        send(hwnd, News::Room(place, free));
    });
}

pub fn search(hwnd: isize, ticket: u32, place: String, text: String, hidden: bool) {
    off(move || {
        let roots = if place.contains('\\') { vec![PathBuf::from(&place)] } else { filesearch::roots() };
        let hits = filesearch::search_in(&roots, &text, Duration::from_millis(SEARCH_MS), MOST_HITS, DEEPEST);
        let hits = hits.into_iter().filter_map(|h| files::describe(&h.path)).filter(|e| hidden || !e.hidden).collect();
        send(hwnd, News::Found { ticket, hits });
    });
}

pub fn run(hwnd: isize, job: Job) {
    let undoable = !matches!(job, Job::Undo(_));
    fileops::start(job, hwnd, move |report| send(hwnd, News::Done { report, undoable }));
}

pub fn zip(hwnd: isize, at: String, name: String, all: Vec<String>) {
    off(move || {
        let Some(root) = std::env::var_os("SystemRoot") else { return };
        let tool = PathBuf::from(root).join("System32").join("tar.exe");
        let made = std::process::Command::new(tool)
            .args(["-a", "-c", "-f", &name])
            .args(all.iter().map(|n| format!("./{n}")))
            .current_dir(&at)
            .creation_flags(NO_WINDOW)
            .status();
        if !made.is_ok_and(|s| s.success()) {
            log::line("finder", "kompres gagal");
        }
        post(hwnd, WM_STIR);
    });
}
