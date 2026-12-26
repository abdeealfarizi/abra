use super::ink::{Tones, LEFT, MIDDLE};
use super::{col, frame_pixels, user_name, Action, Win};
use crate::dock::menu::{Item, Menu};
use crate::menubar;
use crate::prefs::{self, Role};
use nacre_core::lights::{self, Button};
use nacre_core::prefpane as pane;
use nacre_core::settings::Look;
use nacre_core::symbols::Sym;
use nacre_core::menu;
use nacre_platform::text::snap;
use nacre_platform::{log, monitors};
use nacre_ui::glass::Tier;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_F, VK_M, VK_MENU, VK_OEM_4, VK_OEM_6, VK_SHIFT, VK_W};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, KillTimer, SetTimer};
use windows::UI::Composition::{CompositionStretch, ContainerVisual, SpriteVisual};
use windows_numerics::{Vector2, Vector3};

pub const T_ROLL: usize = 3;
const ROLL_MS: u32 = 900;
const LIGHT: (f32, f32, f32) = (26.0, 26.0, 23.0);
const SEARCH: (f32, f32, f32, f32) = (18.0, 61.0, 195.0, 28.0);
const FACE: (f32, f32, f32) = (24.0, 102.0, 38.0);
const NAV: (f32, f32, f32, f32) = (231.0, 8.0, 73.0, 36.0);
const TITLE_X: f32 = 316.5;
const VEIL: f32 = 72.0;
const PAGES: [(&str, &str, [u8; 3], u8); 10] = [
    ("Umum", "\u{E713}", [142, 142, 147], 0),
    ("Deck", "\u{E7C4}", [44, 44, 46], 1),
    ("Visor", "\u{E7F4}", [0, 122, 255], 2),
    ("Rail", "\u{E700}", [142, 142, 147], 3),
    ("Tampilan", "\u{E790}", [28, 28, 30], 4),
    ("Scene", "\u{E8A0}", [48, 209, 88], 5),
    ("Screen Corners", "\u{E73F}", [175, 82, 222], 6),
    ("Quick Search", "\u{E721}", [0, 122, 255], 7),
    ("Widget", "\u{E737}", [90, 200, 250], 8),
    ("Belikan aku kopi", "\u{EC32}", [255, 149, 0], pane::DONATE),
];

pub fn draggable(x: f32, y: f32) -> bool {
    let in_nav = x >= NAV.0 && x < NAV.0 + NAV.2 && y >= NAV.1 && y < NAV.1 + NAV.3;
    let in_lights = x < LIGHT.0 + 2.0 * LIGHT.2 + 12.0;
    y < pane::TOP && !in_nav && !in_lights
}

pub fn shortcut(vk: u16) -> Option<Action> {
    let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) < 0 };
    if !held(VK_CONTROL) || held(VK_MENU) || held(VK_SHIFT) {
        return None;
    }
    match VIRTUAL_KEY(vk) {
        VK_W => Some(Action::Close),
        VK_M => Some(Action::Tuck),
        VK_F => Some(Action::Search),
        VK_OEM_4 => Some(Action::Back),
        VK_OEM_6 => Some(Action::Forward),
        _ => None,
    }
}

pub fn over_lights(x: f32, y: f32) -> bool {
    (14.0..=84.0).contains(&x) && (14.0..=38.0).contains(&y)
}

impl Win {
    pub fn sync(&mut self) {
        let mut r = RECT::default();
        if unsafe { GetWindowRect(self.popup.hwnd, &mut r) }.is_ok() {
            self.popup.rect = (r.left, r.top, r.right - r.left, r.bottom - r.top);
        }
    }

    pub fn page_name(id: u8) -> &'static str {
        PAGES.iter().find(|p| p.3 == id).map_or("", |p| prefs::tr(p.0))
    }

    pub fn side_rows(&self) -> Vec<(u8, f32)> {
        pane::side(&pane::GROUPS, |p| self.page_matches(p, Self::page_name(p)))
    }

    fn side_room(&self) -> f32 {
        self.high - pane::SIDE_X - 6.0 - pane::SIDE_TOP
    }

    pub fn side_most(&self) -> f32 {
        ((pane::side_end(&self.side_rows()) - self.side_room()) * self.dpi).max(0.0)
    }

    pub fn page_most(&self) -> f32 {
        (self.content_h - self.high * self.dpi).max(0.0)
    }

    pub fn render(&mut self) {
        let Ok(content) = self.comp.CreateContainerVisual() else { return };
        self.regions.clear();
        self.choices.clear();
        let look = prefs::look(Role::Themed);
        self.draw_page(&content, &look);
        self.draw_veil(&content, &look);
        self.draw_bar(&content, &look);
        self.draw_side(&content, &look);
        self.draw_lights(&content);
        if let Ok(k) = self.popup.content.Children() {
            let _ = k.RemoveAll();
            let _ = k.InsertAtTop(&content);
        }
        let size = (snap(pane::WIDE * self.dpi) as i32, snap(self.high * self.dpi) as i32);
        self.sync();
        let (x, y, w, h) = self.popup.rect;
        if (w, h) != size {
            let _ = self.popup.set_rect(x, y, size.0, size.1);
            self.shade(false);
        }
        self.frame(size);
    }

    fn holder(&self, parent: &ContainerVisual, (x, y, w, h): (f32, f32, f32, f32), inner: (f32, f32)) -> Option<ContainerVisual> {
        let make = || -> windows_core::Result<ContainerVisual> {
            let view = self.comp.CreateContainerVisual()?;
            view.SetOffset(Vector3 { X: snap(x), Y: snap(y), Z: 0.0 })?;
            view.SetSize(Vector2 { X: snap(w), Y: snap(h) })?;
            view.SetClip(&self.comp.CreateInsetClip()?)?;
            let body = self.comp.CreateContainerVisual()?;
            body.SetOffset(Vector3 { X: snap(inner.0), Y: snap(inner.1), Z: 0.0 })?;
            view.Children()?.InsertAtTop(&body)?;
            parent.Children()?.InsertAtTop(&view)?;
            Ok(body)
        };
        make().ok()
    }

    fn draw_page(&mut self, c: &ContainerVisual, look: &Look) {
        let d = self.dpi;
        let left = (pane::SIDE_X + pane::SIDE_W) * d;
        let groups = self.page(self.tab);
        let view = (left, 0.0, pane::WIDE * d - left, self.high * d);
        let Some(body) = self.holder(c, view, (-left, pane::TOP * d - self.scroll)) else { return };
        let mut y = 0.0;
        for (i, (header, rows)) in groups.into_iter().enumerate() {
            y += pane::lead(i == 0, header.is_some()) * d;
            if let Some(h) = header {
                self.cap(&body, h, (pane::CARD_X + pane::INSET) * d, y + pane::HEADER_MID * d, 13.0, 700, look.fg, 0.85, LEFT);
                y += pane::HEADER * d;
            }
            let from = self.regions.len();
            let used = self.card(&body, y, &rows, look);
            for r in self.regions.iter_mut().skip(from) {
                r.y += pane::TOP * d;
            }
            y += used;
        }
        self.content_h = y + (pane::TOP + 20.0) * d;
        let most = self.page_most();
        if self.scroll > most {
            self.scroll = most;
            let _ = body.SetOffset(Vector3 { X: snap(-left), Y: snap(pane::TOP * d - self.scroll), Z: 0.0 });
        }
        if self.rolling && most > 0.5 {
            let (top, tall) = ((pane::TOP + 4.0) * d, (self.high - pane::TOP - 30.0) * d);
            let long = (tall * self.high * d / self.content_h).max(28.0 * d);
            let at = top + (tall - long) * self.scroll / most;
            self.rect(c, (pane::WIDE - 11.0) * d, at, 7.0 * d, long, 3.5 * d, col(look.fg, 90));
        }
    }

    fn draw_veil(&self, c: &ContainerVisual, look: &Look) {
        let d = self.dpi;
        let base = Tones::of(look).base;
        let left = (pane::SIDE_X + pane::SIDE_W) * d;
        let make = || -> windows_core::Result<()> {
            let brush = self.comp.CreateLinearGradientBrush()?;
            brush.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            brush.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
            for (at, a) in [(0.0, 255u8), (0.55, 250), (0.75, 120), (1.0, 0)] {
                brush.ColorStops()?.Append(&self.comp.CreateColorGradientStopWithOffsetAndColor(at, col(base, a))?)?;
            }
            let v: SpriteVisual = self.comp.CreateSpriteVisual()?;
            v.SetBrush(&brush)?;
            v.SetOffset(Vector3 { X: snap(left), Y: 0.0, Z: 0.0 })?;
            v.SetSize(Vector2 { X: (pane::WIDE - pane::RADIUS) * d - snap(left), Y: snap(VEIL * d) })?;
            c.Children()?.InsertAtTop(&v)
        };
        let _ = make();
    }

    fn draw_bar(&mut self, c: &ContainerVisual, look: &Look) {
        let d = self.dpi;
        let tones = Tones::of(look);
        let (x, y, w, h) = (NAV.0 * d, NAV.1 * d, NAV.2 * d, NAV.3 * d);
        self.puff(c, (x, y, w, h), h / 2.0, tones.raised, 0.10, 14.0 * d, 2.0 * d);
        let cy = y + h / 2.0;
        self.rect(c, x + w / 2.0, y + 8.0 * d, d.round().max(1.0), h - 16.0 * d, 0.0, col(look.fg, 22));
        let (back, on) = (self.hpos > 0, self.hpos + 1 < self.history.len());
        for (s, live, at, act) in [(Sym::ChevronLeft, back, 18.5, Action::Back), (Sym::ChevronRight, on, 54.5, Action::Forward)] {
            self.sym(c, s, x + at * d, cy, 14.0, look.fg, if live { 0.85 } else { 0.26 });
            self.region_fixed(x + (at - 18.0) * d, y, 36.0 * d, h, act);
        }
        self.cap(c, Self::page_name(self.tab), TITLE_X * d, cy, 15.0, 700, look.fg, 0.8, LEFT);
    }

    fn draw_side(&mut self, c: &ContainerVisual, look: &Look) {
        let d = self.dpi;
        let tones = Tones::of(look);
        let (sx, sy, sw, sh) = (SEARCH.0 * d, SEARCH.1 * d, SEARCH.2 * d, SEARCH.3 * d);
        if self.search_focus {
            self.rect(c, sx - 3.0 * d, sy - 3.0 * d, sw + 6.0 * d, sh + 6.0 * d, sh / 2.0 + 3.0 * d, prefs::accent_c(130));
            self.rect(c, sx, sy, sw, sh, sh / 2.0, col(tones.card, 255));
        }
        self.rect(c, sx, sy, sw, sh, sh / 2.0, col(look.fg, tones.track));
        let cy = sy + sh / 2.0;
        self.sym(c, Sym::Lens, 33.5 * d, cy, 13.0, look.fg, 0.55);
        let text_x = 46.0 * d;
        if self.search.is_empty() {
            self.cap(c, prefs::tr("Cari"), text_x, cy, 13.0, 400, look.fg, 0.5, LEFT);
        }
        let typed = self.search.clone();
        let end = self.cap(c, &typed, text_x, cy, 13.0, 400, look.fg, 0.85, LEFT);
        if self.search_focus {
            self.caret(c, text_x + if typed.is_empty() { -2.0 * d } else { end }, cy);
        }
        self.region_fixed(sx, sy, sw, sh, Action::Search);

        let (fx, fy, side) = (FACE.0 * d, FACE.1 * d, FACE.2 * d);
        self.rect(c, fx, fy, side, side, side / 2.0, col([142, 142, 147], 255));
        let user = user_name();
        let first: String = user.chars().take(1).collect::<String>().to_uppercase();
        self.cap(c, &first, fx + side / 2.0, fy + side / 2.0, 18.0, 600, [255; 3], 1.0, MIDDLE);
        let shown = self.fit(&user, 13.0, 700, 138.0 * d);
        self.cap(c, &shown, 70.0 * d, 114.0 * d, 13.0, 700, look.fg, 0.85, LEFT);
        self.cap(c, prefs::tr("Akun Windows"), 70.0 * d, 130.0 * d, 11.0, 400, look.fg, 0.5, LEFT);

        let (top, room) = (pane::SIDE_TOP * d, self.side_room() * d);
        self.side_scroll = self.side_scroll.clamp(0.0, self.side_most());
        let Some(list) = self.holder(c, (0.0, top, (pane::SIDE_X + pane::SIDE_W) * d, room), (0.0, -self.side_scroll)) else { return };
        for (id, y) in self.side_rows() {
            let Some((name, glyph, rgb, _)) = PAGES.iter().find(|p| p.3 == id) else { continue };
            let (y, h) = (y * d, pane::SIDE_ROW * d);
            let (x, w) = (pane::ROW_X * d, pane::ROW_W * d);
            let picked = id == self.tab;
            let mut ink = (look.fg, 0.85);
            if picked && self.key {
                let deep = prefs::accent().map(|v| (v as f32 * 0.88) as u8);
                self.rect(&list, x, y, w, h, 8.0 * d, col(deep, 255));
                ink = ([255; 3], 1.0);
            } else if picked {
                self.rect(&list, x, y, w, h, 8.0 * d, col(look.fg, tones.button));
            }
            let mid = y + h / 2.0;
            self.tile(&list, 24.0 * d, mid - 10.0 * d, 20.0 * d, 5.0 * d, *rgb);
            self.glyph_icon(&list, glyph, 34.0 * d, mid, 11.5, [255; 3]);
            self.cap(&list, prefs::tr(name), 49.0 * d, mid, 13.0, 400, ink.0, ink.1, LEFT);
            let (from, to) = ((top + y - self.side_scroll).max(top), (top + y + h - self.side_scroll).min(top + room));
            if to > from {
                self.region_fixed(x, from, w, to - from, if id == pane::DONATE { Action::Donate } else { Action::Tab(id) });
            }
        }
    }

    fn draw_lights(&mut self, c: &ContainerVisual) {
        let d = self.dpi;
        let over = self.over_lights;
        let grey = (!self.key && !over).then(|| if prefs::look(Role::Themed).dark { 84 } else { 209 });
        for (i, b) in Button::ALL.into_iter().enumerate() {
            let at = ((LIGHT.0 + LIGHT.2 * i as f32) * d, LIGHT.1 * d);
            let down = self.press.is_some_and(|(x, y)| (x - at.0).abs() < 10.0 * d && (y - at.1).abs() < 10.0 * d);
            self.dot(c, format!("light|{i}|{down}|{grey:?}"), at, || lights::dot(b, d, down, grey));
            let act = match b {
                Button::Close => Action::Close,
                Button::Minimize => Action::Tuck,
                Button::Zoom => Action::Stretch,
            };
            self.region_fixed(at.0 - 10.0 * d, at.1 - 10.0 * d, 20.0 * d, 20.0 * d, act);
        }
    }

    pub fn frame(&mut self, (w, h): (i32, i32)) {
        let d = self.dpi;
        let hole = (pane::SIDE_X * d, pane::SIDE_X * d, pane::SIDE_W * d, (self.high - 2.0 * pane::SIDE_X) * d);
        let _ = self.popup.panel.set_rect(hole.0, hole.1, hole.2, hole.3);
        let _ = self.popup.panel.set_radius(pane::SIDE_RADIUS * d);
        let dark = prefs::look(Role::Themed).dark;
        if self.frame.is_some() && self.frame_key == (w, h, dark) {
            return;
        }
        let data = frame_pixels(w, h, pane::RADIUS * d, hole, pane::SIDE_RADIUS * d, dark);
        let make = || -> windows_core::Result<SpriteVisual> {
            let surf = self.gfx.surface_from_bgra(w as u32, h as u32, &data)?;
            let brush = self.comp.CreateSurfaceBrushWithSurface(&surf)?;
            brush.SetStretch(CompositionStretch::Fill)?;
            let v = match &self.frame {
                Some(v) => v.clone(),
                None => {
                    let v = self.comp.CreateSpriteVisual()?;
                    self.popup.root().Children()?.InsertAtBottom(&v)?;
                    v
                }
            };
            v.SetBrush(&brush)?;
            v.SetSize(Vector2 { X: w as f32, Y: h as f32 })?;
            Ok(v)
        };
        match make() {
            Ok(v) => {
                self.frame = Some(v);
                self.frame_key = (w, h, dark);
            }
            Err(e) => log::line("settings", &format!("bingkai gagal: {e}")),
        }
    }

    pub fn shade(&mut self, fade: bool) {
        let (hwnd, rect, d) = (self.popup.hwnd, self.popup.rect, self.dpi);
        if let Some(l) = &mut self.lift {
            let _ = l.show(&self.gfx, hwnd, rect, pane::RADIUS, d, fade);
        }
    }

    pub fn moved(&mut self) {
        self.sync();
        if self.popup.is_visible() {
            self.shade(false);
        }
    }

    pub fn tuck(&mut self) {
        if let Some(l) = &self.lift {
            l.hide();
        }
        self.popup.hide();
    }

    pub fn stretch(&mut self) {
        self.sync();
        let d = self.dpi;
        let (x, y, w, h) = self.popup.rect;
        let area = monitors::at(x + w / 2, y + h / 2).area;
        let to = match self.before.take() {
            Some((old_y, old)) => {
                self.high = old;
                old_y
            }
            None => {
                self.before = Some((y, self.high));
                let top = area.y + (menubar::control_anchor().map_or(0, |a| a.1)).max(0) + (6.0 * d) as i32;
                let floor = crate::dock::card_area().map(|r| r.1).filter(|t| *t > top && *t < area.bottom()).unwrap_or(area.bottom());
                self.high = pane::zoomed((floor - top) as f32 / d + pane::BARS - 6.0);
                top
            }
        };
        let _ = self.popup.set_rect(x, to, w, snap(self.high * d) as i32);
        self.render();
        self.shade(false);
    }

    pub fn roll(&mut self, by: f32) {
        self.scroll = (self.scroll + by).clamp(0.0, self.page_most());
        self.rolling = true;
        unsafe {
            SetTimer(Some(self.popup.hwnd), T_ROLL, ROLL_MS, None);
        }
        self.render();
    }

    pub fn roll_over(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.popup.hwnd), T_ROLL);
        }
        self.rolling = false;
        self.render();
    }

    pub fn choose(&mut self, k: usize) {
        self.sync();
        let Some(ch) = self.choices.get(k) else { return };
        let d = self.dpi;
        let items = ch.opts.iter().enumerate().map(|(i, (t, _))| Item::action(i + 1, t, true).checked(i == ch.at)).collect();
        let mid = self.popup.rect.1 as f32 + pane::TOP * d + ch.mid - self.scroll;
        let top = pane::menu_top(mid, ch.at, menu::PAD * d, menu::ROW_H * d) as i32;
        let right = self.popup.rect.0 + ((pane::CARD_X + pane::CARD_W - pane::INSET) * d) as i32;
        self.offered = ch.opts.iter().map(|o| o.1).collect();
        if self.menu.is_none() {
            self.menu = Menu::new(&self.comp, self.popup.hwnd, d, Tier::Full).ok();
        }
        if let Some(m) = &mut self.menu {
            m.set_dpi(d);
            let _ = m.show_card(&self.comp, &self.gfx, items, right, top, true);
        }
    }

    pub fn chosen(&mut self, id: usize) -> Option<Action> {
        self.drop_menu();
        id.checked_sub(1).and_then(|i| self.offered.get(i)).copied()
    }

    pub fn drop_menu(&mut self) {
        if let Some(m) = &self.menu {
            m.hide();
        }
    }
}
