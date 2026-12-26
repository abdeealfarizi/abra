mod board;
mod pane;
mod spaces;

use crate::{motion, prefs};
use board::{Board, Window};
use nacre_core::display::Area;
use nacre_core::mission::{bin_moves, Run, Spot};
use nacre_platform::beat::Beat;
use nacre_platform::wins::{enumerate, focus, park, snapshot, tracker};
use nacre_platform::{keys, log, monitors, vdesk};
pub(crate) use spaces::outline;
use spaces::{Desks, Guest};
use std::cell::RefCell;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_CONTROL, MOD_NOREPEAT, VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_F4, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Compositor;

const HOTKEYS: [(i32, VIRTUAL_KEY, &str); 2] = [(0xAB03, VK_UP, "Ctrl+Atas"), (0xAB04, VK_DOWN, "Ctrl+Bawah")];
const WM_LEFT: u32 = WM_APP + 90;
const WM_FRAME: u32 = WM_APP + 91;
const DESK_STEP: Duration = Duration::from_millis(140);
const KEY_D: u16 = 0x44;

enum After {
    Nothing,
    Go(i32),
    Add,
    Bin(i32, i32),
}

struct Show {
    boards: Vec<Board>,
    main: usize,
    here: usize,
    run: Run,
    since: Instant,
    beat: Option<Beat>,
    leaving: Option<After>,
}

struct Ctl {
    hwnd: HWND,
    comp: Compositor,
}

thread_local! {
    static SHOW: RefCell<Option<Show>> = const { RefCell::new(None) };
    static CTL: RefCell<Option<Ctl>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Show) -> R) -> Option<R> {
    SHOW.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

pub fn init(comp: &Compositor) -> windows_core::Result<()> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("AbraMissionCtl");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(ctl_proc), hInstance: hi, lpszClassName: class, ..Default::default() });
        let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), class, w!("abra-mc-ctl"), WS_POPUP, 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi), None)?;
        for (id, vk, name) in HOTKEYS {
            if RegisterHotKey(Some(hwnd), id, MOD_CONTROL | MOD_NOREPEAT, vk.0 as u32).is_err() {
                log::line("mission", &format!("{name} dipakai program lain; hot key tidak aktif"));
            }
        }
        CTL.with(|c| *c.borrow_mut() = Some(Ctl { hwnd, comp: comp.clone() }));
    }
    Ok(())
}

pub fn shutdown() {
    CTL.with(|c| {
        if let Some(ctl) = c.borrow().as_ref() {
            for (id, _, _) in HOTKEYS {
                unsafe {
                    let _ = UnregisterHotKey(Some(ctl.hwnd), id);
                }
            }
        }
    });
}

pub fn is_open() -> bool {
    SHOW.with(|c| c.try_borrow().map_or(true, |b| b.is_some()))
}

pub fn toggle() {
    flip(None);
}

pub fn show_app(path: &str) {
    flip(Some(path.to_string()));
}

fn front_app() -> Option<String> {
    let front = tracker::external_foreground();
    enumerate::list(std::process::id()).into_iter().find(|w| w.hwnd == front).map(|w| w.path)
}

fn flip(subject: Option<String>) {
    let turned = with(|s| {
        let back = s.leaving.is_none();
        if back {
            s.leave(After::Nothing);
        } else {
            s.leaving = None;
            s.head(1.0);
        }
    });
    if turned.is_some() {
        return;
    }
    let Some(comp) = CTL.with(|c| c.borrow().as_ref().map(|c| c.comp.clone())) else { return };
    match Show::open(&comp, subject) {
        Ok(show) => SHOW.with(|c| *c.borrow_mut() = Some(show)),
        Err(e) => return log::line("mission", &format!("gagal: {e}")),
    }
    crate::dock::hold(true);
    let main = with(|s| {
        s.pose();
        s.boards.iter().for_each(Board::show);
        s.head(1.0);
        s.boards.get(s.main).map(|b| b.front.id())
    });
    if let Some(h) = main.flatten() {
        focus::force_foreground(h);
    }
    crate::topmost::raise_all();
}

pub fn on_stage(title: &str) -> bool {
    std::env::var("NACRE_TEST_MISSION").map_or(true, |cast| title.starts_with(&cast))
}

fn survey(subject: Option<&str>) -> Vec<Window> {
    let wins = enumerate::list(std::process::id());
    let wanted = |path: &str| subject.is_none_or(|s| s.eq_ignore_ascii_case(path));
    let mut out = Vec::new();
    for w in wins.into_iter().filter(|w| !focus::is_minimized(w.hwnd) && wanted(&w.path) && on_stage(&w.title)) {
        let Some((x, y, wide, tall)) = snapshot::frame_rect(w.hwnd) else { continue };
        let title = if w.title.is_empty() { w.name } else { w.title };
        out.push(Window { hwnd: w.hwnd, path: w.path, title, frame: Area::new(x, y, wide, tall) });
    }
    out
}

fn residents(here: usize, near: &[Window]) -> Vec<Guest> {
    let mut out: Vec<Guest> = near.iter().rev().map(|w| Guest { hwnd: w.hwnd, frame: w.frame, desk: here }).collect();
    let Some(seats) = vdesk::Seats::open() else { return out };
    for w in enumerate::list_away(std::process::id()).into_iter().rev().filter(|w| !focus::is_minimized(w.hwnd) && on_stage(&w.title)) {
        if let (Some(desk), Some((x, y, wide, tall))) = (seats.of(w.hwnd), snapshot::frame_rect(w.hwnd)) {
            out.push(Guest { hwnd: w.hwnd, frame: Area::new(x, y, wide, tall), desk });
        }
    }
    out
}

impl Show {
    fn open(comp: &Compositor, subject: Option<String>) -> windows_core::Result<Show> {
        let mons = monitors::list();
        let windows = survey(subject.as_deref());
        let (names, here) = vdesk::list();
        let guests = if subject.is_none() { residents(here, &windows) } else { Vec::new() };
        let main_seat = mons.iter().position(|m| m.primary).unwrap_or(0);
        let mut seats: Vec<Vec<Window>> = mons.iter().map(|_| Vec::new()).collect();
        for w in windows {
            let (cx, cy) = (w.frame.x + w.frame.w / 2, w.frame.y + w.frame.h / 2);
            let at = mons.iter().position(|m| m.area.contains(cx, cy)).unwrap_or(main_seat);
            if let Some(seat) = seats.get_mut(at) {
                seat.push(w);
            }
        }
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
        }
        let main = mons.iter().position(|m| m.area.contains(p.x, p.y)).unwrap_or(main_seat);
        let dock = crate::dock::card_area();
        let mut boards = Vec::new();
        for (i, (m, seat)) in mons.iter().zip(seats).enumerate() {
            let desks = subject.is_none().then_some(Desks { names: &names, here, guests: &guests });
            let floor = dock.filter(|d| m.area.contains((d.0 + d.2) / 2, d.1)).map(|d| d.1);
            boards.push(Board::new(comp, Some(proc), m, seat, desks, i == main, floor)?);
        }
        Ok(Show { boards, main, here, run: Run::still(0.0), since: Instant::now(), beat: None, leaving: None })
    }

    fn head(&mut self, to: f32) {
        let ms = if prefs::get().reduce_motion { 0.0 } else { motion::MISSION_MS as f32 };
        self.run = Run::new(self.run.at(self.age()), to, ms);
        self.since = Instant::now();
        self.wake();
    }

    fn wake(&mut self) {
        if self.beat.is_none() {
            self.beat = self.boards.get(self.main).map(|b| Beat::start(b.front.id(), WM_FRAME));
        }
    }

    fn age(&self) -> f32 {
        self.since.elapsed().as_secs_f32() * 1000.0
    }

    fn pose(&mut self) {
        let k = self.run.at(self.age());
        for b in &mut self.boards {
            b.pose(k);
        }
    }

    fn frame(&mut self) -> bool {
        if let Some(b) = &self.beat {
            b.heard();
        }
        let done = self.run.done(self.age()) && self.boards.iter().all(Board::calm);
        self.pose();
        if done {
            self.beat = None;
        }
        done && self.leaving.is_some()
    }

    fn leave(&mut self, after: After) {
        self.leaving = Some(after);
        self.boards.iter_mut().for_each(Board::leave);
        self.head(0.0);
    }

    fn board(&self, hwnd: HWND) -> Option<usize> {
        self.boards.iter().position(|b| b.front.hwnd == hwnd)
    }

    fn take(&mut self, board: usize, tile: usize) -> Option<(isize, String)> {
        let chosen = self.boards.get_mut(board)?.pick(tile)?;
        self.leave(After::Nothing);
        Some(chosen)
    }

    fn click(&mut self, board: usize, x: f32, y: f32) -> Option<(isize, String)> {
        let b = self.boards.get(board)?;
        if let Some(spot) = b.spot_at(x, y) {
            let here = self.here;
            self.leave(match spot {
                Spot::Space(i) => After::Go(i as i32 - here as i32),
                Spot::Plus => After::Add,
                Spot::Bin(i) => {
                    let (there, back) = bin_moves(i, here);
                    After::Bin(there, back)
                }
            });
            return None;
        }
        match b.window_at(x, y) {
            Some(i) => self.take(board, i),
            None => {
                self.leave(After::Nothing);
                None
            }
        }
    }
}

fn bring(chosen: Option<(isize, String)>) {
    let Some((hwnd, path)) = chosen else { return };
    if prefs::get().stage && park::is_parked(hwnd) {
        crate::stage::bring_app(&path);
    } else {
        focus::activate(hwnd, 0);
    }
}

fn step(delta: i32) {
    for _ in 0..delta.abs() {
        keys::chord(&[keys::WIN, keys::CTRL, if delta > 0 { VK_RIGHT.0 } else { VK_LEFT.0 }]);
        std::thread::sleep(DESK_STEP);
    }
}

fn finish() {
    let Some(mut show) = SHOW.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.take())) else { return };
    let after = show.leaving.take().unwrap_or(After::Nothing);
    drop(show);
    crate::dock::hold(false);
    nacre_platform::sys::trim_later(5000);
    std::thread::spawn(move || match after {
        After::Nothing => {}
        After::Go(delta) => step(delta),
        After::Add => keys::chord(&[keys::WIN, keys::CTRL, KEY_D]),
        After::Bin(there, back) => {
            step(there);
            keys::chord(&[keys::WIN, keys::CTRL, VK_F4.0]);
            std::thread::sleep(DESK_STEP);
            step(back);
        }
    });
}

unsafe extern "system" fn ctl_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY if wp.0 as i32 == HOTKEYS[0].0 => toggle(),
        WM_HOTKEY => {
            let open = is_open();
            match front_app() {
                Some(path) if !open => show_app(&path),
                _ if open => toggle(),
                _ => {}
            }
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

fn press(vk: u16) -> bool {
    let walk = |dx, dy| {
        with(|s| {
            let main = s.main;
            if let Some(b) = s.boards.get_mut(main) {
                b.walk(dx, dy);
            }
        });
    };
    match VIRTUAL_KEY(vk) {
        VK_ESCAPE => {
            with(|s| s.leave(After::Nothing));
        }
        VK_LEFT => walk(-1, 0),
        VK_RIGHT => walk(1, 0),
        VK_UP => walk(0, -1),
        VK_DOWN => walk(0, 1),
        VK_RETURN => {
            let chosen = with(|s| {
                let main = s.main;
                s.boards.get(main).and_then(|b| b.hover).and_then(|i| s.take(main, i))
            });
            bring(chosen.flatten());
        }
        _ => return false,
    }
    true
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
    match msg {
        WM_FRAME => {
            if with(|s| s.frame()) == Some(true) {
                finish();
            }
        }
        WM_MOUSEMOVE => {
            with(|s| {
                if s.leaving.is_some() {
                    return;
                }
                let at = s.board(hwnd);
                let mut stirred = false;
                for (i, b) in s.boards.iter_mut().enumerate() {
                    if Some(i) == at {
                        stirred = b.point(x, y);
                    } else {
                        b.leave();
                    }
                }
                if stirred {
                    s.wake();
                }
            });
        }
        WM_LBUTTONUP => {
            let chosen = with(|s| {
                let at = s.board(hwnd).filter(|_| s.leaving.is_none())?;
                s.click(at, x, y)
            });
            bring(chosen.flatten());
        }
        WM_KEYDOWN if press(wp.0 as u16) => {}
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ACTIVATE => {
            if wp.0 & 0xFFFF == 0 {
                let _ = PostMessageW(Some(hwnd), WM_LEFT, WPARAM(0), LPARAM(0));
            }
        }
        WM_LEFT => {
            with(|s| {
                if s.leaving.is_none() {
                    s.leave(After::Nothing);
                }
            });
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}
