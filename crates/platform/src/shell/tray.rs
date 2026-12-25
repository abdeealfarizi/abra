//! Notification-area host for the Rail.
//!
//! While running, ABRA owns a hidden top-level window of class `Shell_TrayWnd`
//! that sits above Explorer's in the z-order, so `Shell_NotifyIcon` (and
//! `SHAppBarMessage`) find it first. Every `WM_COPYDATA` is forwarded to
//! Explorer's real taskbar unchanged and Explorer's answer is returned, so
//! Explorer keeps every icon even if ABRA stops or crashes. Notify calls are
//! also decoded into a model the Rail draws from. Clicks are posted to each
//! app's callback message the way the taskbar does it.

use crate::icons::Bitmap;
use nacre_core::tray::{self as model, Button, Key, Model, Phase};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::thread::JoinHandle;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HGDIOBJ,
};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, DrawIconEx,
    FindWindowExW, FindWindowW, GetCursorPos, GetWindowRect, GetWindowThreadProcessId, IsWindow, KillTimer, PostMessageW,
    PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SendMessageTimeoutW, SendNotifyMessageW, SetTimer, SetWindowPos,
    TranslateMessage, DI_FLAGS, DI_MASK, DI_NORMAL, HICON, HWND_BROADCAST, HWND_TOPMOST, MSG, MSGFLT_ALLOW, SMTO_ABORTIFHUNG,
    SWP_NOACTIVATE, WM_CLOSE, WM_COPYDATA, WM_DESTROY, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const T_CHECK: usize = 1;
const T_REBROADCAST: usize = 2;
const CHECK_MS: u32 = 500;
const FORWARD_MS: u32 = 4000;
const LOG_PER_KEY: u8 = 3;

struct Host {
    hwnd: isize,
    join: Option<JoinHandle<()>>,
}

static HOST: Mutex<Option<Host>> = Mutex::new(None);
static MODEL: Mutex<Option<Model<Bitmap>>> = Mutex::new(None);
static NOTIFY: Mutex<Option<Box<dyn Fn() + Send>>> = Mutex::new(None);
static FAKE: AtomicIsize = AtomicIsize::new(0);
static REAL: AtomicIsize = AtomicIsize::new(0);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static ICON_PX: AtomicU32 = AtomicU32::new(16);
static GENERATION: AtomicU64 = AtomicU64::new(0);
static LOGGED: Mutex<Option<HashMap<Key, u8>>> = Mutex::new(None);
/// Process and exe path of each icon's owner, looked up once per icon. An
/// entry goes away with its icon: Windows reuses window handles, so a stale
/// one would give another app's icon the wrong name.
static EXES: Mutex<Option<HashMap<Key, (u32, String)>>> = Mutex::new(None);
/// Icons whose first sighting was a MODIFY without a callback; each gets one
/// failed answer so the app re-adds it with everything (see `copydata`).
static FAILED: Mutex<Option<HashSet<Key>>> = Mutex::new(None);
/// When ABRA last announced its taskbar, and how many times it re-announced
/// because Explorer took the top spot right after.
static ANNOUNCED: Mutex<Option<std::time::Instant>> = Mutex::new(None);
static RETRIES: AtomicU32 = AtomicU32::new(0);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A handle sent through the 32-bit notify layout, widened the way Windows does.
fn wide(h: u32) -> HWND {
    HWND(h as i32 as isize as *mut _)
}

fn pid_of(h: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}

/// How long the process that owns Explorer's taskbar has been running, in
/// milliseconds; `None` while there is no taskbar yet. Explorer launches the
/// user's startup programs only after its taskbar is up and skips them all
/// when it meets another `Shell_TrayWnd` during that window, so the host must
/// not start until this has grown past the startup phase.
pub fn explorer_age_ms() -> Option<u64> {
    use windows::Win32::Foundation::{CloseHandle, FILETIME};
    use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
    use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    let pid = pid_of(explorer_tray()?);
    let ticks = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut created, mut exited, mut kernel, mut user) = Default::default();
        let ok = GetProcessTimes(h, &mut created, &mut exited, &mut kernel, &mut user).is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return None;
        }
        let now = GetSystemTimeAsFileTime();
        Some(ticks(now).saturating_sub(ticks(created)) / 10_000)
    }
}

/// Explorer's taskbar window, skipping ABRA's own `Shell_TrayWnd`.
/// Every lookup of "the taskbar" in ABRA must go through this.
pub fn explorer_tray() -> Option<HWND> {
    let me = std::process::id();
    let mut after: Option<HWND> = None;
    for _ in 0..16 {
        let h = unsafe { FindWindowExW(None, after, w!("Shell_TrayWnd"), PCWSTR::null()) }.ok()?;
        if h.0.is_null() {
            return None;
        }
        if pid_of(h) != me {
            return Some(h);
        }
        after = Some(h);
    }
    None
}

pub fn is_running() -> bool {
    FAKE.load(Ordering::Relaxed) != 0
}

/// Size in pixels the icons are captured at. Set it before `start`.
pub fn set_icon_px(px: u32) {
    ICON_PX.store(px.clamp(12, 64), Ordering::Relaxed);
}

/// Changes every time the set of icons or one of their images changes.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

#[derive(Clone)]
pub struct Icon {
    pub key: Key,
    /// Stable identity (`nacre_core::tray::identity`) used to remember where
    /// the user put the icon.
    pub id: String,
    pub exe: String,
    pub tip: String,
    pub image: Bitmap,
    pub stamp: u64,
}

impl Icon {
    /// Name to show in Settings: the tooltip's first line, else the exe name.
    pub fn label(&self) -> String {
        let tip = self.tip.lines().next().unwrap_or("").trim();
        if !tip.is_empty() {
            return tip.chars().take(60).collect();
        }
        std::path::Path::new(&self.exe).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "?".into())
    }
}

/// The icons the Rail can draw, in the order they were added.
pub fn icons() -> Vec<Icon> {
    let exes = lock(&EXES).clone().unwrap_or_default();
    let m = lock(&MODEL);
    let Some(m) = m.as_ref() else { return vec![] };
    m.entries
        .iter()
        .filter(|e| e.shown())
        .filter_map(|e| {
            let exe = exes.get(&e.key).map(|(_, p)| p.clone()).unwrap_or_default();
            Some(Icon { key: e.key, id: model::identity(&exe, e.key, e.uid), exe, tip: e.tip.clone(), image: e.image.clone()?, stamp: e.stamp })
        })
        .collect()
}

fn exe_path(pid: u32) -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// Class of the window's parent, for the log: `Message` means a message-only
/// window, which never receives the `TaskbarCreated` broadcast.
fn parent_class(h: HWND) -> String {
    use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GetClassNameW, GA_PARENT};
    unsafe {
        let p = GetAncestor(h, GA_PARENT);
        if p.0.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(p, &mut buf);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

fn changed() {
    GENERATION.fetch_add(1, Ordering::Relaxed);
    if let Some(f) = lock(&NOTIFY).as_ref() {
        f();
    }
}

fn broadcast() {
    unsafe {
        let tc = RegisterWindowMessageW(w!("TaskbarCreated"));
        let _ = SendNotifyMessageW(HWND_BROADCAST, tc, WPARAM(0), LPARAM(0));
    }
}

/// Announces ABRA's taskbar to every top-level window except Explorer's own
/// taskbars: they react to `TaskbarCreated` by raising themselves, and the
/// re-registrations the announcement triggers then go to Explorer instead of
/// ABRA (the apps' DELETE reached ABRA, their ADD did not).
fn announce() {
    unsafe extern "system" fn each(h: HWND, lp: LPARAM) -> windows::core::BOOL {
        let tc = lp.0 as u32;
        let mut buf = [0u16; 32];
        let n = windows::Win32::UI::WindowsAndMessaging::GetClassNameW(h, &mut buf);
        let class = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        let taskbar = class == "Shell_TrayWnd" || class == "Shell_SecondaryTrayWnd";
        if !taskbar || pid_of(h) == std::process::id() {
            let _ = SendNotifyMessageW(h, tc, WPARAM(0), LPARAM(0));
        }
        windows::core::BOOL(1)
    }
    unsafe {
        let tc = RegisterWindowMessageW(w!("TaskbarCreated"));
        let _ = windows::Win32::UI::WindowsAndMessaging::EnumWindows(Some(each), LPARAM(tc as isize));
    }
    let now = std::time::Instant::now();
    *lock(&ANNOUNCED) = Some(now);
}

fn raise(h: HWND) {
    unsafe {
        let mut r = RECT::default();
        let real = explorer_tray();
        let rect = real.filter(|t| GetWindowRect(*t, &mut r).is_ok()).map(|_| r).unwrap_or_default();
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top, SWP_NOACTIVATE);
    }
}

/// Starts the host. `notify` runs on the host thread whenever the icons change;
/// it should only post a message.
pub fn start(notify: impl Fn() + Send + 'static) -> bool {
    let mut host = lock(&HOST);
    if host.is_some() {
        return true;
    }
    *lock(&NOTIFY) = Some(Box::new(notify));
    lock(&MODEL).get_or_insert_with(Model::default).clear();
    *lock(&LOGGED) = Some(HashMap::new());
    *lock(&EXES) = Some(HashMap::new());
    *lock(&FAILED) = Some(HashSet::new());
    RETRIES.store(0, Ordering::Relaxed);
    let (tx, rx) = std::sync::mpsc::channel::<Option<isize>>();
    let join = match std::thread::Builder::new().name("abra-tray".into()).spawn(move || unsafe { run(tx) }) {
        Ok(j) => j,
        Err(e) => {
            crate::log::line("tray", &format!("thread gagal: {e}"));
            return false;
        }
    };
    match rx.recv() {
        Ok(Some(hwnd)) => {
            *host = Some(Host { hwnd, join: Some(join) });
            true
        }
        _ => {
            let _ = join.join();
            false
        }
    }
}

/// Removes ABRA's taskbar window and asks every app to register its icons
/// again, which now reaches Explorer directly.
pub fn stop() {
    let Some(mut h) = lock(&HOST).take() else { return };
    unsafe {
        let _ = PostMessageW(Some(HWND(h.hwnd as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
    if let Some(j) = h.join.take() {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(6);
        while !j.is_finished() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if j.is_finished() {
            let _ = j.join();
        } else {
            crate::log::line("tray", "thread belum selesai saat berhenti");
        }
    }
    if let Some(m) = lock(&MODEL).as_mut() {
        m.clear();
    }
    *lock(&NOTIFY) = None;
    GENERATION.fetch_add(1, Ordering::Relaxed);
    broadcast();
    crate::log::line("tray", "berhenti; TaskbarCreated dikirim");
}

unsafe fn run(tx: std::sync::mpsc::Sender<Option<isize>>) {
    let hi: HINSTANCE = match GetModuleHandleW(None) {
        Ok(h) => h.into(),
        Err(_) => {
            let _ = tx.send(None);
            return;
        }
    };
    // The icon fallback (`icons::load`) uses the shell image factory.
    let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    let class = w!("Shell_TrayWnd");
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: class, ..Default::default() });
    let hwnd = match CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, class, PCWSTR::null(), WS_POPUP, 0, 0, 0, 0, None, None, Some(hi), None) {
        Ok(h) => h,
        Err(e) => {
            crate::log::line("tray", &format!("jendela gagal: {e}"));
            let _ = tx.send(None);
            return;
        }
    };
    let tc = RegisterWindowMessageW(w!("TaskbarCreated"));
    TASKBAR_CREATED.store(tc, Ordering::Relaxed);
    for m in [WM_COPYDATA, tc] {
        if let Err(e) = ChangeWindowMessageFilterEx(hwnd, m, MSGFLT_ALLOW, None) {
            crate::log::line("tray", &format!("filter pesan {m:#x} gagal: {e}"));
        }
    }
    REAL.store(explorer_tray().map(|h| h.0 as isize).unwrap_or(0), Ordering::Relaxed);
    FAKE.store(hwnd.0 as isize, Ordering::Relaxed);
    raise(hwnd);
    SetTimer(Some(hwnd), T_CHECK, CHECK_MS, None);
    let found = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).map(|h| h == hwnd).unwrap_or(false);
    crate::log::line("tray", &format!("mulai: palsu={:#x} explorer={:#x} FindWindow→palsu={found}", hwnd.0 as isize, REAL.load(Ordering::Relaxed)));
    let _ = tx.send(Some(hwnd.0 as isize));
    announce();
    let gone = pump(hwnd);
    FAKE.store(0, Ordering::Relaxed);
    if gone {
        // A restarted Explorer that meets another `Shell_TrayWnd` comes up
        // without its own taskbar, so ours had to go first. The Rail starts
        // the host again once the new Explorer has settled.
        crate::log::line("tray", "Explorer berhenti; jendela palsu dilepas");
        drop(lock(&HOST).take());
        if let Some(m) = lock(&MODEL).as_mut() {
            m.clear();
        }
        forget_gone();
        changed();
    }
}

/// Runs the message loop until the window closes. If Explorer's process ends
/// first, removes the window at once and returns true.
unsafe fn pump(hwnd: HWND) -> bool {
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{OpenProcess, INFINITE, PROCESS_SYNCHRONIZE};
    use windows::Win32::UI::WindowsAndMessaging::{MsgWaitForMultipleObjectsEx, PeekMessageW, MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT, WM_QUIT};
    let mut explorer = explorer_tray().and_then(|h| OpenProcess(PROCESS_SYNCHRONIZE, false, pid_of(h)).ok());
    let mut gone = false;
    let mut msg = MSG::default();
    'run: loop {
        let handles: &[_] = explorer.as_slice();
        let woke = MsgWaitForMultipleObjectsEx(Some(handles), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        if woke == WAIT_OBJECT_0 && !handles.is_empty() {
            gone = true;
            if let Some(h) = explorer.take() {
                let _ = CloseHandle(h);
            }
            let _ = DestroyWindow(hwnd);
        }
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if msg.message == WM_QUIT {
                break 'run;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    if let Some(h) = explorer {
        let _ = CloseHandle(h);
    }
    gone
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let tc = TASKBAR_CREATED.load(Ordering::Relaxed);
    if tc != 0 && msg == tc {
        on_taskbar_created(hwnd);
        return LRESULT(0);
    }
    match msg {
        WM_COPYDATA => copydata(hwnd, wp, lp),
        WM_TIMER if wp.0 == T_CHECK => {
            check(hwnd);
            LRESULT(0)
        }
        WM_TIMER if wp.0 == T_REBROADCAST => {
            let _ = KillTimer(Some(hwnd), T_REBROADCAST);
            keep_top(hwnd, "umumkan lagi");
            announce();
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            FAKE.store(0, Ordering::Relaxed);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn real_tray() -> Option<HWND> {
    let h = REAL.load(Ordering::Relaxed);
    if h != 0 && unsafe { IsWindow(Some(HWND(h as *mut _))).as_bool() } {
        return Some(HWND(h as *mut _));
    }
    let found = explorer_tray();
    REAL.store(found.map(|h| h.0 as isize).unwrap_or(0), Ordering::Relaxed);
    found
}

/// Explorer restarted (new taskbar window) or someone re-announced the
/// taskbar. On a restart the old icons are gone, Explorer's new window may sit
/// above ours, and apps re-register straight with it: take the top spot back
/// and ask them once more so they come through ABRA.
unsafe fn on_taskbar_created(hwnd: HWND) {
    let before = REAL.load(Ordering::Relaxed);
    let now = explorer_tray().map(|h| h.0 as isize).unwrap_or(0);
    if now == before {
        return;
    }
    REAL.store(now, Ordering::Relaxed);
    if let Some(m) = lock(&MODEL).as_mut() {
        m.clear();
    }
    forget_gone();
    changed();
    raise(hwnd);
    SetTimer(Some(hwnd), T_REBROADCAST, 1500, None);
    crate::log::line("tray", &format!("Explorer baru {now:#x}; ikon didaftarkan ulang"));
}

/// Makes sure `FindWindow` still returns ABRA's window. Explorer raises its
/// own taskbar again from time to time; the check runs every 500 ms (and after
/// every appbar message), so only an icon registered in that short gap can
/// slip past ABRA. The apps are not asked to register again here: each
/// re-announce makes many of them delete and re-add their icons, which
/// shuffles the Rail under the cursor.
unsafe fn keep_top(hwnd: HWND, why: &str) {
    let first = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).ok();
    if first == Some(hwnd) {
        return;
    }
    crate::log::line("tray", &format!("jendela palsu tertutup Explorer ({why}); dinaikkan lagi"));
    raise(hwnd);
    // Lost right after an announcement: some re-registrations went to
    // Explorer. Announce again, at most twice per start.
    let recent = lock(&ANNOUNCED).is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(5));
    if recent && RETRIES.fetch_add(1, Ordering::Relaxed) < 2 {
        SetTimer(Some(hwnd), T_REBROADCAST, 700, None);
    }
}

unsafe fn check(hwnd: HWND) {
    let _ = real_tray();
    keep_top(hwnd, "periksa");
    let pruned = lock(&MODEL).as_mut().map(|m| m.prune(|h| IsWindow(Some(wide(h))).as_bool())).unwrap_or(false);
    if pruned {
        forget_gone();
        changed();
    }
}

/// Drops the cached owner of every icon that is no longer in the model.
fn forget_gone() {
    // Copied out first: `EXES` and `MODEL` are never held together.
    let live: HashSet<Key> = lock(&MODEL).as_ref().map(|m| m.entries.iter().map(|e| e.key).collect()).unwrap_or_default();
    if let Some(exes) = lock(&EXES).as_mut() {
        exes.retain(|k, _| live.contains(k));
    }
}

fn forward(real: Option<HWND>, wp: WPARAM, lp: LPARAM) -> Option<isize> {
    let real = real?;
    let mut out = 0usize;
    let ok = unsafe { SendMessageTimeoutW(real, WM_COPYDATA, wp, lp, SMTO_ABORTIFHUNG, FORWARD_MS, Some(&mut out)) };
    if ok.0 == 0 {
        crate::log::line("tray", "Explorer tidak menjawab WM_COPYDATA");
        return Some(0);
    }
    Some(out as isize)
}

unsafe fn copydata(hwnd: HWND, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let cds = lp.0 as *const COPYDATASTRUCT;
    if cds.is_null() {
        return LRESULT(0);
    }
    let cds = &*cds;
    let real = real_tray();
    let mut result = forward(real, wp, lp);
    if cds.dwData != model::COPYDATA_NOTIFY || cds.lpData.is_null() || cds.cbData == 0 {
        if cds.dwData == model::COPYDATA_APPBAR {
            keep_top(hwnd, "appbar");
        }
        return LRESULT(result.unwrap_or(0));
    }
    let bytes = std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize);
    let Some(n) = model::parse(bytes) else { return LRESULT(result.unwrap_or(0)) };
    if n.message == model::NIM_ADD && result == Some(0) {
        if let Some(again) = model::with_message(bytes, model::NIM_MODIFY) {
            let c2 = COPYDATASTRUCT { dwData: cds.dwData, cbData: again.len() as u32, lpData: again.as_ptr() as *mut _ };
            result = forward(real, wp, LPARAM(&c2 as *const COPYDATASTRUCT as isize));
        }
    }
    // An app whose callback window is message-only never hears
    // `TaskbarCreated`, so ABRA first meets its icon through a MODIFY without
    // `NIF_MESSAGE` and cannot click it. Explorer already got the update; tell
    // the app (once) that the MODIFY failed so it re-adds the icon with
    // everything, the usual "MODIFY failed, so ADD" pattern.
    let unknown = lock(&MODEL).as_ref().map(|m| m.get(n.key()).is_none()).unwrap_or(true);
    let fail_once = n.message == model::NIM_MODIFY
        && unknown
        && !n.has(model::NIF_MESSAGE)
        && pid_of(wide(n.hwnd)) != std::process::id()
        && lock(&FAILED).get_or_insert_with(HashSet::new).insert(n.key());
    record(&n, result, fail_once);
    keep_top(hwnd, "notify");
    if fail_once {
        return LRESULT(0);
    }
    LRESULT(result.unwrap_or(1))
}

unsafe fn record(n: &model::Notify, result: Option<isize>, failed: bool) {
    let owner = wide(n.hwnd);
    let pid = pid_of(owner);
    if pid == std::process::id() {
        return;
    }
    let key = n.key();
    let exe = {
        let mut exes = lock(&EXES);
        let map = exes.get_or_insert_with(HashMap::new);
        // The process is compared too: a handle can be reused before the next
        // check notices that its first owner is gone.
        if pid != 0 && map.get(&key).is_none_or(|(owner, _)| *owner != pid) {
            map.remove(&key);
            if let Some(p) = exe_path(pid) {
                map.insert(key, (pid, p));
            }
        }
        map.get(&key).map(|(_, p)| p.clone()).unwrap_or_default()
    };
    let px = ICON_PX.load(Ordering::Relaxed) as i32;
    let mut image = None;
    let mut how = "-";
    if n.has(model::NIF_ICON) && n.icon != 0 {
        image = capture(HICON(n.icon as i32 as isize as *mut _), px);
        how = if image.is_some() { "ok" } else { "gagal" };
    }
    let (did, missing) = {
        let mut m = lock(&MODEL);
        let m = m.get_or_insert_with(Model::default);
        let did = m.apply(n, image);
        let missing = m.get(key).is_some_and(|e| e.image.is_none() && n.message != model::NIM_DELETE);
        (did, missing)
    };
    if n.message == model::NIM_DELETE {
        if let Some(exes) = lock(&EXES).as_mut() {
            exes.remove(&key);
        }
    }
    // One unreadable icon handle must not hide the app for good: fall back to
    // the exe's own icon.
    let mut fallback = false;
    if missing && !exe.is_empty() {
        if let Some(b) = crate::icons::load(&exe, px) {
            fallback = lock(&MODEL).as_mut().is_some_and(|m| m.set_image(key, b));
        }
    }
    let count = {
        let mut l = lock(&LOGGED);
        let c = l.get_or_insert_with(HashMap::new).entry(key).or_insert(0);
        *c = c.saturating_add(1);
        *c
    };
    if count <= LOG_PER_KEY {
        let name = std::path::Path::new(&exe).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "?".into());
        let hidden = n.has(model::NIF_STATE) && n.state_mask & model::NIS_HIDDEN != 0 && n.state & model::NIS_HIDDEN != 0;
        crate::log::line(
            "tray",
            &format!(
                "{name} msg={} flags={:#x} id={} hwnd={:#x} induk={} ikon={how} cadangan={fallback} sembunyi={hidden} hasil={result:?} gagal1x={failed}",
                n.message, n.flags, n.uid, n.hwnd, parent_class(owner)
            ),
        );
    }
    if did || fallback {
        changed();
    }
}

/// Draws an icon handle into premultiplied BGRA. Icons without an alpha
/// channel get it from their mask.
unsafe fn capture(icon: HICON, px: i32) -> Option<Bitmap> {
    let dc = CreateCompatibleDC(None);
    if dc.is_invalid() {
        return None;
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: px,
            biHeight: -px,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let len = (px * px * 4) as usize;
    let draw = |flags: DI_FLAGS, fill: u8| -> Option<Vec<u8>> {
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        if bits.is_null() {
            let _ = DeleteObject(HGDIOBJ(bmp.0));
            return None;
        }
        std::ptr::write_bytes(bits as *mut u8, fill, len);
        let old = SelectObject(dc, HGDIOBJ(bmp.0));
        let ok = DrawIconEx(dc, 0, 0, icon, px, px, 0, None, flags).is_ok();
        let _ = GdiFlush();
        let out = ok.then(|| std::slice::from_raw_parts(bits as *const u8, len).to_vec());
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        out
    };
    let mut data = draw(DI_NORMAL, 0);
    if let Some(d) = data.as_mut() {
        if d.chunks_exact(4).all(|p| p[3] == 0) {
            if let Some(mask) = draw(DI_MASK, 0xFF) {
                for (p, m) in d.chunks_exact_mut(4).zip(mask.chunks_exact(4)) {
                    if m[0] == 0 {
                        p[3] = 255;
                    } else {
                        p.copy_from_slice(&[0, 0, 0, 0]);
                    }
                }
            }
        }
    }
    let _ = DeleteDC(dc);
    data.filter(|d| d.chunks_exact(4).any(|p| p[3] != 0)).map(|bgra| Bitmap { w: px as u32, h: px as u32, bgra })
}

/// Sends one mouse event on an icon to its app, like the taskbar does.
pub fn click(key: Key, button: Button, phase: Phase) -> bool {
    let target = {
        let m = lock(&MODEL);
        m.as_ref().and_then(|m| m.get(key)).and_then(|e| Some((e.hwnd, e.uid, e.callback?, e.version)))
    };
    let Some((hwnd, uid, callback, version)) = target else { return false };
    let h = wide(hwnd);
    unsafe {
        if !IsWindow(Some(h)).as_bool() {
            return false;
        }
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let pid = pid_of(h);
        if pid != 0 {
            let _ = AllowSetForegroundWindow(pid);
        }
        for (wp, lp) in model::callback_params(version, uid, button, phase, (pt.x, pt.y)) {
            if let Err(e) = PostMessageW(Some(h), callback, WPARAM(wp), LPARAM(lp)) {
                crate::log::line("tray", &format!("klik ke {hwnd:#x} gagal (UIPI/aplikasi admin?): {e}"));
                return false;
            }
        }
    }
    true
}
