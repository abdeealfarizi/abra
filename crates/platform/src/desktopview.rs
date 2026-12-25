use std::path::{Path, PathBuf};
use windows::core::{w, Interface, HSTRING};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, PROPERTYKEY, WPARAM};
use windows::Win32::Storage::EnhancedStorage::{PKEY_DateModified, PKEY_ItemNameDisplay, PKEY_ItemTypeText, PKEY_Size};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IServiceProvider, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::AccessibleObjectFromPoint;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, MOUSE_EVENT_FLAGS, VK_CONTROL, VK_SHIFT,
};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    IFolderView2, ILFindLastID, IShellBrowser, IShellView, IShellWindows, SHParseDisplayName, ShellWindows, FVM_ICON, SID_STopLevelBrowser, SORTCOLUMN,
    FWF_AUTOARRANGE, SORT_ASCENDING, SORT_DESCENDING, SVSI_DESELECTOTHERS, SVSI_EDIT, SVSI_ENSUREVISIBLE, SVSI_FOCUSED, SVSI_SELECT, SWC_DESKTOP, SWFO_NEEDDISPATCH,
};
use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GetClassNameW, PostMessageW, SetCursorPos, WindowFromPoint, GA_ROOT};

pub const REPLAY: usize = 0x4142_5241;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortBy {
    Name,
    Kind,
    Modified,
    Size,
}

pub fn with_com<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) {
    let _ = std::thread::Builder::new().name("abra-desktop".into()).spawn(move || unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        f();
        if com {
            CoUninitialize();
        }
    });
}

pub fn is_desktop_at(p: POINT) -> bool {
    unsafe {
        let root = GetAncestor(WindowFromPoint(p), GA_ROOT);
        let mut name = [0u16; 16];
        let n = GetClassNameW(root, &mut name).max(0) as usize;
        name[..n] == *w!("Progman").as_wide() || name[..n] == *w!("WorkerW").as_wide()
    }
}

pub fn modifiers_down() -> bool {
    unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) < 0 || GetAsyncKeyState(VK_CONTROL.0 as i32) < 0 }
}

pub fn icon_at(p: POINT) -> bool {
    unsafe {
        let mut acc = None;
        let mut child = VARIANT::default();
        if AccessibleObjectFromPoint(p, &mut acc, &mut child).is_err() || acc.is_none() {
            return true;
        }
        let v = &child.Anonymous.Anonymous;
        v.vt == VT_I4 && v.Anonymous.lVal > 0
    }
}

fn press(flags: MOUSE_EVENT_FLAGS) {
    let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, dwExtraInfo: REPLAY, ..Default::default() } } };
    unsafe {
        SendInput(&[i], std::mem::size_of::<INPUT>() as i32);
    }
}

pub fn replay_down() {
    press(MOUSEEVENTF_RIGHTDOWN);
}

pub fn replay_up() {
    press(MOUSEEVENTF_RIGHTUP);
}

pub fn native_menu(p: POINT) {
    unsafe {
        let _ = SetCursorPos(p.x, p.y);
    }
    replay_down();
    replay_up();
}

pub fn desktop_browser() -> Option<IShellBrowser> {
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER).ok()?;
        let mut hwnd = 0i32;
        let found = all.FindWindowSW(&VARIANT::from(0i32), &VARIANT::default(), SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH).ok()?;
        found.cast::<IServiceProvider>().ok()?.QueryService(&SID_STopLevelBrowser).ok()
    }
}

fn desktop_view() -> Option<IFolderView2> {
    unsafe { desktop_browser()?.QueryActiveShellView().ok()?.cast().ok() }
}

pub fn sort(by: SortBy) -> bool {
    let (key, down): (PROPERTYKEY, bool) = match by {
        SortBy::Name => (PKEY_ItemNameDisplay, false),
        SortBy::Kind => (PKEY_ItemTypeText, false),
        SortBy::Modified => (PKEY_DateModified, true),
        SortBy::Size => (PKEY_Size, true),
    };
    let col = SORTCOLUMN { propkey: key, direction: if down { SORT_DESCENDING } else { SORT_ASCENDING } };
    desktop_view().is_some_and(|v| unsafe { v.SetSortColumns(&[col]) }.is_ok())
}

pub fn arranged_by() -> Option<SortBy> {
    let v = desktop_view()?;
    let col = unsafe {
        if v.GetCurrentFolderFlags().ok()? & FWF_AUTOARRANGE.0 as u32 == 0 {
            return None;
        }
        let mut cols = vec![SORTCOLUMN::default(); v.GetSortColumnCount().ok()?.max(0) as usize];
        v.GetSortColumns(&mut cols).ok()?;
        *cols.first()?
    };
    let key = |k: &PROPERTYKEY| (k.fmtid, k.pid);
    [(SortBy::Name, PKEY_ItemNameDisplay), (SortBy::Kind, PKEY_ItemTypeText), (SortBy::Modified, PKEY_DateModified), (SortBy::Size, PKEY_Size)]
        .into_iter()
        .find(|(_, k)| key(k) == key(&col.propkey))
        .map(|(by, _)| by)
}

pub fn icon_size() -> Option<i32> {
    let v = desktop_view()?;
    let (mut mode, mut size) = (FVM_ICON, 0i32);
    unsafe { v.GetViewModeAndIconSize(&mut mode, &mut size) }.ok()?;
    Some(size)
}

pub fn set_icon_size(px: i32) -> bool {
    desktop_view().is_some_and(|v| unsafe { v.SetViewModeAndIconSize(FVM_ICON, px) }.is_ok())
}

pub fn clean_up() -> bool {
    const LVM_ARRANGE: u32 = 0x1016;
    const LVA_SNAPTOGRID: usize = 5;
    crate::desktopicons::list_view().is_some_and(|h: HWND| unsafe { PostMessageW(Some(h), LVM_ARRANGE, WPARAM(LVA_SNAPTOGRID), LPARAM(0)) }.is_ok())
}

pub fn new_folder(stem: &str) -> Option<PathBuf> {
    let dir = crate::screen::desktop_dir()?;
    let path = std::iter::once(dir.join(stem)).chain((2..500).map(|n| dir.join(format!("{stem} {n}")))).find(|p| !p.exists())?;
    std::fs::create_dir(&path).ok()?;
    Some(path)
}

pub fn rename_on_desktop(path: &Path) -> bool {
    let go = || -> Option<()> {
        unsafe {
            let view: IShellView = desktop_browser()?.QueryActiveShellView().ok()?;
            let mut id: *mut ITEMIDLIST = std::ptr::null_mut();
            SHParseDisplayName(&HSTRING::from(path.as_os_str()), None, &mut id, 0, None).ok()?;
            let r = view.SelectItem(ILFindLastID(id), (SVSI_SELECT.0 | SVSI_EDIT.0 | SVSI_DESELECTOTHERS.0 | SVSI_ENSUREVISIBLE.0 | SVSI_FOCUSED.0) as u32);
            CoTaskMemFree(Some(id as *const _));
            r.ok()
        }
    };
    go().is_some()
}
