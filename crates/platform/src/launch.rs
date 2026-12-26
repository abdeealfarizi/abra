use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_ESCAPE,
};
use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetForegroundWindow, GetWindowThreadProcessId, PostMessageW, SC_TASKLIST, SW_SHOWNORMAL,
    WM_SYSCOMMAND,
};

type Divert = fn(&str, &str) -> bool;

const LET_GO: std::time::Duration = std::time::Duration::from_millis(250);

static DIVERT: std::sync::Mutex<Option<Divert>> = std::sync::Mutex::new(None);

pub fn divert(f: Divert) {
    *DIVERT.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
}

fn diverted(file: &str, params: &str) -> bool {
    let f = *DIVERT.lock().unwrap_or_else(|e| e.into_inner());
    f.is_some_and(|f| f(file, params))
}

fn held(what: &str) -> bool {
    let hold = std::env::var_os("NACRE_NO_LAUNCH").is_some();
    if hold {
        crate::log::line("launch", &format!("ditahan: {what}"));
    }
    hold
}

fn off_thread(job: impl FnOnce() + Send + 'static) {
    let spawned = std::thread::Builder::new().name("abra-launch".into()).spawn(move || {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
        job();
        if com {
            unsafe { CoUninitialize() };
        }
    });
    if let Err(e) = spawned {
        crate::log::line("launch", &format!("thread gagal: {e}"));
    }
}

pub fn open(path: &str) {
    let path = path.split('?').next().unwrap_or(path).to_string();
    off_thread(move || unsafe {
        if !held(&path) && !diverted(&path, "") {
            ShellExecuteW(None, w!("open"), &HSTRING::from(path.as_str()), None, None, SW_SHOWNORMAL);
        }
    });
}

pub fn app(id: &str) {
    if held(id) {
        return;
    }
    let path = format!("shell:AppsFolder\\{id}");
    off_thread(move || unsafe {
        let name = HSTRING::from(path.as_str());
        if SHCreateItemFromParsingName::<_, _, IShellItem>(&name, None).is_ok() {
            ShellExecuteW(None, w!("open"), &name, None, None, SW_SHOWNORMAL);
        }
    });
}

pub fn explorer(folder: &str) {
    if held(folder) {
        return;
    }
    let folder = format!("\"{folder}\"");
    off_thread(move || unsafe {
        ShellExecuteW(None, w!("open"), w!("explorer.exe"), &HSTRING::from(folder.as_str()), None, SW_SHOWNORMAL);
    });
}

pub fn is_start_open() -> bool {
    let mut pid = 0u32;
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        GetWindowThreadProcessId(fg, Some(&mut pid));
    }
    let Some(path) = crate::wins::enumerate::exe_path_of_pid(pid) else { return false };
    let file = path.rsplit('\\').next().unwrap_or("").to_lowercase();
    file == "startmenuexperiencehost.exe" || file == "searchhost.exe"
}

fn tap(vk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    };
    let seq = [key(Default::default()), key(KEYEVENTF_KEYUP)];
    unsafe {
        SendInput(&seq, std::mem::size_of::<INPUT>() as i32);
    }
}

pub fn toggle_start(was_open_at_press: bool) {
    if is_start_open() {
        tap(VK_ESCAPE);
    } else if !was_open_at_press {
        unsafe {
            if let Ok(tray) = FindWindowW(w!("Shell_TrayWnd"), None) {
                let _ = PostMessageW(Some(tray), WM_SYSCOMMAND, WPARAM(SC_TASKLIST as usize), LPARAM(0));
            }
        }
    }
}

pub fn properties(path: &str) -> bool {
    shell_verb(path, w!("properties"), false)
}

pub fn edit_picture(path: &str) {
    let path = path.to_string();
    off_thread(move || {
        if !shell_verb(&path, w!("edit"), true) {
            run_visible("mspaint.exe", &format!("\"{path}\""));
        }
    });
}

pub fn eject(drive: &str) {
    if held(drive) {
        return;
    }
    let drive = drive.to_string();
    off_thread(move || {
        std::thread::sleep(LET_GO);
        if !shell_verb(&drive, w!("eject"), true) {
            crate::log::line("launch", "keluarkan disk ditolak");
        }
    });
}

fn shell_verb(path: &str, verb: windows::core::PCWSTR, wait: bool) -> bool {
    if held(path) {
        return true;
    }
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_INVOKEIDLIST, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW};
    let file = HSTRING::from(path);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: if wait { SEE_MASK_INVOKEIDLIST | SEE_MASK_NOASYNC } else { SEE_MASK_INVOKEIDLIST },
        lpVerb: verb,
        lpFile: windows::core::PCWSTR(file.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut info).is_ok() }
}

pub fn run_visible(file: &str, params: &str) -> bool {
    if held(file) {
        return false;
    }
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let r = ShellExecuteW(None, w!("open"), &HSTRING::from(file), &HSTRING::from(params), None, SW_SHOWNORMAL);
        r.0 as isize > 32
    }
}

pub fn show(file: &str, params: &str) {
    if held(file) {
        return;
    }
    let file = system_tool(file);
    let params = params.to_string();
    off_thread(move || unsafe {
        if diverted(&file, &params) {
            return;
        }
        let r = ShellExecuteW(None, w!("open"), &HSTRING::from(file.as_str()), &HSTRING::from(params.as_str()), None, SW_SHOWNORMAL);
        if r.0 as isize <= 32 {
            crate::log::line("launch", &format!("{file} gagal dibuka (kode {})", r.0 as isize));
        }
    });
}

pub fn run(file: &str, params: &str) {
    if held(file) {
        return;
    }
    let file = system_tool(file);
    let params = params.to_string();
    off_thread(move || unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(file.as_str()), &HSTRING::from(params.as_str()), None, windows::Win32::UI::WindowsAndMessaging::SW_HIDE);
    });
}

fn system_tool(file: &str) -> String {
    if file.contains(['\\', '/', ':']) {
        return file.to_string();
    }
    if let Some(root) = std::env::var_os("SystemRoot") {
        let p = std::path::Path::new(&root).join("System32").join(file);
        if p.is_file() {
            return p.to_string_lossy().to_string();
        }
    }
    file.to_string()
}

#[cfg(test)]
mod tests {
    use super::system_tool;

    #[test]
    fn bare_tools_resolve_to_system32() {
        let p = system_tool("rundll32.exe");
        assert!(p.to_lowercase().ends_with("system32\\rundll32.exe"), "{p}");
        assert_eq!(system_tool("C:\\x\\y.exe"), "C:\\x\\y.exe");
        assert_eq!(system_tool("tidak-ada-xyz.exe"), "tidak-ada-xyz.exe");
    }
}
