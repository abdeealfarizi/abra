mod alert;
mod aura;
mod body;
mod compact;
mod draw;
mod drop;
mod ears;
mod field;
mod grab;
mod orbs;
mod rack;
mod shadow;
mod sheets;
mod show;
mod views;

pub use field::key;
pub use alert::{forget_rules, has_rules, has_unread, on_notices, reads_notices};

use crate::dock::menu::{Item as MItem, Menu, MENU_CLOSE, MENU_PICK};
use crate::strip::Strip;
use aura::{Aura, Room};
use body::Body;
use draw::Painter;
use nacre_core::island::calendar;
use nacre_core::island::timer::{Phase, Timer};
use grab::{Grab, WM_ARROW};
use nacre_core::notch::feed::{self, Now};
use nacre_core::notch::glance;
use nacre_core::notch::glow;
use nacre_core::notch::pills::{Kind as PillKind, Queue as Pills};
use crate::prefs::tr;
use nacre_core::notch::scene::{self, Idle, Scene};
use nacre_core::notch::state::{self, motion, Activity, Event, Live, Look, Mode, OpenOn, Sheet, Size, Stage, View};
use nacre_core::notch::trail::Trail;
use nacre_core::visibility::policy::{should_hide, Inputs, Mode as Vis};
use nacre_platform::loopback::{self, Loopback};
use nacre_platform::media::{self, ArtUpdate, Command, Media};
use nacre_platform::wins::{overlap, tracker};
use nacre_platform::{log, sys};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::Tier;
use nacre_ui::host::{Host, Surface};
use orbs::Orbs;
use shadow::Shadow;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::Instant;
use views::{Action, CardAct, Data, Frame, LyrState, LyricsView, MediaView, Region};
use windows::core::w;
use windows::UI::Composition::{AnimationDelayBehavior, CompositionDrawingSurface, CompositionObject, Compositor, Visual};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, SetWindowRgn, RGN_OR};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::{Interface, HSTRING};
use windows_numerics::{Vector2, Vector3};

const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_DISPLAYCHANGE: u32 = 0x007E;
const WM_DPICHANGED: u32 = 0x02E0;
const WM_POWERBROADCAST: u32 = 0x0218;
const WM_SETTINGCHANGE: u32 = 0x001A;
const STRIP_ENTER: u32 = WM_APP + 14;
const STRIP_LEAVE: u32 = WM_APP + 15;
const WM_TOPMOST: u32 = WM_APP + 72;
const WM_OPEN: u32 = WM_APP + 73;
const WM_CARRY: u32 = WM_APP + 74;
const WM_LANDED: u32 = WM_APP + 75;
const CARRY_WAIT: std::time::Duration = std::time::Duration::from_millis(400);
const WM_MEDIA: u32 = WM_APP + 10;
const WM_BANDS: u32 = WM_APP + 11;
const WM_LYRICS: u32 = WM_APP + 18;
const WM_DND: u32 = WM_APP + 19;
const WM_AFTERDROP: u32 = WM_APP + 20;
const MENU_FOCUS: usize = 20;
const MENU_TASK: usize = 30;
const MENU_NEWS: usize = 40;
const WM_DOWNLOAD: u32 = WM_APP + 21;
const WM_AGENDA: u32 = WM_APP + 23;
const WM_SEND: u32 = WM_APP + 24;

const T_DWELL: usize = 1;
const T_LEAVE: usize = 2;
const T_GHOST: usize = 3;
const T_REGION: usize = 4;
const T_TICK: usize = 5;
const T_CHARGE: usize = 6;
const T_WINCHG: usize = 7;
const T_RECONF: usize = 8;
const T_EDGE: usize = 9;
const T_GRACE: usize = 10;
const T_START: usize = 11;
const T_HIDEWIN: usize = 12;
const T_GLANCE: usize = 13;
const T_MINUTE: usize = 14;
const T_PROGRESS: usize = 15;
const T_LYRIC: usize = 16;
const T_PRIVACY: usize = 17;
const T_DLDONE: usize = 18;
const T_SEND: usize = 19;
const T_SENDDONE: usize = 20;
const T_TESTSEND: usize = 21;
const T_PILL: usize = 22;
const T_TODO: usize = 23;
const T_CARET: usize = 24;
const T_ALERT: usize = 25;
const T_OUTSIDE: usize = 26;
const T_PEEK: usize = 27;
const T_TICKED: usize = 28;
const T_NOTE: usize = 29;
const T_STALL: usize = 30;
const TICKED_MS: u64 = 620;
const PEEK_MS: u32 = 2200;
const CARD_DWELL_MS: u32 = 180;
const HOVER_MS: u32 = 120;
const OUTSIDE_MS: u32 = 60;
const WM_NOTICES: u32 = WM_APP + 30;
const WM_LOGO: u32 = WM_APP + 31;
const WM_RULES: u32 = WM_APP + 32;
const WM_ESCAPE: u32 = WM_APP + 33;
const WM_TODO_EDIT: u32 = WM_APP + 28;
const WM_PILLS: u32 = WM_APP + 26;
const WM_TASKS: u32 = WM_APP + 27;
const STRIP_DRAG: u32 = WM_APP + 29;
const WM_DEVICECHANGE_MSG: u32 = 0x0219;
const SEND_IDLE: std::time::Duration = std::time::Duration::from_secs(15 * 60);

struct SendSess {
    server: nacre_platform::sendsrv::Server,
    qr: Option<CompositionDrawingSurface>,
    qr_px: f32,
    names: Vec<String>,
    prog: nacre_platform::sendsrv::Progress,
    last: Instant,
    done_at: Option<Instant>,
}

const WIN_W: f32 = 640.0;
const WIN_H: f32 = 520.0;
const SHADOW_PAD: f32 = 36.0;

static NOTCH_HWND: AtomicIsize = AtomicIsize::new(0);
static BUSY: AtomicBool = AtomicBool::new(false);

pub struct Options {
    pub glass: Option<Tier>,
    pub mode: Vis,
    pub reserve: bool,
}

pub(crate) fn spring(comp: &Compositor, obj: &CompositionObject, prop: &str, v: f32, ratio: f32, period_ms: u32) {
    let go = || -> windows_core::Result<()> {
        let a = comp.CreateSpringScalarAnimation()?;
        a.SetDampingRatio(ratio)?;
        a.SetPeriod(windows::Foundation::TimeSpan { Duration: period_ms as i64 * 10_000 })?;
        a.SetFinalValue(&windows::Foundation::PropertyValue::CreateSingle(v)?.cast::<windows::Foundation::IReference<f32>>()?)?;
        obj.StartAnimation(&HSTRING::from(prop), &a)
    };
    let _ = go();
}

pub(crate) fn fit(comp: &Compositor, v: &windows::UI::Composition::SpriteVisual, (x, y, w, h): scene::Rect, springy: Option<(f32, u32)>) {
    let Ok(o) = v.cast::<CompositionObject>() else { return };
    let all = [("Offset.X", x), ("Offset.Y", y), ("Size.X", w), ("Size.Y", h)];
    if let Some((ratio, period)) = springy {
        return all.into_iter().for_each(|(prop, to)| spring(comp, &o, prop, to, ratio, period));
    }
    all.into_iter().for_each(|(prop, _)| crate::motion::stop(&o, prop));
    let _ = v.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 });
    let _ = v.SetSize(Vector2 { X: w, Y: h });
}

fn ts(ms: u32) -> windows::Foundation::TimeSpan {
    windows::Foundation::TimeSpan { Duration: ms as i64 * 10_000 }
}

fn keyframes(comp: &Compositor, obj: &CompositionObject, prop: &str, from: f32, to: f32, ms: u32, delay: u32) -> windows_core::Result<()> {
    let e = crate::motion::ease(comp)?;
    let a = comp.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, from)?;
    a.InsertKeyFrameWithEasingFunction(1.0, to, &e)?;
    a.SetDuration(ts(ms))?;
    if delay > 0 {
        a.SetDelayTime(ts(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    obj.StartAnimation(&HSTRING::from(prop), &a)
}

fn with<R>(hwnd: HWND, f: impl FnOnce(&mut Notch) -> R) -> Option<R> {
    let p = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut Notch;
    if p.is_null() || BUSY.swap(true, Ordering::Acquire) {
        return None;
    }
    let r = f(unsafe { &mut *p });
    BUSY.store(false, Ordering::Release);
    Some(r)
}

fn timer(hwnd: HWND, id: usize, ms: u32) {
    unsafe {
        SetTimer(Some(hwnd), id, ms, None);
    }
}

fn kill(hwnd: HWND, id: usize) {
    unsafe {
        let _ = KillTimer(Some(hwnd), id);
    }
}

fn post(hwnd: isize, msg: u32) {
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0));
    }
}

fn post_w(hwnd: isize, msg: u32, w: usize) {
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(w), LPARAM(0));
    }
}

enum PillMsg {
    Push { kind: PillKind, key: String, title: String, sub: String, linger: Option<i64> },
    Dismiss(String),
}

static PILL_INBOX: std::sync::Mutex<Vec<PillMsg>> = std::sync::Mutex::new(Vec::new());

fn send_pill_msg(m: PillMsg) {
    PILL_INBOX.lock().unwrap_or_else(|e| e.into_inner()).push(m);
    let h = NOTCH_HWND.load(Ordering::Relaxed);
    if h != 0 {
        post(h, WM_PILLS);
    }
}

struct QuickSess {
    paths: Vec<String>,
    busy: Option<u8>,
    status: String,
}

static QUICK_DONE: std::sync::Mutex<Option<Result<Vec<std::path::PathBuf>, String>>> = std::sync::Mutex::new(None);
static QR_TEXT: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
const WM_QUICKDONE: u32 = WM_APP + 96;
const WM_SHOWQR: u32 = WM_APP + 97;
const WM_SHELFICON: u32 = WM_APP + 98;

pub fn show_qr(text: &str) -> bool {
    let h = NOTCH_HWND.load(Ordering::Relaxed);
    if h == 0 || text.trim().is_empty() {
        return false;
    }
    *QR_TEXT.lock().unwrap_or_else(|e| e.into_inner()) = Some(text.trim().to_string());
    post(h, WM_SHOWQR);
    true
}

pub fn push_pill(kind: PillKind, key: &str, title: &str, sub: &str, linger: Option<i64>) {
    send_pill_msg(PillMsg::Push { kind, key: key.to_string(), title: title.to_string(), sub: sub.to_string(), linger });
}

pub fn dismiss_pill(key: &str) {
    send_pill_msg(PillMsg::Dismiss(key.to_string()));
}

pub fn brow(screen: nacre_core::display::Area) -> f32 {
    let h = HWND(NOTCH_HWND.load(Ordering::Relaxed) as *mut _);
    with(h, |n| if n.off || !n.shown || n.area != screen { 0.0 } else { (n.pill_screen_rect().3 - screen.y) as f32 / n.dpi }).unwrap_or(0.0)
}

pub fn begin_task_entry() -> bool {
    let h = NOTCH_HWND.load(Ordering::Relaxed);
    if h == 0 || !crate::prefs::get().notch_enabled {
        return false;
    }
    post(h, WM_TODO_EDIT);
    true
}

pub fn tasks_changed() {
    let h = NOTCH_HWND.load(Ordering::Relaxed);
    if h != 0 {
        post(h, WM_TASKS);
    }
}

fn on_windows_changed() {
    let h = NOTCH_HWND.load(Ordering::Relaxed);
    if h != 0 {
        timer(HWND(h as *mut _), T_WINCHG, 150);
    }
}

fn auto_tier(over: Option<Tier>) -> Tier {
    over.unwrap_or_else(|| {
        let c = sys::conditions();
        if !c.transparency || c.battery_saver || c.remote_session {
            Tier::Solid
        } else {
            Tier::Full
        }
    })
}

static ISLAND_GAP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn island_gap(dpi: f32) -> f32 {
    let s = crate::prefs::get();
    if s.notch_island {
        (s.island_gap as f32 * dpi).round().max(1.0)
    } else {
        0.0
    }
}

fn notch_monitor() -> nacre_core::display::Monitor {
    nacre_platform::monitors::target(crate::prefs::get().notch_screen)
}

fn notch_dpi(mon: &nacre_core::display::Monitor) -> f32 {
    mon.scale() * crate::prefs::ui_scale() * crate::prefs::get().notch_scale as f32 / 100.0
}

fn win_size(dpi: f32, screen_w: i32) -> (i32, i32) {
    (((WIN_W * dpi) as i32).min(screen_w), (WIN_H * dpi + island_gap(dpi)).ceil() as i32)
}

pub struct Notch {
    hwnd: HWND,
    paint: Painter,
    _surface: Surface,
    body: Body,
    shadow: Option<Shadow>,
    dpi: f32,
    win: (i32, i32),
    screen_w: i32,
    area: nacre_core::display::Area,

    mode: Mode,
    look: Look,
    size: Size,
    first: bool,
    tracking: bool,
    hover_act: Option<Action>,
    regions: Vec<Region>,
    trail: Trail,

    timer: Timer,
    session: nacre_core::focus::Session,
    quick: Option<QuickSess>,
    qr_card: Option<(String, Option<CompositionDrawingSurface>, f32)>,
    today_events: Vec<nacre_platform::agenda::Event>,
    meeting: Option<(nacre_core::quick::Slot, nacre_core::quick::When)>,
    agenda_tick: u32,
    focus_log: Vec<nacre_core::focus::Entry>,
    t0: Instant,
    last_sec: i64,
    battery: Option<(u8, bool)>,
    charging_fresh: bool,
    glance_idx: usize,
    sys_info: (Option<(u64, u64)>, Option<u8>, Option<u8>),
    wifi_name: Option<String>,
    glance_cfg: glance::Capsule,

    media: Media,
    has_media: bool,
    title: String,
    artist: String,
    playing: bool,
    pos_ms: i64,
    dur_ms: i64,
    pos_at: Instant,
    can_seek: bool,
    cover: Option<nacre_platform::icons::Bitmap>,
    art: Option<CompositionDrawingSurface>,
    art_small: Option<CompositionDrawingSurface>,
    tint: Option<[u8; 3]>,
    loopback: Option<Loopback>,
    live_vis: views::Live,
    grab: Option<Grab>,
    canvas: Option<show::Canvas>,
    entry: show::Entry,
    mouse: Option<(f32, f32)>,
    ticked: Vec<(u32, Instant)>,
    spun: i32,
    zone: usize,
    glow: Option<glow::Trio>,

    album: String,
    lyr_worker: nacre_platform::lyrics::Lyrics,
    lyr: Option<nacre_core::notch::lyrics::Lyrics>,
    lyr_state: LyrState,
    lyr_key: String,
    lyr_track: String,
    lyr_idx: Option<usize>,

    shelf: nacre_core::notch::shelf::Shelf,
    shelf_icons: std::collections::HashMap<String, rack::Thumb>,
    rack: rack::Rack,
    shelf_asked: std::collections::HashSet<String>,
    shelf_worker: Option<nacre_platform::icons::Worker>,
    dnd: drop::Shared,
    _drop_target: Option<windows::Win32::System::Ole::IDropTarget>,
    drop_zone: Option<usize>,
    pending: Vec<String>,
    menu: Option<Menu>,
    menu_item: Option<usize>,
    orbs: Option<Orbs>,
    aura: Option<Aura>,
    idle: Idle,
    scene: Option<Scene>,
    sheet: Option<Sheet>,
    held: bool,
    typing: field::Typing,
    alerts: alert::Alerts,
    privacy: (bool, bool),
    dl_watch: Option<nacre_platform::dlwatch::Watch>,
    dl: Option<nacre_core::notch::download::Download>,
    dl_done: Option<nacre_core::notch::download::Download>,
    dl_rate: nacre_core::notch::download::Rate,
    agenda: Option<nacre_platform::agenda::Agenda>,
    send: Option<SendSess>,
    send_err: bool,
    media_app: String,
    app_icons: std::collections::HashMap<String, Option<CompositionDrawingSurface>>,
    vis: Vis,
    reserved: bool,
    island_shape: bool,
    off: bool,
    shown: bool,
    starting: bool,
    overlap: overlap::Overlap,
    grace: bool,
    edge_armed: bool,
    strip: Option<Strip>,
    tier: Tier,
    glass_override: Option<Tier>,
    pills: Pills,
    _bt: Option<nacre_platform::devices::Watchers>,
}

impl Notch {
    pub fn create(host: &Host, opts: Options) -> windows_core::Result<HWND> {
        unsafe {
            let hi: HINSTANCE = GetModuleHandleW(None)?.into();
            let class = w!("AbraNotch");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: hi,
                lpszClassName: class,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                ..Default::default()
            });
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class,
                w!("abra-notch"),
                WS_POPUP,
                0, 0, 400, 200,
                None, None, Some(hi), None,
            )?;
            let mon = notch_monitor();
            let dpi = notch_dpi(&mon);
            let area = mon.area;
            let screen_w = area.w;
            let win = win_size(dpi, screen_w);
            let _ = SetWindowPos(hwnd, None, area.x + (screen_w - win.0) / 2, area.y, win.0, win.1, SWP_NOACTIVATE | SWP_NOZORDER);
            let comp = host.compositor.clone();
            let surface = host.attach(hwnd, (win.0 as f32, win.1 as f32))?;
            let tier = auto_tier(opts.glass);
            let gfx = Gfx::shared(&comp)?;
            let body = Body::new(&comp, &gfx, &surface.root, win, dpi, tier)?;
            let pad = (SHADOW_PAD * dpi).round();
            let shadow = match Shadow::new(&comp, (win.0 + 2 * pad as i32, win.1 + pad as i32), pad) {
                Ok(s) => Some(s),
                Err(e) => {
                    log::line("notch", &format!("bayangan gagal: {e}"));
                    None
                }
            };
            let rest = state::look(Mode::Rest, &Stage::default());
            let orbs = Orbs::new(&comp, &body.stage, tier).ok();
            let aura = Aura::new(&comp, &gfx, &body.depth).ok();
            let mut n = Box::new(Notch {
                hwnd,
                paint: Painter::new(comp, gfx, dpi),
                _surface: surface,
                body,
                shadow,
                dpi,
                win,
                screen_w,
                area,
                mode: Mode::Rest,
                look: rest,
                size: state::size(rest, dpi),
                first: true,
                tracking: false,
                hover_act: None,
                regions: Vec::new(),
                trail: Trail::default(),
                timer: Timer::new(25 * 60),
                session: nacre_core::focus::Session::default(),
                quick: None,
                qr_card: None,
                today_events: Vec::new(),
                meeting: None,
                agenda_tick: 0,
                focus_log: Vec::new(),
                t0: Instant::now(),
                last_sec: -1,
                battery: sys::battery(),
                charging_fresh: false,
                glance_idx: 0,
                sys_info: (nacre_platform::sys::cpu_times(), None, nacre_platform::sys::memory_load()),
                wifi_name: None,
                glance_cfg: crate::prefs::get().capsule,
                media: {
                    let hw = hwnd.0 as isize;
                    if std::env::var_os("NACRE_NO_MEDIA").is_some() {
                        let (commands, _) = std::sync::mpsc::channel();
                        let (_, snapshots) = std::sync::mpsc::channel();
                        Media { commands, snapshots }
                    } else if std::env::var_os("NACRE_FAKE_MEDIA").is_some() {
                        nacre_platform::media_fake::spawn(move || post(hw, WM_MEDIA))
                    } else {
                        media::spawn(move || post(hw, WM_MEDIA))
                    }
                },
                has_media: false,
                title: String::new(),
                artist: String::new(),
                playing: false,
                pos_ms: 0,
                dur_ms: 0,
                pos_at: Instant::now(),
                can_seek: false,
                cover: None,
                art: None,
                art_small: None,
                tint: None,
                loopback: None,
                live_vis: views::Live::default(),
                grab: None,
                canvas: None,
                entry: show::Entry::Fresh,
                mouse: None,
                ticked: Vec::new(),
                spun: 0,
                zone: 0,
                glow: None,
                album: String::new(),
                lyr_worker: {
                    let hw = hwnd.0 as isize;
                    nacre_platform::lyrics::spawn(crate::paths::config_dir().join("lyrics"), move || post(hw, WM_LYRICS))
                },
                lyr: None,
                lyr_state: LyrState::Idle,
                lyr_key: String::new(),
                lyr_track: String::new(),
                lyr_idx: None,
                shelf: nacre_core::notch::shelf::Shelf::new(24),
                shelf_icons: std::collections::HashMap::new(),
                rack: rack::Rack::default(),
                shelf_asked: std::collections::HashSet::new(),
                shelf_worker: None,
                dnd: std::rc::Rc::new(std::cell::RefCell::new(Vec::new())),
                _drop_target: None,
                drop_zone: None,
                pending: Vec::new(),
                menu: None,
                menu_item: None,
                orbs,
                aura,
                idle: Idle::default(),
                scene: None,
                sheet: None,
                held: false,
                typing: field::Typing::default(),
                alerts: alert::Alerts::new(),
                privacy: (false, false),
                dl_watch: None,
                dl: None,
                dl_done: None,
                dl_rate: Default::default(),
                agenda: None,
                send: None,
                send_err: false,
                media_app: String::new(),
                app_icons: std::collections::HashMap::new(),
                vis: opts.mode,
                reserved: false,
                island_shape: crate::prefs::get().notch_island,
                off: !crate::prefs::get().notch_enabled,
                shown: true,
                starting: true,
                overlap: overlap::Overlap::default(),
                grace: false,
                edge_armed: false,
                strip: None,
                tier,
                glass_override: opts.glass,
                pills: Pills::default(),
                _bt: None,
            });
            n.refresh();
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(n) as isize);
            NOTCH_HWND.store(hwnd.0 as isize, Ordering::Relaxed);
            crate::services::register_island(hwnd);
            tracker::install(on_windows_changed);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            timer(hwnd, T_START, 1600);
            timer(hwnd, T_MINUTE, nacre_platform::time::ms_to_next_minute());
            timer(hwnd, T_PRIVACY, 1500);
            timer(hwnd, T_TODO, 2500);
            with(hwnd, |d| {
                d._bt = Some(nacre_platform::devices::watch_bluetooth(|name, on| {
                    let sub = match (on, crate::prefs::get().lang) {
                        (true, nacre_core::i18n::Lang::En) => "Connected",
                        (false, nacre_core::i18n::Lang::En) => "Disconnected",
                        (true, nacre_core::i18n::Lang::Es) => "Conectado",
                        (false, nacre_core::i18n::Lang::Es) => "Desconectado",
                        (true, nacre_core::i18n::Lang::Id) => "Tersambung",
                        (false, nacre_core::i18n::Lang::Id) => "Terputus",
                    };
                    push_pill(PillKind::Device, &format!("bt:{name}"), &name, sub, Some(nacre_core::notch::pills::DEVICE_MS));
                }));
                d._drop_target = drop::register(hwnd, WM_DND, d.dnd.clone());
                if d._drop_target.is_none() {
                    log::line("notch", "seret-taruh tidak tersedia");
                }
                d.place_shadow_window();
                if d.vis != Vis::Always {
                    d.strip = Strip::new(hwnd, STRIP_ENTER, STRIP_LEAVE).ok().map(|s| s.on_file_drag(STRIP_DRAG));
                    d.place_strip();
                }
                if opts.reserve && !d.off && !crate::prefs::get().menubar {
                    d.set_reserved(true);
                }
                d.load_focus();
                d.refresh_glance_data(true);
                d.request_today();
                d.publish_notch();
                d.update_visibility();
                d.sync_download_watch();
            });
            crate::prefs::listen(hwnd);
            if ["NACRE_TEST_SEND", "NACRE_TEST_OPEN", "NACRE_TEST_QUICK", "NACRE_TEST_QR", "NACRE_TEST_SHELF", "NACRE_TEST_ALERT"].iter().any(|k| std::env::var_os(k).is_some()) {
                timer(hwnd, T_TESTSEND, 2500);
            }
            log::line("notch", &format!("dibuat tier={tier:?} dpi={dpi} jendela={win:?} layar_w={screen_w}"));
            Ok(hwnd)
        }
    }

    fn now_ms(&self) -> i64 {
        self.t0.elapsed().as_millis() as i64
    }

    fn x0(&self) -> f32 {
        ((self.win.0 as f32 - self.size.w) / 2.0).floor()
    }

    fn feed_now(&self) -> Now {
        let focus = matches!(self.timer.phase, Phase::Running | Phase::Paused);
        Now {
            meeting: self.meeting.is_some(),
            music: self.has_media,
            focus,
            focus_ending: self.timer.phase == Phase::Running && self.timer.remaining_secs(self.now_ms()) <= 60,
            download: (crate::prefs::get().notch_downloads && (self.dl.is_some() || self.dl_done.is_some())) || self.send_compact().is_some(),
            shelf: !self.shelf.is_empty(),
            apps: self.alerts.groups().len().min(feed::MAX_APPS as usize) as u8,
        }
    }

    fn live(&self) -> Live {
        let s = crate::prefs::get();
        let n = self.glance_active().len();
        Live {
            now: self.feed_now(),
            lyric: s.lyrics_compact && self.playing && self.lyr.as_ref().is_some_and(|l| l.synced),
            charging: self.charging_fresh,
            pill: self.pills.current(self.now_ms()).is_some(),
            glance: s.notch_idle == 0 && n > 0,
            glance_pair: self.glance_pair(n),
        }
    }

    fn arrange(&mut self) -> Look {
        let now = self.feed_now();
        let scene = self.scene.map_or_else(|| scene::first(&now), |s| scene::stay(s, &now));
        if self.mode == Mode::Open {
            self.scene = Some(scene);
        }
        let (act, around) = state::activity(&self.live());
        let wide = match self.pills.current(self.now_ms()) {
            Some(p) if act == Some(Activity::Pill) => compact::pill_width(&self.paint, &p.title, &p.sub),
            _ => 0.0,
        };
        let lyrics = self.lyr.as_ref().is_some_and(|l| !l.is_empty());
        let tasks = crate::tasks::with(|l| l.board(&self.held_ticks()).len()).min(scene::MAX_TASKS as usize) as u8;
        let look = state::look(self.mode, &Stage { act, card: self.alerts.card(), sheet: self.sheet, scene, lyrics, tasks, wide });
        self.idle = if look.view.big() || matches!(look.view, View::Card(_)) { Idle::default() } else { around };
        look
    }

    fn start_send(&mut self, paths: Vec<String>) {
        if paths.is_empty() {
            return;
        }
        self.rack.flip = false;
        self.prepare_send(paths, sheets::CODE_INK);
        self.open_sheet(Sheet::Send);
    }

    fn prepare_send(&mut self, paths: Vec<String>, side: f32) -> bool {
        self.send = None;
        let lang = crate::prefs::get().lang;
        let hw = self.hwnd.0 as isize;
        match nacre_platform::sendsrv::start(&paths, lang, move || post(hw, WM_SEND)) {
            Ok(server) => {
                let px = (side * self.dpi).floor();
                let qr = nacre_core::qr::encode(&server.url).and_then(|m| {
                    let bmp = nacre_core::qr::render(&m, px as u32, 0);
                    self.paint.gfx.surface_from_bgra(px as u32, px as u32, &bmp).ok()
                });
                let names = paths.iter().filter_map(|p| std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().to_string())).collect();
                let total = paths.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
                self.send = Some(SendSess {
                    server,
                    qr,
                    qr_px: px,
                    names,
                    prog: nacre_platform::sendsrv::Progress { total, ..Default::default() },
                    last: Instant::now(),
                    done_at: None,
                });
                self.send_err = false;
                timer(self.hwnd, T_SEND, 30_000);
            }
            Err(e) => {
                log::line("kirim", &format!("gagal memulai: {e}"));
                self.send_err = true;
            }
        }
        self.send.is_some()
    }

    fn open_sheet(&mut self, sheet: Sheet) {
        self.sheet = Some(sheet);
        self.held = true;
        match self.mode {
            Mode::Open => self.refresh(),
            Mode::Drop => self.dispatch(Event::Dropped),
            _ => self.dispatch(Event::Click),
        }
        self.watch_outside();
    }

    fn close_sheet(&mut self) {
        match self.sheet.take() {
            Some(Sheet::Send) => return self.stop_send(),
            Some(Sheet::Convert) => self.quick = None,
            Some(Sheet::Code) => self.qr_card = None,
            None => {}
        }
        self.after_sheet();
    }

    fn after_sheet(&mut self) {
        self.refresh();
        if !self.tracking && self.mode == Mode::Open {
            self.held = false;
            self.dispatch(Event::Leave);
        }
    }

    fn stop_send(&mut self) {
        if self.send.take().is_some() {
            log::line("kirim", "sesi diakhiri");
        }
        self.send_err = false;
        self.rack.flip = false;
        kill(self.hwnd, T_SEND);
        kill(self.hwnd, T_SENDDONE);
        if self.sheet == Some(Sheet::Send) {
            self.sheet = None;
        }
        self.after_sheet();
    }

    fn send_pinned(&self) -> bool {
        self.mode == Mode::Open && (self.sheet == Some(Sheet::Send) || self.rack.flip && self.scene == Some(Scene::Shelf))
    }

    fn on_send(&mut self) {
        let Some(s) = self.send.as_mut() else { return };
        let mut changed = false;
        while let Ok(p) = s.server.progress.try_recv() {
            s.prog = p;
            s.last = Instant::now();
            changed = true;
        }
        let n = s.names.len();
        if s.prog.files_done >= n && !s.prog.active && s.done_at.is_none() && s.prog.sent > 0 {
            s.done_at = Some(Instant::now());
            log::line("kirim", &format!("{n} berkas terkirim"));
            timer(self.hwnd, T_SENDDONE, nacre_core::notch::download::DONE_LINGER_MS);
        } else if s.prog.active {
            s.done_at = None;
        }
        if changed {
            self.refresh();
        }
    }

    fn send_compact(&self) -> Option<(f32, bool)> {
        let s = self.send.as_ref()?;
        let done = s.done_at.is_some_and(|t| t.elapsed().as_millis() < nacre_core::notch::download::DONE_LINGER_MS as u128);
        (s.prog.active || done).then(|| (nacre_core::notch::send::fraction(s.prog.sent, s.prog.total), done && !s.prog.active))
    }

    fn today() -> views::Date {
        let t = nacre_platform::time::local_now();
        (t.year, t.month, t.day)
    }

    fn on_agenda(&mut self) {
        let Some(a) = &self.agenda else { return };
        let today = Self::today();
        let mut today_list = None;
        while let Ok(ans) = a.answers.try_recv() {
            if ans.0 == today {
                today_list = Some(ans.1.unwrap_or_default());
            }
        }
        if let Some(list) = today_list {
            self.today_events = list;
            self.update_meeting();
        }
    }

    fn ensure_app_icon(&mut self) {
        let id = self.media_app.clone();
        if id.is_empty() || self.app_icons.contains_key(&id) {
            return;
        }
        let px = (48.0 * self.dpi).round() as i32;
        let bmp = nacre_platform::icons::load(&format!("shell:AppsFolder\\{id}"), px).or_else(|| {
            id.to_ascii_lowercase().ends_with(".exe").then(|| nacre_platform::wins::enumerate::exe_path_of_running(&id)).flatten().and_then(|p| nacre_platform::icons::load(&p, px))
        });
        let s = bmp.and_then(|b| self.paint.gfx.surface_from_bgra(b.w, b.h, &b.bgra).ok());
        self.app_icons.insert(id, s);
    }

    fn sync_download_watch(&mut self) {
        let on = crate::prefs::get().notch_downloads;
        if on && self.dl_watch.is_none() {
            let hw = self.hwnd.0 as isize;
            self.dl_watch = Some(nacre_platform::dlwatch::spawn(move || post(hw, WM_DOWNLOAD)));
        } else if !on && self.dl_watch.is_some() {
            self.dl_watch = None;
            self.dl = None;
            self.dl_done = None;
        }
    }

    fn on_download(&mut self) {
        let Some(w) = &self.dl_watch else { return };
        let mut changed = false;
        while let Ok(s) = w.snapshots.try_recv() {
            self.dl = nacre_core::notch::download::primary(&s.active).cloned();
            let now = self.now_ms();
            if let Some(d) = &self.dl {
                self.dl_rate.follow(d, now);
                timer(self.hwnd, T_STALL, nacre_core::notch::download::STALL_MS);
            }
            if self.dl.is_some() {
                self.dl_done = None;
            } else if let Some(f) = s.finished {
                log::line("unduhan", &format!("selesai ({:?})", f.source));
                self.dl_done = Some(f);
                timer(self.hwnd, T_DLDONE, nacre_core::notch::download::DONE_LINGER_MS);
            }
            changed = true;
        }
        if changed {
            self.refresh();
        }
    }

    fn download_view(&self) -> Option<views::DownloadView> {
        use nacre_core::notch::download::{amount, label, pace, size_parts};
        let (d, done) = match (&self.dl, &self.dl_done) {
            (Some(d), _) => (d, false),
            (None, Some(d)) => (d, true),
            _ => {
                let (part, done) = self.send_compact()?;
                let name = self.send_title();
                let value = format!("{}%", if done { 100 } else { ((part * 100.0) as u32).min(99) });
                let detail = if done { tr("Terkirim") } else { tr("Mengirim ke HP") };
                let big = (value.clone(), "");
                return Some(views::DownloadView { name, value, big, detail: detail.to_string(), frac: Some(if done { 1.0 } else { part }), done, up: true });
            }
        };
        let lang = crate::prefs::get().lang;
        let size = amount(d, lang);
        let value = if done { tr("Selesai").to_string() } else { d.percent.map_or(String::new(), |_| format!("{}%", label(d))) };
        let speed = self.dl_rate.speed().filter(|s| *s > 0);
        let detail = match speed {
            _ if done && size.is_empty() => tr("Selesai diunduh").to_string(),
            _ if done => format!("{}, {size}", tr("Selesai")),
            Some(s) => pace(s, d.percent.and_then(|p| self.dl_rate.left(d.bytes, p)), lang),
            None if size.is_empty() => tr("Mengunduh").to_string(),
            None => size,
        };
        let big = match d.percent {
            Some(_) if done => ("100%".to_string(), ""),
            Some(_) => (value.clone(), ""),
            None => size_parts(d.bytes, lang).unwrap_or_default(),
        };
        let frac = if done { Some(1.0) } else { d.percent.map(|p| p / 100.0) };
        Some(views::DownloadView { name: d.name.clone(), value, big, detail, frac, done, up: false })
    }

    fn send_title(&self) -> String {
        match self.send.as_ref().map(|s| s.names.as_slice()) {
            Some([one]) => one.clone(),
            Some(many) => views::count_text(many.len()),
            None => String::new(),
        }
    }

    fn glance_active(&self) -> Vec<glance::Item> {
        crate::prefs::get().capsule.active(|i| match i {
            glance::Item::Battery => self.battery.is_some(),
            glance::Item::System => self.sys_info.1.is_some() || self.sys_info.2.is_some(),
            glance::Item::Wifi => self.wifi_name.is_some(),
            glance::Item::Agenda => self.next_event().is_some(),
            _ => true,
        })
    }

    fn glance_pair(&self, n: usize) -> bool {
        let s = crate::prefs::get();
        glance::split_fits(s.capsule_layout, s.notch_scale, n)
    }

    fn next_event(&self) -> Option<(&str, u32)> {
        let n = nacre_platform::time::local_now();
        let now = n.hour * 60 + n.minute;
        self.today_events.iter().filter_map(|e| e.minute.filter(|m| *m >= now).map(|m| (e.title.as_str(), m))).min_by_key(|e| e.1)
    }

    fn refresh_glance_data(&mut self, full: bool) {
        let on = crate::prefs::get().capsule;
        let on = on.enabled();
        if on.contains(&glance::Item::System) {
            let now = nacre_platform::sys::cpu_times();
            if let (Some(prev), Some(cur)) = (self.sys_info.0, now) {
                self.sys_info.1 = Some(nacre_core::widgets::cpu_percent(prev, cur));
            }
            self.sys_info.0 = now.or(self.sys_info.0);
            self.sys_info.2 = nacre_platform::sys::memory_load();
        }
        if full {
            self.wifi_name = if on.contains(&glance::Item::Wifi) { nacre_platform::wifi::link().map(|l| l.0).filter(|n| !n.is_empty()) } else { None };
        }
    }

    fn glance_text(&self, item: glance::Item) -> String {
        let s = crate::prefs::get();
        let now = nacre_platform::time::local_now();
        let lang = s.lang;
        match item {
            glance::Item::Greeting => {
                let name = if s.greet_name.is_empty() { std::env::var("USERNAME").unwrap_or_default() } else { s.greet_name.as_str().to_string() };
                glance::greeting_text(s.greet_text.as_str(), &name, now.hour, lang)
            }
            glance::Item::Clock => glance::clock(now.hour, now.minute, s.clock_24h, lang),
            glance::Item::Date => {
                let wd = calendar::weekday(now.year, now.month, now.day) as usize;
                let days = nacre_core::i18n::weekday_labels(lang, false, calendar::weekday_labels(nacre_core::i18n::Lang::Id, false));
                let month: String = nacre_core::i18n::month_name(lang, now.month, calendar::month_name(now.month)).chars().take(3).collect();
                format!("{}, {} {}", days[wd], now.day, month)
            }
            glance::Item::Battery => self.battery.map_or(String::new(), |(p, _)| format!("{p}%")),
            glance::Item::System => glance::system_text(self.sys_info.1, self.sys_info.2),
            glance::Item::Wifi => self.wifi_name.clone().unwrap_or_default(),
            glance::Item::Agenda => self.next_event().map_or(String::new(), |(t, m)| format!("{t} \u{00B7} {}", glance::clock(m / 60, m % 60, s.clock_24h, lang))),
        }
    }

    fn sync_glance(&self) {
        let act = self.glance_active();
        let pair = self.look.view == View::Compact(Activity::GlancePair);
        let rest = matches!(self.look.view, View::Compact(Activity::Glance | Activity::GlancePair)) && !self.look.peek;
        let live_data = act.iter().any(|i| matches!(i, glance::Item::System | glance::Item::Clock));
        if rest && (glance::turns(act.len(), pair) > 1 || live_data) {
            let ms = std::env::var("NACRE_GLANCE_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(glance::ROTATE_MS);
            timer(self.hwnd, T_GLANCE, ms);
        } else {
            kill(self.hwnd, T_GLANCE);
        }
    }

    fn rotate_glance(&mut self) {
        self.refresh_glance_data(false);
        let act = self.glance_active();
        let n = glance::turns(act.len(), self.glance_pair(act.len()));
        if n <= 1 {
            self.glance_idx = 0;
            self.refresh();
            return;
        }
        self.glance_idx = glance::next(self.glance_idx, n);
        self.retire_content(120);
        let rise = 6.0 * self.dpi;
        if let Ok(g) = self.body.ghost.cast::<CompositionObject>() {
            let _ = keyframes(&self.paint.comp, &g, "Offset.Y", 0.0, -rise, 160, 0);
        }
        self.render();
        if let Ok(c) = self.body.content.cast::<CompositionObject>() {
            let comp = &self.paint.comp;
            let _ = self.body.content.SetScale(Vector3 { X: 1.0, Y: 1.0, Z: 1.0 });
            let _ = keyframes(comp, &c, "Opacity", 0.0, 1.0, 180, 60);
            let _ = keyframes(comp, &c, "Offset.Y", rise, 0.0, 220, 40);
        }
    }

    fn dispatch(&mut self, ev: Event) {
        let open_on = if crate::prefs::get().notch_hover_open { OpenOn::Hover } else { OpenOn::Click };
        let next = state::step(self.mode, ev, open_on, self.tracking);
        if next != self.mode {
            log::line("notch", &format!("{:?} --{ev:?}--> {next:?}", self.mode));
            let shut = self.mode == Mode::Open;
            self.mode = next;
            if shut {
                (self.scene, self.held) = (None, false);
                if self.sheet != Some(Sheet::Send) {
                    (self.sheet, self.quick, self.qr_card) = (None, None, None);
                }
                kill(self.hwnd, T_OUTSIDE);
                self.keep_card();
                self.drop_keys();
            }
            if next == Mode::Open {
                if has_unread() {
                    crate::notices::check();
                }
                self.alerts_hush();
            }
            self.refresh();
            self.update_visibility();
        }
    }

    fn refresh(&mut self) {
        self.sync_escape();
        let look = self.arrange();
        if look != self.look || self.first {
            self.transition(look);
        } else {
            self.place_orbs(false);
            self.render();
        }
    }

    fn transition(&mut self, new: Look) {
        let old = self.look;
        let first = self.first;
        self.first = false;
        self.look = new;
        let view_changed = old.view != new.view || first;
        let springy = (!first && !crate::prefs::get().reduce_motion).then(|| state::springs(old, new));
        let shrinking = self.canvas.as_ref().filter(|_| !new.view.big()).and_then(|v| v.cover());
        if let (true, Some((_, r))) = (new.view == View::Open(Scene::Music), &self.live_vis.cover) {
            self.entry = show::Entry::Cover(*r);
        }
        if view_changed && !first {
            let closing = old.view.big() && !new.view.big();
            let lands = matches!(new.view, View::Compact(Activity::Lyrics | Activity::Item(Scene::Music)));
            if let Some((v, _)) = shrinking.as_ref().filter(|_| lands) {
                let _ = v.SetOpacity(0.0);
            }
            self.retire_content(if closing { motion::CLOSE_FADE_MS } else { motion::SWAP_FADE_MS });
        }
        self.apply_size(springy);
        self.render();
        self.sync_glance();
        if view_changed && !first {
            if self.canvas.is_some() {
                self.steady();
            } else {
                self.intro(new.view.big() && !old.view.big());
            }
        }
        if let (Some((big, from)), Some((v, to))) = (shrinking, &self.live_vis.cover) {
            self.land(&big, from, v, *to);
        }
        self.keep_region();
    }

    fn apply_size(&mut self, springy: Option<(f32, u32)>) {
        let mut z = state::size(self.look, self.dpi);
        z.radius *= crate::prefs::round(crate::prefs::Role::Notch);
        z.w = z.w.min(self.win.0 as f32 - 16.0 * self.dpi).round();
        z.h = z.h.round();
        let gap = island_gap(self.dpi);
        if gap > 0.0 {
            z.radius = (z.h / 2.0).min(scene::RADIUS * self.dpi);
        }
        ISLAND_GAP.store(gap.to_bits(), std::sync::atomic::Ordering::Relaxed);
        self.body.set_island(gap, self.shown);
        if let Some(sh) = self.shadow.as_mut() {
            sh.set_island(gap, self.shown);
        }
        self.size = z;
        let x0 = self.x0();
        self.body.set_geometry(self.win, x0, z.w, z.h, z.radius, springy);
        let (blur, dy, op) = state::shadow(self.look);
        let over = if gap > 0.0 { 0.0 } else { self.body.top_over };
        if let Some(sh) = self.shadow.as_mut() {
            sh.follow(&self.paint.gfx, (x0, -over, z.w, z.h + over), z.radius, (blur * self.dpi, dy * self.dpi, op), springy);
        }
        self.light_up(springy);
        self.place_orbs(springy.is_some());
        self.set_region(true);
    }

    fn light_up(&mut self, springy: Option<(f32, u32)>) {
        let room = Room { x: self.x0(), w: self.size.w, h: self.size.h, wide: self.look.view == View::Open(Scene::Music) };
        let tint = match self.look.view {
            View::Open(Scene::Music) => Some(self.glow.unwrap_or(glow::of(Scene::Music))),
            View::Open(Scene::Messages) => Some(self.alerts.tint(self.held_card()).map_or(glow::of(Scene::Messages), glow::shades)),
            View::Open(s) => Some(glow::of(s)),
            View::Card(c) if c != scene::Card::App { hover: false } => Some(self.alerts.glow()),
            _ => None,
        };
        if let Some(a) = self.aura.as_mut() {
            match tint {
                Some(t) => a.show(t, room, self.dpi, springy),
                None => a.rest(),
            }
        }
    }

    fn place_orbs(&mut self, springy: bool) {
        let island = island_gap(self.dpi) > 0.0;
        let springy = springy && !crate::prefs::get().reduce_motion;
        let list = scene::scenes(&self.feed_now());
        let mid = (self.win.0 as f32 / 2.0).floor();
        let Some(o) = self.orbs.as_mut() else { return };
        let was: Vec<_> = o.areas(self.dpi, false).iter().map(|a| a.rect).collect();
        match self.look.view {
            View::Open(s) => o.open(&self.paint, &list, s, mid, self.size.h, springy),
            _ => {
                o.close();
                o.satellites(&self.paint, self.idle, mid, self.size.w, island, springy);
            }
        }
        let rects = o.rects();
        let moved = was != o.areas(self.dpi, false).iter().map(|a| a.rect).collect::<Vec<_>>();
        if moved {
            if let Some(sh) = self.shadow.as_mut() {
                sh.orbs(&self.paint.gfx, &rects, self.dpi, springy.then_some((motion::SWAP_RATIO, motion::SWAP_PERIOD_MS)));
            }
            self.set_region(true);
            self.keep_region();
        }
    }

    fn set_region(&mut self, moving: bool) {
        let gap = island_gap(self.dpi);
        let e = self.body.ear;
        let body = (self.x0() - e, 0.0, self.size.w + 2.0 * e, gap + self.size.h);
        let (x, y, w, h) = if moving { self.trail.step(body) } else { self.trail.rest(body) };
        let r = (x.max(0.0), y.max(0.0), (x + w).min(self.win.0 as f32), y + h);
        let areas = self.orbs.as_ref().map(|o| o.areas(self.dpi, moving)).unwrap_or_default();
        unsafe {
            let rgn = CreateRectRgn(r.0 as i32, r.1 as i32, r.2.ceil() as i32, r.3.ceil() as i32);
            for a in areas {
                let (x, y, w, h) = a.rect;
                let (l, t, r, b) = (x.floor() as i32, (y + gap).max(0.0).floor() as i32, (x + w).ceil() as i32, (y + gap + h).ceil() as i32);
                let extra = CreateRoundRectRgn(l, t, r + 1, b + 1, a.round as i32, a.round as i32);
                CombineRgn(Some(rgn), Some(rgn), Some(extra), RGN_OR);
                let _ = DeleteObject(extra.into());
            }
            SetWindowRgn(self.hwnd, Some(rgn), true);
        }
    }

    fn settle_region(&mut self) {
        if let Some(o) = self.orbs.as_mut() {
            o.settled();
        }
        self.set_region(false);
    }

    fn render(&mut self) {
        let c = self.body.content.clone();
        let before = self.hover_act.and_then(|a| self.regions.iter().find(|r| r.action == a)).and_then(|r| r.vis.clone());
        self.regions.clear();
        let f = Frame { x0: self.x0(), w: self.size.w, h: self.size.h };
        let now_ms = self.now_ms();
        let glance: Vec<(glance::Item, String)> = if matches!(self.look.view, View::Compact(Activity::Glance | Activity::GlancePair)) {
            let act = self.glance_active();
            let pair = self.look.view == View::Compact(Activity::GlancePair);
            glance::shown(&act, self.glance_idx, pair).into_iter().map(|i| (i, self.glance_text(i))).collect()
        } else {
            Vec::new()
        };
        self.live_vis = views::Live::default();
        if self.mode == Mode::Open {
            self.load_shelf_icons();
        }
        if self.has_media && self.art.is_none() {
            self.ensure_app_icon();
        }
        let send = match &self.send {
            Some(ss) => {
                let title = format!("{}, {}", self.send_title(), nacre_core::fileinfo::size(ss.prog.total, crate::prefs::get().lang != nacre_core::i18n::Lang::En));
                let frac = nacre_core::notch::send::fraction(ss.prog.sent, ss.prog.total);
                let done = ss.done_at.is_some() && !ss.prog.active;
                let status = if done {
                    format!("{} \u{2713}", crate::prefs::tr("Terkirim"))
                } else if ss.prog.active || ss.prog.sent > 0 {
                    format!("{} {}%", crate::prefs::tr("Mengirim"), (frac * 100.0).floor() as u32)
                } else {
                    crate::prefs::tr("Menunggu HP\u{2026}").to_string()
                };
                Some(views::SendView { qr: ss.qr.as_ref(), qr_px: ss.qr_px, title, status, frac, done, error: false })
            }
            None if self.send_err => Some(views::SendView { qr: None, qr_px: 0.0, title: String::new(), status: String::new(), frac: 0.0, done: false, error: true }),
            None => None,
        };
        let app_icon = if self.art.is_none() { self.app_icons.get(&self.media_app).and_then(|s| s.as_ref()) } else { None };
        let pos_ms = self.position_ms();
        let media = self.has_media.then(|| MediaView {
            title: &self.title,
            artist: &self.artist,
            playing: self.playing,
            pos_ms,
            dur_ms: self.dur_ms,
            can_seek: self.can_seek,
            art: self.art.as_ref().or(app_icon),
            small: self.art_small.as_ref().or(app_icon),
            tint: self.tint,
        });
        let lyrics = LyricsView { lines: self.lyr.as_ref(), pos_ms };
        let shelf = self.shelf.items().iter().map(|i| views::FileView { path: &i.path, name: i.name(), art: self.shelf_icons.get(&i.path) }).collect();
        let groups = self.alerts.groups();
        let open = matches!(self.look.view, View::Open(_));
        let d = Data {
            battery: self.battery,
            timer: &self.timer,
            now_ms,
            glance,
            media,
            lyrics,
            shelf,
            rack: views::RackView { pick: self.rack_pick(), flip: self.rack.flip, lost: self.rack.lost },
            deck: if self.look.view == View::Open(Scene::Messages) { self.alerts.deck(self.held_card()) } else { views::DeckView::default() },
            drop_zone: self.drop_zone,
            send_zone: crate::prefs::get().notch_send,
            privacy: self.privacy,
            download: self.download_view(),
            send,
            pill: self.pills.current(now_ms).map(|p| views::PillView { kind: p.kind, title: p.title.clone(), sub: p.sub.clone(), swatch: p.key.strip_prefix("color:").and_then(nacre_core::clipstack::parse_color) }),
            focus: self.focus_view(),
            quick: Self::quick_view(&self.quick, &self.shelf_icons),
            qr: self.qr_card.as_ref().map(|(t, s, px)| views::QrView { surface: s.as_ref(), px: *px, text: t }),
            meeting: self.meeting.as_ref().map(|(s, w)| views::MeetingView { title: s.title.clone(), when: *w, span: Self::meeting_span(s), link: s.link.is_some() }),
            tasks: self.tasks_view(open),
            field: self.typing.view(),
            apps: alert::apps(&groups, &self.alerts),
            card: self.alerts.view(&self.paint),
            grab: self.grab,
            mouse: self.mouse,
        };
        let view = self.look.view;
        let old = self.canvas.take();
        let kept = old.as_ref().is_some_and(|v| v.fits(view, f));
        let mut fresh = false;
        self.canvas = if kept {
            old
        } else {
            if let Some(v) = old {
                if let Some((_, r)) = v.cover().filter(|_| view == v.view) {
                    self.entry = show::Entry::Cover(r);
                }
                v.close();
            }
            fresh = true;
            if let Ok(k) = c.Children() {
                let _ = k.RemoveAll();
            }
            show::Canvas::open(&mut self.paint, &c, view, &d, f)
        };
        match self.canvas.as_mut() {
            Some(v) => {
                self.regions = v.sync(&mut self.paint, &d, f);
                if fresh {
                    v.enter(&self.paint.comp, self.entry, f, self.dpi);
                }
            }
            None => views::draw(&mut self.paint, &c, self.look, f, &d, &mut self.regions, &mut self.live_vis),
        }
        self.entry = show::Entry::Fresh;
        if let Some(o) = self.orbs.as_mut() {
            o.paint(&mut self.paint, &d);
        }
        if let Some(r) = self.hover_act.and_then(|a| self.regions.iter().find(|r| r.action == a)) {
            if let Some(v) = r.vis.as_ref().filter(|v| before.as_ref() != Some(*v)) {
                let k = hover_scale(r.action);
                let _ = v.SetCenterPoint(Vector3 { X: r.x + r.w / 2.0, Y: r.y + r.h / 2.0, Z: 0.0 });
                let _ = v.SetScale(Vector3 { X: k, Y: k, Z: 1.0 });
            }
            if let Some(v) = &r.fill {
                let _ = v.SetOpacity(1.0);
            }
        }
        let ring = self.canvas.as_ref().map_or(c, |v| v.over.clone());
        self.draw_ring(&ring);
        self.sync_visualizer();
        self.sync_progress();
    }

    fn draw_ring(&mut self, c: &windows::UI::Composition::ContainerVisual) {
        let Some(a) = self.typing.ring else { return };
        let Some(r) = self.regions.iter().find(|r| r.action == a) else {
            self.typing.ring = None;
            return;
        };
        let line = (2.0 * self.dpi).round().max(1.0);
        let gap = if r.fill.is_some() { 0.0 } else { line };
        let at = nacre_core::mission::Rect { x: r.x - gap, y: r.y - gap, w: r.w + 2.0 * gap, h: r.h + 2.0 * gap };
        let radius = (at.h / 2.0).min(18.0 * self.dpi);
        if let Ok(v) = crate::mission::outline(&self.paint.comp, at, radius, line, views::rgb(crate::prefs::accent(), 255)) {
            let _ = c.Children().and_then(|k| k.InsertAtTop(&v));
        }
    }

    fn quick_view<'a>(quick: &'a Option<QuickSess>, icons: &'a std::collections::HashMap<String, rack::Thumb>) -> Option<views::QuickView<'a>> {
        use nacre_core::quick::{is_image, Op};
        let q = quick.as_ref()?;
        let first = q.paths.first()?;
        let name = std::path::Path::new(first).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let images = q.paths.iter().filter(|p| is_image(p)).count();
        let every = |ext: &[&str]| q.paths.iter().all(|p| ext.iter().any(|e| p.to_lowercase().ends_with(e)));
        let fits = |op: Op| match op {
            Op::Zip => true,
            Op::Half => images > 0,
            Op::Jpg => images > 0 && !every(&[".jpg", ".jpeg"]),
            Op::Png => images > 0 && every(&[".jpg", ".jpeg"]),
        };
        let ops = Op::ALL.iter().enumerate().filter(|(_, op)| fits(**op)).map(|(i, _)| i as u8).collect();
        Some(views::QuickView {
            name: if q.paths.len() > 1 { format!("{name} +{}", q.paths.len() - 1) } else { name },
            art: icons.get(first).map(|t| &t.surface),
            ops,
            busy: q.busy,
            status: q.status.clone(),
        })
    }

    fn meeting_span(s: &nacre_core::quick::Slot) -> String {
        use nacre_core::i18n::Lang;
        let p = crate::prefs::get();
        let clock = |m: u32| glance::clock(m / 60 % 24, m % 60, p.clock_24h, p.lang);
        let (mut a, b) = (clock(s.start), clock(s.start + s.minutes));
        for half in [" AM", " PM"] {
            if a.ends_with(half) && b.ends_with(half) {
                a.truncate(a.len() - half.len());
            }
        }
        match p.lang {
            Lang::Id => format!("{a} sampai {b}"),
            Lang::En => format!("{a} to {b}"),
            Lang::Es => format!("{a} a {b}"),
        }
    }

    fn held_ticks(&self) -> Vec<u32> {
        self.ticked.iter().map(|(id, _)| *id).collect()
    }

    fn tick_task(&mut self, id: u32) {
        self.ticked.retain(|(k, _)| *k != id);
        let done = crate::tasks::with(|l| {
            l.toggle(id);
            l.get(id).is_some_and(|t| t.done)
        });
        if done {
            self.ticked.push((id, Instant::now()));
            timer(self.hwnd, T_TICKED, TICKED_MS as u32);
        }
        crate::tasks::changed();
        self.refresh();
    }

    fn drop_ticks(&mut self) {
        self.ticked.retain(|(_, at)| at.elapsed().as_millis() < TICKED_MS as u128);
        if let Some(at) = self.ticked.iter().map(|(_, at)| *at).min() {
            timer(self.hwnd, T_TICKED, (TICKED_MS.saturating_sub(at.elapsed().as_millis() as u64) as u32).max(10));
        }
        self.refresh();
    }

    fn tasks_view(&self, open: bool) -> views::TasksView {
        crate::tasks::with(|l| {
            let board = l.board(&self.held_ticks());
            views::TasksView { open: l.open_count(), done: l.tasks.len() - l.open_count(), total: board.len(), rows: if open { Self::todo_rows(&board) } else { Vec::new() } }
        })
    }

    fn retire_content(&mut self, ms: u32) {
        let go = || -> windows_core::Result<()> {
            let kids = self.body.content.Children()?;
            let old: Vec<Visual> = kids.clone().into_iter().collect();
            let ghost = self.body.ghost.Children()?;
            ghost.RemoveAll()?;
            self.body.ghost.SetOffset(Vector3 { X: 0.0, Y: 0.0, Z: 0.0 })?;
            for v in &old {
                kids.Remove(v)?;
                ghost.InsertAtTop(v)?;
            }
            let g: CompositionObject = self.body.ghost.cast()?;
            keyframes(&self.paint.comp, &g, "Opacity", 1.0, 0.0, ms, 0)
        };
        let _ = go();
        self.canvas = None;
        timer(self.hwnd, T_GHOST, 260);
    }

    fn steady(&self) {
        let c = &self.body.content;
        for prop in ["Opacity", "Scale.X", "Scale.Y", "Offset.Y"] {
            crate::motion::stop(c, prop);
        }
        let _ = c.SetOpacity(1.0);
        let _ = c.SetScale(Vector3 { X: 1.0, Y: 1.0, Z: 1.0 });
        let _ = c.SetOffset(Vector3 { X: 0.0, Y: 0.0, Z: 0.0 });
    }

    fn land(&self, big: &windows::UI::Composition::ContainerVisual, from: scene::Rect, small: &windows::UI::Composition::ContainerVisual, to: scene::Rect) {
        let comp = &self.paint.comp;
        self.steady();
        if let Ok(all) = self.body.content.Children() {
            for v in all.into_iter().filter(|v| small.cast::<Visual>().is_ok_and(|s| s != *v)) {
                let _ = crate::motion::scalar_by(comp, &v, "Opacity", Some(0.0), v.Opacity().unwrap_or(1.0), crate::motion::Move::new(220, 160, crate::motion::SOFT));
            }
        }
        show::fly(comp, small, from, to);
        if let Some(v) = self.art.as_ref().and_then(|a| self.paint.image(small, a, 0.0, 0.0, to.2, to.3, 5.0 * self.dpi)) {
            let _ = crate::motion::scalar(comp, &v, "Opacity", 1.0, 0.0, 520);
        }
        let _ = big.SetOpacity(0.0);
    }

    fn paint_cover(&mut self) {
        let Some(b) = &self.cover else { return };
        let make = |pt: f32| {
            let n = ((pt * self.dpi).round() as u32).min(b.w).max(1);
            self.paint.gfx.surface_from_bgra(n, n, &nacre_core::shot::downscale(&b.bgra, b.w, b.h, n, n)).ok()
        };
        (self.art, self.art_small) = (make(150.0), make(20.0));
    }

    fn intro(&self, opening: bool) {
        let go = || -> windows_core::Result<()> {
            let c: CompositionObject = self.body.content.cast()?;
            let comp = &self.paint.comp;
            if opening {
                let cx = self.x0() + self.size.w / 2.0;
                self.body.content.SetCenterPoint(Vector3 { X: cx, Y: 0.0, Z: 0.0 })?;
                let (d, ms) = (motion::CONTENT_DELAY_MS, motion::CONTENT_FADE_MS);
                keyframes(comp, &c, "Opacity", 0.0, 1.0, ms, d)?;
                keyframes(comp, &c, "Scale.X", motion::CONTENT_SCALE_FROM, 1.0, ms + 60, d)?;
                keyframes(comp, &c, "Scale.Y", motion::CONTENT_SCALE_FROM, 1.0, ms + 60, d)?;
                keyframes(comp, &c, "Offset.Y", -motion::CONTENT_RISE_DP * self.dpi, 0.0, ms + 60, d)
            } else {
                self.body.content.SetScale(Vector3 { X: 1.0, Y: 1.0, Z: 1.0 })?;
                self.body.content.SetOffset(Vector3 { X: 0.0, Y: 0.0, Z: 0.0 })?;
                keyframes(comp, &c, "Opacity", 0.0, 1.0, 150, 50)
            }
        };
        let _ = go();
    }

    fn position_ms(&self) -> i64 {
        let extra = if self.playing { self.pos_at.elapsed().as_millis() as i64 } else { 0 };
        let p = self.pos_ms + extra;
        if self.dur_ms > 0 {
            p.clamp(0, self.dur_ms)
        } else {
            p.max(0)
        }
    }

    fn on_media(&mut self) {
        let mut changed = false;
        while let Ok(s) = self.media.snapshots.try_recv() {
            changed = true;
            self.has_media = s.has_media;
            self.title = s.title;
            self.artist = s.artist;
            self.album = s.album;
            self.media_app = s.app;
            self.playing = s.playing;
            self.pos_ms = s.position_ms;
            self.dur_ms = s.duration_ms;
            self.pos_at = Instant::now();
            self.can_seek = s.can_seek;
            match s.art {
                ArtUpdate::Unchanged => {}
                ArtUpdate::None => {
                    (self.cover, self.art, self.art_small, self.tint) = (None, None, None, None);
                    self.glow = None;
                }
                ArtUpdate::New(b) => {
                    self.tint = nacre_core::notch::tint::from_art(&b.bgra, b.w, b.h);
                    self.glow = nacre_core::notch::tint::palette(&b.bgra, b.w, b.h);
                    self.cover = Some(b);
                    self.paint_cover();
                }
            }
        }
        if changed {
            let track = if self.has_media { format!("{}\u{1}{}", self.title, self.artist) } else { String::new() };
            if track != self.lyr_track {
                self.lyr_track = track;
                self.request_lyrics();
            }
            self.refresh();
            self.schedule_lyric();
        }
    }

    fn request_lyrics(&mut self) {
        self.lyr = None;
        self.lyr_idx = None;
        if !self.has_media {
            self.lyr_state = LyrState::Idle;
            self.lyr_key.clear();
            return;
        }
        let (title, artist) = nacre_core::notch::lrclib::clean(&self.title, &self.artist);
        let track = nacre_core::notch::lrclib::Track {
            title,
            artist,
            album: self.album.clone(),
            duration_s: (self.dur_ms > 0).then(|| ((self.dur_ms + 500) / 1000) as u32),
        };
        self.lyr_key = nacre_core::notch::lrclib::cache_key(&track);
        self.lyr_state = LyrState::Loading;
        let online = crate::prefs::get().lyrics_online;
        let _ = self.lyr_worker.requests.send(nacre_platform::lyrics::Request { track, online });
    }

    fn on_lyrics(&mut self) {
        let mut got = false;
        while let Ok(a) = self.lyr_worker.answers.try_recv() {
            if a.key != self.lyr_key {
                continue;
            }
            got = true;
            let parsed = a.text.map(|t| nacre_core::notch::lyrics::parse(&t)).filter(|l| !l.is_empty());
            self.lyr_state = if parsed.is_some() { LyrState::Ready } else { LyrState::Missing };
            log::line("lirik", &format!("{:?} sumber={:?} baris={}", self.lyr_state, a.source, parsed.as_ref().map_or(0, |l| l.lines.len())));
            self.lyr = parsed;
            self.lyr_idx = None;
        }
        if got {
            self.refresh();
            self.schedule_lyric();
        }
    }

    fn schedule_lyric(&self) {
        kill(self.hwnd, T_LYRIC);
        let Some(l) = &self.lyr else { return };
        if !l.synced || !self.playing {
            return;
        }
        let pos = self.position_ms();
        if let Some(next) = l.next_change_ms(pos) {
            timer(self.hwnd, T_LYRIC, ((next - pos).max(10) + 15).min(60_000) as u32);
        }
    }

    fn on_lyric_tick(&mut self) {
        let pos = self.position_ms();
        let idx = self.lyr.as_ref().and_then(|l| l.index_at(pos));
        if idx != self.lyr_idx {
            self.lyr_idx = idx;
            if self.look.view == View::Compact(Activity::Lyrics) {
                self.swap_lyric();
            } else if self.look.view == View::Open(Scene::Music) {
                self.render();
            }
        }
        self.schedule_lyric();
    }

    fn swap_lyric(&mut self) {
        let rise = state::motion::LYRIC_RISE_DP * self.dpi;
        let ms = state::motion::LYRIC_SWAP_MS;
        if let Some(old) = self.live_vis.lyric.take() {
            let go = || -> windows_core::Result<()> {
                let ghost = self.body.ghost.Children()?;
                ghost.RemoveAll()?;
                self.body.ghost.SetOffset(Vector3 { X: 0.0, Y: 0.0, Z: 0.0 })?;
                self.body.content.Children()?.Remove(&old)?;
                ghost.InsertAtTop(&old)?;
                let g: CompositionObject = self.body.ghost.cast()?;
                keyframes(&self.paint.comp, &g, "Opacity", 1.0, 0.0, ms, 0)?;
                keyframes(&self.paint.comp, &g, "Offset.Y", 0.0, -rise, ms, 0)
            };
            let _ = go();
            timer(self.hwnd, T_GHOST, ms + 60);
        }
        self.render();
        if let Some(v) = &self.live_vis.lyric {
            if let (Ok(o), Ok(at)) = (v.cast::<CompositionObject>(), v.Offset()) {
                let comp = &self.paint.comp;
                let _ = keyframes(comp, &o, "Opacity", 0.0, 1.0, ms, 40);
                let _ = keyframes(comp, &o, "Offset.Y", at.Y + rise, at.Y, ms + 40, 0);
            }
        }
    }

    fn sync_visualizer(&mut self) {
        let want = self.has_media && self.playing && self.shown && !self.overlap.fullscreen && !self.off;
        if want && self.loopback.is_none() {
            let hw = self.hwnd.0 as isize;
            self.loopback = Some(loopback::start(move || post(hw, WM_BANDS)));
        } else if !want && self.loopback.is_some() {
            self.loopback = None;
        }
    }

    fn on_bands(&mut self) {
        use nacre_core::theme::{quantize, VisStyle};
        let b = loopback::latest();
        let spec = loopback::spectrum();
        let prefs = crate::prefs::get();
        let n = self.live_vis.bars.len();
        for (i, bar) in self.live_vis.bars.iter().enumerate() {
            let raw = match self.live_vis.vis {
                VisStyle::Bars => b.get(i).copied().unwrap_or(0.0),
                VisStyle::Spectrum => spec.get(i).copied().unwrap_or(0.0),
                VisStyle::Wave => {
                    let half = (n.max(1) - 1) as f32 / 2.0;
                    let k = ((i as f32 - half).abs() / half.max(1.0) * (spec.len() - 1) as f32).round() as usize;
                    spec.get(k).copied().unwrap_or(0.0)
                }
                VisStyle::Dots => {
                    let k = i * 2;
                    (spec.get(k).copied().unwrap_or(0.0) + spec.get(k + 1).copied().unwrap_or(0.0)) / 2.0
                }
            };
            let v = if prefs.reduce_motion { 0.35 } else { quantize(raw.clamp(0.0, 1.0), prefs.preset) };
            if self.live_vis.vis == VisStyle::Dots {
                let s = 0.55 + 0.75 * v;
                let _ = bar.SetScale(Vector3 { X: s, Y: s, Z: 1.0 });
                let _ = bar.SetOpacity(0.35 + 0.65 * v);
            } else {
                let _ = bar.SetScale(Vector3 { X: 1.0, Y: 0.25 + 0.75 * v, Z: 1.0 });
            }
        }
    }

    fn sync_progress(&self) {
        if self.look.view == View::Open(Scene::Music) && self.playing && self.grab.is_none() {
            timer(self.hwnd, T_PROGRESS, 1000);
        } else {
            kill(self.hwnd, T_PROGRESS);
        }
    }

    fn load_shelf_icons(&mut self) {
        let seen = nacre_core::notch::fan::window(self.shelf.len(), self.rack_pick());
        let want: Vec<String> = self.shelf.items().get(seen).unwrap_or(&[]).iter().map(|i| i.path.clone()).filter(|p| !self.shelf_asked.contains(p)).collect();
        self.ask_thumbs(want);
    }

    fn ask_thumbs(&mut self, mut want: Vec<String>) {
        want.retain(|p| !self.shelf_asked.contains(p));
        want.sort_by_key(|p| p.starts_with("\\\\") || p.starts_with("//"));
        if want.is_empty() {
            return;
        }
        if self.shelf_worker.is_none() {
            let hw = self.hwnd.0 as isize;
            let px = (128.0 * self.dpi).round() as i32;
            self.shelf_worker = Some(nacre_platform::icons::spawn_thumb_worker(px, move || post(hw, WM_SHELFICON)));
        }
        if let Some(w) = &self.shelf_worker {
            for p in want {
                if w.requests.send(p.clone()).is_ok() {
                    self.shelf_asked.insert(p);
                }
            }
        }
    }

    fn on_shelf_icons(&mut self) {
        let mut got = false;
        if let Some(w) = &self.shelf_worker {
            while let Ok((path, bmp)) = w.results.try_recv() {
                if let Some(b) = bmp {
                    if let Ok(s) = self.paint.gfx.surface_from_bgra(b.w, b.h, &b.bgra) {
                        let full = nacre_core::shot::fills(&b.bgra, b.w, b.h);
                        self.shelf_icons.insert(path, rack::Thumb { surface: s, full, bitmap: b });
                        got = true;
                    }
                }
            }
        }
        if got && self.mode == Mode::Open {
            self.render();
        }
    }

    fn zone_at(&self, x: f32, y: f32) -> Option<usize> {
        self.regions.iter().find(|r| matches!(r.action, Action::Zone(_)) && r.hit(x, y)).and_then(|r| match r.action {
            Action::Zone(i) => Some(i),
            _ => None,
        })
    }

    fn on_dnd(&mut self, kind: usize, lp: LPARAM) {
        let (sx, sy) = ((lp.0 as u32 & 0xFFFF) as u16 as i16 as f32, ((lp.0 as u32 >> 16) & 0xFFFF) as u16 as i16 as f32);
        let (cx, cy) = (sx - self.win_x() as f32, sy - self.area.y as f32);
        if self.rack.away {
            return;
        }
        match kind {
            drop::ENTER => {
                self.drop_zone = None;
                self.close_card();
                self.dispatch(Event::DragEnter);
                self.drop_zone = self.zone_at(cx, cy);
                self.render();
            }
            drop::OVER => {
                let z = self.zone_at(cx, cy);
                if z != self.drop_zone {
                    self.drop_zone = z;
                    self.render();
                }
            }
            drop::LEAVE => {
                self.drop_zone = None;
                self.dispatch(Event::DragLeave);
            }
            drop::DROP => {
                let zone = self.zone_at(cx, cy).unwrap_or(0);
                let paths = self.dnd.borrow().clone();
                self.drop_zone = None;
                log::line("notch", &format!("ditaruh {} berkas di zona {zone}", paths.len()));
                if zone == 0 {
                    for p in &paths {
                        self.shelf.add(p);
                    }
                    self.sheet = None;
                    self.scene = Some(Scene::Shelf);
                    self.dispatch(Event::Dropped);
                } else if zone == 1 {
                    self.start_send(paths);
                } else {
                    self.start_quick(paths);
                }
            }
            _ => {}
        }
    }

    fn shelf_menu(&mut self, i: usize, x: f32, y: f32) {
        let items = vec![
            MItem::action(1, tr("Buka"), true),
            MItem::action(6, tr("Buka dengan\u{2026}"), true),
            MItem::action(2, tr("Tampilkan di folder"), true),
            MItem::action(3, tr("Salin jalur"), true),
            MItem::action(7, tr("Salin ke\u{2026}"), true),
            MItem::action(5, tr("Kirim ke HP"), crate::prefs::get().notch_send),
            MItem::action(8, tr("Ubah"), true),
            MItem::separator(),
            MItem::action(4, tr("Hapus dari Rak"), true),
            MItem::action(9, tr("Kosongkan"), true),
        ];
        self.pick_file(i);
        self.menu_item = Some(i);
        self.show_menu(items, x, y);
    }

    fn show_menu(&mut self, items: Vec<MItem>, x: f32, y: f32) {
        if self.menu.is_none() {
            match Menu::new(&self.paint.comp, self.hwnd, self.dpi, Tier::Full) {
                Ok(m) => self.menu = Some(m),
                Err(_) => return,
            }
        }
        let (wx, wy) = (self.win_x(), self.area.y + island_gap(self.dpi) as i32);
        if let Some(m) = self.menu.as_mut() {
            m.set_dpi(self.dpi);
            let _ = m.show(&self.paint.comp, &self.paint.gfx, items, wx + x as i32, wy + y as i32);
        }
    }

    fn focus_menu(&mut self, x: f32, y: f32) {
        let names = Self::focus_names();
        let items = names.iter().enumerate().map(|(i, n)| MItem::action(MENU_FOCUS + i, n, true).checked(i == self.session.cat)).collect();
        self.menu_item = None;
        self.show_menu(items, x, y);
    }

    fn task_menu(&mut self, id: u32, x: f32, y: f32) {
        let done = crate::tasks::with(|l| l.tasks.iter().any(|t| t.done));
        let items = vec![MItem::action(MENU_TASK, tr("Hapus tugas"), true), MItem::action(MENU_TASK + 1, tr("Hapus yang selesai"), done)];
        self.menu_item = Some(id as usize);
        self.show_menu(items, x, y);
    }

    fn news_menu(&mut self, id: u32, x: f32, y: f32) {
        let items = vec![MItem::action(MENU_NEWS, tr("Buka"), true), MItem::action(MENU_NEWS + 1, tr("Hapus pesan"), true), MItem::action(MENU_NEWS + 2, tr("Hapus Semua"), true)];
        self.menu_item = Some(id as usize);
        self.show_menu(items, x, y);
    }

    fn held_card(&self) -> Option<u32> {
        match self.grab {
            Some(Grab::News { id, .. }) => Some(id),
            _ => None,
        }
    }

    fn menu_pick(&mut self, id: usize) {
        if let Some(m) = &self.menu {
            m.hide();
        }
        if (MENU_FOCUS..MENU_TASK).contains(&id) {
            let cat = (id - MENU_FOCUS).min(nacre_core::focus::CATS - 1);
            self.session = nacre_core::focus::Session { cat, ..Default::default() };
            crate::prefs::update(|s| s.focus_cat = cat as u8);
            self.start_focus(None);
            return;
        }
        let Some(i) = self.menu_item.take() else { return };
        if id >= MENU_NEWS {
            match id - MENU_NEWS {
                0 => self.open_news(i as u32),
                1 => self.toss_news(i as u32),
                _ => self.toss_all(),
            }
            return;
        }
        if id >= MENU_TASK {
            crate::tasks::with(|l| if id == MENU_TASK { l.remove(i as u32) } else { l.clear_done() > 0 });
            crate::tasks::changed();
            return;
        }
        let Some(path) = self.shelf.items().get(i).map(|it| it.path.clone()) else { return };
        match id {
            1 => nacre_platform::launch::open(&path),
            2 => nacre_platform::launch::show("explorer.exe", &format!("/select,\"{path}\"")),
            3 => {
                let _ = nacre_platform::clipboard::copy_text(&path);
            }
            4 => {
                self.drop_file(&path);
            }
            9 => self.press(Action::ShelfClear, None),
            5 => self.start_send(vec![path]),
            6 | 7 => {
                self.pending = vec![path];
                post_w(self.hwnd.0 as isize, WM_AFTERDROP, if id == 7 { 2 } else { 3 });
            }
            8 => self.start_quick(vec![path]),
            _ => {}
        }
    }

    fn on_pills(&mut self) {
        let msgs: Vec<PillMsg> = std::mem::take(&mut *PILL_INBOX.lock().unwrap_or_else(|e| e.into_inner()));
        let s = crate::prefs::get();
        let now = self.now_ms();
        let mut changed = false;
        for m in msgs {
            match m {
                PillMsg::Push { kind, key, title, sub, linger } => {
                    let on = match kind {
                        PillKind::Device => s.pill_devices,
                        PillKind::Notice => s.pill_notices,
                        PillKind::Reminder => s.pill_reminders,
                        PillKind::Update | PillKind::Info => true,
                    };
                    if on {
                        self.pills.push(kind, &key, &title, &sub, now, linger);
                        changed = true;
                    }
                }
                PillMsg::Dismiss(k) => changed |= self.pills.dismiss_key(&k),
            }
        }
        if changed {
            self.sync_pills();
        }
    }

    fn sync_pills(&mut self) {
        let now = self.now_ms();
        self.pills.prune(now);
        match self.pills.next_expiry() {
            Some(t) => timer(self.hwnd, T_PILL, (t - now).clamp(30, 600_000) as u32),
            None => kill(self.hwnd, T_PILL),
        }
        self.update_visibility();
        self.refresh();
    }

    fn pill_click(&mut self) {
        let Some(p) = self.pills.current(self.now_ms()).cloned() else { return };
        self.pills.dismiss(p.id);
        match p.kind {
            PillKind::Reminder => {
                self.scene = Some(Scene::Tasks);
                self.sync_pills();
                self.dispatch(Event::Click);
                return;
            }
            PillKind::Update => {
                if let Ok(comp) = self.body.stage.Compositor() {
                    crate::settings_win::open(&comp);
                }
            }
            PillKind::Device => {
                if let Some(path) = p.key.strip_prefix("drive:") {
                    nacre_platform::launch::open(path);
                }
            }
            PillKind::Notice | PillKind::Info => {}
        }
        self.sync_pills();
    }

    fn schedule_tasks(&mut self) {
        let now_m = crate::tasks::now_minutes();
        let (fired, next) = crate::tasks::with(|l| {
            let ids = l.due_now(now_m);
            for id in &ids {
                l.mark_fired(*id);
            }
            (ids.iter().filter_map(|id| l.get(*id).cloned()).collect::<Vec<_>>(), l.next_due())
        });
        if !fired.is_empty() {
            crate::tasks::save();
            let s = crate::prefs::get();
            let title = crate::prefs::tr("Pengingat");
            for t in &fired {
                log::line("tugas", &format!("pengingat #{} jatuh tempo", t.id));
                let label = t.due.map(due_text).unwrap_or_default();
                if s.pill_reminders && !self.off {
                    self.remind(t.id, t.text.clone(), label);
                }
                if self.off || !self.shown || self.overlap.fullscreen || !s.pill_reminders {
                    crate::mainwin::balloon(title, &t.text);
                }
            }
        }
        match next {
            Some(m) => timer(self.hwnd, T_TODO, crate::tasks::ms_to_minute(m)),
            None => kill(self.hwnd, T_TODO),
        }
    }

    fn todo_rows(board: &[&nacre_core::todo::Task]) -> Vec<views::TodoRow> {
        let now = crate::tasks::now();
        board
            .iter()
            .take(scene::MAX_TASKS as usize)
            .map(|t| views::TodoRow {
                id: t.id,
                text: t.text.clone(),
                done: t.done,
                due: t.due.map(due_text).unwrap_or_default(),
                late: !t.done && t.due.is_some_and(|d| d <= now.minutes()),
            })
            .collect()
    }

    fn on_right_click(&mut self, x: f32, y: f32) {
        if self.look.view == View::Compact(Activity::Pill) {
            if let Some(id) = self.pills.current(self.now_ms()).map(|p| p.id) {
                self.pills.dismiss(id);
                self.sync_pills();
            }
            return;
        }
        match self.regions.iter().find(|r| r.hit(x, y)).map(|r| r.action) {
            Some(Action::ShelfItem(i)) => self.shelf_menu(i, x, y),
            Some(Action::FocusToggle | Action::Dial) => self.focus_menu(x, y),
            Some(Action::TodoToggle(id)) => self.task_menu(id, x, y),
            Some(Action::News(id)) => self.news_menu(id, x, y),
            _ => {}
        }
    }

    fn poll_privacy(&mut self) {
        if self.shown && !self.off {
            let a = nacre_platform::privacy::active();
            let v = (a.iter().any(|u| !u.camera), a.iter().any(|u| u.camera));
            if v != self.privacy {
                self.privacy = v;
                self.render();
            }
        }
        timer(self.hwnd, T_PRIVACY, 3000);
    }

    fn on_move(&mut self) {
        if !self.tracking {
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
            if unsafe { TrackMouseEvent(&mut t) }.is_ok() {
                self.tracking = true;
                self.sync_escape();
            }
        }
        kill(self.hwnd, T_LEAVE);
        if self.grace {
            self.grace = false;
            kill(self.hwnd, T_GRACE);
        }
        self.dispatch(Event::Enter);
        if self.alerts.open() && self.mode == Mode::Peek {
            timer(self.hwnd, T_DWELL, CARD_DWELL_MS);
        } else if self.mode == Mode::Peek && crate::prefs::get().notch_hover_open {
            timer(self.hwnd, T_DWELL, crate::prefs::get().notch_reveal.visor_open_ms());
        }
    }

    fn on_hover(&mut self, x: f32, y: f32) {
        if self.grab.is_none() {
            let room = self.win.0 as f32;
            let moved = self.orbs.as_mut().is_some_and(|o| {
                let s = o.at(x, y);
                o.hover(&mut self.paint, s, room)
            });
            if moved {
                self.set_region(true);
            }
        }
        self.mouse = (x >= 0.0).then_some((x, y));
        let zone = self.canvas.as_mut().map_or(0, |v| v.show().zone(x, y));
        if zone != self.zone && !matches!(self.grab, Some(Grab::Press(_))) {
            self.zone = zone;
            self.render();
        }
        if self.grab.is_some() {
            return;
        }
        let hit = self.regions.iter().find(|r| r.hit(x, y)).filter(|r| r.vis.is_some() || r.fill.is_some()).map(|r| r.action);
        if hit == self.hover_act {
            return;
        }
        for (a, on) in [(self.hover_act, false), (hit, true)] {
            let Some(r) = a.and_then(|a| self.regions.iter().find(|r| r.action == a)) else { continue };
            if let Some(v) = &r.fill {
                let (from, to) = if on { (0.0, 1.0) } else { (1.0, 0.0) };
                let _ = crate::motion::scalar(&self.paint.comp, v, "Opacity", from, to, HOVER_MS);
            }
            let Some(v) = &r.vis else { continue };
            let to = if on { hover_scale(r.action) } else { 1.0 };
            let _ = crate::motion::hover_pop(&self.paint.comp, v, Vector3 { X: r.x + r.w / 2.0, Y: r.y + r.h / 2.0, Z: 0.0 }, to);
        }
        self.hover_act = hit;
    }

    fn on_leave(&mut self) {
        self.on_hover(-1.0, -1.0);
        self.tracking = false;
        self.sync_escape();
        kill(self.hwnd, T_DWELL);
        if self.grab.is_some() || self.menu.as_ref().is_some_and(|m| m.is_open()) {
            return;
        }
        self.card_hover(false);
        if self.mode == Mode::Open {
            if !self.held {
                timer(self.hwnd, T_LEAVE, motion::LEAVE_GRACE_MS);
            }
        } else {
            self.dispatch(Event::Leave);
        }
        self.grace = true;
        timer(self.hwnd, T_GRACE, 800);
        self.update_visibility();
    }

    fn on_click(&mut self, x: f32, y: f32) {
        if self.mode != Mode::Open {
            kill(self.hwnd, T_DWELL);
            if let Some(s) = self.orbs.as_ref().and_then(|o| o.loose_at(x, y)) {
                self.scene = Some(s);
            } else if self.look.view == View::Compact(Activity::Pill) {
                return self.pill_click();
            } else if self.alerts.open() {
                if let Some(a) = self.regions.iter().find(|r| r.hit(x, y)).map(|r| r.action) {
                    return self.press(a, Some((x, y)));
                }
                return self.card_act(CardAct::Open);
            }
            self.dispatch(Event::Click);
            self.held = true;
            self.watch_outside();
            return;
        }
        self.held = true;
        self.watch_outside();
        if let Some(a) = self.regions.iter().find(|r| r.hit(x, y)).map(|r| r.action) {
            self.press(a, Some((x, y)));
        }
    }

    fn watch_outside(&self) {
        if self.mode == Mode::Open {
            unsafe {
                GetAsyncKeyState(VK_LBUTTON.0 as i32);
                GetAsyncKeyState(VK_RBUTTON.0 as i32);
            }
            timer(self.hwnd, T_OUTSIDE, OUTSIDE_MS);
        }
    }

    fn check_outside(&mut self) {
        if self.mode != Mode::Open {
            return;
        }
        let pressed = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) != 0 || GetAsyncKeyState(VK_RBUTTON.0 as i32) != 0 };
        let busy = self.grab.is_some() || self.rack.away || self.menu.as_ref().is_some_and(|m| m.is_open());
        if pressed && !self.tracking && !busy {
            self.held = false;
            self.dispatch(Event::Leave);
            return;
        }
        timer(self.hwnd, T_OUTSIDE, OUTSIDE_MS);
    }

    fn alerts_hush(&mut self) {
        if self.alerts.open() {
            self.close_card();
        }
    }

    fn start_focus(&mut self, minutes: Option<i64>) {
        self.session.stage = nacre_core::focus::Stage::Focus;
        self.timer = Timer::new(minutes.map_or_else(|| self.stage_secs(), |m| m * 60));
        self.timer.start(self.now_ms());
        self.scene = Some(Scene::Focus);
        self.sync_tick();
        self.save_focus();
        self.refresh();
    }

    fn join_meeting(&mut self) {
        if let Some(link) = self.meeting.as_ref().and_then(|(s, _)| s.link.clone()) {
            nacre_platform::launch::open(&link);
        }
    }

    fn press(&mut self, a: Action, at: Option<(f32, f32)>) {
        let now = self.now_ms();
        match a {
            Action::PlayPause | Action::Cover | Action::Next | Action::Prev => {
                let _ = self.media.commands.send(match a {
                    Action::Next => Command::Next,
                    Action::Prev => Command::Prev,
                    _ => Command::PlayPause,
                });
            }
            Action::Seek(..) | Action::Zone(_) | Action::Dial => {}
            Action::Field => {
                self.take_keys();
                if let Some((x, _)) = at {
                    self.place_caret(x);
                }
            }
            Action::Verse => self.sing_from(at),
            Action::FocusToggle => {
                if self.timer.phase == Phase::Running {
                    self.timer.pause(now);
                } else {
                    self.timer.start(now);
                }
                self.sync_tick();
                self.save_focus();
                self.refresh();
            }
            Action::FocusStop => {
                self.session.stage = nacre_core::focus::Stage::Focus;
                self.timer = Timer::new(self.stage_secs());
                self.sync_tick();
                self.save_focus();
                self.refresh();
            }
            Action::ShelfItem(i) => self.tap_file(i),
            Action::ShelfSend => self.turn_card(),
            Action::ShelfConvert => self.start_quick(self.picked_path().into_iter().collect()),
            Action::ShelfClear => {
                self.shelf.clear();
                self.shelf_icons.clear();
                self.shelf_asked.clear();
                self.refresh();
            }
            Action::QuickOp(i) => self.run_quick(i),
            Action::SheetClose => self.close_sheet(),
            Action::MeetingJoin => self.join_meeting(),
            Action::DownloadFile => {
                let file = self.dl_done.as_ref().and_then(|d| nacre_platform::downloads::folder().map(|f| f.join(&d.name))).filter(|f| f.is_file());
                match file {
                    Some(f) => nacre_platform::launch::open(&f.to_string_lossy()),
                    None => self.press(Action::DownloadOpen, None),
                }
            }
            Action::DownloadOpen => {
                if let Some(dir) = nacre_platform::downloads::folder() {
                    nacre_platform::launch::open(&dir.to_string_lossy());
                }
            }
            Action::TodoToggle(id) => {
                self.tick_task(id);
            }
            Action::News(id) | Action::NewsOpen(id) => self.open_news(id),
            Action::NewsReply(id) => self.reply_news(id),
            Action::NewsCode(id) => self.copy_news(id),
            Action::Card(act) => self.card_act(act),
        }
    }

    fn on_wheel(&mut self, delta: i16, x: f32, y: f32) {
        if self.look.view == View::Open(Scene::Shelf) {
            self.held = true;
            self.watch_outside();
            self.spun += delta as i32;
            let steps = self.spun / 120;
            self.spun -= steps * 120;
            if steps != 0 {
                self.leaf_through(-steps as i64);
            }
            return;
        }
        let Some(v) = self.canvas.as_mut() else { return };
        if v.show().wheel(&mut self.paint, x, y, delta as f32 / 120.0) {
            self.held = true;
            self.watch_outside();
            timer(self.hwnd, T_PEEK, PEEK_MS);
        } else if self.over_dial(x, y) {
            self.held = true;
            self.watch_outside();
            self.spun += delta as i32;
            let steps = self.spun / 120;
            self.spun -= steps * 120;
            if steps != 0 {
                self.nudge(steps as i64);
            }
        }
    }

    fn sing_from(&mut self, at: Option<(f32, f32)>) {
        let line = at.and_then(|(x, y)| self.canvas.as_mut().and_then(|v| v.show().pick(x, y)));
        let Some(ms) = line.and_then(|i| self.lyr.as_ref().and_then(|l| l.lines.get(i))).map(|l| l.at_ms) else { return };
        let _ = self.media.commands.send(Command::SeekMs(ms));
        (self.pos_ms, self.pos_at) = (ms, Instant::now());
        self.on_timer(T_PEEK);
        self.render();
        self.schedule_lyric();
    }

    fn sync_tick(&self) {
        if self.timer.phase == Phase::Running {
            timer(self.hwnd, T_TICK, 250);
        } else {
            kill(self.hwnd, T_TICK);
        }
    }

    fn on_tick(&mut self) {
        let now = self.now_ms();
        let finished = self.timer.tick(now);
        let s = self.timer.remaining_secs(now);
        if finished || s != self.last_sec {
            self.last_sec = s;
            self.refresh();
        }
        if finished {
            crate::sound::ui(nacre_core::chime::Chime::Bell);
            log::line("notch", "timer selesai");
            self.finish_stage(now);
            self.sync_tick();
            self.refresh();
        }
    }

    fn start_quick(&mut self, paths: Vec<String>) {
        if paths.is_empty() {
            return;
        }
        self.quick = Some(QuickSess { paths, busy: None, status: String::new() });
        self.qr_card = None;
        self.load_quick_icon();
        self.open_sheet(Sheet::Convert);
    }

    fn load_quick_icon(&mut self) {
        let Some(path) = self.quick.as_ref().and_then(|q| q.paths.first().cloned()) else { return };
        self.ask_thumbs(vec![path]);
    }

    fn run_quick(&mut self, i: u8) {
        use nacre_core::quick::Op;
        let Some(op) = Op::ALL.get(i as usize).copied() else { return };
        let Some(q) = self.quick.as_mut() else { return };
        if q.busy.is_some() {
            return;
        }
        q.busy = Some(i);
        q.status = tr("Sedang diproses\u{2026}").to_string();
        let paths = q.paths.clone();
        let (small, archive) = (tr("kecil").to_string(), tr("Arsip").to_string());
        let hw = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let r = nacre_platform::quickops::run(op, &paths, &small, &archive);
            *QUICK_DONE.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
            post(hw, WM_QUICKDONE);
        });
        self.refresh();
    }

    fn on_quick_done(&mut self) {
        let Some(r) = QUICK_DONE.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        let now = self.now_ms();
        let (title, sub) = match &r {
            Ok(files) => {
                let first = files.first().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let sub = if files.len() > 1 { format!("{first} +{}", files.len() - 1) } else { first };
                (tr("Selesai").to_string(), sub)
            }
            Err(e) => (tr("Gagal").to_string(), e.clone()),
        };
        log::line("aksi", &format!("{title}: {sub}"));
        if let Some(q) = self.quick.as_mut() {
            q.busy = None;
            q.status = format!("{title} \u{00B7} {sub}");
        }
        if self.quick.is_none() {
            self.pills.push(PillKind::Info, "quick", &title, &sub, now, Some(6000));
            self.sync_pills();
        }
        self.refresh();
    }

    fn on_show_qr(&mut self) {
        let Some(text) = QR_TEXT.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        let px = (sheets::CODE_INK * self.dpi).floor();
        let surf = nacre_core::qr::encode(&text).and_then(|m| {
            let bmp = nacre_core::qr::render(&m, px as u32, 0);
            self.paint.gfx.surface_from_bgra(px as u32, px as u32, &bmp).ok()
        });
        if surf.is_none() {
            let now = self.now_ms();
            self.pills.push(PillKind::Info, "qr", tr("Teks terlalu panjang untuk QR"), "", now, Some(5000));
            self.sync_pills();
            return;
        }
        let shown: String = text.chars().take(120).collect();
        self.qr_card = Some((shown, surf, px));
        self.quick = None;
        self.open_sheet(Sheet::Code);
    }

    fn request_today(&mut self) {
        let s = crate::prefs::get();
        if !s.meeting_companion && !s.capsule.enabled().contains(&glance::Item::Agenda) {
            return;
        }
        if self.agenda.is_none() {
            let hw = self.hwnd.0 as isize;
            self.agenda = Some(nacre_platform::agenda::spawn(move || post(hw, WM_AGENDA)));
        }
        if let Some(a) = &self.agenda {
            let _ = a.requests.send(Self::today());
        }
    }

    fn update_meeting(&mut self) {
        let was = self.meeting.clone();
        self.meeting = if crate::prefs::get().meeting_companion && !self.off {
            let n = nacre_platform::time::local_now();
            let now = n.hour as u32 * 60 + n.minute as u32;
            let slots: Vec<nacre_core::quick::Slot> = self
                .today_events
                .iter()
                .filter_map(|e| Some(nacre_core::quick::Slot { title: e.title.clone(), start: e.minute?, minutes: e.minutes.max(15), link: e.link.clone() }))
                .collect();
            nacre_core::quick::current(&slots, now).map(|(i, w)| (slots[i].clone(), w))
        } else {
            None
        };
        if self.meeting != was {
            self.refresh();
        }
    }

    fn stage_secs(&self) -> i64 {
        if let Some(t) = std::env::var("NACRE_TIMER_SECS").ok().and_then(|s| s.parse::<i64>().ok()) {
            return t.max(1);
        }
        let p = crate::prefs::get();
        let cat = self.session.cat.min(nacre_core::focus::CATS - 1);
        let min = match self.session.stage {
            nacre_core::focus::Stage::Focus => p.focus_mins[cat],
            nacre_core::focus::Stage::Break => p.break_mins[cat],
        };
        (min.max(1) as i64) * 60
    }

    fn focus_names() -> [String; nacre_core::focus::CATS] {
        let p = crate::prefs::get();
        let custom = p.focus_name.as_str().trim();
        let t = nacre_core::focus::TITLES;
        [tr(t[0]).to_string(), tr(t[1]).to_string(), tr(t[2]).to_string(), if custom.is_empty() { tr(t[3]).to_string() } else { custom.to_string() }]
    }

    fn today_key() -> nacre_core::focus::Day {
        let n = nacre_platform::time::local_now();
        (n.year as i32, n.month as u32, n.day as u32)
    }

    fn focus_view(&self) -> views::FocusView {
        views::FocusView {
            cat: self.session.cat,
            names: Self::focus_names(),
            stage: self.session.stage,
            round: self.session.round,
            today: nacre_core::focus::today(&self.focus_log, Self::today_key()),
        }
    }

    fn epoch_ms() -> i64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
    }

    fn focus_state_file() -> std::path::PathBuf {
        crate::paths::config_dir().join("focus_state.txt")
    }

    fn focus_log_file() -> std::path::PathBuf {
        crate::paths::config_dir().join("focus_log.txt")
    }

    fn save_focus(&self) {
        let now = self.now_ms();
        let left = self.timer.remaining_ms(now);
        let saved = nacre_core::focus::Saved {
            session: self.session,
            running: self.timer.phase == Phase::Running,
            remaining_ms: if matches!(self.timer.phase, Phase::Idle | Phase::Finished) { 0 } else { left },
            deadline_epoch_ms: Self::epoch_ms() + left,
        };
        let _ = std::fs::create_dir_all(crate::paths::config_dir());
        let _ = std::fs::write(Self::focus_state_file(), nacre_core::focus::saved_text(saved));
    }

    fn load_focus(&mut self) {
        self.focus_log = nacre_core::focus::parse_log(&std::fs::read_to_string(Self::focus_log_file()).unwrap_or_default());
        nacre_core::focus::trim(&mut self.focus_log, 4000);
        let cat = (crate::prefs::get().focus_cat as usize).min(nacre_core::focus::CATS - 1);
        self.session = nacre_core::focus::Session { cat, ..nacre_core::focus::Session::default() };
        let saved = std::fs::read_to_string(Self::focus_state_file()).ok().and_then(|t| nacre_core::focus::parse_saved(&t));
        match saved {
            Some(sv) => {
                self.session = sv.session;
                let left = nacre_core::focus::left_after_restart(sv, Self::epoch_ms());
                let running = sv.running && left > 0;
                self.timer = Timer::restore(self.stage_secs(), left, running, self.now_ms());
                if sv.running && left == 0 {
                    self.finish_stage(self.now_ms());
                }
                log::line("notch", &format!("sesi fokus dipulihkan: kategori {} tahap {:?} sisa {} detik", sv.session.cat, sv.session.stage, left / 1000));
            }
            None => self.timer = Timer::new(self.stage_secs()),
        }
        self.sync_tick();
    }

    fn finish_stage(&mut self, now: i64) {
        use nacre_core::focus::{Entry, Next, Stage};
        let p = crate::prefs::get();
        let cat = self.session.cat.min(nacre_core::focus::CATS - 1);
        let names = Self::focus_names();
        let (title, sub) = if self.session.stage == Stage::Focus {
            let minutes = (self.timer.duration / 60).max(1) as u32;
            let e = Entry { day: Self::today_key(), cat, minutes };
            self.focus_log.push(e);
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(Self::focus_log_file()) {
                let _ = f.write_all(nacre_core::focus::log_line(e).as_bytes());
            }
            let sub = if p.break_mins[cat] > 0 { format!("{} {} {}", tr("Istirahat"), p.break_mins[cat], tr("menit")) } else { tr("Siap untuk sesi berikutnya").to_string() };
            (format!("{} {}", names[cat], tr("selesai")), sub)
        } else {
            (tr("Istirahat selesai").to_string(), format!("{} {}", tr("Lanjut"), names[cat]))
        };
        match self.session.finish(p.focus_mins[cat], p.break_mins[cat]) {
            Next::StartBreak(_) => {
                self.timer = Timer::new(self.stage_secs());
                self.timer.start(now);
            }
            Next::Ready(_) => self.timer = Timer::new(self.stage_secs()),
        }
        if p.pill_reminders {
            self.focus_ended(title, sub);
        }
        self.save_focus();
    }

    fn on_power(&mut self) {
        let b = sys::battery();
        let was = self.battery.is_some_and(|x| x.1);
        let now = b.is_some_and(|x| x.1);
        self.battery = b;
        if now && !was {
            self.charging_fresh = true;
            crate::sound::ui(nacre_core::chime::Chime::Power);
            timer(self.hwnd, T_CHARGE, 4000);
        }
        self.refresh();
    }

    fn pill_screen_rect(&self) -> (i32, i32, i32, i32) {
        let base = state::size(state::look(Mode::Rest, &Stage::default()), self.dpi);
        let l = self.area.x + ((self.area.w as f32 - base.w) / 2.0) as i32;
        (l, self.area.y, l + base.w as i32, self.area.y + (base.h + 4.0 * self.dpi) as i32)
    }

    fn place_strip(&self) {
        if let Some(s) = &self.strip {
            let (l, _, r, _) = self.pill_screen_rect();
            let pad = (60.0 * self.dpi) as i32;
            s.place(l - pad, self.area.y, r - l + 2 * pad, 2);
            s.set_visible(!self.overlap.fullscreen && !self.off);
        }
    }

    fn win_x(&self) -> i32 {
        self.area.x + (self.area.w - self.win.0) / 2
    }

    fn place_shadow_window(&self) {
        if let Some(sh) = &self.shadow {
            let x = self.win_x() - sh.pad as i32;
            sh.place_window(self.hwnd, x, self.area.y, self.win.0 + 2 * sh.pad as i32, self.win.1 + sh.pad as i32);
            sh.set_visible(self.shown && !self.off);
        }
    }

    fn interacting(&self) -> bool {
        self.tracking || matches!(self.mode, Mode::Open | Mode::Drop) || self.grace || self.typing.live
    }

    fn update_visibility(&mut self) {
        let inputs = Inputs {
            overlapped: self.overlap.overlapped,
            interacting: self.interacting(),
            edge_armed: self.edge_armed,
            starting: self.starting,
            fullscreen: self.overlap.fullscreen,
            revealing: !self.overlap.fullscreen && (self.pills.current(self.now_ms()).is_some() || self.alerts.open()),
        };
        let hide = self.off || should_hide(self.vis, &inputs);
        self.sync_reading();
        if let Some(s) = &self.strip {
            s.set_visible(!self.overlap.fullscreen && !self.off);
        }
        if hide && self.shown {
            self.shown = false;
            let y = -(self.size.h + self.body.top_over + 8.0 * self.dpi);
            self.body.stage_y(y, 0.95, 90);
            if let Some(sh) = &self.shadow {
                sh.stage_y(y, 0.95, 90);
            }
            timer(self.hwnd, T_HIDEWIN, 550);
            log::line("notch", "sembunyi");
        } else if !hide && !self.shown {
            self.shown = true;
            kill(self.hwnd, T_HIDEWIN);
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            crate::topmost::request_raise();
            if let Some(sh) = &self.shadow {
                sh.set_visible(true);
                sh.stage_y(0.0, 0.8, 90);
            }
            self.body.stage_y(0.0, 0.8, 90);
            log::line("notch", "tampil");
        }
        self.sync_escape();
    }

    fn publish_notch(&self) {
        if self.off {
            crate::services::set_notch(0, 0, 0, 0);
            return;
        }
        let (l, t, r, b) = self.pill_screen_rect();
        crate::services::set_notch(l, r, b - t - (4.0 * self.dpi) as i32, t);
    }

    fn set_reserved(&mut self, on: bool) {
        self.reserved = on;
        if on {
            let strip = (34.0 * self.dpi).ceil() as i32;
            let r = nacre_platform::shell::appbar::reserve_top(self.hwnd, self.area, strip);
            log::line("appbar", &format!("atas strip={strip} hasil={r:?}"));
        } else {
            nacre_platform::shell::appbar::release_top_if(self.hwnd);
        }
    }

    fn apply_prefs(&mut self) {
        let s = crate::prefs::get();
        self.off = !s.notch_enabled;
        let rail_here = s.menubar && nacre_platform::monitors::target(s.rail_screen).area == notch_monitor().area;
        let (vis, reserve) = (s.notch.mode(), s.notch.reserves() && s.notch_enabled && !rail_here);
        if vis != self.vis {
            self.vis = vis;
            if vis == Vis::Always {
                self.strip = None;
                self.edge_armed = false;
            } else if self.strip.is_none() {
                self.strip = Strip::new(self.hwnd, STRIP_ENTER, STRIP_LEAVE).ok().map(|s| s.on_file_drag(STRIP_DRAG));
                self.place_strip();
            }
        }
        if reserve != self.reserved {
            self.set_reserved(reserve);
        }
        self.publish_notch();
        let _ = self.body.panel.set_params(body::glass_params(self.size.radius));
        self.body.paint_ears(self.tier);
        if let Some(o) = self.orbs.as_mut() {
            o.restyle(self.tier);
        }
        if let Some(sh) = &self.shadow {
            sh.set_visible(self.shown && !self.off);
        }
        self.update_visibility();
        self.sync_download_watch();
        if s.capsule != self.glance_cfg {
            self.glance_cfg = s.capsule;
            self.glance_idx = 0;
            self.refresh_glance_data(true);
            if self.agenda.is_none() {
                self.request_today();
            }
        }
        self.first = true;
        self.on_reconfigure();
        self.refresh();
        if s.notch_island != self.island_shape {
            self.island_shape = s.notch_island;
            self.morph(s.notch_island);
        }
        if self.timer.phase == Phase::Idle && self.timer.duration != self.stage_secs() {
            self.timer = Timer::new(self.stage_secs());
            self.save_focus();
        }
        log::line("notch", &format!("pengaturan: perilaku={vis:?} cadangan={reserve} mati={}", self.off));
    }

    fn morph(&mut self, to_island: bool) {
        if !crate::prefs::get().anim || crate::prefs::get().reduce_motion || !self.shown {
            return;
        }
        let Ok(comp) = self.body.stage.Compositor() else { return };
        let (x0, w, h, gap) = (self.x0(), self.size.w, self.size.h, island_gap(self.dpi));
        let cx = x0 + w / 2.0;
        let center = windows_numerics::Vector3 { X: cx, Y: if to_island { gap + h / 2.0 } else { 0.0 }, Z: 0.0 };
        let _ = crate::motion::droplet(&comp, &self.body.stage, center, to_island);
        let rgb = if crate::prefs::get().notch_material == nacre_core::settings::Material::Black { [body::ONYX.0, body::ONYX.1, body::ONYX.2] } else { [235, 240, 255] };
        let land = if to_island { gap } else { (7.0 * self.dpi).round() };
        let _ = crate::motion::drip(&comp, &self.body.ghost, cx, land, (11.0 * self.dpi).round(), rgb, to_island);
        timer(self.hwnd, T_GHOST, crate::motion::MORPH_MS + 80);
    }

    fn refresh_tier(&mut self) {
        let t = auto_tier(self.glass_override);
        if t != self.tier {
            self.tier = t;
            let _ = self.body.panel.set_tier(t);
            self.body.paint_ears(t);
            if let Some(o) = self.orbs.as_mut() {
                o.restyle(t);
            }
        }
    }

    fn on_reconfigure(&mut self) {
        let mon = notch_monitor();
        let screen_w = mon.area.w;
        let dpi = notch_dpi(&mon);
        let win = win_size(dpi, screen_w);
        if win == self.win && mon.area == self.area && (dpi - self.dpi).abs() < 0.01 {
            return;
        }
        log::line("notch", &format!("konfigurasi ulang layar_w={screen_w} dpi={dpi}"));
        let dpi_changed = (dpi - self.dpi).abs() >= 0.01;
        let moved = mon.area != self.area;
        self.screen_w = screen_w;
        self.area = mon.area;
        self.dpi = dpi;
        self.win = win;
        unsafe {
            let _ = SetWindowPos(self.hwnd, None, self.win_x(), self.area.y, win.0, win.1, SWP_NOACTIVATE | SWP_NOZORDER);
        }
        if moved && self.reserved {
            self.set_reserved(true);
        }
        let _ = self._surface.root.SetSize(Vector2 { X: win.0 as f32, Y: win.1 as f32 });
        self.body.resize(win);
        self.paint.reset(dpi);
        if let Some(o) = self.orbs.as_mut() {
            o.forget();
        }
        if dpi_changed {
            self.body.remake_ears(&self.paint.gfx, dpi, self.tier);
            if let Some(sh) = self.shadow.as_mut() {
                sh.pad = (SHADOW_PAD * dpi).round();
            }
            self.shelf_icons.clear();
            self.shelf_asked.clear();
            self.shelf_worker = None;
            self.drop_logos();
        }
        self.paint_cover();
        self.place_shadow_window();
        self.place_strip();
        self.publish_notch();
        self.first = true;
        self.refresh();
    }

    fn on_timer(&mut self, id: usize) {
        if id != T_TICK {
            kill(self.hwnd, id);
        }
        match id {
            T_DWELL => {
                if self.tracking && self.alerts.open() {
                    self.card_hover(true);
                } else if self.tracking {
                    self.dispatch(Event::Dwell);
                }
            }
            T_CARET => self.blink(),
            T_ALERT => self.card_due(),
            T_OUTSIDE => self.check_outside(),
            T_TICKED => self.drop_ticks(),
            T_NOTE => self.forget_note(),
            T_PEEK => {
                if let Some(v) = self.canvas.as_mut() {
                    v.show().settle(&mut self.paint);
                }
            }
            T_LEAVE => {
                if !self.tracking && !self.send_pinned() && !self.typing.live && !self.held {
                    self.dispatch(Event::Leave);
                }
            }
            T_GHOST => {
                if let Ok(k) = self.body.ghost.Children() {
                    let _ = k.RemoveAll();
                }
                if let Some(a) = &self.aura {
                    a.park();
                }
            }
            T_REGION => self.settle_region(),
            T_TICK => self.on_tick(),
            T_CHARGE => {
                self.charging_fresh = false;
                self.refresh();
            }
            T_WINCHG => {
                let mut ov = overlap::evaluate(tracker::external_foreground(), std::process::id(), self.pill_screen_rect(), self.area);
                if ov.fullscreen && crate::prefs::get().above_fullscreen {
                    ov = overlap::Overlap { overlapped: false, fullscreen: false };
                }
                if ov != self.overlap {
                    self.overlap = ov;
                    self.update_visibility();
                    self.sync_visualizer();
                }
            }
            T_RECONF => self.on_reconfigure(),
            T_EDGE => {
                self.edge_armed = true;
                self.update_visibility();
            }
            T_GRACE => {
                self.grace = false;
                self.update_visibility();
            }
            T_START => {
                self.starting = false;
                self.update_visibility();
            }
            T_GLANCE => {
                self.rotate_glance();
                self.sync_glance();
            }
            T_LYRIC => self.on_lyric_tick(),
            T_PRIVACY => self.poll_privacy(),
            T_SEND => {
                let idle = self.send.as_ref().is_some_and(|s| !s.prog.active && s.last.elapsed() > SEND_IDLE);
                if idle {
                    log::line("kirim", "sesi menganggur 15 menit");
                    self.stop_send();
                } else if self.send.is_some() {
                    timer(self.hwnd, T_SEND, 30_000);
                }
            }
            T_SENDDONE => {
                kill(self.hwnd, T_SENDDONE);
                self.refresh();
            }
            T_PILL => self.sync_pills(),
            T_TODO => self.schedule_tasks(),
            T_TESTSEND => {
                kill(self.hwnd, T_TESTSEND);
                if std::env::var_os("NACRE_TEST_NOTICES").is_some() {
                    crate::notices::check();
                }
                if let Ok(p) = std::env::var("NACRE_TEST_SEND") {
                    self.start_send(p.split(';').map(|s| s.to_string()).collect());
                }
                if let Ok(p) = std::env::var("NACRE_TEST_QUICK") {
                    self.start_quick(p.split(';').map(|s| s.to_string()).collect());
                }
                if let Ok(p) = std::env::var("NACRE_TEST_SHELF") {
                    for one in p.split(';') {
                        self.shelf.add(one);
                    }
                }
                if let Ok(t) = std::env::var("NACRE_TEST_QR") {
                    show_qr(&t);
                }
                if let Ok(t) = std::env::var("NACRE_TEST_OPEN") {
                    if t == "timer" {
                        self.start_focus(None);
                    }
                    self.scene = match t.as_str() {
                        "shelf" => Some(Scene::Shelf),
                        "timer" | "focus" => Some(Scene::Focus),
                        "todo" => Some(Scene::Tasks),
                        "app" => Some(Scene::Messages),
                        "download" => Some(Scene::Download),
                        "meeting" => Some(Scene::Meeting),
                        "play" => Some(Scene::Music),
                        _ => None,
                    };
                    self.dispatch(Event::Click);
                    self.held = true;
                }
                if let Ok(kind) = std::env::var("NACRE_TEST_ALERT") {
                    self.test_alert(&kind);
                }
            }
            T_STALL => {
                kill(self.hwnd, T_STALL);
                let now = self.now_ms();
                if let Some(d) = &self.dl {
                    self.dl_rate.follow(d, now);
                    self.refresh();
                }
            }
            T_DLDONE if self.look.view == View::Open(Scene::Download) => {}
            T_DLDONE => {
                unsafe {
                    let _ = KillTimer(Some(self.hwnd), T_DLDONE);
                }
                self.dl_done = None;
                self.refresh();
            }
            T_PROGRESS => {
                if self.look.view == View::Open(Scene::Music) {
                    self.render();
                }
            }
            T_MINUTE => {
                self.agenda_tick += 1;
                self.refresh_glance_data(true);
                if self.agenda_tick % 10 == 1 {
                    self.request_today();
                }
                self.update_meeting();
                if sys::battery() != self.battery {
                    self.on_power();
                } else if matches!(self.look.view, View::Rest | View::Compact(Activity::Glance | Activity::GlancePair)) {
                    self.refresh();
                } else if matches!(self.look.view, View::Open(_)) {
                    self.render();
                }
                timer(self.hwnd, T_MINUTE, nacre_platform::time::ms_to_next_minute());
            }
            T_HIDEWIN => {
                if !self.shown {
                    unsafe {
                        let _ = ShowWindow(self.hwnd, SW_HIDE);
                    }
                    if let Some(sh) = &self.shadow {
                        sh.set_visible(false);
                    }
                }
            }
            _ => {}
        }
    }
}

fn after_drop(paths: &[String], zone: usize) {
    if paths.is_empty() {
        return;
    }
    if zone == 2 {
        let Some(dir) = nacre_platform::pick::folder(crate::prefs::tr("Salin ke folder")) else { return };
        let from: Vec<u16> = paths.iter().flat_map(|p| p.encode_utf16().chain(std::iter::once(0))).chain(std::iter::once(0)).collect();
        let to: Vec<u16> = dir.encode_utf16().chain([0, 0]).collect();
        let mut op = windows::Win32::UI::Shell::SHFILEOPSTRUCTW {
            wFunc: windows::Win32::UI::Shell::FO_COPY,
            pFrom: windows::core::PCWSTR(from.as_ptr()),
            pTo: windows::core::PCWSTR(to.as_ptr()),
            fFlags: windows::Win32::UI::Shell::FOF_ALLOWUNDO.0 as u16,
            ..Default::default()
        };
        let r = unsafe { windows::Win32::UI::Shell::SHFileOperationW(&mut op) };
        log::line("notch", &format!("salin {} berkas ke folder: hasil={r}", paths.len()));
    } else {
        let file: Vec<u16> = paths[0].encode_utf16().chain(std::iter::once(0)).collect();
        let info = windows::Win32::UI::Shell::OPENASINFO {
            pcszFile: windows::core::PCWSTR(file.as_ptr()),
            pcszClass: windows::core::PCWSTR::null(),
            oaifInFlags: windows::Win32::UI::Shell::OAIF_ALLOW_REGISTRATION | windows::Win32::UI::Shell::OAIF_EXEC,
        };
        let _ = unsafe { windows::Win32::UI::Shell::SHOpenWithDialog(None, &info) };
    }
}

fn due_text(due: i64) -> String {
    nacre_core::todo::due_text(due, crate::tasks::now(), crate::tasks::lang(), crate::prefs::get().clock_24h)
}

fn xy(lp: LPARAM) -> (f32, f32) {
    let gap = f32::from_bits(ISLAND_GAP.load(std::sync::atomic::Ordering::Relaxed));
    ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32 - gap)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => {
            let live = with(hwnd, |d| d.typing.live).unwrap_or(false);
            LRESULT(if live { MA_ACTIVATE } else { MA_NOACTIVATE } as isize)
        }
        WM_CHAR => {
            with(hwnd, |d| d.on_char(wp.0 as u16));
            LRESULT(0)
        }
        WM_KEYDOWN => {
            with(hwnd, |d| d.on_key(wp.0 as u16));
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wp.0 & 0xFFFF) == 0 {
                with(hwnd, |d| d.drop_keys());
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_TODO_EDIT => {
            with(hwnd, |d| {
                if !d.off {
                    d.take_keys();
                }
            });
            LRESULT(0)
        }
        WM_CARRY => {
            if let Some((path, ghost)) = with(hwnd, |d| d.take_parcel()).flatten() {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                let all = [path];
                let there = nacre_platform::filedrag::present(&all, CARRY_WAIT);
                let went = there == Some(true) && nacre_platform::filedrag::carry(hwnd.0 as isize, &all, ghost);
                let gone = there == Some(false) || went && nacre_platform::filedrag::present(&all, CARRY_WAIT) == Some(false);
                with(hwnd, |d| d.carried(&all[0], gone, went));
                post(hwnd.0 as isize, WM_LANDED);
            }
            LRESULT(0)
        }
        WM_LANDED => {
            with(hwnd, |d| d.landed());
            LRESULT(0)
        }
        WM_ESCAPE => {
            with(hwnd, |d| d.on_escape());
            LRESULT(0)
        }
        WM_ARROW => {
            with(hwnd, |d| d.on_arrow(wp.0 as u16));
            LRESULT(0)
        }
        WM_NOTICES => {
            with(hwnd, |d| d.on_arrived());
            LRESULT(0)
        }
        WM_LOGO => {
            with(hwnd, |d| d.on_logos());
            LRESULT(0)
        }
        WM_RULES => {
            with(hwnd, |d| {
                d.alerts.reload();
                d.refresh();
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = xy(lp);
            if with(hwnd, |d| d.on_down(x, y)).unwrap_or(false) {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(hwnd);
            }
            LRESULT(0)
        }
        WM_NCHITTEST if crate::mission::is_open() => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            with(hwnd, |d| {
                d.on_drag(x, y);
                d.on_move();
                d.on_hover(x, y);
            });
            LRESULT(0)
        }
        WM_MEDIA => {
            with(hwnd, |d| d.on_media());
            LRESULT(0)
        }
        WM_BANDS => {
            with(hwnd, |d| d.on_bands());
            LRESULT(0)
        }
        WM_LYRICS => {
            with(hwnd, |d| d.on_lyrics());
            LRESULT(0)
        }
        WM_DOWNLOAD => {
            with(hwnd, |d| d.on_download());
            LRESULT(0)
        }
        WM_AGENDA => {
            with(hwnd, |d| d.on_agenda());
            LRESULT(0)
        }
        WM_SHELFICON => {
            with(hwnd, |d| d.on_shelf_icons());
            LRESULT(0)
        }
        WM_DEVICECHANGE_MSG => {
            let ev = wp.0 as u32;
            if ev == 0x8000 || ev == 0x8004 {
                let lang = crate::prefs::get().lang;
                for l in nacre_platform::devices::volume_letters(lp.0) {
                    let label = nacre_platform::devices::drive_label(l);
                    let title = if label.is_empty() {
                        match lang {
                            nacre_core::i18n::Lang::Id => "Flashdisk".to_string(),
                            nacre_core::i18n::Lang::En => "USB drive".to_string(),
                            nacre_core::i18n::Lang::Es => "Unidad USB".to_string(),
                        }
                    } else { label };
                    let state = match (ev == 0x8000, lang) {
                        (true, nacre_core::i18n::Lang::En) => "connected",
                        (false, nacre_core::i18n::Lang::En) => "removed",
                        (true, nacre_core::i18n::Lang::Es) => "conectado",
                        (false, nacre_core::i18n::Lang::Es) => "retirado",
                        (true, nacre_core::i18n::Lang::Id) => "tersambung",
                        (false, nacre_core::i18n::Lang::Id) => "dilepas",
                    };
                    push_pill(PillKind::Device, &format!("drive:{l}:\\"), &title, &format!("({l}:) {state}"), Some(nacre_core::notch::pills::DEVICE_MS));
                }
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_PILLS => {
            with(hwnd, |d| d.on_pills());
            LRESULT(0)
        }
        WM_TASKS => {
            with(hwnd, |d| {
                d.schedule_tasks();
                if d.mode == Mode::Open {
                    d.refresh();
                }
            });
            LRESULT(0)
        }
        WM_SEND => {
            with(hwnd, |d| d.on_send());
            LRESULT(0)
        }
        WM_DND => {
            with(hwnd, |d| d.on_dnd(wp.0, lp));
            LRESULT(0)
        }
        WM_QUICKDONE => {
            with(hwnd, |d| d.on_quick_done());
            LRESULT(0)
        }
        WM_SHOWQR => {
            with(hwnd, |d| d.on_show_qr());
            LRESULT(0)
        }
        WM_AFTERDROP => {
            let pending = with(hwnd, |d| std::mem::take(&mut d.pending)).unwrap_or_default();
            after_drop(&pending, wp.0);
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let (x, y) = xy(lp);
            with(hwnd, |d| d.on_right_click(x, y));
            LRESULT(0)
        }
        m if m == MENU_PICK => {
            let id = wp.0;
            with(hwnd, |d| d.menu_pick(id));
            LRESULT(0)
        }
        m if m == MENU_CLOSE => {
            with(hwnd, |d| {
                if let Some(mn) = &d.menu {
                    mn.hide();
                }
                if !d.tracking && d.mode == Mode::Open && !d.held {
                    timer(hwnd, T_LEAVE, motion::LEAVE_GRACE_MS);
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with(hwnd, |d| d.on_leave());
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = xy(lp);
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
            if with(hwnd, |d| d.on_up(x, y)).unwrap_or(false) {
                return LRESULT(0);
            }
            with(hwnd, |d| d.on_click(x, y));
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = (wp.0 >> 16) as i16;
            let (x, y) = xy(lp);
            with(hwnd, |d| d.on_wheel(delta, x - d.win_x() as f32, y - d.area.y as f32));
            LRESULT(0)
        }
        STRIP_ENTER => {
            with(hwnd, |d| {
                if d.vis != Vis::Always {
                    timer(hwnd, T_EDGE, crate::prefs::get().notch_reveal.visor_edge_ms());
                }
            });
            LRESULT(0)
        }
        STRIP_DRAG => {
            with(hwnd, |d| {
                if d.vis != Vis::Always && !d.off {
                    kill(hwnd, T_EDGE);
                    d.grace = true;
                    timer(hwnd, T_GRACE, 3000);
                    log::line("notch", "file diseret ke tepi atas: Visor dimunculkan");
                    d.update_visibility();
                }
            });
            LRESULT(0)
        }
        STRIP_LEAVE => {
            with(hwnd, |d| {
                kill(hwnd, T_EDGE);
                if d.edge_armed {
                    d.edge_armed = false;
                    d.grace = true;
                    timer(hwnd, T_GRACE, 800);
                    d.update_visibility();
                }
            });
            LRESULT(0)
        }
        WM_TIMER => {
            with(hwnd, |d| d.on_timer(wp.0));
            LRESULT(0)
        }
        crate::prefs::WM_PREFS => {
            with(hwnd, |d| {
                d.apply_prefs();
                d.on_reconfigure();
            });
            LRESULT(0)
        }
        WM_TOPMOST => {
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            with(hwnd, |d| d.place_shadow_window());
            LRESULT(0)
        }
        WM_OPEN => {
            with(hwnd, |d| {
                if !d.off && d.mode != Mode::Open {
                    d.dispatch(Event::Click);
                    d.held = true;
                    d.watch_outside();
                }
            });
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            timer(hwnd, T_RECONF, 500);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_POWERBROADCAST => {
            with(hwnd, |d| {
                d.refresh_tier();
                d.on_power();
            });
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_SETTINGCHANGE => {
            with(hwnd, |d| d.refresh_tier());
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_DESTROY => {
            NOTCH_HWND.store(0, Ordering::Relaxed);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn hover_scale(a: Action) -> f32 {
    if matches!(a, Action::ShelfItem(_) | Action::TodoToggle(_) | Action::News(_)) {
        crate::motion::HOVER_ROW
    } else {
        crate::motion::HOVER_BUTTON
    }
}
