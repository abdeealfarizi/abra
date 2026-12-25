use crate::dock::menu::{Item, Menu, MENU_CLOSE, MENU_PICK};
use crate::prefs::{self, tr};
use nacre_core::symbols::Sym;
use nacre_platform::desktopview::{self as view, SortBy};
use nacre_platform::{launch, log, monitors, screen};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::Tier;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, Ordering};
use windows::core::w;
use windows::UI::Composition::Compositor;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_OPEN: u32 = WM_APP + 172;
const IDLE: u8 = 0;
const HELD: u8 = 1;
const RELEASED: u8 = 2;

const NEW_FOLDER: usize = 1;
const GET_INFO: usize = 2;
const WALLPAPER: usize = 3;
const WIDGETS: usize = 4;
const CLEAN_UP: usize = 6;
const NATIVE: usize = 8;
const SORT_AT: usize = 20;
const SIZE_AT: usize = 40;
const SORTS: [(SortBy, &str); 4] = [(SortBy::Name, "Nama"), (SortBy::Kind, "Jenis"), (SortBy::Modified, "Tanggal Diubah"), (SortBy::Size, "Finder:Ukuran")];
const SIZES: [(i32, &str); 4] = [(32, "Kecil"), (48, "Sedang"), (72, "Besar"), (96, "Sangat besar")];

static CTL: AtomicIsize = AtomicIsize::new(0);
static ENABLED: AtomicBool = AtomicBool::new(false);
static STATE: AtomicU8 = AtomicU8::new(IDLE);

struct Desk {
    hwnd: HWND,
    comp: Compositor,
    gfx: Gfx,
    menu: Option<Menu>,
    menu_dpi: f32,
    at: POINT,
}

thread_local! {
    static DESK: RefCell<Option<Desk>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Desk) -> R) -> Option<R> {
    DESK.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

pub fn init(comp: &Compositor) -> windows_core::Result<()> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("AbraDesktopCtl");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: class, ..Default::default() });
        let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), class, w!("abra-desktop"), WS_POPUP, 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi), None)?;
        let gfx = Gfx::shared(comp)?;
        DESK.with(|c| *c.borrow_mut() = Some(Desk { hwnd, comp: comp.clone(), gfx, menu: None, menu_dpi: 0.0, at: POINT::default() }));
        CTL.store(hwnd.0 as isize, Ordering::Relaxed);
        ENABLED.store(prefs::get().desktop_menu, Ordering::Relaxed);
        prefs::listen(hwnd);
    }
    Ok(())
}

pub fn intercept(msg: u32, at: POINT, extra: usize) -> bool {
    if extra == view::REPLAY {
        return false;
    }
    if msg == WM_RBUTTONUP {
        return STATE.compare_exchange(HELD, RELEASED, Ordering::AcqRel, Ordering::Acquire).is_ok();
    }
    if msg != WM_RBUTTONDOWN || !ENABLED.load(Ordering::Relaxed) || crate::gamemode::active() || view::modifiers_down() || !view::is_desktop_at(at) {
        return false;
    }
    STATE.store(HELD, Ordering::Release);
    view::with_com(move || {
        if view::icon_at(at) {
            view::replay_down();
            if STATE.swap(IDLE, Ordering::AcqRel) == RELEASED {
                view::replay_up();
            }
            return;
        }
        let sorted = view::arranged_by().and_then(|by| SORTS.iter().position(|s| s.0 == by));
        let sized = view::icon_size().and_then(|px| SIZES.iter().position(|s| s.0 == px));
        let now = sorted.map_or(0, |i| i + 1) << 8 | sized.map_or(0, |i| i + 1);
        let packed = ((at.y as i16 as u16 as u32) << 16) | (at.x as i16 as u16 as u32);
        unsafe {
            let _ = PostMessageW(Some(HWND(CTL.load(Ordering::Relaxed) as *mut _)), WM_OPEN, WPARAM(now), LPARAM(packed as isize));
        }
    });
    true
}

fn main_items(now: usize) -> Vec<Item> {
    let (sorted, sized) = ((now >> 8 & 0xFF).checked_sub(1), (now & 0xFF).checked_sub(1));
    let sorts = SORTS.iter().enumerate().map(|(i, s)| Item::action(SORT_AT + i, tr(s.1), true).checked(sorted == Some(i))).collect();
    let sizes = SIZES.iter().enumerate().map(|(i, s)| Item::action(SIZE_AT + i, tr(s.1), true).checked(sized == Some(i))).collect();
    vec![
        Item::action(NEW_FOLDER, tr("Folder Baru"), true).with_sym(Some(Sym::FolderPlus)),
        Item::separator(),
        Item::action(GET_INFO, tr("Dapatkan Info"), true).with_sym(Some(Sym::Info)),
        Item::action(WALLPAPER, tr("Ubah Wallpaper…"), true).with_sym(Some(Sym::Photo)),
        Item::action(WIDGETS, tr("Edit Widget\u{2026}"), true).with_sym(Some(Sym::Widgets)),
        Item::separator(),
        Item::action(0, tr("Urutkan Menurut"), true).with_sub(sorts).with_sym(Some(Sym::Sort)),
        Item::action(CLEAN_UP, tr("Rapikan"), true).with_sym(Some(Sym::Sparkles)),
        Item::action(0, tr("Ukuran Ikon"), true).with_sub(sizes).with_sym(Some(Sym::Grid)),
        Item::separator(),
        Item::action(NATIVE, tr("Menu Windows Lainnya…"), true).with_sym(Some(Sym::More)),
    ]
}

impl Desk {
    fn show(&mut self, items: Vec<Item>) {
        let dpi = monitors::at(self.at.x, self.at.y).scale();
        if self.menu.is_none() || (self.menu_dpi - dpi).abs() > 0.01 {
            self.menu = Menu::new(&self.comp, self.hwnd, dpi, Tier::Full).ok();
            self.menu_dpi = dpi;
        }
        let (comp, gfx) = (self.comp.clone(), self.gfx.clone());
        if let Some(m) = self.menu.as_mut() {
            if let Err(e) = m.show_below(&comp, &gfx, items, self.at.x, self.at.y) {
                log::line("desktop", &format!("menu gagal: {e}"));
            }
        }
    }

    fn hide(&self) {
        if let Some(m) = &self.menu {
            m.hide();
        }
    }

    fn pick(&mut self, id: usize) {
        let at = self.at;
        match id {
            NEW_FOLDER => {
                let stem = tr("folder tanpa judul");
                view::with_com(move || {
                    if let Some(p) = view::new_folder(stem) {
                        std::thread::sleep(std::time::Duration::from_millis(350));
                        let renaming = view::rename_on_desktop(&p);
                        log::line("desktop", &format!("folder baru, ubah nama={renaming}"));
                    }
                });
            }
            GET_INFO => {
                if let Some(d) = screen::desktop_dir() {
                    launch::properties(&d.to_string_lossy());
                }
            }
            WALLPAPER => launch::open("ms-settings:personalization-background"),
            WIDGETS => crate::widgets::open_gallery(),
            CLEAN_UP => {
                view::clean_up();
            }
            NATIVE => view::with_com(move || {
                std::thread::sleep(std::time::Duration::from_millis(160));
                view::native_menu(at);
            }),
            _ => {
                if let Some(s) = id.checked_sub(SIZE_AT).and_then(|i| SIZES.get(i)) {
                    let px = s.0;
                    view::with_com(move || view::set_icon_size(px));
                } else if let Some(s) = id.checked_sub(SORT_AT).and_then(|i| SORTS.get(i)) {
                    let by = s.0;
                    view::with_com(move || view::sort(by));
                }
            }
        }
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_OPEN => {
            with(|d| {
                d.at = POINT { x: (lp.0 & 0xFFFF) as i16 as i32, y: ((lp.0 >> 16) & 0xFFFF) as i16 as i32 };
                d.show(main_items(wp.0));
            });
            LRESULT(0)
        }
        m if m == MENU_PICK => {
            with(|d| {
                d.hide();
                d.pick(wp.0);
            });
            LRESULT(0)
        }
        m if m == MENU_CLOSE => {
            with(|d| d.hide());
            LRESULT(0)
        }
        m if m == prefs::WM_PREFS => {
            ENABLED.store(prefs::get().desktop_menu, Ordering::Relaxed);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
