use crate::lift::Lift;
use crate::popup::Popup;
use nacre_core::beak;
use nacre_core::menu as rules;
use nacre_core::palette::{self, Plan};
use nacre_core::symbols::Sym;
use nacre_platform::input;
use nacre_platform::text::{measure, render, snap, Style};
use nacre_platform::wins::{focus, tracker};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::{GlassParams, Tier};
use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::w;
use windows::UI::Color;
use windows::UI::Composition::{CompositionStretch, CompositionSurfaceBrush, Compositor, ContainerVisual, SpriteVisual};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_LWIN, VK_MENU, VK_RETURN, VK_RIGHT, VK_RWIN, VK_SHIFT, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::*;
const WM_MOUSELEAVE: u32 = 0x02A3;
use windows_core::Result;
use windows_numerics::{Vector2, Vector3};

pub const MENU_PICK: u32 = WM_APP + 12;
pub const MENU_CLOSE: u32 = WM_APP + 13;
const WM_NAV: u32 = WM_APP + 14;
const T_HIDE: usize = 77;
const T_SUB: usize = 78;
const SUB_DELAY_MS: u32 = 130;
const HOT_DARK: u8 = 235;
const SUB_OVERLAP: f32 = 3.0;

static TARGET: AtomicIsize = AtomicIsize::new(0);
static OVER: AtomicIsize = AtomicIsize::new(0);
static WATCH: std::sync::Once = std::sync::Once::new();
static KEYED: AtomicIsize = AtomicIsize::new(0);

#[derive(Clone)]
pub struct Item {
    pub id: usize,
    pub label: String,
    pub enabled: bool,
    pub separator: bool,
    pub accel: String,
    pub mark: bool,
    pub sym: Option<Sym>,
    pub toggle: Option<bool>,
    pub heading: bool,
    pub title: bool,
    pub lead: Option<(Sym, bool)>,
    pub trail: Vec<Sym>,
    pub keep_open: bool,
    pub sub: Vec<Item>,
    pub palette: Vec<(usize, Plan)>,
}

impl Item {
    pub fn action(id: usize, label: &str, enabled: bool) -> Item {
        Item { id, label: label.to_string(), enabled, separator: false, accel: String::new(), mark: false, sym: None, toggle: None, heading: false, title: false, lead: None, trail: Vec::new(), keep_open: false, sub: Vec::new(), palette: Vec::new() }
    }
    pub fn separator() -> Item {
        Item { separator: true, ..Item::action(0, "", false) }
    }
    pub fn heading(label: &str) -> Item {
        Item { heading: true, ..Item::action(0, label, false) }
    }
    pub fn palette(plans: Vec<(usize, Plan)>) -> Item {
        Item { palette: plans, ..Item::action(0, "", true) }
    }
    pub fn switch(id: usize, label: &str, on: bool) -> Item {
        Item { title: true, toggle: Some(on), keep_open: true, ..Item::action(id, label, true) }
    }
    pub fn with_lead(mut self, s: Sym, on: bool) -> Item {
        self.lead = Some((s, on));
        self
    }
    pub fn with_trail(mut self, s: Vec<Sym>) -> Item {
        self.trail = s;
        self
    }
    pub fn keep_open(mut self) -> Item {
        self.keep_open = true;
        self
    }
    pub fn with_sym(mut self, s: Option<Sym>) -> Item {
        self.sym = s;
        self
    }
    pub fn with_accel(mut self, a: &str) -> Item {
        self.accel = a.to_string();
        self
    }
    pub fn checked(mut self, on: bool) -> Item {
        self.mark = on;
        self
    }
    pub fn with_sub(mut self, sub: Vec<Item>) -> Item {
        self.enabled = !sub.is_empty();
        self.sub = sub;
        self
    }
    fn reachable(&self) -> bool {
        self.enabled && !self.separator && self.toggle.is_none() && self.palette.is_empty()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Card {
    pub radius: f32,
    pub pad: f32,
    pub min_w: f32,
}

#[derive(Clone)]
struct Kit {
    comp: Compositor,
    gfx: Gfx,
    dpi: f32,
    tier: Tier,
    card: Option<Card>,
    head: f32,
}

struct Tone {
    v: SpriteVisual,
    cold: (CompositionSurfaceBrush, f32),
    hot: (CompositionSurfaceBrush, f32),
}

struct Live {
    hwnd: HWND,
    lift: Option<HWND>,
    at: (i32, i32),
    kit: Kit,
    rows: Vec<(f32, f32, Item)>,
    size: (f32, f32),
    hover: Option<usize>,
    open: Option<usize>,
    cell: Option<(usize, usize)>,
    highlight: SpriteVisual,
    tones: Vec<Vec<Tone>>,
    pad: f32,
    hl_max: Option<f32>,
}

struct Sub {
    popup: Popup,
    lift: Option<Lift>,
    content: ContainerVisual,
    highlight: SpriteVisual,
    dpi: f32,
}

struct Sheet {
    rows: Vec<(f32, f32, Item)>,
    size: (f32, f32),
    tones: Vec<Vec<Tone>>,
    boxes: Vec<(ContainerVisual, f32)>,
    pad: f32,
    radius: f32,
}

enum Act {
    Pick(usize, bool),
    Close,
}

thread_local! {
    static LIVE: RefCell<Vec<Live>> = const { RefCell::new(Vec::new()) };
    static SUBS: RefCell<Vec<Sub>> = const { RefCell::new(Vec::new()) };
}

fn live<R>(f: impl FnOnce(&mut Vec<Live>) -> R) -> Option<R> {
    LIVE.with(|c| c.try_borrow_mut().ok().map(|mut all| f(&mut all)))
}

pub fn tint(src: &[u8], rgb: [u8; 3]) -> Vec<u8> {
    let mut out = src.to_vec();
    for px in out.chunks_exact_mut(4) {
        let a = px[3] as u32;
        px[0] = (rgb[2] as u32 * a / 255) as u8;
        px[1] = (rgb[1] as u32 * a / 255) as u8;
        px[2] = (rgb[0] as u32 * a / 255) as u8;
    }
    out
}

fn row_at(l: &Live, x: f32, y: f32) -> Option<usize> {
    if x < 0.0 || y < 0.0 || x >= l.size.0 || y >= l.size.1 {
        return None;
    }
    l.rows.iter().position(|(ry, rh, it)| y >= *ry && y < ry + rh && !it.separator && it.enabled)
}

fn cell_at(l: &Live, x: f32, y: f32) -> Option<(usize, usize)> {
    let row = row_at(l, x, y)?;
    let (top, _, it) = l.rows.get(row)?;
    let d = l.kit.dpi;
    Some((row, palette::hit(x / d, (y - top) / d, it.palette.len())?))
}

fn set_cell(l: &mut Live, to: Option<(usize, usize)>) {
    if l.cell == to {
        return;
    }
    for (cell, hot) in [(l.cell, false), (to, true)] {
        if let Some(t) = cell.and_then(|(r, c)| l.tones.get(r)?.get(c)) {
            let _ = t.v.SetBrush(if hot { &t.hot.0 } else { &t.cold.0 });
        }
    }
    l.cell = to;
}

fn set_hover(live: &mut Live, hit: Option<usize>) {
    let muted = hit.is_some() && hit == live.open && live.kit.card.is_none();
    if let Ok(k) = live.kit.comp.CreateColorBrushWithColor(highlight_color(live.kit.card.is_some() || muted)) {
        let _ = live.highlight.SetBrush(&k);
    }
    let paint = |row: Option<usize>, hot: bool| {
        for t in row.and_then(|i| live.tones.get(i)).into_iter().flatten() {
            let (brush, op) = if hot { &t.hot } else { &t.cold };
            let _ = t.v.SetBrush(brush);
            let _ = t.v.SetOpacity(*op);
        }
    };
    paint(live.hover, false);
    paint(hit, !muted);
    live.hover = hit;
    let Some((ry, rh, _)) = hit.and_then(|i| live.rows.get(i)) else {
        let _ = live.highlight.SetOpacity(0.0);
        return;
    };
    let size = Vector2 { X: live.size.0 - 2.0 * live.pad, Y: *rh };
    let _ = live.highlight.SetOffset(Vector3 { X: live.pad, Y: *ry, Z: 0.0 });
    let _ = live.highlight.SetSize(size);
    if let (Ok(g), Ok(clip)) = (live.kit.comp.CreateRoundedRectangleGeometry(), live.kit.comp.CreateGeometricClip()) {
        let r = match live.hl_max {
            Some(m) => (*rh / 2.0).min(m),
            None => (rules::RADIUS - rules::PAD) * live.kit.dpi,
        };
        let _ = g.SetSize(size);
        let _ = g.SetCornerRadius(Vector2 { X: r, Y: r });
        let _ = clip.SetGeometry(&g);
        let _ = live.highlight.SetClip(&clip);
    }
    let _ = live.highlight.SetOpacity(1.0);
}

fn close_from(all: &mut Vec<Live>, level: usize) {
    if all.len() > level {
        for l in all.drain(level..) {
            unsafe {
                let _ = KillTimer(Some(l.hwnd), T_SUB);
                let _ = ShowWindow(l.hwnd, SW_HIDE);
                if let Some(shade) = l.lift {
                    let _ = ShowWindow(shade, SW_HIDE);
                }
            }
        }
    }
    input::uncover_from(level);
    if let Some(parent) = level.checked_sub(1).and_then(|k| all.get_mut(k)) {
        if parent.open.take().is_some() {
            let hover = parent.hover;
            set_hover(parent, hover);
        }
    }
}

fn sync_sub(all: &mut Vec<Live>, k: usize) {
    let Some(l) = all.get(k) else { return };
    let want = l.hover.filter(|i| !l.rows[*i].2.sub.is_empty());
    if want == l.open {
        return;
    }
    close_from(all, k + 1);
    if let Some(i) = want {
        if let Err(e) = open_sub(all, k, i) {
            nacre_platform::log::line("menu", &format!("submenu gagal: {e}"));
        }
    }
}

fn open_sub(all: &mut Vec<Live>, k: usize, i: usize) -> Result<()> {
    let l = &all[k];
    let kit = Kit { card: None, head: 0.0, ..l.kit.clone() };
    let parent = (l.at.0, l.at.1, l.size.0.ceil() as i32, l.size.1.ceil() as i32);
    let row_top = l.at.1 as f32 + l.rows[i].0;
    let items = l.rows[i].2.sub.clone();
    let opened = SUBS.with(|c| -> Result<Live> {
        let mut subs = c.borrow_mut();
        if subs.get(k).is_some_and(|s| (s.dpi - kit.dpi).abs() > 0.01) {
            for s in subs.drain(k..) {
                unsafe {
                    let _ = DestroyWindow(s.popup.hwnd);
                }
            }
        }
        while subs.len() <= k {
            subs.push(Sub::new(&kit)?);
        }
        let s = &mut subs[k];
        s.popup.panel.set_tier(kit.tier)?;
        let sheet = compose(&kit, &s.content, items)?;
        let (w, h) = (sheet.size.0.ceil() as i32, sheet.size.1.ceil() as i32);
        let area = nacre_platform::monitors::at(parent.0 + parent.2 / 2, row_top as i32).area;
        let (x, y) = rules::flyout(parent, (row_top - sheet.pad).round() as i32, (w, h), (area.x + 4, area.y, area.w - 8, area.h - 4), (SUB_OVERLAP * kit.dpi) as i32);
        s.popup.set_rect(x, y, w, h)?;
        dress(&mut s.popup, &s.highlight, &kit, sheet.radius)?;
        s.popup.show();
        unsafe {
            let _ = SetWindowPos(s.popup.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        raise_shade(s.lift.as_mut(), &kit, s.popup.hwnd, (x, y, w, h), true);
        input::cover(k + 1, (x, y, x + w, y + h));
        let mut opened = sheet.into_live(s.popup.hwnd, (x, y), kit.clone(), s.highlight.clone());
        opened.lift = s.lift.as_ref().map(|l| l.hwnd);
        Ok(opened)
    })?;
    all[k].open = Some(i);
    set_hover(&mut all[k], Some(i));
    all.push(opened);
    Ok(())
}

fn choose(all: &mut Vec<Live>, k: usize, i: usize) -> Option<Act> {
    let l = all.get(k)?;
    let it = &l.rows.get(i)?.2;
    if it.sub.is_empty() {
        return Some(Act::Pick(it.id, it.keep_open || l.kit.card.is_some()));
    }
    set_hover(&mut all[k], Some(i));
    sync_sub(all, k);
    None
}

fn navigate(all: &mut Vec<Live>, vk: u16) -> Option<Act> {
    let k = all.iter().rposition(|l| l.hover.is_some()).unwrap_or(0);
    let l = all.get_mut(k)?;
    let usable: Vec<bool> = l.rows.iter().map(|r| r.2.reachable()).collect();
    match vk {
        v if v == VK_ESCAPE.0 => return Some(Act::Close),
        v if v == VK_UP.0 || v == VK_DOWN.0 => {
            let to = rules::step(&usable, l.hover, v == VK_DOWN.0);
            set_hover(l, to);
            unsafe {
                SetTimer(Some(l.hwnd), T_SUB, SUB_DELAY_MS, None);
            }
        }
        v if v == VK_LEFT.0 && k > 0 => close_from(all, k),
        v if v == VK_RIGHT.0 || v == VK_RETURN.0 => {
            let i = l.hover?;
            if l.rows[i].2.sub.is_empty() {
                return if v == VK_RETURN.0 { choose(all, k, i) } else { None };
            }
            sync_sub(all, k);
            if let Some(next) = all.get_mut(k + 1) {
                let usable: Vec<bool> = next.rows.iter().map(|r| r.2.reachable()).collect();
                let first = rules::step(&usable, None, true);
                set_hover(next, first);
            }
        }
        _ => {}
    }
    None
}

fn finish(act: Act) {
    let target = HWND(TARGET.load(Ordering::Relaxed) as *mut _);
    let (msg, id) = match act {
        Act::Pick(id, keep) => {
            if !keep {
                input::end_dismiss();
                let _ = live(|all| close_from(all, 0));
            }
            (MENU_PICK, id)
        }
        Act::Close => (MENU_CLOSE, 0),
    };
    unsafe {
        let _ = PostMessageW(Some(target), msg, WPARAM(id), LPARAM(0));
    }
}

fn on_window_event(event: u32, hwnd: isize) {
    if event != tracker::EV_FOREGROUND || hwnd == OVER.load(Ordering::Relaxed) || hwnd != focus::foreground() {
        return;
    }
    if KEYED.swap(0, Ordering::Relaxed) != 0 {
        finish(Act::Close);
    }
}

pub fn key(vk: u32, down: bool) -> bool {
    let menu = KEYED.load(Ordering::Relaxed);
    let vk = vk as u16;
    if menu == 0 || ![VK_ESCAPE, VK_RETURN, VK_UP, VK_DOWN, VK_LEFT, VK_RIGHT].iter().any(|k| k.0 == vk) {
        return false;
    }
    let hwnd = HWND(menu as *mut _);
    unsafe {
        let held = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0);
        if held || !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        if down {
            let _ = PostMessageW(Some(hwnd), WM_NAV, WPARAM(vk as usize), LPARAM(0));
        }
    }
    true
}

fn rounded(comp: &Compositor, r: (f32, f32, f32, f32), radius: f32, c: Color) -> Result<SpriteVisual> {
    let v = comp.CreateSpriteVisual()?;
    v.SetBrush(&comp.CreateColorBrushWithColor(c)?)?;
    v.SetSize(Vector2 { X: r.2, Y: r.3 })?;
    v.SetOffset(Vector3 { X: r.0, Y: r.1, Z: 0.0 })?;
    let g = comp.CreateRoundedRectangleGeometry()?;
    g.SetSize(Vector2 { X: r.2, Y: r.3 })?;
    g.SetCornerRadius(Vector2 { X: radius, Y: radius })?;
    let clip = comp.CreateGeometricClip()?;
    clip.SetGeometry(&g)?;
    v.SetClip(&clip)?;
    Ok(v)
}

fn xy(lp: LPARAM) -> (f32, f32) {
    ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32)
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            let (x, y) = xy(l);
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
            live(|all| {
                let Some(k) = all.iter().position(|l| l.hwnd == h) else { return };
                for parent in &mut all[..k] {
                    let _ = KillTimer(Some(parent.hwnd), T_SUB);
                    if parent.hover != parent.open {
                        set_hover(parent, parent.open);
                    }
                }
                let me = &mut all[k];
                let hit = row_at(me, x, y).filter(|i| me.rows[*i].2.reachable());
                if hit != me.hover {
                    set_hover(me, hit);
                    SetTimer(Some(h), T_SUB, SUB_DELAY_MS, None);
                }
                let cell = cell_at(me, x, y);
                set_cell(me, cell);
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            live(|all| {
                if let Some(me) = all.iter_mut().find(|l| l.hwnd == h) {
                    if me.hover != me.open {
                        set_hover(me, me.open);
                    }
                    set_cell(me, None);
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            let (x, y) = xy(l);
            let act = live(|all| {
                let k = all.iter().position(|l| l.hwnd == h)?;
                let i = row_at(&all[k], x, y)?;
                if !all[k].rows[i].2.palette.is_empty() {
                    let (_, c) = cell_at(&all[k], x, y)?;
                    return Some(Act::Pick(all[k].rows[i].2.palette.get(c)?.0, false));
                }
                choose(all, k, i)
            });
            if let Some(act) = act.flatten() {
                finish(act);
            }
            LRESULT(0)
        }
        WM_NAV => {
            if let Some(act) = live(|all| navigate(all, w.0 as u16)).flatten() {
                finish(act);
            }
            LRESULT(0)
        }
        WM_TIMER if w.0 == T_SUB => {
            let _ = KillTimer(Some(h), T_SUB);
            live(|all| {
                if let Some(k) = all.iter().position(|l| l.hwnd == h) {
                    sync_sub(all, k);
                }
            });
            LRESULT(0)
        }
        WM_TIMER if w.0 == T_HIDE => {
            let _ = KillTimer(Some(h), T_HIDE);
            let _ = ShowWindow(h, SW_HIDE);
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

fn stage(comp: &Compositor, popup: &Popup) -> Result<(ContainerVisual, SpriteVisual)> {
    let highlight = comp.CreateSpriteVisual()?;
    highlight.SetOpacity(0.0)?;
    let content = comp.CreateContainerVisual()?;
    popup.content.Children()?.InsertAtTop(&highlight)?;
    popup.content.Children()?.InsertAtTop(&content)?;
    Ok((content, highlight))
}

fn dress(popup: &mut Popup, highlight: &SpriteVisual, kit: &Kit, radius: f32) -> Result<()> {
    let look = crate::prefs::readable();
    popup.panel.set_params(crate::prefs::apply(GlassParams::dark((10.0, 10.0), radius), &look))?;
    popup.panel.set_radius(radius)?;
    highlight.SetOpacity(0.0)?;
    highlight.SetBrush(&kit.comp.CreateColorBrushWithColor(highlight_color(kit.card.is_some()))?)
}

fn raise_shade(shade: Option<&mut Lift>, kit: &Kit, over: HWND, body: (i32, i32, i32, i32), fade: bool) {
    let Some(shade) = shade else { return };
    if let Err(e) = shade.show(&kit.gfx, over, body, rules::RADIUS, kit.dpi, fade) {
        nacre_platform::log::line("menu", &format!("bayangan gagal: {e}"));
    }
}

fn hot_rgb() -> [u8; 3] {
    let accent = crate::prefs::accent();
    if crate::prefs::readable().dark { accent } else { rules::glow(accent) }
}

fn highlight_color(gray: bool) -> Color {
    if !gray {
        let [r, g, b] = hot_rgb();
        return Color { A: if crate::prefs::readable().dark { HOT_DARK } else { rules::GLOW }, R: r, G: g, B: b };
    }
    let dark = crate::prefs::readable().dark;
    let ink = ink_of(dark);
    Color { A: if dark { 38 } else { 26 }, R: ink[0], G: ink[1], B: ink[2] }
}

fn ink_of(dark: bool) -> [u8; 3] {
    if dark { [255, 255, 255] } else { [24, 24, 28] }
}

impl Sub {
    fn new(kit: &Kit) -> Result<Sub> {
        let popup = Popup::new(&kit.comp, w!("NacreMenu"), Some(proc), WINDOW_EX_STYLE(0), crate::prefs::glass((10.0, 10.0), 12.0 * kit.dpi, crate::prefs::Role::Dark))?;
        let (content, highlight) = stage(&kit.comp, &popup)?;
        Ok(Sub { popup, lift: Lift::new(&kit.comp).ok(), content, highlight, dpi: kit.dpi })
    }
}

impl Sheet {
    fn into_live(self, hwnd: HWND, at: (i32, i32), kit: Kit, highlight: SpriteVisual) -> Live {
        let hl_max = kit.card.map(|_| (self.radius - self.pad).max(6.0 * kit.dpi));
        Live { hwnd, lift: None, at, kit, rows: self.rows, size: self.size, hover: None, open: None, cell: None, highlight, tones: self.tones, pad: self.pad, hl_max }
    }
}

fn compose(kit: &Kit, content: &ContainerVisual, items: Vec<Item>) -> Result<Sheet> {
    let (comp, gfx, d, card) = (&kit.comp, &kit.gfx, kit.dpi, kit.card);
    let radius = card.map_or(rules::RADIUS, |c| c.radius) * d;
    let look = crate::prefs::readable();
    let ink = ink_of(look.dark);
    let hot_ink = if card.is_some() { ink } else { rules::ink_on(hot_rgb()) };
    let pad = card.map_or(rules::PAD, |c| c.pad) * d;
    let (row_h, sep_h, text_px) = (rules::ROW_H * d, rules::SEPARATOR_H * d, (rules::TEXT * d).round() as i32);
    let style = Style { px: text_px, weight: 400 };
    let head_px = (11.0 * d).round() as i32;
    let style_of = |it: &Item| Style { px: if it.heading { head_px } else { text_px }, weight: if it.title || it.heading { 700 } else { 400 } };
    let cols = rules::columns(items.iter().any(|i| i.mark), items.iter().any(|i| i.sym.is_some()));
    let shift = pad - rules::PAD * d;
    let lead_d = 26.0 * d;
    let sw = (32.0 * d, 19.0 * d);
    let (trail_px, arrow_px) = (14.0 * d, 11.0 * d);
    let label_x = |it: &Item| if it.lead.is_some() { pad + 8.0 * d + lead_d + 10.0 * d } else { shift + if it.sym.is_some() { cols.text } else { cols.bare } * d };
    let rich = items.iter().any(|i| i.lead.is_some() || i.toggle.is_some());
    let widest = items
        .iter()
        .filter(|i| !i.separator)
        .map(|i| {
            let mut r = label_x(i) + measure(&i.label, &style_of(i)).0 as f32;
            if !i.accel.is_empty() {
                r += measure(&i.accel, &style).0 as f32 + 28.0 * d;
            }
            if !i.sub.is_empty() {
                r += arrow_px + 20.0 * d;
            }
            if i.toggle.is_some() {
                r += sw.0 + 20.0 * d;
            }
            if !i.trail.is_empty() {
                r += i.trail.len() as f32 * (trail_px + 6.0 * d) + 14.0 * d;
            }
            r
        })
        .fold(80.0f32, f32::max);
    let tiled = items.iter().any(|i| !i.palette.is_empty());
    let least = if rich { 270.0 } else if tiled { palette::MENU_W } else { 170.0 };
    let w = (widest + pad + 12.0 * d).max(card.map_or(least, |c| c.min_w) * d);
    let mut rows = Vec::new();
    let mut cy = kit.head + pad;
    for it in items {
        let h = if it.separator {
            sep_h
        } else if it.title {
            34.0 * d
        } else if it.lead.is_some() {
            lead_d + 8.0 * d
        } else if !it.palette.is_empty() {
            palette::ROW_H * d
        } else if it.heading {
            if tiled { palette::HEAD_H * d } else { 26.0 * d }
        } else {
            row_h
        };
        rows.push((cy, h, it));
        cy += h;
    }
    let h = cy + pad;

    if let Ok(kids) = content.Children() {
        let _ = kids.RemoveAll();
    }
    let brush_of = |w: u32, h: u32, data: &[u8]| -> Result<CompositionSurfaceBrush> {
        let brush = comp.CreateSurfaceBrushWithSurface(&gfx.surface_from_bgra(w, h, data)?)?;
        brush.SetStretch(CompositionStretch::None)?;
        Ok(brush)
    };
    let tone = |w: u32, h: u32, draw: &dyn Fn([u8; 3]) -> Vec<u8>, inks: ([u8; 3], [u8; 3]), ops: (f32, f32)| -> Result<Tone> {
        let cold = brush_of(w, h, &draw(inks.0))?;
        let hot = if inks.0 == inks.1 { cold.clone() } else { brush_of(w, h, &draw(inks.1))? };
        let v = comp.CreateSpriteVisual()?;
        v.SetBrush(&cold)?;
        v.SetOpacity(ops.0)?;
        v.SetSize(Vector2 { X: w as f32, Y: h as f32 })?;
        Ok(Tone { v, cold: (cold, ops.0), hot: (hot, ops.1) })
    };
    let tex = |label: &str, st: &Style, ops: (f32, f32)| -> Result<Option<(Tone, f32, f32)>> {
        let (tw, th) = measure(label, st);
        let tw = tw + 2;
        let Some(bmp) = render(label, st, tw, th) else { return Ok(None) };
        let t = tone(bmp.w, bmp.h, &|rgb| tint(&bmp.bgra, rgb), (ink, hot_ink), ops)?;
        Ok(Some((t, tw as f32, th as f32)))
    };
    let symbol = |sym: Sym, n: u32, inks: ([u8; 3], [u8; 3]), ops: (f32, f32)| tone(n, n, &|rgb| nacre_core::symbols::render(sym, n, rgb), inks, ops);
    let gray = Color { A: if look.dark { 46 } else { 30 }, R: ink[0], G: ink[1], B: ink[2] };
    let mut boxes: Vec<(ContainerVisual, f32)> = Vec::new();
    let mut tones: Vec<Vec<Tone>> = Vec::new();
    for (ry, rh, it) in &rows {
        let rb = comp.CreateContainerVisual()?;
        content.Children()?.InsertAtTop(&rb)?;
        boxes.push((rb.clone(), ry + rh / 2.0));
        let mut mine: Vec<Tone> = Vec::new();
        let mut lay = |t: Tone, x: f32, y: f32| -> Result<()> {
            t.v.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
            rb.Children()?.InsertAtTop(&t.v)?;
            mine.push(t);
            Ok(())
        };
        if it.separator {
            let line = comp.CreateSpriteVisual()?;
            let inset = (shift + rules::SEPARATOR_INSET * d).round();
            line.SetSize(Vector2 { X: w - 2.0 * inset, Y: d.round().max(1.0) })?;
            line.SetOffset(Vector3 { X: inset, Y: (ry + 5.0 * d).round(), Z: 0.0 })?;
            line.SetBrush(&comp.CreateColorBrushWithColor(Color { A: if look.dark { 36 } else { 28 }, R: ink[0], G: ink[1], B: ink[2] })?)?;
            nacre_ui::gfx::crisp(&line)?;
            rb.Children()?.InsertAtTop(&line)?;
            tones.push(mine);
            continue;
        }
        if !it.palette.is_empty() {
            for (i, (_, plan)) in it.palette.iter().enumerate() {
                let (pw, ph, _) = palette::render(*plan, d, ink);
                let x = snap(shift + (palette::LEFT + i as f32 * palette::PITCH) * d);
                let y = snap(ry + (palette::MID - palette::ICON_H / 2.0) * d);
                lay(tone(pw, ph, &|rgb| palette::render(*plan, d, rgb).2, (ink, crate::prefs::accent()), (1.0, 1.0))?, x, y)?;
            }
            tones.push(mine);
            continue;
        }
        let op = if it.heading { 0.38 } else if it.enabled { 1.0 } else { 0.38 };
        if let Some((t, _, th)) = tex(&it.label, &style_of(it), (op, op))? {
            let dy = if it.heading && !tiled { 3.0 * d } else { 0.0 };
            lay(t, snap(label_x(it)), snap(ry + (rh - th) / 2.0 + dy))?;
        }
        for (sym, size, cx) in it.mark.then_some((Sym::Check, 12.0, cols.mark)).into_iter().chain(it.sym.map(|s| (s, 15.0, cols.icon))) {
            let n = (size * d).round();
            let op = if it.enabled { 0.95 } else { 0.38 };
            lay(symbol(sym, n as u32, (ink, hot_ink), (op, op))?, snap(shift + cx * d - n / 2.0), snap(ry + (rh - n) / 2.0))?;
        }
        if let Some((sym, on)) = it.lead {
            let (cx, cy) = (pad + 8.0 * d, ry + (rh - lead_d) / 2.0);
            let disc = rounded(comp, (cx, cy, lead_d, lead_d), lead_d / 2.0, if on { crate::prefs::accent_c(255) } else { gray })?;
            rb.Children()?.InsertAtTop(&disc)?;
            let n = (15.0 * d).round();
            let (rgb, op) = if on { ([255, 255, 255], 1.0) } else { (ink, 0.85) };
            lay(symbol(sym, n as u32, (rgb, rgb), (op, op))?, (cx + (lead_d - n) / 2.0).round(), (cy + (lead_d - n) / 2.0).round())?;
        }
        if let Some(on) = it.toggle {
            let (tx, ty) = (w - pad - 10.0 * d - sw.0, ry + (rh - sw.1) / 2.0);
            let off = Color { A: if look.dark { 70 } else { 50 }, ..gray };
            let track = rounded(comp, (tx, ty, sw.0, sw.1), sw.1 / 2.0, if on { crate::prefs::accent_c(255) } else { off })?;
            rb.Children()?.InsertAtTop(&track)?;
            let k = sw.1 - 4.0 * d;
            let kx = if on { tx + sw.0 - 2.0 * d - k } else { tx + 2.0 * d };
            let knob = rounded(comp, (kx, ty + 2.0 * d, k, k), k / 2.0, Color { A: 255, R: 255, G: 255, B: 255 })?;
            rb.Children()?.InsertAtTop(&knob)?;
        }
        let mut rx = w - pad - 12.0 * d;
        if !it.sub.is_empty() {
            let n = arrow_px.round();
            lay(symbol(Sym::ChevronRight, n as u32, (ink, hot_ink), (0.9, 1.0))?, (rx - n + 2.0 * d).round(), (ry + (rh - n) / 2.0).round())?;
        }
        for sym in it.trail.iter().rev() {
            let n = trail_px.round();
            rx -= n;
            lay(symbol(*sym, n as u32, (ink, hot_ink), (0.7, 0.7))?, rx.round(), (ry + (rh - n) / 2.0).round())?;
            rx -= 6.0 * d;
        }
        if !it.accel.is_empty() {
            let ops = if it.enabled { (0.42, if card.is_some() { 0.42 } else { 0.85 }) } else { (0.26, 0.26) };
            if let Some((t, aw, ah)) = tex(&it.accel, &style, ops)? {
                lay(t, snap(w - pad - 12.0 * d - aw), snap(ry + (rh - ah) / 2.0))?;
            }
        }
        tones.push(mine);
    }
    Ok(Sheet { rows, size: (w, h), tones, boxes, pad, radius })
}

pub struct Menu {
    target: HWND,
    popup: Popup,
    lift: Option<Lift>,
    content: ContainerVisual,
    highlight: SpriteVisual,
    dpi: f32,
    card: Option<Card>,
    keys: bool,
    closing: bool,
    pop_at: Vector3,
}

impl Menu {
    pub fn new(comp: &Compositor, dock_hwnd: HWND, dpi: f32, tier: Tier) -> Result<Menu> {
        let popup = Popup::new(comp, w!("NacreMenu"), Some(proc), WINDOW_EX_STYLE(0), crate::prefs::glass((10.0, 10.0), 12.0 * dpi, crate::prefs::Role::Dark))?;
        let _ = popup.panel.set_tier(tier);
        let (content, highlight) = stage(comp, &popup)?;
        WATCH.call_once(|| tracker::install_fx(on_window_event));
        Ok(Menu { target: dock_hwnd, popup, lift: Lift::new(comp).ok(), content, highlight, dpi, card: None, keys: true, closing: false, pop_at: Vector3 { X: 0.0, Y: 0.0, Z: 0.0 } })
    }

    pub fn without_keys(mut self) -> Menu {
        self.keys = false;
        self
    }

    fn retire(&self) {
        live(|all| {
            if all.first().is_some_and(|l| l.hwnd == self.popup.hwnd) {
                close_from(all, 1);
                all.clear();
            }
        });
        let _ = KEYED.compare_exchange(self.popup.hwnd.0 as isize, 0, Ordering::Relaxed, Ordering::Relaxed);
    }

    pub fn set_card(&mut self, card: Option<Card>) {
        self.card = card;
    }

    pub fn show_card(&mut self, comp: &Compositor, gfx: &Gfx, items: Vec<Item>, x: i32, top: i32, right_aligned: bool) -> Result<()> {
        self.show_impl(comp, gfx, items, x, top, false, right_aligned, false)
    }

    pub fn show_beak(&mut self, comp: &Compositor, gfx: &Gfx, items: Vec<Item>, x: i32, tip: i32) -> Result<()> {
        self.show_impl(comp, gfx, items, x, tip, false, false, true)
    }

    pub fn hide_animated(&mut self, comp: &Compositor) {
        if !self.popup.is_visible() || self.closing {
            return;
        }
        input::end_dismiss();
        self.retire();
        if crate::motion::pop_out(comp, self.popup.root(), self.pop_at, 0.55, crate::motion::CC_CLOSE_MS).is_ok() {
            self.closing = true;
            unsafe {
                SetTimer(Some(self.popup.hwnd), T_HIDE, crate::motion::CC_CLOSE_MS + 20, None);
            }
        } else {
            self.popup.hide();
        }
    }

    pub fn apply_look(&mut self, p: GlassParams) {
        let _ = self.popup.panel.set_params(p);
    }

    pub fn set_dpi(&mut self, dpi: f32) {
        self.dpi = dpi;
    }

    pub fn set_tier(&mut self, t: Tier) {
        let _ = self.popup.panel.set_tier(t);
    }

    pub fn show(&mut self, comp: &Compositor, gfx: &Gfx, items: Vec<Item>, x: i32, y: i32) -> Result<()> {
        self.show_impl(comp, gfx, items, x, y, true, false, false)
    }

    pub fn show_below(&mut self, comp: &Compositor, gfx: &Gfx, items: Vec<Item>, x: i32, top: i32) -> Result<()> {
        self.show_impl(comp, gfx, items, x, top, false, false, false)
    }

    #[allow(clippy::too_many_arguments)]
    fn show_impl(&mut self, comp: &Compositor, gfx: &Gfx, items: Vec<Item>, x: i32, y: i32, above: bool, right_aligned: bool, beaked: bool) -> Result<()> {
        TARGET.store(self.target.0 as isize, Ordering::Relaxed);
        let d = self.dpi;
        if self.closing {
            self.closing = false;
            unsafe {
                let _ = KillTimer(Some(self.popup.hwnd), T_HIDE);
            }
            self.popup.hide();
        }
        let refresh = self.popup.is_visible();
        let card = self.card;
        let kit = Kit { comp: comp.clone(), gfx: gfx.clone(), dpi: d, tier: self.popup.panel.tier(), card, head: if beaked { beak::head(d) } else { 0.0 } };
        let sheet = compose(&kit, &self.content, items)?;
        let (w, h) = sheet.size;
        let boxes = sheet.boxes.clone();
        let (wi, hi) = (w.ceil() as i32, h.ceil() as i32);
        let anchor = x;
        let x = if right_aligned { x - wi } else if beaked { x - (beak::INDENT * d).round() as i32 } else { x };
        let mon = nacre_platform::monitors::at(anchor, if above { y - 1 } else { y }).area;
        let px = mon.clamp_x(x, wi, 4);
        let py = if above { mon.clamp_y(y - hi, hi, 4) } else { y.clamp(mon.y, (mon.bottom() - hi - 4).max(mon.y)) };
        self.popup.set_rect(px, py, wi, hi)?;
        dress(&mut self.popup, &self.highlight, &kit, sheet.radius)?;
        let shape = beaked.then(|| {
            let (left, wide) = (px as f32, wi as f32);
            let room = sheet.radius + beak::HALF * d;
            let at = beak::place(anchor as f32, left, wide, sheet.radius, d).unwrap_or_else(|| (anchor as f32 - left).clamp(room, (wide - room).max(room)));
            beak::Shape { w: wide, h: hi as f32, radius: sheet.radius, beak: at, scale: d }
        });
        match &shape {
            Some(s) => self.popup.panel.set_outline(Some(&|inset| {
                let line = s.outline(inset);
                (line.start, line.curves())
            }))?,
            None => self.popup.panel.set_outline(None)?,
        }
        live(|all| {
            close_from(all, 1);
            let mut root = sheet.into_live(self.popup.hwnd, (px, py), kit.clone(), self.highlight.clone());
            root.lift = self.lift.as_ref().map(|l| l.hwnd);
            *all = vec![root];
        });
        OVER.store(focus::foreground(), Ordering::Relaxed);
        KEYED.store(if self.keys && card.is_none() { self.popup.hwnd.0 as isize } else { 0 }, Ordering::Relaxed);
        if refresh {
            let mut pt = windows::Win32::Foundation::POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut pt);
            }
            live(|all| {
                if let Some(me) = all.first_mut() {
                    let hit = row_at(me, (pt.x - px) as f32, (pt.y - py) as f32).filter(|i| me.rows[*i].2.reachable());
                    set_hover(me, hit);
                }
            });
        } else if card.is_some() {
            let ax = if right_aligned { wi as f32 - 24.0 * d } else { ((anchor - px) as f32 + 12.0 * d).clamp(0.0, wi as f32) };
            self.pop_at = Vector3 { X: ax, Y: 0.0, Z: 0.0 };
            self.popup.show();
            let _ = crate::motion::pop_in(comp, self.popup.root(), self.pop_at, 0.45, 1.025, 40, crate::motion::CC_OPEN_MS);
            for (i, (rb, cy)) in boxes.iter().enumerate() {
                let _ = crate::motion::pop_in(comp, rb, Vector3 { X: w / 2.0, Y: *cy, Z: 0.0 }, 0.7, 1.04, 80 + i as u32 * crate::motion::CC_STAGGER_MS, 360);
            }
        } else {
            self.popup.show();
            self.popup.fade_in(comp, !above);
        }
        if let (Some(s), Some(shade)) = (&shape, self.lift.as_mut()) {
            let _ = shade.show_beak(&kit.gfx, self.popup.hwnd, (px, py), s, !refresh);
        } else if card.is_none() {
            raise_shade(self.lift.as_mut(), &kit, self.popup.hwnd, (px, py, wi, hi), !refresh);
        }
        input::begin_dismiss((px, py + kit.head as i32, px + wi, py + hi), self.target.0 as isize, MENU_CLOSE);
        Ok(())
    }

    pub fn raise(&self) {
        unsafe {
            let _ = SetWindowPos(self.popup.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    pub fn hide(&self) {
        input::end_dismiss();
        self.retire();
        unsafe {
            let _ = KillTimer(Some(self.popup.hwnd), T_HIDE);
        }
        self.popup.hide();
        if let Some(shade) = &self.lift {
            shade.hide();
        }
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_visible() && !self.closing
    }
}
