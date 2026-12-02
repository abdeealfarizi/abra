use crate::popup::Popup;
use nacre_platform::text::{measure, render, Style};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::GlassParams;
use std::collections::HashMap;
use windows::core::w;
use windows::Foundation::TimeSpan;
use windows::UI::Color;
use windows::UI::Composition::{
    CompositionDrawingSurface, CompositionEasingFunction, CompositionObject, CompositionStretch, Compositor, SpriteVisual,
};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::{Interface, Result, HSTRING};
use windows_numerics::{Vector2, Vector3};

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, w, l)
}

pub struct Tooltip {
    popup: Popup,
    text: SpriteVisual,
    dpi: f32,
    cache: HashMap<String, (CompositionDrawingSurface, i32, i32)>,
    shown: Option<String>,
    tail: SpriteVisual,
    tail_fill: Color,
    tail_rim: Color,
    ink: [u8; 3],
    dark: bool,
    tail_surface: Option<(CompositionDrawingSurface, i32)>,
}

fn tint_text(src: &[u8], rgb: [u8; 3]) -> Vec<u8> {
    let mut out = src.to_vec();
    for px in out.chunks_exact_mut(4) {
        let a = px[3] as u32;
        px[0] = (rgb[2] as u32 * a / 255) as u8;
        px[1] = (rgb[1] as u32 * a / 255) as u8;
        px[2] = (rgb[0] as u32 * a / 255) as u8;
    }
    out
}

fn tail_colors(p: &GlassParams) -> (Color, Color) {
    let a = (p.tint.A as u16 + 24).clamp(96, 168) as u8;
    let fill = Color { A: a, R: p.tint.R, G: p.tint.G, B: p.tint.B };
    let rim = Color { A: (p.rim.A as u16 * 75 / 100) as u8, R: p.rim.R, G: p.rim.G, B: p.rim.B };
    (fill, rim)
}

fn tail_bitmap(t: i32, fill: Color, rim: Color) -> Vec<u8> {
    let (w, h) = (2 * t, t);
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let half = t as f32 - (y as f32 + 0.5);
        for x in 0..w {
            let d = (x as f32 + 0.5 - t as f32).abs();
            let dist = half - d;
            let cov = (dist + 0.5).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            // Soft translucent glass fill + luminous 1px hairline along the angled edges.
            let edge = if dist < 1.15 { (1.0 - (dist.max(0.0) / 1.15)).clamp(0.0, 1.0) } else { 0.0 };
            let fa = fill.A as f32 / 255.0;
            let ra = (rim.A as f32 / 255.0) * edge;
            let oa = (ra + fa * (1.0 - ra)).clamp(0.0, 1.0);
            let blend = |rc: u8, fc: u8| -> f32 {
                if oa <= 1e-4 {
                    0.0
                } else {
                    (rc as f32 * ra + fc as f32 * fa * (1.0 - ra)) / oa
                }
            };
            let a = oa * cov;
            let i = ((y * w + x) * 4) as usize;
            out[i] = (blend(rim.B, fill.B) * a) as u8;
            out[i + 1] = (blend(rim.G, fill.G) * a) as u8;
            out[i + 2] = (blend(rim.R, fill.R) * a) as u8;
            out[i + 3] = (a * 255.0) as u8;
        }
    }
    out
}

impl Tooltip {
    pub fn new(comp: &Compositor, dpi: f32) -> Result<Tooltip> {
        let (glass, ink, dark) = crate::prefs::hover_glass((10.0, 10.0), 10.0);
        let (tail_fill, tail_rim) = tail_colors(&glass);
        let popup = Popup::new(comp, w!("NacreTooltip"), Some(proc), WS_EX_TRANSPARENT, glass)?;
        let text = comp.CreateSpriteVisual()?;
        popup.content.Children()?.InsertAtTop(&text)?;
        let tail = comp.CreateSpriteVisual()?;
        popup.content.Children()?.InsertAtTop(&tail)?;
        Ok(Tooltip { popup, text, dpi, cache: HashMap::new(), shown: None, tail, tail_fill, tail_rim, ink, dark, tail_surface: None })
    }

    fn animate_in(&self, comp: &Compositor) {
        let go = || -> Result<()> {
            let root = self.popup.root();
            let ease: CompositionEasingFunction =
                comp.CreateCubicBezierEasingFunction(Vector2 { X: 0.2, Y: 0.0 }, Vector2 { X: 0.0, Y: 1.0 })?.cast()?;
            let dur = TimeSpan { Duration: 120 * 10_000 };
            let o = comp.CreateScalarKeyFrameAnimation()?;
            o.InsertKeyFrame(0.0, 0.0)?;
            o.InsertKeyFrameWithEasingFunction(1.0, 1.0, &ease)?;
            o.SetDuration(dur)?;
            root.cast::<CompositionObject>()?.StartAnimation(&HSTRING::from("Opacity"), &o)?;
            let y = comp.CreateScalarKeyFrameAnimation()?;
            y.InsertKeyFrame(0.0, 4.0 * self.dpi)?;
            y.InsertKeyFrameWithEasingFunction(1.0, 0.0, &ease)?;
            y.SetDuration(dur)?;
            root.cast::<CompositionObject>()?.StartAnimation(&HSTRING::from("Offset.Y"), &y)
        };
        let _ = go();
    }

    pub fn show(&mut self, comp: &Compositor, gfx: &Gfx, label: &str, cx: i32, bottom: i32) -> Result<()> {
        let was_visible = self.popup.is_visible();
        let style = Style { px: (14.0 * self.dpi).round() as i32, weight: 500 };
        let (px, py) = ((14.0 * self.dpi) as i32, (5.0 * self.dpi) as i32);
        let key = format!("{}:{label}", if self.dark { 1 } else { 0 });
        if !self.cache.contains_key(&key) {
            let (tw, th) = measure(label, &style);
            let tw = (tw + 2).min((320.0 * self.dpi) as i32);
            let Some(bmp) = render(label, &style, tw, th) else { return Ok(()) };
            let bgra = tint_text(&bmp.bgra, self.ink);
            let surface = gfx.surface_from_bgra(bmp.w, bmp.h, &bgra)?;
            if self.cache.len() >= 48 {
                self.cache.clear();
            }
            self.cache.insert(key.clone(), (surface, tw, th));
        }
        let (surface, tw, th) = self.cache.get(&key).cloned().unwrap();
        let (w, h) = (tw + 2 * px, th + 2 * py);
        if self.shown.as_deref() != Some(key.as_str()) {
            let brush = comp.CreateSurfaceBrushWithSurface(&surface)?;
            brush.SetStretch(CompositionStretch::None)?;
            self.text.SetBrush(&brush)?;
            self.text.SetSize(Vector2 { X: tw as f32, Y: th as f32 })?;
            self.text.SetOffset(Vector3 { X: px as f32, Y: py as f32, Z: 0.0 })?;
            self.shown = Some(key);
        }
        let x = nacre_platform::monitors::at(cx, bottom - 1).area.clamp_x(cx - w / 2, w, 4);
        let t = ((5.0 * self.dpi).round() as i32).max(3);
        self.popup.set_rect(x, bottom - h - t, w, h + t)?;
        self.popup.panel.set_rect(0.0, 0.0, w as f32, h as f32)?;
        self.popup.panel.set_radius(h as f32 / 2.0)?;
        if self.tail_surface.as_ref().map(|(_, tt)| *tt) != Some(t) {
            let bmp = tail_bitmap(t, self.tail_fill, self.tail_rim);
            let s = gfx.surface_from_bgra((2 * t) as u32, t as u32, &bmp)?;
            let brush = comp.CreateSurfaceBrushWithSurface(&s)?;
            brush.SetStretch(CompositionStretch::None)?;
            self.tail.SetBrush(&brush)?;
            self.tail.SetSize(Vector2 { X: (2 * t) as f32, Y: t as f32 })?;
            self.tail_surface = Some((s, t));
        }
        let tx = (cx - x - t).clamp(h / 2, (w - h / 2 - 2 * t).max(h / 2));
        self.tail.SetOffset(Vector3 { X: tx as f32, Y: h as f32 - 0.5, Z: 0.0 })?;
        self.popup.show();
        if !was_visible && !crate::prefs::get().reduce_motion {
            self.animate_in(comp);
        }
        Ok(())
    }

    pub fn apply_look(&mut self, p: GlassParams, ink: [u8; 3], dark: bool) {
        let _ = self.popup.panel.set_params(p);
        let (fill, rim) = tail_colors(&p);
        self.tail_fill = fill;
        self.tail_rim = rim;
        self.tail_surface = None;
        if self.ink != ink || self.dark != dark {
            self.ink = ink;
            self.dark = dark;
            self.clear_cache();
        }
    }

    pub fn set_tier(&mut self, tier: nacre_ui::glass::Tier) {
        let _ = self.popup.panel.set_tier(crate::prefs::hover_tier(tier));
    }

    pub fn hide(&self) {
        if self.popup.is_visible() {
            self.popup.hide();
        }
    }

    pub fn is_visible(&self) -> bool {
        self.popup.is_visible()
    }

    pub fn clear_cache(&mut self) {
        if !self.cache.is_empty() {
            self.cache.clear();
            self.cache.shrink_to_fit();
            self.shown = None;
        }
    }

    pub fn destroy(mut self) {
        self.clear_cache();
        self.tail_surface = None;
        let h = self.popup.hwnd;
        drop(self);
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(h);
        }
    }
}
