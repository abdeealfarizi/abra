use crate::dock::menu::{Item as MItem, Menu, MENU_CLOSE, MENU_PICK};
use crate::popup::Popup;
use crate::{motion, paths, prefs};
use nacre_core::island::calendar;
use nacre_core::mascot::{self, Mood};
use nacre_core::schedule::{self, CalItem, Entry, EntryKind, LiveStatus, ScheduleView, ViewMode, WidgetTheme};
use nacre_core::symbols::{self, Sym};
use nacre_core::widgets::{self, Category, Kind, Placed};
use nacre_platform::agenda::{self, MonthAgenda, MonthMap};
use nacre_platform::text::{measure, render, render_face, Style, ICON_FACE};
use nacre_platform::{launch, log, sys, time};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::{GlassParams, Tier};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows::core::w;
use windows::Foundation::TimeSpan;
use windows::UI::Color;
use windows::UI::Composition::{CompositionDrawingSurface, CompositionObject, CompositionStretch, Compositor, ContainerVisual, SpriteVisual};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_BACK, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::{Interface, HSTRING};
use windows_numerics::{Vector2, Vector3};

const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_WIDGET_TASKS: u32 = WM_APP + 61;
const WM_WIDGET_AGENDA: u32 = WM_APP + 62;
const T_TICK: usize = 1;
const T_REMOVE: usize = 2;
const T_GCLOSE: usize = 3;
const T_SNAP: usize = 4;
const T_CARET: usize = 5;
const SNAP_MS: f32 = 220.0;
const CMD_EDIT: usize = 1;
const CMD_REMOVE: usize = 2;
const CMD_TODAY: usize = 3;
const CMD_OPEN_CAL: usize = 4;
const CMD_THEME: usize = 5;
const CMD_MASCOT: usize = 6;
const CMD_CUSTOMIZE: usize = 7;
const CACHE_CAP: usize = 200;
const MARGIN: f32 = 26.0;
const RADIUS: f32 = 32.0;
const PREVIEW: f32 = 0.6;
const RED: [u8; 3] = [255, 59, 48];
const ORANGE: [u8; 3] = [255, 149, 0];
const GREEN: [u8; 3] = [52, 199, 89];
const BLUE: [u8; 3] = [10, 132, 255];
const PURPLE: [u8; 3] = [175, 82, 222];
const EVENT_COLORS: [[u8; 3]; 4] = [BLUE, ORANGE, PURPLE, GREEN];

// Sakura Pink & Shin theme palette
const PINK_BERRY: [u8; 3] = [236, 72, 153];
const PINK_BRIGHT: [u8; 3] = [255, 102, 168];
const PINK_CORAL: [u8; 3] = [255, 61, 127];
const PINK_PEACH: [u8; 3] = [255, 152, 92];
const PINK_ORCHID: [u8; 3] = [192, 112, 255];
const PINK_MINT: [u8; 3] = [52, 205, 138];
const PINK_EVENT_COLORS: [[u8; 3]; 4] = [PINK_BERRY, PINK_PEACH, PINK_ORCHID, PINK_MINT];

static FLOAT: AtomicBool = AtomicBool::new(false);
static CTL_HWND: AtomicIsize = AtomicIsize::new(0);

type Rect = (f32, f32, f32, f32);

#[derive(Clone, Debug, PartialEq, Eq)]
enum HitAction {
    StepNav(i32),
    SetMode(ViewMode),
    OpenMonth(i32, u32),
    JumpToday,
    MascotClick,
    SelectDay(i32, u32, u32),
    ToggleTask(u32),
    DeleteTask(u32),
    JoinLink(String),
    StartAdd,
    CancelAdd,
    AddField,
    ScrollUp,
    ScrollDown,
}

#[derive(Clone)]
struct HitRegion {
    rect: Rect,
    action: HitAction,
}

struct SchedPalette {
    fg: [u8; 3],
    crystal: bool,
    shin: bool,
    accent: [u8; 3],
    today_rgb: [u8; 3],
    event_colors: [[u8; 3]; 4],
    divider: Color,
    row_bg: Color,
    row_hover: Color,
    row_live: Color,
    btn_bg: Color,
    btn_hover: Color,
    today_soft: Color,
    input_bg: Color,
    ring_idle: Color,
    seg_track: Color,
    seg_active: Color,
    hero_bg: Color,
    bubble_bg: Color,
    sakura_rgb: [u8; 3],
}

impl SchedPalette {
    fn for_theme(theme: WidgetTheme, fg: [u8; 3]) -> Self {
        let s = prefs::get();
        let crystal = style() == 1;
        let dark = !crystal && fg[0] > 128;
        let show_mascot = s.sched_mascot;
        let mut p = match theme {
            WidgetTheme::ShinPink => {
                if crystal {
                    Self {
                        fg: [255, 255, 255],
                        crystal: true,
                        shin: show_mascot,
                        accent: PINK_BRIGHT,
                        today_rgb: PINK_CORAL,
                        event_colors: [PINK_BRIGHT, PINK_PEACH, PINK_ORCHID, PINK_MINT],
                        divider: Color { A: 68, R: 255, G: 214, B: 232 },
                        row_bg: Color { A: 42, R: 255, G: 215, B: 235 },
                        row_hover: Color { A: 72, R: 255, G: 215, B: 235 },
                        row_live: Color { A: 78, R: PINK_CORAL[0], G: PINK_CORAL[1], B: PINK_CORAL[2] },
                        btn_bg: Color { A: 40, R: 255, G: 215, B: 235 },
                        btn_hover: Color { A: 78, R: 255, G: 215, B: 235 },
                        today_soft: Color { A: 86, R: PINK_CORAL[0], G: PINK_CORAL[1], B: PINK_CORAL[2] },
                        input_bg: Color { A: 88, R: 46, G: 20, B: 36 },
                        ring_idle: Color { A: 168, R: 255, G: 215, B: 235 },
                        seg_track: Color { A: 44, R: 255, G: 210, B: 232 },
                        seg_active: Color { A: 232, R: PINK_CORAL[0], G: PINK_CORAL[1], B: PINK_CORAL[2] },
                        hero_bg: Color { A: 54, R: 255, G: 196, B: 224 },
                        bubble_bg: Color { A: 62, R: 255, G: 240, B: 248 },
                        sakura_rgb: [255, 212, 232],
                    }
                } else if dark {
                    Self {
                        fg: [255, 240, 247],
                        crystal: false,
                        shin: show_mascot,
                        accent: PINK_BRIGHT,
                        today_rgb: PINK_CORAL,
                        event_colors: [PINK_BRIGHT, PINK_PEACH, PINK_ORCHID, PINK_MINT],
                        divider: Color { A: 42, R: 255, G: 158, B: 202 },
                        row_bg: Color { A: 26, R: 255, G: 150, B: 198 },
                        row_hover: Color { A: 48, R: 255, G: 150, B: 198 },
                        row_live: Color { A: 54, R: PINK_CORAL[0], G: PINK_CORAL[1], B: PINK_CORAL[2] },
                        btn_bg: Color { A: 30, R: 255, G: 150, B: 198 },
                        btn_hover: Color { A: 58, R: 255, G: 150, B: 198 },
                        today_soft: Color { A: 64, R: PINK_CORAL[0], G: PINK_CORAL[1], B: PINK_CORAL[2] },
                        input_bg: Color { A: 250, R: 44, G: 24, B: 38 },
                        ring_idle: Color { A: 130, R: 255, G: 168, B: 208 },
                        seg_track: Color { A: 28, R: 255, G: 150, B: 198 },
                        seg_active: Color { A: 240, R: PINK_BERRY[0], G: PINK_BERRY[1], B: PINK_BERRY[2] },
                        hero_bg: Color { A: 38, R: 255, G: 120, B: 180 },
                        bubble_bg: Color { A: 48, R: 255, G: 150, B: 198 },
                        sakura_rgb: [255, 148, 198],
                    }
                } else {
                    Self {
                        fg: [62, 24, 44],
                        crystal: false,
                        shin: show_mascot,
                        accent: PINK_BERRY,
                        today_rgb: PINK_CORAL,
                        event_colors: PINK_EVENT_COLORS,
                        divider: Color { A: 38, R: 236, G: 72, B: 153 },
                        row_bg: Color { A: 22, R: 244, G: 114, B: 182 },
                        row_hover: Color { A: 42, R: 244, G: 114, B: 182 },
                        row_live: Color { A: 36, R: PINK_CORAL[0], G: PINK_CORAL[1], B: PINK_CORAL[2] },
                        btn_bg: Color { A: 26, R: 244, G: 114, B: 182 },
                        btn_hover: Color { A: 50, R: 244, G: 114, B: 182 },
                        today_soft: Color { A: 38, R: PINK_CORAL[0], G: PINK_CORAL[1], B: PINK_CORAL[2] },
                        input_bg: Color { A: 255, R: 255, G: 252, B: 254 },
                        ring_idle: Color { A: 110, R: 219, G: 39, B: 119 },
                        seg_track: Color { A: 28, R: 244, G: 114, B: 182 },
                        seg_active: Color { A: 248, R: PINK_BERRY[0], G: PINK_BERRY[1], B: PINK_BERRY[2] },
                        hero_bg: Color { A: 32, R: 255, G: 128, B: 184 },
                        bubble_bg: Color { A: 235, R: 255, G: 255, B: 255 },
                        sakura_rgb: [255, 134, 188],
                    }
                }
            }
            WidgetTheme::Ocean | WidgetTheme::Matcha | WidgetTheme::Lavender | WidgetTheme::Sunset => {
                let (fg_light, fg_dark, ac_light, ac_dark, hi_rgb, tint, evs): ([u8; 3], [u8; 3], [u8; 3], [u8; 3], [u8; 3], [u8; 3], [[u8; 3]; 4]) = match theme {
                    WidgetTheme::Ocean => ([16, 42, 68], [234, 246, 255], [10, 132, 255], [56, 189, 248], [2, 132, 199], [56, 189, 248], [[10, 132, 255], [14, 165, 233], [99, 102, 241], [16, 185, 129]]),
                    WidgetTheme::Matcha => ([22, 50, 34], [236, 252, 241], [22, 163, 74], [52, 211, 153], [16, 185, 129], [52, 211, 153], [[22, 163, 74], [245, 158, 11], [14, 165, 233], [139, 92, 246]]),
                    WidgetTheme::Lavender => ([46, 26, 74], [245, 240, 255], [139, 92, 246], [192, 132, 252], [168, 85, 247], [192, 132, 252], [[139, 92, 246], [236, 72, 153], [59, 130, 246], [16, 185, 129]]),
                    _ => ([64, 30, 16], [255, 244, 236], [234, 88, 12], [251, 146, 60], [249, 115, 22], [251, 146, 60], [[249, 115, 22], [244, 63, 94], [168, 85, 247], [20, 184, 166]]),
                };
                if crystal {
                    Self {
                        fg: [255, 255, 255],
                        crystal: true,
                        shin: show_mascot,
                        accent: ac_dark,
                        today_rgb: hi_rgb,
                        event_colors: evs,
                        divider: Color { A: 62, R: 255, G: 255, B: 255 },
                        row_bg: Color { A: 38, R: tint[0], G: tint[1], B: tint[2] },
                        row_hover: Color { A: 68, R: tint[0], G: tint[1], B: tint[2] },
                        row_live: Color { A: 72, R: hi_rgb[0], G: hi_rgb[1], B: hi_rgb[2] },
                        btn_bg: Color { A: 38, R: 255, G: 255, B: 255 },
                        btn_hover: Color { A: 72, R: 255, G: 255, B: 255 },
                        today_soft: Color { A: 82, R: hi_rgb[0], G: hi_rgb[1], B: hi_rgb[2] },
                        input_bg: Color { A: 84, R: 20, G: 24, B: 34 },
                        ring_idle: Color { A: 162, R: 255, G: 255, B: 255 },
                        seg_track: Color { A: 42, R: 255, G: 255, B: 255 },
                        seg_active: Color { A: 235, R: hi_rgb[0], G: hi_rgb[1], B: hi_rgb[2] },
                        hero_bg: Color { A: 48, R: tint[0], G: tint[1], B: tint[2] },
                        bubble_bg: Color { A: 58, R: 255, G: 255, B: 255 },
                        sakura_rgb: tint,
                    }
                } else if dark {
                    Self {
                        fg: fg_dark,
                        crystal: false,
                        shin: show_mascot,
                        accent: ac_dark,
                        today_rgb: ac_dark,
                        event_colors: evs,
                        divider: Color { A: 38, R: tint[0], G: tint[1], B: tint[2] },
                        row_bg: Color { A: 24, R: tint[0], G: tint[1], B: tint[2] },
                        row_hover: Color { A: 46, R: tint[0], G: tint[1], B: tint[2] },
                        row_live: Color { A: 50, R: ac_dark[0], G: ac_dark[1], B: ac_dark[2] },
                        btn_bg: Color { A: 26, R: tint[0], G: tint[1], B: tint[2] },
                        btn_hover: Color { A: 52, R: tint[0], G: tint[1], B: tint[2] },
                        today_soft: Color { A: 60, R: ac_dark[0], G: ac_dark[1], B: ac_dark[2] },
                        input_bg: Color { A: 248, R: 24, G: 28, B: 36 },
                        ring_idle: Color { A: 125, R: tint[0], G: tint[1], B: tint[2] },
                        seg_track: Color { A: 26, R: tint[0], G: tint[1], B: tint[2] },
                        seg_active: Color { A: 240, R: ac_light[0], G: ac_light[1], B: ac_light[2] },
                        hero_bg: Color { A: 34, R: tint[0], G: tint[1], B: tint[2] },
                        bubble_bg: Color { A: 42, R: tint[0], G: tint[1], B: tint[2] },
                        sakura_rgb: tint,
                    }
                } else {
                    Self {
                        fg: fg_light,
                        crystal: false,
                        shin: show_mascot,
                        accent: ac_light,
                        today_rgb: hi_rgb,
                        event_colors: evs,
                        divider: Color { A: 34, R: ac_light[0], G: ac_light[1], B: ac_light[2] },
                        row_bg: Color { A: 18, R: ac_light[0], G: ac_light[1], B: ac_light[2] },
                        row_hover: Color { A: 36, R: ac_light[0], G: ac_light[1], B: ac_light[2] },
                        row_live: Color { A: 32, R: hi_rgb[0], G: hi_rgb[1], B: hi_rgb[2] },
                        btn_bg: Color { A: 22, R: ac_light[0], G: ac_light[1], B: ac_light[2] },
                        btn_hover: Color { A: 44, R: ac_light[0], G: ac_light[1], B: ac_light[2] },
                        today_soft: Color { A: 34, R: hi_rgb[0], G: hi_rgb[1], B: hi_rgb[2] },
                        input_bg: Color { A: 255, R: 255, G: 255, B: 255 },
                        ring_idle: Color { A: 105, R: ac_light[0], G: ac_light[1], B: ac_light[2] },
                        seg_track: Color { A: 24, R: ac_light[0], G: ac_light[1], B: ac_light[2] },
                        seg_active: Color { A: 245, R: ac_light[0], G: ac_light[1], B: ac_light[2] },
                        hero_bg: Color { A: 26, R: ac_light[0], G: ac_light[1], B: ac_light[2] },
                        bubble_bg: Color { A: 238, R: 255, G: 255, B: 255 },
                        sakura_rgb: tint,
                    }
                }
            }
            WidgetTheme::Classic => {
                let accent = prefs::accent();
                if crystal {
                    Self {
                        fg,
                        crystal: true,
                        shin: show_mascot,
                        accent,
                        today_rgb: RED,
                        event_colors: EVENT_COLORS,
                        divider: Color { A: 48, R: 255, G: 255, B: 255 },
                        row_bg: Color { A: 34, R: 255, G: 255, B: 255 },
                        row_hover: Color { A: 58, R: 255, G: 255, B: 255 },
                        row_live: Color { A: 58, R: RED[0], G: RED[1], B: RED[2] },
                        btn_bg: Color { A: 30, R: 255, G: 255, B: 255 },
                        btn_hover: Color { A: 64, R: 255, G: 255, B: 255 },
                        today_soft: Color { A: 64, R: RED[0], G: RED[1], B: RED[2] },
                        input_bg: Color { A: 44, R: 18, G: 18, B: 24 },
                        ring_idle: Color { A: 140, R: 255, G: 255, B: 255 },
                        seg_track: Color { A: 34, R: 255, G: 255, B: 255 },
                        seg_active: Color { A: 225, R: accent[0], G: accent[1], B: accent[2] },
                        hero_bg: Color { A: 38, R: 255, G: 255, B: 255 },
                        bubble_bg: Color { A: 40, R: 255, G: 255, B: 255 },
                        sakura_rgb: accent,
                    }
                } else if dark {
                    Self {
                        fg,
                        crystal: false,
                        shin: show_mascot,
                        accent,
                        today_rgb: RED,
                        event_colors: EVENT_COLORS,
                        divider: Color { A: 28, R: 255, G: 255, B: 255 },
                        row_bg: Color { A: 18, R: 255, G: 255, B: 255 },
                        row_hover: Color { A: 32, R: 255, G: 255, B: 255 },
                        row_live: Color { A: 40, R: RED[0], G: RED[1], B: RED[2] },
                        btn_bg: Color { A: 20, R: 255, G: 255, B: 255 },
                        btn_hover: Color { A: 42, R: 255, G: 255, B: 255 },
                        today_soft: Color { A: 48, R: RED[0], G: RED[1], B: RED[2] },
                        input_bg: Color { A: 245, R: 22, G: 22, B: 26 },
                        ring_idle: Color { A: 105, R: 255, G: 255, B: 255 },
                        seg_track: Color { A: 20, R: 255, G: 255, B: 255 },
                        seg_active: Color { A: 235, R: accent[0], G: accent[1], B: accent[2] },
                        hero_bg: Color { A: 20, R: 255, G: 255, B: 255 },
                        bubble_bg: Color { A: 24, R: 255, G: 255, B: 255 },
                        sakura_rgb: accent,
                    }
                } else {
                    Self {
                        fg,
                        crystal: false,
                        shin: show_mascot,
                        accent,
                        today_rgb: RED,
                        event_colors: EVENT_COLORS,
                        divider: Color { A: 22, R: 0, G: 0, B: 0 },
                        row_bg: Color { A: 12, R: 0, G: 0, B: 0 },
                        row_hover: Color { A: 22, R: 0, G: 0, B: 0 },
                        row_live: Color { A: 24, R: RED[0], G: RED[1], B: RED[2] },
                        btn_bg: Color { A: 14, R: 0, G: 0, B: 0 },
                        btn_hover: Color { A: 28, R: 0, G: 0, B: 0 },
                        today_soft: Color { A: 30, R: RED[0], G: RED[1], B: RED[2] },
                        input_bg: Color { A: 255, R: 250, G: 250, B: 252 },
                        ring_idle: Color { A: 72, R: 0, G: 0, B: 0 },
                        seg_track: Color { A: 14, R: 0, G: 0, B: 0 },
                        seg_active: Color { A: 240, R: accent[0], G: accent[1], B: accent[2] },
                        hero_bg: Color { A: 12, R: 0, G: 0, B: 0 },
                        bubble_bg: Color { A: 240, R: 255, G: 255, B: 255 },
                        sakura_rgb: accent,
                    }
                }
            }
        };
        if s.sched_accent > 0 {
            if let Some(&custom) = nacre_core::settings::ACCENTS.get((s.sched_accent - 1) as usize) {
                p.accent = custom;
                p.today_rgb = custom;
                p.event_colors[0] = custom;
                p.seg_active = Color { A: if crystal { 232 } else { 244 }, R: custom[0], G: custom[1], B: custom[2] };
                p.today_soft = Color { A: if crystal { 82 } else if dark { 58 } else { 36 }, R: custom[0], G: custom[1], B: custom[2] };
                p.row_live = Color { A: if crystal { 72 } else if dark { 48 } else { 32 }, R: custom[0], G: custom[1], B: custom[2] };
                p.sakura_rgb = custom;
            }
        }
        p
    }
}

fn visible_cap_for(kind: Kind, mode: ViewMode, adding: bool) -> usize {
    match (kind, mode) {
        (Kind::ScheduleLarge, ViewMode::Day | ViewMode::Week) => if adding { 3 } else { 4 },
        (Kind::ScheduleLarge, ViewMode::Month) => if adding { 2 } else { 3 },
        (Kind::Schedule, ViewMode::Week) => if adding { 1 } else { 2 },
        (Kind::Schedule, ViewMode::Day | ViewMode::Month) => if adding { 2 } else { 3 },
        (_, ViewMode::Year) => 0,
        _ => 3,
    }
}

struct Hand {
    v: SpriteVisual,
    which: u8,
    offset: Option<i32>,
}

struct Widget {
    kind: Kind,
    popup: Popup,
    pos: (i32, i32),
    size: (f32, f32),
    hands: Vec<Hand>,
    sig: String,
    hover: bool,
    tracking: bool,
    sched: Option<ScheduleView>,
    hits: Vec<HitRegion>,
    list_rect: Option<Rect>,
    hover_hit: Option<HitAction>,
}

struct Drag {
    idx: usize,
    grab: (i32, i32),
    start: (i32, i32),
    moved: bool,
}

struct Gallery {
    popup: Popup,
    cat: Option<Category>,
    query: String,
    cards: Vec<(Kind, Rect)>,
    cats: Vec<(Option<Category>, Rect)>,
    done: Rect,
    conts: Vec<(Rect, ContainerVisual, f32)>,
    hover: Option<usize>,
    tracking: bool,
    press: Option<(Kind, (i32, i32))>,
    closing: bool,
    scroll: f32,
    max_scroll: f32,
    viewport: Rect,
}

struct Mgr {
    ctl: HWND,
    comp: Compositor,
    gfx: Option<Gfx>,
    dpi: f32,
    mon: nacre_core::display::Area,
    list: Vec<Widget>,
    cache: HashMap<String, (CompositionDrawingSurface, i32, i32)>,
    edit: bool,
    gallery: Option<Gallery>,
    drag: Option<Drag>,
    menu: Option<Menu>,
    menu_for: Option<usize>,
    cpu_prev: Option<(u64, u64)>,
    cpu: u8,
    ram: u8,
    ticks: u32,
    pending_remove: Option<HWND>,
    slot: Option<Popup>,
    slot_at: Option<(i32, i32, i32, i32)>,
    snap: Option<(HWND, (i32, i32), (i32, i32), std::time::Instant)>,
    agenda: Option<MonthAgenda>,
    cal_months: HashMap<(i32, u32), MonthMap>,
    cal_requested: HashMap<(i32, u32), std::time::Instant>,
    tasks_rev: u64,
    agenda_rev: u64,
    editing_widget: Option<HWND>,
    edit_prev: isize,
    last_default_mode: ViewMode,
}

thread_local! {
    static MGR: RefCell<Option<Mgr>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Mgr) -> R) -> Option<R> {
    MGR.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

pub fn tasks_changed() {
    let h = CTL_HWND.load(Ordering::Relaxed);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), WM_WIDGET_TASKS, WPARAM(0), LPARAM(0));
        }
    }
}

fn today_date() -> schedule::Date {
    let n = time::local_now();
    (n.year, n.month, n.day)
}

fn list_file() -> std::path::PathBuf {
    paths::config_dir().join("widgets.txt")
}

fn col(rgb: [u8; 3], a: u8) -> Color {
    Color { A: a, R: rgb[0], G: rgb[1], B: rgb[2] }
}

fn recolor(b: &nacre_platform::icons::Bitmap, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = b.bgra.clone();
    for px in out.chunks_exact_mut(4) {
        let a = px[3] as u32;
        px[0] = (rgb[2] as u32 * a / 255) as u8;
        px[1] = (rgb[1] as u32 * a / 255) as u8;
        px[2] = (rgb[0] as u32 * a / 255) as u8;
    }
    out
}

fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

fn hit(r: Rect, x: f32, y: f32) -> bool {
    x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
}

fn lang() -> nacre_core::i18n::Lang {
    prefs::get().lang
}

fn month_label(m: u32) -> String {
    nacre_core::i18n::month_name(lang(), m, calendar::month_name(m)).to_string()
}

fn weekday_label(wd: u32) -> String {
    const ID: [&str; 7] = ["Minggu", "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu"];
    const EN: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    const ES: [&str; 7] = ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"];
    const VI: [&str; 7] = ["Chủ Nhật", "Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy"];
    match lang() {
        nacre_core::i18n::Lang::Id => ID[(wd % 7) as usize],
        nacre_core::i18n::Lang::En => EN[(wd % 7) as usize],
        nacre_core::i18n::Lang::Es => ES[(wd % 7) as usize],
        nacre_core::i18n::Lang::Vi => VI[(wd % 7) as usize],
    }.to_string()
}

fn hhmm(h: u32, m: u32) -> String {
    if prefs::get().clock_24h {
        let sep = if lang() == nacre_core::i18n::Lang::Id { '.' } else { ':' };
        format!("{h:02}{sep}{m:02}")
    } else {
        format!("{}:{m:02}", if h % 12 == 0 { 12 } else { h % 12 })
    }
}

fn utc_minutes() -> i32 {
    let n = time::local_now();
    (n.hour * 60 + n.minute) as i32 - sys::utc_offset_min()
}

fn area(mon: nacre_core::display::Area, dpi: f32) -> widgets::Rect {
    let top = (44.0 * dpi) as i32;
    let side = (20.0 * dpi) as i32;
    (mon.x + side, mon.y + top, mon.w - 2 * side, mon.h - top - (120.0 * dpi) as i32)
}

fn widget_monitor() -> nacre_core::display::Monitor {
    nacre_platform::monitors::target(prefs::get().widget_screen)
}

fn style() -> u8 {
    prefs::get().widget_style
}

fn palette(kind: Kind) -> (Option<Color>, [u8; 3]) {
    if style() == 1 {
        return (None, [255, 255, 255]);
    }
    let dark = prefs::look(prefs::Role::Themed).dark;
    if dark || kind.dark_card() {
        (Some(Color { A: 240, R: 28, G: 28, B: 30 }), [255, 255, 255])
    } else if kind.frosted_card() {
        (Some(Color { A: 205, R: 246, G: 246, B: 248 }), [22, 22, 24])
    } else {
        (Some(Color { A: 248, R: 255, G: 255, B: 255 }), [22, 22, 24])
    }
}

fn card_radius_dp(kind: Kind) -> f32 {
    if matches!(kind, Kind::Schedule | Kind::ScheduleLarge | Kind::Calendar | Kind::Month) {
        schedule::radius_from_round(prefs::get().sched_round)
    } else {
        RADIUS
    }
}

fn sched_monday_first() -> bool {
    schedule::monday_first_for(prefs::get().sched_week_start, lang())
}

fn schedule_card_palette(kind: Kind, theme: WidgetTheme) -> (Option<Color>, Option<Color>, [u8; 3]) {
    if theme == WidgetTheme::Classic {
        let (card, fg) = palette(kind);
        return (card, None, fg);
    }
    if style() == 1 {
        let veil = match theme {
            WidgetTheme::ShinPink => Color { A: 46, R: 255, G: 162, B: 206 },
            WidgetTheme::Ocean => Color { A: 44, R: 96, G: 185, B: 255 },
            WidgetTheme::Matcha => Color { A: 44, R: 92, G: 214, B: 152 },
            WidgetTheme::Lavender => Color { A: 46, R: 188, G: 144, B: 255 },
            WidgetTheme::Sunset => Color { A: 44, R: 255, G: 168, B: 112 },
            WidgetTheme::Classic => Color { A: 0, R: 0, G: 0, B: 0 },
        };
        return (None, Some(veil), [255, 255, 255]);
    }
    let dark = prefs::look(prefs::Role::Themed).dark;
    match (theme, dark) {
        (WidgetTheme::ShinPink, true) => (Some(Color { A: 246, R: 34, G: 20, B: 29 }), None, [255, 240, 247]),
        (WidgetTheme::ShinPink, false) => (Some(Color { A: 252, R: 255, G: 245, B: 249 }), None, [62, 24, 44]),
        (WidgetTheme::Ocean, true) => (Some(Color { A: 246, R: 18, G: 28, B: 41 }), None, [234, 246, 255]),
        (WidgetTheme::Ocean, false) => (Some(Color { A: 252, R: 242, G: 249, B: 255 }), None, [16, 42, 68]),
        (WidgetTheme::Matcha, true) => (Some(Color { A: 246, R: 20, G: 33, B: 26 }), None, [236, 252, 241]),
        (WidgetTheme::Matcha, false) => (Some(Color { A: 252, R: 243, G: 251, B: 245 }), None, [22, 50, 34]),
        (WidgetTheme::Lavender, true) => (Some(Color { A: 246, R: 29, G: 23, B: 41 }), None, [245, 240, 255]),
        (WidgetTheme::Lavender, false) => (Some(Color { A: 252, R: 248, G: 244, B: 255 }), None, [46, 26, 74]),
        (WidgetTheme::Sunset, true) => (Some(Color { A: 246, R: 38, G: 26, B: 20 }), None, [255, 244, 236]),
        (WidgetTheme::Sunset, false) => (Some(Color { A: 252, R: 255, G: 248, B: 242 }), None, [64, 30, 16]),
        (WidgetTheme::Classic, _) => {
            let (card, fg) = palette(kind);
            (card, None, fg)
        }
    }
}

pub fn compact_cache() {
    with(|m| {
        if m.gallery.is_none() && m.editing_widget.is_none() && !m.cache.is_empty() {
            m.cache.clear();
            m.cache.shrink_to_fit();
        }
        if m.cal_requested.len() > 12 {
            m.cal_requested.retain(|_, ts| ts.elapsed().as_secs() < 600);
        }
    });
}

pub fn init(comp: &Compositor) -> windows_core::Result<()> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("AbraWidgetsCtl");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(ctl_proc), hInstance: hi, lpszClassName: class, ..Default::default() });
        let ctl = CreateWindowExW(WINDOW_EX_STYLE(0), class, w!("abra-widgets"), WS_POPUP, 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi), None)?;
        CTL_HWND.store(ctl.0 as isize, Ordering::Relaxed);
        let monitor = widget_monitor();
        let dpi = monitor.scale();
        MGR.with(|c| {
            *c.borrow_mut() = Some(Mgr {
                ctl,
                comp: comp.clone(),
                gfx: Gfx::shared(comp).ok(),
                dpi,
                mon: monitor.area,
                list: Vec::new(),
                cache: HashMap::new(),
                edit: false,
                gallery: None,
                drag: None,
                menu: None,
                menu_for: None,
                cpu_prev: sys::cpu_times(),
                cpu: 0,
                ram: sys::memory_load().unwrap_or(0),
                ticks: 0,
                pending_remove: None,
                slot: None,
                slot_at: None,
                snap: None,
                agenda: None,
                cal_months: HashMap::new(),
                cal_requested: HashMap::new(),
                tasks_rev: 0,
                agenda_rev: 0,
                editing_widget: None,
                edit_prev: 0,
                last_default_mode: prefs::get().sched_default_mode,
            })
        });
        prefs::listen(ctl);
        SetTimer(Some(ctl), T_TICK, 1000, None);
    }
    with(|m| m.load());
    Ok(())
}

pub fn open_gallery() {
    with(|m| m.open_gallery());
}

impl Mgr {
    fn pitch(&self) -> i32 {
        ((widgets::CELL + widgets::GAP) * self.dpi).round() as i32
    }

    fn grid(&self) -> ((i32, i32), i32, (i32, i32)) {
        let ar = area(self.mon, self.dpi);
        let step = self.pitch();
        let gap = (widgets::GAP * self.dpi).round() as i32;
        ((ar.0, ar.1), step, (((ar.2 + gap) / step).max(1), ((ar.3 + gap) / step).max(1)))
    }

    fn cell_of(&self, pos: (i32, i32)) -> (i32, i32) {
        let (o, step, _) = self.grid();
        (((pos.0 - o.0) as f32 / step as f32).round() as i32, ((pos.1 - o.1) as f32 / step as f32).round() as i32)
    }

    fn cell_px(&self, cell: (i32, i32)) -> (i32, i32) {
        let (o, step, _) = self.grid();
        (o.0 + cell.0 * step, o.1 + cell.1 * step)
    }

    fn cells_taken(&self, skip: Option<usize>) -> Vec<widgets::Rect> {
        self.list
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != skip)
            .map(|(_, w)| {
                let c = self.cell_of(w.pos);
                let (cw, ch) = w.kind.cells();
                (c.0, c.1, cw as i32, ch as i32)
            })
            .collect()
    }

    fn slot_kind(&self, skip: Option<usize>, kind: Kind, pos: (i32, i32)) -> (i32, i32) {
        let (_, _, grid) = self.grid();
        let (cw, ch) = kind.cells();
        let cell = widgets::nearest_cell(&self.cells_taken(skip), (cw as i32, ch as i32), self.cell_of(pos), grid).unwrap_or_else(|| self.cell_of(pos));
        self.cell_px(cell)
    }

    fn slot_for(&self, skip: Option<usize>, _size: (i32, i32), pos: (i32, i32)) -> (i32, i32) {
        let kind = skip.and_then(|i| self.list.get(i)).map(|w| w.kind).unwrap_or(Kind::Clock);
        self.slot_kind(skip, kind, pos)
    }

    fn load(&mut self) {
        let placed = widgets::from_text(&std::fs::read_to_string(list_file()).unwrap_or_default());
        let mut moved = false;
        for p in placed {
            let want = (p.x + self.mon.x, p.y + self.mon.y);
            let at = self.slot_kind(None, p.kind, want);
            moved |= at != want;
            self.spawn(p.kind, at, false);
        }
        if moved {
            self.save();
        }
        log::line("widgets", &format!("{} widget dimuat", self.list.len()));
    }

    fn save(&self) {
        let list: Vec<Placed> = self.list.iter().map(|w| Placed { kind: w.kind, x: w.pos.0 - self.mon.x, y: w.pos.1 - self.mon.y }).collect();
        let _ = std::fs::create_dir_all(paths::config_dir());
        let _ = std::fs::write(list_file(), widgets::to_text(&list));
    }

    fn follow_monitor(&mut self) -> bool {
        let m = widget_monitor();
        if m.area == self.mon && (m.scale() - self.dpi).abs() < 0.01 {
            return false;
        }
        self.end_schedule_edit();
        let old = self.mon;
        let rel: Vec<(Kind, (i32, i32), Option<ScheduleView>)> = self.list.iter().map(|w| (w.kind, (w.pos.0 - old.x, w.pos.1 - old.y), w.sched.clone())).collect();
        for w in self.list.drain(..) {
            unsafe {
                let _ = DestroyWindow(w.popup.hwnd);
            }
        }
        self.cache.clear();
        self.mon = m.area;
        self.dpi = m.scale();
        for (k, r, sched) in rel {
            let at = self.slot_kind(None, k, (r.0 + m.area.x, r.1 + m.area.y));
            if let Some(idx) = self.spawn_with_state(k, at, false, sched) {
                let _ = idx;
            }
        }
        self.save();
        log::line("widgets", &format!("pindah ke layar {}x{} di ({},{})", m.area.w, m.area.h, m.area.x, m.area.y));
        true
    }

    fn rebuild_all(&mut self) {
        self.end_schedule_edit();
        let pref = prefs::get();
        let pref_theme = pref.sched_theme;
        let mode_changed = pref.sched_default_mode != self.last_default_mode;
        self.last_default_mode = pref.sched_default_mode;
        let placed: Vec<(Kind, (i32, i32), Option<ScheduleView>)> = self
            .list
            .iter()
            .map(|w| {
                let mut sv = w.sched.clone();
                if let Some(s) = sv.as_mut() {
                    s.theme = pref_theme;
                    if mode_changed {
                        s.set_mode(pref.sched_default_mode);
                    }
                }
                (w.kind, w.pos, sv)
            })
            .collect();
        for w in self.list.drain(..) {
            unsafe {
                let _ = DestroyWindow(w.popup.hwnd);
            }
        }
        self.cache.clear();
        self.cache.shrink_to_fit();
        for (k, p, sched) in placed {
            self.spawn_with_state(k, p, false, sched);
        }
        Gfx::trim_shared();
    }

    fn spawn(&mut self, kind: Kind, pos: (i32, i32), pop: bool) -> Option<usize> {
        self.spawn_with_state(kind, pos, pop, None)
    }

    fn spawn_with_state(&mut self, kind: Kind, pos: (i32, i32), pop: bool, prev_sched: Option<ScheduleView>) -> Option<usize> {
        let d = self.dpi;
        let (w, h) = widgets::size_of(kind, d);
        let m = MARGIN * d;
        let rad = card_radius_dp(kind) * d;
        let base = GlassParams::dark((w, h), rad);
        let glass = if style() == 1 { prefs::glass((w, h), rad, prefs::Role::Dock) } else { base };
        let mut popup = Popup::new(&self.comp, w!("AbraWidget"), Some(widget_proc), WINDOW_EX_STYLE(0), glass).ok()?;
        let _ = popup.set_rect(pos.0 - m as i32, pos.1 - m as i32, (w + 2.0 * m) as i32, (h + 2.0 * m) as i32);
        if style() == 1 {
            let c = sys::conditions();
            let _ = popup.panel.set_tier(if !c.transparency || c.battery_saver { Tier::Solid } else { Tier::Full });
            let _ = popup.panel.set_rect(m, m, w, h);
            let _ = popup.panel.set_radius(rad);
        } else {
            let _ = popup.panel.set_rect(0.0, 0.0, 0.0, 0.0);
        }
        let _ = popup.content.SetOffset(Vector3 { X: m, Y: m, Z: 0.0 });
        unsafe {
            let _ = SetWindowPos(popup.hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        popup.show();
        let sched = if kind.interactive() {
            let p = prefs::get();
            let mut sv = prev_sched.unwrap_or_else(|| ScheduleView::with_defaults(today_date(), p.sched_default_mode, p.sched_theme));
            sv.theme = p.sched_theme;
            sv.adding = None;
            sv.caret = false;
            sv.surrogate = None;
            Some(sv)
        } else {
            None
        };
        let req_ym = sched.as_ref().map(|s| (s.view_year, s.view_month));
        self.list.push(Widget {
            kind,
            popup,
            pos,
            size: (w, h),
            hands: vec![],
            sig: String::new(),
            hover: false,
            tracking: false,
            sched,
            hits: vec![],
            list_rect: None,
            hover_hit: None,
        });
        let i = self.list.len() - 1;
        if let Some((y, mo)) = req_ym {
            self.ensure_month_agenda(y, mo, false);
        }
        self.paint(i);
        if pop {
            let wd = &self.list[i];
            let _ = motion::pop_in(&self.comp, wd.popup.root(), self.center(i), 0.4, 1.06, 0, 380);
        }
        Some(i)
    }

    fn ensure_month_agenda(&mut self, year: i32, month: u32, force: bool) {
        let key = (year, month);
        if !force {
            if let Some(ts) = self.cal_requested.get(&key) {
                if ts.elapsed().as_secs() < 300 {
                    return;
                }
            }
        }
        if self.agenda.is_none() {
            let hw = self.ctl.0 as isize;
            self.agenda = Some(agenda::spawn_month(move || unsafe {
                let _ = PostMessageW(Some(HWND(hw as *mut _)), WM_WIDGET_AGENDA, WPARAM(0), LPARAM(0));
            }));
        }
        if let Some(a) = &self.agenda {
            self.cal_requested.insert(key, std::time::Instant::now());
            let _ = a.requests.send(key);
        }
    }

    fn ensure_view_agenda(&mut self, view: &ScheduleView, force: bool) {
        self.ensure_month_agenda(view.view_year, view.view_month, force);
        if (view.selected.0, view.selected.1) != (view.view_year, view.view_month) {
            self.ensure_month_agenda(view.selected.0, view.selected.1, force);
        }
        if view.mode == ViewMode::Week {
            let monday_first = sched_monday_first();
            let wk = view.week_days(monday_first);
            let a = (wk[0].0, wk[0].1);
            let b = (wk[6].0, wk[6].1);
            self.ensure_month_agenda(a.0, a.1, force);
            if b != a {
                self.ensure_month_agenda(b.0, b.1, force);
            }
        }
    }

    fn on_agenda(&mut self) {
        let Some(a) = &self.agenda else { return };
        let mut changed_months = Vec::new();
        while let Ok((ym, ans)) = a.answers.try_recv() {
            if self.cal_months.len() >= 6 && !self.cal_months.contains_key(&ym) {
                self.cal_months.clear();
            }
            self.cal_months.insert(ym, ans.unwrap_or_default());
            changed_months.push(ym);
        }
        if changed_months.is_empty() {
            return;
        }
        self.agenda_rev = self.agenda_rev.wrapping_add(1);
        let monday_first = sched_monday_first();
        for i in 0..self.list.len() {
            let needs_paint = self.list[i].sched.as_ref().is_some_and(|sv| {
                if changed_months.contains(&(sv.view_year, sv.view_month)) || changed_months.contains(&(sv.selected.0, sv.selected.1)) {
                    return true;
                }
                match sv.mode {
                    ViewMode::Week => {
                        let wk = sv.week_days(monday_first);
                        changed_months.contains(&(wk[0].0, wk[0].1)) || changed_months.contains(&(wk[6].0, wk[6].1))
                    }
                    ViewMode::Year => changed_months.iter().any(|(y, _)| *y == sv.view_year),
                    _ => false,
                }
            });
            if needs_paint {
                self.paint(i);
            }
        }
    }

    fn on_tasks_changed(&mut self) {
        self.tasks_rev = self.tasks_rev.wrapping_add(1);
        for i in 0..self.list.len() {
            if self.list[i].kind.interactive() {
                self.paint(i);
            }
        }
    }

    fn cal_items_for(&self, date: schedule::Date) -> Vec<CalItem> {
        let Some(map) = self.cal_months.get(&(date.0, date.1)) else { return Vec::new() };
        let Some(list) = map.get(&date) else { return Vec::new() };
        list.iter()
            .map(|e| CalItem { title: e.title.clone(), minute: e.minute, minutes: e.minutes, link: e.link.clone() })
            .collect()
    }

    fn month_event_mask(&self, year: i32, month: u32) -> u32 {
        self.cal_months.get(&(year, month)).map_or(0, |m| agenda::event_days_mask(m, year, month))
    }

    fn entries_for_date(&self, date: schedule::Date) -> Vec<Entry> {
        let n = time::local_now();
        let today = (n.year, n.month, n.day);
        let now_min = n.hour * 60 + n.minute;
        let p = prefs::get();
        let events = if p.sched_show_events { self.cal_items_for(date) } else { Vec::new() };
        if p.sched_show_tasks {
            crate::tasks::with(|list| schedule::merge_day(date, today, now_min, &events, list))
        } else {
            let empty = nacre_core::todo::List::default();
            schedule::merge_day(date, today, now_min, &events, &empty)
        }
    }

    fn center(&self, i: usize) -> Vector3 {
        let w = &self.list[i];
        let m = MARGIN * self.dpi;
        Vector3 { X: m + w.size.0 / 2.0, Y: m + w.size.1 / 2.0, Z: 0.0 }
    }

    fn sig_for(&self, i: usize) -> String {
        let n = time::local_now();
        let w = &self.list[i];
        match w.kind {
            Kind::Clock => format!("{}", n.day),
            Kind::WorldClock => format!("{}{}", n.day, n.hour),
            Kind::Calendar | Kind::Month => format!("{}-{}-{}", n.year, n.month, n.day),
            Kind::Schedule | Kind::ScheduleLarge => {
                let s = w.sched.as_ref().map(|v| {
                    format!(
                        "{:?}:{:?}:{}-{}:{}-{}-{}:{}:{:?}:{:?}",
                        v.mode, v.theme, v.view_year, v.view_month, v.selected.0, v.selected.1, v.selected.2, v.scroll, v.adding, v.caret
                    )
                }).unwrap_or_default();
                format!("{}-{}-{}-{}:{}|{}|{}|{}|{:?}", n.year, n.month, n.day, n.hour, n.minute, self.tasks_rev, self.agenda_rev, s, w.hover_hit)
            }
            Kind::Digital => format!("{}{}{}", n.day, n.hour, n.minute),
            Kind::Battery => format!("{:?}", sys::battery()),
            Kind::System => format!("{}-{}", self.cpu, self.ram),
        }
    }

    fn paint(&mut self, i: usize) {
        if i >= self.list.len() {
            return;
        }
        let kind = self.list[i].kind;
        let (w, h) = self.list[i].size;
        let content = self.list[i].popup.content.clone();
        if let Ok(k) = content.Children() {
            let _ = k.RemoveAll();
        }
        let (hands, hits, list_rect) = self.draw(&content, kind, w, h, false, Some(i));
        if self.edit {
            self.badge(&content);
        }
        let wd = &mut self.list[i];
        wd.hands = hands;
        wd.hits = hits;
        wd.list_rect = list_rect;
        let sig = self.sig_for(i);
        self.list[i].sig = sig;
        self.turn_hands(i, false);
    }

    fn badge(&self, c: &ContainerVisual) {
        let d = self.dpi;
        let s = 22.0 * d;
        let _ = self.rr(c, (-7.0 * d, -7.0 * d, s, s), s / 2.0, Color { A: 240, R: 72, G: 72, B: 76 });
        let _ = self.rr(c, (-7.0 * d + 6.0 * d, -7.0 * d + s / 2.0 - 1.0 * d, s - 12.0 * d, 2.0 * d), d, Color { A: 255, R: 255, G: 255, B: 255 });
    }

    fn badge_hit(&self, i: usize, x: f32, y: f32) -> bool {
        let d = self.dpi;
        let m = MARGIN * d;
        self.edit && hit((m - 9.0 * d, m - 9.0 * d, 26.0 * d, 26.0 * d), x, y) && i < self.list.len()
    }

    fn text_surf(&mut self, s: &str, px: i32, weight: i32, rgb: [u8; 3]) -> Option<(CompositionDrawingSurface, i32, i32)> {
        if s.is_empty() {
            return None;
        }
        let key = format!("{px}|{weight}|{rgb:?}|{s}");
        if let Some(v) = self.cache.get(&key) {
            return Some(v.clone());
        }
        let st = Style { px, weight };
        let (tw, th) = measure(s, &st);
        let bmp = render(s, &st, tw + 2, th)?;
        let surf = self.gfx.as_ref()?.surface_from_bgra(bmp.w, bmp.h, &recolor(&bmp, rgb)).ok()?;
        if self.cache.len() > CACHE_CAP {
            self.cache.clear();
            self.cache.shrink_to_fit();
        }
        let v = (surf, bmp.w as i32, bmp.h as i32);
        self.cache.insert(key, v.clone());
        Some(v)
    }

    fn glyph_surf(&mut self, g: &str, px: i32, rgb: [u8; 3]) -> Option<(CompositionDrawingSurface, i32, i32)> {
        let key = format!("g|{px}|{rgb:?}|{g}");
        if let Some(v) = self.cache.get(&key) {
            return Some(v.clone());
        }
        let b = (px as f32 * 1.6) as i32;
        let bmp = render_face(g, &Style { px, weight: 400 }, ICON_FACE, b, b)?;
        let surf = self.gfx.as_ref()?.surface_from_bgra(bmp.w, bmp.h, &recolor(&bmp, rgb)).ok()?;
        if self.cache.len() > CACHE_CAP {
            self.cache.clear();
            self.cache.shrink_to_fit();
        }
        let v = (surf, bmp.w as i32, bmp.h as i32);
        self.cache.insert(key, v.clone());
        Some(v)
    }

    fn sym_surf(&mut self, s: Sym, px: u32, rgb: [u8; 3]) -> Option<(CompositionDrawingSurface, i32, i32)> {
        let n = px.max(8);
        let key = format!("sym|{s:?}|{n}|{rgb:?}");
        if let Some(v) = self.cache.get(&key) {
            return Some(v.clone());
        }
        let data = symbols::render(s, n, rgb);
        let (cd, cw, ch) = symbols::crop_ink(&data, n, n)?;
        let surf = self.gfx.as_ref()?.surface_from_bgra(cw, ch, &cd).ok()?;
        if self.cache.len() > CACHE_CAP {
            self.cache.clear();
            self.cache.shrink_to_fit();
        }
        let v = (surf, cw as i32, ch as i32);
        self.cache.insert(key, v.clone());
        Some(v)
    }

    fn shin_surf(&mut self, px: u32, mood: Mood) -> Option<(CompositionDrawingSurface, i32, i32)> {
        let n = px.max(16);
        let key = format!("shin|{n}|{mood:?}");
        if let Some(v) = self.cache.get(&key) {
            return Some(v.clone());
        }
        let data = mascot::render_shin(n, mood);
        let surf = self.gfx.as_ref()?.surface_from_bgra(n, n, &data).ok()?;
        if self.cache.len() > CACHE_CAP {
            self.cache.clear();
            self.cache.shrink_to_fit();
        }
        let v = (surf, n as i32, n as i32);
        self.cache.insert(key, v.clone());
        Some(v)
    }

    fn sakura_surf(&mut self, px: u32, rgb: [u8; 3]) -> Option<(CompositionDrawingSurface, i32, i32)> {
        let n = px.max(10);
        let key = format!("sakura|{n}|{rgb:?}");
        if let Some(v) = self.cache.get(&key) {
            return Some(v.clone());
        }
        let data = mascot::render_sakura(n, rgb);
        let surf = self.gfx.as_ref()?.surface_from_bgra(n, n, &data).ok()?;
        if self.cache.len() > CACHE_CAP {
            self.cache.clear();
            self.cache.shrink_to_fit();
        }
        let v = (surf, n as i32, n as i32);
        self.cache.insert(key, v.clone());
        Some(v)
    }

    fn put(&self, p: &ContainerVisual, s: &CompositionDrawingSurface, x: f32, y: f32, w: f32, h: f32, op: f32) -> Option<SpriteVisual> {
        let go = || -> windows_core::Result<SpriteVisual> {
            let b = self.comp.CreateSurfaceBrushWithSurface(s)?;
            b.SetStretch(CompositionStretch::None)?;
            let v = self.comp.CreateSpriteVisual()?;
            v.SetBrush(&b)?;
            v.SetSize(Vector2 { X: w, Y: h })?;
            v.SetOffset(Vector3 { X: x.round(), Y: y.round(), Z: 0.0 })?;
            v.SetOpacity(op)?;
            p.Children()?.InsertAtTop(&v)?;
            Ok(v)
        };
        go().ok()
    }

    fn text_width(&self, s: &str, px: f32, weight: i32) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        measure(s, &Style { px: px.round() as i32, weight }).0 as f32
    }

    fn fit_text(&self, s: &str, px: f32, weight: i32, max_w: f32) -> String {
        if max_w <= 4.0 || s.is_empty() {
            return String::new();
        }
        if self.text_width(s, px, weight) <= max_w {
            return s.to_string();
        }
        let mut chars: Vec<char> = s.chars().collect();
        while !chars.is_empty() {
            chars.pop();
            let t = format!("{}\u{2026}", chars.iter().collect::<String>().trim_end());
            if self.text_width(&t, px, weight) <= max_w {
                return t;
            }
        }
        String::new()
    }

    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, p: &ContainerVisual, s: &str, px: f32, weight: i32, rgb: [u8; 3], x: f32, y: f32, anchor: u8, op: f32) -> f32 {
        let Some((surf, w, h)) = self.text_surf(s, px.round() as i32, weight, rgb) else { return 0.0 };
        let x = match anchor {
            1 => x - w as f32 / 2.0,
            2 => x - w as f32,
            _ => x,
        };
        self.put(p, &surf, x, y, w as f32, h as f32, op);
        w as f32
    }

    #[allow(clippy::too_many_arguments)]
    fn text_mid(&mut self, p: &ContainerVisual, s: &str, px: f32, weight: i32, rgb: [u8; 3], x: f32, cy: f32, anchor: u8, op: f32) -> f32 {
        let Some((surf, w, h)) = self.text_surf(s, px.round() as i32, weight, rgb) else { return 0.0 };
        let x = match anchor {
            1 => x - w as f32 / 2.0,
            2 => x - w as f32,
            _ => x,
        };
        self.put(p, &surf, x, cy - h as f32 / 2.0, w as f32, h as f32, op);
        w as f32
    }

    fn glyph(&mut self, p: &ContainerVisual, g: &str, px: f32, rgb: [u8; 3], cx: f32, cy: f32, op: f32) {
        let Some((surf, w, h)) = self.glyph_surf(g, px.round() as i32, rgb) else { return };
        self.put(p, &surf, cx - w as f32 / 2.0, cy - h as f32 / 2.0, w as f32, h as f32, op);
    }

    #[allow(clippy::too_many_arguments)]
    fn sym(&mut self, p: &ContainerVisual, s: Sym, cx: f32, cy: f32, px: f32, rgb: [u8; 3], op: f32) {
        let Some((surf, w, h)) = self.sym_surf(s, px.round().max(8.0) as u32, rgb) else { return };
        self.put(p, &surf, cx - w as f32 / 2.0, cy - h as f32 / 2.0, w as f32, h as f32, op);
    }

    fn shin(&mut self, p: &ContainerVisual, cx: f32, cy: f32, px: f32, mood: Mood, op: f32) {
        let Some((surf, w, h)) = self.shin_surf(px.round().max(16.0) as u32, mood) else { return };
        self.put(p, &surf, cx - w as f32 / 2.0, cy - h as f32 / 2.0, w as f32, h as f32, op);
    }

    #[allow(clippy::too_many_arguments)]
    fn sakura(&mut self, p: &ContainerVisual, cx: f32, cy: f32, px: f32, rgb: [u8; 3], op: f32) {
        let Some((surf, w, h)) = self.sakura_surf(px.round().max(10.0) as u32, rgb) else { return };
        self.put(p, &surf, cx - w as f32 / 2.0, cy - h as f32 / 2.0, w as f32, h as f32, op);
    }

    fn rr(&self, p: &ContainerVisual, r: Rect, radius: f32, c: Color) -> Option<SpriteVisual> {
        let go = || -> windows_core::Result<SpriteVisual> {
            let v = self.comp.CreateSpriteVisual()?;
            v.SetSize(Vector2 { X: r.2, Y: r.3 })?;
            v.SetOffset(Vector3 { X: r.0, Y: r.1, Z: 0.0 })?;
            v.SetBrush(&self.comp.CreateColorBrushWithColor(c)?)?;
            if radius > 0.0 {
                let g = self.comp.CreateRoundedRectangleGeometry()?;
                g.SetSize(Vector2 { X: r.2, Y: r.3 })?;
                g.SetCornerRadius(Vector2 { X: radius, Y: radius })?;
                let clip = self.comp.CreateGeometricClip()?;
                clip.SetGeometry(&g)?;
                v.SetClip(&clip)?;
            }
            p.Children()?.InsertAtTop(&v)?;
            Ok(v)
        };
        go().ok()
    }

    fn shadow(&self, p: &ContainerVisual, w: f32, h: f32, radius: f32, op: f32) {
        let d = self.dpi;
        let s = nacre_core::notch::shade::rounded(radius, 16.0 * d, 5.0 * d);
        let Some(gfx) = self.gfx.as_ref() else { return };
        let go = || -> windows_core::Result<()> {
            let surf = gfx.surface_from_bgra(s.w, s.h, &s.bgra)?;
            let src = self.comp.CreateSurfaceBrushWithSurface(&surf)?;
            src.SetStretch(CompositionStretch::Fill)?;
            let ng = self.comp.CreateNineGridBrush()?;
            ng.SetSource(&src)?;
            let (l, t, r, b) = s.insets;
            ng.SetInsetsWithValues(l, t, r, b)?;
            let v = self.comp.CreateSpriteVisual()?;
            v.SetBrush(&ng)?;
            let mg = s.margin as f32;
            v.SetOffset(Vector3 { X: -mg, Y: -mg, Z: 0.0 })?;
            v.SetSize(Vector2 { X: w + 2.0 * mg, Y: h + 2.0 * mg + s.dy as f32 })?;
            v.SetOpacity(op)?;
            p.Children()?.InsertAtTop(&v)?;
            Ok(())
        };
        let _ = go();
    }

    fn draw(&mut self, p: &ContainerVisual, kind: Kind, w: f32, h: f32, preview: bool, widget_idx: Option<usize>) -> (Vec<Hand>, Vec<HitRegion>, Option<Rect>) {
        let d = self.dpi;
        let radius = card_radius_dp(kind) * d;
        let pref = prefs::get();
        let sched_theme = if kind.interactive() {
            widget_idx
                .and_then(|i| self.list.get(i))
                .and_then(|wd| wd.sched.as_ref())
                .map_or(pref.sched_theme, |s| s.theme)
        } else {
            WidgetTheme::Classic
        };
        let (card, crystal_tint, fg) = if kind.interactive() {
            schedule_card_palette(kind, sched_theme)
        } else {
            let (c, f) = palette(kind);
            (c, None, f)
        };
        match card {
            Some(c) => {
                self.shadow(p, w, h, radius, if preview { 0.22 } else { 0.34 });
                let _ = self.rr(p, (0.0, 0.0, w, h), radius, c);
            }
            None if preview => {
                let pc = match sched_theme {
                    WidgetTheme::ShinPink => Color { A: 92, R: 255, G: 186, B: 218 },
                    WidgetTheme::Ocean => Color { A: 88, R: 120, G: 196, B: 255 },
                    WidgetTheme::Matcha => Color { A: 88, R: 112, G: 214, B: 160 },
                    WidgetTheme::Lavender => Color { A: 92, R: 196, G: 158, B: 255 },
                    WidgetTheme::Sunset => Color { A: 90, R: 255, G: 178, B: 126 },
                    WidgetTheme::Classic => Color { A: 70, R: 255, G: 255, B: 255 },
                };
                let _ = self.rr(p, (0.0, 0.0, w, h), radius, pc);
            }
            None => {
                if let Some(tint) = crystal_tint {
                    let _ = self.rr(p, (0.0, 0.0, w, h), radius, tint);
                }
            }
        }
        let mut hands = Vec::new();
        let mut hits = Vec::new();
        let mut list_rect = None;
        let n = time::local_now();
        match kind {
            Kind::Clock => {
                let r = (w.min(h) - 24.0 * d) / 2.0;
                self.face(p, w / 2.0, h / 2.0, r, None, true, &mut hands);
            }
            Kind::WorldClock => {
                let pad = 12.0 * d;
                let r = ((w - 2.0 * pad - 3.0 * 10.0 * d) / 8.0).min((h - 54.0 * d) / 2.0);
                let slot = (w - 2.0 * pad) / 4.0;
                let utc = utc_minutes();
                let local = sys::utc_offset_min();
                for (k, city) in widgets::CITIES.iter().enumerate() {
                    let cx = pad + slot * (k as f32 + 0.5);
                    let cy = 14.0 * d + r;
                    self.face(p, cx, cy, r, Some(city.offset_min), false, &mut hands);
                    let (_, _, day, diff) = widgets::city_time(utc, local, city.offset_min);
                    let when = match day {
                        0 => prefs::tr("Hari ini"),
                        1 => prefs::tr("Besok"),
                        _ => prefs::tr("Kemarin"),
                    };
                    self.text(p, city.name, 11.5 * d, 600, fg, cx, cy + r + 7.0 * d, 1, 1.0);
                    let rel = if diff == 0 { when.to_string() } else { format!("{when} {diff:+}{}", prefs::tr("JAM")) };
                    self.text(p, &rel, 9.5 * d, 500, fg, cx, cy + r + 23.0 * d, 1, 0.6);
                }
            }
            Kind::Calendar => {
                let wd = calendar::weekday(n.year, n.month, n.day);
                let hi = if pref.sched_accent > 0 { nacre_core::settings::ACCENTS.get((pref.sched_accent - 1) as usize).copied().unwrap_or(RED) } else { RED };
                self.text(p, &weekday_label(wd).to_uppercase(), 12.5 * d, 700, hi, 16.0 * d, 14.0 * d, 0, 1.0);
                self.text(p, &n.day.to_string(), 52.0 * d, 300, fg, 13.0 * d, 30.0 * d, 0, 1.0);
                self.text(p, &format!("{} {}", month_label(n.month), n.year), 12.5 * d, 500, fg, 16.0 * d, h - 32.0 * d, 0, 0.6);
            }
            Kind::Month => {
                let current_lang = lang();
                let monday_first = sched_monday_first();
                let g = calendar::grid(n.year, n.month, monday_first);
                let hi = if pref.sched_accent > 0 { nacre_core::settings::ACCENTS.get((pref.sched_accent - 1) as usize).copied().unwrap_or(RED) } else { RED };
                let title_m = if !pref.sched_title.is_empty() { pref.sched_title.as_str().to_uppercase() } else { month_label(n.month).to_uppercase() };
                self.text(p, &title_m, 11.0 * d, 700, hi, 14.0 * d, 11.0 * d, 0, 1.0);
                let labels = calendar::weekday_labels(current_lang, monday_first);
                let (gx, gy) = (10.0 * d, 30.0 * d);
                let cw = (w - 2.0 * gx) / 7.0;
                let rows = g.rows.max(5) as f32;
                let ch = (h - gy - 8.0 * d) / (rows + 1.0);
                for (k, l) in labels.iter().enumerate() {
                    let s: String = l.chars().take(1).collect();
                    self.text(p, &s, 9.0 * d, 600, fg, gx + cw * (k as f32 + 0.5), gy, 1, 0.5);
                }
                for day in 1..=g.days {
                    let idx = g.first_col + day - 1;
                    let (cx, cy) = (gx + cw * ((idx % 7) as f32 + 0.5), gy + ch * ((idx / 7) as f32 + 1.0));
                    let today = day == n.day;
                    if today {
                        let s = ch.min(cw) * 0.92;
                        let _ = self.rr(p, (cx - s / 2.0, cy - 1.5 * d, s, s), s / 2.0, col(hi, 255));
                    }
                    self.text(p, &day.to_string(), 9.5 * d, if today { 700 } else { 500 }, if today { [255, 255, 255] } else { fg }, cx, cy, 1, 1.0);
                }
            }
            Kind::Schedule | Kind::ScheduleLarge => {
                let today = (n.year, n.month, n.day);
                let (view, hover_hit) = match widget_idx.and_then(|idx| self.list.get(idx)) {
                    Some(wd) => (wd.sched.clone().unwrap_or_else(|| ScheduleView::with_defaults(today, pref.sched_default_mode, pref.sched_theme)), wd.hover_hit.clone()),
                    None => (ScheduleView::with_defaults(today, pref.sched_default_mode, pref.sched_theme), None),
                };
                let pal = SchedPalette::for_theme(view.theme, fg);
                self.draw_shin_decor(p, w, h, &pal);
                let (entries, dots) = if preview {
                    let mut darr = [schedule::DayDots::default(); 32];
                    let td = today.2.min(31) as usize;
                    darr[td] = schedule::DayDots { has_event: true, has_open_task: true, has_done_task: false };
                    if td + 1 <= 31 {
                        darr[td + 1].has_event = true;
                    }
                    if td + 3 <= 31 {
                        darr[td + 3].has_open_task = true;
                    }
                    (schedule::sample_entries(lang()), darr)
                } else {
                    let ent = self.entries_for_date(view.selected);
                    let mask = if pref.sched_show_events { self.month_event_mask(view.view_year, view.view_month) } else { 0 };
                    let dt = if pref.sched_show_tasks {
                        crate::tasks::with(|list| schedule::month_dots(view.view_year, view.view_month, today, mask, list))
                    } else {
                        let empty = nacre_core::todo::List::default();
                        schedule::month_dots(view.view_year, view.view_month, today, mask, &empty)
                    };
                    (ent, dt)
                };
                let visible_cap = visible_cap_for(kind, view.mode, view.adding.is_some());
                let scroll = view.scroll.min(entries.len().saturating_sub(visible_cap));
                if let Some(idx) = widget_idx {
                    if let Some(sv) = self.list.get_mut(idx).and_then(|wd| wd.sched.as_mut()) {
                        sv.scroll = scroll;
                    }
                }
                if kind == Kind::Schedule {
                    list_rect = self.draw_schedule_compact(p, w, h, &pal, &view, today, &entries, scroll, visible_cap, &dots, preview, hover_hit.as_ref(), &mut hits);
                } else {
                    list_rect = self.draw_schedule_large(p, w, h, &pal, &view, today, &entries, scroll, visible_cap, &dots, preview, hover_hit.as_ref(), &mut hits);
                }
            }
            Kind::Digital => {
                let wd = calendar::weekday(n.year, n.month, n.day);
                self.text(p, &hhmm(n.hour, n.minute), 46.0 * d, 600, fg, w / 2.0, h / 2.0 - 40.0 * d, 1, 1.0);
                self.text(p, &weekday_label(wd), 13.0 * d, 600, ORANGE, w / 2.0, h / 2.0 + 18.0 * d, 1, 1.0);
                self.text(p, &format!("{} {}", n.day, month_label(n.month)), 12.5 * d, 500, fg, w / 2.0, h / 2.0 + 36.0 * d, 1, 0.6);
            }
            Kind::Battery => match sys::battery() {
                Some((pct, charging)) => {
                    let n_ring = (58.0 * d).round() as u32;
                    let ring_c = if pct <= 20 && !charging { RED } else { GREEN };
                    let track = if fg[0] > 128 { [255, 255, 255, 46] } else { [0, 0, 0, 30] };
                    let data = widgets::ring(n_ring, 5.5 * d, pct as f32 / 100.0, ring_c, track);
                    if let Some(Ok(s)) = self.gfx.as_ref().map(|g| g.surface_from_bgra(n_ring, n_ring, &data)) {
                        self.put(p, &s, 16.0 * d, 16.0 * d, n_ring as f32, n_ring as f32, 1.0);
                    }
                    let c = 16.0 * d + n_ring as f32 / 2.0;
                    self.glyph(p, if charging { "\u{E83E}" } else { "\u{E7F8}" }, 17.0 * d, fg, c, c, 0.9);
                    self.text(p, &format!("{pct}%"), 34.0 * d, 600, fg, 16.0 * d, h - 52.0 * d, 0, 1.0);
                }
                None => {
                    self.glyph(p, "\u{E83F}", 26.0 * d, fg, w / 2.0, h / 2.0 - 14.0 * d, 0.8);
                    self.text(p, prefs::tr("Tidak ada baterai"), 12.5 * d, 500, fg, w / 2.0, h / 2.0 + 14.0 * d, 1, 0.65);
                }
            },
            Kind::System => {
                self.text(p, prefs::tr("Sistem"), 13.0 * d, 700, fg, 16.0 * d, 14.0 * d, 0, 1.0);
                let rows = [("CPU", self.cpu, BLUE), ("RAM", self.ram, GREEN)];
                for (k, (label, v, c)) in rows.iter().enumerate() {
                    let y = 46.0 * d + k as f32 * 52.0 * d;
                    self.text(p, label, 12.0 * d, 600, fg, 16.0 * d, y, 0, 0.7);
                    self.text(p, &format!("{v}%"), 15.0 * d, 700, fg, w - 16.0 * d, y - 2.0 * d, 2, 1.0);
                    let bar = (16.0 * d, y + 22.0 * d, w - 32.0 * d, 8.0 * d);
                    let track = if fg[0] > 128 { Color { A: 46, R: 255, G: 255, B: 255 } } else { Color { A: 26, R: 0, G: 0, B: 0 } };
                    let _ = self.rr(p, bar, 4.0 * d, track);
                    let fw = (bar.2 * *v as f32 / 100.0).max(8.0 * d);
                    let _ = self.rr(p, (bar.0, bar.1, fw, bar.3), 4.0 * d, col(*c, 255));
                }
            }
        }
        (hands, hits, list_rect)
    }

    fn draw_shin_decor(&mut self, p: &ContainerVisual, w: f32, h: f32, pal: &SchedPalette) {
        if !pal.shin {
            return;
        }
        let d = self.dpi;
        let op = if pal.crystal { 0.24 } else { 0.16 };
        // Delicate sakura blossoms tucked into non-intrusive corners
        self.sakura(p, w - 24.0 * d, h - 22.0 * d, 32.0 * d, pal.sakura_rgb, op);
        self.sakura(p, w - 50.0 * d, h - 14.0 * d, 16.0 * d, pal.sakura_rgb, op * 0.78);
        if h > 220.0 * d {
            self.sakura(p, 22.0 * d, h - 20.0 * d, 20.0 * d, pal.sakura_rgb, op * 0.7);
        }
    }

    fn dots_for_date(&self, date: schedule::Date, today: schedule::Date, preview: bool) -> schedule::DayDots {
        if preview {
            let diff = nacre_core::todo::days_from_civil(date.0, date.1, date.2)
                - nacre_core::todo::days_from_civil(today.0, today.1, today.2);
            return match diff {
                0 => schedule::DayDots { has_event: true, has_open_task: true, has_done_task: false },
                1 | -1 => schedule::DayDots { has_event: true, has_open_task: false, has_done_task: false },
                2 | 3 => schedule::DayDots { has_event: false, has_open_task: true, has_done_task: false },
                _ => schedule::DayDots::default(),
            };
        }
        let p = prefs::get();
        let mask = if p.sched_show_events { self.month_event_mask(date.0, date.1) } else { 0 };
        let (open_m, done_m) = if p.sched_show_tasks {
            crate::tasks::with(|list| list.month_day_flags(date.0, date.1, today))
        } else {
            (0, 0)
        };
        let bit = 1u32 << date.2.clamp(1, 31);
        schedule::DayDots {
            has_event: (mask & bit) != 0,
            has_open_task: (open_m & bit) != 0,
            has_done_task: (done_m & bit) != 0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_day_dots(&self, p: &ContainerVisual, cx: f32, cy: f32, dots: schedule::DayDots, on_solid: bool, pal: &SchedPalette) {
        if !dots.any() {
            return;
        }
        let d = self.dpi;
        let r = 2.6 * d;
        let ev_rgb = pal.event_colors[0];
        let tk_rgb = pal.event_colors[1];
        if dots.has_event && dots.has_open_task {
            let gap = 2.4 * d;
            let c1 = if on_solid { Color { A: 240, R: 255, G: 255, B: 255 } } else { col(ev_rgb, 245) };
            let c2 = if on_solid { Color { A: 190, R: 255, G: 255, B: 255 } } else { col(tk_rgb, 245) };
            let _ = self.rr(p, (cx - gap - r / 2.0, cy - r / 2.0, r, r), r / 2.0, c1);
            let _ = self.rr(p, (cx + gap - r / 2.0, cy - r / 2.0, r, r), r / 2.0, c2);
        } else {
            let c = if on_solid {
                Color { A: 235, R: 255, G: 255, B: 255 }
            } else if dots.has_event {
                col(ev_rgb, 245)
            } else if dots.has_open_task {
                col(tk_rgb, 245)
            } else {
                col(pal.fg, 95)
            };
            let _ = self.rr(p, (cx - r / 2.0, cy - r / 2.0, r, r), r / 2.0, c);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_mode_pills(
        &mut self,
        p: &ContainerVisual,
        rect: Rect,
        cur: ViewMode,
        compact: bool,
        pal: &SchedPalette,
        hover_hit: Option<&HitAction>,
        hits: &mut Vec<HitRegion>,
    ) {
        let d = self.dpi;
        let current_lang = lang();
        let _ = self.rr(p, rect, rect.3 / 2.0, pal.seg_track);
        let ins = 2.0 * d;
        let sw = (rect.2 - 2.0 * ins) / 4.0;
        let sh = rect.3 - 2.0 * ins;
        let font_px = if compact { 8.4 * d } else { 10.2 * d };
        for (idx, mode) in ViewMode::ALL.into_iter().enumerate() {
            let pr: Rect = (rect.0 + ins + idx as f32 * sw, rect.1 + ins, sw, sh);
            let act = HitAction::SetMode(mode);
            let active = mode == cur;
            let hov = !active && hover_hit == Some(&act);
            if active {
                let _ = self.rr(p, pr, sh / 2.0, pal.seg_active);
            } else if hov {
                let _ = self.rr(p, pr, sh / 2.0, pal.btn_hover);
            }
            let lbl = if compact { mode.short_label(current_lang) } else { mode.label(current_lang) };
            let txt_rgb = if active { [255, 255, 255] } else { pal.fg };
            let op = if active { 1.0 } else if hov { 0.92 } else { 0.68 };
            self.text_mid(p, lbl, font_px, if active { 700 } else { 600 }, txt_rgb, pr.0 + pr.2 / 2.0, pr.1 + pr.3 / 2.0, 1, op);
            hits.push(HitRegion { rect: pr, action: act });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_week_strip(
        &mut self,
        p: &ContainerVisual,
        area: Rect,
        view: &ScheduleView,
        today: schedule::Date,
        compact: bool,
        preview: bool,
        pal: &SchedPalette,
        hover_hit: Option<&HitAction>,
        hits: &mut Vec<HitRegion>,
    ) {
        let d = self.dpi;
        let current_lang = lang();
        let monday_first = sched_monday_first();
        let days = view.week_days(monday_first);
        let gap = if compact { 3.5 * d } else { 4.5 * d };
        let pw = (area.2 - 6.0 * gap) / 7.0;
        let ph = area.3;
        let rad = if compact { 10.0 * d } else { 13.0 * d };

        for (idx, date) in days.into_iter().enumerate() {
            let pr: Rect = (area.0 + idx as f32 * (pw + gap), area.1, pw, ph);
            let cx = pr.0 + pr.2 / 2.0;
            let is_today = date == today;
            let is_sel = date == view.selected;
            let act = HitAction::SelectDay(date.0, date.1, date.2);
            let is_hov = hover_hit == Some(&act);
            let dd = self.dots_for_date(date, today, preview);
            let wd = calendar::weekday(date.0, date.1, date.2);
            let wd_lbl = calendar::weekday_short(wd, current_lang);

            let (bg, wd_rgb, num_rgb, on_solid) = if is_sel && is_today {
                (col(pal.today_rgb, 255), [255, 255, 255], [255, 255, 255], true)
            } else if is_sel {
                (col(pal.accent, 255), [255, 255, 255], [255, 255, 255], true)
            } else if is_today {
                (pal.today_soft, pal.today_rgb, pal.today_rgb, false)
            } else if is_hov {
                (pal.row_hover, pal.fg, pal.fg, false)
            } else {
                (pal.row_bg, pal.fg, pal.fg, false)
            };
            let _ = self.rr(p, pr, rad, bg);

            if compact {
                self.text_mid(p, wd_lbl, 8.0 * d, 600, wd_rgb, cx, pr.1 + 10.5 * d, 1, if on_solid { 0.88 } else { 0.58 });
                self.text_mid(p, &date.2.to_string(), 12.0 * d, if is_sel || is_today { 700 } else { 600 }, num_rgb, cx, pr.1 + 24.5 * d, 1, 1.0);
                self.draw_day_dots(p, cx, pr.1 + ph - 5.5 * d, dd, on_solid, pal);
            } else {
                self.text_mid(p, wd_lbl, 8.8 * d, 700, wd_rgb, cx, pr.1 + 13.5 * d, 1, if on_solid { 0.9 } else { 0.56 });
                self.text_mid(p, &date.2.to_string(), 14.5 * d, if is_sel || is_today { 700 } else { 600 }, num_rgb, cx, pr.1 + 33.5 * d, 1, 1.0);
                self.draw_day_dots(p, cx, pr.1 + ph - 8.0 * d, dd, on_solid, pal);
            }
            hits.push(HitRegion { rect: pr, action: act });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_year_grid_large(
        &mut self,
        p: &ContainerVisual,
        area: Rect,
        view: &ScheduleView,
        today: schedule::Date,
        preview: bool,
        pal: &SchedPalette,
        hover_hit: Option<&HitAction>,
        hits: &mut Vec<HitRegion>,
    ) {
        let d = self.dpi;
        let current_lang = lang();
        let monday_first = sched_monday_first();
        let pref = prefs::get();
        let task_masks = if !pref.sched_show_tasks {
            [(0u32, 0u32); 13]
        } else if preview {
            let mut m = [(0u32, 0u32); 13];
            let tm = today.1.clamp(1, 12) as usize;
            m[tm].0 = (1u32 << today.2.clamp(1, 28)) | (1u32 << ((today.2 % 25) + 2));
            m[(tm % 12) + 1].0 = (1u32 << 5) | (1u32 << 14);
            m
        } else {
            crate::tasks::with(|list| schedule::year_month_masks(view.view_year, today, list))
        };

        let gap_x = 6.0 * d;
        let gap_y = 6.0 * d;
        let cw = (area.2 - 3.0 * gap_x) / 4.0;
        let ch = (area.3 - 2.0 * gap_y) / 3.0;

        for m in 1..=12u32 {
            let col_i = ((m - 1) % 4) as f32;
            let row_i = ((m - 1) / 4) as f32;
            let card: Rect = (area.0 + col_i * (cw + gap_x), area.1 + row_i * (ch + gap_y), cw, ch);
            let act = HitAction::OpenMonth(view.view_year, m);
            let is_hov = hover_hit == Some(&act);
            let is_this_month = view.view_year == today.0 && m == today.1;
            let is_sel_month = view.selected.0 == view.view_year && view.selected.1 == m;

            let bg = if is_hov {
                pal.row_hover
            } else if is_this_month {
                pal.today_soft
            } else if is_sel_month {
                pal.hero_bg
            } else {
                pal.row_bg
            };
            let _ = self.rr(p, card, 12.0 * d, bg);

            // Month title + subtle count badge
            let ev_mask = if preview || !pref.sched_show_events { 0 } else { self.month_event_mask(view.view_year, m) };
            let (open_m, done_m) = task_masks[m as usize];
            let active_mask = ev_mask | open_m;
            let busy_days = (active_mask | done_m).count_ones();

            let m_lbl = calendar::month_short(m, current_lang);
            let title_rgb = if is_this_month { pal.today_rgb } else if is_sel_month { pal.accent } else { pal.fg };
            self.text_mid(p, m_lbl, 9.8 * d, 700, title_rgb, card.0 + 7.5 * d, card.1 + 11.0 * d, 0, 0.96);

            if busy_days > 0 {
                let cnt = busy_days.to_string();
                let bw = (self.text_width(&cnt, 7.8 * d, 700) + 7.0 * d).max(13.0 * d);
                let br: Rect = (card.0 + card.2 - bw - 6.0 * d, card.1 + 5.0 * d, bw, 12.0 * d);
                let _ = self.rr(p, br, 6.0 * d, col(pal.accent, if pal.crystal { 145 } else { 52 }));
                self.text_mid(p, &cnt, 7.8 * d, 700, if pal.crystal { [255, 255, 255] } else { pal.accent }, br.0 + br.2 / 2.0, br.1 + br.3 / 2.0, 1, 1.0);
            }

            // Miniature 7x6 calendar dot matrix
            let g = calendar::grid(view.view_year, m, monday_first);
            let mx = card.0 + 7.0 * d;
            let my = card.1 + 22.0 * d;
            let mw = card.2 - 14.0 * d;
            let mh = card.3 - 27.0 * d;
            let step_x = mw / 7.0;
            let step_y = mh / 6.0;
            for day in 1..=g.days {
                let idx = g.first_col + day - 1;
                let dx = mx + ((idx % 7) as f32 + 0.5) * step_x;
                let dy = my + ((idx / 7) as f32 + 0.5) * step_y;
                let bit = 1u32 << day.min(31);
                let is_day_today = view.view_year == today.0 && m == today.1 && day == today.2;
                let has_item = (active_mask & bit) != 0;
                let has_done = (done_m & bit) != 0;
                let (dot_s, dot_c) = if is_day_today {
                    (5.0 * d, col(pal.today_rgb, 255))
                } else if has_item {
                    (4.0 * d, col(pal.accent, 235))
                } else if has_done {
                    (3.4 * d, col(PINK_MINT, 195))
                } else {
                    (2.8 * d, col(pal.fg, if pal.crystal { 115 } else { 64 }))
                };
                let _ = self.rr(p, (dx - dot_s / 2.0, dy - dot_s / 2.0, dot_s, dot_s), dot_s / 2.0, dot_c);
            }

            hits.push(HitRegion { rect: card, action: act });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_year_grid_compact(
        &mut self,
        p: &ContainerVisual,
        area: Rect,
        view: &ScheduleView,
        today: schedule::Date,
        preview: bool,
        pal: &SchedPalette,
        hover_hit: Option<&HitAction>,
        hits: &mut Vec<HitRegion>,
    ) {
        let d = self.dpi;
        let current_lang = lang();
        let pref = prefs::get();
        let task_masks = if !pref.sched_show_tasks {
            [(0u32, 0u32); 13]
        } else if preview {
            let mut m = [(0u32, 0u32); 13];
            let tm = today.1.clamp(1, 12) as usize;
            m[tm].0 = (1u32 << today.2.clamp(1, 28)) | (1u32 << ((today.2 % 25) + 2));
            m[(tm % 12) + 1].0 = 1u32 << 10;
            m
        } else {
            crate::tasks::with(|list| schedule::year_month_masks(view.view_year, today, list))
        };

        let gap_x = 5.0 * d;
        let gap_y = 6.0 * d;
        let cw = (area.2 - 5.0 * gap_x) / 6.0;
        let ch = (area.3 - gap_y) / 2.0;

        for m in 1..=12u32 {
            let col_i = ((m - 1) % 6) as f32;
            let row_i = ((m - 1) / 6) as f32;
            let card: Rect = (area.0 + col_i * (cw + gap_x), area.1 + row_i * (ch + gap_y), cw, ch);
            let act = HitAction::OpenMonth(view.view_year, m);
            let is_hov = hover_hit == Some(&act);
            let is_this_month = view.view_year == today.0 && m == today.1;
            let is_sel_month = view.selected.0 == view.view_year && view.selected.1 == m;

            let (bg, txt_rgb) = if is_this_month {
                (col(pal.today_rgb, if is_hov { 255 } else { 225 }), [255, 255, 255])
            } else if is_sel_month {
                (col(pal.accent, if is_hov { 245 } else { 195 }), [255, 255, 255])
            } else if is_hov {
                (pal.row_hover, pal.fg)
            } else {
                (pal.row_bg, pal.fg)
            };
            let _ = self.rr(p, card, 11.0 * d, bg);

            let cx = card.0 + card.2 / 2.0;
            let m_lbl = calendar::month_short(m, current_lang);
            self.text_mid(p, m_lbl, 11.0 * d, 700, txt_rgb, cx, card.1 + 19.0 * d, 1, 0.98);

            let ev_mask = if preview || !pref.sched_show_events { 0 } else { self.month_event_mask(view.view_year, m) };
            let (open_m, done_m) = task_masks[m as usize];
            let count = (ev_mask | open_m | done_m).count_ones();
            let days = calendar::days_in_month(view.view_year, m);

            if count > 0 {
                let dots_n = count.min(4);
                let dot_s = 3.5 * d;
                let step = 5.5 * d;
                let start_x = cx - ((dots_n - 1) as f32 * step) / 2.0;
                let dot_c = if is_this_month || is_sel_month {
                    Color { A: 235, R: 255, G: 255, B: 255 }
                } else {
                    col(pal.accent, 235)
                };
                for k in 0..dots_n {
                    let dx = start_x + k as f32 * step;
                    let _ = self.rr(p, (dx - dot_s / 2.0, card.1 + 36.0 * d, dot_s, dot_s), dot_s / 2.0, dot_c);
                }
            } else {
                self.text_mid(p, &format!("{days}"), 8.5 * d, 500, txt_rgb, cx, card.1 + 38.0 * d, 1, 0.45);
            }

            hits.push(HitRegion { rect: card, action: act });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_schedule_section_bar(
        &mut self,
        p: &ContainerVisual,
        x: f32,
        sec_cy: f32,
        rw: f32,
        heading: &str,
        total: usize,
        scroll: usize,
        visible_cap: usize,
        is_adding: bool,
        pal: &SchedPalette,
        hover_hit: Option<&HitAction>,
        hits: &mut Vec<HitRegion>,
    ) {
        let d = self.dpi;
        let add_act = if is_adding { HitAction::CancelAdd } else { HitAction::StartAdd };
        let add_hov = hover_hit == Some(&add_act);
        let add_r: Rect = if is_adding {
            (x + rw - 22.0 * d, sec_cy - 11.0 * d, 22.0 * d, 22.0 * d)
        } else {
            let lbl = prefs::tr("Tambah");
            let bw = self.text_width(lbl, 10.2 * d, 600) + 24.0 * d;
            (x + rw - bw, sec_cy - 10.0 * d, bw, 20.0 * d)
        };
        let add_fill = if is_adding {
            col(pal.today_rgb, if add_hov { 240 } else { 195 })
        } else if add_hov {
            col(pal.accent, 240)
        } else if pal.crystal {
            col(pal.accent, 130)
        } else {
            col(pal.accent, 36)
        };
        let add_fg = if is_adding || add_hov || pal.crystal { [255, 255, 255] } else { pal.accent };
        let _ = self.rr(p, add_r, add_r.3 / 2.0, add_fill);
        if is_adding {
            self.sym(p, Sym::Close, add_r.0 + add_r.2 / 2.0, add_r.1 + add_r.3 / 2.0, 9.2 * d, add_fg, 1.0);
        } else {
            self.sym(p, Sym::Plus, add_r.0 + 10.5 * d, add_r.1 + add_r.3 / 2.0, 8.5 * d, add_fg, 1.0);
            self.text_mid(p, prefs::tr("Tambah"), 10.2 * d, 600, add_fg, add_r.0 + 18.0 * d, add_r.1 + add_r.3 / 2.0, 0, 1.0);
        }
        hits.push(HitRegion { rect: add_r, action: add_act });

        let mut hdr_right = add_r.0 - 6.0 * d;
        if total > visible_cap && visible_cap > 0 {
            let dn_r: Rect = (hdr_right - 17.0 * d, sec_cy - 8.5 * d, 17.0 * d, 17.0 * d);
            let up_r: Rect = (dn_r.0 - 20.0 * d, sec_cy - 8.5 * d, 17.0 * d, 17.0 * d);
            let can_up = scroll > 0;
            let can_dn = scroll + visible_cap < total;
            let up_hov = can_up && hover_hit == Some(&HitAction::ScrollUp);
            let dn_hov = can_dn && hover_hit == Some(&HitAction::ScrollDown);
            let _ = self.rr(p, up_r, 8.5 * d, if up_hov { pal.btn_hover } else { pal.btn_bg });
            let _ = self.rr(p, dn_r, 8.5 * d, if dn_hov { pal.btn_hover } else { pal.btn_bg });
            self.sym(p, Sym::ChevronUp, up_r.0 + up_r.2 / 2.0, up_r.1 + up_r.3 / 2.0, 8.2 * d, pal.fg, if can_up { 0.88 } else { 0.25 });
            self.sym(p, Sym::ChevronDown, dn_r.0 + dn_r.2 / 2.0, dn_r.1 + dn_r.3 / 2.0, 8.2 * d, pal.fg, if can_dn { 0.88 } else { 0.25 });
            if can_up {
                hits.push(HitRegion { rect: up_r, action: HitAction::ScrollUp });
            }
            if can_dn {
                hits.push(HitRegion { rect: dn_r, action: HitAction::ScrollDown });
            }
            hdr_right = up_r.0 - 6.0 * d;
        }

        let badge_space = if total == 0 { 0.0 } else { 24.0 * d };
        let max_hw = (hdr_right - x - badge_space).max(50.0 * d);
        let fit_h = self.fit_text(heading, 11.6 * d, 700, max_hw);
        let hw = self.text_mid(p, &fit_h, 11.6 * d, 700, pal.fg, x, sec_cy, 0, 0.96);
        if total > 0 {
            let cnt = total.to_string();
            let bw = (self.text_width(&cnt, 9.2 * d, 700) + 10.0 * d).max(16.0 * d);
            let br: Rect = (x + hw + 6.0 * d, sec_cy - 7.5 * d, bw, 15.0 * d);
            let _ = self.rr(p, br, 7.5 * d, pal.btn_bg);
            self.text_mid(p, &cnt, 9.2 * d, 700, if pal.shin { pal.accent } else { pal.fg }, br.0 + br.2 / 2.0, sec_cy, 1, 0.9);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_schedule_compact(
        &mut self,
        p: &ContainerVisual,
        w: f32,
        h: f32,
        pal: &SchedPalette,
        view: &ScheduleView,
        today: schedule::Date,
        entries: &[Entry],
        scroll: usize,
        visible_cap: usize,
        dots: &[schedule::DayDots; 32],
        preview: bool,
        hover_hit: Option<&HitAction>,
        hits: &mut Vec<HitRegion>,
    ) -> Option<Rect> {
        let d = self.dpi;
        let current_lang = lang();
        let monday_first = sched_monday_first();
        let is_adding = view.adding.is_some();
        let mood = schedule::shin_mood(entries);

        // Unified compact top toolbar (y = 9 .. 29 dp)
        let hdr_cy = 19.0 * d;
        let mut title_x = 13.0 * d;
        if pal.shin {
            let mr: Rect = (11.0 * d, hdr_cy - 9.5 * d, 19.0 * d, 19.0 * d);
            self.shin(p, mr.0 + mr.2 / 2.0, mr.1 + mr.3 / 2.0, 19.0 * d, mood, 1.0);
            hits.push(HitRegion { rect: mr, action: HitAction::MascotClick });
            title_x = 33.5 * d;
        }

        let pref = prefs::get();
        let custom_title = pref.sched_title.as_str();
        let ctx_title = if !custom_title.is_empty() && view.mode != ViewMode::Year {
            custom_title.to_string()
        } else {
            match view.mode {
                ViewMode::Day => {
                    if view.is_today(today) {
                        format!("{} · {}", prefs::tr("Hari ini"), view.selected.2)
                    } else {
                        format!("{} {}", view.selected.2, calendar::month_short(view.selected.1, current_lang))
                    }
                }
                ViewMode::Week => format!("{}{}", prefs::tr("Pekan ke-"), schedule::iso_week_number(view.selected)),
                ViewMode::Month => {
                    if view.view_year == today.0 {
                        month_label(view.view_month).to_uppercase()
                    } else {
                        format!("{} {}", calendar::month_short(view.view_month, current_lang).to_uppercase(), view.view_year)
                    }
                }
                ViewMode::Year => view.view_year.to_string(),
            }
        };

        let nav_x = 114.0 * d;
        let title_w = (nav_x - title_x - 3.0 * d).max(40.0 * d);
        let title_r: Rect = (title_x - 2.0 * d, hdr_cy - 9.5 * d, title_w + 4.0 * d, 19.0 * d);
        if hover_hit == Some(&HitAction::JumpToday) && !view.is_today(today) {
            let _ = self.rr(p, title_r, 6.0 * d, pal.today_soft);
        }
        let fit_m = self.fit_text(&ctx_title, 10.2 * d, 700, title_w);
        self.text_mid(p, &fit_m, 10.2 * d, 700, pal.today_rgb, title_x, hdr_cy, 0, 1.0);
        hits.push(HitRegion { rect: title_r, action: HitAction::JumpToday });

        // Prev / Next step buttons
        for (idx, (sym, delta)) in [(Sym::ChevronLeft, -1), (Sym::ChevronRight, 1)].into_iter().enumerate() {
            let act = HitAction::StepNav(delta);
            let br: Rect = (nav_x + idx as f32 * 19.0 * d, hdr_cy - 8.5 * d, 17.0 * d, 17.0 * d);
            let hov = hover_hit == Some(&act);
            let _ = self.rr(p, br, 8.5 * d, if hov { pal.btn_hover } else { pal.btn_bg });
            self.sym(p, sym, br.0 + br.2 / 2.0, br.1 + br.3 / 2.0, 8.5 * d, pal.fg, if hov { 1.0 } else { 0.74 });
            hits.push(HitRegion { rect: br, action: act });
        }

        // Compact 4-mode segmented pill switcher
        let pill_r: Rect = (158.0 * d, hdr_cy - 9.0 * d, 114.0 * d, 18.0 * d);
        self.draw_mode_pills(p, pill_r, view.mode, true, pal, hover_hit, hits);

        // Right toolbar actions
        if view.mode == ViewMode::Year {
            if view.view_year != today.0 {
                let lbl = prefs::tr("Hari ini");
                let tw = (self.text_width(lbl, 9.0 * d, 700) + 12.0 * d).min(56.0 * d);
                let tr: Rect = (w - 12.0 * d - tw, hdr_cy - 8.5 * d, tw, 17.0 * d);
                let hov = hover_hit == Some(&HitAction::JumpToday);
                let _ = self.rr(p, tr, 8.5 * d, if hov { col(pal.today_rgb, 240) } else { pal.today_soft });
                let fit_t = self.fit_text(lbl, 9.0 * d, 700, tw - 6.0 * d);
                self.text_mid(p, &fit_t, 9.0 * d, 700, if hov { [255, 255, 255] } else { pal.today_rgb }, tr.0 + tr.2 / 2.0, hdr_cy, 1, 1.0);
                hits.push(HitRegion { rect: tr, action: HitAction::JumpToday });
            }
        } else {
            let add_r: Rect = (w - 31.0 * d, hdr_cy - 9.5 * d, 19.0 * d, 19.0 * d);
            let add_act = if is_adding { HitAction::CancelAdd } else { HitAction::StartAdd };
            let add_hov = hover_hit == Some(&add_act);
            let add_fill = if is_adding {
                col(pal.today_rgb, if add_hov { 240 } else { 195 })
            } else if add_hov {
                col(pal.accent, 240)
            } else if pal.crystal {
                col(pal.accent, 130)
            } else {
                col(pal.accent, 36)
            };
            let add_icon_rgb = if is_adding || add_hov || pal.crystal { [255, 255, 255] } else { pal.accent };
            let _ = self.rr(p, add_r, 9.5 * d, add_fill);
            self.sym(p, if is_adding { Sym::Close } else { Sym::Plus }, add_r.0 + add_r.2 / 2.0, add_r.1 + add_r.3 / 2.0, 9.0 * d, add_icon_rgb, 1.0);
            hits.push(HitRegion { rect: add_r, action: add_act });

            if entries.len() > visible_cap && visible_cap > 0 {
                let dn_r: Rect = (add_r.0 - 18.0 * d, hdr_cy - 7.5 * d, 15.0 * d, 15.0 * d);
                let up_r: Rect = (dn_r.0 - 16.5 * d, hdr_cy - 7.5 * d, 15.0 * d, 15.0 * d);
                let can_up = scroll > 0;
                let can_dn = scroll + visible_cap < entries.len();
                let up_hov = can_up && hover_hit == Some(&HitAction::ScrollUp);
                let dn_hov = can_dn && hover_hit == Some(&HitAction::ScrollDown);
                let _ = self.rr(p, up_r, 7.5 * d, if up_hov { pal.btn_hover } else { pal.btn_bg });
                let _ = self.rr(p, dn_r, 7.5 * d, if dn_hov { pal.btn_hover } else { pal.btn_bg });
                self.sym(p, Sym::ChevronUp, up_r.0 + up_r.2 / 2.0, up_r.1 + up_r.3 / 2.0, 7.5 * d, pal.fg, if can_up { 0.88 } else { 0.24 });
                self.sym(p, Sym::ChevronDown, dn_r.0 + dn_r.2 / 2.0, dn_r.1 + dn_r.3 / 2.0, 7.5 * d, pal.fg, if can_dn { 0.88 } else { 0.24 });
                if can_up {
                    hits.push(HitRegion { rect: up_r, action: HitAction::ScrollUp });
                }
                if can_dn {
                    hits.push(HitRegion { rect: dn_r, action: HitAction::ScrollDown });
                }
            }
        }

        // Body by ViewMode (y = 33 .. 154 dp)
        match view.mode {
            ViewMode::Day => {
                let hero_r: Rect = (12.0 * d, 34.0 * d, 142.0 * d, h - 46.0 * d);
                let _ = self.rr(p, hero_r, 16.0 * d, pal.hero_bg);
                let wd_full = weekday_label(calendar::weekday(view.selected.0, view.selected.1, view.selected.2));
                if pal.shin {
                    self.shin(p, hero_r.0 + 28.0 * d, hero_r.1 + 31.0 * d, 42.0 * d, mood, 1.0);
                    self.text_mid(p, &view.selected.2.to_string(), 27.0 * d, 700, if view.is_today(today) { pal.today_rgb } else { pal.accent }, hero_r.0 + 56.0 * d, hero_r.1 + 25.0 * d, 0, 1.0);
                    let fit_wd = self.fit_text(&wd_full, 10.2 * d, 700, 78.0 * d);
                    self.text_mid(p, &fit_wd, 10.2 * d, 700, pal.fg, hero_r.0 + 56.0 * d, hero_r.1 + 45.0 * d, 0, 0.88);
                    let sub_m = format!("{} {}", calendar::month_short(view.selected.1, current_lang), view.selected.0);
                    self.text_mid(p, &sub_m, 8.8 * d, 500, pal.fg, hero_r.0 + 56.0 * d, hero_r.1 + 58.0 * d, 0, 0.56);
                } else {
                    self.text_mid(p, &view.selected.2.to_string(), 34.0 * d, 700, if view.is_today(today) { pal.today_rgb } else { pal.accent }, hero_r.0 + 16.0 * d, hero_r.1 + 30.0 * d, 0, 1.0);
                    let fit_wd = self.fit_text(&wd_full, 11.0 * d, 700, hero_r.2 - 30.0 * d);
                    self.text_mid(p, &fit_wd, 11.0 * d, 700, pal.fg, hero_r.0 + 16.0 * d, hero_r.1 + 56.0 * d, 0, 0.9);
                }
                if pref.sched_quote {
                    let bub: Rect = (hero_r.0 + 8.0 * d, hero_r.1 + hero_r.3 - 40.0 * d, hero_r.2 - 16.0 * d, 32.0 * d);
                    let _ = self.rr(p, bub, 10.0 * d, pal.bubble_bg);
                    let q = schedule::shin_quote(entries, view.is_today(today), current_lang);
                    let fit_q = self.fit_text(q, 8.8 * d, 600, bub.2 - 12.0 * d);
                    self.text_mid(p, &fit_q, 8.8 * d, 600, if pal.shin && !pal.crystal { pal.accent } else { pal.fg }, bub.0 + bub.2 / 2.0, bub.1 + bub.3 / 2.0, 1, 0.92);
                }

                let list_area: Rect = (162.0 * d, 34.0 * d, w - 174.0 * d, h - 46.0 * d);
                let mut y = list_area.1;
                if let Some(draft) = view.adding.as_deref() {
                    let in_h = 27.0 * d;
                    self.draw_inline_input(p, (list_area.0, y, list_area.2, in_h), draft, view.caret, view.selected, pal, true, hits);
                    y += in_h + 6.0 * d;
                }
                let rem_h = (list_area.1 + list_area.3 - y).max(0.0);
                self.draw_schedule_rows(p, (list_area.0, y, list_area.2, rem_h), entries, scroll, visible_cap, is_adding, true, 34.0 * d, pal, hover_hit, hits);
                Some(list_area)
            }
            ViewMode::Week => {
                let strip_r: Rect = (12.0 * d, 34.0 * d, w - 24.0 * d, 43.0 * d);
                self.draw_week_strip(p, strip_r, view, today, true, preview, pal, hover_hit, hits);
                let list_area: Rect = (12.0 * d, 83.0 * d, w - 24.0 * d, h - 94.0 * d);
                let mut y = list_area.1;
                if let Some(draft) = view.adding.as_deref() {
                    let in_h = 28.0 * d;
                    self.draw_inline_input(p, (list_area.0, y, list_area.2, in_h), draft, view.caret, view.selected, pal, false, hits);
                    y += in_h + 5.0 * d;
                }
                let rem_h = (list_area.1 + list_area.3 - y).max(0.0);
                self.draw_schedule_rows(p, (list_area.0, y, list_area.2, rem_h), entries, scroll, visible_cap, is_adding, false, 31.0 * d, pal, hover_hit, hits);
                Some(list_area)
            }
            ViewMode::Month => {
                let g = calendar::grid(view.view_year, view.view_month, monday_first);
                let div_x = 171.0 * d;
                let labels = calendar::weekday_labels(current_lang, monday_first);
                let (gx, gy) = (12.0 * d, 32.0 * d);
                let cw = (154.0 * d) / 7.0;
                for (k, l) in labels.iter().enumerate() {
                    let s: String = if current_lang == nacre_core::i18n::Lang::Vi { l.to_string() } else { l.chars().take(1).collect() };
                    let weekend = if monday_first { k >= 5 } else { k == 0 || k == 6 };
                    self.text_mid(p, &s, 8.0 * d, 600, pal.fg, gx + cw * (k as f32 + 0.5), gy + 5.0 * d, 1, if weekend { 0.36 } else { 0.54 });
                }

                let grid_y = 43.0 * d;
                let rows = g.rows.max(5) as f32;
                let ch = (h - grid_y - 10.0 * d) / rows;
                let dia = (ch - 3.0 * d).min(cw - 2.6 * d).clamp(14.8 * d, 18.5 * d);
                for day in 1..=g.days {
                    let idx = g.first_col + day - 1;
                    let col_i = (idx % 7) as f32;
                    let row_i = (idx / 7) as f32;
                    let cell: Rect = (gx + col_i * cw, grid_y + row_i * ch, cw, ch);
                    let cx = cell.0 + cell.2 / 2.0;
                    let cy = cell.1 + dia / 2.0 + 0.5 * d;
                    let date = (view.view_year, view.view_month, day);
                    let is_today = date == today;
                    let is_sel = date == view.selected;
                    let act = HitAction::SelectDay(date.0, date.1, date.2);
                    let is_hov = hover_hit == Some(&act);
                    let dd = dots[day.min(31) as usize];

                    let (num_rgb, num_weight, on_solid) = if is_sel && is_today {
                        let _ = self.rr(p, (cx - dia / 2.0, cy - dia / 2.0, dia, dia), dia / 2.0, col(pal.today_rgb, 255));
                        ([255, 255, 255], 700, true)
                    } else if is_sel {
                        let _ = self.rr(p, (cx - dia / 2.0, cy - dia / 2.0, dia, dia), dia / 2.0, col(pal.accent, 255));
                        ([255, 255, 255], 700, true)
                    } else if is_today {
                        let _ = self.rr(p, (cx - dia / 2.0, cy - dia / 2.0, dia, dia), dia / 2.0, pal.today_soft);
                        (pal.today_rgb, 700, false)
                    } else if is_hov {
                        let _ = self.rr(p, (cx - dia / 2.0, cy - dia / 2.0, dia, dia), dia / 2.0, pal.btn_hover);
                        (pal.fg, 600, false)
                    } else {
                        (pal.fg, 500, false)
                    };

                    let num_cy = if dd.any() && ch < 20.0 * d { cy - 0.5 * d } else { cy };
                    self.text_mid(p, &day.to_string(), 9.0 * d, num_weight, num_rgb, cx, num_cy, 1, 1.0);
                    let dot_y = (cy + dia / 2.0 + 1.3 * d).min(cell.1 + cell.3 - 1.3 * d);
                    self.draw_day_dots(p, cx, dot_y, dd, on_solid && dot_y <= cy + dia / 2.0, pal);
                    hits.push(HitRegion { rect: cell, action: act });
                }

                let _ = self.rr(p, (div_x, 34.0 * d, 1.0, h - 46.0 * d), 0.0, pal.divider);
                let list_area: Rect = (div_x + 9.0 * d, 34.0 * d, w - div_x - 21.0 * d, h - 46.0 * d);
                let mut y = list_area.1;
                if let Some(draft) = view.adding.as_deref() {
                    let in_h = 27.0 * d;
                    self.draw_inline_input(p, (list_area.0, y, list_area.2, in_h), draft, view.caret, view.selected, pal, true, hits);
                    y += in_h + 6.0 * d;
                }
                let rem_h = (list_area.1 + list_area.3 - y).max(0.0);
                self.draw_schedule_rows(p, (list_area.0, y, list_area.2, rem_h), entries, scroll, visible_cap, is_adding, true, 34.0 * d, pal, hover_hit, hits);
                Some(list_area)
            }
            ViewMode::Year => {
                let grid_r: Rect = (12.0 * d, 35.0 * d, w - 24.0 * d, h - 47.0 * d);
                self.draw_year_grid_compact(p, grid_r, view, today, preview, pal, hover_hit, hits);
                None
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_schedule_large(
        &mut self,
        p: &ContainerVisual,
        w: f32,
        h: f32,
        pal: &SchedPalette,
        view: &ScheduleView,
        today: schedule::Date,
        entries: &[Entry],
        scroll: usize,
        visible_cap: usize,
        dots: &[schedule::DayDots; 32],
        preview: bool,
        hover_hit: Option<&HitAction>,
        hits: &mut Vec<HitRegion>,
    ) -> Option<Rect> {
        let d = self.dpi;
        let current_lang = lang();
        let monday_first = sched_monday_first();
        let is_adding = view.adding.is_some();
        let mood = schedule::shin_mood(entries);
        let pad = 16.0 * d;

        // Top header bar (y = 0 .. 42 dp)
        let hdr_cy = 22.0 * d;
        let mut title_x = pad;
        if pal.shin {
            let mr: Rect = (13.0 * d, hdr_cy - 12.0 * d, 24.0 * d, 24.0 * d);
            self.shin(p, mr.0 + mr.2 / 2.0, mr.1 + mr.3 / 2.0, 24.0 * d, mood, 1.0);
            hits.push(HitRegion { rect: mr, action: HitAction::MascotClick });
            title_x = 42.0 * d;
        }

        let next_r: Rect = (w - pad - 21.0 * d, hdr_cy - 10.5 * d, 21.0 * d, 21.0 * d);
        let prev_r: Rect = (next_r.0 - 26.0 * d, hdr_cy - 10.5 * d, 21.0 * d, 21.0 * d);
        for (br, sym, delta) in [(prev_r, Sym::ChevronLeft, -1), (next_r, Sym::ChevronRight, 1)] {
            let act = HitAction::StepNav(delta);
            let hov = hover_hit == Some(&act);
            let _ = self.rr(p, br, 10.5 * d, if hov { pal.btn_hover } else { pal.btn_bg });
            self.sym(p, sym, br.0 + br.2 / 2.0, br.1 + br.3 / 2.0, 9.5 * d, pal.fg, if hov { 1.0 } else { 0.78 });
            hits.push(HitRegion { rect: br, action: act });
        }

        let show_today_btn = match view.mode {
            ViewMode::Year => view.view_year != today.0,
            _ => !view.is_today(today),
        };
        let mut title_right = prev_r.0 - 8.0 * d;
        if show_today_btn {
            let t_lbl = prefs::tr("Hari ini");
            let tw = self.text_width(t_lbl, 9.8 * d, 700) + 14.0 * d;
            let tr: Rect = (prev_r.0 - tw - 7.0 * d, hdr_cy - 9.5 * d, tw, 19.0 * d);
            let hov = hover_hit == Some(&HitAction::JumpToday);
            let _ = self.rr(p, tr, 9.5 * d, if hov { col(pal.today_rgb, 240) } else { pal.today_soft });
            self.text_mid(p, t_lbl, 9.8 * d, 700, if hov { [255, 255, 255] } else { pal.today_rgb }, tr.0 + tr.2 / 2.0, hdr_cy, 1, 1.0);
            hits.push(HitRegion { rect: tr, action: HitAction::JumpToday });
            title_right = tr.0 - 8.0 * d;
        }

        let pref = prefs::get();
        let custom_title = pref.sched_title.as_str();
        let avail_tw = (title_right - title_x).max(60.0 * d);
        let (pri_txt, sec_txt) = if !custom_title.is_empty() && view.mode != ViewMode::Year {
            let sub = match view.mode {
                ViewMode::Day => format!("{} {}", view.selected.2, calendar::month_short(view.selected.1, current_lang)),
                ViewMode::Week => format!("{}{}", prefs::tr("Pekan ke-"), schedule::iso_week_number(view.selected)),
                ViewMode::Month => format!("{} {}", calendar::month_short(view.view_month, current_lang), view.view_year),
                ViewMode::Year => view.view_year.to_string(),
            };
            (custom_title.to_string(), sub)
        } else {
            match view.mode {
                ViewMode::Day => (
                    format!("{} {}", view.selected.2, calendar::month_short(view.selected.1, current_lang)).to_uppercase(),
                    view.selected.0.to_string(),
                ),
                ViewMode::Week => (
                    format!("{}{}", prefs::tr("Pekan ke-"), schedule::iso_week_number(view.selected)),
                    format!("{} {}", calendar::month_short(view.selected.1, current_lang), view.selected.0),
                ),
                ViewMode::Month => (month_label(view.view_month).to_uppercase(), view.view_year.to_string()),
                ViewMode::Year => (view.view_year.to_string(), String::new()),
            }
        };
        let sec_w = if sec_txt.is_empty() { 0.0 } else { self.text_width(&sec_txt, 12.5 * d, 500) + 6.0 * d };
        let fit_pri = self.fit_text(&pri_txt, 13.5 * d, 700, (avail_tw - sec_w).max(40.0 * d));
        let pw = self.text_mid(p, &fit_pri, 13.5 * d, 700, pal.today_rgb, title_x, hdr_cy, 0, 1.0);
        if !sec_txt.is_empty() && pw + sec_w <= avail_tw + 4.0 * d {
            self.text_mid(p, &sec_txt, 12.5 * d, 500, pal.fg, title_x + pw + 6.0 * d, hdr_cy, 0, 0.48);
        }
        hits.push(HitRegion { rect: (title_x, 10.0 * d, avail_tw, 24.0 * d), action: HitAction::JumpToday });

        // 4-Mode Segmented Control (y = 43 .. 66 dp)
        let seg_r: Rect = (pad, 43.0 * d, w - 2.0 * pad, 23.0 * d);
        self.draw_mode_pills(p, seg_r, view.mode, false, pal, hover_hit, hits);

        // Selected day full heading helper
        let wd_full = weekday_label(calendar::weekday(view.selected.0, view.selected.1, view.selected.2));
        let day_heading = if view.is_today(today) {
            format!("{} \u{00B7} {wd_full}, {} {}", prefs::tr("Hari ini"), view.selected.2, calendar::month_short(view.selected.1, current_lang))
        } else {
            format!("{wd_full}, {} {}", view.selected.2, month_label(view.selected.1))
        };

        // Main View Body (y = 73 .. 332 dp)
        match view.mode {
            ViewMode::Day => {
                // Hero card with big date + featured Shin chibi mascot + dynamic speech bubble
                let hero: Rect = (pad, 73.0 * d, w - 2.0 * pad, 72.0 * d);
                let _ = self.rr(p, hero, 16.0 * d, pal.hero_bg);
                let date_rgb = if view.is_today(today) { pal.today_rgb } else { pal.accent };
                let num_s = view.selected.2.to_string();
                let nw = self.text_mid(p, &num_s, 33.0 * d, 700, date_rgb, hero.0 + 15.0 * d, hero.1 + 24.0 * d, 0, 1.0);
                let info_x = hero.0 + 15.0 * d + nw + 10.0 * d;
                let mascot_space = if pal.shin { 66.0 * d } else { 14.0 * d };
                let info_w = (hero.0 + hero.2 - mascot_space - info_x).max(60.0 * d);
                let fit_wd = self.fit_text(&wd_full, 13.5 * d, 700, info_w);
                self.text_mid(p, &fit_wd, 13.5 * d, 700, pal.fg, info_x, hero.1 + 17.5 * d, 0, 0.96);
                let sub_date = format!("{} {}", month_label(view.selected.1), view.selected.0);
                let fit_sd = self.fit_text(&sub_date, 10.2 * d, 500, info_w);
                self.text_mid(p, &fit_sd, 10.2 * d, 500, pal.fg, info_x, hero.1 + 33.0 * d, 0, 0.6);

                // Speech bubble pill (optional)
                if pref.sched_quote {
                    let bub: Rect = (hero.0 + 12.0 * d, hero.1 + 45.0 * d, hero.2 - mascot_space - 14.0 * d, 21.0 * d);
                    let _ = self.rr(p, bub, 10.5 * d, pal.bubble_bg);
                    let quote = schedule::shin_quote(entries, view.is_today(today), current_lang);
                    let fit_q = self.fit_text(quote, 9.6 * d, 600, bub.2 - 16.0 * d);
                    self.text_mid(p, &fit_q, 9.6 * d, 600, if pal.shin && !pal.crystal { pal.accent } else { pal.fg }, bub.0 + 9.0 * d, bub.1 + bub.3 / 2.0, 0, 0.95);
                }

                if pal.shin {
                    self.shin(p, hero.0 + hero.2 - 34.0 * d, hero.1 + hero.3 / 2.0, 52.0 * d, mood, 1.0);
                }

                // Section bar + 4-row schedule list
                self.draw_schedule_section_bar(p, pad, 162.0 * d, w - 2.0 * pad, prefs::tr("Jadwal"), entries.len(), scroll, visible_cap, is_adding, pal, hover_hit, hits);
                let list_area: Rect = (pad, 178.0 * d, w - 2.0 * pad, h - 192.0 * d);
                let mut y = list_area.1;
                if let Some(draft) = view.adding.as_deref() {
                    let in_h = 30.0 * d;
                    self.draw_inline_input(p, (list_area.0, y, list_area.2, in_h), draft, view.caret, view.selected, pal, false, hits);
                    y += in_h + 7.0 * d;
                }
                let rem_h = (list_area.1 + list_area.3 - y).max(0.0);
                self.draw_schedule_rows(p, (list_area.0, y, list_area.2, rem_h), entries, scroll, visible_cap, is_adding, false, 32.0 * d, pal, hover_hit, hits);
                Some(list_area)
            }
            ViewMode::Week => {
                let strip_r: Rect = (14.0 * d, 73.0 * d, w - 28.0 * d, 62.0 * d);
                self.draw_week_strip(p, strip_r, view, today, false, preview, pal, hover_hit, hits);
                let _ = self.rr(p, (pad, 142.0 * d, w - 2.0 * pad, 1.0), 0.0, pal.divider);

                self.draw_schedule_section_bar(p, pad, 160.0 * d, w - 2.0 * pad, &day_heading, entries.len(), scroll, visible_cap, is_adding, pal, hover_hit, hits);
                let list_area: Rect = (pad, 176.0 * d, w - 2.0 * pad, h - 190.0 * d);
                let mut y = list_area.1;
                if let Some(draft) = view.adding.as_deref() {
                    let in_h = 30.0 * d;
                    self.draw_inline_input(p, (list_area.0, y, list_area.2, in_h), draft, view.caret, view.selected, pal, false, hits);
                    y += in_h + 7.0 * d;
                }
                let rem_h = (list_area.1 + list_area.3 - y).max(0.0);
                self.draw_schedule_rows(p, (list_area.0, y, list_area.2, rem_h), entries, scroll, visible_cap, is_adding, false, 32.0 * d, pal, hover_hit, hits);
                Some(list_area)
            }
            ViewMode::Month => {
                let g = calendar::grid(view.view_year, view.view_month, monday_first);
                let labels = calendar::weekday_labels(current_lang, monday_first);
                let gx = 14.0 * d;
                let cw = (w - 2.0 * gx) / 7.0;
                let wk_cy = 79.0 * d;
                for (k, l) in labels.iter().enumerate() {
                    let weekend = if monday_first { k >= 5 } else { k == 0 || k == 6 };
                    self.text_mid(p, l, 9.4 * d, 600, pal.fg, gx + cw * (k as f32 + 0.5), wk_cy, 1, if weekend { 0.38 } else { 0.55 });
                }

                let grid_y = 89.0 * d;
                let div_y = 204.0 * d;
                let rows = g.rows.max(5) as f32;
                let ch = (div_y - grid_y - 4.0 * d) / rows;
                let dia = (ch - 3.4 * d).min(20.0 * d).max(15.2 * d);
                for day in 1..=g.days {
                    let idx = g.first_col + day - 1;
                    let col_i = (idx % 7) as f32;
                    let row_i = (idx / 7) as f32;
                    let cell: Rect = (gx + col_i * cw, grid_y + row_i * ch, cw, ch);
                    let cx = cell.0 + cell.2 / 2.0;
                    let cy = cell.1 + dia / 2.0 + 0.4 * d;
                    let date = (view.view_year, view.view_month, day);
                    let is_today = date == today;
                    let is_sel = date == view.selected;
                    let act = HitAction::SelectDay(date.0, date.1, date.2);
                    let is_hov = hover_hit == Some(&act);
                    let dd = dots[day.min(31) as usize];

                    let (num_rgb, num_weight, on_solid) = if is_sel && is_today {
                        let _ = self.rr(p, (cx - dia / 2.0, cy - dia / 2.0, dia, dia), dia / 2.0, col(pal.today_rgb, 255));
                        ([255, 255, 255], 700, true)
                    } else if is_sel {
                        let _ = self.rr(p, (cx - dia / 2.0, cy - dia / 2.0, dia, dia), dia / 2.0, col(pal.accent, 255));
                        ([255, 255, 255], 700, true)
                    } else if is_today {
                        let _ = self.rr(p, (cx - dia / 2.0, cy - dia / 2.0, dia, dia), dia / 2.0, pal.today_soft);
                        (pal.today_rgb, 700, false)
                    } else if is_hov {
                        let _ = self.rr(p, (cx - dia / 2.0, cy - dia / 2.0, dia, dia), dia / 2.0, pal.btn_hover);
                        (pal.fg, 600, false)
                    } else {
                        (pal.fg, 500, false)
                    };

                    self.text_mid(p, &day.to_string(), 10.2 * d, num_weight, num_rgb, cx, cy, 1, 1.0);
                    let dot_y = (cy + dia / 2.0 + 1.5 * d).min(cell.1 + cell.3 - 1.3 * d);
                    self.draw_day_dots(p, cx, dot_y, dd, on_solid && dot_y <= cy + dia / 2.0, pal);
                    hits.push(HitRegion { rect: cell, action: act });
                }

                let _ = self.rr(p, (pad, div_y, w - 2.0 * pad, 1.0), 0.0, pal.divider);
                self.draw_schedule_section_bar(p, pad, div_y + 16.5 * d, w - 2.0 * pad, &day_heading, entries.len(), scroll, visible_cap, is_adding, pal, hover_hit, hits);
                let list_area: Rect = (pad, div_y + 32.0 * d, w - 2.0 * pad, h - (div_y + 32.0 * d) - 12.0 * d);
                let mut y = list_area.1;
                if let Some(draft) = view.adding.as_deref() {
                    let in_h = 28.0 * d;
                    self.draw_inline_input(p, (list_area.0, y, list_area.2, in_h), draft, view.caret, view.selected, pal, false, hits);
                    y += in_h + 5.0 * d;
                }
                let rem_h = (list_area.1 + list_area.3 - y).max(0.0);
                self.draw_schedule_rows(p, (list_area.0, y, list_area.2, rem_h), entries, scroll, visible_cap, is_adding, false, 29.0 * d, pal, hover_hit, hits);
                Some(list_area)
            }
            ViewMode::Year => {
                let grid_r: Rect = (14.0 * d, 73.0 * d, w - 28.0 * d, h - 87.0 * d);
                self.draw_year_grid_large(p, grid_r, view, today, preview, pal, hover_hit, hits);
                None
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_inline_input(
        &mut self,
        p: &ContainerVisual,
        r: Rect,
        draft: &str,
        caret: bool,
        selected: schedule::Date,
        pal: &SchedPalette,
        compact: bool,
        hits: &mut Vec<HitRegion>,
    ) {
        let d = self.dpi;
        let rad = if compact { 9.0 * d } else { 10.5 * d };
        let bdr = 1.5 * d;
        let _ = self.rr(p, r, rad, col(pal.accent, 220));
        let _ = self.rr(p, (r.0 + bdr, r.1 + bdr, r.2 - 2.0 * bdr, r.3 - 2.0 * bdr), (rad - bdr).max(2.0), pal.input_bg);

        let (_, due_opt, _) = nacre_core::todo::parse_on_date(draft, selected, crate::tasks::now());
        let chip = due_opt.map(|m| schedule::format_time(m.rem_euclid(1440) as u32, prefs::get().clock_24h, lang()));
        let font_px = if compact { 10.5 * d } else { 11.2 * d };
        let chip_w = chip.as_ref().map_or(0.0, |t| self.text_width(t, 9.2 * d, 700) + 15.0 * d);
        let tx = r.0 + 9.0 * d;
        let cy = r.1 + r.3 / 2.0;
        let avail = (r.2 - 18.0 * d - if chip_w > 0.0 { chip_w + 5.0 * d } else { 0.0 }).max(24.0 * d);
        let caret_h = r.3 - 11.0 * d;

        if draft.is_empty() {
            let ph = prefs::tr(if compact { "14:30 Rapat…" } else { "Ketik mis. 14:30 Rapat · Enter simpan" });
            let fit_ph = self.fit_text(ph, font_px, 400, avail);
            self.text_mid(p, &fit_ph, font_px, 400, pal.fg, tx, cy, 0, 0.46);
            if caret {
                let _ = self.rr(p, (tx, cy - caret_h / 2.0, 1.6 * d, caret_h), 0.8 * d, col(pal.accent, 255));
            }
        } else {
            let mut shown = draft.to_string();
            while self.text_width(&shown, font_px, 500) > avail - 4.0 * d && shown.chars().count() > 1 {
                shown = shown.chars().skip(1).collect();
            }
            let tw = self.text_mid(p, &shown, font_px, 500, pal.fg, tx, cy, 0, 0.98);
            if caret {
                let _ = self.rr(p, (tx + tw + 1.0 * d, cy - caret_h / 2.0, 1.6 * d, caret_h), 0.8 * d, col(pal.accent, 255));
            }
        }

        if let Some(t) = chip {
            let chh = r.3 - 8.0 * d;
            let cx = r.0 + r.2 - 4.5 * d - chip_w;
            let chip_rgb = pal.event_colors[1];
            let _ = self.rr(p, (cx, cy - chh / 2.0, chip_w, chh), chh / 2.0, col(chip_rgb, if pal.crystal { 115 } else { 44 }));
            self.text_mid(p, &t, 9.2 * d, 700, if pal.crystal { [255, 255, 255] } else { chip_rgb }, cx + chip_w / 2.0, cy, 1, 1.0);
        }

        hits.push(HitRegion { rect: r, action: HitAction::AddField });
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_schedule_rows(
        &mut self,
        p: &ContainerVisual,
        area: Rect,
        entries: &[Entry],
        scroll: usize,
        visible_cap: usize,
        is_adding: bool,
        compact: bool,
        row_h: f32,
        pal: &SchedPalette,
        hover_hit: Option<&HitAction>,
        hits: &mut Vec<HitRegion>,
    ) {
        let d = self.dpi;
        let current_lang = lang();
        let clock_24h = prefs::get().clock_24h;

        if entries.is_empty() {
            if !is_adding {
                let cx = area.0 + area.2 / 2.0;
                let cy = area.1 + area.3 / 2.0;
                if pal.shin && area.3 >= 76.0 * d {
                    self.shin(p, cx, cy - 22.0 * d, 26.0 * d, Mood::Chill, 0.96);
                } else {
                    self.sym(p, Sym::Calendar, cx, cy - 18.0 * d, 16.0 * d, pal.fg, 0.3);
                }
                self.text_mid(p, prefs::tr("Tidak ada acara"), 10.6 * d, 600, pal.fg, cx, cy + 2.0 * d, 1, 0.58);
                let cta_lbl = prefs::tr("Tambah jadwal");
                let bw = (self.text_width(cta_lbl, 9.8 * d, 600) + 22.0 * d).min(area.2 - 12.0 * d);
                let br: Rect = (cx - bw / 2.0, cy + 14.0 * d, bw, 21.0 * d);
                let hov = hover_hit == Some(&HitAction::StartAdd);
                let fill = if hov {
                    col(pal.accent, 240)
                } else if pal.crystal {
                    col(pal.accent, 110)
                } else {
                    col(pal.accent, 32)
                };
                let _ = self.rr(p, br, 10.5 * d, fill);
                let c_fg = if hov || pal.crystal { [255, 255, 255] } else { pal.accent };
                let fit_cta = self.fit_text(cta_lbl, 9.8 * d, 600, bw - 10.0 * d);
                self.text_mid(p, &fit_cta, 9.8 * d, 600, c_fg, cx, br.1 + br.3 / 2.0, 1, 1.0);
                hits.push(HitRegion { rect: br, action: HitAction::StartAdd });
            }
            return;
        }

        let gap = if compact { 4.8 * d } else { 4.5 * d };
        let done_rgb = if pal.shin { PINK_MINT } else { GREEN };
        let mut y = area.1;
        for entry in entries.iter().skip(scroll).take(visible_cap) {
            if y + row_h > area.1 + area.3 + 2.5 * d {
                break;
            }
            let rr: Rect = (area.0, y, area.2, row_h);
            match &entry.kind {
                EntryKind::Event { minutes, link, live, color_idx } => {
                    let is_now = *live == LiveStatus::Now;
                    let is_past = *live == LiveStatus::Past;
                    let bar_rgb = if is_now { pal.today_rgb } else { pal.event_colors[(*color_idx as usize) % pal.event_colors.len()] };
                    let join_act = link.as_ref().map(|u| HitAction::JoinLink(u.clone()));
                    let join_hov = join_act.as_ref().is_some_and(|a| hover_hit == Some(a));
                    let bg = if is_now { pal.row_live } else { pal.row_bg };
                    let _ = self.rr(p, rr, 10.0 * d, bg);

                    // Left color indicator pill
                    let _ = self.rr(p, (rr.0 + 6.0 * d, rr.1 + 5.5 * d, 3.0 * d, rr.3 - 11.0 * d), 1.5 * d, col(bar_rgb, if is_past { 125 } else { 255 }));

                    // Optional Join pill on right
                    let mut right_edge = rr.0 + rr.2 - 8.0 * d;
                    if let Some(act) = join_act {
                        let jl = prefs::tr("Gabung");
                        let jw = (self.text_width(jl, 9.0 * d, 700) + 14.0 * d).max(34.0 * d);
                        let jh = 17.5 * d;
                        let jr: Rect = (rr.0 + rr.2 - jw - 6.0 * d, rr.1 + (rr.3 - jh) / 2.0, jw, jh);
                        let j_rgb = if is_now { done_rgb } else { pal.accent };
                        let _ = self.rr(p, jr, jh / 2.0, col(j_rgb, if join_hov { 255 } else { 230 }));
                        self.text_mid(p, jl, 9.0 * d, 700, [255, 255, 255], jr.0 + jr.2 / 2.0, jr.1 + jr.3 / 2.0, 1, 1.0);
                        hits.push(HitRegion { rect: jr, action: act });
                        right_edge = jr.0 - 6.0 * d;
                    }

                    let tx = rr.0 + 14.0 * d;
                    let op = if is_past { 0.56 } else { 0.96 };
                    let sub_str = match entry.minute {
                        Some(m) if !compact && *minutes > 0 => schedule::format_range(m, *minutes, clock_24h, current_lang),
                        Some(m) => {
                            let t = schedule::format_time(m, clock_24h, current_lang);
                            if *live == LiveStatus::Now {
                                format!("{t} \u{00B7} {}", prefs::tr("Sedang berlangsung"))
                            } else if *minutes > 0 {
                                format!("{t} \u{00B7} {}", schedule::format_duration(*minutes, current_lang))
                            } else {
                                t
                            }
                        }
                        None => prefs::tr("Sepanjang hari").to_string(),
                    };
                    let sub_rgb = if is_now { pal.today_rgb } else if *live == LiveStatus::Soon { pal.event_colors[1] } else { pal.fg };
                    let sub_op = if is_now || *live == LiveStatus::Soon { 0.95 } else { 0.58 };

                    if compact {
                        let avail = (right_edge - tx).max(20.0 * d);
                        let fit_t = self.fit_text(&entry.title, 10.4 * d, 600, avail);
                        self.text_mid(p, &fit_t, 10.4 * d, 600, pal.fg, tx, rr.1 + 10.5 * d, 0, op);
                        let fit_s = self.fit_text(&sub_str, 8.8 * d, 500, avail);
                        self.text_mid(p, &fit_s, 8.8 * d, 500, sub_rgb, tx, rr.1 + 23.5 * d, 0, sub_op);
                    } else {
                        let sw = self.text_width(&sub_str, 10.0 * d, 600);
                        let time_x = right_edge;
                        let title_max = (time_x - sw - 10.0 * d - tx).max(40.0 * d);
                        let fit_t = self.fit_text(&entry.title, 11.2 * d, 600, title_max);
                        let cy = rr.1 + rr.3 / 2.0;
                        self.text_mid(p, &fit_t, 11.2 * d, 600, pal.fg, tx, cy, 0, op);
                        self.text_mid(p, &sub_str, 10.0 * d, 600, sub_rgb, time_x, cy, 2, sub_op);
                    }
                }
                EntryKind::Task { id, done, late } => {
                    let toggle_act = HitAction::ToggleTask(*id);
                    let del_act = HitAction::DeleteTask(*id);
                    let row_hov = hover_hit == Some(&toggle_act) || hover_hit == Some(&del_act);
                    let del_hov = hover_hit == Some(&del_act);
                    let bg = if *done {
                        col(done_rgb, if pal.crystal { 46 } else { 22 })
                    } else if row_hov {
                        pal.row_hover
                    } else {
                        pal.row_bg
                    };
                    let _ = self.rr(p, rr, 10.0 * d, bg);

                    // Interactive circular checkbox
                    let ck_d = 14.5 * d;
                    let ck_x = rr.0 + 7.5 * d;
                    let ck_y = rr.1 + (rr.3 - ck_d) / 2.0;
                    if *done {
                        let _ = self.rr(p, (ck_x, ck_y, ck_d, ck_d), ck_d / 2.0, col(done_rgb, 255));
                        self.sym(p, Sym::Check, ck_x + ck_d / 2.0, ck_y + ck_d / 2.0, 8.2 * d, [255, 255, 255], 1.0);
                    } else {
                        let _ = self.rr(p, (ck_x, ck_y, ck_d, ck_d), ck_d / 2.0, if row_hov { col(pal.accent, 235) } else { pal.ring_idle });
                        let ins = 1.8 * d;
                        let _ = self.rr(p, (ck_x + ins, ck_y + ins, ck_d - 2.0 * ins, ck_d - 2.0 * ins), (ck_d - 2.0 * ins) / 2.0, pal.input_bg);
                    }

                    // Hover delete button
                    let del_r: Rect = (rr.0 + rr.2 - 22.0 * d, rr.1 + (rr.3 - 17.5 * d) / 2.0, 17.5 * d, 17.5 * d);
                    let mut right_edge = rr.0 + rr.2 - 8.0 * d;
                    if row_hov {
                        let _ = self.rr(p, del_r, 8.75 * d, if del_hov { col(pal.today_rgb, 235) } else { pal.btn_hover });
                        self.sym(p, Sym::Close, del_r.0 + del_r.2 / 2.0, del_r.1 + del_r.3 / 2.0, 7.2 * d, if del_hov { [255, 255, 255] } else { pal.fg }, 0.92);
                        right_edge = del_r.0 - 4.0 * d;
                    }

                    let tx = ck_x + ck_d + 7.5 * d;
                    let sub_str = match entry.minute {
                        Some(m) => schedule::format_time(m, clock_24h, current_lang),
                        None if entry.all_day => prefs::tr("Sepanjang hari").to_string(),
                        None => String::new(),
                    };
                    let time_rgb = if *late && !*done { pal.event_colors[1] } else { pal.fg };
                    let time_op = if *done { 0.42 } else if *late { 0.95 } else { 0.58 };
                    let title_op = if *done { 0.48 } else { 0.96 };

                    if compact {
                        let avail = (right_edge - tx).max(18.0 * d);
                        if sub_str.is_empty() {
                            let cy = rr.1 + rr.3 / 2.0;
                            let fit_t = self.fit_text(&entry.title, 10.4 * d, 600, avail);
                            let tw = self.text_mid(p, &fit_t, 10.4 * d, 600, pal.fg, tx, cy, 0, title_op);
                            if *done && tw > 2.0 {
                                let _ = self.rr(p, (tx, cy, tw.min(avail), 1.1 * d), 0.5 * d, col(pal.fg, 120));
                            }
                        } else {
                            let fit_t = self.fit_text(&entry.title, 10.4 * d, 600, avail);
                            let tw = self.text_mid(p, &fit_t, 10.4 * d, 600, pal.fg, tx, rr.1 + 10.5 * d, 0, title_op);
                            if *done && tw > 2.0 {
                                let _ = self.rr(p, (tx, rr.1 + 10.5 * d, tw.min(avail), 1.1 * d), 0.5 * d, col(pal.fg, 120));
                            }
                            let fit_s = self.fit_text(&sub_str, 8.8 * d, 600, avail);
                            self.text_mid(p, &fit_s, 8.8 * d, 600, time_rgb, tx, rr.1 + 23.5 * d, 0, time_op);
                        }
                    } else {
                        let cy = rr.1 + rr.3 / 2.0;
                        let sw = if sub_str.is_empty() { 0.0 } else { self.text_width(&sub_str, 10.0 * d, 600) + 8.0 * d };
                        let avail = (right_edge - sw - tx).max(32.0 * d);
                        let fit_t = self.fit_text(&entry.title, 11.2 * d, 600, avail);
                        let tw = self.text_mid(p, &fit_t, 11.2 * d, 600, pal.fg, tx, cy, 0, title_op);
                        if *done && tw > 2.0 {
                            let _ = self.rr(p, (tx, cy, tw.min(avail), 1.2 * d), 0.6 * d, col(pal.fg, 120));
                        }
                        if !sub_str.is_empty() {
                            self.text_mid(p, &sub_str, 10.0 * d, 600, time_rgb, right_edge, cy, 2, time_op);
                        }
                    }

                    hits.push(HitRegion { rect: rr, action: toggle_act });
                    hits.push(HitRegion { rect: del_r, action: del_act });
                }
            }
            y += row_h + gap;
        }
    }

    fn hit_at(&self, i: usize, client_x: f32, client_y: f32) -> Option<HitAction> {
        let w = self.list.get(i)?;
        let m = MARGIN * self.dpi;
        let (lx, ly) = (client_x - m, client_y - m);
        w.hits.iter().rev().find(|h| hit(h.rect, lx, ly)).map(|h| h.action.clone())
    }

    fn begin_schedule_edit(&mut self, i: usize) {
        let Some(hwnd) = self.list.get(i).map(|w| w.popup.hwnd) else { return };
        let already = self.editing_widget == Some(hwnd);
        if !already {
            self.end_schedule_edit();
        }
        if let Some(sv) = self.list.get_mut(i).and_then(|w| w.sched.as_mut()) {
            if sv.adding.is_none() {
                sv.adding = Some(String::new());
            }
            sv.caret = true;
            sv.surrogate = None;
        }
        self.editing_widget = Some(hwnd);
        unsafe {
            if !already {
                let fg = GetForegroundWindow();
                self.edit_prev = if fg == hwnd { 0 } else { fg.0 as isize };
            }
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex & !(WS_EX_NOACTIVATE.0 as isize));
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
            SetTimer(Some(self.ctl), T_CARET, 530, None);
        }
        self.paint(i);
    }

    fn end_schedule_edit(&mut self) {
        let Some(hwnd) = self.editing_widget.take() else { return };
        unsafe {
            let _ = KillTimer(Some(self.ctl), T_CARET);
            if IsWindow(Some(hwnd)).as_bool() {
                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE.0 as isize);
            }
            let prev = std::mem::take(&mut self.edit_prev);
            if GetForegroundWindow() == hwnd && prev != 0 && IsWindow(Some(HWND(prev as *mut _))).as_bool() {
                let _ = SetForegroundWindow(HWND(prev as *mut _));
            }
        }
        if let Some(i) = self.index_of(hwnd) {
            if let Some(sv) = self.list[i].sched.as_mut() {
                sv.adding = None;
                sv.caret = false;
                sv.surrogate = None;
            }
            self.paint(i);
        }
    }

    fn toggle_caret(&mut self) {
        let Some(hwnd) = self.editing_widget else {
            unsafe {
                let _ = KillTimer(Some(self.ctl), T_CARET);
            }
            return;
        };
        if let Some(i) = self.index_of(hwnd) {
            if let Some(sv) = self.list[i].sched.as_mut() {
                sv.caret = !sv.caret;
            }
            self.paint(i);
        }
    }

    fn on_schedule_char(&mut self, hwnd: HWND, unit: u16) {
        if self.editing_widget != Some(hwnd) {
            return;
        }
        let Some(i) = self.index_of(hwnd) else { return };
        match unit {
            13 => {
                let (draft, sel) = match self.list[i].sched.as_mut() {
                    Some(sv) => (sv.adding.as_mut().map(std::mem::take).unwrap_or_default(), sv.selected),
                    None => (String::new(), today_date()),
                };
                if !draft.trim().is_empty() {
                    if let Some(id) = crate::tasks::with(|l| l.add_on_date(&draft, sel, crate::tasks::now())) {
                        log::line("widgets", &format!("jadwal #{id} ditambahkan dari widget"));
                        crate::tasks::changed();
                    }
                }
                self.end_schedule_edit();
            }
            27 => {
                self.end_schedule_edit();
            }
            _ => {
                let changed = self.list[i].sched.as_mut().is_some_and(|sv| {
                    let c = sv.push_utf16_unit(unit);
                    sv.caret = true;
                    c
                });
                if changed {
                    self.paint(i);
                }
            }
        }
    }

    fn on_schedule_click(&mut self, i: usize, client_x: f32, client_y: f32) {
        let Some(act) = self.hit_at(i, client_x, client_y) else { return };
        let today = today_date();
        let hwnd = self.list[i].popup.hwnd;
        match act {
            HitAction::StepNav(delta) => {
                let sv_clone = self.list[i].sched.as_mut().map(|sv| {
                    sv.step(delta, today);
                    sv.clone()
                });
                if let Some(sv) = sv_clone {
                    self.ensure_view_agenda(&sv, false);
                }
                self.paint(i);
            }
            HitAction::SetMode(mode) => {
                if mode == ViewMode::Year && self.editing_widget == Some(hwnd) {
                    self.end_schedule_edit();
                }
                let sv_clone = self.list[i].sched.as_mut().map(|sv| {
                    sv.set_mode(mode);
                    sv.clone()
                });
                if let Some(sv) = sv_clone {
                    self.ensure_view_agenda(&sv, false);
                }
                self.paint(i);
            }
            HitAction::OpenMonth(y, mo) => {
                let sv_clone = self.list[i].sched.as_mut().map(|sv| {
                    sv.open_month(y, mo, today);
                    sv.clone()
                });
                if let Some(sv) = sv_clone {
                    self.ensure_view_agenda(&sv, false);
                }
                self.paint(i);
            }
            HitAction::MascotClick => {
                let sv_clone = self.list[i].sched.as_mut().map(|sv| {
                    if sv.mode != ViewMode::Day {
                        sv.set_mode(ViewMode::Day);
                    } else if !sv.is_today(today) {
                        sv.jump_today(today);
                    } else {
                        sv.set_mode(ViewMode::Month);
                    }
                    sv.clone()
                });
                if let Some(sv) = sv_clone {
                    self.ensure_view_agenda(&sv, false);
                }
                self.paint(i);
            }
            HitAction::JumpToday => {
                let sv_clone = self.list[i].sched.as_mut().map(|sv| {
                    sv.jump_today(today);
                    sv.clone()
                });
                if let Some(sv) = sv_clone {
                    self.ensure_view_agenda(&sv, false);
                }
                self.paint(i);
            }
            HitAction::SelectDay(y, mo, day) => {
                let sv_clone = self.list[i].sched.as_mut().map(|sv| {
                    sv.select_day(y, mo, day);
                    sv.clone()
                });
                if let Some(sv) = sv_clone {
                    self.ensure_view_agenda(&sv, false);
                }
                self.paint(i);
            }
            HitAction::ToggleTask(id) => {
                if crate::tasks::with(|l| l.toggle(id)) {
                    crate::tasks::changed();
                }
            }
            HitAction::DeleteTask(id) => {
                if crate::tasks::with(|l| l.remove(id)) {
                    crate::tasks::changed();
                }
            }
            HitAction::JoinLink(url) => {
                launch::open(&url);
            }
            HitAction::StartAdd => {
                self.begin_schedule_edit(i);
            }
            HitAction::CancelAdd => {
                if self.editing_widget == Some(hwnd) {
                    self.end_schedule_edit();
                }
            }
            HitAction::AddField => {
                self.begin_schedule_edit(i);
            }
            HitAction::ScrollUp | HitAction::ScrollDown => {
                let delta = if act == HitAction::ScrollUp { -1 } else { 1 };
                self.scroll_schedule_list(i, delta);
            }
        }
    }

    fn scroll_schedule_list(&mut self, i: usize, delta: i32) {
        let Some((kind, sel, mode, adding)) = self.list.get(i).and_then(|w| {
            w.sched.as_ref().map(|s| (w.kind, s.selected, s.mode, s.adding.is_some()))
        }) else { return };
        let total = self.entries_for_date(sel).len();
        let visible = visible_cap_for(kind, mode, adding);
        let moved = self.list[i].sched.as_mut().is_some_and(|s| s.scroll_by(delta, total, visible));
        if moved {
            self.paint(i);
        }
    }

    fn on_schedule_wheel(&mut self, i: usize, client_x: f32, client_y: f32, wheel_delta: i16) {
        if i >= self.list.len() || !self.list[i].kind.interactive() || wheel_delta == 0 {
            return;
        }
        let step = if wheel_delta > 0 { -1 } else { 1 };
        let m = MARGIN * self.dpi;
        let (lx, ly) = (client_x - m, client_y - m);
        let in_list = self.list[i].list_rect.is_some_and(|r| hit(r, lx, ly));
        if in_list {
            self.scroll_schedule_list(i, step);
        } else {
            let today = today_date();
            let sv_clone = self.list[i].sched.as_mut().map(|sv| {
                sv.step(step, today);
                sv.clone()
            });
            if let Some(sv) = sv_clone {
                self.ensure_view_agenda(&sv, false);
            }
            self.paint(i);
        }
    }

    fn on_schedule_hover(&mut self, i: usize, client_x: f32, client_y: f32) {
        if i >= self.list.len() || !self.list[i].kind.interactive() || self.edit {
            return;
        }
        let next = self.hit_at(i, client_x, client_y);
        if self.list[i].hover_hit != next {
            self.list[i].hover_hit = next;
            self.paint(i);
        }
    }

    fn face(&mut self, p: &ContainerVisual, cx: f32, cy: f32, r: f32, offset: Option<i32>, numbers: bool, hands: &mut Vec<Hand>) {
        let ink = [24, 24, 26];
        let _ = self.rr(p, (cx - r, cy - r, 2.0 * r, 2.0 * r), r, Color { A: 255, R: 252, G: 252, B: 253 });
        if numbers {
            for i in 1..=12u32 {
                let a = (i as f32 * 30.0).to_radians();
                let rr = r * 0.78;
                let px = (r * 0.2).max(8.0);
                self.text(p, &i.to_string(), px, 500, ink, cx + a.sin() * rr, cy - a.cos() * rr - px * 0.62, 1, 1.0);
            }
        } else {
            for i in 0..12u32 {
                let a = (i as f32 * 30.0).to_radians();
                let (len, th) = if i % 3 == 0 { (r * 0.16, (r * 0.05).max(1.5)) } else { (r * 0.09, (r * 0.03).max(1.0)) };
                if let Some(t) = self.rr(p, (cx - th / 2.0, cy - r + r * 0.08, th, len), th / 2.0, col(ink, 200)) {
                    let _ = t.SetCenterPoint(Vector3 { X: th / 2.0, Y: r - r * 0.08, Z: 0.0 });
                    let _ = t.SetRotationAngleInDegrees(a.to_degrees());
                }
            }
        }
        let specs: [(u8, f32, f32, f32, [u8; 3]); 3] = [(0, r * 0.07, r * 0.5, 0.0, ink), (1, r * 0.05, r * 0.78, 0.0, ink), (2, r * 0.022, r * 0.86, r * 0.18, ORANGE)];
        for (which, th, len, tail, c) in specs {
            let th = th.max(1.2);
            if let Some(v) = self.rr(p, (cx - th / 2.0, cy - len, th, len + tail), th / 2.0, col(c, 255)) {
                let _ = v.SetCenterPoint(Vector3 { X: th / 2.0, Y: len, Z: 0.0 });
                hands.push(Hand { v, which, offset });
            }
        }
        let dot = (r * 0.12).max(4.0);
        let _ = self.rr(p, (cx - dot / 2.0, cy - dot / 2.0, dot, dot), dot / 2.0, col(ORANGE, 255));
    }

    fn turn_hands(&mut self, i: usize, animate: bool) {
        let n = time::local_now();
        let utc = utc_minutes();
        let local = sys::utc_offset_min();
        let comp = self.comp.clone();
        let Some(wd) = self.list.get(i) else { return };
        for h in &wd.hands {
            let (hh, mm) = match h.offset {
                None => (n.hour, n.minute),
                Some(o) => {
                    let (a, b, _, _) = widgets::city_time(utc, local, o);
                    (a, b)
                }
            };
            let (ha, ma, sa) = widgets::hands(hh, mm, n.second);
            let to = match h.which {
                0 => ha,
                1 => ma,
                _ => sa,
            };
            if h.which == 2 && animate {
                let _ = sweep(&comp, &h.v, to, to + 6.0);
            } else {
                let _ = h.v.SetRotationAngleInDegrees(to);
            }
        }
    }

    fn tick(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks % 2 == 0 && self.list.iter().any(|w| w.kind == Kind::System) {
            if let (Some(prev), Some(now)) = (self.cpu_prev, sys::cpu_times()) {
                self.cpu = widgets::cpu_percent(prev, now);
                self.cpu_prev = Some(now);
            }
            self.ram = sys::memory_load().unwrap_or(self.ram);
        }
        let today = today_date();
        let refresh_cal = self.ticks % 300 == 0;
        for i in 0..self.list.len() {
            let need_agenda = self.list[i].sched.as_mut().and_then(|sv| {
                if sv.sync_rollover(today) || refresh_cal {
                    Some(sv.clone())
                } else {
                    None
                }
            });
            if let Some(sv) = need_agenda {
                self.ensure_view_agenda(&sv, refresh_cal);
            }
            if self.sig_for(i) != self.list[i].sig && self.drag.as_ref().map(|d| d.idx) != Some(i) {
                self.paint(i);
            }
            self.turn_hands(i, true);
        }
    }

    fn set_hover(&mut self, i: usize, on: bool) {
        if i >= self.list.len() || self.list[i].hover == on {
            return;
        }
        self.list[i].hover = on;
        if self.list[i].kind.interactive() {
            if !on && self.list[i].hover_hit.take().is_some() {
                self.paint(i);
            }
            return;
        }
        let c = self.center(i);
        let _ = motion::hover_pop(&self.comp, self.list[i].popup.root(), c, if on { 1.03 } else { 1.0 });
    }

    fn move_to(&self, i: usize, pos: (i32, i32), topmost: bool) {
        let m = (MARGIN * self.dpi) as i32;
        let w = &self.list[i];
        unsafe {
            let after = if topmost { HWND_TOPMOST } else { HWND_BOTTOM };
            let _ = SetWindowPos(w.popup.hwnd, Some(after), pos.0 - m, pos.1 - m, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    fn lift(&mut self, i: usize) {
        if self.editing_widget == self.list.get(i).map(|w| w.popup.hwnd) {
            self.end_schedule_edit();
        }
        FLOAT.store(true, Ordering::Relaxed);
        let c = self.center(i);
        let _ = motion::hover_pop(&self.comp, self.list[i].popup.root(), c, 1.06);
        let pos = self.list[i].pos;
        self.move_to(i, pos, true);
    }

    fn drag_to(&mut self, i: usize, pos: (i32, i32)) {
        if i >= self.list.len() {
            return;
        }
        self.list[i].pos = pos;
        self.move_to(i, pos, true);
        let size = (self.list[i].size.0 as i32, self.list[i].size.1 as i32);
        let spot = self.slot_for(Some(i), size, pos);
        self.show_slot((spot.0, spot.1, size.0, size.1));
        unsafe {
            let _ = SetWindowPos(self.list[i].popup.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    fn show_slot(&mut self, r: (i32, i32, i32, i32)) {
        if self.slot_at == Some(r) {
            return;
        }
        let d = self.dpi;
        let m = (MARGIN * d) as i32;
        if self.slot.is_none() {
            let base = GlassParams::dark((10.0, 10.0), 0.0);
            self.slot = Popup::new(&self.comp, w!("AbraWidgetSlot"), Some(slot_proc), WS_EX_TRANSPARENT, base).ok();
        }
        let resized = self.slot_at.map(|s| (s.2, s.3)) != Some((r.2, r.3));
        let comp = self.comp.clone();
        let Some(slot) = self.slot.as_mut() else { return };
        let _ = slot.set_rect(r.0 - m, r.1 - m, r.2 + 2 * m, r.3 + 2 * m);
        let _ = slot.panel.set_rect(0.0, 0.0, 0.0, 0.0);
        let _ = slot.content.SetOffset(Vector3 { X: m as f32, Y: m as f32, Z: 0.0 });
        let content = slot.content.clone();
        let root = slot.root().clone();
        let hwnd = slot.hwnd;
        if resized {
            if let Ok(k) = content.Children() {
                let _ = k.RemoveAll();
            }
            let (w, h) = (r.2 as f32, r.3 as f32);
            let rad = self.drag.as_ref().and_then(|dg| self.list.get(dg.idx)).map(|w| card_radius_dp(w.kind)).unwrap_or(RADIUS) * d;
            let _ = self.rr(&content, (0.0, 0.0, w, h), rad, Color { A: 70, R: 255, G: 255, B: 255 });
            let t = 2.0 * d;
            let _ = self.rr(&content, (t, t, w - 2.0 * t, h - 2.0 * t), (rad - t).max(0.0), Color { A: 40, R: 120, G: 120, B: 128 });
        }
        let center = Vector3 { X: m as f32 + r.2 as f32 / 2.0, Y: m as f32 + r.3 as f32 / 2.0, Z: 0.0 };
        if self.slot_at.is_none() {
            let _ = motion::pop_in(&comp, &root, center, 0.85, 1.03, 0, 260);
        } else {
            let _ = root.SetCenterPoint(center);
            let _ = root.SetScale(Vector3 { X: 0.94, Y: 0.94, Z: 1.0 });
            let _ = motion::hover_pop(&comp, &root, center, 1.0);
        }
        unsafe {
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        self.slot_at = Some(r);
    }

    fn hide_slot(&mut self) {
        self.slot_at = None;
        if let Some(s) = self.slot.take() {
            unsafe {
                let _ = DestroyWindow(s.hwnd);
            }
        }
    }

    fn drop_at(&mut self, i: usize) {
        let w = &self.list[i];
        let size = (w.size.0 as i32, w.size.1 as i32);
        let from = w.pos;
        let spot = self.slot_for(Some(i), size, from);
        self.hide_slot();
        self.list[i].pos = spot;
        FLOAT.store(false, Ordering::Relaxed);
        unsafe {
            let _ = SetWindowPos(self.list[i].popup.hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        let c = self.center(i);
        let root = self.list[i].popup.root().clone();
        let _ = motion::hover_pop(&self.comp, &root, c, 1.0);
        self.finish_snap();
        self.snap = Some((self.list[i].popup.hwnd, from, spot, std::time::Instant::now()));
        unsafe {
            SetTimer(Some(self.ctl), T_SNAP, 15, None);
        }
        self.save();
    }

    fn step_snap(&mut self) {
        let Some((h, from, to, t0)) = self.snap else {
            unsafe {
                let _ = KillTimer(Some(self.ctl), T_SNAP);
            }
            return;
        };
        let t = (t0.elapsed().as_secs_f32() * 1000.0 / SNAP_MS).min(1.0);
        let (c1, c3) = (1.1f32, 2.1f32);
        let e = 1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2);
        let m = (MARGIN * self.dpi) as i32;
        let x = from.0 as f32 + (to.0 - from.0) as f32 * e;
        let y = from.1 as f32 + (to.1 - from.1) as f32 * e;
        unsafe {
            let _ = SetWindowPos(h, None, x.round() as i32 - m, y.round() as i32 - m, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        if t >= 1.0 {
            self.finish_snap();
        }
    }

    fn finish_snap(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.ctl), T_SNAP);
        }
        if let Some((h, _, to, _)) = self.snap.take() {
            let m = (MARGIN * self.dpi) as i32;
            unsafe {
                let _ = SetWindowPos(h, Some(HWND_BOTTOM), to.0 - m, to.1 - m, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    fn add(&mut self, kind: Kind, at: Option<(i32, i32)>) -> Option<usize> {
        let d = self.dpi;
        let (w, h) = widgets::size_of(kind, d);
        let _ = (w, h, d);
        let pos = match at {
            Some(p) => p,
            None => {
                let (_, _, grid) = self.grid();
                let (cw, ch) = kind.cells();
                let cell = widgets::first_cell(&self.cells_taken(None), (cw as i32, ch as i32), grid).unwrap_or((0, 0));
                self.cell_px(cell)
            }
        };
        let i = self.spawn(kind, pos, at.is_none())?;
        if at.is_none() {
            self.save();
        }
        Some(i)
    }

    fn remove(&mut self, i: usize) {
        if i >= self.list.len() {
            return;
        }
        if self.editing_widget == Some(self.list[i].popup.hwnd) {
            self.end_schedule_edit();
        }
        if self.pending_remove.is_some() {
            self.finish_remove();
        }
        let c = self.center(i);
        let _ = motion::pop_out(&self.comp, self.list[i].popup.root(), c, 0.4, 180);
        self.pending_remove = Some(self.list[i].popup.hwnd);
        unsafe {
            SetTimer(Some(self.ctl), T_REMOVE, 190, None);
        }
    }

    fn finish_remove(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.ctl), T_REMOVE);
        }
        let Some(h) = self.pending_remove.take() else { return };
        if let Some(i) = self.list.iter().position(|w| w.popup.hwnd == h) {
            let w = self.list.remove(i);
            unsafe {
                let _ = DestroyWindow(w.popup.hwnd);
            }
            self.save();
            self.cache.clear();
            self.cache.shrink_to_fit();
            Gfx::trim_shared();
            nacre_platform::sys::trim_later(2000);
        }
    }

    fn index_of(&self, h: HWND) -> Option<usize> {
        self.list.iter().position(|w| w.popup.hwnd == h)
    }

    fn open_app(kind: Kind) {
        match kind {
            Kind::Clock | Kind::WorldClock | Kind::Digital => launch::open("ms-clock:"),
            Kind::Calendar | Kind::Month => launch::open("ms-actioncenter:"),
            Kind::Schedule | Kind::ScheduleLarge => launch::open("outlookcal:"),
            Kind::Battery => launch::open("ms-settings:batterysaver"),
            Kind::System => launch::show("taskmgr.exe", ""),
        }
    }

    fn show_menu(&mut self, i: usize) {
        let (x, y) = cursor();
        let d = self.dpi;
        if self.menu.is_none() {
            self.menu = Menu::new(&self.comp, self.ctl, d, Tier::Full).ok();
        }
        let mut items = Vec::new();
        if let Some(w) = self.list.get(i) {
            if w.kind.interactive() {
                items.push(MItem::action(CMD_THEME, prefs::tr("Ganti tema jadwal"), true));
                items.push(MItem::action(CMD_MASCOT, prefs::tr("Tampilkan/Sembunyikan Shin"), true));
                items.push(MItem::action(CMD_CUSTOMIZE, prefs::tr("Kustomisasi jadwal\u{2026}"), true));
                let not_today = w.sched.as_ref().is_some_and(|s| !s.is_today(today_date()));
                if not_today {
                    items.push(MItem::action(CMD_TODAY, prefs::tr("Kembali ke hari ini"), true));
                }
                items.push(MItem::action(CMD_OPEN_CAL, prefs::tr("Buka Kalender"), true));
            } else if matches!(w.kind, Kind::Calendar | Kind::Month) {
                items.push(MItem::action(CMD_CUSTOMIZE, prefs::tr("Kustomisasi jadwal\u{2026}"), true));
            }
        }
        items.push(MItem::action(CMD_EDIT, prefs::tr("Edit Widget\u{2026}"), true));
        items.push(MItem::action(CMD_REMOVE, prefs::tr("Hapus Widget"), true));
        self.menu_for = Some(i);
        let comp = self.comp.clone();
        if let (Some(m), Some(g)) = (self.menu.as_mut(), self.gfx.as_ref()) {
            let _ = m.show(&comp, g, items, x, y);
        }
    }

    fn set_edit(&mut self, on: bool) {
        if self.edit == on {
            return;
        }
        if on {
            self.end_schedule_edit();
        }
        self.edit = on;
        for i in 0..self.list.len() {
            self.list[i].hover_hit = None;
            self.paint(i);
            let c = self.center(i);
            let _ = motion::pop_in(&self.comp, self.list[i].popup.root(), c, 0.9, 1.04, i as u32 * 18, 320);
        }
    }

    fn open_gallery(&mut self) {
        if self.gallery.is_some() {
            return;
        }
        let d = self.dpi;
        let (gw, gh) = (760.0 * d, 500.0 * d);
        let mut glass = prefs::glass((gw, gh), 26.0 * d, prefs::Role::Themed);
        glass.blur_sigma = glass.blur_sigma.max(22.0);
        let Ok(mut popup) = Popup::new_with(&self.comp, w!("AbraWidgetGallery"), Some(gallery_proc), WINDOW_EX_STYLE(0), glass, true) else { return };
        let mon = self.mon;
        let _ = popup.set_rect(mon.x + ((mon.w as f32 - gw) / 2.0) as i32, mon.y + (mon.h as f32 - gh - 110.0 * d).max(40.0 * d) as i32, gw as i32, gh as i32);
        let _ = popup.panel.set_radius(26.0 * d);
        self.gallery = Some(Gallery {
            popup,
            cat: None,
            query: String::new(),
            cards: vec![],
            cats: vec![],
            done: (0.0, 0.0, 0.0, 0.0),
            conts: vec![],
            hover: None,
            tracking: false,
            press: None,
            closing: false,
            scroll: 0.0,
            max_scroll: 0.0,
            viewport: (0.0, 0.0, 0.0, 0.0),
        });
        self.refresh_gallery();
        self.set_edit(true);
        if let Some(g) = &self.gallery {
            g.popup.show_active();
            let _ = motion::pop_in(&self.comp, g.popup.root(), Vector3 { X: gw / 2.0, Y: gh, Z: 0.0 }, 0.82, 1.02, 0, 340);
        }
    }

    fn close_gallery(&mut self) {
        let Some(g) = self.gallery.as_mut() else { return };
        if g.closing {
            return;
        }
        g.closing = true;
        let (gw, gh) = (g.popup.rect.2 as f32, g.popup.rect.3 as f32);
        let _ = motion::pop_out(&self.comp, g.popup.root(), Vector3 { X: gw / 2.0, Y: gh, Z: 0.0 }, 0.86, 180);
        unsafe {
            SetTimer(Some(self.ctl), T_GCLOSE, 190, None);
        }
        self.set_edit(false);
    }

    fn finish_close_gallery(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.ctl), T_GCLOSE);
        }
        if let Some(g) = self.gallery.take() {
            unsafe {
                let _ = DestroyWindow(g.popup.hwnd);
            }
            self.cache.clear();
            self.cache.shrink_to_fit();
            Gfx::trim_shared();
            nacre_platform::sys::trim_later(3000);
        }
    }

    fn refresh_gallery(&mut self) {
        let Some(g) = self.gallery.as_ref() else { return };
        let d = self.dpi;
        let (cat, raw_query, prev_scroll) = (g.cat, g.query.clone(), g.scroll);
        let query = raw_query.to_lowercase();
        let content = g.popup.content.clone();
        let (gw, gh) = (g.popup.rect.2 as f32, g.popup.rect.3 as f32);
        if let Ok(k) = content.Children() {
            let _ = k.RemoveAll();
        }
        let look = prefs::look(prefs::Role::Themed);
        let fg = look.fg;
        let side = 200.0 * d;
        let mut conts: Vec<(Rect, ContainerVisual, f32)> = Vec::new();
        let _ = self.rr(&content, (side, 0.0, 1.0, gh), 0.0, col(fg, 26));
        let sb: Rect = (14.0 * d, 16.0 * d, side - 28.0 * d, 30.0 * d);
        let _ = self.rr(&content, sb, 9.0 * d, col(fg, 22));
        self.glyph(&content, "\u{E721}", 11.0 * d, fg, sb.0 + 14.0 * d, sb.1 + sb.3 / 2.0, 0.6);
        let q = if query.is_empty() { prefs::tr("Cari Widget").to_string() } else { format!("{raw_query}|") };
        self.text(&content, &q, 13.0 * d, 400, fg, sb.0 + 28.0 * d, sb.1 + 7.0 * d, 0, if query.is_empty() { 0.5 } else { 1.0 });
        let mut cats = Vec::new();
        let mut y = 60.0 * d;
        let mut entries: Vec<(Option<Category>, &'static str, &'static str, [u8; 3])> = vec![(None, "Semua Widget", "\u{E71D}", [99, 99, 108])];
        for c in Category::ALL {
            let (gl, cc) = match c {
                Category::Clock => ("\u{E121}", ORANGE),
                Category::Calendar => ("\u{E787}", RED),
                Category::Battery => ("\u{E83F}", GREEN),
                Category::System => ("\u{E950}", BLUE),
            };
            entries.push((Some(c), c.title(), gl, cc));
        }
        for (c, title, gl, cc) in entries {
            let r: Rect = (10.0 * d, y, side - 20.0 * d, 34.0 * d);
            let Ok(row) = self.comp.CreateContainerVisual() else { continue };
            let _ = content.Children().and_then(|k| k.InsertAtTop(&row));
            conts.push((r, row.clone(), motion::HOVER_ROW));
            if c == cat {
                let _ = self.rr(&row, r, 9.0 * d, crate::prefs::accent_c(220));
            }
            let ic: Rect = (r.0 + 8.0 * d, r.1 + 6.0 * d, 22.0 * d, 22.0 * d);
            let _ = self.rr(&row, ic, 6.0 * d, col(cc, 255));
            self.glyph(&row, gl, 12.0 * d, [255, 255, 255], ic.0 + ic.2 / 2.0, ic.1 + ic.3 / 2.0, 1.0);
            self.text(&row, prefs::tr(title), 13.0 * d, if c == cat { 600 } else { 500 }, if c == cat { [255, 255, 255] } else { fg }, r.0 + 40.0 * d, r.1 + 8.0 * d, 0, 1.0);
            cats.push((c, r));
            y += 38.0 * d;
        }
        let x0 = side + 24.0 * d;
        let header = cat.map(|c| c.title()).unwrap_or("Semua Widget");
        self.text(&content, prefs::tr(header), 15.0 * d, 700, fg, x0, 16.0 * d, 0, 1.0);
        let list: Vec<Kind> = Kind::ALL
            .iter()
            .copied()
            .filter(|k| cat.map(|c| k.category() == c).unwrap_or(true))
            .filter(|k| query.is_empty() || prefs::tr(k.title()).to_lowercase().contains(&query) || prefs::tr(k.category().title()).to_lowercase().contains(&query))
            .collect();

        // Precompute dynamic multi-size row layout (supports 1x1, 2x1, and 2x2 previews cleanly)
        let vp: Rect = (side + 1.0, 44.0 * d, gw - side - 1.0, gh - 52.0 * d - 44.0 * d);
        let right = gw - 20.0 * d;
        let mut placed_cards: Vec<(Kind, f32, f32, f32, f32, f32, f32, f32)> = Vec::new();
        let (mut cx, mut cy) = (x0, 52.0 * d);
        let mut cur_row_h = 0.0f32;
        for k in list {
            let (w, h) = widgets::size_of(k, d);
            let (pw, ph) = (w * PREVIEW, h * PREVIEW);
            let cell_w = pw.max(130.0 * d);
            if cx + cell_w > right && cx > x0 {
                cx = x0;
                cy += cur_row_h;
                cur_row_h = 0.0;
            }
            placed_cards.push((k, cx, cy, cell_w, w, h, pw, ph));
            cur_row_h = cur_row_h.max(ph + 58.0 * d);
            cx += cell_w + 22.0 * d;
        }
        let total_bottom = cy + cur_row_h + 6.0 * d;
        let max_scroll = (total_bottom - (vp.1 + vp.3)).max(0.0);
        let scroll = prev_scroll.clamp(0.0, max_scroll);

        // Clipped scrollable cards viewport
        let mut cards = Vec::new();
        if let (Ok(vp_vis), Ok(cards_layer)) = (self.comp.CreateContainerVisual(), self.comp.CreateContainerVisual()) {
            let _ = vp_vis.SetOffset(Vector3 { X: vp.0, Y: vp.1, Z: 0.0 });
            let _ = vp_vis.SetSize(Vector2 { X: vp.2, Y: vp.3 });
            if let Ok(clip) = self.comp.CreateInsetClip() {
                let _ = vp_vis.SetClip(&clip);
            }
            let _ = content.Children().and_then(|kk| kk.InsertAtTop(&vp_vis));
            let _ = cards_layer.SetOffset(Vector3 { X: -vp.0, Y: -vp.1 - scroll, Z: 0.0 });
            let _ = vp_vis.Children().and_then(|kk| kk.InsertAtTop(&cards_layer));

            for (k, card_cx, card_cy, cell_w, w, h, pw, ph) in placed_cards {
                let r_doc: Rect = (card_cx + (cell_w - pw) / 2.0, card_cy, pw, ph);
                let r_vis: Rect = (r_doc.0, r_doc.1 - scroll, pw, ph);
                let Ok(card) = self.comp.CreateContainerVisual() else { continue };
                let _ = cards_layer.Children().and_then(|kk| kk.InsertAtTop(&card));
                let Ok(inner) = self.comp.CreateContainerVisual() else { continue };
                let _ = card.Children().and_then(|kk| kk.InsertAtTop(&inner));
                let _ = inner.SetOffset(Vector3 { X: r_doc.0, Y: r_doc.1, Z: 0.0 });
                let _ = inner.SetScale(Vector3 { X: PREVIEW, Y: PREVIEW, Z: 1.0 });
                let (mut hands, _, _) = self.draw(&inner, k, w, h, true, None);
                let n = time::local_now();
                for hd in hands.drain(..) {
                    let (a, b, c) = widgets::hands(n.hour, n.minute, n.second);
                    let _ = hd.v.SetRotationAngleInDegrees(match hd.which {
                        0 => a,
                        1 => b,
                        _ => c,
                    });
                }
                self.text(&card, prefs::tr(k.title()), 12.0 * d, 600, fg, card_cx + cell_w / 2.0, card_cy + ph + 8.0 * d, 1, 1.0);
                self.text(&card, prefs::tr(k.desc()), 10.5 * d, 400, fg, card_cx + cell_w / 2.0, card_cy + ph + 26.0 * d, 1, 0.6);
                let _ = card.SetCenterPoint(Vector3 { X: r_doc.0 + r_doc.2 / 2.0, Y: r_doc.1 + r_doc.3 / 2.0, Z: 0.0 });
                conts.push((r_vis, card, 1.04));
                cards.push((k, r_vis));
            }
        }

        // Subtle macOS-style scroll indicator pill when scrollable
        if max_scroll > 1.0 {
            let track_h = vp.3 - 16.0 * d;
            let content_h = vp.3 + max_scroll;
            let thumb_h = (track_h * (vp.3 / content_h)).max(28.0 * d);
            let thumb_y = vp.1 + 8.0 * d + (track_h - thumb_h) * (scroll / max_scroll);
            let _ = self.rr(&content, (gw - 9.0 * d, thumb_y, 4.0 * d, thumb_h), 2.0 * d, col(fg, 72));
        }

        let _ = self.rr(&content, (side, gh - 52.0 * d, gw - side, 1.0), 0.0, col(fg, 26));
        self.text(&content, prefs::tr("Seret widget ke desktop, atau klik untuk menambahkannya."), 12.0 * d, 400, fg, x0, gh - 34.0 * d, 0, 0.6);
        let done: Rect = (gw - 104.0 * d, gh - 42.0 * d, 86.0 * d, 30.0 * d);
        if let Ok(dc) = self.comp.CreateContainerVisual() {
            let _ = content.Children().and_then(|k| k.InsertAtTop(&dc));
            let _ = self.rr(&dc, done, 15.0 * d, crate::prefs::accent_c(255));
            self.text(&dc, prefs::tr("Selesai"), 13.0 * d, 600, [255, 255, 255], done.0 + done.2 / 2.0, done.1 + 6.0 * d, 1, 1.0);
            conts.push((done, dc, motion::HOVER_BUTTON));
        }
        if let Some(g) = self.gallery.as_mut() {
            g.cards = cards;
            g.cats = cats;
            g.done = done;
            g.conts = conts;
            g.hover = None;
            g.scroll = scroll;
            g.max_scroll = max_scroll;
            g.viewport = vp;
        }
    }

    fn gallery_hover(&mut self, i: Option<usize>) {
        let comp = self.comp.clone();
        let Some(g) = self.gallery.as_mut() else { return };
        if g.hover == i {
            return;
        }
        let scroll = g.scroll;
        let vp = g.viewport;
        for (k, on) in [(g.hover, false), (i, true)] {
            if let Some((r, c, to)) = k.and_then(|k| g.conts.get(k)) {
                let in_vp = r.0 >= vp.0 && r.1 + r.3 > vp.1 && r.1 < vp.1 + vp.3;
                let cy = if in_vp { r.1 + scroll + r.3 / 2.0 } else { r.1 + r.3 / 2.0 };
                let _ = motion::hover_pop(&comp, c, Vector3 { X: r.0 + r.2 / 2.0, Y: cy, Z: 0.0 }, if on { *to } else { 1.0 });
            }
        }
        g.hover = i;
    }
}

fn sweep(comp: &Compositor, v: &SpriteVisual, from: f32, to: f32) -> windows_core::Result<()> {
    let a = comp.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, from)?;
    a.InsertKeyFrameWithEasingFunction(1.0, to, &comp.CreateLinearEasingFunction()?)?;
    a.SetDuration(TimeSpan { Duration: 1000 * 10_000 })?;
    v.cast::<CompositionObject>()?.StartAnimation(&HSTRING::from("RotationAngleInDegrees"), &a)
}

fn xy(lp: LPARAM) -> (f32, f32) {
    ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32)
}

fn screen_to_client(hwnd: HWND, lp: LPARAM) -> (f32, f32) {
    let mut pt = POINT { x: (lp.0 as i16) as i32, y: ((lp.0 >> 16) as i16) as i32 };
    unsafe {
        let _ = windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut pt);
    }
    (pt.x as f32, pt.y as f32)
}

unsafe extern "system" fn ctl_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            match wp.0 {
                T_TICK => {
                    with(|m| m.tick());
                }
                T_REMOVE => {
                    with(|m| m.finish_remove());
                }
                T_GCLOSE => {
                    with(|m| m.finish_close_gallery());
                }
                T_SNAP => {
                    with(|m| m.step_snap());
                }
                T_CARET => {
                    with(|m| m.toggle_caret());
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_WIDGET_TASKS => {
            with(|m| m.on_tasks_changed());
            LRESULT(0)
        }
        WM_WIDGET_AGENDA => {
            with(|m| m.on_agenda());
            LRESULT(0)
        }
        prefs::WM_PREFS => {
            with(|m| {
                if !m.follow_monitor() {
                    m.rebuild_all();
                }
                if m.gallery.is_some() {
                    m.refresh_gallery();
                }
            });
            LRESULT(0)
        }
        m if m == MENU_PICK => {
            let id = wp.0;
            with(|mg| {
                if let Some(mn) = &mg.menu {
                    mn.hide();
                }
                let Some(i) = mg.menu_for.take() else { return };
                match id {
                    CMD_THEME => {
                        prefs::update(|s| s.sched_theme = s.sched_theme.next());
                    }
                    CMD_MASCOT => {
                        prefs::update(|s| s.sched_mascot = !s.sched_mascot);
                    }
                    CMD_CUSTOMIZE => {
                        let comp = mg.comp.clone();
                        crate::settings_win::open_tab(&comp, 8);
                    }
                    CMD_TODAY => {
                        let today = today_date();
                        let sv_clone = mg.list.get_mut(i).and_then(|w| w.sched.as_mut()).map(|sv| {
                            sv.jump_today(today);
                            sv.clone()
                        });
                        if let Some(sv) = sv_clone {
                            mg.ensure_view_agenda(&sv, false);
                        }
                        mg.paint(i);
                    }
                    CMD_OPEN_CAL => Mgr::open_app(Kind::Schedule),
                    CMD_EDIT => mg.open_gallery(),
                    CMD_REMOVE => mg.remove(i),
                    _ => {}
                }
            });
            LRESULT(0)
        }
        m if m == MENU_CLOSE => {
            with(|mg| {
                if let Some(mn) = &mg.menu {
                    mn.hide();
                }
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn widget_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => {
            if with(|m| m.editing_widget == Some(hwnd)).unwrap_or(false) {
                LRESULT(MA_ACTIVATE as isize)
            } else {
                LRESULT(MA_NOACTIVATE as isize)
            }
        }
        WM_ACTIVATE => {
            if (wp.0 & 0xFFFF) == 0 {
                with(|m| {
                    if m.editing_widget == Some(hwnd) {
                        m.end_schedule_edit();
                    }
                });
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_CHAR => {
            with(|m| m.on_schedule_char(hwnd, wp.0 as u16));
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wp.0 as u16 == VK_ESCAPE.0 {
                with(|m| {
                    if m.editing_widget == Some(hwnd) {
                        m.end_schedule_edit();
                    }
                });
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if (lp.0 & 0xFFFF) == HTCLIENT as isize {
                let hand = with(|m| {
                    let i = m.index_of(hwnd)?;
                    Some(!m.edit && m.drag.is_none() && m.list[i].kind.interactive() && m.list[i].hover_hit.is_some())
                })
                .flatten()
                .unwrap_or(false);
                if hand {
                    if let Ok(cur) = LoadCursorW(None, IDC_HAND) {
                        SetCursor(Some(cur));
                        return LRESULT(1);
                    }
                }
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_WINDOWPOSCHANGING => {
            let p = lp.0 as *mut WINDOWPOS;
            if !p.is_null() && !FLOAT.load(Ordering::Relaxed) && (*p).flags.0 & SWP_NOZORDER.0 == 0 {
                (*p).hwndInsertAfter = HWND_BOTTOM;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = xy(lp);
            with(|m| {
                m.finish_snap();
                let Some(i) = m.index_of(hwnd) else { return };
                if m.badge_hit(i, x, y) {
                    m.remove(i);
                    return;
                }
                let c = cursor();
                let pos = m.list[i].pos;
                m.drag = Some(Drag { idx: i, grab: (c.0 - pos.0, c.1 - pos.1), start: c, moved: false });
                SetCapture(hwnd);
            });
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            with(|m| {
                let Some(i) = m.index_of(hwnd) else { return };
                if let Some(dg) = m.drag.as_ref().filter(|dg| dg.idx == i) {
                    let c = cursor();
                    let (grab, start, moved) = (dg.grab, dg.start, dg.moved);
                    if !moved && ((c.0 - start.0).abs() > 4 || (c.1 - start.1).abs() > 4) {
                        if let Some(dg) = m.drag.as_mut() {
                            dg.moved = true;
                        }
                        m.lift(i);
                    }
                    if m.drag.as_ref().is_some_and(|dg| dg.moved) {
                        m.drag_to(i, (c.0 - grab.0, c.1 - grab.1));
                    }
                    return;
                }
                if !m.list[i].tracking {
                    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    m.list[i].tracking = TrackMouseEvent(&mut t).is_ok();
                }
                m.set_hover(i, true);
                m.on_schedule_hover(i, x, y);
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with(|m| {
                if let Some(i) = m.index_of(hwnd) {
                    m.list[i].tracking = false;
                    m.set_hover(i, false);
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = xy(lp);
            let _ = ReleaseCapture();
            with(|m| {
                let Some(dg) = m.drag.take() else { return };
                if dg.moved {
                    m.drop_at(dg.idx);
                } else if !m.edit {
                    if let Some(kind) = m.list.get(dg.idx).map(|w| w.kind) {
                        if kind.interactive() {
                            if m.hit_at(dg.idx, x, y).is_some() {
                                m.on_schedule_click(dg.idx, x, y);
                            } else if m.editing_widget == Some(hwnd) {
                                m.end_schedule_edit();
                            }
                        } else {
                            Mgr::open_app(kind);
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp.0 >> 16) as u16) as i16;
            let (x, y) = screen_to_client(hwnd, lp);
            with(|m| {
                if let Some(i) = m.index_of(hwnd) {
                    if !m.edit {
                        m.on_schedule_wheel(i, x, y, delta);
                    }
                }
            });
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            with(|m| {
                if let Some(i) = m.index_of(hwnd) {
                    m.show_menu(i);
                }
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn slot_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn gallery_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN => {
            let (x, y) = xy(lp);
            with(|m| {
                let Some(g) = m.gallery.as_ref() else { return };
                if hit(g.done, x, y) {
                    m.close_gallery();
                    return;
                }
                if let Some(c) = g.cats.iter().find(|(_, r)| hit(*r, x, y)).map(|(c, _)| *c) {
                    if let Some(g) = m.gallery.as_mut() {
                        g.cat = c;
                        g.scroll = 0.0;
                    }
                    m.refresh_gallery();
                    return;
                }
                if hit(g.viewport, x, y) {
                    if let Some(k) = g.cards.iter().find(|(_, r)| hit(*r, x, y)).map(|(k, _)| *k) {
                        if let Some(g) = m.gallery.as_mut() {
                            g.press = Some((k, cursor()));
                        }
                        SetCapture(hwnd);
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            with(|m| {
                let c = cursor();
                if let Some(dg) = m.drag.as_ref() {
                    let (i, grab) = (dg.idx, dg.grab);
                    m.drag_to(i, (c.0 - grab.0, c.1 - grab.1));
                    return;
                }
                let press = m.gallery.as_ref().and_then(|g| g.press);
                if let Some((k, start)) = press {
                    if (c.0 - start.0).abs() > 6 || (c.1 - start.1).abs() > 6 {
                        let (w, h) = widgets::size_of(k, m.dpi);
                        let grab = ((w / 2.0) as i32, (h / 2.0) as i32);
                        FLOAT.store(true, Ordering::Relaxed);
                        if let Some(i) = m.add(k, Some((c.0 - grab.0, c.1 - grab.1))) {
                            m.lift(i);
                            m.drag = Some(Drag { idx: i, grab, start, moved: true });
                        }
                        if let Some(g) = m.gallery.as_mut() {
                            g.press = None;
                        }
                    }
                    return;
                }
                let Some(g) = m.gallery.as_mut() else { return };
                if !g.tracking {
                    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    g.tracking = TrackMouseEvent(&mut t).is_ok();
                }
                let vp = g.viewport;
                let i = g.conts.iter().position(|(r, _, _)| {
                    if !hit(*r, x, y) {
                        return false;
                    }
                    if r.0 >= vp.0 && r.1 + r.3 > vp.1 && r.1 < vp.1 + vp.3 {
                        hit(vp, x, y)
                    } else {
                        true
                    }
                });
                m.gallery_hover(i);
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp.0 >> 16) as u16) as i16;
            with(|m| {
                let step = -((delta as f32) / 120.0) * 56.0 * m.dpi;
                let changed = m.gallery.as_mut().is_some_and(|g| {
                    let next = (g.scroll + step).clamp(0.0, g.max_scroll);
                    if (next - g.scroll).abs() > 0.5 {
                        g.scroll = next;
                        true
                    } else {
                        false
                    }
                });
                if changed {
                    m.refresh_gallery();
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with(|m| {
                if let Some(g) = m.gallery.as_mut() {
                    g.tracking = false;
                }
                m.gallery_hover(None);
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            with(|m| {
                if let Some(dg) = m.drag.take() {
                    m.drop_at(dg.idx);
                    return;
                }
                let press = m.gallery.as_mut().and_then(|g| g.press.take());
                if let Some((k, _)) = press {
                    m.add(k, None);
                }
            });
            LRESULT(0)
        }
        WM_CHAR => {
            let ch = char::from_u32(wp.0 as u32).unwrap_or('\0');
            if !ch.is_control() {
                with(|m| {
                    if let Some(g) = m.gallery.as_mut() {
                        g.query.push(ch);
                        g.scroll = 0.0;
                    }
                    m.refresh_gallery();
                });
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wp.0 as u16 == VK_BACK.0 {
                with(|m| {
                    if let Some(g) = m.gallery.as_mut() {
                        g.query.pop();
                        g.scroll = 0.0;
                    }
                    m.refresh_gallery();
                });
            } else if wp.0 as u16 == VK_ESCAPE.0 {
                with(|m| m.close_gallery());
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            with(|m| m.close_gallery());
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
