use nacre_platform::icons::Bitmap;
use nacre_platform::text::{measure, render, snap, Style};
use nacre_ui::gfx::Gfx;
use windows::UI::Color;
use windows::UI::Composition::{CompositionStretch, Compositor, SpriteVisual};
use windows_core::{Interface, Result};
use windows_numerics::{Vector2, Vector3};

pub struct Label {
    pub sprite: SpriteVisual,
    pub w: f32,
    pub h: f32,
}

fn ink(b: &Bitmap, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = b.bgra.clone();
    for px in out.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        for (c, v) in [(0, rgb[2]), (1, rgb[1]), (2, rgb[0])] {
            px[c] = (v as u32 * a / 255) as u8;
        }
    }
    out
}

impl Label {
    pub fn new(comp: &Compositor, gfx: &Gfx, text: &str, style: &Style, rgb: [u8; 3], room: f32) -> Option<Label> {
        let (tw, th) = measure(text, style);
        let bmp = render(text, style, (tw + 2).min(room as i32).max(1), th)?;
        let make = || -> Result<SpriteVisual> {
            let brush = comp.CreateSurfaceBrushWithSurface(&gfx.surface_from_bgra(bmp.w, bmp.h, &ink(&bmp, rgb))?)?;
            brush.SetStretch(CompositionStretch::None)?;
            let v = comp.CreateSpriteVisual()?;
            v.SetBrush(&brush)?;
            v.SetSize(Vector2 { X: bmp.w as f32, Y: bmp.h as f32 })?;
            Ok(v)
        };
        make().ok().map(|sprite| Label { sprite, w: bmp.w as f32, h: bmp.h as f32 })
    }

    pub fn at(&self, x: f32, y: f32) -> Result<()> {
        self.sprite.SetOffset(Vector3 { X: snap(x), Y: snap(y), Z: 0.0 })
    }

    pub fn centered(&self, cx: f32, cy: f32) -> Result<()> {
        self.at(cx - self.w / 2.0, cy - self.h / 2.0)
    }

    pub fn shaded(&self, comp: &Compositor, blur: f32) -> Result<()> {
        let shadow = comp.CreateDropShadow()?;
        shadow.SetBlurRadius(blur)?;
        shadow.SetColor(Color { A: 255, R: 0, G: 0, B: 0 })?;
        shadow.SetOpacity(0.55)?;
        shadow.SetOffset(Vector3 { X: 0.0, Y: blur / 6.0, Z: 0.0 })?;
        shadow.SetMask(&self.sprite.Brush()?)?;
        self.sprite.SetShadow(&shadow.cast::<windows::UI::Composition::CompositionShadow>()?)
    }
}
