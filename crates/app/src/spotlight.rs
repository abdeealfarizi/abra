use crate::dock::menu::{Item, Menu, MENU_CLOSE, MENU_PICK};
use crate::lift::Lift;
use crate::popup::Popup;
use crate::{motion, paths, prefs};
use nacre_core::appcat::Cat;
use nacre_core::spotfield::Field;
use nacre_core::spotlayout::{self as lay, Plan};
use nacre_core::spotlight::{self as model, Mode};
use nacre_platform::apps::{self, App};
use nacre_platform::filesearch::{self, Hit};
use nacre_platform::icons::{self, Bitmap};
use nacre_platform::{clipboard, keys, launch, log, monitors, sys};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::{GlassPanel, GlassParams, Tier};
use pics::Pics;
use rows::{Row, Run};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateRectRgn, ScreenToClient, SetWindowRgn};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, ReleaseCapture, SetCapture, TrackMouseEvent, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, TME_LEAVE, TRACKMOUSEEVENT, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::{CompositionDrawingSurface, CompositionRoundedRectangleGeometry, Compositor, ContainerVisual, SpriteVisual};
use windows_numerics::Vector2;

mod draw;
mod input;
pub mod pics;
mod rows;

const WM_APPS: u32 = WM_APP + 80;
const WM_CLOSE_SPOT: u32 = WM_APP + 81;
const WM_FILES: u32 = WM_APP + 84;
const WM_THUMBS: u32 = WM_APP + 85;
const WM_PICS: u32 = WM_APP + 86;
const WM_MOUSELEAVE_SPOT: u32 = 0x02A3;
const T_REGION: usize = 2;
const T_FINISH: usize = 9;
const HOTKEY_ID: i32 = 0xAB01;
const HOTKEY_APPS: i32 = 0xAB02;
const HOTKEY_TASKS: i32 = 0xAB03;
const BUTTONS: [Mode; 4] = [Mode::Apps, Mode::Files, Mode::Actions, Mode::Clipboard];
const GROW: (f32, u32) = (0.95, 62);
const SLIDE: (f32, u32) = (0.84, 72);
const SETTLE_MS: u32 = 380;
const RECENTS: usize = 15;
const SHUT_MS: u64 = 300;
const CMD_GRID: usize = 1;
const CMD_LIST: usize = 2;
const CMD_CLEAR: usize = 3;
const CMD_RECENT: usize = 4;
static TASKS_KEY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn sync_tasks_hotkey(hwnd: HWND) {
    let want = prefs::get().todo_hotkey;
    let have = TASKS_KEY.load(std::sync::atomic::Ordering::Relaxed);
    if want == have {
        return;
    }
    unsafe {
        if want {
            if RegisterHotKey(Some(hwnd), HOTKEY_TASKS, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 0x4E).is_ok() {
                TASKS_KEY.store(true, std::sync::atomic::Ordering::Relaxed);
            } else {
                log::line("spotlight", "Ctrl+Alt+N dipakai program lain; hot key Tugas tidak aktif");
            }
        } else {
            let _ = UnregisterHotKey(Some(hwnd), HOTKEY_TASKS);
            TASKS_KEY.store(false, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

type Rect = (f32, f32, f32, f32);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Filter {
    Apps,
    Files,
    Actions,
}

impl Filter {
    fn mode(self) -> Mode {
        match self {
            Filter::Apps => Mode::Apps,
            Filter::Files => Mode::Files,
            Filter::Actions => Mode::Actions,
        }
    }

    fn title(self) -> &'static str {
        self.mode().title()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Token {
    Filter(Filter),
    Type(usize),
    Cat(Cat),
}

#[derive(Clone, Copy, PartialEq)]
enum HitKind {
    Mode(Mode),
    Pick(Token),
    Pickable(usize),
    More,
    CopyRow(usize),
    PinRow(usize),
}

struct Spot {
    popup: Popup,
    lift: Option<Lift>,
    knobs: Option<Lift>,
    gfx: Gfx,
    comp: Compositor,
    dpi: f32,
    screen_h: f32,
    dark: bool,
    fg: [u8; 3],
    mode: Mode,
    token: Option<Token>,
    field: Field,
    stops: Vec<f32>,
    field_at: (f32, f32),
    dragging: bool,
    rows: Vec<Row>,
    plan: Plan,
    lead: usize,
    pinned: usize,
    heads: Vec<(usize, String)>,
    sel: usize,
    keyed: bool,
    scroll: f32,
    chip_scroll: f32,
    apps: Vec<App>,
    names: Vec<String>,
    files: Vec<Hit>,
    files_gen: u64,
    shared_files: Arc<Mutex<(u64, Vec<Hit>)>>,
    quick: HashMap<String, String>,
    editing: Option<usize>,
    edit_buf: String,
    hits: Vec<(Rect, HitKind)>,
    circles: Vec<GlassPanel>,
    glows: Vec<SpriteVisual>,
    text_cache: HashMap<String, (CompositionDrawingSurface, i32, i32)>,
    pics: Pics,
    cur: (f32, f32),
    open: bool,
    buttons: bool,
    side_shown: bool,
    hover_mode: Option<Mode>,
    awake: bool,
    tracking: bool,
    mouse: (f32, f32),
    clip: CompositionRoundedRectangleGeometry,
    side: ContainerVisual,
    recents: Arc<Mutex<Vec<Hit>>>,
    thumbs: Arc<Mutex<HashMap<String, Bitmap>>>,
    thumb_surf: HashMap<String, (CompositionDrawingSurface, u32, u32)>,
    recents_requested: bool,
}

struct Ctl {
    hwnd: HWND,
    comp: Compositor,
    menu: Option<Menu>,
    menu_shut: Option<Instant>,
}

thread_local! {
    static SPOT: RefCell<Option<Box<Spot>>> = const { RefCell::new(None) };
    static CLOSING: RefCell<Option<Box<Spot>>> = const { RefCell::new(None) };
    static CTL: RefCell<Option<Ctl>> = const { RefCell::new(None) };
}

fn with_spot<R>(f: impl FnOnce(&mut Spot) -> R) -> Option<R> {
    SPOT.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(|b| f(b))))
}

fn with_ctl<R>(f: impl FnOnce(&mut Ctl) -> R) -> Option<R> {
    CTL.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

fn guard<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn tell(ctl: isize, msg: u32) {
    unsafe {
        let _ = PostMessageW(Some(HWND(ctl as *mut _)), msg, WPARAM(0), LPARAM(0));
    }
}

fn ctl_window() -> isize {
    with_ctl(|c| c.hwnd.0 as isize).unwrap_or(0)
}

fn hit(r: Rect, x: f32, y: f32) -> bool {
    x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
}

fn quick_file() -> std::path::PathBuf {
    paths::config_dir().join("actions.txt")
}

pub fn init(comp: &Compositor) -> windows_core::Result<()> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("AbraSpotCtl");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(ctl_proc), hInstance: hi, lpszClassName: class, ..Default::default() });
        let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), class, w!("abra-spot-ctl"), WS_POPUP, 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi), None)?;
        if RegisterHotKey(Some(hwnd), HOTKEY_ID, MOD_CONTROL | MOD_NOREPEAT, VK_SPACE.0 as u32).is_err() {
            log::line("spotlight", "Ctrl+Space sudah dipakai program lain; hot key tidak aktif");
        }
        if RegisterHotKey(Some(hwnd), HOTKEY_APPS, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, VK_SPACE.0 as u32).is_err() {
            log::line("spotlight", "Ctrl+Shift+Space dipakai program lain; hot key Apps tidak aktif");
        }
        let h = hwnd.0 as isize;
        CTL.with(|c| *c.borrow_mut() = Some(Ctl { hwnd, comp: comp.clone(), menu: None, menu_shut: None }));
        prefs::listen(hwnd);
        sync_tasks_hotkey(hwnd);
        clipboard::set_enabled(prefs::get().clipboard_history);
        apps::refresh(move || {
            let _ = PostMessageW(Some(HWND(h as *mut _)), WM_APPS, WPARAM(0), LPARAM(0));
        });
    }
    Ok(())
}

pub fn shutdown() {
    CTL.with(|c| {
        if let Some(ctl) = c.borrow().as_ref() {
            unsafe {
                let _ = UnregisterHotKey(Some(ctl.hwnd), HOTKEY_ID);
                let _ = UnregisterHotKey(Some(ctl.hwnd), HOTKEY_APPS);
                let _ = UnregisterHotKey(Some(ctl.hwnd), HOTKEY_TASKS);
            }
        }
    });
}

pub fn toggle() {
    toggle_mode(Mode::Search)
}

pub fn toggle_mode(mode: Mode) {
    match SPOT.with(|c| c.borrow().as_ref().map(|s| s.mode)) {
        Some(m) if m == mode => return close(),
        Some(_) => {
            with_spot(|s| s.set_mode(mode));
            return;
        }
        None => {}
    }
    let Some(comp) = with_ctl(|c| c.comp.clone()) else { return };
    match create(&comp) {
        Ok(s) => {
            SPOT.with(|c| *c.borrow_mut() = Some(s));
            with_spot(|s| {
                s.reset_state(mode);
                s.render();
                s.show();
            });
            let h = ctl_window();
            apps::refresh(move || tell(h, WM_APPS));
        }
        Err(e) => log::line("spotlight", &format!("gagal: {e}")),
    }
}

pub fn close() {
    hide_menu();
    let Some(s) = SPOT.with(|c| c.borrow_mut().take()) else { return };
    finish_closing();
    s.fade(1.0, 0.0, 90);
    CLOSING.with(|c| *c.borrow_mut() = Some(s));
    with_ctl(|c| unsafe { SetTimer(Some(c.hwnd), T_FINISH, 110, None) });
}

fn finish_closing() {
    let Some(s) = CLOSING.with(|c| c.borrow_mut().take()) else { return };
    let h = s.popup.hwnd;
    drop(s);
    unsafe {
        let _ = DestroyWindow(h);
    }
    sys::trim_later(5000);
}

fn hide_menu() {
    with_ctl(|c| {
        if let Some(m) = c.menu.as_ref().filter(|m| m.is_open()) {
            m.hide();
            c.menu_shut = Some(Instant::now());
        }
    });
}

fn tier_now() -> Tier {
    let c = sys::conditions();
    if !c.transparency || c.battery_saver || c.remote_session { Tier::Solid } else { Tier::Full }
}

fn create(comp: &Compositor) -> windows_core::Result<Box<Spot>> {
    let mon = monitors::under_cursor();
    let (sw, sh) = mon.area.size();
    let dpi = mon.scale();
    let look = prefs::spot_look();
    let base = GlassParams::dark((10.0, 10.0), lay::RADIUS * dpi);
    let mut popup = Popup::new_with(comp, w!("AbraSpotlight"), Some(spot_proc), WINDOW_EX_STYLE(0), prefs::apply(base, &look), true)?;
    let _ = popup.panel.set_tier(tier_now());
    let screen_h = sh as f32 / dpi;
    let (w, h) = ((lay::WIDTH * dpi).round() as i32, (lay::room(screen_h, lay::MAX_APPS) * dpi).ceil() as i32);
    popup.set_rect(mon.area.x + (sw - w) / 2, mon.area.y + (lay::top(screen_h) * dpi).round() as i32, w, h)?;
    popup.content.SetSize(Vector2 { X: w as f32, Y: h as f32 })?;
    let clip = comp.CreateRoundedRectangleGeometry()?;
    clip.SetCornerRadius(Vector2 { X: lay::RADIUS * dpi, Y: lay::RADIUS * dpi })?;
    let cut = comp.CreateGeometricClip()?;
    cut.SetGeometry(&clip)?;
    popup.content.SetClip(&cut)?;
    let side = comp.CreateContainerVisual()?;
    popup.root().Children()?.InsertAtTop(&side)?;
    let gfx = Gfx::shared(comp)?;
    let apps = apps::snapshot();
    let names = apps.iter().map(|a| a.name.clone()).collect();
    let quick = model::parse_quick_keys(&std::fs::read_to_string(quick_file()).unwrap_or_default());
    let ctl = ctl_window();
    let mouse = client_mouse(popup.hwnd);
    Ok(Box::new(Spot {
        popup,
        lift: Lift::new(comp).ok(),
        knobs: Lift::new(comp).ok(),
        gfx,
        comp: comp.clone(),
        dpi,
        screen_h,
        dark: look.dark,
        fg: look.fg,
        mode: Mode::Search,
        token: None,
        field: Field::default(),
        stops: vec![0.0],
        field_at: (0.0, 0.0),
        dragging: false,
        rows: vec![],
        plan: Plan::default(),
        lead: 0,
        pinned: 0,
        heads: vec![],
        sel: 0,
        keyed: false,
        scroll: 0.0,
        chip_scroll: 0.0,
        apps,
        names,
        files: vec![],
        files_gen: 0,
        shared_files: Arc::new(Mutex::new((0, vec![]))),
        quick,
        editing: None,
        edit_buf: String::new(),
        hits: vec![],
        circles: vec![],
        glows: vec![],
        text_cache: HashMap::new(),
        pics: Pics::new(move || tell(ctl, WM_PICS)),
        cur: (0.0, 0.0),
        open: false,
        buttons: false,
        side_shown: false,
        hover_mode: None,
        awake: false,
        tracking: false,
        mouse,
        clip,
        side,
        recents: Arc::new(Mutex::new(vec![])),
        thumbs: Arc::new(Mutex::new(HashMap::new())),
        thumb_surf: HashMap::new(),
        recents_requested: false,
    }))
}

fn client_mouse(hwnd: HWND) -> (f32, f32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
        let _ = ScreenToClient(hwnd, &mut p);
    }
    (p.x as f32, p.y as f32)
}

impl Spot {
    fn show(&mut self) {
        self.popup.show_active();
        let body = (0.0, 0.0, self.cur.0, self.cur.1);
        if let Some(l) = self.lift.as_mut() {
            let _ = l.cover(&self.gfx, self.popup.hwnd, self.popup.rect, lay::RADIUS, self.dpi, &[body]);
        }
        self.fade(0.0, 1.0, 90);
    }

    fn fade(&self, from: f32, to: f32, ms: u32) {
        let root = self.popup.root();
        let _ = motion::scalar(&self.comp, root, "Opacity", from, to, ms);
        let _ = root.SetOpacity(to);
        if let Some(l) = &self.lift {
            let _ = l.fade(from, to, ms);
        }
        if let Some(k) = self.knobs.as_ref().filter(|_| self.side_shown) {
            let _ = k.fade(from, to, ms);
        }
    }

    fn compact(&self) -> bool {
        self.mode == Mode::Search && self.token.is_none() && self.field.text().trim().is_empty()
    }

    fn panel_h(&self) -> f32 {
        let most = if self.mode == Mode::Apps || self.as_grid() { lay::MAX_APPS } else { lay::MAX_RESULTS };
        let need = if self.rows.is_empty() { self.first_row() + lay::ROW_H + lay::FOOT } else { self.plan.end };
        need.min(lay::room(self.screen_h, most)).round()
    }

    fn set_region(&self, h: f32) {
        unsafe {
            let rgn = CreateRectRgn(0, 0, self.popup.rect.2, h.ceil() as i32);
            SetWindowRgn(self.popup.hwnd, Some(rgn), true);
        }
    }

    fn place(&mut self, width: f32, height: f32) {
        let to = ((width * self.dpi).round(), (height * self.dpi).round());
        let old = std::mem::replace(&mut self.cur, to);
        if old == to {
            return;
        }
        let radius = lay::RADIUS * self.dpi;
        let body = (0.0, 0.0, to.0, to.1);
        if old.0 < 1.0 || prefs::get().reduce_motion {
            let _ = self.popup.panel.set_rect(0.0, 0.0, to.0, to.1);
            let _ = self.popup.panel.set_radius(radius);
            let _ = self.clip.SetSize(Vector2 { X: to.0, Y: to.1 });
            if let Some(l) = &self.lift {
                let _ = l.follow(body, None);
            }
            self.set_region(to.1);
            return;
        }
        let (ratio, ms) = if old.1 == to.1 { SLIDE } else { GROW };
        let _ = self.popup.panel.animate_rect(0.0, 0.0, to.0, to.1, radius, ratio, ms);
        let _ = motion::spring(&self.comp, &self.clip, "Size.X", to.0, ratio, ms);
        let _ = motion::spring(&self.comp, &self.clip, "Size.Y", to.1, ratio, ms);
        if let Some(l) = &self.lift {
            let _ = l.follow(body, Some((ratio, ms)));
        }
        self.set_region(old.1.max(to.1));
        unsafe {
            SetTimer(Some(self.popup.hwnd), T_REGION, SETTLE_MS, None);
        }
    }

    fn reset_state(&mut self, mode: Mode) {
        self.mode = mode;
        self.token = None;
        self.field.clear();
        self.files.clear();
        self.editing = None;
        self.edit_buf.clear();
        self.keyed = false;
        self.chip_scroll = 0.0;
        self.hover_mode = None;
        self.buttons = false;
        if mode == Mode::Files {
            self.request_recents();
        }
        self.rebuild_rows();
    }

    fn set_mode(&mut self, mode: Mode) {
        self.reset_state(mode);
        self.render();
    }

    fn render(&mut self) {
        let content = self.popup.content.clone();
        if let Ok(k) = content.Children() {
            let _ = k.RemoveAll();
        }
        self.hits.clear();
        let compact = self.compact();
        let opening = std::mem::replace(&mut self.open, !compact) == compact && !compact;
        self.show_side(compact && self.buttons);
        let width = if compact && self.buttons { lay::SMALL_BAR } else { lay::WIDTH };
        let height = if compact { lay::BAR } else { self.panel_h() };
        let label = self.hover_mode.filter(|_| compact).map(|m| (prefs::tr(m.title()).to_string(), format!("Ctrl {}", m.digit())));
        self.draw_header(&content, width, label);
        if compact {
            if self.buttons {
                self.button_hits();
            }
        } else if let Ok(body) = self.comp.CreateContainerVisual() {
            let _ = content.Children().and_then(|k| k.InsertAtTop(&body));
            self.draw_corner(&body);
            self.draw_body(&body, height);
            if opening && !prefs::get().reduce_motion {
                self.fade_content(&body);
            }
        }
        self.place(width, height);
    }

    fn show_side(&mut self, on: bool) {
        if std::mem::replace(&mut self.side_shown, on) == on {
            return;
        }
        let ms = if on { 180 } else { 130 };
        let (from, to) = if on { (0.0, 1.0) } else { (1.0, 0.0) };
        if on {
            self.draw_buttons();
            let _ = self.side.SetOpacity(1.0);
        } else {
            let _ = motion::scalar(&self.comp, &self.side, "Opacity", from, to, ms);
            let _ = self.side.SetOpacity(to);
        }
        let d = self.dpi;
        let bodies: Vec<Rect> = (0..BUTTONS.len()).map(lay::button).map(|c| (c.x * d, c.y * d, c.w * d, c.h * d)).collect();
        if let Some(k) = self.knobs.as_mut() {
            if on {
                let _ = k.cover(&self.gfx, self.popup.hwnd, self.popup.rect, lay::BUTTON / 2.0, d, &bodies);
            }
            let _ = k.fade(from, to, ms);
        }
    }

    fn request_recents(&mut self) {
        if std::mem::replace(&mut self.recents_requested, true) {
            return;
        }
        let (recents, thumbs, ctl) = (self.recents.clone(), self.thumbs.clone(), ctl_window());
        let px = (lay::ICON * 2.0 * self.dpi) as i32;
        std::thread::spawn(move || unsafe {
            use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
            let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let list: Vec<Hit> = nacre_platform::recent::list(RECENTS).iter().filter_map(|(_, p)| filesearch::describe(p)).collect();
            *guard(&recents) = list.clone();
            tell(ctl, WM_THUMBS);
            for h in list {
                if let Some(b) = icons::thumbnail(&h.path, px) {
                    guard(&thumbs).insert(h.path, b);
                    tell(ctl, WM_THUMBS);
                }
            }
            if com {
                CoUninitialize();
            }
        });
    }

    fn thumb_for(&mut self, path: &str, side: f32) -> Option<(CompositionDrawingSurface, f32, f32)> {
        if !self.thumb_surf.contains_key(path) {
            let b = guard(&self.thumbs).get(path).cloned()?;
            let s = self.gfx.surface_from_bgra(b.w, b.h, &b.bgra).ok()?;
            self.thumb_surf.insert(path.to_string(), (s, b.w, b.h));
        }
        let (s, w, h) = self.thumb_surf.get(path)?.clone();
        let k = side / w.max(h).max(1) as f32;
        Some((s, (w as f32 * k).round(), (h as f32 * k).round()))
    }

    fn request_files(&mut self) {
        let q = self.query();
        self.files_gen += 1;
        if q.chars().count() < 2 {
            self.files.clear();
            return;
        }
        let (gen, shared, ctl) = (self.files_gen, self.shared_files.clone(), ctl_window());
        std::thread::spawn(move || {
            let hits = filesearch::search(&q);
            {
                let mut g = guard(&shared);
                if gen >= g.0 {
                    *g = (gen, hits);
                }
            }
            tell(ctl, WM_FILES);
        });
    }

    fn take_files(&mut self) -> bool {
        let g = guard(&self.shared_files);
        let ours = g.0 == self.files_gen && g.0 != 0;
        if ours {
            self.files = g.1.clone();
        }
        ours
    }

    fn open_more(&self) {
        let d = self.dpi;
        let list = prefs::get().spot_list;
        let mut items = Vec::new();
        if self.mode == Mode::Clipboard {
            items.push(Item::action(CMD_CLEAR, prefs::tr("Hapus Riwayat"), !self.rows.is_empty()));
        } else {
            items.push(Item::heading(prefs::tr("Tampilkan isi sebagai")));
            items.push(Item::action(CMD_GRID, prefs::tr("Kisi"), true).checked(!list));
            items.push(Item::action(CMD_LIST, prefs::tr("Daftar"), true).checked(list));
        }
        if self.mode == Mode::Files {
            items.push(Item::separator());
            items.push(Item::action(CMD_RECENT, prefs::tr("Buka Folder Terbaru"), true));
        }
        let r = self.popup.rect;
        let (x, top) = (r.0 + ((lay::WIDTH - lay::INSET) * d) as i32, r.1 + ((lay::BAR / 2.0 + 14.0) * d) as i32);
        let (comp, gfx, tier) = (self.comp.clone(), self.gfx.clone(), self.popup.panel.tier());
        with_ctl(|c| {
            if c.menu_shut.is_some_and(|t| t.elapsed() < Duration::from_millis(SHUT_MS)) {
                return;
            }
            if c.menu.is_none() {
                c.menu = Menu::new(&comp, c.hwnd, d, tier).ok();
            }
            if let Some(m) = c.menu.as_mut() {
                m.set_dpi(d);
                m.set_tier(tier);
                let _ = m.show_card(&comp, &gfx, items, x, top, true);
            }
        });
    }

    fn pick_more(&mut self, id: usize) -> Run {
        match id {
            CMD_GRID | CMD_LIST => prefs::update(|s| s.spot_list = id == CMD_LIST),
            CMD_CLEAR => clipboard::clear(),
            CMD_RECENT => return Run::Open("shell:recent".to_string()),
            _ => {}
        }
        self.rebuild_rows();
        self.render();
        Run::Nothing
    }
}

fn run_action(id: &str) {
    match id {
        "note" => launch::show("notepad.exe", ""),
        "timer" => launch::open("ms-clock:"),
        "email" => launch::open("mailto:"),
        "screenshot" => keys::chord(&[keys::WIN, keys::SHIFT, 0x53]),
        "lock" => launch::run("rundll32.exe", "user32.dll,LockWorkStation"),
        "desktop" => keys::chord(&[keys::WIN, 0x44]),
        "dark" => prefs::update(|s| {
            s.theme = if s.theme == nacre_core::settings::Theme::Dark { nacre_core::settings::Theme::Light } else { nacre_core::settings::Theme::Dark }
        }),
        "stage" => prefs::update(|s| s.stage = !s.stage),
        "mission" => crate::mission::toggle(),
        "calc" => launch::show("calc.exe", ""),
        "taskmgr" => launch::show("taskmgr.exe", ""),
        "settings" => launch::open("ms-settings:"),
        "clearclip" => clipboard::clear(),
        "qr" => {
            let text = clipboard::history().into_iter().find(|e| e.image.is_none()).map(|e| e.text).unwrap_or_default();
            if !crate::notch::show_qr(&text) {
                crate::notch::push_pill(nacre_core::notch::pills::Kind::Info, "qr", prefs::tr("Salin teks atau link dulu"), "", Some(5000));
            }
        }
        "pick" => {
            let (title, sub) = (prefs::tr("Warna disalin").to_string(), prefs::tr("Klik di mana saja untuk mengambil warna").to_string());
            crate::notch::push_pill(nacre_core::notch::pills::Kind::Info, "pick", &sub, "", Some(4000));
            nacre_platform::colorpick::pick(move |c| {
                if let Some(rgb) = c {
                    let hex = nacre_platform::colorpick::hex(rgb);
                    clipboard::copy_text(&hex);
                    crate::notch::push_pill(nacre_core::notch::pills::Kind::Info, &format!("color:{hex}"), &hex, &title, Some(6000));
                }
                crate::notch::dismiss_pill("pick");
            });
        }
        _ => {}
    }
}

fn perform(r: Run) {
    match r {
        Run::Nothing | Run::Close => {}
        Run::Open(p) => launch::open(&p),
        Run::Action(id) => run_action(id),
        Run::Copy(t) => {
            clipboard::copy_text(&t);
        }
        Run::CopyImage(id) => {
            clipboard::copy_image(id);
        }
    }
}

fn finish(run: Option<Run>) {
    match run {
        None | Some(Run::Nothing) => {}
        Some(run) => {
            close();
            perform(run);
        }
    }
}

unsafe extern "system" fn ctl_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            if wp.0 as i32 == HOTKEY_APPS {
                toggle_mode(Mode::Apps);
            } else if wp.0 as i32 == HOTKEY_TASKS {
                if !crate::notch::begin_task_entry() {
                    toggle_mode(Mode::Tasks);
                }
            } else {
                toggle();
            }
            LRESULT(0)
        }
        WM_APPS => {
            with_spot(|s| {
                let fresh = apps::snapshot();
                if fresh != s.apps {
                    s.names = fresh.iter().map(|a| a.name.clone()).collect();
                    s.apps = fresh;
                    s.rebuild_keeping();
                    s.render();
                }
            });
            LRESULT(0)
        }
        WM_PICS => {
            with_spot(|s| {
                if s.pics.collect(&s.gfx) && !s.compact() {
                    s.render();
                }
            });
            LRESULT(0)
        }
        WM_TIMER if wp.0 == T_FINISH => {
            let _ = KillTimer(Some(hwnd), T_FINISH);
            finish_closing();
            LRESULT(0)
        }
        WM_THUMBS => {
            with_spot(|s| {
                if matches!(s.mode, Mode::Files | Mode::Search) && s.field.is_empty() && !s.compact() {
                    s.rebuild_keeping();
                    s.render();
                }
            });
            LRESULT(0)
        }
        WM_FILES => {
            with_spot(|s| {
                if s.take_files() && matches!(s.mode, Mode::Search | Mode::Files) {
                    s.rebuild_keeping();
                    s.render();
                }
            });
            LRESULT(0)
        }
        m if m == MENU_PICK => {
            hide_menu();
            finish(with_spot(|s| s.pick_more(wp.0)));
            LRESULT(0)
        }
        m if m == MENU_CLOSE => {
            hide_menu();
            LRESULT(0)
        }
        m if m == prefs::WM_PREFS => {
            clipboard::set_enabled(prefs::get().clipboard_history);
            sync_tasks_hotkey(hwnd);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn point(lp: LPARAM) -> (f32, f32) {
    ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32)
}

unsafe extern "system" fn spot_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CHAR => {
            let typed = char::from_u32(wp.0 as u32).filter(|c| !c.is_control() && !input::ctrl());
            if let Some(ch) = typed {
                with_spot(|s| s.letter(ch));
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            finish(with_spot(|s| s.key(wp.0 as u16)));
            LRESULT(0)
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let turn = (wp.0 >> 16) as i16 as f32 / WHEEL_DELTA as f32;
            let y = client_mouse(hwnd).1;
            with_spot(|s| s.wheel(y, turn, msg == WM_MOUSEHWHEEL));
            LRESULT(0)
        }
        WM_SETCURSOR if (lp.0 & 0xFFFF) as u32 == HTCLIENT => {
            let (x, y) = client_mouse(hwnd);
            let text = with_spot(|s| s.over_text(x, y)).unwrap_or(false);
            if let Ok(c) = LoadCursorW(None, if text { IDC_IBEAM } else { IDC_ARROW }) {
                SetCursor(Some(c));
            }
            LRESULT(1)
        }
        WM_MOUSEMOVE => {
            let (x, y) = point(lp);
            with_spot(|s| {
                if !s.tracking {
                    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    s.tracking = TrackMouseEvent(&mut t).is_ok();
                }
                s.hover(x, y);
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE_SPOT => {
            with_spot(|s| s.leave());
            LRESULT(0)
        }
        WM_TIMER if wp.0 == T_REGION => {
            let _ = KillTimer(Some(hwnd), T_REGION);
            with_spot(|s| s.set_region(s.cur.1));
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = point(lp);
            if with_spot(|s| s.press(x, y)).unwrap_or(false) {
                SetCapture(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = point(lp);
            if with_spot(|s| std::mem::replace(&mut s.dragging, false)).unwrap_or(false) {
                let _ = ReleaseCapture();
            } else {
                finish(with_spot(|s| s.click(x, y)));
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wp.0 & 0xFFFF) == 0 {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE_SPOT, WPARAM(0), LPARAM(0));
            }
            LRESULT(0)
        }
        m if m == WM_CLOSE_SPOT => {
            close();
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
