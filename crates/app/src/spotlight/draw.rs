use super::pics::Look;
use super::rows::{RKind, Row, FTYPES};
use super::{HitKind, Rect, Spot, Token};
use crate::{motion, prefs};
use nacre_core::iconplate;
use nacre_core::spotlayout::{self as lay, Cell};
use nacre_core::spotlight::{self as model, Mode, ACTIONS};
use nacre_core::symbols::{self, Sym};
use nacre_platform::icons::Bitmap;
use nacre_platform::text::{measure, render, render_face, snap, stops, Style, ICON_FACE};
use nacre_platform::clipboard;
use nacre_ui::glass::{GlassPanel, GlassParams};
use windows::UI::Color;
use windows::UI::Composition::{CompositionDrawingSurface, CompositionStretch, ContainerVisual, SpriteVisual};
use windows_core::Interface;
use windows_numerics::{Vector2, Vector3};

const T_HEAD: f32 = 25.0;
const T_TITLE: f32 = 16.4;
const T_SUB: f32 = 14.4;
const T_LABEL: f32 = 12.6;
const T_KEY: f32 = 12.0;
const SYMBOL: f32 = 23.5;
const CARET_W: f32 = 2.0;
const CARET_H: f32 = 32.0;
const PILL_H: f32 = 30.5;
const PILL_R: f32 = 10.0;
const PILL_PAD: f32 = 12.5;
const PILL_DROP: f32 = 2.0;
const TOKEN_X: f32 = 54.0;
const TOKEN_ICON: f32 = 20.0;
const TOP_ICON: f32 = 28.0;
const ROW_ICON_X: f32 = 36.0;
const ROW_ICON: f32 = 30.0;
const ROW_TEXT_X: f32 = 71.0;
const TITLE_UP: f32 = 10.25;
const SUB_DOWN: f32 = 10.5;
const END_X: f32 = lay::WIDTH - 34.0;
const COPY: f32 = 26.5;
const MORE: f32 = 20.5;
const LABEL_DOWN: f32 = lay::ICON + 15.0;

fn recolor(b: &Bitmap, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = b.bgra.clone();
    for px in out.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        for (c, v) in px.iter_mut().zip([rgb[2], rgb[1], rgb[0]]) {
            *c = (v as u32 * a / 255) as u8;
        }
    }
    out
}

fn action_glyph(id: &str) -> (&'static str, [u8; 3]) {
    match id {
        "note" => ("\u{E70F}", [255, 204, 0]),
        "timer" => ("\u{E916}", [255, 149, 0]),
        "email" => ("\u{E715}", [10, 132, 255]),
        "screenshot" => ("\u{E722}", [99, 99, 108]),
        "lock" => ("\u{E72E}", [99, 99, 108]),
        "desktop" => ("\u{E7F4}", [90, 200, 250]),
        "dark" => ("\u{E790}", [88, 86, 214]),
        "stage" => ("\u{E8A0}", [48, 209, 88]),
        "mission" => ("\u{E7C4}", [10, 132, 255]),
        "calc" => ("\u{E8EF}", [255, 149, 0]),
        "taskmgr" => ("\u{E9D9}", [99, 99, 108]),
        "settings" => ("\u{E713}", [142, 142, 147]),
        "qr" => ("\u{ED14}", [100, 210, 255]),
        "pick" => ("\u{EF3C}", [175, 82, 222]),
        _ => ("\u{E74D}", [255, 69, 58]),
    }
}

pub fn mode_symbol(m: Mode) -> (Sym, f32) {
    match m {
        Mode::Search => (Sym::Lens, SYMBOL),
        Mode::Apps => (Sym::Sticks, 23.0),
        Mode::Files => (Sym::FolderLine, 25.0),
        Mode::Actions => (Sym::Layers, 25.4),
        Mode::Clipboard => (Sym::Docs, 27.5),
        Mode::Tasks => (Sym::Check, 19.0),
    }
}

fn token_symbol(t: Token) -> Sym {
    match t {
        Token::Filter(f) => mode_symbol(f.mode()).0,
        Token::Type(i) => [Sym::Photo, Sym::PlayLine, Sym::Doc, Sym::Speaker].get(i).copied().unwrap_or(Sym::Doc),
        Token::Cat(_) => Sym::Sticks,
    }
}

pub fn token_title(t: Token) -> &'static str {
    match t {
        Token::Filter(f) => prefs::tr(f.title()),
        Token::Type(i) => FTYPES.get(i).map_or("", |(l, _)| prefs::tr(l)),
        Token::Cat(c) => prefs::tr(c.title()),
    }
}

impl Spot {
    fn pt(&self, size: f32) -> i32 {
        (size * self.dpi).round() as i32
    }

    fn scaled(&self, c: &Cell) -> Rect {
        (c.x * self.dpi, c.y * self.dpi, c.w * self.dpi, c.h * self.dpi)
    }

    fn ink(&self, a: f32) -> Color {
        Color { A: (a * 255.0).round() as u8, R: self.fg[0], G: self.fg[1], B: self.fg[2] }
    }

    fn tone(&self, light: f32, dark: f32) -> f32 {
        if self.dark { dark } else { light }
    }

    fn veil(&self, light: f32, dark: f32) -> Color {
        Color { A: (self.tone(light, dark) * 255.0).round() as u8, R: 255, G: 255, B: 255 }
    }

    pub(super) fn picked(&self) -> Color {
        self.ink(self.tone(0.12, 0.17))
    }

    fn text_w(&self, s: &str, size: f32, weight: i32) -> f32 {
        measure(s, &Style { px: self.pt(size), weight }).0 as f32
    }

    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, parent: &ContainerVisual, s: &str, x: f32, cy: f32, size: f32, weight: i32, rgb: [u8; 3], op: f32, max_w: f32) -> f32 {
        if s.is_empty() || max_w < 4.0 {
            return 0.0;
        }
        let px = self.pt(size);
        let key = format!("{px}|{weight}|{rgb:?}|{}|{s}", max_w as i32);
        let hit = self.text_cache.get(&key).cloned();
        let (surf, w, h) = match hit {
            Some(v) => v,
            None => {
                let style = Style { px, weight };
                let (tw, th) = measure(s, &style);
                let tw = (tw + 2).min(max_w as i32).max(2);
                let Some(bmp) = render(s, &style, tw, th) else { return 0.0 };
                let Ok(sf) = self.gfx.surface_from_bgra(bmp.w, bmp.h, &recolor(&bmp, rgb)) else { return 0.0 };
                if self.text_cache.len() > 300 {
                    self.text_cache.clear();
                }
                let v = (sf, tw, th);
                self.text_cache.insert(key, v.clone());
                v
            }
        };
        self.sprite(parent, &surf, (x, cy - h as f32 / 2.0), (w as f32, h as f32), op);
        w as f32
    }

    fn sprite(&self, parent: &ContainerVisual, s: &CompositionDrawingSurface, (x, y): (f32, f32), (w, h): (f32, f32), op: f32) {
        let go = || -> windows_core::Result<()> {
            let b = self.comp.CreateSurfaceBrushWithSurface(s)?;
            b.SetStretch(CompositionStretch::Uniform)?;
            let v = self.comp.CreateSpriteVisual()?;
            v.SetBrush(&b)?;
            v.SetSize(Vector2 { X: w, Y: h })?;
            v.SetOffset(Vector3 { X: snap(x), Y: snap(y), Z: 0.0 })?;
            v.SetOpacity(op)?;
            parent.Children()?.InsertAtTop(&v)
        };
        let _ = go();
    }

    pub(super) fn rect(&self, parent: &ContainerVisual, r: Rect, radius: f32, c: Color) -> Option<SpriteVisual> {
        let go = || -> windows_core::Result<SpriteVisual> {
            let size = Vector2 { X: snap(r.0 + r.2) - snap(r.0), Y: snap(r.1 + r.3) - snap(r.1) };
            let v = self.comp.CreateSpriteVisual()?;
            v.SetSize(size)?;
            v.SetOffset(Vector3 { X: snap(r.0), Y: snap(r.1), Z: 0.0 })?;
            v.SetBrush(&self.comp.CreateColorBrushWithColor(c)?)?;
            if radius > 0.0 {
                let g = self.comp.CreateRoundedRectangleGeometry()?;
                g.SetSize(size)?;
                g.SetCornerRadius(Vector2 { X: radius, Y: radius })?;
                let clip = self.comp.CreateGeometricClip()?;
                clip.SetGeometry(&g)?;
                v.SetClip(&clip)?;
            }
            nacre_ui::gfx::crisp(&v)?;
            parent.Children()?.InsertAtTop(&v)?;
            Ok(v)
        };
        go().ok()
    }

    fn hairline(&self, parent: &ContainerVisual, x: f32, y: f32, w: f32) {
        let thick = self.dpi.round().max(1.0);
        self.rect(parent, (x, y, w, thick), 0.0, self.ink(self.tone(0.14, 0.19)));
    }

    #[allow(clippy::too_many_arguments)]
    fn sym(&mut self, parent: &ContainerVisual, s: Sym, cx: f32, cy: f32, size: f32, rgb: [u8; 3], op: f32) {
        let n = self.pt(size).max(8) as u32;
        let key = format!("sym|{s:?}|{n}|{rgb:?}");
        let hit = self.text_cache.get(&key).cloned();
        let (surf, w, h) = match hit {
            Some(v) => v,
            None => {
                let ink = |k: u32| symbols::crop_ink(&symbols::render(s, k, rgb), k, k);
                let Some((_, w0, h0)) = ink(n) else { return };
                let Some((cd, cw, ch)) = ink((n * n).div_ceil(w0.max(h0).max(1))) else { return };
                let Ok(sf) = self.gfx.surface_from_bgra(cw, ch, &cd) else { return };
                let v = (sf, cw as i32, ch as i32);
                self.text_cache.insert(key, v.clone());
                v
            }
        };
        self.sprite(parent, &surf, (cx - w as f32 / 2.0, cy - h as f32 / 2.0), (w as f32, h as f32), op);
    }

    #[allow(clippy::too_many_arguments)]
    fn glyph(&mut self, parent: &ContainerVisual, g: &str, cx: f32, cy: f32, size: f32, rgb: [u8; 3], op: f32) {
        let px = self.pt(size);
        let b = (px as f32 * 1.6).round() as i32;
        let key = format!("g|{px}|{rgb:?}|{g}");
        let hit = self.text_cache.get(&key).cloned();
        let (surf, w, h) = match hit {
            Some(v) => v,
            None => {
                let Some(bmp) = render_face(g, &Style { px, weight: 400 }, ICON_FACE, b, b) else { return };
                let Some((cd, cw, ch)) = symbols::crop_ink(&recolor(&bmp, rgb), bmp.w, bmp.h) else { return };
                let Ok(sf) = self.gfx.surface_from_bgra(cw, ch, &cd) else { return };
                let v = (sf, cw as i32, ch as i32);
                self.text_cache.insert(key, v.clone());
                v
            }
        };
        self.sprite(parent, &surf, (cx - w as f32 / 2.0, cy - h as f32 / 2.0), (w as f32, h as f32), op);
    }

    fn picture(&mut self, parent: &ContainerVisual, path: &str, cx: f32, cy: f32, size: f32, look: Look) {
        let tile = look == Look::App && prefs::get().dock_plates;
        let px = self.pt(if tile { size / iconplate::BODY } else { size });
        match self.pics.get(&self.gfx, path, px, look) {
            Some((s, w, h)) => self.sprite(parent, &s, (cx - w / 2.0, cy - h / 2.0), (w, h), 1.0),
            None => {
                let s = size * self.dpi;
                self.rect(parent, (cx - s / 2.0, cy - s / 2.0, s, s), s * 0.23, self.ink(0.07));
            }
        }
    }

    fn holder(&self, parent: &ContainerVisual, r: Rect) -> Option<ContainerVisual> {
        let go = || -> windows_core::Result<ContainerVisual> {
            let c = self.comp.CreateContainerVisual()?;
            c.SetOffset(Vector3 { X: snap(r.0), Y: snap(r.1), Z: 0.0 })?;
            c.SetSize(Vector2 { X: snap(r.2), Y: snap(r.3) })?;
            c.SetClip(&self.comp.CreateInsetClip()?)?;
            parent.Children()?.InsertAtTop(&c)?;
            Ok(c)
        };
        go().ok()
    }

    fn caret(&self, parent: &ContainerVisual, x: f32, cy: f32) {
        let d = self.dpi;
        let (w, h) = ((CARET_W * d).round().max(1.0), CARET_H * d);
        if let Some(v) = self.rect(parent, (x - w / 2.0, cy - h / 2.0, w, h), 0.0, self.ink(0.95)) {
            let _ = motion::blink(&self.comp, &v);
        }
    }

    pub(super) fn draw_header(&mut self, body: &ContainerVisual, width: f32, label: Option<(String, String)>) {
        let (d, fg) = (self.dpi, self.fg);
        let cy = lay::BAR / 2.0 * d;
        let (symbol, size) = mode_symbol(self.mode);
        self.sym(body, symbol, lay::SYMBOL_X * d, cy, size, fg, 0.74);
        let mut x0 = lay::TEXT_X;
        if let Some(t) = self.token {
            let name = token_title(t);
            let tw = self.text_w(name, T_SUB, 400) / d;
            let w = 9.0 + TOKEN_ICON + 6.0 + tw + 11.0;
            self.rect(body, (TOKEN_X * d, cy - PILL_H / 2.0 * d, w * d, PILL_H * d), PILL_R * d, self.picked());
            self.sym(body, token_symbol(t), (TOKEN_X + 9.0 + TOKEN_ICON / 2.0) * d, cy, TOKEN_ICON - 3.0, fg, 0.8);
            self.text(body, name, (TOKEN_X + 15.0 + TOKEN_ICON) * d, cy, T_SUB, 400, fg, 0.9, w * d);
            x0 = TOKEN_X + w + 9.0;
        }
        let mut right = if self.has_more() || self.top_icon().is_some() { 60.0 } else { lay::INSET };
        if let Some((_, key)) = label.as_ref().filter(|(_, k)| !k.is_empty()) {
            let kw = self.text_w(key, T_KEY, 500) / d + 14.0;
            let r = ((width - lay::INSET - kw) * d, cy - 11.0 * d, kw * d, 22.0 * d);
            self.rect(body, r, 6.0 * d, self.ink(0.12));
            self.text(body, key, r.0 + 7.0 * d, cy, T_KEY, 500, fg, 0.65, r.2);
            right = lay::INSET + kw + 10.0;
        }
        let room = (width - x0 - right).max(40.0);
        let Some(line) = self.holder(body, ((x0 - 4.0) * d, 0.0, (room + 4.0) * d, lay::BAR * d)) else { return };
        let from = 4.0 * d;
        self.field_at = (x0 * d, 0.0);
        if self.field.is_empty() {
            self.stops = vec![0.0];
            if self.token.is_none() {
                let hint = label.map(|(l, _)| l).unwrap_or_else(|| prefs::tr(self.mode.title()).to_string());
                self.text(&line, &hint, from, cy, T_HEAD, 500, fg, self.tone(0.74, 0.68), room * d);
            }
            self.caret(&line, from, cy);
            return;
        }
        let style = Style { px: self.pt(T_HEAD), weight: 500 };
        self.stops = stops(self.field.text(), &style);
        let at = |s: &[f32], i: usize| s.get(i).or(s.last()).copied().unwrap_or(0.0);
        let caret_x = at(&self.stops, self.field.caret());
        let slide = (caret_x - (room - 8.0) * d).max(0.0).round();
        self.field_at.1 = slide;
        if let Some((a, b)) = self.field.selection() {
            let (l, r) = (at(&self.stops, a), at(&self.stops, b));
            self.rect(&line, (from + l - slide, cy - CARET_H / 2.0 * d, r - l, CARET_H * d), 3.0 * d, prefs::accent_c(90));
        }
        let typed = self.field.text().to_string();
        let end = at(&self.stops, usize::MAX);
        self.text(&line, &typed, from - slide, cy, T_HEAD, 500, fg, self.tone(0.9, 1.0), end + 4.0 * d);
        if self.field.selection().is_none() {
            self.caret(&line, from + caret_x - slide, cy);
        }
        self.draw_completion(&line, from + end - slide, cy, room * d);
    }

    fn draw_completion(&mut self, line: &ContainerVisual, x: f32, cy: f32, room: f32) {
        let (d, fg) = (self.dpi, self.fg);
        if self.mode != Mode::Search || self.field.caret() < self.stops.len().saturating_sub(1) {
            return;
        }
        let Some(row) = self.rows.get(self.sel).cloned() else { return };
        let left = room - x;
        let down = PILL_DROP * d;
        if left < 60.0 * d {
            return;
        }
        match row.kind {
            RKind::Action(_) => {
                let s = format!("\u{2014} {}", prefs::tr("Jalankan"));
                self.text(line, &s, x + 8.0 * d, cy + down, T_SUB, 400, fg, 0.42, left - 8.0 * d);
            }
            RKind::App | RKind::File | RKind::Web => {
                let s = if row.kind == RKind::Web { format!("\u{2014} {}", prefs::tr("Pencarian web")) } else { format!("\u{2014} {}", row.title) };
                let tw = (self.text_w(&s, T_SUB, 400) + 2.0).min(left - (2.0 * PILL_PAD + 4.0) * d);
                let w = tw + 2.0 * PILL_PAD * d;
                self.rect(line, (x + 2.0 * d, cy - PILL_H / 2.0 * d, w, PILL_H * d), PILL_R * d, self.veil(0.25, 0.07));
                self.text(line, &s, x + (2.0 + PILL_PAD) * d, cy + down, T_SUB, 400, fg, self.tone(0.42, 0.5), tw);
            }
            _ => {}
        }
    }

    pub(super) fn has_more(&self) -> bool {
        matches!(self.mode, Mode::Apps | Mode::Files | Mode::Clipboard)
    }

    fn top_icon(&self) -> Option<&Row> {
        self.rows.get(self.sel).filter(|r| self.mode == Mode::Search && matches!(r.kind, RKind::App | RKind::File | RKind::Action(_)))
    }

    pub(super) fn draw_corner(&mut self, body: &ContainerVisual) {
        let (d, fg) = (self.dpi, self.fg);
        let (cx, cy) = (lay::TOP_ICON_X * d, lay::BAR / 2.0 * d);
        if let Some(row) = self.top_icon().cloned() {
            self.row_icon(body, &row, cx, cy, TOP_ICON);
        } else if self.has_more() {
            self.sym(body, Sym::More, cx, cy, MORE, fg, 0.74);
            let r = 16.0 * d;
            self.hits.push(((cx - r, cy - r, 2.0 * r, 2.0 * r), HitKind::More));
        }
    }

    pub(super) fn draw_chips(&mut self, body: &ContainerVisual) {
        let (d, fg) = (self.dpi, self.fg);
        let items = self.chip_items();
        if items.is_empty() {
            return;
        }
        let widths: Vec<f32> = items.iter().map(|(l, _)| self.text_w(l, T_SUB, 400) / d + 1.0).collect();
        let places = lay::chips(&widths);
        let over = places.last().map_or(0.0, |(x, w)| x + w - (lay::WIDTH - lay::INSET)).max(0.0);
        self.chip_scroll = self.chip_scroll.clamp(0.0, over);
        let Some(strip) = self.holder(body, (0.0, lay::CHIP_TOP * d, lay::WIDTH * d, lay::CHIP_H * d)) else { return };
        let bright = if self.awake { 0.75 } else { 0.42 };
        for (((label, kind), (x, w)), tw) in items.into_iter().zip(places).zip(widths) {
            let x = x - self.chip_scroll;
            let r: Rect = (x * d, 0.0, w * d, lay::CHIP_H * d);
            self.rect(&strip, r, lay::CHIP_R * d, self.veil(0.25, 0.08));
            self.text(&strip, &label, (x + (w - tw) / 2.0) * d, lay::CHIP_H / 2.0 * d, T_SUB, 400, fg, bright, r.2);
            self.hits.push(((r.0, lay::CHIP_TOP * d, r.2, r.3), kind));
        }
    }

    pub(super) fn view_top(&self) -> f32 {
        if self.chip_items().is_empty() { lay::BAR + 1.0 } else { lay::CHIP_TOP + lay::CHIP_H + 4.0 }
    }

    pub(super) fn draw_body(&mut self, body: &ContainerVisual, bottom: f32) {
        let d = self.dpi;
        self.hairline(body, lay::INSET * d, lay::BAR * d, (lay::WIDTH - 2.0 * lay::INSET) * d);
        self.draw_chips(body);
        let top = self.view_top();
        let Some(area) = self.holder(body, (0.0, top * d, lay::WIDTH * d, (bottom - top) * d)) else { return };
        if self.rows.is_empty() {
            let msg = match self.mode {
                Mode::Clipboard => prefs::tr("Belum ada yang disalin dalam 8 jam terakhir."),
                Mode::Files if self.field.is_empty() => prefs::tr("Belum ada berkas terbaru."),
                Mode::Apps => prefs::tr("Tidak ada aplikasi"),
                _ => prefs::tr("Tidak ada hasil"),
            };
            let w = self.text_w(msg, T_SUB, 400);
            let mid = self.first_row() + lay::ROW_H / 2.0 - top;
            self.text(&area, msg, (lay::WIDTH * d - w) / 2.0, mid * d, T_SUB, 400, self.fg, 0.5, lay::WIDTH * d);
            return;
        }
        let down = top + self.scroll;
        if let Some(y) = self.plan.line {
            self.hairline(&area, 0.0, (y - down) * d, lay::WIDTH * d);
        }
        for (i, title) in self.heads.clone() {
            if let Some(y) = self.plan.heads.iter().find(|h| h.0 == i).map(|h| h.1 - down) {
                self.text(&area, &title, lay::INSET * d, (y + lay::HEAD / 2.0 + 2.0) * d, T_LABEL, 600, self.fg, 0.5, lay::WIDTH * d / 2.0);
            }
        }
        let grid = self.as_grid();
        let last = self.rows.len().min(self.plan.cells.len());
        for i in 0..last {
            let (Some(cell), Some(row)) = (self.plan.cells.get(i).copied(), self.rows.get(i).cloned()) else { break };
            let (y, reach) = (cell.y - down, if grid { 12.0 } else { 0.0 });
            if y + cell.h < 0.0 || y - reach > bottom - top {
                continue;
            }
            let at = Cell { y, ..cell };
            let spots = self.hits.len();
            if grid {
                self.draw_tile(&area, &row, &at, i);
            } else {
                self.draw_row(&area, &row, &at, i);
            }
            for h in self.hits.iter_mut().skip(spots) {
                let (y0, y1) = ((h.0 .1 + top * d).max(top * d), (h.0 .1 + h.0 .3 + top * d).min(bottom * d));
                h.0 .1 = y0;
                h.0 .3 = (y1 - y0).max(0.0);
            }
        }
    }

    fn draw_tile(&mut self, area: &ContainerVisual, row: &Row, at: &Cell, i: usize) {
        let (d, fg) = (self.dpi, self.fg);
        let mid = at.x + at.w / 2.0;
        if i == self.sel && self.keyed {
            let r = ((at.x + 8.0) * d, (at.y - 7.0) * d, (at.w - 16.0) * d, (at.h - 6.0) * d);
            self.rect(area, r, 14.0 * d, self.picked());
        }
        let icon_y = (at.y + lay::ICON / 2.0) * d;
        match self.thumb_for(&row.path, lay::ICON * d).filter(|_| row.kind == RKind::File) {
            Some((s, w, h)) => self.sprite(area, &s, (mid * d - w / 2.0, icon_y - h / 2.0), (w, h), 1.0),
            None => self.picture(area, &row.path, mid * d, icon_y, lay::ICON, if row.kind == RKind::App { Look::App } else { Look::File }),
        }
        let room = (at.w - 8.0) * d;
        let w = (self.text_w(&row.title, T_LABEL, 500) + 2.0).min(room);
        self.text(area, &row.title, mid * d - w / 2.0, (at.y + LABEL_DOWN) * d, T_LABEL, 500, fg, 0.9, room);
        self.hits.push(((at.x * d, (at.y - 8.0) * d, at.w * d, at.h * d), HitKind::Pickable(i)));
    }

    fn row_icon(&mut self, area: &ContainerVisual, row: &Row, cx: f32, cy: f32, size: f32) {
        let s = size * self.dpi;
        let k = size / ROW_ICON;
        let tile: Rect = (cx - s / 2.0, cy - s / 2.0, s, s);
        let white = [255, 255, 255];
        match &row.kind {
            RKind::App => self.picture(area, &row.path, cx, cy, size, Look::App),
            RKind::File => self.picture(area, &row.path, cx, cy, size, if row.visual { Look::Photo } else { Look::File }),
            RKind::Calc => {
                self.rect(area, tile, s * 0.23, Color { A: 255, R: 255, G: 149, B: 0 });
                self.glyph(area, "\u{E8EF}", cx, cy, 16.0 * k, white, 1.0);
            }
            RKind::Web => {
                self.rect(area, tile, s * 0.23, prefs::accent_c(255));
                self.glyph(area, "\u{E774}", cx, cy, 16.0 * k, white, 1.0);
            }
            RKind::Action(_) => {
                let (g, c) = action_glyph(&row.path);
                self.rect(area, tile, s * 0.23, Color { A: 255, R: c[0], G: c[1], B: c[2] });
                self.glyph(area, g, cx, cy, 16.0 * k, white, 1.0);
            }
            RKind::TaskAdd => {
                self.rect(area, tile, s / 2.0, prefs::accent_c(255));
                self.sym(area, Sym::Plus, cx, cy, 12.0, white, 1.0);
            }
            RKind::Task(_) => {
                let r = s * 0.36;
                if row.path == "1" {
                    self.rect(area, (cx - r, cy - r, 2.0 * r, 2.0 * r), r, Color { A: 255, R: 48, G: 209, B: 88 });
                    self.sym(area, Sym::Check, cx, cy, 11.0, white, 1.0);
                } else {
                    self.glyph(area, "\u{EA3A}", cx, cy, 22.0, self.fg, 0.5);
                }
            }
            RKind::Clip => match nacre_core::clipstack::parse_color(&row.path) {
                Some(c) => {
                    self.rect(area, tile, s * 0.23, Color { A: 255, R: c[0], G: c[1], B: c[2] });
                }
                None => self.sym(area, Sym::Doc, cx, cy, 25.0 * k, self.fg, 0.74),
            },
            RKind::ClipImage(id, ..) => match self.clip_thumb(*id, s) {
                Some((p, w, h)) => self.sprite(area, &p, (cx - w / 2.0, cy - h / 2.0), (w, h), 1.0),
                None => self.sym(area, Sym::Photo, cx, cy, 26.0 * k, self.fg, 0.7),
            },
        }
    }

    fn clip_thumb(&mut self, id: u64, side: f32) -> Option<(CompositionDrawingSurface, f32, f32)> {
        let key = format!("clip:{id}");
        if !self.thumb_surf.contains_key(&key) {
            let b = clipboard::thumb(id)?;
            let s = self.gfx.surface_from_bgra(b.w, b.h, &b.bgra).ok()?;
            self.thumb_surf.insert(key.clone(), (s, b.w, b.h));
        }
        let (s, w, h) = self.thumb_surf.get(&key)?.clone();
        let k = (side * 1.2 / w.max(1) as f32).min(side / h.max(1) as f32);
        Some((s, (w as f32 * k).round(), (h as f32 * k).round()))
    }

    fn draw_row(&mut self, area: &ContainerVisual, row: &Row, at: &Cell, i: usize) {
        let (d, fg) = (self.dpi, self.fg);
        let r = self.scaled(at);
        let chosen = i == self.sel;
        if chosen {
            self.rect(area, r, lay::ROW_R * d, self.picked());
        }
        let cy = r.1 + r.3 / 2.0;
        self.row_icon(area, row, ROW_ICON_X * d, cy, ROW_ICON);
        let mut end = END_X + 12.0;
        match row.kind {
            RKind::Action(a) => end = self.draw_action_end(area, a, cy, chosen),
            RKind::Clip | RKind::ClipImage(..) => end = self.draw_clip_end(area, i, cy, chosen),
            _ => {}
        }
        let room = (end - 10.0 - ROW_TEXT_X) * d;
        let x = ROW_TEXT_X * d;
        if row.sub.is_empty() {
            self.text(area, &row.title, x, cy, T_TITLE, 400, fg, 0.92, room);
        } else {
            self.text(area, &row.title, x, cy - TITLE_UP * d, T_TITLE, 400, fg, 0.92, room);
            self.draw_details(area, row, x, cy + SUB_DOWN * d, room);
        }
        self.hits.push((r, HitKind::Pickable(i)));
    }

    fn draw_details(&mut self, area: &ContainerVisual, row: &Row, x: f32, cy: f32, room: f32) {
        let (d, fg, op) = (self.dpi, self.fg, self.tone(0.5, 0.55));
        if row.place.is_empty() {
            self.text(area, &row.sub, x, cy, T_SUB, 400, fg, op, room);
            return;
        }
        let lead = format!("{} \u{00B7} ", row.sub);
        let w = self.text(area, &lead, x, cy, T_SUB, 400, fg, op, room);
        let left = room - w - 20.0 * d;
        if left > 24.0 * d {
            self.sym(area, Sym::FolderLine, x + w + 8.0 * d, cy, 13.0, fg, op);
            self.text(area, &row.place, x + w + 20.0 * d, cy, T_SUB, 400, fg, op, left);
        }
    }

    fn draw_action_end(&mut self, area: &ContainerVisual, a: usize, cy: f32, chosen: bool) -> f32 {
        let (d, fg) = (self.dpi, self.fg);
        self.sym(area, Sym::PlayLine, END_X * d, cy, 12.0, fg, 0.7);
        let start = END_X - 16.0;
        let editing = self.editing == Some(a);
        let key = ACTIONS.get(a).map(|a| model::key_of(a, &self.quick).to_string()).unwrap_or_default();
        let label = match (editing, key.is_empty()) {
            (true, _) => format!("{}|", self.edit_buf),
            (false, true) if chosen => prefs::tr("Tambah kunci cepat").to_string(),
            (false, true) => return start,
            _ => key,
        };
        let w = self.text_w(&label, T_KEY, 500) / d + 12.0;
        let r: Rect = ((start - w) * d, cy - 9.0 * d, w * d, 18.0 * d);
        self.rect(area, r, 5.0 * d, self.ink(if editing { 0.28 } else { 0.12 }));
        self.text(area, &label, r.0 + 6.0 * d, cy, T_KEY, 500, fg, 0.7, r.2);
        start - w
    }

    fn draw_clip_end(&mut self, area: &ContainerVisual, i: usize, cy: f32, chosen: bool) -> f32 {
        let (d, fg) = (self.dpi, self.fg);
        let half = COPY / 2.0 * d;
        let round = |cx: f32| (cx - half, cy - half, 2.0 * half, 2.0 * half);
        let copy = round(END_X * d);
        self.rect(area, copy, half, self.ink(self.tone(0.10, 0.19)));
        self.sym(area, Sym::Docs, END_X * d, cy, 13.0, fg, 0.85);
        self.hits.push((copy, HitKind::CopyRow(i)));
        let pinned = i < self.pinned;
        if !pinned && !chosen {
            return END_X - 16.0;
        }
        let pin_x = END_X - 32.0;
        let pin = round(pin_x * d);
        let (back, ink) = if pinned { (prefs::accent_c(255), [255, 255, 255]) } else { (self.ink(self.tone(0.10, 0.19)), fg) };
        self.rect(area, pin, half, back);
        self.glyph(area, if pinned { "\u{E77A}" } else { "\u{E718}" }, pin_x * d, cy, 12.0, ink, 0.9);
        self.hits.push((pin, HitKind::PinRow(i)));
        pin_x - 16.0
    }

    pub(super) fn draw_buttons(&mut self) {
        let fg = self.fg;
        let side = self.side.clone();
        self.circles.clear();
        self.glows.clear();
        if let Ok(k) = side.Children() {
            let _ = k.RemoveAll();
        }
        for (i, m) in super::BUTTONS.into_iter().enumerate() {
            let r = self.scaled(&lay::button(i));
            let Ok(cv) = self.comp.CreateContainerVisual() else { continue };
            let _ = side.Children().and_then(|k| k.InsertAtTop(&cv));
            let base = GlassParams::dark((r.2, r.3), r.2 / 2.0);
            if let Ok(p) = GlassPanel::new(&self.comp, &cv, prefs::apply(base, &prefs::spot_look())) {
                let _ = p.set_tier(self.popup.panel.tier());
                let _ = p.set_rect(r.0, r.1, r.2, r.3);
                let _ = p.set_radius(r.2 / 2.0);
                self.circles.push(p);
            }
            if let Some(g) = self.rect(&cv, r, r.2 / 2.0, self.ink(0.10)) {
                let _ = g.SetOpacity(0.0);
                self.glows.push(g);
            }
            let center = Vector3 { X: r.0 + r.2 / 2.0, Y: r.1 + r.3 / 2.0, Z: 0.0 };
            let (symbol, size) = mode_symbol(m);
            self.sym(&cv, symbol, center.X, center.Y, size, fg, 0.85);
            if !prefs::get().reduce_motion {
                let _ = motion::pop_in(&self.comp, &cv, center, 0.55, 1.04, i as u32 * 24, 280);
            }
        }
    }

    pub(super) fn show_glow(&self) {
        for (g, m) in self.glows.iter().zip(super::BUTTONS) {
            let to = if self.hover_mode == Some(m) { 1.0 } else { 0.0 };
            let _ = motion::scalar(&self.comp, g, "Opacity", g.Opacity().unwrap_or(0.0), to, 120);
            let _ = g.SetOpacity(to);
        }
    }

    pub(super) fn fade_content(&self, content: &ContainerVisual) {
        let go = || -> windows_core::Result<()> {
            let a = self.comp.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrame(0.0, 0.0)?;
            a.InsertKeyFrame(0.25, 0.0)?;
            a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &motion::ease(&self.comp)?)?;
            a.SetDuration(windows::Foundation::TimeSpan { Duration: 260 * 10_000 })?;
            content.cast::<windows::UI::Composition::CompositionObject>()?.StartAnimation(&windows_core::HSTRING::from("Opacity"), &a)
        };
        let _ = go();
    }
}
