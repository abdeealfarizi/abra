use super::bar::Bar;
use super::foot::Foot;
use super::ink::{extent, point, Ink};
use super::input::{Hold, Hover};
use super::io::{self, News};
use super::scope::Reach;
use super::shade::Shade;
use super::side::{self, Side};
use super::views::Stage;
use crate::dock::menu::{Menu, MENU_CLOSE, MENU_PICK};
use crate::prefs::{self, tr, Role};
use crate::spotlight::pics::Pics;
use nacre_core::finder::desk::Desk;
use nacre_core::finder::habits::Habits;
use nacre_core::finder::frame::{pull, Frame, Shape, Spot, Tool, BAR, HEIGHT, LEAST_H, LEAST_W, LIGHT_AT, LIGHT_PITCH, RADIUS, WIDTH};
use nacre_core::finder::list::{Widths, FIRST};
use nacre_core::finder::tones::Tones;
use nacre_core::finder::{trail, Area, View};
use nacre_core::lights::{self, Button};
use nacre_core::spotfield::Field;
use nacre_platform::fileops::Step;
use nacre_platform::files::Trouble;
use nacre_platform::folderwatch::Watch;
use nacre_platform::wins::{focus, guest, tracker};
use nacre_platform::{log, monitors};
use nacre_ui::glass::Tier;
use nacre_ui::host::{attach, Surface};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use windows::core::w;
use windows::UI::Composition::{CompositionRoundedRectangleGeometry, Compositor, ContainerVisual, SpriteVisual};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMNCRP_DISABLED, DWMWA_NCRENDERING_POLICY, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::Result;

pub const GLIDE_MS: u32 = 190;
pub const T_GLIDE: usize = 1;
pub const T_THUMB: usize = 2;
pub const T_NAME: usize = 3;
pub const T_TYPED: usize = 4;
pub const T_SEARCH: usize = 5;
pub const T_ROLL: usize = 6;
pub const T_SPRING: usize = 7;
const THUMB_MS: u32 = 850;
const WM_MOUSELEAVE: u32 = 0x02A3;
const CASCADE: i32 = 22;
const FADE: f32 = 62.0;
const DRIVE_CAME: usize = 0x8000;
const DRIVE_WENT: usize = 0x8004;

type Shared = Rc<RefCell<Win>>;

thread_local! {
    static ALL: RefCell<HashMap<isize, Shared>> = RefCell::new(HashMap::new());
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Focus {
    #[default]
    Body,
    Search,
    Name,
}

#[derive(Clone, Debug, PartialEq)]
pub enum After {
    Close,
    Minimize,
    Zoom,
    Window(String),
    Launch(String),
    Info(String),
    Eject(String),
    Drag(Vec<String>),
}

pub struct Layers {
    root: ContainerVisual,
    clip: CompositionRoundedRectangleGeometry,
    base: SpriteVisual,
    pub body: ContainerVisual,
    fade: SpriteVisual,
    pub cover: ContainerVisual,
    pub scope: ContainerVisual,
    pub foot: ContainerVisual,
    pub side: ContainerVisual,
    pub bar: ContainerVisual,
    lights: ContainerVisual,
    pub over: ContainerVisual,
    pub thumb: SpriteVisual,
    pub thumb_shape: CompositionRoundedRectangleGeometry,
}

pub struct Win {
    pub hwnd: HWND,
    pub comp: Compositor,
    _surface: Surface,
    pub ink: Ink,
    pub layers: Layers,
    shade: Option<Shade>,
    pub desk: Desk,
    pub frame: Frame,
    pub tones: Tones,
    pub key: bool,
    pub size: (f32, f32),
    pub side_on: bool,
    pub side_w: f32,
    pub path_on: bool,
    pub status_on: bool,
    pub hidden: bool,
    pub widths: Widths,
    pub bar: Bar,
    pub side: Side,
    pub stage: Stage,
    pub foot: Foot,
    pub reach: Reach,
    pub pics: Pics,
    pub fed: bool,
    pub hungry: bool,
    pub old_ats: Vec<f32>,
    pub focus: Focus,
    pub search: Field,
    pub naming: Option<(usize, Field)>,
    pub name_next: Option<String>,
    pub typed: String,
    pub hold: Hold,
    pub hover: Hover,
    pub hot_tool: Option<Tool>,
    pub drop_on: Option<String>,
    pub cut: Vec<String>,
    pub undo: Vec<Vec<Step>>,
    pub room: Option<(u64, u64)>,
    pub trouble: Option<&'static str>,
    pub bar_at: Option<(usize, Area, Area)>,
    pub after: Vec<After>,
    pub menu: Option<Menu>,
    pub menu_for: Vec<String>,
    asked: HashSet<String>,
    watches: HashMap<String, Option<Watch>>,
    pub ticket: u32,
    lights_drawn: String,
    faded: String,
    drives: Vec<nacre_platform::files::Drive>,
    kept: Habits,
    low: bool,
}

pub fn find(hwnd: HWND) -> Option<Shared> {
    ALL.with(|a| a.try_borrow().ok()?.get(&(hwnd.0 as isize)).cloned())
}

pub fn handles() -> Vec<HWND> {
    ALL.with(|a| a.try_borrow().map(|a| a.keys().map(|h| HWND(*h as *mut _)).collect()).unwrap_or_default())
}

pub fn with<R>(hwnd: HWND, f: impl FnOnce(&mut Win) -> R) -> Option<R> {
    let w = find(hwnd)?;
    let (out, after) = {
        let mut w = w.try_borrow_mut().ok()?;
        let out = f(&mut w);
        w.refresh();
        w.keep_habits();
        (out, std::mem::take(&mut w.after))
    };
    for a in after {
        settle(hwnd, a);
    }
    Some(out)
}

fn settle(hwnd: HWND, after: After) {
    unsafe {
        match after {
            After::Close => {
                let _ = DestroyWindow(hwnd);
            }
            After::Minimize => {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            }
            After::Zoom => {
                let _ = ShowWindow(hwnd, if IsZoomed(hwnd).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
            }
            After::Window(place) => super::open(Some(place)),
            After::Launch(path) => nacre_platform::launch::open(&path),
            After::Info(path) => {
                nacre_platform::launch::properties(&path);
            }
            After::Eject(drive) => {
                for h in handles() {
                    with(h, |w| w.leave(&drive));
                }
                nacre_platform::launch::eject(&drive);
            }
            After::Drag(all) => {
                let ghost = find(hwnd).and_then(|w| w.try_borrow().ok().and_then(|w| w.ghost()));
                nacre_platform::filedrag::carry(hwnd.0 as isize, &all, ghost);
                with(hwnd, |w| {
                    w.carried_away();
                    w.reload();
                });
            }
        }
    }
}

pub fn top_edge(view: View) -> f32 {
    if view == View::List { FIRST } else { BAR + 4.0 }
}

fn tones(key: bool) -> Tones {
    Tones::of(prefs::look(Role::Themed).dark, key, prefs::accent())
}

fn layers(ink: &Ink, root: &ContainerVisual) -> Result<Layers> {
    let base = ink.comp.CreateSpriteVisual()?;
    root.Children()?.InsertAtTop(&base)?;
    let clip = ink.comp.CreateRoundedRectangleGeometry()?;
    root.SetClip(&ink.comp.CreateGeometricClipWithGeometry(&clip)?)?;
    let cut = |v: ContainerVisual| -> Result<ContainerVisual> {
        v.SetClip(&ink.comp.CreateInsetClip()?)?;
        Ok(v)
    };
    let body = cut(ink.layer(root)?)?;
    let fade = ink.fade(root, [255; 3])?;
    let cover = cut(ink.layer(root)?)?;
    let scope = ink.layer(root)?;
    let foot = ink.layer(root)?;
    let side = ink.layer(root)?;
    let bar = ink.layer(root)?;
    let lights = ink.layer(root)?;
    let over = ink.layer(root)?;
    let thumb = ink.rect(root, Area::new(0.0, 0.0, 7.0, 7.0), 0.0, [0; 3], 0.5).ok_or_else(windows_core::Error::empty)?;
    thumb.SetOpacity(0.0)?;
    let thumb_shape = ink.comp.CreateRoundedRectangleGeometry()?;
    thumb.SetClip(&ink.comp.CreateGeometricClipWithGeometry(&thumb_shape)?)?;
    Ok(Layers { root: root.clone(), clip, base, body, fade, cover, scope, foot, side, bar, lights, over, thumb, thumb_shape })
}

fn place_for(count: usize) -> (RECT, f32) {
    let m = monitors::under_cursor();
    let d = m.scale();
    let work = m.work;
    let (w, h) = ((WIDTH * d) as i32, (HEIGHT * d) as i32);
    let (w, h) = (w.min(work.w - 40), h.min(work.h - 40));
    let step = (CASCADE as f32 * d) as i32 * (count % 8) as i32;
    let x = (work.x + (work.w - w) / 2 + step).min(work.x + work.w - w);
    let y = (work.y + (work.h - h) / 3 + step).min(work.y + work.h - h);
    (RECT { left: x, top: y, right: x + w, bottom: y + h }, d)
}

pub fn create(comp: &Compositor, place: &str, pick: Option<String>) -> Result<HWND> {
    let (r, d) = place_for(handles().len());
    let hwnd = unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("AbraFinder");
        RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW, class, w!("Finder"), WS_OVERLAPPEDWINDOW, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, Some(hi), None)?;
        let (off, square) = (DWMNCRP_DISABLED.0, DWMWCP_DONOTROUND.0);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_NCRENDERING_POLICY, &off as *const _ as *const _, 4);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &square as *const _ as *const _, 4);
        hwnd
    };
    match build(comp, hwnd, place, pick, d) {
        Ok(w) => {
            ALL.with(|a| a.borrow_mut().insert(hwnd.0 as isize, Rc::new(RefCell::new(w))));
            unsafe {
                let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOACTIVATE);
                with(hwnd, |w| w.resized());
                if std::env::var_os("NACRE_TEST_FINDER").is_some() {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                } else {
                    let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
                    focus::force_foreground(hwnd.0 as isize);
                }
            }
            super::drag::accept(hwnd);
            prefs::listen(hwnd);
            Ok(hwnd)
        }
        Err(e) => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            Err(e)
        }
    }
}

fn build(comp: &Compositor, hwnd: HWND, place: &str, pick: Option<String>, d: f32) -> Result<Win> {
    let surface = attach(comp, hwnd, (10.0, 10.0))?;
    let ink = Ink::new(comp, d)?;
    let layers = layers(&ink, &surface.root)?;
    let target = hwnd.0 as isize;
    let kept = prefs::get().finder_look;
    let mut desk = Desk::new(place, kept.view);
    guest::welcome(target, RADIUS * d);
    if let Some(p) = pick {
        desk.wish(vec![p]);
    }
    let mut w = Win {
        hwnd,
        comp: comp.clone(),
        _surface: surface,
        ink,
        layers,
        shade: Shade::new(comp).ok(),
        desk,
        frame: Frame::lay(WIDTH, HEIGHT, &Shape::default()),
        tones: tones(true),
        key: true,
        size: (WIDTH, HEIGHT),
        side_on: kept.side,
        side_w: kept.side_w as f32,
        path_on: kept.path,
        status_on: kept.status,
        hidden: kept.hidden,
        widths: Widths::default(),
        bar: Bar::default(),
        side: Side::default(),
        stage: Stage::default(),
        foot: Foot::default(),
        reach: Reach::default(),
        pics: Pics::new(move || io::post(target, io::WM_PICS)),
        fed: false,
        hungry: false,
        old_ats: Vec::new(),
        focus: Focus::Body,
        search: Field::default(),
        naming: None,
        name_next: None,
        typed: String::new(),
        hold: Hold::None,
        hover: Hover::default(),
        hot_tool: None,
        drop_on: None,
        cut: Vec::new(),
        undo: Vec::new(),
        room: None,
        trouble: None,
        bar_at: None,
        after: Vec::new(),
        menu: None,
        menu_for: Vec::new(),
        asked: HashSet::new(),
        watches: HashMap::new(),
        ticket: 0,
        lights_drawn: String::new(),
        faded: String::new(),
        drives: Vec::new(),
        kept,
        low: false,
    };
    w.side.rows = side::rows(&[]);
    io::drives(target);
    w.landed();
    Ok(w)
}

impl Win {
    pub fn id(&self) -> isize {
        self.hwnd.0 as isize
    }

    fn keep_habits(&mut self) {
        if self.hold != Hold::None {
            return;
        }
        let now = Habits { view: self.desk.view(), side_w: self.side_w.round() as u16, side: self.side_on, path: self.path_on, status: self.status_on, hidden: self.hidden };
        if now != self.kept {
            self.kept = now;
            prefs::remember(|s| s.finder_look = now);
        }
    }

    fn sank(&mut self) {
        let low = unsafe { IsIconic(self.hwnd).as_bool() };
        let event = match (self.low, low) {
            (false, true) => tracker::EV_MINIMIZE_START,
            (true, false) => tracker::EV_MINIMIZE_END,
            _ => tracker::EV_LOCATION,
        };
        self.low = low;
        super::tell(event, self.hwnd);
    }

    pub fn landed(&mut self) {
        self.ticket = self.ticket.wrapping_add(1);
        self.asked.clear();
        self.trouble = None;
        self.stage.reset();
        self.room = None;
        io::room(self.id(), self.desk.place().to_string());
        self.fetch();
        let name = super::bar::name_of(self.desk.place());
        unsafe {
            let _ = SetWindowTextW(self.hwnd, &windows::core::HSTRING::from(name));
        }
    }

    pub fn fetch(&mut self) {
        for p in self.desk.wanted() {
            if self.asked.insert(p.clone()) {
                io::read(self.id(), self.ticket, p, self.hidden);
            }
        }
        let want = self.desk.watched();
        self.watches.retain(|p, _| want.contains(p));
        let target = self.id();
        for p in want.into_iter().filter(|p| !trail::is_virtual(p)) {
            self.watches.entry(p.clone()).or_insert_with(|| Watch::new(&p, move || io::post(target, io::WM_STIR)));
        }
    }

    pub fn reload(&mut self) {
        for p in self.desk.watched() {
            self.asked.insert(p.clone());
            io::read(self.id(), self.ticket, p, self.hidden);
        }
        io::room(self.id(), self.desk.place().to_string());
    }

    fn news(&mut self) {
        for n in io::take(self.id()) {
            match n {
                News::Folder { ticket, place, all } if ticket == self.ticket => {
                    self.asked.remove(&place);
                    match all {
                        Ok(all) => {
                            self.desk.arrive(&place, all);
                            self.trouble = None;
                        }
                        Err(t) => {
                            self.desk.lose(&place);
                            if place == self.desk.place() {
                                self.trouble = Some(match t {
                                    Trouble::Gone => tr("Folder ini sudah tidak ada."),
                                    Trouble::Denied => tr("Kamu tidak punya izin untuk membuka folder ini."),
                                    Trouble::Other => tr("Folder ini tidak bisa dibuka."),
                                });
                            }
                        }
                    }
                    self.name_arrived();
                }
                News::Found { ticket, hits } if ticket == self.ticket && !self.search.is_empty() => {
                    self.desk.found(Some(hits));
                }
                News::Done { report, undoable } => self.done(report, undoable),
                News::Room(place, room) if place == self.desk.place() => self.room = room,
                News::Drives(all) => {
                    self.drives = all;
                    self.side.rows = side::rows(&self.drives);
                }
                _ => {}
            }
        }
    }

    pub fn resized(&mut self) {
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        let (w, h) = ((r.right - r.left).max(1) as f32, (r.bottom - r.top).max(1) as f32);
        self.size = (w / self.ink.d, h / self.ink.d);
        let l = &self.layers;
        let size = extent(w, h);
        let _ = l.root.SetSize(size);
        let _ = l.base.SetSize(size);
        let _ = l.clip.SetSize(size);
        let r = RADIUS * self.ink.d;
        let _ = l.clip.SetCornerRadius(extent(r, r));
    }

    pub fn follow(&mut self) {
        let hidden = unsafe { IsIconic(self.hwnd).as_bool() || IsZoomed(self.hwnd).as_bool() || !IsWindowVisible(self.hwnd).as_bool() };
        let Some(s) = self.shade.as_mut() else { return };
        if hidden {
            s.hide();
            return;
        }
        let _ = s.paint(&self.ink.gfx, self.key, self.ink.d);
        let mut r = RECT::default();
        unsafe {
            if GetWindowRect(self.hwnd, &mut r).is_ok() {
                s.follow(self.hwnd, &r);
            }
        }
    }

    pub fn refresh(&mut self) {
        self.fetch();
        let title = self.ink.width(&super::bar::name_of(self.desk.place()), 15.0, 600);
        let shape = Shape { side: self.side_on.then_some(self.side_w), title, searching: self.focus == Focus::Search || !self.search.is_empty(), path: self.path_on, status: self.status_on, scope: !self.search.is_empty() };
        self.frame = Frame::lay(self.size.0, self.size.1, &shape);
        let look = format!("{:?}{:?}{}{:?}", self.frame.body, self.tones.base, self.ink.d, self.desk.view());
        if self.faded != look {
            self.faded = look;
            self.place_layers();
        }
        self.draw_side();
        self.draw_body();
        self.draw_scope();
        self.draw_bar();
        self.draw_foot();
        self.draw_lights();
        self.fed = false;
        let first = self.desk.chosen().first().filter(|e| !trail::is_virtual(&e.path)).map(|e| e.path.clone());
        super::quick::note(self.id(), self.focus == Focus::Body, first);
    }

    fn place_layers(&mut self) {
        let (l, ink, t) = (&self.layers, &self.ink, &self.tones);
        let b = self.frame.body;
        let _ = ink.place(&l.body, b);
        let _ = ink.place(&l.cover, b);
        if let Ok(brush) = ink.comp.CreateColorBrushWithColor(super::ink::colour(t.base, 1.0)) {
            let _ = l.base.SetBrush(&brush);
        }
        if let Ok(fresh) = ink.fade_brush(t.base) {
            let _ = l.fade.SetBrush(&fresh);
        }
        let _ = l.fade.SetOffset(point(ink.px(b.x), 0.0));
        let _ = l.fade.SetSize(extent(ink.px(b.right()) - ink.px(b.x), ink.px(FADE)));
        let rgb = if t.dark { [255; 3] } else { [0; 3] };
        if let Ok(brush) = ink.comp.CreateColorBrushWithColor(super::ink::colour(rgb, 0.5)) {
            let _ = l.thumb.SetBrush(&brush);
        }
        let r = 3.5 * ink.d;
        let _ = l.thumb_shape.SetCornerRadius(extent(r, r));
    }

    fn draw_lights(&mut self) {
        let over = matches!(self.hover.spot, Some(Spot::Light(_)));
        let down = match self.hold {
            Hold::Light(i) if self.hover.spot == Some(Spot::Light(i)) => Some(i),
            _ => None,
        };
        let look = format!("{}{over}{down:?}{}{}", self.key, self.tones.dark, self.ink.d);
        if self.lights_drawn == look {
            return;
        }
        self.lights_drawn = look;
        let layer = self.layers.lights.clone();
        if let Ok(kids) = layer.Children() {
            let _ = kids.RemoveAll();
        }
        let d = self.ink.d;
        let grey = (!self.key && !over).then_some(self.tones.light_off);
        for (i, b) in Button::ALL.into_iter().enumerate() {
            let pressed = down == Some(i);
            let key = format!("dot{i}{over}{pressed}{grey:?}{d}");
            let Some((s, w, h)) = self.ink.raw(&key, || {
                let (n, px) = lights::dot(b, d, over, pressed, grey);
                (n, n, px)
            }) else {
                continue;
            };
            let x = (LIGHT_AT.0 + LIGHT_PITCH * i as f32) * d;
            self.ink.image(&layer, &s, (x - w / 2.0, LIGHT_AT.1 * d - h / 2.0), (w, h), 1.0);
        }
    }

    pub fn show_thumb(&mut self) {
        let _ = crate::motion::glide(&self.comp, &self.layers.thumb, "Opacity", 1.0, 80);
        unsafe {
            SetTimer(Some(self.hwnd), T_THUMB, THUMB_MS, None);
        }
    }

    pub fn after_glide(&self) {
        unsafe {
            SetTimer(Some(self.hwnd), T_GLIDE, GLIDE_MS + 40, None);
        }
    }

    pub fn alarm(&self, id: usize, ms: u32) {
        unsafe {
            SetTimer(Some(self.hwnd), id, ms, None);
        }
    }

    pub fn quiet(&self, id: usize) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), id);
        }
    }

    fn timer(&mut self, id: usize) {
        self.quiet(id);
        match id {
            T_GLIDE => self.glide_done(),
            T_THUMB => {
                if matches!(self.hold, Hold::Thumb { .. }) {
                    self.alarm(T_THUMB, THUMB_MS);
                } else {
                    self.bar_at = None;
                    let _ = crate::motion::glide(&self.comp, &self.layers.thumb, "Opacity", 0.0, 260);
                }
            }
            T_NAME => self.start_naming(),
            T_TYPED => self.typed.clear(),
            T_SEARCH => self.run_search(),
            T_ROLL => self.band_roll(),
            T_SPRING => self.spring(),
            _ => {}
        }
    }

    fn look_changed(&mut self) {
        self.tones = tones(self.key);
        self.bar.clear(&self.layers.bar);
        self.side.rows = side::rows(&self.drives);
        self.stage.forget();
        self.faded.clear();
    }

    pub fn activate(&mut self, on: bool) {
        if self.key != on {
            self.key = on;
            self.tones = tones(on);
            self.follow();
        }
        if on {
            self.reload();
        }
    }

    fn rescale(&mut self, d: f32) {
        guest::welcome(self.id(), RADIUS * d);
        self.ink.scale(d);
        self.bar.clear(&self.layers.bar);
        self.stage.forget();
        self.faded.clear();
        self.lights_drawn.clear();
        self.menu = None;
        self.resized();
    }

    pub fn menu(&mut self) -> Option<&mut Menu> {
        if self.menu.is_none() {
            self.menu = Menu::new(&self.comp, self.hwnd, self.ink.d, Tier::Full).ok();
        }
        self.menu.as_mut()
    }

    fn edge(&self, x: i32, y: i32) -> Option<u32> {
        let mut r = RECT::default();
        unsafe {
            GetWindowRect(self.hwnd, &mut r).ok()?;
            if IsZoomed(self.hwnd).as_bool() {
                return None;
            }
        }
        let (px, py) = self.points(x - r.left, y - r.top);
        Some(match pull(self.size, px, py)? {
            (-1, -1) => HTTOPLEFT,
            (1, -1) => HTTOPRIGHT,
            (-1, 1) => HTBOTTOMLEFT,
            (1, 1) => HTBOTTOMRIGHT,
            (-1, _) => HTLEFT,
            (1, _) => HTRIGHT,
            (_, -1) => HTTOP,
            _ => HTBOTTOM,
        })
    }

    pub fn points(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.ink.d, y as f32 / self.ink.d)
    }
}

fn xy(lp: LPARAM) -> (i32, i32) {
    ((lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32)
}

fn local(hwnd: HWND, lp: LPARAM) -> (i32, i32) {
    let (x, y) = xy(lp);
    let mut p = POINT { x, y };
    unsafe {
        let _ = windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut p);
    }
    (p.x, p.y)
}

fn hit_test(hwnd: HWND, lp: LPARAM) -> u32 {
    let (x, y) = xy(lp);
    let (cx, cy) = local(hwnd, lp);
    let found = find(hwnd).and_then(|w| {
        let w = w.try_borrow().ok()?;
        if let Some(e) = w.edge(x, y) {
            return Some(e);
        }
        let (px, py) = w.points(cx, cy);
        Some(match w.frame.spot(px, py) {
            Spot::Drag => HTCAPTION,
            Spot::Side if py < BAR => HTCAPTION,
            _ => HTCLIENT,
        })
    });
    found.unwrap_or(HTCLIENT)
}

fn keep_inside(hwnd: HWND, lp: LPARAM) {
    if !unsafe { IsZoomed(hwnd) }.as_bool() {
        return;
    }
    let Some(r) = (unsafe { (lp.0 as *mut RECT).as_mut() }) else { return };
    let work = monitors::at((r.left + r.right) / 2, (r.top + r.bottom) / 2).work;
    *r = RECT { left: r.left.max(work.x), top: r.top.max(work.y), right: r.right.min(work.right()), bottom: r.bottom.min(work.bottom()) };
}

fn limits(hwnd: HWND, lp: LPARAM) {
    let info = lp.0 as *mut MINMAXINFO;
    let Some(info) = (unsafe { info.as_mut() }) else { return };
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut r);
    }
    let m = monitors::at((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    let d = m.scale();
    info.ptMinTrackSize = POINT { x: (LEAST_W * d) as i32, y: (LEAST_H * d) as i32 };
    info.ptMaxPosition = POINT { x: m.work.x - m.area.x, y: m.work.y - m.area.y };
    info.ptMaxSize = POINT { x: m.work.w, y: m.work.h };
    info.ptMaxTrackSize = POINT { x: m.work.w.max(info.ptMaxTrackSize.x), y: m.work.h.max(info.ptMaxTrackSize.y) };
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let done = LRESULT(0);
    match msg {
        WM_NCCALCSIZE if wp.0 != 0 => {
            keep_inside(hwnd, lp);
            done
        }
        WM_NCACTIVATE => LRESULT(1),
        WM_NCPAINT | WM_ERASEBKGND => LRESULT(1),
        WM_NCHITTEST => LRESULT(hit_test(hwnd, lp) as isize),
        WM_GETMINMAXINFO => {
            limits(hwnd, lp);
            done
        }
        WM_NCRBUTTONUP | WM_NCRBUTTONDOWN => done,
        WM_WINDOWPOSCHANGED => {
            with(hwnd, |w| {
                w.resized();
                w.follow();
                w.sank();
            });
            done
        }
        WM_ACTIVATE => {
            let on = wp.0 & 0xFFFF != 0;
            with(hwnd, |w| w.activate(on));
            if on {
                super::tell(tracker::EV_FOREGROUND, hwnd);
            }
            done
        }
        WM_EXITSIZEMOVE => {
            super::tell(tracker::EV_MOVESIZE_END, hwnd);
            done
        }
        WM_SHOWWINDOW => {
            super::tell(tracker::EV_SHOW, hwnd);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_DPICHANGED => {
            let d = (wp.0 & 0xFFFF) as f32 / 96.0;
            with(hwnd, |w| w.rescale(d));
            if let Some(r) = (lp.0 as *const RECT).as_ref() {
                let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            done
        }
        WM_SETCURSOR if lp.0 & 0xFFFF == HTCLIENT as isize => {
            let wide = with(hwnd, |w| w.wants_wide_cursor()).unwrap_or(false);
            if let Ok(c) = LoadCursorW(None, if wide { IDC_SIZEWE } else { IDC_ARROW }) {
                SetCursor(Some(c));
            }
            LRESULT(1)
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            with(hwnd, |w| w.moved(x, y));
            done
        }
        WM_NCMOUSEMOVE | WM_MOUSELEAVE => {
            with(hwnd, |w| w.left());
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let (x, y) = xy(lp);
            with(hwnd, |w| w.pressed(x, y, wp.0, msg == WM_LBUTTONDBLCLK));
            done
        }
        WM_LBUTTONUP => {
            let (x, y) = xy(lp);
            with(hwnd, |w| w.released(x, y));
            done
        }
        WM_CAPTURECHANGED => {
            with(hwnd, |w| w.let_go());
            done
        }
        WM_RBUTTONUP => {
            let (x, y) = xy(lp);
            with(hwnd, |w| w.right_click(x, y));
            done
        }
        WM_XBUTTONUP => {
            let back = (wp.0 >> 16) & 0xFFFF == 1;
            with(hwnd, |w| w.walk(back));
            LRESULT(1)
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let by = ((wp.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
            let (x, y) = local(hwnd, lp);
            let flat = msg == WM_MOUSEHWHEEL || wp.0 & 0x4 != 0;
            with(hwnd, |w| w.wheel(x, y, if msg == WM_MOUSEHWHEEL { -by } else { by }, flat));
            done
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if with(hwnd, |w| w.key_down(wp.0 as u16)).unwrap_or(false) {
                return done;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_CHAR => {
            with(hwnd, |w| w.letter(wp.0 as u32));
            done
        }
        WM_SYSCHAR => done,
        WM_TIMER => {
            with(hwnd, |w| w.timer(wp.0));
            done
        }
        io::WM_NEWS => {
            with(hwnd, |w| w.news());
            done
        }
        io::WM_STIR => {
            with(hwnd, |w| w.reload());
            done
        }
        io::WM_PICS => {
            with(hwnd, |w| w.fed = w.pics.collect(&w.ink.gfx));
            done
        }
        MENU_PICK => {
            with(hwnd, |w| w.picked(wp.0));
            done
        }
        MENU_CLOSE => {
            with(hwnd, |w| {
                if let Some(m) = &w.menu {
                    m.hide();
                }
            });
            done
        }
        WM_DEVICECHANGE => {
            if matches!(wp.0, DRIVE_CAME | DRIVE_WENT) {
                io::drives(hwnd.0 as isize);
            }
            LRESULT(1)
        }
        prefs::WM_PREFS | WM_SETTINGCHANGE => {
            with(hwnd, |w| w.look_changed());
            done
        }
        WM_DESTROY => {
            prefs::unlisten(hwnd);
            super::drag::refuse(hwnd);
            guest::leave(hwnd.0 as isize);
            super::quick::forget(hwnd.0 as isize);
            super::tell(tracker::EV_DESTROY, hwnd);
            let gone = ALL.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.remove(&(hwnd.0 as isize))));
            if gone.is_none() {
                log::line("finder", "jendela ditutup saat masih dipakai");
            }
            done
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
