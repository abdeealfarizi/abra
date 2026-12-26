mod ink;
mod rows;
mod shell;

use crate::dock::menu::{Menu, MENU_CLOSE, MENU_PICK};
use crate::lift::Lift;
use crate::popup::Popup;
use crate::prefs::{self, Role, WM_PREFS};
use nacre_core::hud::slider;
use nacre_core::prefpane as pane;
use nacre_core::i18n::Lang;
use nacre_core::settings::{Behavior, Material, Theme};
use nacre_platform::consent::{self, Access, Consent};
use nacre_platform::icons::Bitmap;
use nacre_platform::text::{measure, render, render_face, snap, Style, ICON_FACE};
use nacre_platform::{log, sys};
use nacre_ui::gfx::Gfx;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::core::w;
use windows::UI::Color;
use windows::UI::Composition::{CompositionDrawingSurface, CompositionStretch, Compositor, ContainerVisual};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_DOWN, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::*;
const WM_MOUSELEAVE: u32 = 0x02A3;
use windows_numerics::{Vector2, Vector3};

const WM_CLOSE_SELF: u32 = WM_APP + 50;
const WM_ACCESS: u32 = WM_APP + 51;

fn side_glass(mut g: nacre_ui::glass::GlassParams) -> nacre_ui::glass::GlassParams {
    g.blur_sigma = g.blur_sigma.max(16.0);
    (g.tint, g.rim) = if prefs::look(Role::Themed).dark { (col([40, 40, 42], 240), col([255; 3], 22)) } else { (col([249; 3], 240), col([255; 3], 200)) };
    g
}

fn round_sdf(px: f32, py: f32, r: (f32, f32, f32, f32), rad: f32) -> f32 {
    let (cx, cy) = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
    let rad = rad.min(r.2 / 2.0).min(r.3 / 2.0);
    let qx = (px - cx).abs() - (r.2 / 2.0 - rad);
    let qy = (py - cy).abs() - (r.3 / 2.0 - rad);
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad
}

fn frame_pixels(w: i32, h: i32, radius: f32, hole: (f32, f32, f32, f32), hole_radius: f32, dark: bool) -> Vec<u8> {
    let base: [f32; 3] = if dark { [30.0, 30.0, 32.0] } else { [255.0, 255.0, 255.0] };
    let (edge, edge_a): ([f32; 3], f32) = if dark { ([255.0, 255.0, 255.0], 0.16) } else { ([0.0, 0.0, 0.0], 0.12) };
    let outer = (0.0, 0.0, w as f32, h as f32);
    let blur = hole_radius * 1.1;
    let shade_dy = hole_radius * 0.12;
    let (tone, peak, inner): ([f32; 3], f32, f32) = if dark { ([255.0, 255.0, 255.0], 0.0, 0.07) } else { ([0.0, 0.0, 0.0], 0.10, 0.05) };
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = round_sdf(px, py, outer, radius);
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let a = cov;
            let sd = round_sdf(px, py - shade_dy, hole, hole_radius);
            let shade = if sd <= 0.0 { inner } else { peak * (1.0 - (sd / blur).clamp(0.0, 1.0)).powi(3) };
            let ring = (cov - (0.5 - (d + 1.0)).clamp(0.0, 1.0)).clamp(0.0, 1.0) * edge_a;
            let i = ((y * w + x) * 4) as usize;
            for c in 0..3 {
                let shaded = base[c] * (1.0 - shade) + tone[c] * shade;
                let v = shaded * (1.0 - ring) + edge[c] * ring;
                out[i + 2 - c] = (v * a).round() as u8;
            }
            out[i + 3] = (a * 255.0).round() as u8;
        }
    }
    out
}

#[derive(Clone, Copy, Debug)]
enum Action {
    EditText(u8),
    NotchIdle(u8),
    LyricsCompact,
    NotchDownloads,
    NotchSend,
    LyricsOnline,
    LyricsDir,
    WinColors,
    WinPower,
    Donate,
    UpdateCheck,
    UpdateAct,
    UpdateNotes,
    PillReminders,
    PillDevices,
    VisorNotices(u8),
    VisorAppsReset,
    VisorPermit,
    TodoHotkey,
    Close,
    Takeover,
    Dock(Behavior),
    Notch(Behavior),
    Rail(Behavior),
    Screen(u8, nacre_core::display::Screen),
    Preset(nacre_core::theme::Preset),
    Visualizer(nacre_core::theme::VisStyle),
    Font(nacre_core::theme::FontChoice),
    ReduceMotion,
    Meeting,
    Reveal(u8, nacre_core::settings::Reveal),
    CapLayout(nacre_core::notch::glance::Layout),
    CapDecor(nacre_core::notch::glance::Decor),
    CapToggle(u8),
    CapMove(u8, bool),
    CapGrow,
    ThemeUse(u8),
    ThemeImport,
    ThemeExport,
    ThemeFolder,
    Relaunch,
    Theme(Theme),
    Lang(Lang),
    Tab(u8),
    Autostart,
    Anim,
    DockOn,
    MenuBarOn,
    Clock24,
    BarStyle(u8),
    HotSet(usize, nacre_core::settings::HotAction),
    Choose(u8),
    Tuck,
    Stretch,
    StageOn,
    SwitcherOn,
    StageFlag(u8),
    StageRight(bool),
    StageIcons(u8),
    HideIcons,
    DockPlates,
    IconPack,
    IconPackFolder,
    IconPackHelp,
    DownloadsStack,
    RecentApps,
    AboveFull,
    ClipHistory,
    MacKeys,
    Accent(u8),
    IconVariant(u8),
    MinEffect(u8),
    Back,
    Forward,
    Search,
    IconStyle(u8),
    IconTint(u8),
    NotchOn,
    HoverOpen,
    WinShadow,
    TrafficLights,
    GameMode,
    DesktopMenu,
    QuickLook,
    Finder,
    MacPointer,
    UiSounds,
    VolumeSound,
    StartSound,
    Setup,
    Material(bool, Material),
    Slider(u8, f32, f32),
    MenuLogoPick,
    MenuLogoReset,
    UiScale(u8),
    NotchShape(bool),
    WidgetStyle(u8),
    WidgetGallery,
    BatteryPct(u8),
}

struct Flip {
    on: bool,
    at: Option<std::time::Instant>,
}

struct Choice {
    opts: Vec<(&'static str, Action)>,
    at: usize,
    mid: f32,
}

struct Region {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    a: Action,
    scroll: bool,
}

enum RowDef {
    Toggle(&'static str, bool, Action),
    Seg(&'static str, Vec<(&'static str, Action)>, usize),
    Slider(&'static str, u8, u8),
    Pick(&'static str, String, Action),
    Swatches(&'static str, usize),
    Thumbs(&'static str, Vec<(&'static str, Thumb, Action)>, usize),
    Radios(Vec<(&'static str, Action)>, usize),
    Text(&'static str, String, String, u8),
    Order(&'static str, bool, u8, bool, bool),
    Theme(String, String, u8, Option<Action>),
}

fn visor_notice_rows(s: &nacre_core::settings::Settings, allowed: bool, rules: bool) -> Vec<RowDef> {
    let mut rows = vec![RowDef::Seg(
        prefs::tr("Tampil di Visor"),
        vec![(prefs::tr("Dengan isi"), Action::VisorNotices(2)), (prefs::tr("Nama aplikasi"), Action::VisorNotices(1)), (prefs::tr("Mati"), Action::VisorNotices(0))],
        2 - s.visor_notices.min(2) as usize,
    )];
    if s.visor_notices != 0 && !allowed {
        rows.push(RowDef::Pick(prefs::tr("Izin membaca notifikasi"), prefs::tr("Buka").to_string(), Action::VisorPermit));
    }
    if rules {
        rows.push(RowDef::Pick(prefs::tr("Pilihan per aplikasi"), prefs::tr("Atur ulang").to_string(), Action::VisorAppsReset));
    }
    rows
}

#[derive(Clone, Copy)]
enum Thumb {
    Appear(u8),
    Icon(nacre_core::settings::IconStyle),
}

const ACCENT_KEEP: u8 = 254;

const ACCENT_NAMES: [&str; 9] = ["Multiwarna", "Biru", "Ungu", "Merah Muda", "Merah", "Oranye", "Kuning", "Hijau", "Grafit"];

fn row_label(r: &RowDef) -> &'static str {
    match r {
        RowDef::Toggle(l, ..) | RowDef::Seg(l, ..) | RowDef::Slider(l, ..) | RowDef::Pick(l, ..) | RowDef::Swatches(l, ..) | RowDef::Thumbs(l, ..) | RowDef::Text(l, ..) | RowDef::Order(l, ..) => l,
        RowDef::Radios(..) | RowDef::Theme(..) => "",
    }
}

const DONATE_URL: &str = "https://saweria.co/kreativadev";

fn focus_label(name: &str, rest: bool) -> &'static str {
    match (name, rest) {
        ("Kerja", false) => "Kerja · fokus",
        ("Kerja", true) => "Kerja · istirahat",
        ("Belajar", false) => "Belajar · fokus",
        ("Belajar", true) => "Belajar · istirahat",
        ("Baca", false) => "Baca · fokus",
        ("Baca", true) => "Baca · istirahat",
        (_, false) => "Kustom · fokus",
        (_, true) => "Kustom · istirahat",
    }
}

fn screen_row(part: u8, cur: nacre_core::display::Screen) -> Option<RowDef> {
    use nacre_core::display::Screen;
    let count = nacre_platform::monitors::count().min(nacre_core::display::MAX_SCREENS as usize);
    if count <= 1 && matches!(cur, Screen::Primary | Screen::Follow) {
        return None;
    }
    let names = ["Layar 1", "Layar 2", "Layar 3", "Layar 4"];
    let follow = part == 0;
    let mut opts = Vec::new();
    if follow {
        opts.push((prefs::tr("Ikut kursor"), Action::Screen(part, Screen::Follow)));
    }
    opts.push((prefs::tr("Utama"), Action::Screen(part, Screen::Primary)));
    for (i, n) in names.iter().enumerate().take(count.max(1)) {
        opts.push((prefs::tr(n), Action::Screen(part, Screen::Nth(i as u8 + 1))));
    }
    let shift = usize::from(follow);
    let sel = match cur {
        Screen::Follow if follow => 0,
        Screen::Follow | Screen::Primary => shift,
        Screen::Nth(n) => (n as usize + shift).min(opts.len() - 1),
    };
    Some(RowDef::Seg(prefs::tr("Tampilkan di"), opts, sel))
}

fn user_name() -> String {
    std::env::var("USERNAME").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| "ABRA".to_string())
}

struct Win {
    popup: Popup,
    gfx: Gfx,
    comp: Compositor,
    dpi: f32,
    high: f32,
    key: bool,
    over_lights: bool,
    rolling: bool,
    before: Option<(i32, f32)>,
    lift: Option<Lift>,
    menu: Option<Menu>,
    offered: Vec<Action>,
    choices: Vec<Choice>,
    flips: HashMap<&'static str, Flip>,
    mids: HashMap<(i32, i32), f32>,
    regions: Vec<Region>,
    cache: HashMap<String, (CompositionDrawingSurface, i32, i32)>,
    dragging: Option<(u8, f32, f32)>,
    side_scroll: f32,
    press: Option<(f32, f32)>,
    tab: u8,
    scroll: f32,
    content_h: f32,
    history: Vec<u8>,
    hpos: usize,
    search: String,
    search_focus: bool,
    thumbs: HashMap<String, CompositionDrawingSurface>,
    edit: Option<u8>,
    edit_buf: String,
    frame: Option<windows::UI::Composition::SpriteVisual>,
    frame_key: (i32, i32, bool),
    board: consent::Board,
    notices_allowed: bool,
    rules: bool,
}

thread_local! {
    static WIN: RefCell<Option<Box<Win>>> = const { RefCell::new(None) };
}

pub fn open(comp: &Compositor) {
    let existing = with_win(|w| {
        if !w.popup.is_visible() {
            w.popup.show();
            w.shade(true);
        }
        w.popup.hwnd
    });
    if let Some(h) = existing {
        unsafe {
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let _ = SetForegroundWindow(h);
        }
        return;
    }
    match create(comp) {
        Ok(()) => log::line("settings", "dibuka"),
        Err(e) => log::line("settings", &format!("gagal: {e}")),
    }
}

fn create(comp: &Compositor) -> windows_core::Result<()> {
    let glass = side_glass(prefs::glass((10.0, 10.0), pane::SIDE_RADIUS, Role::Themed));
    let popup = Popup::new(comp, w!("AbraSettings"), Some(proc), WINDOW_EX_STYLE(0), glass)?;
    let mon = nacre_platform::monitors::under_cursor();
    let dpi = mon.scale();
    let gfx = Gfx::shared(comp)?;
    let tier = {
        let c = sys::conditions();
        if !c.transparency || c.battery_saver || c.remote_session { nacre_ui::glass::Tier::Solid } else { nacre_ui::glass::Tier::Full }
    };
    let _ = popup.panel.set_tier(tier);
    let target = popup.hwnd.0 as isize;
    let board = consent::board(move || unsafe {
        let _ = PostMessageW(Some(HWND(target as *mut _)), WM_ACCESS, WPARAM(0), LPARAM(0));
    });
    let mut win = Box::new(Win { popup, gfx, comp: comp.clone(), dpi, high: pane::tall(mon.area.size().1 as f32 / dpi), key: true, over_lights: false, rolling: false, before: None, lift: Lift::window(comp).ok(), menu: None, offered: vec![], choices: vec![], flips: HashMap::new(), mids: HashMap::new(), regions: vec![], cache: HashMap::new(), dragging: None, side_scroll: 0.0, press: None, tab: 0, scroll: 0.0, content_h: 0.0, history: vec![0], hpos: 0, search: String::new(), search_focus: false, thumbs: HashMap::new(), edit: None, edit_buf: String::new(), frame: None, frame_key: (0, 0, false), board, notices_allowed: true, rules: crate::notch::has_rules() });
    if let Some(t) = std::env::var("NACRE_TEST_PAGE").ok().and_then(|v| v.parse::<u8>().ok()) {
        win.tab = t;
        win.history = vec![t];
    }
    win.render();
    if let Some(y) = std::env::var("NACRE_TEST_SCROLL").ok().and_then(|v| v.parse::<f32>().ok()) {
        win.scroll = (y * win.dpi).min(win.page_most());
        win.render();
    }
    let (sw, sh) = mon.area.size();
    let (w, h) = (snap(pane::WIDE * dpi) as i32, snap(win.high * dpi) as i32);
    let top = ((sh - h) / 2).clamp(12, (sh - h - 12).max(12));
    log::line("settings", &format!("layar={sw}x{sh}@({},{}) jendela={w}x{h} atas={top}", mon.area.x, mon.area.y));
    win.popup.set_rect(mon.area.x + (sw - w) / 2, mon.area.y + top, w, h)?;
    win.frame((w, h));
    win.popup.show();
    win.shade(true);
    unsafe {
        let _ = SetForegroundWindow(win.popup.hwnd);
    }
    prefs::listen(win.popup.hwnd);
    WIN.with(|s| *s.borrow_mut() = Some(win));
    Ok(())
}

fn recolor(b: &Bitmap, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = b.bgra.clone();
    for px in out.chunks_exact_mut(4) {
        let a = px[3] as u32;
        px[0] = (rgb[2] as u32 * a / 255) as u8;
        px[1] = (rgb[1] as u32 * a / 255) as u8;
        px[2] = (rgb[0] as u32 * a / 255) as u8;
    }
    out
}

fn col(rgb: [u8; 3], a: u8) -> Color {
    Color { A: a, R: rgb[0], G: rgb[1], B: rgb[2] }
}

impl Win {
    fn surface(&mut self, s: &str, px: i32, weight: i32, rgb: [u8; 3]) -> Option<(CompositionDrawingSurface, i32, i32)> {
        let key = format!("{px}|{weight}|{rgb:?}|{s}");
        if let Some(v) = self.cache.get(&key) {
            return Some(v.clone());
        }
        if self.cache.len() > 160 {
            self.cache.clear();
        }
        let style = Style { px, weight };
        let (tw, th) = measure(s, &style);
        let tw = tw + 2;
        let bmp = render(s, &style, tw, th)?;
        let data = recolor(&bmp, rgb);
        let surf = self.gfx.surface_from_bgra(bmp.w, bmp.h, &data).ok()?;
        let v = (surf, tw, th);
        self.cache.insert(key, v.clone());
        Some(v)
    }

    #[allow(clippy::too_many_arguments)]
    fn rect(&self, parent: &ContainerVisual, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) -> Option<windows::UI::Composition::SpriteVisual> {
        let make = || -> windows_core::Result<windows::UI::Composition::SpriteVisual> {
            let v = self.comp.CreateSpriteVisual()?;
            v.SetSize(Vector2 { X: w, Y: h })?;
            v.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
            v.SetBrush(&self.comp.CreateColorBrushWithColor(c)?)?;
            if r > 0.0 {
                let g = self.comp.CreateRoundedRectangleGeometry()?;
                g.SetSize(Vector2 { X: w, Y: h })?;
                g.SetCornerRadius(Vector2 { X: r, Y: r })?;
                let clip = self.comp.CreateGeometricClip()?;
                clip.SetGeometry(&g)?;
                v.SetClip(&clip)?;
            }
            nacre_ui::gfx::crisp(&v)?;
            parent.Children()?.InsertAtTop(&v)?;
            Ok(v)
        };
        make().ok()
    }

    fn glass_knob(&self, parent: &ContainerVisual, x: f32, y: f32, w: f32, h: f32) {
        let d = self.dpi;
        self.rect(parent, x - 1.0 * d, y + 1.0 * d, w + 2.0 * d, h + 2.0 * d, h / 2.0 + d, Color { A: 46, R: 0, G: 0, B: 0 });
        let make = || -> windows_core::Result<()> {
            let geo = self.comp.CreateRoundedRectangleGeometry()?;
            geo.SetOffset(Vector2 { X: 0.5, Y: 0.5 })?;
            geo.SetSize(Vector2 { X: (w - 1.0).max(0.0), Y: (h - 1.0).max(0.0) })?;
            geo.SetCornerRadius(Vector2 { X: h / 2.0, Y: h / 2.0 })?;
            let shape = self.comp.CreateSpriteShapeWithGeometry(&geo)?;
            shape.SetFillBrush(&self.comp.CreateColorBrushWithColor(Color { A: 92, R: 255, G: 255, B: 255 })?)?;
            shape.SetStrokeBrush(&self.comp.CreateColorBrushWithColor(Color { A: 190, R: 255, G: 255, B: 255 })?)?;
            shape.SetStrokeThickness(1.0)?;
            let v = self.comp.CreateShapeVisual()?;
            v.SetSize(Vector2 { X: w, Y: h })?;
            v.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
            v.Shapes()?.Append(&shape)?;
            parent.Children()?.InsertAtTop(&v)
        };
        let _ = make();
    }

    fn glyph_icon(&mut self, parent: &ContainerVisual, g: &str, cx: f32, cy: f32, size: f32, rgb: [u8; 3]) {
        let px = (size * self.dpi).round() as i32;
        let b = (size * 1.8 * self.dpi).round() as i32;
        let key = format!("ico|{px}|{rgb:?}|{g}");
        let hit = self.cache.get(&key).cloned();
        let (surf, w, h) = match hit {
            Some(v) => v,
            None => {
                let Some(bmp) = render_face(g, &Style { px, weight: 400 }, ICON_FACE, b, b) else { return };
                let Some((cd, cw, ch)) = nacre_core::symbols::crop_ink(&recolor(&bmp, rgb), bmp.w, bmp.h) else { return };
                let Ok(sf) = self.gfx.surface_from_bgra(cw, ch, &cd) else { return };
                let v = (sf, cw as i32, ch as i32);
                self.cache.insert(key, v.clone());
                v
            }
        };
        let make = || -> windows_core::Result<()> {
            let br = self.comp.CreateSurfaceBrushWithSurface(&surf)?;
            br.SetStretch(CompositionStretch::None)?;
            let v = self.comp.CreateSpriteVisual()?;
            v.SetBrush(&br)?;
            v.SetSize(Vector2 { X: w as f32, Y: h as f32 })?;
            v.SetOffset(Vector3 { X: snap(cx - w as f32 / 2.0), Y: snap(cy - h as f32 / 2.0), Z: 0.0 })?;
            parent.Children()?.InsertAtTop(&v)
        };
        let _ = make();
    }

    fn sprite(&self, parent: &ContainerVisual, s: &CompositionDrawingSurface, x: f32, y: f32, w: f32, h: f32) {
        let make = || -> windows_core::Result<()> {
            let b = self.comp.CreateSurfaceBrushWithSurface(s)?;
            b.SetStretch(CompositionStretch::Fill)?;
            let v = self.comp.CreateSpriteVisual()?;
            v.SetBrush(&b)?;
            v.SetSize(Vector2 { X: w, Y: h })?;
            v.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
            parent.Children()?.InsertAtTop(&v)
        };
        let _ = make();
    }

    fn thumb_surface(&mut self, key: String, w: u32, h: u32, make: impl FnOnce() -> Vec<u8>) -> Option<CompositionDrawingSurface> {
        if let Some(s) = self.thumbs.get(&key) {
            return Some(s.clone());
        }
        if self.thumbs.len() > 64 {
            self.thumbs.clear();
        }
        let s = self.gfx.surface_from_bgra(w, h, &make()).ok()?;
        self.thumbs.insert(key, s.clone());
        Some(s)
    }

    fn go(&mut self, t: u8, push: bool) {
        if push && t != self.tab {
            self.history.truncate(self.hpos + 1);
            self.history.push(t);
            self.hpos = self.history.len() - 1;
        }
        self.tab = t;
        self.scroll = 0.0;
        self.render();
    }

    fn page_matches(&self, idx: u8, name: &str) -> bool {
        let q = self.search.trim().to_lowercase();
        if q.is_empty() || name.to_lowercase().contains(&q) {
            return true;
        }
        if idx == pane::DONATE {
            return false;
        }
        self.page(idx).iter().any(|(h, rows)| h.is_some_and(|h| h.to_lowercase().contains(&q)) || rows.iter().any(|r| row_label(r).to_lowercase().contains(&q)))
    }

    fn region(&mut self, x: f32, y: f32, w: f32, h: f32, a: Action) {
        self.regions.push(Region { x, y, w, h, a, scroll: true });
    }

    fn region_fixed(&mut self, x: f32, y: f32, w: f32, h: f32, a: Action) {
        self.regions.push(Region { x, y, w, h, a, scroll: false });
    }

    fn spec(id: u8) -> (f32, f32, &'static str) {
        match id {
            4 => (32.0, 72.0, " dp"),
            5 => (0.0, 24.0, " dp"),
            6 => (100.0, 250.0, "%"),
            7 => (0.0, 60.0, " dp"),
            8 => (70.0, 260.0, " dp"),
            9 => (0.0, 60.0, " dp"),
            10 => (2.0, 10.0, ""),
            11 => (50.0, 200.0, "%"),
            12 => (80.0, 130.0, "%"),
            13 => (0.0, 40.0, " dp"),
            20..=23 => (5.0, 180.0, " mnt"),
            24..=27 => (0.0, 60.0, " mnt"),
            _ => (0.0, 100.0, "%"),
        }
    }

    fn commit_edit(&mut self) {
        let Some(f) = self.edit.take() else { return };
        let t = nacre_core::settings::ShortText::new(&self.edit_buf);
        prefs::update(|s| {
            match f {
                0 => s.greet_name = t,
                2 => s.focus_name = t,
                _ => s.greet_text = t,
            }
        });
        self.render();
    }

    fn page(&self, page: u8) -> Vec<(Option<&'static str>, Vec<RowDef>)> {
        let mut groups = self.page_rows(page);
        let s = prefs::get();
        let (part, cur, at) = match page {
            1 => (0u8, s.deck_screen, 2),
            2 => (2, s.notch_screen, 3),
            3 => (1, s.rail_screen, 2),
            8 => (3, s.widget_screen, 0),
            _ => return groups,
        };
        if page == 2 {
            let names = ["Kerja", "Belajar", "Baca", "Kustom"];
            let mut rows = vec![RowDef::Text(prefs::tr("Nama fokus kustom"), s.focus_name.as_str().to_string(), prefs::tr("Kustom").to_string(), 2)];
            for (i, n) in names.iter().enumerate() {
                rows.push(RowDef::Slider(prefs::tr(focus_label(n, false)), s.focus_mins[i], 20 + i as u8));
                rows.push(RowDef::Slider(prefs::tr(focus_label(n, true)), s.break_mins[i], 24 + i as u8));
            }
            groups.push((Some(prefs::tr("Sesi fokus")), rows));
            groups.push((Some(prefs::tr("Rapat")), vec![RowDef::Toggle(prefs::tr("Pengingat rapat dari Kalender Windows"), s.meeting_companion, Action::Meeting)]));
            if s.notch_idle == 0 {
                use nacre_core::notch::glance::{Decor, Layout};
                let mut rows = vec![
                    RowDef::Seg(prefs::tr("Tata letak"), vec![(prefs::tr("Bergantian"), Action::CapLayout(Layout::Rotate)), (prefs::tr("Berdampingan"), Action::CapLayout(Layout::Split))], usize::from(s.capsule_layout == Layout::Split)),
                    RowDef::Seg(
                        prefs::tr("Hiasan"),
                        vec![(prefs::tr("Tidak ada"), Action::CapDecor(Decor::None)), (prefs::tr("Titik aksen"), Action::CapDecor(Decor::Dot)), (prefs::tr("Kilau tepi"), Action::CapDecor(Decor::Edge))],
                        match s.capsule_decor {
                            Decor::None => 0,
                            Decor::Dot => 1,
                            Decor::Edge => 2,
                        },
                    ),
                ];
                if s.capsule_layout == Layout::Split && s.notch_scale < nacre_core::notch::glance::SPLIT_MIN_SCALE {
                    rows.push(RowDef::Pick(prefs::tr("Visor kecil: modul tampil satu per satu"), prefs::tr("Besarkan").to_string(), Action::CapGrow));
                }
                let on = s.capsule.on as usize;
                for (i, it) in s.capsule.order.iter().enumerate() {
                    rows.push(RowDef::Order(prefs::tr(it.title()), i < on, i as u8, i < on && i > 0, i + 1 < on));
                }
                let at = groups.iter().position(|g| g.0 == Some(prefs::tr("Saat Visor diam"))).map_or(groups.len(), |i| i + 1);
                groups.insert(at, (Some(prefs::tr("Modul Capsule")), rows));
            }
        }
        if let Some(row) = screen_row(part, cur) {
            if let Some(g) = groups.first_mut() {
                let at = at.min(g.1.len());
                g.1.insert(at, row);
            }
        }
        if part < 3 {
            use nacre_core::settings::Reveal;
            let cur = match part {
                0 => s.dock_reveal,
                1 => s.rail_reveal,
                _ => s.notch_reveal,
            };
            let row = RowDef::Seg(
                prefs::tr("Kepekaan"),
                Reveal::ALL.iter().map(|r| (prefs::tr(r.title()), Action::Reveal(part, *r))).collect(),
                Reveal::ALL.iter().position(|r| *r == cur).unwrap_or(0),
            );
            if let Some(g) = groups.first_mut() {
                g.1.push(row);
            }
        }
        groups
    }

    fn page_rows(&self, page: u8) -> Vec<(Option<&'static str>, Vec<RowDef>)> {
        let s = prefs::get();
        let behaviors = |dock: bool| -> Vec<(&'static str, Action)> {
            [(prefs::tr("Tetap"), Behavior::Fixed), (prefs::tr("Menimpa"), Behavior::Overlay), (prefs::tr("Pintar"), Behavior::Smart)]
                .into_iter()
                .map(|(t, b)| (t, if dock { Action::Dock(b) } else { Action::Notch(b) }))
                .collect()
        };
        let beh_idx = |b: Behavior| match b {
            Behavior::Fixed => 0,
            Behavior::Overlay => 1,
            Behavior::Smart => 2,
        };
        match page {
            0 => vec![
                (None, vec![RowDef::Seg(prefs::tr("Bahasa"), vec![("Indonesia", Action::Lang(Lang::Id)), ("English", Action::Lang(Lang::En)), ("Español", Action::Lang(Lang::Es))], match s.lang { Lang::Id => 0, Lang::En => 1, Lang::Es => 2 })]),
                (
                    Some(prefs::tr("Sistem")),
                    vec![
                        RowDef::Toggle(prefs::tr("Jalankan saat login Windows"), s.autostart, Action::Autostart),
                        RowDef::Toggle(prefs::tr("Sembunyikan taskbar Windows"), s.takeover, Action::Takeover),
                        RowDef::Toggle(prefs::tr("Sembunyikan ikon desktop saat ABRA berjalan"), s.hide_desktop_icons, Action::HideIcons),
                        RowDef::Toggle(prefs::tr("Selalu di atas jendela layar penuh"), s.above_fullscreen, Action::AboveFull),
                        RowDef::Toggle(prefs::tr("Pintasan cepat (Alt+` ganti jendela app)"), s.mac_shortcuts, Action::MacKeys),
                    ],
                ),
                (
                    Some(prefs::tr("Jendela")),
                    vec![
                        RowDef::Toggle(prefs::tr("Animasi jendela (minimize, tutup, buka)"), s.anim, Action::Anim),
                        RowDef::Toggle(prefs::tr("Bayangan halus di bawah jendela aktif"), s.win_shadow, Action::WinShadow),
                        RowDef::Toggle(prefs::tr("Tombol tutup, minimize, dan zoom ala Mac"), s.traffic_lights, Action::TrafficLights),
                        RowDef::Toggle(prefs::tr("Mode Game otomatis saat game layar penuh"), s.game_mode, Action::GameMode),
                        RowDef::Toggle(prefs::tr("Menu klik kanan desktop ala Mac"), s.desktop_menu, Action::DesktopMenu),
                        RowDef::Toggle(prefs::tr("Finder ABRA menggantikan File Explorer"), s.finder, Action::Finder),
                        RowDef::Toggle(prefs::tr("Quick Look: tekan Spasi di Finder atau Explorer untuk pratinjau"), s.quick_look, Action::QuickLook),
                    ],
                ),
                (
                    Some(prefs::tr("Kursor dan suara")),
                    vec![
                        RowDef::Toggle(prefs::tr("Kursor ala Mac"), s.mac_pointer, Action::MacPointer),
                        RowDef::Toggle(prefs::tr("Suara antarmuka (screenshot, sampah, pengisi daya, timer)"), s.ui_sounds, Action::UiSounds),
                        RowDef::Toggle(prefs::tr("Bunyi saat volume diubah"), s.volume_sound, Action::VolumeSound),
                        RowDef::Toggle(prefs::tr("Bunyi saat ABRA dibuka"), s.start_sound, Action::StartSound),
                    ],
                ),
                (
                    Some(prefs::tr("Tentang")),
                    {
                        use crate::updater::Phase;
                        let ver: &'static str = match s.lang {
                            Lang::Id => concat!("Versi ", env!("CARGO_PKG_VERSION")),
                            Lang::En => concat!("Version ", env!("CARGO_PKG_VERSION")),
                            Lang::Es => concat!("Versión ", env!("CARGO_PKG_VERSION")),
                        };
                        let button = match crate::updater::phase() {
                            Phase::Idle => prefs::tr("Periksa pembaruan").to_string(),
                            Phase::Checking => prefs::tr("Memeriksa\u{2026}").to_string(),
                            Phase::Latest => prefs::tr("Sudah terbaru").to_string(),
                            Phase::Available(r) if crate::updater::installed() => format!("{} {}", prefs::tr("Perbarui ke"), r.version),
                            Phase::Available(r) => format!("{} {}", prefs::tr("Unduh"), r.version),
                            Phase::Downloading(v) => format!("{} {v}\u{2026}", prefs::tr("Mengunduh")),
                            Phase::Failed(e) => format!("{} \u{00B7} {e}", prefs::tr("Coba lagi")),
                        };
                        vec![
                            RowDef::Pick(ver, button, Action::UpdateAct),
                            RowDef::Toggle(prefs::tr("Periksa pembaruan otomatis"), s.update_check, Action::UpdateCheck),
                            RowDef::Pick(prefs::tr("Catatan rilis"), prefs::tr("Buka").to_string(), Action::UpdateNotes),
                            RowDef::Pick(prefs::tr("Asisten Pengaturan"), prefs::tr("Buka").to_string(), Action::Setup),
                            RowDef::Pick(prefs::tr("Dibuat oleh kreativa.dev"), prefs::tr("Belikan aku kopi").to_string(), Action::Donate),
                        ]
                    },
                ),
            ],
            1 => vec![
                (
                    None,
                    vec![
                        RowDef::Toggle(prefs::tr("Aktifkan Deck"), s.dock_enabled, Action::DockOn),
                        RowDef::Seg(prefs::tr("Perilaku"), behaviors(true), beh_idx(s.dock)),
                        RowDef::Seg(prefs::tr("Efek minimize"), vec![(prefs::tr("Funnel"), Action::MinEffect(0)), (prefs::tr("Skala"), Action::MinEffect(1))], s.min_effect as usize),
                        RowDef::Toggle(prefs::tr("Ikon seragam (squircle)"), s.dock_plates, Action::DockPlates),
                        RowDef::Toggle(prefs::tr("Tumpukan Unduhan"), s.downloads_stack, Action::DownloadsStack),
                        RowDef::Toggle(prefs::tr("App terakhir dipakai"), s.recent_apps, Action::RecentApps),
                    ],
                ),
                (
                    Some(prefs::tr("Ukuran")),
                    vec![
                        RowDef::Slider(prefs::tr("Ukuran ikon"), s.dock_size, 4),
                        RowDef::Slider(prefs::tr("Jarak antar ikon"), s.dock_gap, 5),
                        RowDef::Slider(prefs::tr("Zoom saat hover"), s.dock_zoom, 6),
                        RowDef::Slider(prefs::tr("Jarak dari tepi bawah"), s.dock_margin, 7),
                        RowDef::Slider(prefs::tr("Kebulatan sudut"), s.dock_round, 2),
                    ],
                ),
            ],
            2 => vec![(
                None,
                vec![
                    RowDef::Toggle(prefs::tr("Aktifkan Visor"), s.notch_enabled, Action::NotchOn),
                    RowDef::Seg(prefs::tr("Bentuk"), vec![(prefs::tr("Visor"), Action::NotchShape(false)), (prefs::tr("Capsule"), Action::NotchShape(true))], if s.notch_island { 1 } else { 0 }),
                    RowDef::Seg(prefs::tr("Perilaku"), behaviors(false), beh_idx(s.notch)),
                    RowDef::Slider(prefs::tr("Ukuran Visor"), s.notch_scale, 12),
                    RowDef::Seg(
                        prefs::tr("Visualizer musik"),
                        nacre_core::theme::VisStyle::ALL.iter().map(|v| (prefs::tr(v.title()), Action::Visualizer(*v))).collect(),
                        nacre_core::theme::VisStyle::ALL.iter().position(|v| *v == s.visualizer).unwrap_or(0),
                    ),
                    RowDef::Slider(prefs::tr("Kebulatan sudut"), s.notch_round, 3),
                ]
                .into_iter()
                .chain(s.notch_island.then(|| RowDef::Slider(prefs::tr("Jarak dari tepi atas"), s.island_gap, 13)))
                .chain(std::iter::once(RowDef::Toggle(prefs::tr("Buka otomatis saat kursor di Visor"), s.notch_hover_open, Action::HoverOpen)))
                .collect(),
            ), (
                Some(prefs::tr("Notifikasi")),
                visor_notice_rows(&s, self.notices_allowed, self.rules),
            ), (
                Some(prefs::tr("Saat Visor diam")),
                {
                    let name = if s.greet_name.is_empty() { user_name() } else { s.greet_name.as_str().to_string() };
                    let hour = nacre_platform::time::local_now().hour;
                    let auto = nacre_core::notch::glance::greeting_text("", &name, hour, s.lang);
                    vec![
                        RowDef::Seg(
                            prefs::tr("Tampilkan"),
                            vec![(prefs::tr("Kosong"), Action::NotchIdle(1)), (prefs::tr("Sapaan & info"), Action::NotchIdle(0))],
                            (s.notch_idle == 0) as usize,
                        ),
                        RowDef::Text(prefs::tr("Nama panggilan"), s.greet_name.as_str().to_string(), user_name(), 0),
                        RowDef::Text(prefs::tr("Teks sapaan"), s.greet_text.as_str().to_string(), auto, 1),
                    ]
                },
            ), (
                Some(prefs::tr("Lirik")),
                vec![
                    RowDef::Toggle(prefs::tr("Tampilkan lirik di Visor"), s.lyrics_compact, Action::LyricsCompact),
                    RowDef::Toggle(prefs::tr("Cari lirik online (LRCLIB)"), s.lyrics_online, Action::LyricsOnline),
                    RowDef::Pick(prefs::tr("Folder lirik (.lrc)"), prefs::tr("Buka").to_string(), Action::LyricsDir),
                ],
            ), (
                Some(prefs::tr("Aktivitas")),
                vec![
                    RowDef::Toggle(prefs::tr("Tampilkan unduhan (Store, Steam, peramban)"), s.notch_downloads, Action::NotchDownloads),
                    RowDef::Toggle(prefs::tr("Kirim ke HP lewat QR (Wi-Fi yang sama)"), s.notch_send, Action::NotchSend),
                ],
            ), (
                Some(prefs::tr("Pengingat & perangkat")),
                vec![
                    RowDef::Toggle(prefs::tr("Pengingat tugas"), s.pill_reminders, Action::PillReminders),
                    RowDef::Toggle(prefs::tr("Shortcut Ctrl+Alt+N untuk menambah tugas"), s.todo_hotkey, Action::TodoHotkey),
                    RowDef::Toggle(prefs::tr("Perangkat Bluetooth & flashdisk tersambung"), s.pill_devices, Action::PillDevices),
                ],
            )],
            3 => {
                let cur = if s.menubar_material {
                    3
                } else if !s.menubar_glass {
                    0
                } else {
                    match s.menubar_style {
                        nacre_core::settings::BarStyle::Light => 1,
                        nacre_core::settings::BarStyle::Dark => 2,
                    }
                };
                vec![(
                    None,
                    vec![
                        RowDef::Toggle(prefs::tr("Aktifkan Rail"), s.menubar, Action::MenuBarOn),
                        RowDef::Seg(
                            prefs::tr("Perilaku"),
                            [(prefs::tr("Tetap"), Behavior::Fixed), (prefs::tr("Menimpa"), Behavior::Overlay), (prefs::tr("Pintar"), Behavior::Smart)]
                                .into_iter()
                                .map(|(t, b)| (t, Action::Rail(b)))
                                .collect(),
                            beh_idx(s.rail),
                        ),
                        RowDef::Seg(
                            prefs::tr("Latar Rail"),
                            vec![(prefs::tr("Transparan"), Action::BarStyle(0)), (prefs::tr("Terang"), Action::BarStyle(1)), (prefs::tr("Gelap"), Action::BarStyle(2)), (prefs::tr("Material"), Action::BarStyle(3))],
                            cur,
                        ),
                        RowDef::Toggle(prefs::tr("Jam 24 jam"), s.clock_24h, Action::Clock24),
                        RowDef::Seg(
                            prefs::tr("Persentase baterai"),
                            vec![(prefs::tr("Di dalam"), Action::BatteryPct(1)), (prefs::tr("Di luar"), Action::BatteryPct(2)), (prefs::tr("Sembunyi"), Action::BatteryPct(0))],
                            match s.battery_pct {
                                1 => 0,
                                2 => 1,
                                _ => 2,
                            },
                        ),
                    ],
                ), (
                    Some(prefs::tr("Logo Rail")),
                    {
                        let custom = crate::menulogo::path().is_some();
                        let mut rows = vec![RowDef::Pick(
                            prefs::tr("Logo Rail"),
                            prefs::tr(if custom { "Gambar sendiri" } else { "Lingkaran bawaan" }).to_string(),
                            Action::MenuLogoPick,
                        )];
                        if custom {
                            rows.push(RowDef::Pick(prefs::tr("Logo kustom"), prefs::tr("Kembalikan bawaan").to_string(), Action::MenuLogoReset));
                        }
                        rows
                    },
                )]
            }
            4 => {
                use nacre_core::settings::IconStyle;
                let theme_idx = match s.theme {
                    Theme::Auto => 0,
                    Theme::Light => 1,
                    Theme::Dark => 2,
                };
                let mat_idx = |m: Material| Material::ALL.iter().position(|x| *x == m).unwrap_or(0);
                let mat_opts = |dock: bool| vec![(prefs::tr("Blur"), Action::Material(dock, Material::Blur)), (prefs::tr("Crystal"), Action::Material(dock, Material::Glass)), (prefs::tr("Hitam buram"), Action::Material(dock, Material::Black))];
                let ist = match s.icon_style {
                    IconStyle::Default => 0,
                    IconStyle::Dark => 1,
                    IconStyle::Clear => 2,
                    IconStyle::Tinted => 3,
                };
                let accent_idx = if s.accent_rgb.is_some() { nacre_core::settings::ACCENTS.len() + 1 } else if s.accent == nacre_core::settings::ACCENT_MULTI { 0 } else { s.accent as usize + 1 };
                let mut theme = vec![
                    RowDef::Swatches(prefs::tr("Warna"), accent_idx),
                    RowDef::Thumbs(
                        prefs::tr("Gaya ikon & widget"),
                        vec![
                            (prefs::tr("Bawaan"), Thumb::Icon(IconStyle::Default), Action::IconStyle(0)),
                            (prefs::tr("Gelap"), Thumb::Icon(IconStyle::Dark), Action::IconStyle(1)),
                            (prefs::tr("Bening"), Thumb::Icon(IconStyle::Clear), Action::IconStyle(2)),
                            (prefs::tr("Berwarna"), Thumb::Icon(IconStyle::Tinted), Action::IconStyle(3)),
                        ],
                        ist,
                    ),
                ];
                if s.icon_style != IconStyle::Default {
                    let v = match s.icon_variant {
                        1 => 0,
                        2 => 1,
                        _ => 2,
                    };
                    theme.push(RowDef::Radios(vec![(prefs::tr("Terang"), Action::IconVariant(1)), (prefs::tr("Gelap"), Action::IconVariant(2)), (prefs::tr("Otomatis"), Action::IconVariant(0))], v));
                }
                if s.icon_style == IconStyle::Tinted {
                    theme.push(RowDef::Seg(
                        prefs::tr("Warna tint"),
                        vec![(prefs::tr("Biru"), Action::IconTint(0)), (prefs::tr("Ungu"), Action::IconTint(1)), (prefs::tr("Merah Muda"), Action::IconTint(2)), (prefs::tr("Oranye"), Action::IconTint(3)), (prefs::tr("Hijau"), Action::IconTint(4))],
                        s.icon_tint as usize,
                    ));
                }
                theme.push(RowDef::Toggle(prefs::tr("Paket ikon (folder iconpack)"), s.icon_pack, Action::IconPack));
                if s.icon_pack {
                    theme.push(RowDef::Pick(prefs::tr("Folder paket ikon"), prefs::tr("Buka folder").to_string(), Action::IconPackFolder));
                    theme.push(RowDef::Pick(prefs::tr("Cara memasang paket ikon"), prefs::tr("Buka").to_string(), Action::IconPackHelp));
                }
                let scale_idx = match s.ui_scale {
                    0..=112 => 0,
                    113..=137 => 1,
                    _ => 2,
                };
                let mut glass_rows = vec![
                    RowDef::Seg(prefs::tr("Material"), mat_opts(true), mat_idx(s.dock_material)),
                    RowDef::Seg(prefs::tr("Material Visor"), mat_opts(false), mat_idx(s.notch_material)),
                    RowDef::Slider(prefs::tr("Tingkat blur"), s.blur, 0),
                    RowDef::Slider(prefs::tr("Transparansi"), s.transparency, 1),
                ];
                {
                    let c = sys::conditions();
                    if !c.transparency {
                        glass_rows.insert(0, RowDef::Pick(prefs::tr("Efek transparansi Windows mati, Deck tampil solid"), prefs::tr("Nyalakan").to_string(), Action::WinColors));
                    } else if c.battery_saver {
                        glass_rows.insert(0, RowDef::Pick(prefs::tr("Penghemat baterai aktif, Deck tampil solid"), prefs::tr("Buka").to_string(), Action::WinPower));
                    }
                }
                vec![
                    (
                        None,
                        vec![RowDef::Seg(
                            prefs::tr("Preset"),
                            nacre_core::theme::Preset::ALL.iter().map(|p| (prefs::tr(p.title()), Action::Preset(*p))).collect(),
                            nacre_core::theme::Preset::ALL.iter().position(|p| *p == s.preset).unwrap_or(0),
                        )],
                    ),
                    (
                        None,
                        vec![RowDef::Seg(
                            prefs::tr("Skala Deck, Visor, Rail & Quick Panel"),
                            vec![("100%", Action::UiScale(100)), ("125%", Action::UiScale(125)), ("150%", Action::UiScale(150))],
                            scale_idx,
                        )],
                    ),
                    (
                        None,
                        vec![RowDef::Thumbs(
                            prefs::tr("Tampilan"),
                            vec![
                                (prefs::tr("Otomatis"), Thumb::Appear(0), Action::Theme(Theme::Auto)),
                                (prefs::tr("Terang"), Thumb::Appear(1), Action::Theme(Theme::Light)),
                                (prefs::tr("Gelap"), Thumb::Appear(2), Action::Theme(Theme::Dark)),
                            ],
                            theme_idx,
                        )],
                    ),
                    (Some(prefs::tr("Tema")), theme),
                    (Some(prefs::tr("Kaca")), glass_rows),
                    (Some(prefs::tr("Huruf dan gerak")), {
                        use nacre_core::theme::FontChoice;
                        let mut rows = vec![
                            RowDef::Seg(prefs::tr("Font"), FontChoice::ALL.iter().map(|f| (f.title(), Action::Font(*f))).collect(), FontChoice::ALL.iter().position(|f| *f == s.font).unwrap_or(0)),
                            RowDef::Toggle(prefs::tr("Kurangi gerakan"), s.reduce_motion, Action::ReduceMotion),
                        ];
                        if s.font != prefs::launch_font() {
                            rows.insert(1, RowDef::Pick(prefs::tr("Font baru berlaku setelah ABRA dibuka ulang"), prefs::tr("Buka ulang").to_string(), Action::Relaunch));
                        }
                        rows
                    }),
                    (Some(prefs::tr("Tema komunitas")), {
                        let mut rows: Vec<RowDef> = crate::themes::list()
                            .iter()
                            .enumerate()
                            .map(|(i, t)| {
                                let (detail, state) = match &t.status {
                                    crate::themes::Status::Valid => (if t.author.is_empty() { String::new() } else { format!("{} {}", prefs::tr("oleh"), t.author) }, 0u8),
                                    crate::themes::Status::Partial(n) => (format!("{n} {}", prefs::tr("kunci diabaikan")), 1),
                                    crate::themes::Status::Rejected(r) => (prefs::tr(r.reason()).to_string(), 2),
                                };
                                RowDef::Theme(t.name.clone(), detail, state, (state < 2).then_some(Action::ThemeUse(i as u8)))
                            })
                            .collect();
                        if let Some((name, why)) = crate::themes::notice() {
                            rows.insert(0, RowDef::Theme(name, prefs::tr(why.reason()).to_string(), 2, None));
                        }
                        if rows.is_empty() {
                            rows.push(RowDef::Pick(prefs::tr("Belum ada tema"), prefs::tr("Buka folder").to_string(), Action::ThemeFolder));
                        } else {
                            rows.push(RowDef::Pick(prefs::tr("Folder tema"), prefs::tr("Buka folder").to_string(), Action::ThemeFolder));
                        }
                        rows.push(RowDef::Pick(prefs::tr("Impor tema (.abratheme)"), prefs::tr("Pilih berkas").to_string(), Action::ThemeImport));
                        rows.push(RowDef::Pick(prefs::tr("Bagikan tampilanku sebagai tema"), prefs::tr("Ekspor").to_string(), Action::ThemeExport));
                        rows
                    }),
                ]
            }
            5 => vec![
                (
                    None,
                    vec![
                        RowDef::Toggle(prefs::tr("Aktifkan Scene"), s.stage, Action::StageOn),
                        RowDef::Toggle(prefs::tr("Ganti Alt+Tab dengan pengalih ABRA"), s.switcher, Action::SwitcherOn),
                        RowDef::Toggle(prefs::tr("Klik wallpaper menyimpan semua jendela"), s.stage_desktop_click, Action::StageFlag(1)),
                        RowDef::Toggle(prefs::tr("Judul jendela saat hover"), s.stage_titles, Action::StageFlag(3)),
                        RowDef::Toggle(prefs::tr("Jeda media app di latar"), s.stage_media, Action::StageFlag(2)),
                    ],
                ),
                (
                    Some(prefs::tr("Daftar jendela")),
                    vec![
                        RowDef::Seg(prefs::tr("Posisi daftar jendela"), vec![(prefs::tr("Kiri"), Action::StageRight(false)), (prefs::tr("Kanan"), Action::StageRight(true))], if s.stage_right { 1 } else { 0 }),
                        RowDef::Seg(
                            prefs::tr("Ikon desktop"),
                            vec![(prefs::tr("Sembunyi"), Action::StageIcons(0)), (prefs::tr("Otomatis"), Action::StageIcons(1)), (prefs::tr("Tampil"), Action::StageIcons(2))],
                            s.stage_icons as usize,
                        ),
                        RowDef::Slider(prefs::tr("Ukuran kartu"), s.stage_size, 8),
                        RowDef::Slider(prefs::tr("Jarak antar kartu"), s.stage_gap, 9),
                        RowDef::Slider(prefs::tr("Jumlah kartu"), s.stage_count, 10),
                        RowDef::Slider(prefs::tr("Kecepatan animasi"), s.stage_speed, 11),
                    ],
                ),
            ],
            6 => {
                let names = ["Kiri atas", "Kanan atas", "Kiri bawah", "Kanan bawah"];
                use nacre_core::settings::HotAction;
                let row = |(i, name): (usize, &&'static str)| {
                    let now = s.hot.get(i).copied().unwrap_or(HotAction::None);
                    RowDef::Seg(prefs::tr(name), HotAction::ALL.iter().map(|a| (prefs::tr(hot_label(*a)), Action::HotSet(i, *a))).collect(), HotAction::ALL.iter().position(|a| *a == now).unwrap_or(0))
                };
                vec![(None, names.iter().enumerate().map(row).collect())]
            }
            8 => vec![(
                None,
                vec![
                    RowDef::Seg(prefs::tr("Material widget"), vec![(prefs::tr("Original"), Action::WidgetStyle(0)), (prefs::tr("Crystal"), Action::WidgetStyle(1))], s.widget_style.min(1) as usize),
                    RowDef::Pick(prefs::tr("Widget desktop"), prefs::tr("Tambah widget").to_string(), Action::WidgetGallery),
                ],
            )],
            _ => vec![(None, vec![RowDef::Toggle(prefs::tr("Riwayat Papan Klip di Quick Search"), s.clipboard_history, Action::ClipHistory)])],
        }
    }

    fn hit(&self, x: f32, y: f32) -> Option<Action> {
        let d = self.dpi;
        let (vt, vb) = (pane::TOP * d, self.high * d);
        self.regions
            .iter()
            .rev()
            .find(|r| {
                let yy = if r.scroll {
                    if y < vt || y > vb {
                        return false;
                    }
                    y + self.scroll
                } else {
                    y
                };
                x >= r.x && x < r.x + r.w && yy >= r.y && yy < r.y + r.h
            })
            .map(|r| r.a)
    }

    fn slide(&self, id: u8, x: f32, sx: f32, sw: f32, save: bool) {
        let (min, max, _) = Self::spec(id);
        let v = (min + slider::value_at(x, sx, sw, false) * (max - min)).round() as u8;
        prefs::update_with(save, |s| {
            match id {
                0 => s.blur = v,
                1 => s.transparency = v,
                2 => s.dock_round = v,
                3 => s.notch_round = v,
                4 => s.dock_size = v,
                5 => s.dock_gap = v,
                6 => s.dock_zoom = v,
                8 => s.stage_size = v,
                9 => s.stage_gap = v,
                10 => s.stage_count = v,
                11 => s.stage_speed = v,
                12 => s.notch_scale = v,
                13 => s.island_gap = v,
                20..=23 => s.focus_mins[(id - 20) as usize] = v.clamp(5, 180),
                24..=27 => s.break_mins[(id - 24) as usize] = v.min(60),
                _ => s.dock_margin = v,
            }
        });
    }
}

fn hot_label(a: nacre_core::settings::HotAction) -> &'static str {
    use nacre_core::settings::HotAction::*;
    match a {
        None => "Tidak ada",
        Mission => "Overview",
        Launchpad => "Apps",
        Desktop => "Tampilkan Desktop",
        Stage => "Scene",
        Notifications => "Pusat Notifikasi",
        Lock => "Kunci Layar",
    }
}

fn xy(lp: LPARAM) -> (f32, f32) {
    ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32)
}

fn with_win<R>(f: impl FnOnce(&mut Win) -> R) -> Option<R> {
    WIN.with(|s| s.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(|w| f(w))))
}

fn perform(hwnd: HWND, act: Option<Action>) {
    unsafe {
        match act {
            Some(Action::EditText(f)) => {
                with_win(|w| {
                    if w.edit != Some(f) {
                        if w.edit.is_some() {
                            w.commit_edit();
                        }
                        let s = prefs::get();
                        w.edit_buf = match f {
                            0 => s.greet_name.as_str().to_string(),
                            2 => s.focus_name.as_str().to_string(),
                            _ => s.greet_text.as_str().to_string(),
                        };
                        w.edit = Some(f);
                        w.render();
                    }
                });
                let _ = SetForegroundWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            Some(Action::NotchIdle(v)) => prefs::update(|s| s.notch_idle = v),
            Some(Action::LyricsCompact) => prefs::update(|s| s.lyrics_compact = !s.lyrics_compact),
            Some(Action::NotchDownloads) => prefs::update(|s| s.notch_downloads = !s.notch_downloads),
            Some(Action::NotchSend) => prefs::update(|s| s.notch_send = !s.notch_send),
            Some(Action::LyricsOnline) => prefs::update(|s| s.lyrics_online = !s.lyrics_online),
            Some(Action::Donate) => nacre_platform::launch::open(DONATE_URL),
            Some(Action::UpdateCheck) => prefs::update(|s| s.update_check = !s.update_check),
            Some(Action::UpdateNotes) => crate::updater::open_release_notes(),
            Some(Action::Setup) => {
                if let Some(c) = with_win(|w| w.comp.clone()) {
                    crate::setup::open(&c);
                }
            }
            Some(Action::UpdateAct) => match crate::updater::phase() {
                crate::updater::Phase::Available(_) => crate::updater::install(),
                crate::updater::Phase::Downloading(_) => {}
                _ => crate::updater::check_now(),
            },
            Some(Action::PillReminders) => prefs::update(|s| s.pill_reminders = !s.pill_reminders),
            Some(Action::PillDevices) => prefs::update(|s| s.pill_devices = !s.pill_devices),
            Some(Action::VisorNotices(v)) => prefs::update(|s| s.visor_notices = v),
            Some(Action::VisorAppsReset) => {
                crate::notch::forget_rules();
                prefs::broadcast();
            }
            Some(Action::VisorPermit) => nacre_platform::launch::open(Access::Notices.page()),
            Some(Action::TodoHotkey) => prefs::update(|s| s.todo_hotkey = !s.todo_hotkey),
            Some(Action::MenuLogoPick) => {
                let _ = SetWindowPos(hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                let picked = nacre_platform::pick::open_file(prefs::tr("Pilih gambar"), &[(prefs::tr("Gambar logo"), "*.png;*.jpg;*.jpeg;*.bmp;*.ico;*.gif;*.webp;*.tif;*.tiff")]);
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                if let Some(p) = picked {
                    if crate::menulogo::set(&p) {
                        prefs::broadcast();
                    }
                }
            }
            Some(Action::UiScale(v)) => prefs::update(|s| s.ui_scale = v),
            Some(Action::WidgetStyle(v)) => prefs::update(|s| s.widget_style = v),
            Some(Action::BatteryPct(v)) => prefs::update(|s| s.battery_pct = v),
            Some(Action::WidgetGallery) => crate::widgets::open_gallery(),
            Some(Action::NotchShape(b)) => prefs::update(|s| s.notch_island = b),
            Some(Action::MenuLogoReset) => {
                crate::menulogo::reset();
                prefs::broadcast();
            }
            Some(Action::LyricsDir) => {
                let dir = crate::paths::config_dir().join("lyrics");
                let _ = std::fs::create_dir_all(&dir);
                nacre_platform::launch::open(&dir.to_string_lossy());
            }
            Some(Action::WinColors) => nacre_platform::launch::open("ms-settings:personalization-colors"),
            Some(Action::WinPower) => nacre_platform::launch::open("ms-settings:batterysaver"),
            Some(Action::Search) => {
                with_win(|w| {
                    w.search_focus = true;
                    w.render();
                });
                let _ = SetForegroundWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            Some(Action::Back) => {
                with_win(|w| {
                    if w.hpos > 0 {
                        w.hpos -= 1;
                        let t = w.history[w.hpos];
                        w.go(t, false);
                    }
                });
            }
            Some(Action::Forward) => {
                with_win(|w| {
                    if w.hpos + 1 < w.history.len() {
                        w.hpos += 1;
                        let t = w.history[w.hpos];
                        w.go(t, false);
                    }
                });
            }
            Some(Action::IconVariant(v)) => prefs::update(|s| s.icon_variant = v),
            Some(Action::MinEffect(v)) => prefs::update(|s| s.min_effect = v),
            Some(Action::Close) => {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE_SELF, WPARAM(0), LPARAM(0));
            }
            Some(Action::Takeover) => prefs::update(|s| s.takeover = !s.takeover),
            Some(Action::Dock(b)) => prefs::update(|s| s.dock = b),
            Some(Action::Notch(b)) => prefs::update(|s| s.notch = b),
            Some(Action::Rail(b)) => prefs::update(|s| s.rail = b),
            Some(Action::Preset(p)) => prefs::update(|s| nacre_core::theme::apply(s, p)),
            Some(Action::Visualizer(v)) => prefs::update(|s| s.visualizer = v),
            Some(Action::Font(f)) => prefs::update(|s| s.font = f),
            Some(Action::ReduceMotion) => prefs::update(|s| s.reduce_motion = !s.reduce_motion),
            Some(Action::Meeting) => prefs::update(|s| s.meeting_companion = !s.meeting_companion),
            Some(Action::Reveal(part, r)) => prefs::update(|s| match part {
                0 => s.dock_reveal = r,
                1 => s.rail_reveal = r,
                _ => s.notch_reveal = r,
            }),
            Some(Action::CapLayout(l)) => prefs::update(|s| s.capsule_layout = l),
            Some(Action::CapDecor(d)) => prefs::update(|s| s.capsule_decor = d),
            Some(Action::CapToggle(i)) => prefs::update(|s| s.capsule.toggle(i as usize)),
            Some(Action::CapMove(i, up)) => prefs::update(|s| s.capsule.shift(i as usize, up)),
            Some(Action::CapGrow) => prefs::update(|s| s.notch_scale = s.notch_scale.max(nacre_core::notch::glance::SPLIT_MIN_SCALE)),
            Some(Action::ThemeUse(i)) => crate::themes::apply(i as usize),
            Some(Action::ThemeFolder) => nacre_platform::launch::open(&crate::themes::dir().to_string_lossy()),
            Some(Action::ThemeImport) => {
                if let Some(path) = nacre_platform::pick::open_file(prefs::tr("Impor tema"), &[(prefs::tr("Tema ABRA"), "*.abratheme")]) {
                    crate::themes::import(std::path::Path::new(&path));
                    with_win(|w| w.render());
                }
            }
            Some(Action::ThemeExport) => {
                if let Some(path) = crate::themes::export() {
                    nacre_platform::launch::show("explorer.exe", &format!("/select,\"{}\"", path.display()));
                    with_win(|w| w.render());
                }
            }
            Some(Action::Relaunch) => crate::mainwin::relaunch(),
            Some(Action::Screen(part, v)) => prefs::update(|s| match part {
                0 => s.deck_screen = v,
                1 => s.rail_screen = v,
                2 => s.notch_screen = v,
                _ => s.widget_screen = v,
            }),
            Some(Action::Theme(t)) => prefs::update(|s| s.theme = t),
            Some(Action::Lang(l)) => prefs::update(|s| s.lang = l),
            Some(Action::WinShadow) => prefs::update(|s| s.win_shadow = !s.win_shadow),
            Some(Action::TrafficLights) => prefs::update(|s| s.traffic_lights = !s.traffic_lights),
            Some(Action::GameMode) => prefs::update(|s| s.game_mode = !s.game_mode),
            Some(Action::DesktopMenu) => prefs::update(|s| s.desktop_menu = !s.desktop_menu),
            Some(Action::Finder) => prefs::update(|s| s.finder = !s.finder),
            Some(Action::QuickLook) => prefs::update(|s| s.quick_look = !s.quick_look),
            Some(Action::MacPointer) => {
                prefs::update(|s| s.mac_pointer = !s.mac_pointer);
                crate::cursor::sync();
            }
            Some(Action::UiSounds) => {
                prefs::update(|s| s.ui_sounds = !s.ui_sounds);
                crate::sound::ui(nacre_core::chime::Chime::Pop);
            }
            Some(Action::VolumeSound) => {
                prefs::update(|s| s.volume_sound = !s.volume_sound);
                crate::sound::volume();
            }
            Some(Action::StartSound) => {
                prefs::update(|s| s.start_sound = !s.start_sound);
                crate::sound::hello();
            }
            Some(Action::HoverOpen) => prefs::update(|s| s.notch_hover_open = !s.notch_hover_open),
            Some(Action::MenuBarOn) => prefs::update(|s| s.menubar = !s.menubar),
            Some(Action::HotSet(i, a)) => prefs::update(|s| {
                if let Some(h) = s.hot.get_mut(i) {
                    *h = a;
                }
            }),
            Some(Action::Choose(k)) => {
                with_win(|w| w.choose(k as usize));
            }
            Some(Action::Tuck) => {
                with_win(|w| w.tuck());
            }
            Some(Action::Stretch) => {
                with_win(|w| w.stretch());
            }
            Some(Action::StageOn) => prefs::update(|s| s.stage = !s.stage),
            Some(Action::SwitcherOn) => prefs::update(|s| s.switcher = !s.switcher),
            Some(Action::StageFlag(k)) => prefs::update(|s| match k {
                1 => s.stage_desktop_click = !s.stage_desktop_click,
                2 => s.stage_media = !s.stage_media,
                _ => s.stage_titles = !s.stage_titles,
            }),
            Some(Action::StageRight(r)) => prefs::update(|s| s.stage_right = r),
            Some(Action::StageIcons(m)) => prefs::update(|s| s.stage_icons = m),
            Some(Action::MacKeys) => prefs::update(|s| s.mac_shortcuts = !s.mac_shortcuts),
            Some(Action::Accent(ACCENT_KEEP)) => {}
            Some(Action::Accent(i)) => prefs::update(|s| {
                s.accent = i;
                s.accent_rgb = None;
            }),
            Some(Action::IconStyle(m)) => prefs::update(|s| {
                s.icon_style = match m {
                    0 => nacre_core::settings::IconStyle::Default,
                    1 => nacre_core::settings::IconStyle::Dark,
                    2 => nacre_core::settings::IconStyle::Clear,
                    _ => nacre_core::settings::IconStyle::Tinted,
                }
            }),
            Some(Action::IconTint(i)) => prefs::update(|s| s.icon_tint = i),
            Some(Action::ClipHistory) => prefs::update(|s| s.clipboard_history = !s.clipboard_history),
            Some(Action::AboveFull) => prefs::update(|s| s.above_fullscreen = !s.above_fullscreen),
            Some(Action::DockPlates) => prefs::update(|s| s.dock_plates = !s.dock_plates),
            Some(Action::IconPack) => prefs::update(|s| s.icon_pack = !s.icon_pack),
            Some(Action::IconPackFolder) => crate::iconpacks::open_folder(),
            Some(Action::IconPackHelp) => crate::iconpacks::open_help(),
            Some(Action::DownloadsStack) => prefs::update(|s| s.downloads_stack = !s.downloads_stack),
            Some(Action::RecentApps) => prefs::update(|s| s.recent_apps = !s.recent_apps),
            Some(Action::HideIcons) => prefs::update(|s| s.hide_desktop_icons = !s.hide_desktop_icons),
            Some(Action::BarStyle(m)) => prefs::update(|s| match m {
                0 => {
                    s.menubar_glass = false;
                    s.menubar_material = false;
                }
                3 => {
                    s.menubar_glass = false;
                    s.menubar_material = true;
                }
                1 => {
                    s.menubar_material = false;
                    s.menubar_glass = true;
                    s.menubar_style = nacre_core::settings::BarStyle::Light;
                }
                _ => {
                    s.menubar_material = false;
                    s.menubar_glass = true;
                    s.menubar_style = nacre_core::settings::BarStyle::Dark;
                }
            }),
            Some(Action::Clock24) => prefs::update(|s| s.clock_24h = !s.clock_24h),
            Some(Action::DockOn) => prefs::update(|s| s.dock_enabled = !s.dock_enabled),
            Some(Action::NotchOn) => prefs::update(|s| s.notch_enabled = !s.notch_enabled),
            Some(Action::Anim) => prefs::update(|s| s.anim = !s.anim),
            Some(Action::Autostart) => prefs::update(|s| s.autostart = !s.autostart),
            Some(Action::Material(true, m)) => prefs::update(|s| s.dock_material = m),
            Some(Action::Material(false, m)) => prefs::update(|s| s.notch_material = m),
            Some(Action::Tab(t)) => {
                with_win(|w| w.go(t, true));
            }
            _ => {}
        }
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => {
            let mut r = windows::Win32::Foundation::RECT::default();
            let _ = GetWindowRect(hwnd, &mut r);
            let (px, py) = ((lp.0 as i16) as i32, ((lp.0 >> 16) as i16) as i32);
            let drag = with_win(|w| shell::draggable((px - r.left) as f32 / w.dpi, (py - r.top) as f32 / w.dpi)).unwrap_or(false);
            LRESULT(if drag { HTCAPTION } else { HTCLIENT } as isize)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp.0 >> 16) as i16) as f32;
            with_win(|w| {
                let d = w.dpi;
                w.drop_menu();
                w.sync();
                let (x, _) = nacre_platform::monitors::cursor();
                if ((x - w.popup.rect.0) as f32) < (pane::SIDE_X + pane::SIDE_W) * d {
                    w.side_scroll -= delta / 120.0 * 40.0 * d;
                    w.render();
                } else {
                    w.roll(-delta / 120.0 * 48.0 * d);
                }
            });
            LRESULT(0)
        }
        WM_TIMER if wp.0 == shell::T_ROLL => {
            with_win(|w| w.roll_over());
            LRESULT(0)
        }
        WM_MOVE => {
            with_win(|w| w.moved());
            LRESULT(0)
        }
        WM_ACTIVATE => {
            let key = (wp.0 & 0xFFFF) as u32 != WA_INACTIVE;
            with_win(|w| {
                if key {
                    w.board.recheck();
                    crate::iconpacks::look_again();
                }
                if w.key != key {
                    w.key = key;
                    w.render();
                }
            });
            LRESULT(0)
        }
        MENU_PICK => {
            let act = with_win(|w| w.chosen(wp.0)).flatten();
            perform(hwnd, act);
            LRESULT(0)
        }
        MENU_CLOSE => {
            with_win(|w| w.drop_menu());
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = xy(lp);
            if GetForegroundWindow() != hwnd {
                let _ = SetForegroundWindow(hwnd);
            }
            let started = with_win(|w| match w.hit(x, y) {
                Some(Action::Slider(id, sx, sw)) => {
                    w.dragging = Some((id, sx, sw));
                    w.slide(id, x, sx, sw, false);
                    w.render();
                    true
                }
                Some(_) => {
                    w.press = Some((x, y));
                    w.render();
                    false
                }
                None => false,
            })
            .unwrap_or(false);
            if started {
                let _ = SetCapture(hwnd);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            with_win(|w| {
                if let Some((id, sx, sw)) = w.dragging {
                    w.slide(id, x, sx, sw, false);
                    return;
                }
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                let over = shell::over_lights(x / w.dpi, y / w.dpi);
                if over != w.over_lights {
                    w.over_lights = over;
                    w.render();
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_win(|w| {
                if std::mem::replace(&mut w.over_lights, false) {
                    w.render();
                }
            });
            LRESULT(0)
        }
        WM_CHAR => {
            let ch = wp.0 as u32;
            with_win(|w| {
                if w.edit.is_some() {
                    if ch >= 32 && ch != 127 && w.edit_buf.chars().count() < 60 {
                        if let Some(c) = char::from_u32(ch) {
                            w.edit_buf.push(c);
                            w.render();
                        }
                    }
                    return;
                }
                if w.search_focus && ch >= 32 && ch != 127 {
                    if let Some(c) = char::from_u32(ch) {
                        w.search.push(c);
                        w.render();
                    }
                }
            });
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wp.0 as u16;
            if let Some(act) = shell::shortcut(vk) {
                with_win(|w| w.drop_menu());
                perform(hwnd, Some(act));
                return LRESULT(0);
            }
            with_win(|w| {
                if w.menu.as_ref().is_some_and(|m| m.is_open()) {
                    w.drop_menu();
                    return;
                }
                if w.edit.is_some() {
                    match vk {
                        0x08 => {
                            w.edit_buf.pop();
                            w.render();
                        }
                        0x1B => {
                            w.edit = None;
                            w.render();
                        }
                        0x0D => w.commit_edit(),
                        _ => {}
                    }
                    return;
                }
                if vk == VK_UP.0 || vk == VK_DOWN.0 {
                    if let Some(t) = pane::beside(&w.side_rows(), w.tab, vk == VK_DOWN.0) {
                        w.go(t, true);
                    }
                    return;
                }
                if !w.search_focus {
                    return;
                }
                match vk {
                    0x08 => {
                        w.search.pop();
                    }
                    0x1B => {
                        w.search.clear();
                        w.search_focus = false;
                    }
                    0x0D => {
                        if let Some((t, _)) = w.side_rows().into_iter().find(|r| r.0 != pane::DONATE) {
                            w.go(t, true);
                            return;
                        }
                    }
                    _ => return,
                }
                w.render();
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = xy(lp);
            let _ = ReleaseCapture();
            let act = with_win(|w| {
                let was_pressed = w.press.take().is_some();
                if let Some((id, sx, sw)) = w.dragging.take() {
                    w.slide(id, x, sx, sw, true);
                    w.render();
                    return None;
                }
                if was_pressed {
                    w.render();
                }
                w.hit(x, y)
            })
            .flatten();
            if !matches!(act, Some(Action::Search)) {
                with_win(|w| {
                    if w.search_focus {
                        w.search_focus = false;
                        w.render();
                    }
                });
            }
            if !matches!(act, Some(Action::EditText(_))) {
                with_win(|w| {
                    if w.edit.is_some() {
                        w.commit_edit();
                    }
                });
            }
            perform(hwnd, act);
            LRESULT(0)
        }
        WM_ACCESS => {
            with_win(|w| {
                let Some(now) = w.board.states.try_iter().last() else { return };
                let allowed = consent::ALL.iter().zip(now).any(|(a, c)| *a == Access::Notices && c == Consent::Allowed);
                if allowed != w.notices_allowed {
                    w.notices_allowed = allowed;
                    w.render();
                }
            });
            LRESULT(0)
        }
        WM_PREFS => {
            with_win(|w| {
                w.rules = crate::notch::has_rules();
                w.render();
            });
            let (themed, _) = (prefs::look(Role::Themed), ());
            with_win(|w| {
                let base = nacre_ui::glass::GlassParams::dark((10.0, 10.0), pane::SIDE_RADIUS * w.dpi);
                let _ = w.popup.panel.set_params(side_glass(prefs::apply(base, &themed)));
            });
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE_SELF, WPARAM(0), LPARAM(0));
            LRESULT(0)
        }
        WM_CLOSE_SELF => {
            prefs::unlisten(hwnd);
            let win = WIN.with(|s| s.borrow_mut().take());
            drop(win);
            let _ = DestroyWindow(hwnd);
            nacre_platform::sys::trim_later(5000);
            log::line("settings", "ditutup");
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
