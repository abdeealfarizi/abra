mod face;
pub use face::age_label;

use crate::page::Page;
use crate::popup::Popup;
use crate::prefs::{self, tr};
use crate::{menubar, motion, paths, widgets};
use nacre_core::display::Area;
use nacre_core::notch::alerts::{gives_up, POLL_MS};
use nacre_core::notices::{self as lay, Column, Notice, Rect, Row, Stack};
use nacre_core::widgets::Kind;
use nacre_platform::icons::{self, Bitmap};
use nacre_platform::notices::{feed, unix_now, Feed};
use nacre_platform::wins::banner;
use nacre_platform::{input, launch, monitors};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::{GlassPanel, GlassParams};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering::Relaxed};
use windows::core::w;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::{Compositor, ContainerVisual};
use windows_core::Result;
use windows_numerics::Vector3;

const WM_FEED: u32 = WM_APP + 180;
const WM_ICON: u32 = WM_APP + 181;
const WM_AWAY: u32 = WM_APP + 182;
const WM_TAKE: u32 = WM_APP + 183;
const WM_DONE: u32 = WM_APP + 184;
const WM_LOOK: u32 = WM_APP + 185;
const WM_MOUSELEAVE: u32 = 0x02A3;
const T_SHOW: usize = 1;
const T_TICK: usize = 2;
const T_GONE: usize = 3;
const T_SHUT: usize = 4;
const T_BANNER: usize = 5;
const T_POLL: usize = 6;
const SETTLE_MS: u32 = 120;
const BANNER_MS: u32 = 5000;
const WAIT_MS: u32 = 140;
const TICK_MS: u32 = 1000;
const LOOK_EVERY: u32 = 3;
const SLIDE_MS: u32 = 380;
const SHUT_MS: u32 = 240;
const LEAVE_MS: u32 = 220;
const MOVE_MS: u32 = 280;
const WHEEL_MS: u32 = 200;
const WHEEL_STEP: f32 = 78.0;
const MARGIN: f32 = 14.0;
const FOOT: f32 = 16.0;
const BLOCKED: u32 = u32::MAX;
const PERMIT_PAGE: &str = "ms-settings:privacy-notifications";
const APPS: &str = "shell:AppsFolder\\";
const FIRST_KINDS: [Kind; 3] = [Kind::Calendar, Kind::Clock, Kind::WorldClock];

static CTL: AtomicIsize = AtomicIsize::new(0);
static EDITING: AtomicBool = AtomicBool::new(false);
static LEFT: AtomicI32 = AtomicI32::new(i32::MAX);

struct View {
    row: Row,
    root: ContainerVisual,
    rect: Rect,
    _glass: Option<GlassPanel>,
    hands: Vec<widgets::Hand>,
    mark: String,
}

struct Center {
    ctl: HWND,
    comp: Compositor,
    gfx: Option<Gfx>,
    dpi: f32,
    area: Area,
    top: i32,
    popup: Option<Popup>,
    strip: Option<ContainerVisual>,
    feed: Option<Feed>,
    worker: Option<icons::Worker>,
    art: HashMap<String, Option<Bitmap>>,
    list: Vec<Notice>,
    seen: i64,
    kinds: Vec<Kind>,
    stacks: Vec<Stack>,
    wraps: HashMap<u32, Vec<String>>,
    column: Column,
    views: Vec<View>,
    open: Option<String>,
    hover: Option<Row>,
    down: Option<Row>,
    tracking: bool,
    scroll: f32,
    editing: bool,
    waiting: bool,
    closing: bool,
    leaving: Vec<u32>,
    ticks: u32,
    banner: Option<banner::Keeper>,
    polling: bool,
    polls: u8,
}

thread_local! {
    static CENTER: RefCell<Option<Center>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Center) -> R) -> Option<R> {
    CENTER.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

fn kinds_file() -> std::path::PathBuf {
    paths::config_dir().join("center.txt")
}

fn post(msg: u32, wp: usize) {
    let ctl = CTL.load(Relaxed);
    if ctl != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(ctl as *mut _)), msg, WPARAM(wp), LPARAM(0));
        }
    }
}

pub fn init(comp: &Compositor) -> Result<()> {
    let ctl = unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("AbraNoticesCtl");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(ctl_proc), hInstance: hi, lpszClassName: class, ..Default::default() });
        CreateWindowExW(WINDOW_EX_STYLE(0), class, w!("abra-notices"), WS_POPUP, 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi), None)?
    };
    CTL.store(ctl.0 as isize, Relaxed);
    let kinds = std::fs::read_to_string(kinds_file()).map_or_else(|_| FIRST_KINDS.to_vec(), |t| lay::from_text(&t));
    let center = Center {
        ctl,
        comp: comp.clone(),
        gfx: None,
        dpi: 1.0,
        area: Area::default(),
        top: 0,
        popup: None,
        strip: None,
        feed: None,
        worker: None,
        art: HashMap::new(),
        list: Vec::new(),
        seen: unix_now(),
        kinds,
        stacks: Vec::new(),
        wraps: HashMap::new(),
        column: Column::default(),
        views: Vec::new(),
        open: None,
        hover: None,
        down: None,
        tracking: false,
        scroll: 0.0,
        editing: false,
        waiting: false,
        closing: false,
        leaving: Vec::new(),
        ticks: 0,
        banner: None,
        polling: false,
        polls: 0,
    };
    CENTER.with(|c| *c.borrow_mut() = Some(center));
    prefs::listen(ctl);
    with(|c| c.keep_banner());
    Ok(())
}

pub fn toggle() {
    with(|c| {
        if c.popup.is_some() && !c.closing {
            c.close();
        } else if !c.waiting {
            c.begin();
        }
    });
}

pub fn take(kind: Kind) -> bool {
    let ours = EDITING.load(Relaxed);
    if ours {
        post(WM_TAKE, Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0));
    }
    ours
}

pub fn left_edge() -> i32 {
    LEFT.load(Relaxed)
}

pub fn over(x: i32, y: i32) -> bool {
    EDITING.load(Relaxed) && with(|c| c.popup.as_ref().is_some_and(|p| x >= p.rect.0 && x < p.rect.0 + p.rect.2 && y >= p.rect.1 && y < p.rect.1 + p.rect.3)).unwrap_or(false)
}

pub fn gallery_closed() {
    if EDITING.load(Relaxed) {
        post(WM_DONE, 0);
    }
}

pub fn check() {
    post(WM_LOOK, 0);
}

pub fn press(notice: Notice) {
    with(|c| c.feed().press(notice));
}

pub fn drop_ids(ids: Vec<u32>) {
    with(|c| c.feed().dismiss(ids));
}

pub fn reply() {
    with(|c| c.feed().reply());
}

pub fn shut_banner() {
    with(|c| c.feed().shut());
}

fn blocked() -> Notice {
    Notice {
        id: BLOCKED,
        app: String::new(),
        source: String::new(),
        title: tr("Notifikasi belum bisa dibaca").to_string(),
        body: tr("Klik untuk mengizinkan ABRA di Pengaturan Windows.").to_string(),
        at: unix_now(),
    }
}

impl Center {
    fn timer(&self, id: usize, ms: Option<u32>) {
        unsafe {
            match ms {
                Some(ms) => {
                    SetTimer(Some(self.ctl), id, ms, None);
                }
                None => {
                    let _ = KillTimer(Some(self.ctl), id);
                }
            }
        }
    }

    fn keep_banner(&mut self) {
        banner::under(menubar::control_anchor().map_or(0, |a| a.1));
        if !self.banner.as_ref().is_some_and(|b| b.alive()) {
            self.banner = None;
            self.banner = banner::keep(check);
        }
        if crate::notch::has_unread() {
            self.feed().look();
        }
        self.timer(T_BANNER, Some(BANNER_MS));
    }

    fn feed(&mut self) -> &Feed {
        self.feed.get_or_insert_with(|| feed(|| post(WM_FEED, 0)))
    }

    fn glimpse(&mut self) {
        if self.polling || !crate::notch::reads_notices() {
            return;
        }
        self.polling = true;
        self.polls = 0;
        self.feed().look();
        self.timer(T_POLL, Some(SETTLE_MS));
    }

    fn poll(&mut self) {
        if gives_up(self.polls, banner::answered()) {
            banner::give_back();
        }
        self.polls = self.polls.saturating_add(1);
        self.feed().look();
        self.polling = banner::showing().is_some();
        self.timer(T_POLL, self.polling.then_some(POLL_MS));
    }

    fn begin(&mut self) {
        self.finish_shut();
        if self.gfx.is_none() {
            self.gfx = Gfx::shared(&self.comp).ok();
        }
        let anchor = menubar::control_anchor().filter(|a| a.0 != i32::MAX);
        let mon = anchor.map_or_else(monitors::primary, |(x, y)| monitors::at(x, y - 1));
        self.area = mon.area;
        self.dpi = mon.scale() * prefs::ui_scale();
        self.top = anchor.map_or(mon.area.y, |a| a.1);
        self.feed().look();
        self.waiting = true;
        self.timer(T_SHOW, Some(WAIT_MS));
    }

    fn hear(&mut self) {
        let Some(report) = self.feed.as_ref().and_then(|f| f.reports.try_iter().last()) else { return };
        banner::permit(report.allowed);
        if report.allowed {
            crate::notch::on_notices(report.list.clone(), report.toast);
        }
        if self.popup.is_none() && !self.waiting {
            return;
        }
        let mut list = if report.allowed { report.list } else { vec![blocked()] };
        list.retain(|n| !self.leaving.contains(&n.id));
        let same = list.iter().map(|n| n.id).eq(self.list.iter().map(|n| n.id));
        if !same {
            self.list = list;
        }
        self.ask_icons();
        if self.waiting {
            self.show();
        } else if !same && self.leaving.is_empty() {
            self.rebuild();
        }
    }

    fn ask_icons(&mut self) {
        let px = (lay::ICON * self.dpi).round() as i32;
        let worker = self.worker.get_or_insert_with(|| icons::spawn_dressed_worker(px, crate::switcher::dress, || post(WM_ICON, 0)));
        for n in &self.list {
            if !n.source.is_empty() && !self.art.contains_key(&n.source) {
                self.art.insert(n.source.clone(), None);
                let _ = worker.requests.send(format!("{APPS}{}", n.source));
            }
        }
    }

    fn hang_icons(&mut self) {
        let Some(w) = &self.worker else { return };
        let mut fresh = false;
        while let Ok((path, bmp)) = w.results.try_recv() {
            fresh |= bmp.is_some();
            self.art.insert(path.trim_start_matches(APPS).to_string(), bmp);
        }
        if fresh && self.leaving.is_empty() {
            self.rebuild();
        }
    }

    fn show(&mut self) {
        self.timer(T_SHOW, None);
        self.waiting = false;
        (self.scroll, self.open, self.hover, self.down) = (0.0, None, None, None);
        let class = w!("AbraNotices");
        let Ok(popup) = Popup::new(&self.comp, class, Some(proc), WINDOW_EX_STYLE(0), GlassParams::dark((10.0, 10.0), 0.0)) else { return };
        self.popup = Some(popup);
        self.rebuild();
        if let (Some(p), Some(strip)) = (&self.popup, &self.strip) {
            p.show();
            let from = Vector3 { X: (lay::WIDE + lay::EDGE + MARGIN) * self.dpi, ..self.rest() };
            let _ = motion::vec3(&self.comp, strip, "Offset", from, self.rest(), SLIDE_MS);
        }
        self.watch();
        self.timer(T_TICK, Some(TICK_MS));
    }

    fn watch(&self) {
        let Some(p) = &self.popup else { return };
        let r = p.rect;
        input::begin_dismiss((r.0, r.1, r.0 + r.2, r.1 + r.3), self.ctl.0 as isize, WM_AWAY);
    }

    fn rest(&self) -> Vector3 {
        Vector3 { X: (MARGIN * self.dpi).round(), Y: ((lay::TOP - self.scroll) * self.dpi).round(), Z: 0.0 }
    }

    fn view_room(&self) -> f32 {
        (self.area.y + self.area.h - self.top) as f32 / self.dpi - lay::TOP - FOOT
    }

    fn arrange(&mut self) {
        let page = Page::new(1, 1, self.dpi);
        self.stacks = if self.editing { Vec::new() } else { lay::stacks(&self.list, self.seen) };
        self.wraps = self.list.iter().map(|n| (n.id, face::body_wraps(&page, &n.body))).collect();
        let lines = |i: usize| self.list.get(i).and_then(|n| self.wraps.get(&n.id)).map_or(0, Vec::len);
        self.column = lay::column(&self.stacks, self.open.as_deref(), lines, &self.kinds);
        self.scroll = lay::scroll(self.scroll, 0.0, self.column.height, self.view_room());
    }

    fn place(&mut self) {
        let d = self.dpi;
        let w = ((MARGIN + lay::WIDE + lay::EDGE) * d).round() as i32;
        let h = ((self.column.height.min(self.view_room()) + lay::TOP + FOOT) * d).round() as i32;
        let (x, y) = (self.area.x + self.area.w - w, self.top);
        LEFT.store(x, Relaxed);
        if let Some(p) = &mut self.popup {
            if p.rect != (x, y, w, h) {
                let _ = p.set_rect(x, y, w, h);
                let _ = p.panel.set_rect(0.0, 0.0, 0.0, 0.0);
                input::cover(0, (x, y, x + w, y + h));
            }
        }
    }

    fn key(&self, row: Row) -> (u8, u32) {
        let first = |s: usize| self.stacks.get(s).and_then(|s| s.items.first()).and_then(|i| self.list.get(*i)).map_or(0, |n| n.id);
        match row {
            Row::Card { item, .. } => (0, self.list.get(item).map_or(0, |n| n.id)),
            Row::Behind { stack, depth } => (depth as u8, first(stack)),
            Row::Heading => (10, 0),
            Row::Clear => (11, 0),
            Row::Name(s) => (12, first(s)),
            Row::Less(s) => (13, first(s)),
            Row::Drop(s) => (14, first(s)),
            Row::Widget(i) => (15, i as u32),
            Row::Edit => (16, 0),
        }
    }

    fn rebuild(&mut self) {
        if self.popup.is_none() || self.closing {
            return;
        }
        let was: HashMap<(u8, u32), Rect> = self.views.iter().map(|v| (self.key(v.row), v.rect)).collect();
        self.arrange();
        self.place();
        let Some(content) = self.popup.as_ref().map(|p| p.content.clone()) else { return };
        let build = || -> Result<(ContainerVisual, Vec<View>)> {
            let strip = self.comp.CreateContainerVisual()?;
            strip.SetOffset(self.rest())?;
            let views = self.column.rows.iter().filter_map(|p| self.view(&strip, p.row, p.rect).ok()).collect();
            let kids = content.Children()?;
            kids.RemoveAll()?;
            kids.InsertAtTop(&strip)?;
            Ok((strip, views))
        };
        let Ok((strip, views)) = build() else { return };
        (self.strip, self.views) = (Some(strip), views);
        if !was.is_empty() {
            for v in &self.views {
                self.settle(v, was.get(&self.key(v.row)));
            }
        }
    }

    fn settle(&self, v: &View, was: Option<&Rect>) {
        let at = |r: &Rect| Vector3 { X: (r.0 * self.dpi).round(), Y: (r.1 * self.dpi).round(), Z: 0.0 };
        match was {
            Some(old) if (old.1 - v.rect.1).abs() > 0.5 || (old.0 - v.rect.0).abs() > 0.5 => {
                let _ = motion::vec3(&self.comp, &v.root, "Offset", at(old), at(&v.rect), MOVE_MS);
            }
            None if !matches!(v.row, Row::Behind { .. }) => {
                let _ = motion::scalar(&self.comp, &v.root, "Opacity", 0.0, 1.0, MOVE_MS);
            }
            _ => {}
        }
    }

    fn repaint(&mut self, row: Row) {
        let Some(i) = self.views.iter().position(|v| v.row == row) else { return };
        let (Some(strip), Some(old)) = (self.strip.clone(), self.views.get(i)) else { return };
        let Ok(new) = self.view(&strip, row, old.rect) else { return };
        if let Ok(kids) = strip.Children() {
            let _ = kids.Remove(&old.root);
        }
        if let Some(slot) = self.views.get_mut(i) {
            *slot = new;
        }
    }

    fn point_at(&mut self, spot: Option<Row>) {
        let spot = spot.map(|r| match r {
            Row::Behind { stack, .. } => self.front(stack).unwrap_or(r),
            _ => r,
        });
        if self.hover != spot {
            let old = std::mem::replace(&mut self.hover, spot);
            for row in [old, spot].into_iter().flatten().filter(|r| !matches!(r, Row::Widget(_))) {
                self.repaint(row);
            }
        }
    }

    fn front(&self, stack: usize) -> Option<Row> {
        self.column.rows.iter().map(|p| p.row).find(|r| matches!(r, Row::Card { stack: s, .. } if *s == stack))
    }

    fn spot(&self, x: f32, y: f32) -> (Option<Row>, bool) {
        let (x, y) = (x / self.dpi - MARGIN, y / self.dpi - lay::TOP + self.scroll);
        let dotted = |r: &&lay::Placed| match r.row {
            Row::Card { .. } => self.hover == Some(r.row),
            Row::Widget(_) => self.editing,
            _ => false,
        };
        if let Some(p) = self.column.rows.iter().filter(dotted).find(|p| lay::on_dot(p.rect, x, y)) {
            return (Some(p.row), true);
        }
        let wide = self.column.rows.iter().find(|p| Some(p.row) == self.hover && matches!(p.row, Row::Clear | Row::Drop(_)));
        if let Some(p) = wide {
            let r = self.wiped(p.rect);
            if crate::page::inside(r, x, y) {
                return (Some(p.row), false);
            }
        }
        (lay::hit(&self.column, x, y), false)
    }

    fn wheel(&mut self, notches: f32) {
        let to = lay::scroll(self.scroll, -notches * WHEEL_STEP, self.column.height, self.view_room());
        if (to - self.scroll).abs() > 0.1 {
            self.scroll = to;
            if let Some(strip) = &self.strip {
                let _ = motion::glide(&self.comp, strip, "Offset.Y", self.rest().Y, WHEEL_MS);
            }
        }
    }

    fn ids(&self, stack: usize) -> Vec<u32> {
        let items = self.stacks.get(stack).map(|s| s.items.clone()).unwrap_or_default();
        items.iter().filter_map(|i| self.list.get(*i)).map(|n| n.id).collect()
    }

    fn click(&mut self, row: Row, dot: bool) {
        match row {
            Row::Card { stack, item } => {
                let Some(n) = self.list.get(item).cloned() else { return };
                let closed = self.stacks.get(stack).is_some_and(|s| s.items.len() > 1) && self.open.as_deref() != Some(n.source.as_str());
                if dot {
                    self.dismiss(if closed { self.ids(stack) } else { vec![n.id] });
                } else if n.id == BLOCKED {
                    self.close();
                    launch::open(PERMIT_PAGE);
                } else if closed {
                    self.open = Some(n.source);
                    self.rebuild();
                } else {
                    if let Some(f) = &self.feed {
                        f.dismiss(vec![n.id]);
                    }
                    self.list.retain(|m| m.id != n.id);
                    self.close();
                    launch::app(&n.source);
                }
            }
            Row::Behind { stack, .. } => {
                self.open = self.stacks.get(stack).map(|s| s.source.clone());
                self.rebuild();
            }
            Row::Clear => {
                let old = (0..self.stacks.len()).filter(|i| self.stacks.get(*i).is_some_and(|s| !s.fresh));
                self.dismiss(old.flat_map(|i| self.ids(i)).collect());
            }
            Row::Drop(stack) => self.dismiss(self.ids(stack)),
            Row::Less(_) => {
                self.open = None;
                self.rebuild();
            }
            Row::Widget(i) if self.editing => {
                if dot && i < self.kinds.len() {
                    self.kinds.remove(i);
                    self.save();
                }
            }
            Row::Widget(i) => {
                if let Some(kind) = self.kinds.get(i).copied() {
                    self.close();
                    widgets::open_app(kind);
                }
            }
            Row::Edit if self.editing => {
                widgets::close_gallery();
                self.done();
            }
            Row::Edit => {
                self.editing = true;
                EDITING.store(true, Relaxed);
                input::end_dismiss();
                self.scroll = 0.0;
                self.rebuild();
                widgets::open_gallery();
            }
            Row::Heading | Row::Name(_) => {}
        }
    }

    fn save(&mut self) {
        let _ = std::fs::write(kinds_file(), lay::to_text(&self.kinds));
        self.rebuild();
    }

    fn done(&mut self) {
        if !self.editing {
            return;
        }
        self.editing = false;
        EDITING.store(false, Relaxed);
        self.rebuild();
        if !self.closing {
            self.watch();
        }
    }

    fn dismiss(&mut self, ids: Vec<u32>) {
        if ids.is_empty() {
            return;
        }
        let away = (lay::WIDE + lay::EDGE) * self.dpi;
        for v in &self.views {
            let gone = match v.row {
                Row::Card { item, .. } => self.list.get(item).is_some_and(|n| ids.contains(&n.id)),
                Row::Behind { stack, .. } => self.ids(stack).iter().all(|i| ids.contains(i)),
                _ => false,
            };
            if gone {
                let from = Vector3 { X: (v.rect.0 * self.dpi).round(), Y: (v.rect.1 * self.dpi).round(), Z: 0.0 };
                let _ = motion::vec3(&self.comp, &v.root, "Offset", from, Vector3 { X: from.X + away, ..from }, LEAVE_MS);
                let _ = motion::scalar(&self.comp, &v.root, "Opacity", 1.0, 0.0, LEAVE_MS);
            }
        }
        self.hover = None;
        self.leaving.extend(ids);
        self.timer(T_GONE, Some(LEAVE_MS));
    }

    fn gone(&mut self) {
        self.timer(T_GONE, None);
        let ids = std::mem::take(&mut self.leaving);
        self.list.retain(|n| !ids.contains(&n.id));
        if let Some(f) = &self.feed {
            f.dismiss(ids);
        }
        self.rebuild();
    }

    fn tick(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks.is_multiple_of(LOOK_EVERY) {
            if let Some(f) = &self.feed {
                f.look();
            }
        }
        let stale = |v: &&View| match v.row {
            Row::Widget(i) => self.kinds.get(i).is_some_and(|k| widgets::mark(*k) != v.mark),
            _ => false,
        };
        let rows: Vec<Row> = self.views.iter().filter(stale).map(|v| v.row).collect();
        rows.into_iter().for_each(|r| self.repaint(r));
        self.views.iter().filter(|v| !v.hands.is_empty()).for_each(|v| widgets::turn(&v.hands));
    }

    fn close(&mut self) {
        if self.waiting {
            self.waiting = false;
            self.timer(T_SHOW, None);
        }
        if self.closing || self.popup.is_none() {
            return;
        }
        self.closing = true;
        input::end_dismiss();
        self.timer(T_TICK, None);
        self.timer(T_GONE, None);
        if self.editing {
            self.editing = false;
            EDITING.store(false, Relaxed);
            widgets::close_gallery();
        }
        if let Some(strip) = &self.strip {
            let to = Vector3 { X: (lay::WIDE + lay::EDGE + MARGIN) * self.dpi, ..self.rest() };
            let _ = motion::vec3(&self.comp, strip, "Offset", self.rest(), to, SHUT_MS);
        }
        self.timer(T_SHUT, Some(SHUT_MS));
    }

    fn finish_shut(&mut self) {
        self.timer(T_SHUT, None);
        if self.popup.is_none() {
            return;
        }
        let ids = std::mem::take(&mut self.leaving);
        if !ids.is_empty() {
            self.list.retain(|n| !ids.contains(&n.id));
            if let Some(f) = &self.feed {
                f.dismiss(ids);
            }
        }
        self.closing = false;
        LEFT.store(i32::MAX, Relaxed);
        self.seen = unix_now();
        self.views.clear();
        (self.strip, self.worker, self.tracking) = (None, None, false);
        self.art.clear();
        if let Some(p) = self.popup.take() {
            let hwnd = p.hwnd;
            drop(p);
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
        nacre_platform::sys::trim_later(5000);
    }
}

unsafe extern "system" fn ctl_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_FEED => with(|c| c.hear()),
        WM_LOOK => with(|c| c.glimpse()),
        WM_ICON => with(|c| c.hang_icons()),
        WM_AWAY => {
            let done = with(|c| c.close());
            crate::menubar::handed(crate::menubar::CLOCK, lp);
            done
        }
        WM_DONE => with(|c| c.done()),
        WM_TAKE => with(|c| {
            if let Some(kind) = Kind::ALL.get(wp.0) {
                c.kinds.push(*kind);
                c.save();
            }
        }),
        prefs::WM_PREFS => with(|c| c.rebuild()),
        WM_TIMER => with(|c| match wp.0 {
            T_SHOW => c.show(),
            T_TICK => c.tick(),
            T_GONE => c.gone(),
            T_SHUT => c.finish_shut(),
            T_BANNER => c.keep_banner(),
            T_POLL => c.poll(),
            _ => {}
        }),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    };
    LRESULT(0)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => with(|c| {
            if !c.tracking {
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                c.tracking = TrackMouseEvent(&mut t).is_ok();
            }
            if c.leaving.is_empty() && !c.closing {
                let spot = c.spot(at.0, at.1).0;
                c.point_at(spot);
            }
        }),
        WM_MOUSELEAVE => with(|c| {
            (c.tracking, c.down) = (false, None);
            c.point_at(None);
        }),
        WM_LBUTTONDOWN => with(|c| c.down = c.spot(at.0, at.1).0),
        WM_LBUTTONUP => with(|c| {
            let (row, dot) = c.spot(at.0, at.1);
            let down = c.down.take();
            if c.closing || !c.leaving.is_empty() {
                return;
            }
            match row {
                Some(r) if down == row => c.click(r, dot),
                None if down.is_none() && !c.editing => c.close(),
                _ => {}
            }
        }),
        WM_MOUSEWHEEL => with(|c| c.wheel(((wp.0 >> 16) as i16) as f32 / 120.0)),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    };
    LRESULT(0)
}
