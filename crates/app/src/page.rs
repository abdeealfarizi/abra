use nacre_core::lens::edge;
use nacre_core::lights::{blend, Layer};
use nacre_core::symbols::{self, Sym};
use nacre_platform::text::{self, Style};
use nacre_ui::gfx::Gfx;
use windows::UI::Composition::{CompositionStretch, Compositor, SpriteVisual};
use windows_numerics::Vector2;

pub type Rgb = [u8; 3];
pub type Rect = (f32, f32, f32, f32);

pub struct Page {
    pub px: Vec<u8>,
    pub w: u32,
    pub h: u32,
    pub dpi: f32,
}

pub fn inside(r: Rect, x: f32, y: f32) -> bool {
    x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
}

fn capital_middle(face: &str, style: &Style) -> f32 {
    let half = style.px as f32 * 0.7;
    let Some(m) = text::render_face("H", style, face, style.px * 2, (style.px as f32 * 1.4).ceil() as i32) else { return half };
    let row = (m.w * 4) as usize;
    let inked = |r: &[u8]| r.iter().any(|v| *v > 96);
    let first = m.bgra.chunks(row).position(inked);
    let last = m.bgra.chunks(row).rposition(inked);
    first.zip(last).map_or(half, |(a, b)| (a + b + 1) as f32 / 2.0)
}

impl Page {
    pub fn new(w: u32, h: u32, dpi: f32) -> Page {
        Page { px: vec![0u8; (w * h * 4) as usize], w, h, dpi }
    }

    pub fn put(&mut self, bgra: &[u8], w: u32, h: u32, x: f32, y: f32, tint: Option<Rgb>) {
        let at = ((x * self.dpi).round() as i32, (y * self.dpi).round() as i32);
        blend(&mut self.px, self.w, self.h, &[Layer { bgra, w, h, x: at.0, y: at.1, tint }]);
    }

    fn fitted(&self, t: &str, style: &Style, face: &str, room: f32) -> (String, i32) {
        let room = (room * self.dpi) as i32;
        let mut s = t.to_string();
        let mut width = text::measure_face(&s, style, face).0;
        while width > room && !s.is_empty() {
            s.pop();
            let cut = format!("{}\u{2026}", s.trim_end_matches(['\u{2026}', ' ']));
            width = text::measure_face(&cut, style, face).0;
            if width <= room {
                return (cut, width);
            }
        }
        (s, width)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn line(&mut self, t: &str, size: f32, weight: i32, ink: Rgb, x: f32, y: f32, align: f32, room: f32) -> f32 {
        self.line_in(text::text_face(), t, size, weight, ink, x, y, align, room)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn line_in(&mut self, face: &str, t: &str, size: f32, weight: i32, ink: Rgb, x: f32, y: f32, align: f32, room: f32) -> f32 {
        let style = Style { px: (size * self.dpi).round() as i32, weight };
        let (t, width) = self.fitted(t, &style, face, room);
        let height = (style.px as f32 * 1.4).ceil() as i32;
        if let Some(m) = text::render_face(&t, &style, face, width + 2, height) {
            self.put(&m.bgra, m.w, m.h, x - width as f32 * align / self.dpi, y, Some(ink));
        }
        width as f32 / self.dpi
    }

    #[allow(clippy::too_many_arguments)]
    pub fn cap(&mut self, t: &str, size: f32, weight: i32, (ink, alpha): (Rgb, f32), x: f32, cy: f32, align: f32, room: f32) -> f32 {
        let face = text::text_face();
        let style = Style { px: (size * self.dpi).round() as i32, weight };
        let (t, width) = self.fitted(t, &style, face, room);
        let height = (style.px as f32 * 1.4).ceil() as i32;
        let Some(mut m) = text::render_face(&t, &style, face, width + 2, height) else { return 0.0 };
        for v in &mut m.bgra {
            *v = (*v as f32 * alpha).round() as u8;
        }
        let y = (cy * self.dpi - capital_middle(face, &style)).round() / self.dpi;
        self.put(&m.bgra, m.w, m.h, x - width as f32 * align / self.dpi, y, Some(ink));
        width as f32 / self.dpi
    }

    pub fn width(&self, t: &str, size: f32, weight: i32) -> f32 {
        text::measure_face(t, &Style { px: (size * self.dpi).round() as i32, weight }, text::text_face()).0 as f32 / self.dpi
    }

    pub fn sym(&mut self, s: Sym, cx: f32, cy: f32, size: f32, (ink, alpha): (Rgb, f32)) {
        let n = ((size * self.dpi).round() as u32).max(5);
        let draw = |k: u32| symbols::crop_ink(&symbols::render(s, k, [255; 3]), k, k);
        let Some((_, w, h)) = draw(n) else { return };
        let Some((mut px, w, h)) = draw((n * n).div_ceil(w.max(h).max(1))) else { return };
        for v in &mut px {
            *v = (*v as f32 * alpha).round() as u8;
        }
        self.put(&px, w, h, cx - w as f32 / 2.0 / self.dpi, cy - h as f32 / 2.0 / self.dpi, Some(ink));
    }

    pub fn dab(&mut self, cx: f32, cy: f32, r: f32, (ink, alpha): (Rgb, f32), inside: impl Fn(f32, f32) -> bool) {
        const SS: u32 = 5;
        let n = (2.0 * r * self.dpi).ceil() as u32;
        let mut mask = Vec::with_capacity((n * n * 4) as usize);
        for i in 0..n * n {
            let hits = (0..SS * SS).filter(|k| {
                let at = |cell: u32, sub: u32| (cell as f32 + (sub as f32 + 0.5) / SS as f32 - n as f32 / 2.0) / self.dpi;
                inside(at(i % n, k % SS), at(i / n, k / SS))
            });
            mask.extend([(hits.count() as f32 / (SS * SS) as f32 * alpha * 255.0).round() as u8; 4]);
        }
        let half = n as f32 / 2.0 / self.dpi;
        self.put(&mask, n, n, cx - half, cy - half, Some(ink));
    }

    pub fn put_round(&mut self, mut px: Vec<u8>, (w, h): (u32, u32), (x, y): (f32, f32), radius: f32) {
        let r = radius * self.dpi;
        let near = r.ceil() as u32;
        for cy in (0..h).filter(|v| *v < near || v + near >= h) {
            for cx in (0..w).filter(|v| *v < near || v + near >= w) {
                let (depth, ..) = edge(cx as f32 + 0.5, cy as f32 + 0.5, w as f32, h as f32, r);
                let a = (depth + 0.5).clamp(0.0, 1.0);
                let i = ((cy * w + cx) * 4) as usize;
                if let Some(c) = px.get_mut(i..i + 4) {
                    c.iter_mut().for_each(|v| *v = (*v as f32 * a).round() as u8);
                }
            }
        }
        self.put(&px, w, h, x, y, None);
    }

    pub fn rounded(&mut self, r: Rect, radius: f32, rgb: Rgb, alpha: f32) {
        self.shape(r, radius, rgb, alpha, None);
    }

    pub fn ring(&mut self, r: Rect, radius: f32, rgb: Rgb, alpha: f32, thick: f32) {
        self.shape(r, radius, rgb, alpha, Some(thick));
    }

    fn shape(&mut self, r: Rect, radius: f32, rgb: Rgb, alpha: f32, ring: Option<f32>) {
        let d = self.dpi;
        let (w, h) = (r.2 * d, r.3 * d);
        let (iw, ih) = (w.ceil() as u32, h.ceil() as u32);
        let mut mask = vec![0u8; (iw * ih * 4) as usize];
        for py in 0..ih {
            for px in 0..iw {
                let (depth, ..) = edge(px as f32 + 0.5, py as f32 + 0.5, w, h, radius * d);
                let mut a = (depth + 0.5).clamp(0.0, 1.0);
                if let Some(t) = ring {
                    a *= (t * d - depth + 0.5).clamp(0.0, 1.0);
                }
                let i = ((py * iw + px) * 4) as usize;
                mask[i..i + 4].copy_from_slice(&[(a * alpha * 255.0) as u8; 4]);
            }
        }
        self.put(&mask, iw, ih, r.0, r.1, Some(rgb));
    }

    pub fn show(&self, gfx: &Gfx, comp: &Compositor, sprite: &SpriteVisual) -> windows_core::Result<()> {
        let surface = gfx.surface_from_bgra(self.w, self.h, &self.px)?;
        let brush = comp.CreateSurfaceBrushWithSurface(&surface)?;
        brush.SetStretch(CompositionStretch::None)?;
        sprite.SetBrush(&brush)?;
        sprite.SetSize(Vector2 { X: self.w as f32, Y: self.h as f32 })
    }
}
