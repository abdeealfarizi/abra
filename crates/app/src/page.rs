use nacre_core::lens::edge;
use nacre_core::lights::{blend, Layer};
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
