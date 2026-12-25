use nacre_core::finder::tones::Rgb;
use nacre_core::finder::{words, Area};
use nacre_core::lift::{render_cast, Cast};
use nacre_core::symbols::{self, Sym};
use nacre_core::finder::rename::slide;
use nacre_core::spotfield::Field;
use nacre_platform::text::{measure, render, snap, stops, Style};
use nacre_ui::gfx::Gfx;
use std::collections::HashMap;
use windows::UI::Color;
use windows::UI::Composition::{CompositionDrawingSurface, CompositionLinearGradientBrush, CompositionStretch, Compositor, ContainerVisual, SpriteVisual};
use windows_core::Result;
use windows_numerics::{Vector2, Vector3};

const KEEP: usize = 1600;

type Stamp = (CompositionDrawingSurface, f32, f32);

#[derive(Clone, Copy)]
pub struct Pen {
    pub size: f32,
    pub weight: i32,
    pub rgb: Rgb,
}

pub fn pen(size: f32, weight: i32, rgb: Rgb) -> Pen {
    Pen { size, weight, rgb }
}

pub struct Ink {
    pub comp: Compositor,
    pub gfx: Gfx,
    pub d: f32,
    stamps: HashMap<String, Stamp>,
    widths: HashMap<String, f32>,
}

pub fn colour(rgb: Rgb, a: f32) -> Color {
    Color { A: (a.clamp(0.0, 1.0) * 255.0).round() as u8, R: rgb[0], G: rgb[1], B: rgb[2] }
}

pub fn point(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

pub fn extent(w: f32, h: f32) -> Vector2 {
    Vector2 { X: w.max(0.0), Y: h.max(0.0) }
}

impl Ink {
    pub fn new(comp: &Compositor, d: f32) -> Result<Ink> {
        Ok(Ink { comp: comp.clone(), gfx: Gfx::shared(comp)?, d, stamps: HashMap::new(), widths: HashMap::new() })
    }

    pub fn scale(&mut self, d: f32) {
        self.d = d;
        self.stamps.clear();
        self.widths.clear();
    }

    pub fn px(&self, v: f32) -> f32 {
        snap(v * self.d)
    }

    fn style(&self, size: f32, weight: i32) -> Style {
        Style { px: (size * self.d).round() as i32, weight }
    }

    pub fn place(&self, v: &ContainerVisual, a: Area) -> Result<()> {
        let (x, y) = (self.px(a.x), self.px(a.y));
        v.SetOffset(point(x, y))?;
        v.SetSize(extent(self.px(a.right()) - x, self.px(a.bottom()) - y))
    }

    pub fn layer(&self, parent: &ContainerVisual) -> Result<ContainerVisual> {
        let v = self.comp.CreateContainerVisual()?;
        parent.Children()?.InsertAtTop(&v)?;
        Ok(v)
    }

    pub fn group(&self, parent: &ContainerVisual, a: Area, clip: bool) -> Result<ContainerVisual> {
        let v = self.layer(parent)?;
        self.place(&v, a)?;
        if clip {
            v.SetClip(&self.comp.CreateInsetClip()?)?;
        }
        Ok(v)
    }

    pub fn rect(&self, parent: &ContainerVisual, a: Area, radius: f32, rgb: Rgb, alpha: f32) -> Option<SpriteVisual> {
        let go = || -> Result<SpriteVisual> {
            let v = self.comp.CreateSpriteVisual()?;
            let (x, y) = (self.px(a.x), self.px(a.y));
            let size = extent(self.px(a.right()) - x, self.px(a.bottom()) - y);
            v.SetOffset(point(x, y))?;
            v.SetSize(size)?;
            v.SetBrush(&self.comp.CreateColorBrushWithColor(colour(rgb, alpha))?)?;
            if radius > 0.0 {
                let r = (radius * self.d).min(size.X.min(size.Y) / 2.0);
                let shape = self.comp.CreateRoundedRectangleGeometry()?;
                shape.SetSize(size)?;
                shape.SetCornerRadius(extent(r, r))?;
                v.SetClip(&self.comp.CreateGeometricClipWithGeometry(&shape)?)?;
            }
            nacre_ui::gfx::crisp(&v)?;
            parent.Children()?.InsertAtTop(&v)?;
            Ok(v)
        };
        go().ok()
    }

    pub fn hair(&self, parent: &ContainerVisual, a: Area, rgb: Rgb) -> Option<SpriteVisual> {
        let thin = self.d.round().max(1.0) / self.d;
        let a = if a.w > a.h { Area { h: thin, ..a } } else { Area { w: thin, ..a } };
        self.rect(parent, a, 0.0, rgb, 1.0)
    }

    pub fn fade_brush(&self, rgb: Rgb) -> Result<CompositionLinearGradientBrush> {
        let brush = self.comp.CreateLinearGradientBrush()?;
        brush.SetStartPoint(extent(0.0, 0.0))?;
        brush.SetEndPoint(extent(0.0, 1.0))?;
        for (at, a) in [(0.0, 0.96), (0.55, 0.86), (0.8, 0.5), (1.0, 0.0)] {
            brush.ColorStops()?.Append(&self.comp.CreateColorGradientStopWithOffsetAndColor(at, colour(rgb, a))?)?;
        }
        Ok(brush)
    }

    pub fn fade(&self, parent: &ContainerVisual, rgb: Rgb) -> Result<SpriteVisual> {
        let v = self.comp.CreateSpriteVisual()?;
        v.SetBrush(&self.fade_brush(rgb)?)?;
        parent.Children()?.InsertAtTop(&v)?;
        Ok(v)
    }

    pub fn shadow(&self, parent: &ContainerVisual, a: Area, radius: f32, cast: &Cast) -> Result<SpriteVisual> {
        let l = render_cast(radius, self.d, cast);
        let src = self.comp.CreateSurfaceBrushWithSurface(&self.gfx.surface_from_bgra(l.side, l.side, &l.bgra)?)?;
        src.SetStretch(CompositionStretch::Fill)?;
        let grid = self.comp.CreateNineGridBrush()?;
        grid.SetSource(&src)?;
        let m = l.margin as f32;
        let (x, y) = (self.px(a.x), self.px(a.y));
        let least = (self.px(a.right()) - x).min(self.px(a.bottom()) - y);
        grid.SetInsets(l.inset.min((least / 2.0 + m).floor()))?;
        let v = self.comp.CreateSpriteVisual()?;
        v.SetBrush(&grid)?;
        v.SetOffset(point(x - m, y - m))?;
        v.SetSize(extent(self.px(a.right()) - x + 2.0 * m, self.px(a.bottom()) - y + 2.0 * m))?;
        parent.Children()?.InsertAtTop(&v)?;
        Ok(v)
    }

    pub fn image(&self, parent: &ContainerVisual, s: &CompositionDrawingSurface, (x, y): (f32, f32), (w, h): (f32, f32), alpha: f32) -> Option<SpriteVisual> {
        let go = || -> Result<SpriteVisual> {
            let b = self.comp.CreateSurfaceBrushWithSurface(s)?;
            b.SetStretch(CompositionStretch::Uniform)?;
            let v = self.comp.CreateSpriteVisual()?;
            v.SetBrush(&b)?;
            v.SetSize(extent(w, h))?;
            v.SetOffset(point(snap(x), snap(y)))?;
            v.SetOpacity(alpha)?;
            parent.Children()?.InsertAtTop(&v)?;
            Ok(v)
        };
        go().ok()
    }

    pub fn width(&mut self, s: &str, size: f32, weight: i32) -> f32 {
        let key = format!("{size}|{weight}|{s}");
        if let Some(w) = self.widths.get(&key) {
            return *w;
        }
        let w = measure(s, &self.style(size, weight)).0 as f32 / self.d;
        if self.widths.len() > 4 * KEEP {
            self.widths.clear();
        }
        self.widths.insert(key, w);
        w
    }

    pub fn middle(&mut self, s: &str, size: f32, weight: i32, room: f32) -> String {
        if self.width(s, size, weight) <= room {
            return s.to_string();
        }
        let style = self.style(size, weight);
        let d = self.d;
        words::middle(s, &|t| measure(t, &style).0 as f32 / d, room)
    }

    pub fn wrap(&mut self, s: &str, size: f32, weight: i32, room: f32) -> Vec<String> {
        if self.width(s, size, weight) <= room {
            return vec![s.to_string()];
        }
        let style = self.style(size, weight);
        let d = self.d;
        words::wrap(s, &|t| measure(t, &style).0 as f32 / d, room)
    }

    fn keep(&mut self, key: String, s: Stamp) -> Stamp {
        if self.stamps.len() > KEEP {
            self.stamps.clear();
        }
        self.stamps.insert(key, s.clone());
        s
    }

    fn stamp(&mut self, s: &str, p: Pen, room: f32) -> Option<Stamp> {
        let style = self.style(p.size, p.weight);
        let most = (room * self.d) as i32;
        let key = format!("{}|{}|{:?}|{most}|{s}", style.px, style.weight, p.rgb);
        if let Some(v) = self.stamps.get(&key) {
            return Some(v.clone());
        }
        let (w, h) = measure(s, &style);
        let w = (w + 2).min(most).max(2);
        let b = render(s, &style, w, h)?;
        let mut px = b.bgra;
        for c in px.as_chunks_mut::<4>().0 {
            let a = c[3] as u32;
            for (v, k) in c.iter_mut().zip([p.rgb[2], p.rgb[1], p.rgb[0]]) {
                *v = (k as u32 * a / 255) as u8;
            }
        }
        let surface = self.gfx.surface_from_bgra(b.w, b.h, &px).ok()?;
        Some(self.keep(key, (surface, w as f32, h as f32)))
    }

    pub fn text(&mut self, parent: &ContainerVisual, s: &str, x: f32, cy: f32, p: Pen, room: f32) -> f32 {
        if s.is_empty() || room < 3.0 {
            return 0.0;
        }
        let Some((surface, w, h)) = self.stamp(s, p, room) else { return 0.0 };
        self.image(parent, &surface, (x * self.d, cy * self.d - h / 2.0), (w, h), 1.0);
        w / self.d
    }

    pub fn text_mid(&mut self, parent: &ContainerVisual, s: &str, cx: f32, cy: f32, p: Pen, room: f32) -> f32 {
        let w = self.width(s, p.size, p.weight).min(room);
        self.text(parent, s, cx - w / 2.0, cy, p, room)
    }

    pub fn text_end(&mut self, parent: &ContainerVisual, s: &str, right: f32, cy: f32, p: Pen, room: f32) -> f32 {
        let w = self.width(s, p.size, p.weight).min(room);
        self.text(parent, s, right - w, cy, p, room)
    }

    pub fn sym(&mut self, parent: &ContainerVisual, s: Sym, cx: f32, cy: f32, size: f32, rgb: Rgb) -> Option<SpriteVisual> {
        let n = ((size * self.d).round() as u32).max(5);
        let key = format!("sym|{s:?}|{n}|{rgb:?}");
        let (surface, w, h) = match self.stamps.get(&key) {
            Some(v) => v.clone(),
            None => {
                let ink = |k: u32| symbols::crop_ink(&symbols::render(s, k, rgb), k, k);
                let (_, w, h) = ink(n)?;
                let (px, w, h) = ink((n * n).div_ceil(w.max(h).max(1)))?;
                let surface = self.gfx.surface_from_bgra(w, h, &px).ok()?;
                self.keep(key, (surface, w as f32, h as f32))
            }
        };
        self.image(parent, &surface, (cx * self.d - w / 2.0, cy * self.d - h / 2.0), (w, h), 1.0)
    }

    pub fn raw(&mut self, key: &str, make: impl FnOnce() -> (u32, u32, Vec<u8>)) -> Option<Stamp> {
        if let Some(v) = self.stamps.get(key) {
            return Some(v.clone());
        }
        let (w, h, px) = make();
        let surface = self.gfx.surface_from_bgra(w, h, &px).ok()?;
        Some(self.keep(key.to_string(), (surface, w as f32, h as f32)))
    }

    pub fn ring(&self, parent: &ContainerVisual, a: Area, radius: f32, rgb: Rgb) {
        let go = || -> Result<()> {
            let (x, y) = (self.px(a.x), self.px(a.y));
            let size = extent(self.px(a.right()) - x, self.px(a.bottom()) - y);
            let thick = 3.0 * self.d;
            let shape = self.comp.CreateRoundedRectangleGeometry()?;
            shape.SetOffset(extent(thick / 2.0, thick / 2.0))?;
            shape.SetSize(extent(size.X + thick, size.Y + thick))?;
            let r = (radius * self.d + thick / 2.0).min((size.Y + thick) / 2.0);
            shape.SetCornerRadius(extent(r, r))?;
            let line = self.comp.CreateSpriteShapeWithGeometry(&shape)?;
            line.SetStrokeBrush(&self.comp.CreateColorBrushWithColor(colour(rgb, 0.45))?)?;
            line.SetStrokeThickness(thick)?;
            let v = self.comp.CreateShapeVisual()?;
            v.Shapes()?.Append(&line)?;
            v.SetSize(extent(size.X + 2.0 * thick, size.Y + 2.0 * thick))?;
            v.SetOffset(point(x - thick, y - thick))?;
            parent.Children()?.InsertAtTop(&v)
        };
        let _ = go();
    }

    pub fn marks(&self, s: &str, p: Pen) -> Vec<f32> {
        stops(s, &self.style(p.size, p.weight)).into_iter().map(|v| v / self.d).collect()
    }

    pub fn field(&mut self, parent: &ContainerVisual, a: Area, (f, typing): (&Field, bool), p: Pen, hint: (&str, Rgb), pick: Rgb) {
        let Ok(line) = self.group(parent, Area { x: a.x - 2.0, w: a.w + 4.0, ..a }, true) else { return };
        let cy = a.h / 2.0;
        let tall = p.size * 1.32;
        if f.is_empty() {
            self.text(&line, hint.0, 2.0, cy, Pen { rgb: hint.1, ..p }, a.w);
        }
        let at = self.marks(f.text(), p);
        let stop = |i: usize| at.get(i).or(at.last()).copied().unwrap_or(0.0);
        let slide = if typing { slide(stop(f.caret()), a.w) } else { 0.0 };
        if let Some((from, to)) = f.selection().filter(|_| typing) {
            self.rect(&line, Area::new(2.0 + stop(from) - slide, cy - tall / 2.0, stop(to) - stop(from), tall), 0.0, pick, 0.32);
        }
        let whole = stop(usize::MAX);
        if !f.is_empty() {
            self.text(&line, f.text(), 2.0 - slide, cy, p, whole + 4.0);
        }
        if typing && f.selection().is_none() {
            let wide = (1.4 * self.d).round().max(1.0) / self.d;
            if let Some(v) = self.rect(&line, Area::new(2.0 + stop(f.caret()) - slide - wide / 2.0, cy - tall / 2.0, wide, tall), 0.0, p.rgb, 0.95) {
                let _ = crate::motion::blink(&self.comp, &v);
            }
        }
    }
}
