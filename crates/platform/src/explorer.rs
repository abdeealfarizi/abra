use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{IFolderView2, IPersistFolder2, SHGetNameFromIDList, SIGDN_DESKTOPABSOLUTEPARSING};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetClassNameW, PostMessageW, ShowWindowAsync, SW_HIDE, SW_SHOW, WM_CLOSE};
use windows::core::{w, Interface};

const PAUSE: Duration = Duration::from_millis(30);
const PICK_WAIT: Duration = Duration::from_millis(260);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub place: String,
    pub pick: Option<String>,
}

fn at(hwnd: isize) -> HWND {
    HWND(hwnd as *mut _)
}

pub fn is_window(hwnd: isize) -> bool {
    let mut name = [0u16; 32];
    let n = unsafe { GetClassNameW(at(hwnd), &mut name) }.max(0) as usize;
    name.get(..n) == Some(unsafe { w!("CabinetWClass").as_wide() })
}

pub fn windows() -> Vec<isize> {
    let mut out = Vec::new();
    let mut last = None;
    while let Ok(h) = unsafe { FindWindowExW(None, last, w!("CabinetWClass"), None) } {
        out.push(h.0 as isize);
        last = Some(h);
    }
    out
}

pub fn hide(hwnd: isize) {
    unsafe {
        let _ = ShowWindowAsync(at(hwnd), SW_HIDE);
    }
}

pub fn show(hwnd: isize) {
    unsafe {
        let _ = ShowWindowAsync(at(hwnd), SW_SHOW);
    }
}

pub fn close(hwnd: isize) {
    unsafe {
        let _ = PostMessageW(Some(at(hwnd)), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

fn view(hwnd: isize) -> Option<IFolderView2> {
    unsafe { crate::quicklook::browser(at(hwnd))?.QueryActiveShellView().ok()?.cast().ok() }
}

fn place(v: &IFolderView2) -> Option<String> {
    unsafe {
        let folder: IPersistFolder2 = v.GetFolder().ok()?;
        let list = folder.GetCurFolder().ok()?;
        let name = SHGetNameFromIDList(list, SIGDN_DESKTOPABSOLUTEPARSING);
        CoTaskMemFree(Some(list as *const _));
        let name = name.ok()?;
        let text = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const _));
        text.filter(|t| !t.is_empty())
    }
}

fn picked(v: &IFolderView2) -> Option<String> {
    unsafe {
        let item = v.GetSelection(false).ok()?.GetItemAt(0).ok()?;
        let name = item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING).ok()?;
        let text = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const _));
        text
    }
}

fn keep_asking<T>(limit: Duration, ask: impl Fn() -> Option<T>) -> Option<T> {
    let from = Instant::now();
    loop {
        if let Some(t) = ask() {
            return Some(t);
        }
        if from.elapsed() >= limit {
            return None;
        }
        std::thread::sleep(PAUSE);
    }
}

pub fn look(hwnd: isize, limit: Duration) -> Option<Seen> {
    let (v, place) = keep_asking(limit, || view(hwnd).and_then(|v| place(&v).map(|p| (v, p))))?;
    let pick = keep_asking(PICK_WAIT, || picked(&v));
    Some(Seen { place, pick })
}
