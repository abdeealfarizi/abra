use super::ink::{extent, pen, point, Ink};
use super::window::{Focus, Win};
use crate::prefs::tr;
use nacre_core::finder::frame::{Tool, PICKED};
use nacre_core::finder::tones::Tones;
use nacre_core::finder::{trail, Area, View, APPS, COMPUTER, NETWORK, RECENTS, TRASH};
use nacre_core::lift::Cast;
use nacre_core::symbols::Sym;
use nacre_platform::files::{self, Known};
use nacre_ui::glass::{GlassPanel, GlassParams};
use windows::UI::Color;
use windows::UI::Composition::{ContainerVisual, SpriteVisual};
use windows_core::Result;

const TITLE: f32 = 15.0;
const SYMBOL: f32 = 16.0;
const CHEVRON: f32 = 12.5;
const PILL_CAST: Cast = Cast { reach: 16.0, drop: 2.0, spread: 5.5, depth: 0.13, line: 0.07 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Nav,
    Views,
    Group,
    More,
    Search,
}

struct Pill {
    slot: Slot,
    root: ContainerVisual,
    shadow: SpriteVisual,
    glass: GlassPanel,
    body: ContainerVisual,
    area: Area,
    drawn: String,
}

#[derive(Default)]
pub struct Bar {
    pills: Vec<Pill>,
    title: Option<(ContainerVisual, String)>,
}

pub fn name_of(place: &str) -> String {
    match place {
        RECENTS => tr("Terbaru").to_string(),
        APPS => tr("Aplikasi").to_string(),
        TRASH => tr("Sampah").to_string(),
        COMPUTER => tr("Komputer").to_string(),
        NETWORK => tr("Jaringan").to_string(),
        _ if place.len() <= 3 && place.contains(':') => drive_name(place.trim_end_matches('\\')),
        _ => HOMES.iter().find(|(k, _)| files::known(*k).is_some_and(|p| p.eq_ignore_ascii_case(place))).map_or_else(|| trail::leaf(place).to_string(), |(_, n)| tr(n).to_string()),
    }
}

const HOMES: [(Known, &str); 6] = [(Known::Desktop, "Desktop"), (Known::Documents, "Dokumen"), (Known::Downloads, "Unduhan"), (Known::Pictures, "Finder:Gambar"), (Known::Music, "Musik"), (Known::Movies, "Finder:Film")];

pub fn drive_name(label: &str) -> String {
    if label.len() == 2 && label.ends_with(':') { format!("{} ({label})", tr("Disk Lokal")) } else { label.to_string() }
}

fn glass(t: &Tones, w: f32, h: f32) -> GlassParams {
    let tint = Color { A: if t.dark { 168 } else { 190 }, R: t.pill[0], G: t.pill[1], B: t.pill[2] };
    let base = if t.dark { GlassParams::dark((w, h), h / 2.0) } else { GlassParams::light((w, h), h / 2.0) };
    let rim = if t.dark { Color { A: 34, R: 255, G: 255, B: 255 } } else { Color { A: 150, R: 255, G: 255, B: 255 } };
    GlassParams { blur_sigma: 9.0, saturation: 1.6, tint, rim, solid: Color { A: 255, ..tint }, ..base }
}

fn view_sym(v: View) -> Sym {
    match v {
        View::Icons => Sym::GridLine,
        View::List => Sym::ListLines,
        View::Columns => Sym::ColumnsLine,
        View::Gallery => Sym::GalleryLine,
    }
}

impl Bar {
    pub fn clear(&mut self, parent: &ContainerVisual) {
        if let Ok(kids) = parent.Children() {
            let _ = kids.RemoveAll();
        }
        self.pills.clear();
        self.title = None;
    }

    fn pill(&mut self, ink: &Ink, parent: &ContainerVisual, t: &Tones, slot: Slot, area: Area) -> Result<&mut Pill> {
        let at = match self.pills.iter().position(|p| p.slot == slot) {
            Some(i) => i,
            None => {
                let root = ink.layer(parent)?;
                let zero = Area::new(0.0, 0.0, area.w, area.h);
                let shadow = ink.shadow(&root, zero, area.h / 2.0, &PILL_CAST)?;
                let (w, h) = (ink.px(area.w), ink.px(area.h));
                let panel = GlassPanel::new(&ink.comp, &root, glass(t, w, h))?;
                let body = ink.layer(&root)?;
                self.pills.push(Pill { slot, root, shadow, glass: panel, body, area: Area::default(), drawn: String::new() });
                self.pills.len() - 1
            }
        };
        let p = self.pills.get_mut(at).ok_or_else(windows_core::Error::empty)?;
        if p.area != area {
            p.root.SetOffset(point(ink.px(area.x), ink.px(area.y)))?;
            let (w, h) = (ink.px(area.w), ink.px(area.h));
            p.glass.set_rect(0.0, 0.0, w, h)?;
            let m = 2.0 * (PILL_CAST.reach * ink.d).ceil();
            p.shadow.SetSize(extent(w + m, h + m))?;
            p.body.SetSize(extent(w, h))?;
            if (p.area.w - area.w).abs() > 0.01 {
                p.drawn.clear();
            }
            p.area = area;
        }
        Ok(p)
    }

    fn drop_pill(&mut self, slot: Slot) {
        if let Some(i) = self.pills.iter().position(|p| p.slot == slot) {
            let p = self.pills.remove(i);
            if let Ok(Ok(kids)) = p.root.Parent().map(|v| v.Children()) {
                let _ = kids.Remove(&p.root);
            }
        }
    }
}

impl Win {
    pub fn draw_bar(&mut self) {
        let f = self.frame;
        let all = [(Slot::Nav, Some(f.nav)), (Slot::Views, f.views), (Slot::Group, f.group), (Slot::More, f.more), (Slot::Search, Some(f.search))];
        for (slot, area) in all {
            let Some(area) = area else {
                self.bar.drop_pill(slot);
                continue;
            };
            let look = self.pill_look(slot);
            let body = match self.bar.pill(&self.ink, &self.layers.bar, &self.tones, slot, area) {
                Ok(p) if p.drawn == look => continue,
                Ok(p) => {
                    p.drawn = look;
                    p.body.clone()
                }
                Err(_) => continue,
            };
            if let Ok(kids) = body.Children() {
                let _ = kids.RemoveAll();
            }
            let zero = Area::new(0.0, 0.0, area.w, area.h);
            match slot {
                Slot::Nav => self.draw_nav(&body, zero),
                Slot::Views => self.draw_views(&body, area),
                Slot::Group => self.draw_group(&body, zero),
                Slot::More => self.draw_more(&body, area),
                Slot::Search => self.draw_search(&body, zero),
            }
        }
        self.draw_title();
    }

    fn pill_look(&self, slot: Slot) -> String {
        let hot = self.hot_tool.filter(|t| match slot {
            Slot::Nav => matches!(t, Tool::Back | Tool::Forward),
            Slot::Views => matches!(t, Tool::View(_)),
            Slot::Group => *t == Tool::Group,
            Slot::More => matches!(t, Tool::Share | Tool::Tag | Tool::More),
            Slot::Search => *t == Tool::Search,
        });
        let own = match slot {
            Slot::Nav => format!("{}{}", self.desk.can_back(), self.desk.can_forward()),
            Slot::Views => format!("{:?}", self.desk.view()),
            Slot::More => format!("{}", self.desk.pick().is_empty()),
            Slot::Search => format!("{:?}{}{:?}", self.search, self.frame.field, self.focus),
            Slot::Group => String::new(),
        };
        format!("{}{}{hot:?}{own}", self.tones.dark, self.key)
    }

    fn tool_ink(&self, live: bool) -> [u8; 3] {
        match (live, self.key) {
            (false, _) => self.tones.faint,
            (true, true) => self.tones.ink,
            (true, false) => self.tones.soft,
        }
    }

    fn halo(&self, body: &ContainerVisual, a: Area, tool: Tool, live: bool) {
        if live && self.hot_tool == Some(tool) {
            self.ink.rect(body, a, a.h / 2.0, self.tones.ink, 0.07);
        }
    }

    fn draw_nav(&mut self, body: &ContainerVisual, a: Area) {
        let live = [(Tool::Back, Sym::ChevronLeft, self.desk.can_back(), 0.26), (Tool::Forward, Sym::ChevronRight, self.desk.can_forward(), 0.74)];
        for (tool, sym, on, at) in live {
            let x = a.w * at;
            self.halo(body, Area::around(x, a.cy(), PICKED.0, PICKED.1), tool, on);
            let rgb = self.tool_ink(on);
            self.ink.sym(body, sym, x, a.cy(), CHEVRON, rgb);
        }
    }

    fn draw_views(&mut self, body: &ContainerVisual, area: Area) {
        for (i, v) in View::ALL.into_iter().enumerate() {
            let Some(s) = self.frame.segment(i).map(|s| s.moved(-area.x, -area.y)) else { continue };
            let chip = Area::around(s.cx(), s.cy(), PICKED.0, PICKED.1);
            if v == self.desk.view() {
                self.ink.rect(body, chip, chip.h / 2.0, self.tones.pill_pick, 1.0);
            } else {
                self.halo(body, chip, Tool::View(v), true);
            }
            let rgb = self.tool_ink(true);
            self.ink.sym(body, view_sym(v), s.cx(), s.cy(), SYMBOL, rgb);
        }
    }

    fn draw_group(&mut self, body: &ContainerVisual, a: Area) {
        self.halo(body, a.inset(3.0, 4.0), Tool::Group, true);
        let rgb = self.tool_ink(true);
        self.ink.sym(body, Sym::GroupLine, a.cx() - 6.5, a.cy(), SYMBOL, rgb);
        self.ink.sym(body, Sym::ChevronDown, a.cx() + 12.5, a.cy(), 8.0, rgb);
    }

    fn draw_more(&mut self, body: &ContainerVisual, area: Area) {
        let some = !self.desk.pick().is_empty();
        for (tool, slot) in self.frame.more_slots() {
            let s = slot.moved(-area.x, -area.y);
            let (sym, size, live) = match tool {
                Tool::Share => (Sym::ShareUp, SYMBOL + 1.0, some),
                Tool::Tag => (Sym::TagLine, SYMBOL, some),
                _ => (Sym::Dots, SYMBOL - 1.0, true),
            };
            self.halo(body, Area::around(s.cx(), s.cy(), PICKED.0, PICKED.1), tool, live);
            let rgb = self.tool_ink(live);
            self.ink.sym(body, sym, s.cx(), s.cy(), size, rgb);
        }
    }

    fn draw_search(&mut self, body: &ContainerVisual, a: Area) {
        let rgb = self.tool_ink(true);
        if !self.frame.field {
            self.halo(body, a.inset(2.0, 2.0), Tool::Search, true);
            self.ink.sym(body, Sym::Search, a.cx(), a.cy(), 15.0, rgb);
            return;
        }
        self.ink.sym(body, Sym::Search, 18.0, a.cy(), 13.0, rgb);
        let typing = self.focus == Focus::Search;
        let tail = if self.search.is_empty() { 14.0 } else { 32.0 };
        let room = Area::new(31.0, 0.0, a.w - 31.0 - tail, a.h);
        let hint = tr("Cari");
        let (ink, soft) = (self.tones.ink, self.tones.soft);
        let accent = self.tones.pick;
        let field = self.search.clone();
        self.ink.field(body, room, (&field, typing), pen(13.0, 400, ink), (hint, soft), accent);
        if !self.search.is_empty() {
            self.ink.sym(body, Sym::XCircle, a.w - 18.0, a.cy(), 13.0, soft);
        }
        if typing {
            self.ink.ring(body, a, a.h / 2.0, self.tones.accent);
        }
    }

    fn draw_title(&mut self) {
        let a = self.frame.title;
        let here = name_of(self.desk.place());
        let name = if self.desk.searching() || !self.search.is_empty() { format!("{} \u{201C}{}\u{201D}", tr("Mencari"), self.searched_place()) } else { here };
        let said = format!("{name}|{}|{}|{:.1}|{:.1}", self.key, self.tones.dark, a.x, a.w);
        if self.bar.title.as_ref().is_some_and(|(_, s)| *s == said) {
            return;
        }
        if let Some((old, _)) = self.bar.title.take() {
            if let Ok(kids) = self.layers.bar.Children() {
                let _ = kids.Remove(&old);
            }
        }
        let Ok(holder) = self.ink.layer(&self.layers.bar) else { return };
        let shown = self.ink.middle(&name, TITLE, 600, a.w);
        let rgb = if self.key { self.tones.ink } else { self.tones.soft };
        self.ink.text(&holder, &shown, a.x, a.cy(), pen(TITLE, 600, rgb), a.w + 4.0);
        self.bar.title = Some((holder, said));
    }
}
