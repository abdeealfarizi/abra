use super::{Center, View, MARGIN};
use crate::label::Label;
use crate::page::{Page, Rgb};
use crate::prefs::{self, tr};
use crate::widgets;
use nacre_core::notices::{self as lay, Age, Rect, Row};
use nacre_core::settings::Look;
use nacre_core::symbols::Sym;
use nacre_platform::notices::unix_now;
use nacre_ui::glass::{GlassPanel, GlassParams};
use windows::UI::Composition::{CompositionStretch, ContainerVisual, SpriteVisual};
use windows_core::Result;
use windows_numerics::{Vector2, Vector3};

const TITLE: (f32, i32) = (13.0, 600);
const BODY: (f32, i32) = (13.0, 400);
const HEADING: (f32, i32) = (16.0, 600);
const SMALL: (f32, i32) = (11.0, 500);
const MAIN: f32 = 0.85;
const FAINT: f32 = 0.5;
const DOT_AT: f32 = 4.0;
const CROSS: f32 = 7.6;
const PILL_PAD: f32 = 10.0;
const HEADING_X: f32 = 1.5;
const HEADING_BLUR: f32 = 7.0;
const BEHIND: [f32; 2] = [0.8, 0.55];

pub fn room() -> f32 {
    lay::WIDE - lay::TEXT_X - lay::TEXT_END
}

pub fn body_wraps(page: &Page, body: &str) -> Vec<String> {
    nacre_core::notch::typeset::wrap(body, room(), lay::BODY_LINES, |s| page.width(s, BODY.0, BODY.1))
}

pub fn age_label(at: i64) -> String {
    match lay::age(at, unix_now()) {
        Age::Now => tr("sekarang").to_string(),
        Age::Minutes(n) => tr("{n} mnt lalu").replace("{n}", &n.to_string()),
        Age::Hours(n) => tr("{n} jam lalu").replace("{n}", &n.to_string()),
        Age::Days(1) => tr("Kemarin").to_string(),
        Age::Days(n) => tr("{n} hari lalu").replace("{n}", &n.to_string()),
    }
}

impl Center {
    pub(super) fn sprite(&self, parent: &ContainerVisual, page: &Page, x: f32, y: f32) -> Result<SpriteVisual> {
        let gfx = self.gfx.as_ref().ok_or_else(windows_core::Error::empty)?;
        let surface = gfx.surface_from_bgra(page.w, page.h, &page.px)?;
        let brush = self.comp.CreateSurfaceBrushWithSurface(&surface)?;
        brush.SetStretch(CompositionStretch::None)?;
        let v = self.comp.CreateSpriteVisual()?;
        v.SetBrush(&brush)?;
        v.SetSize(Vector2 { X: page.w as f32, Y: page.h as f32 })?;
        v.SetOffset(Vector3 { X: (x * self.dpi).round(), Y: (y * self.dpi).round(), Z: 0.0 })?;
        parent.Children()?.InsertAtTop(&v)?;
        Ok(v)
    }

    fn page(&self, w: f32, h: f32) -> Page {
        Page::new((w * self.dpi).ceil() as u32, (h * self.dpi).ceil() as u32, self.dpi)
    }

    fn glass(&self, parent: &ContainerVisual, r: Rect, radius: f32, look: &Look) -> Result<GlassPanel> {
        let d = self.dpi;
        let snap = |v: f32| (v * d).round();
        let (w, h) = (snap(r.2), snap(r.3));
        let p = GlassPanel::new(&self.comp, parent, prefs::apply(GlassParams::dark((w, h), radius * d), look))?;
        p.set_rect(snap(r.0), snap(r.1), w, h)?;
        p.set_radius(radius * d)?;
        Ok(p)
    }

    fn cross(page: &mut Page, cx: f32, cy: f32, ink: Rgb) {
        page.sym(Sym::Cross, cx, cy, CROSS, (ink, 0.62));
    }

    fn corner_dot(page: &mut Page, sym: Sym, look: &Look) {
        let at = MARGIN + DOT_AT;
        let r = lay::DOT / 2.0;
        let (fill, ink) = if look.dark { ([84, 84, 88], [255; 3]) } else { ([232, 234, 238], [0; 3]) };
        page.rounded((at - r, at - r, lay::DOT, lay::DOT), r, fill, 0.98);
        page.ring((at - r, at - r, lay::DOT, lay::DOT), r, [0; 3], 0.10, 0.6);
        page.sym(sym, at, at, CROSS, (ink, 0.66));
    }

    fn icon(&self, page: &mut Page, source: &str, y: f32) {
        let x = MARGIN + lay::ICON_X;
        match self.art.get(source) {
            Some(Some(b)) => page.put(&b.bgra, b.w, b.h, x, y, None),
            _ => {
                page.rounded((x + 1.0, y + 1.0, lay::ICON - 2.0, lay::ICON - 2.0), 7.4, [142, 142, 147], 1.0);
                page.sym(Sym::Bell, x + lay::ICON / 2.0, y + lay::ICON / 2.0, 17.0, ([255; 3], 1.0));
            }
        }
    }

    fn draw_card(&self, stack: usize, item: usize, r: Rect, hover: bool, look: &Look) -> Page {
        let mut p = self.page(r.2 + 2.0 * MARGIN, r.3 + 2.0 * MARGIN);
        let Some(n) = self.list.get(item) else { return p };
        self.icon(&mut p, &n.source, MARGIN + (r.3 - lay::ICON) / 2.0);
        let x = MARGIN + lay::TEXT_X;
        let mut y = MARGIN + lay::FIRST_LINE;
        let mut free = room();
        if hover {
            let end = MARGIN + lay::WIDE - lay::TEXT_END;
            free -= p.cap(&age_label(n.at), SMALL.0, 400, (look.fg, FAINT), end, y, 1.0, 90.0) + 8.0;
        }
        p.cap(&n.title, TITLE.0, TITLE.1, (look.fg, MAIN), x, y, 0.0, free);
        for line in self.wraps.get(&n.id).into_iter().flatten() {
            y += lay::LINE;
            p.cap(line, BODY.0, BODY.1, (look.fg, MAIN), x, y, 0.0, room());
        }
        if hover && self.stacks.get(stack).is_some() {
            Self::corner_dot(&mut p, Sym::Cross, look);
        }
        p
    }

    fn heading(&self, root: &ContainerVisual, words: &str) -> Result<()> {
        let tall = lay::DOT + 4.0;
        let mut p = self.page(lay::WIDE * 0.62, tall);
        p.cap(words, HEADING.0, HEADING.1, ([255; 3], 1.0), 0.0, tall / 2.0, 0.0, lay::WIDE * 0.6);
        let sprite = self.sprite(root, &p, HEADING_X, -2.0)?;
        Label { sprite, w: p.w as f32, h: p.h as f32 }.shaded(&self.comp, HEADING_BLUR * self.dpi)
    }

    fn pill(&self, root: &ContainerVisual, r: Rect, words: &str, strong: f32, look: &Look) -> Result<GlassPanel> {
        let glass = self.glass(root, (0.0, 0.0, r.2, r.3), r.3 / 2.0, look)?;
        let mut p = self.page(r.2, r.3);
        p.cap(words, SMALL.0, SMALL.1, (look.fg, strong), r.2 / 2.0, r.3 / 2.0, 0.5, r.2 - 8.0);
        self.sprite(root, &p, 0.0, 0.0)?;
        Ok(glass)
    }

    pub(super) fn wiped(&self, r: Rect) -> Rect {
        let w = self.page(1.0, 1.0).width(tr("Hapus Semua"), SMALL.0, SMALL.1) + 2.0 * PILL_PAD;
        (r.0 + r.2 - w, r.1, w, r.3)
    }

    pub(super) fn view(&self, strip: &ContainerVisual, row: Row, rect: Rect) -> Result<View> {
        let d = self.dpi;
        let look = prefs::notice_look();
        let hover = self.hover == Some(row);
        let spread = hover && matches!(row, Row::Clear | Row::Drop(_));
        let r = if spread { self.wiped(rect) } else { rect };
        let root = self.comp.CreateContainerVisual()?;
        root.SetOffset(Vector3 { X: (r.0 * d).round(), Y: (r.1 * d).round(), Z: 0.0 })?;
        root.SetSize(Vector2 { X: (r.2 * d).round(), Y: (r.3 * d).round() })?;
        strip.Children()?.InsertAtTop(&root)?;
        let own = (0.0, 0.0, r.2, r.3);
        let mut hands = Vec::new();
        let mut mark = String::new();
        let mut glass = None;
        match row {
            Row::Card { stack, item } => {
                glass = Some(self.glass(&root, own, lay::RADIUS, &look)?);
                self.sprite(&root, &self.draw_card(stack, item, r, hover, &look), -MARGIN, -MARGIN)?;
            }
            Row::Behind { depth, .. } => {
                glass = Some(self.glass(&root, own, lay::RADIUS, &look)?);
                root.SetOpacity(BEHIND.get(depth - 1).copied().unwrap_or(0.5))?;
                let front = (r.3 - lay::RADIUS * 0.9).max(0.0);
                let clip = self.comp.CreateInsetClip()?;
                clip.SetTopInset((front * d).round())?;
                root.SetClip(&clip)?;
            }
            Row::Heading => self.heading(&root, tr("Pusat Notifikasi"))?,
            Row::Name(i) => {
                let app = self.stacks.get(i).and_then(|s| s.items.first()).and_then(|n| self.list.get(*n));
                self.heading(&root, app.map_or("", |n| n.app.as_str()))?;
            }
            Row::Clear | Row::Drop(_) if spread => glass = Some(self.pill(&root, r, tr("Hapus Semua"), MAIN, &look)?),
            Row::Clear | Row::Drop(_) => {
                glass = Some(self.glass(&root, own, r.3 / 2.0, &look)?);
                let mut p = self.page(r.2, r.3);
                Self::cross(&mut p, r.2 / 2.0, r.3 / 2.0, look.fg);
                self.sprite(&root, &p, 0.0, 0.0)?;
            }
            Row::Less(_) => glass = Some(self.pill(&root, r, tr("Ringkas"), if hover { MAIN } else { 0.62 }, &look)?),
            Row::Edit => {
                let words = if self.editing { tr("Selesai") } else { tr("Edit Widget") };
                glass = Some(self.pill(&root, r, words, if hover { MAIN } else { 0.56 }, &look)?);
            }
            Row::Widget(i) => {
                if let Some(kind) = self.kinds.get(i) {
                    if widgets::glassy() {
                        glass = Some(self.glass(&root, own, widgets::RADIUS, &prefs::look(prefs::Role::Dock))?);
                    }
                    let face = self.comp.CreateContainerVisual()?;
                    root.Children()?.InsertAtTop(&face)?;
                    hands = widgets::draw_in(&face, *kind, d);
                    mark = widgets::mark(*kind);
                    if self.editing {
                        let mut p = self.page(2.0 * MARGIN + lay::DOT, 2.0 * MARGIN + lay::DOT);
                        Self::corner_dot(&mut p, Sym::Minus, &look);
                        self.sprite(&root, &p, -MARGIN, -MARGIN)?;
                    }
                }
            }
        }
        Ok(View { row, root, rect, _glass: glass, hands, mark })
    }
}
