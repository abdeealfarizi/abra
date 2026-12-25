mod acts;
mod bar;
mod catch;
mod drag;
mod foot;
mod ink;
mod input;
mod io;
pub mod quick;
mod scope;
mod shade;
mod side;
mod views;
mod window;

use crate::prefs;
use nacre_core::finder::door::{asked, revealed, Ask};
use nacre_core::finder::trail;
use nacre_platform::files::{self, Known};
use nacre_platform::wins::{focus, names, tracker};
use nacre_platform::{keys, launch, log};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use windows::core::w;
use windows::UI::Composition::Compositor;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_OPEN: u32 = WM_APP + 1;
const WM_TELL: u32 = WM_APP + 2;
const VK_E: u32 = 0x45;
const VK_NOTHING: u16 = 0xE8;

enum Order {
    Show(String, Option<String>),
    Front,
}

thread_local! {
    static COMP: RefCell<Option<Compositor>> = const { RefCell::new(None) };
}

static QUEUE: std::sync::Mutex<Vec<Order>> = std::sync::Mutex::new(Vec::new());
static CTL: AtomicIsize = AtomicIsize::new(0);
static ON: AtomicBool = AtomicBool::new(false);
static GUARD: AtomicBool = AtomicBool::new(false);
static SWALLOWED: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_OPEN => {
            let all: Vec<_> = QUEUE.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect();
            for order in all {
                match order {
                    Order::Show(place, pick) => show(&place, pick),
                    Order::Front => front(),
                }
            }
            LRESULT(0)
        }
        WM_TELL => {
            tracker::tell(wp.0 as u32, lp.0);
            LRESULT(0)
        }
        prefs::WM_PREFS => {
            sync();
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn sync() {
    let on = prefs::get().finder;
    ON.store(on, Relaxed);
    GUARD.store(on && std::env::var_os("NACRE_KEEP_EXPLORER").is_none(), Relaxed);
    names::call_explorer_finder(on);
}

pub fn prepare() {
    sync();
}

pub fn init(comp: &Compositor) -> windows_core::Result<()> {
    COMP.with(|c| *c.borrow_mut() = Some(comp.clone()));
    let hwnd = unsafe {
        let hi = windows::Win32::System::LibraryLoader::GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: w!("AbraFinderCtl"), ..Default::default() });
        CreateWindowExW(WINDOW_EX_STYLE(0), w!("AbraFinderCtl"), w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi), None)?
    };
    CTL.store(hwnd.0 as isize, Relaxed);
    prefs::listen(hwnd);
    sync();
    launch::divert(take);
    catch::init();
    if let Ok(place) = std::env::var("NACRE_TEST_FINDER") {
        open(if place.is_empty() { None } else { Some(place) });
    }
    Ok(())
}

fn post(msg: u32, wp: usize, lp: isize) {
    let h = CTL.load(Relaxed);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), msg, WPARAM(wp), LPARAM(lp));
        }
    }
}

fn order(o: Order) {
    QUEUE.lock().unwrap_or_else(|e| e.into_inner()).push(o);
    post(WM_OPEN, 0, 0);
}

fn tell(event: u32, hwnd: HWND) {
    post(WM_TELL, event as usize, hwnd.0 as isize);
}

fn home() -> String {
    files::known(Known::Home).unwrap_or_else(|| nacre_core::finder::COMPUTER.to_string())
}

fn is_folder(path: &str) -> bool {
    std::path::Path::new(path).is_dir()
}

fn serve(ask: Ask) {
    match ask {
        Ask::Front => order(Order::Front),
        Ask::Place(p) => order(Order::Show(p, None)),
        Ask::Reveal(p) => reveal(&p),
    }
}

fn take(file: &str, params: &str) -> bool {
    if !ON.load(Relaxed) {
        return false;
    }
    let ask = if params.is_empty() { asked(file, &is_folder) } else { revealed(file, params) };
    let found = ask.is_some();
    if let Some(a) = ask {
        serve(a);
    }
    found
}

pub fn another(path: &str) -> bool {
    let mine = ON.load(Relaxed) && matches!(asked(path, &|_| false), Some(Ask::Front));
    if mine {
        open(None);
    }
    mine
}

pub fn key(vk: u32, down: bool) -> bool {
    if vk != VK_E {
        return false;
    }
    if !down {
        return SWALLOWED.swap(false, Relaxed);
    }
    if SWALLOWED.load(Relaxed) {
        return true;
    }
    let held = |k: u16| unsafe { GetAsyncKeyState(k as i32) } < 0;
    let win = held(VK_LWIN.0) || held(VK_RWIN.0);
    if !win || !GUARD.load(Relaxed) || [VK_CONTROL.0, VK_MENU.0, VK_SHIFT.0].into_iter().any(held) {
        return false;
    }
    SWALLOWED.store(true, Relaxed);
    keys::chord(&[VK_NOTHING]);
    open(None);
    true
}

pub fn open(place: Option<String>) {
    order(Order::Show(place.unwrap_or_else(home), None));
}

pub fn reveal(path: &str) {
    order(match trail::parent(path) {
        Some(folder) => Order::Show(folder, Some(path.to_string())),
        None => Order::Show(path.to_string(), None),
    });
}

fn front() {
    let newest = window::handles().into_iter().map(|h| h.0 as isize).max_by_key(|h| tracker::recent(*h));
    match newest {
        Some(h) => {
            focus::force_foreground(h);
        }
        None => show(&home(), None),
    }
}

fn show(place: &str, pick: Option<String>) {
    let Some(comp) = COMP.with(|c| c.borrow().clone()) else { return };
    match window::create(&comp, place, pick) {
        Ok(_) => log::line("finder", "jendela dibuka"),
        Err(e) => log::line("finder", &format!("jendela gagal: {e}")),
    }
}
