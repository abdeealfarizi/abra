use crate::icons::Bitmap;
use nacre_core::quicklook::{is_file_list, text};
use std::io::Read;
use windows::core::{w, Interface, HSTRING};
use windows::Win32::Foundation::HWND;
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, IServiceProvider, CLSCTX_LOCAL_SERVER};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::{
    IFolderView2, IShellBrowser, IShellWindows, IWebBrowserApp, SHGetFileInfoW, ShellWindows, SHFILEINFOW, SHGFI_TYPENAME, SID_STopLevelBrowser,
    SIGDN_DESKTOPABSOLUTEPARSING,
};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetClassNameW, GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, GUITHREADINFO};

const TEXT_LIMIT: u64 = 96 * 1024;

pub enum Body {
    Picture(Bitmap),
    Text(String),
    Card(Option<Bitmap>),
}

pub struct Preview {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub bytes: Option<u64>,
    pub items: Option<usize>,
    pub app: Option<String>,
    pub body: Body,
}

fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

pub fn list_has_focus() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        let class = class_of(fg);
        if !matches!(class.as_str(), "CabinetWClass" | "Progman" | "WorkerW") {
            return false;
        }
        let mut info = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        GetGUIThreadInfo(GetWindowThreadProcessId(fg, None), &mut info).is_ok() && is_file_list(&class, &class_of(info.hwndFocus))
    }
}

pub(crate) fn browser(fg: HWND) -> Option<IShellBrowser> {
    if class_of(fg) != "CabinetWClass" {
        return crate::desktopview::desktop_browser();
    }
    unsafe {
        let active = FindWindowExW(Some(fg), None, w!("ShellTabWindowClass"), None).ok();
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER).ok()?;
        let mut spare = None;
        for i in 0..all.Count().ok()? {
            let Ok(item) = all.Item(&VARIANT::from(i)) else { continue };
            let Ok(app) = item.cast::<IWebBrowserApp>() else { continue };
            if app.HWND().ok().map(|h| h.0) != Some(fg.0 as isize) {
                continue;
            }
            let Some(b) = item.cast::<IServiceProvider>().ok().and_then(|p| p.QueryService::<IShellBrowser>(&SID_STopLevelBrowser).ok()) else { continue };
            if active.is_some() && b.GetWindow().ok() == active {
                return Some(b);
            }
            spare = Some(b);
        }
        spare
    }
}

pub fn selected() -> Option<String> {
    unsafe {
        let view: IFolderView2 = browser(GetForegroundWindow())?.QueryActiveShellView().ok()?.cast().ok()?;
        let item = view.GetSelection(false).ok()?.GetItemAt(0).ok()?;
        let name = item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING).ok()?;
        let s = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const _));
        s
    }
}

fn kind_of(path: &str) -> String {
    let mut info = SHFILEINFOW::default();
    unsafe {
        SHGetFileInfoW(&HSTRING::from(path), FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut info), std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME);
    }
    let n = info.szTypeName.iter().position(|c| *c == 0).unwrap_or(0);
    String::from_utf16_lossy(&info.szTypeName[..n])
}

pub fn load(path: &str, room: i32) -> Preview {
    let p = std::path::Path::new(path);
    let meta = std::fs::metadata(p).ok();
    let folder = meta.as_ref().is_some_and(|m| m.is_dir());
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
    let read = || {
        let mut buf = Vec::new();
        std::fs::File::open(p).ok()?.take(TEXT_LIMIT).read_to_end(&mut buf).ok()?;
        text(&buf)
    };
    let body = if folder || meta.is_none() {
        Body::Card(crate::icons::thumbnail(path, 256))
    } else if let Some(b) = crate::icons::preview(path, room) {
        Body::Picture(b)
    } else if let Some(t) = read() {
        Body::Text(t)
    } else {
        Body::Card(crate::icons::thumbnail(path, 256))
    };
    Preview {
        path: path.to_string(),
        name,
        kind: kind_of(path),
        bytes: meta.as_ref().filter(|m| m.is_file()).map(|m| m.len()),
        app: p.extension().filter(|_| !folder).and_then(|e| crate::assoc::app_name(&e.to_string_lossy())),
        items: folder.then(|| std::fs::read_dir(p).map(|d| d.count()).unwrap_or(0)),
        body,
    }
}
