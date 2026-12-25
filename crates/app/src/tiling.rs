use crate::dock::menu::Item;
use crate::prefs;
use nacre_core::display::Area;
use nacre_core::lights::{self, Tile};
use nacre_core::palette::{self, Plan};
use nacre_core::symbols::Sym;
use nacre_platform::log;
use nacre_platform::monitors;
use nacre_platform::wins::{enumerate, snapshot};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_MENU};
use windows::Win32::UI::WindowsAndMessaging::*;

const FULL: usize = 90;
const SPLIT_LEFT: usize = 91;
const SPLIT_RIGHT: usize = 92;
const FIRST_PLAN: usize = 100;
const GAP: f32 = 8.0;

pub fn menu() -> Vec<Item> {
    let more = unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } < 0;
    let row = |plans: [Plan; 4]| Item::palette(plans.iter().map(|p| (FIRST_PLAN + p.index(), *p)).collect());
    let [moves, fills] = palette::plans(more);
    let full = vec![
        Item::action(FULL, prefs::tr("Seluruh Layar"), true).with_sym(Some(Sym::Expand)),
        Item::action(SPLIT_LEFT, prefs::tr("Kiri Layar"), true).with_sym(Some(Sym::TileLeft)),
        Item::action(SPLIT_RIGHT, prefs::tr("Kanan Layar"), true).with_sym(Some(Sym::TileRight)),
    ];
    vec![
        Item::heading(prefs::tr("Pindahkan & Ubah Ukuran")),
        row(moves),
        Item::separator(),
        Item::heading(prefs::tr("Isi & Atur")),
        row(fills),
        Item::separator(),
        Item::action(0, prefs::tr("Mode Layar Penuh"), true).with_sub(full),
    ]
}

pub fn pick(own: isize, id: usize) -> bool {
    match id {
        FULL => unsafe {
            let _ = ShowWindow(HWND(own as *mut _), SW_MAXIMIZE);
        },
        SPLIT_LEFT => arrange(own, Plan::Halves),
        SPLIT_RIGHT => arrange(own, Plan::HalvesFlipped),
        _ => match id.checked_sub(FIRST_PLAN).and_then(Plan::from_index) {
            Some(plan) => arrange(own, plan),
            None => return false,
        },
    }
    true
}

fn arrange(own: isize, plan: Plan) {
    let Some((x, y, w, h)) = snapshot::frame_rect(own) else { return };
    let mon = monitors::at(x + w / 2, y + h / 2);
    let slots = plan.slots();
    let mut wins = vec![own];
    if slots.len() > 1 {
        wins.extend(neighbours(own, mon.area));
    }
    for (hwnd, tile) in wins.into_iter().zip(slots) {
        tile_window(hwnd, *tile, mon.work);
    }
}

fn neighbours(own: isize, area: Area) -> Vec<isize> {
    enumerate::list(std::process::id())
        .into_iter()
        .map(|w| w.hwnd)
        .filter(|h| *h != own)
        .filter(|h| {
            let t = HWND(*h as *mut _);
            let resizable = unsafe {
                !IsIconic(t).as_bool() && !IsHungAppWindow(t).as_bool() && GetWindowLongW(t, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0
            };
            resizable && snapshot::frame_rect(*h).is_some_and(|(x, y, w, h)| area.contains(x + w / 2, y + h / 2))
        })
        .collect()
}

fn tile_window(hwnd: isize, tile: Tile, work: Area) {
    let t = HWND(hwnd as *mut _);
    unsafe {
        if IsZoomed(t).as_bool() {
            let _ = ShowWindow(t, SW_SHOWNOACTIVATE);
        }
    }
    let Some((fx, fy, fw, fh)) = snapshot::frame_rect(hwnd) else { return };
    let mut win = RECT::default();
    if unsafe { GetWindowRect(t, &mut win) }.is_err() {
        return;
    }
    let scale = unsafe { GetDpiForWindow(t) }.max(96) as f32 / 96.0;
    let (x, y, w, h) = lights::tile_rect(tile, (work.x, work.y, work.w, work.h), (GAP * scale) as i32, (fw, fh));
    let (ml, mt) = (fx - win.left, fy - win.top);
    let (mr, mb) = (win.right - (fx + fw), win.bottom - (fy + fh));
    unsafe {
        let _ = SetWindowPos(t, None, x - ml, y - mt, w + ml + mr, h + mt + mb, SWP_NOZORDER | SWP_NOACTIVATE);
    }
    log::line("lights", &format!("tile {tile:?} hwnd={hwnd} -> ({x},{y},{w},{h})"));
}
