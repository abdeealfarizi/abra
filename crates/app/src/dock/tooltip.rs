use crate::popup::Popup;
use nacre_platform::text::{measure, render, Style};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::GlassParams;
use windows::core::w;
use windows::UI::Color;
use std::collections::HashMap;
use windows::UI::Composition::{CompositionDrawingSurface, CompositionStretch, Compositor, SpriteVisual};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::Result;
use windows_numerics::{Vector2, Vector3};

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Let the mouse fall through to the window below (same thread), so a
    // tooltip over other icons never steals their hover.
    if m == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    }
    DefWindowProcW(h, m, w, l)
}

pub struct Tooltip {
    popup: Popup,
    text: SpriteVisual,
    dpi: f32,
    cache: HashMap<String, (CompositionDrawingSurface, i32, i32)>,
    shown: Option<String>,
    tail: SpriteVisual,
    tail_color: Color,
    tail_surface: Option<(CompositionDrawingSurface, i32, bool)>,
}

/// Triangle `2t` wide and `t` tall, pointing down (or up when `up`).
fn tail_bitmap(t: i32, c: Color, up: bool) -> Vec<u8> {
    let (w, h) = (2 * t, t);
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let row = if up { h - 1 - y } else { y };
        let half = t as f32 - (row as f32 + 0.5);
        for x in 0..w {
            let d = (x as f32 + 0.5 - t as f32).abs();
            let cov = (half - d + 0.5).clamp(0.0, 1.0);
            let a = cov * c.A as f32 / 255.0;
            let i = ((y * w + x) * 4) as usize;
            out[i] = (c.B as f32 * a) as u8;
            out[i + 1] = (c.G as f32 * a) as u8;
            out[i + 2] = (c.R as f32 * a) as u8;
            out[i + 3] = (a * 255.0) as u8;
        }
    }
    out
}

impl Tooltip {
    pub fn new(comp: &Compositor, dpi: f32) -> Result<Tooltip> {
        let glass = crate::prefs::glass((10.0, 10.0), 10.0, crate::prefs::Role::Dark);
        let popup = Popup::new(comp, w!("NacreTooltip"), Some(proc), WS_EX_TRANSPARENT, glass)?;
        let text = comp.CreateSpriteVisual()?;
        popup.content.Children()?.InsertAtTop(&text)?;
        let tail = comp.CreateSpriteVisual()?;
        popup.content.Children()?.InsertAtTop(&tail)?;
        Ok(Tooltip { popup, text, dpi, cache: HashMap::new(), shown: None, tail, tail_color: Color { A: 200, R: 30, G: 32, B: 38 }, tail_surface: None })
    }

    pub fn show(&mut self, comp: &Compositor, gfx: &Gfx, label: &str, cx: i32, bottom: i32) -> Result<()> {
        self.place(comp, gfx, label, cx, bottom, false)
    }

    /// Like `show`, but the tooltip hangs under `top` with its tail pointing
    /// up (for bars at the top of the screen, such as the Rail).
    pub fn show_below(&mut self, comp: &Compositor, gfx: &Gfx, label: &str, cx: i32, top: i32) -> Result<()> {
        self.place(comp, gfx, label, cx, top, true)
    }

    pub fn hwnd(&self) -> HWND {
        self.popup.hwnd
    }

    fn place(&mut self, comp: &Compositor, gfx: &Gfx, label: &str, cx: i32, edge: i32, below: bool) -> Result<()> {
        let style = Style { px: (15.0 * self.dpi).round() as i32, weight: 500 };
        let (px, py) = ((14.0 * self.dpi) as i32, (5.0 * self.dpi) as i32);
        if !self.cache.contains_key(label) {
            let (tw, th) = measure(label, &style);
            let tw = (tw + 2).min((320.0 * self.dpi) as i32);
            let Some(bmp) = render(label, &style, tw, th) else { return Ok(()) };
            let surface = gfx.surface_from_bgra(bmp.w, bmp.h, &bmp.bgra)?;
            if self.cache.len() >= 48 {
                self.cache.clear();
            }
            self.cache.insert(label.to_string(), (surface, tw, th));
        }
        let (surface, tw, th) = self.cache.get(label).cloned().unwrap();
        let (w, h) = (tw + 2 * px, th + 2 * py);
        let t = ((5.0 * self.dpi).round() as i32).max(3);
        // Body offset inside the popup: under the tail when it points up.
        let body = if below { t } else { 0 };
        if self.shown.as_deref() != Some(label) {
            let brush = comp.CreateSurfaceBrushWithSurface(&surface)?;
            brush.SetStretch(CompositionStretch::None)?;
            self.text.SetBrush(&brush)?;
            self.text.SetSize(Vector2 { X: tw as f32, Y: th as f32 })?;
            self.shown = Some(label.to_string());
        }
        self.text.SetOffset(Vector3 { X: px as f32, Y: (py + body) as f32, Z: 0.0 })?;
        let probe_y = if below { edge + 1 } else { edge - 1 };
        let x = nacre_platform::monitors::at(cx, probe_y).area.clamp_x(cx - w / 2, w, 4);
        let y = if below { edge } else { edge - h - t };
        self.popup.set_rect(x, y, w, h + t)?;
        self.popup.panel.set_rect(0.0, body as f32, w as f32, h as f32)?;
        self.popup.panel.set_radius(h as f32 / 2.0)?;
        if self.tail_surface.as_ref().map(|(_, tt, up)| (*tt, *up)) != Some((t, below)) {
            let bmp = tail_bitmap(t, self.tail_color, below);
            let s = gfx.surface_from_bgra((2 * t) as u32, t as u32, &bmp)?;
            let brush = comp.CreateSurfaceBrushWithSurface(&s)?;
            brush.SetStretch(CompositionStretch::None)?;
            self.tail.SetBrush(&brush)?;
            self.tail.SetSize(Vector2 { X: (2 * t) as f32, Y: t as f32 })?;
            self.tail_surface = Some((s, t, below));
        }
        let tx = (cx - x - t).clamp(h / 2, (w - h / 2 - 2 * t).max(h / 2));
        let ty = if below { 1.0 } else { h as f32 - 1.0 };
        self.tail.SetOffset(Vector3 { X: tx as f32, Y: ty, Z: 0.0 })?;
        self.popup.show();
        Ok(())
    }

    pub fn apply_look(&mut self, p: GlassParams) {
        let _ = self.popup.panel.set_params(p);
        let c = if p.tint.A > 0 { p.solid } else { self.tail_color };
        self.tail_color = Color { A: 205, R: c.R, G: c.G, B: c.B };
        self.tail_surface = None;
    }

    pub fn set_tier(&mut self, tier: nacre_ui::glass::Tier) {
        let _ = self.popup.panel.set_tier(tier);
    }

    pub fn hide(&self) {
        if self.popup.is_visible() {
            self.popup.hide();
        }
    }
}
