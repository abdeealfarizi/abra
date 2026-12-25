mod apps;
mod panel;

use crate::prefs;
use apps::App;
use nacre_core::switcher::{after_removal, key, step, Key};
use nacre_platform::hookthread::{HookThread, Kind};
use nacre_platform::{keys, log};
pub use panel::dress;
use panel::{Art, Panel};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::w;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Compositor;

const WM_BEGIN: u32 = WM_APP + 120;
const WM_PRESS: u32 = WM_APP + 121;
const WM_TAKE: u32 = WM_APP + 122;
const WM_ART: u32 = WM_APP + 123;
const T_SHOW: usize = 1;
const T_LIVE: usize = 2;
const T_GONE: usize = 3;
const SHOW_DELAY_MS: u32 = 120;
const LIVE_MS: u32 = 150;
const SHIFTED: usize = 1 << 16;
const UNUSED_KEY: u16 = 0xE8;
const MODIFIERS: [u16; 11] = [VK_SHIFT.0, VK_CONTROL.0, VK_MENU.0, VK_LSHIFT.0, VK_RSHIFT.0, VK_LCONTROL.0, VK_RCONTROL.0, VK_LMENU.0, VK_RMENU.0, VK_LWIN.0, VK_RWIN.0];

static HOOK: Mutex<Option<HookThread>> = Mutex::new(None);
static OPEN: AtomicBool = AtomicBool::new(false);
static TARGET: AtomicIsize = AtomicIsize::new(0);
static LAST_DOWN: AtomicU32 = AtomicU32::new(0);

struct Session {
    apps: Vec<App>,
    at: usize,
    panel: Option<Panel>,
    pointer: (i32, i32),
}

struct Ctl {
    hwnd: HWND,
    comp: Compositor,
    art: Art,
    session: Option<Session>,
    leaving: Option<Panel>,
}

thread_local! {
    static CTL: RefCell<Option<Ctl>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Ctl) -> R) -> Option<R> {
    CTL.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

pub fn init(comp: &Compositor) -> windows_core::Result<()> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("AbraSwitcherCtl");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(ctl_proc), hInstance: hi, lpszClassName: class, ..Default::default() });
        let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), class, w!("abra-switcher"), WS_POPUP, 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi), None)?;
        TARGET.store(hwnd.0 as isize, Relaxed);
        CTL.with(|c| *c.borrow_mut() = Some(Ctl { hwnd, comp: comp.clone(), art: Art::default(), session: None, leaving: None }));
        prefs::listen(hwnd);
    }
    sync();
    Ok(())
}

pub fn shutdown() {
    uninstall();
}

fn sync() {
    if prefs::get().switcher {
        install();
    } else {
        uninstall();
        with(|c| c.end());
    }
    with(|c| c.art.forget());
}

fn install() {
    let mut g = HOOK.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        *g = HookThread::start(Kind::Keyboard, Some(ll_proc));
    }
}

fn uninstall() {
    let h = HOOK.lock().unwrap_or_else(|e| e.into_inner()).take();
    drop(h);
    OPEN.store(false, Relaxed);
}

fn down(vk: u16) -> bool {
    unsafe { GetAsyncKeyState(vk as i32) < 0 }
}

fn intercept(k: &KBDLLHOOKSTRUCT, msg: u32) -> bool {
    let target = TARGET.load(Relaxed);
    if target == 0 {
        return false;
    }
    let vk = k.vkCode as u16;
    let send = |msg: u32, wp: usize, lp: isize| unsafe {
        let _ = PostMessageW(Some(HWND(target as *mut _)), msg, WPARAM(wp), LPARAM(lp));
    };
    if msg == WM_KEYUP || msg == WM_SYSKEYUP {
        let _ = LAST_DOWN.compare_exchange(k.vkCode, 0, Relaxed, Relaxed);
        if (vk == VK_LMENU.0 || vk == VK_RMENU.0) && OPEN.swap(false, Relaxed) {
            send(WM_TAKE, 0, 0);
        }
        return false;
    }
    let held = LAST_DOWN.swap(k.vkCode, Relaxed) == k.vkCode;
    if MODIFIERS.contains(&vk) || vk == UNUSED_KEY {
        return false;
    }
    let shift = down(VK_SHIFT.0);
    if OPEN.load(Relaxed) {
        if key(vk, shift).is_some() {
            send(WM_PRESS, vk as usize | if shift { SHIFTED } else { 0 }, held as isize);
        }
        return true;
    }
    let alt = k.flags.0 & LLKHF_ALTDOWN.0 != 0;
    if vk != VK_TAB.0 || !alt || down(VK_CONTROL.0) || crate::gamemode::active() {
        return false;
    }
    OPEN.store(true, Relaxed);
    send(WM_BEGIN, shift as usize, 0);
    true
}

unsafe extern "system" fn ll_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 && intercept(&*(lp.0 as *const KBDLLHOOKSTRUCT), wp.0 as u32) {
        return LRESULT(1);
    }
    CallNextHookEx(None, code, wp, lp)
}

fn pointer() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

fn rehearsing() -> bool {
    std::env::var_os("NACRE_TEST_SWITCHER").is_some()
}

impl Ctl {
    fn timer(&self, id: usize, ms: u32) {
        unsafe {
            SetTimer(Some(self.hwnd), id, ms, None);
        }
    }

    fn still(&self, id: usize) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), id);
        }
    }

    fn begin(&mut self, back: bool) {
        if self.session.is_some() {
            return self.press(if back { Key::Back } else { Key::Next }, false);
        }
        let apps = apps::running();
        if apps.is_empty() {
            OPEN.store(false, Relaxed);
            return;
        }
        keys::chord(&[UNUSED_KEY]);
        let at = step(0, apps.len(), !back, false);
        self.session = Some(Session { apps, at, panel: None, pointer: pointer() });
        self.timer(T_SHOW, SHOW_DELAY_MS);
        self.timer(T_LIVE, LIVE_MS);
    }

    fn reveal(&mut self) {
        self.still(T_SHOW);
        let ctl = self.hwnd.0 as isize;
        let Some(s) = self.session.as_mut() else { return };
        if s.panel.is_some() {
            return;
        }
        let art = &mut self.art;
        let comp = &self.comp;
        let mut go = |s: &mut Session| -> windows_core::Result<Panel> {
            let mut p = Panel::new(comp, Some(panel_proc))?;
            p.fill(&s.apps, art, told(ctl))?;
            let title = s.apps.get(s.at).map_or("", |a| a.name.as_str());
            p.choose(s.at, title)?;
            p.show();
            Ok(p)
        };
        match go(s) {
            Ok(p) => {
                s.pointer = pointer();
                s.panel = Some(p);
            }
            Err(e) => log::line("switcher", &format!("gagal: {e}")),
        }
    }

    fn choose(&mut self, at: usize) {
        let Some(s) = self.session.as_mut() else { return };
        let Some(app) = s.apps.get(at) else { return };
        s.at = at;
        if let Some(p) = s.panel.as_mut() {
            let _ = p.choose(at, &app.name);
        }
    }

    fn press(&mut self, k: Key, held: bool) {
        let Some(s) = self.session.as_ref() else { return };
        let (at, len) = (s.at, s.apps.len());
        match k {
            Key::Next | Key::Back => self.choose(step(at, len, k == Key::Next, held)),
            Key::First => self.choose(0),
            Key::Last => self.choose(len.saturating_sub(1)),
            Key::Quit if !held => {
                if let Some(a) = s.apps.get(at) {
                    a.quit();
                }
            }
            Key::Hide if !held => {
                if let Some(a) = s.apps.get(at) {
                    a.hide();
                }
            }
            Key::Cancel => self.end(),
            Key::Quit | Key::Hide | Key::Windows | Key::Take => {}
        }
        if matches!(k, Key::Next | Key::Back) && !held {
            self.reveal();
        }
    }

    fn survey(&mut self) {
        let ctl = self.hwnd.0 as isize;
        let Some(s) = self.session.as_mut() else { return };
        let Some(gone) = s.apps.iter().position(|a| !a.alive()) else { return };
        s.apps.remove(gone);
        let Some(at) = after_removal(s.at, gone, s.apps.len()) else {
            return self.end();
        };
        s.at = at;
        if let Some(p) = s.panel.as_mut() {
            let _ = p.fill(&s.apps, &mut self.art, told(ctl));
            p.show();
        }
        self.choose(at);
    }

    fn painted(&mut self) {
        let Some(gfx) = nacre_ui::gfx::Gfx::shared(&self.comp).ok() else { return };
        if self.art.take(&gfx) {
            if let Some((p, s)) = self.session.as_ref().and_then(|s| s.panel.as_ref().map(|p| (p, s))) {
                let _ = p.paint(&s.apps, &self.art);
            }
        }
    }

    fn end(&mut self) {
        OPEN.store(false, Relaxed);
        self.still(T_SHOW);
        self.still(T_LIVE);
        let Some(panel) = self.session.take().and_then(|s| s.panel) else { return };
        let ms = panel.fade();
        self.leaving = Some(panel);
        self.timer(T_GONE, ms.max(1));
    }

    fn chosen(&mut self) -> Option<App> {
        let app = self.session.as_mut().and_then(|s| (s.at < s.apps.len()).then(|| s.apps.swap_remove(s.at)));
        self.end();
        app
    }

    fn hover(&mut self, x: i32, y: i32) {
        let now = pointer();
        let Some(s) = self.session.as_mut() else { return };
        if now == s.pointer {
            return;
        }
        s.pointer = now;
        let hit = s.panel.as_ref().and_then(|p| p.hit(x, y)).filter(|i| *i != s.at);
        if let Some(i) = hit {
            self.choose(i);
        }
    }
}

fn told(ctl: isize) -> impl Fn() + Send + 'static {
    move || unsafe {
        let _ = PostMessageW(Some(HWND(ctl as *mut _)), WM_ART, WPARAM(0), LPARAM(0));
    }
}

fn take() {
    if let Some(app) = with(|c| c.chosen()).flatten() {
        app.bring();
    }
}

fn show_windows() {
    if let Some(app) = with(|c| c.chosen()).flatten().filter(|a| a.quits()) {
        crate::mission::show_app(&app.path);
    }
}

unsafe extern "system" fn ctl_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        prefs::WM_PREFS => sync(),
        WM_BEGIN => {
            with(|c| c.begin(wp.0 != 0));
        }
        WM_PRESS => match key(wp.0 as u16, wp.0 & SHIFTED != 0) {
            Some(Key::Take) => take(),
            Some(Key::Windows) => show_windows(),
            Some(k) => {
                with(|c| c.press(k, lp.0 != 0));
            }
            None => {}
        },
        WM_TAKE => take(),
        WM_ART => {
            with(|c| c.painted());
        }
        WM_TIMER => match wp.0 {
            T_SHOW => {
                with(|c| c.reveal());
            }
            T_LIVE => {
                if !down(VK_MENU.0) && !rehearsing() {
                    take();
                } else {
                    with(|c| c.survey());
                }
            }
            T_GONE => {
                with(|c| {
                    c.still(T_GONE);
                    c.leaving = None;
                });
            }
            _ => {}
        },
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

unsafe extern "system" fn panel_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = ((lp.0 as i16) as i32, ((lp.0 >> 16) as i16) as i32);
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            with(|c| c.hover(x, y));
        }
        WM_LBUTTONUP => {
            let on_icon = with(|c| {
                let hit = c.session.as_ref().and_then(|s| s.panel.as_ref()).filter(|p| p.owns(hwnd)).and_then(|p| p.hit(x, y));
                if let Some(i) = hit {
                    c.choose(i);
                }
                hit.is_some()
            });
            if on_icon == Some(true) {
                take();
            }
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}
