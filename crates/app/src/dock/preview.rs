use crate::popup::Popup;
use nacre_platform::text::{render, Style};
use nacre_platform::wins::thumbnail;
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::GlassParams;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows::core::w;
use windows::UI::Color;
use windows::UI::Composition::{
    CompositionDrawingSurface, CompositionStretch, Compositor, ContainerVisual, ShapeVisual, SpriteVisual,
};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::Result;
use windows_numerics::{Vector2, Vector3};

pub const PREVIEW_CLICK: u32 = WM_APP + 7;
pub const PREVIEW_ENTER: u32 = WM_APP + 8;
pub const PREVIEW_LEAVE: u32 = WM_APP + 9;
pub const PREVIEW_MOVE: u32 = WM_APP + 10;
const WM_MOUSELEAVE: u32 = 0x02A3;

static TARGET: AtomicIsize = AtomicIsize::new(0);
static INSIDE: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let target = HWND(TARGET.load(Ordering::Relaxed) as *mut _);
    match m {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            if !INSIDE.swap(true, Ordering::Relaxed) {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut t);
                let _ = PostMessageW(Some(target), PREVIEW_ENTER, WPARAM(0), LPARAM(0));
            }
            let x = (l.0 as i16) as isize as usize;
            let _ = PostMessageW(Some(target), PREVIEW_MOVE, WPARAM(x), LPARAM(0));
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            INSIDE.store(false, Ordering::Relaxed);
            let _ = PostMessageW(Some(target), PREVIEW_LEAVE, WPARAM(0), LPARAM(0));
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = PostMessageW(Some(target), PREVIEW_CLICK, WPARAM((l.0 as i16) as isize as usize), LPARAM(0));
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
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

fn make_glass_card(comp: &Compositor, r: (f32, f32, f32, f32), rad: f32, dark: bool) -> Result<ContainerVisual> {
    let (ft, fb, rt, rb) = crate::prefs::glass_pill_colors(dark);
    let cont = comp.CreateContainerVisual()?;
    cont.SetSize(Vector2 { X: r.2, Y: r.3 })?;
    cont.SetOffset(Vector3 { X: r.0, Y: r.1, Z: 0.0 })?;

    let bg = comp.CreateSpriteVisual()?;
    bg.SetSize(Vector2 { X: r.2, Y: r.3 })?;
    let g = comp.CreateLinearGradientBrush()?;
    g.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
    g.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
    let stops = g.ColorStops()?;
    stops.Append(&comp.CreateColorGradientStopWithOffsetAndColor(0.0, ft)?)?;
    stops.Append(&comp.CreateColorGradientStopWithOffsetAndColor(1.0, fb)?)?;
    bg.SetBrush(&g)?;
    let geo = comp.CreateRoundedRectangleGeometry()?;
    geo.SetSize(Vector2 { X: r.2, Y: r.3 })?;
    geo.SetCornerRadius(Vector2 { X: rad, Y: rad })?;
    let clip = comp.CreateGeometricClip()?;
    clip.SetGeometry(&geo)?;
    bg.SetClip(&clip)?;
    cont.Children()?.InsertAtTop(&bg)?;

    let rim: ShapeVisual = comp.CreateShapeVisual()?;
    rim.SetSize(Vector2 { X: r.2, Y: r.3 })?;
    let rgeo = comp.CreateRoundedRectangleGeometry()?;
    rgeo.SetOffset(Vector2 { X: 0.5, Y: 0.5 })?;
    rgeo.SetSize(Vector2 { X: (r.2 - 1.0).max(0.0), Y: (r.3 - 1.0).max(0.0) })?;
    rgeo.SetCornerRadius(Vector2 { X: (rad - 0.5).max(0.0), Y: (rad - 0.5).max(0.0) })?;
    let shape = comp.CreateSpriteShapeWithGeometry(&rgeo)?;
    let rg = comp.CreateLinearGradientBrush()?;
    rg.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
    rg.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
    let rstops = rg.ColorStops()?;
    rstops.Append(&comp.CreateColorGradientStopWithOffsetAndColor(0.0, rt)?)?;
    rstops.Append(&comp.CreateColorGradientStopWithOffsetAndColor(1.0, rb)?)?;
    shape.SetStrokeBrush(&rg)?;
    shape.SetStrokeThickness(1.0)?;
    rim.Shapes()?.Append(&shape)?;
    cont.Children()?.InsertAtTop(&rim)?;
    Ok(cont)
}

struct Cell {
    left: i32,
    right: i32,
    hwnd: isize,
    thumb: Option<isize>,
    hover_card: Option<ContainerVisual>,
    center: Vector3,
}

pub struct Preview {
    comp: Compositor,
    popup: Popup,
    cells: Vec<Cell>,
    hover: Option<usize>,
    dpi: f32,
    ink: [u8; 3],
    dark: bool,
}

impl Preview {
    pub fn new(comp: &Compositor, dock_hwnd: HWND, dpi: f32) -> Result<Preview> {
        TARGET.store(dock_hwnd.0 as isize, Ordering::Relaxed);
        let (glass, ink, dark) = crate::prefs::hover_glass((10.0, 10.0), 18.0 * dpi);
        let popup = Popup::new(comp, w!("NacrePreview"), Some(proc), WINDOW_EX_STYLE(0), glass)?;
        Ok(Preview { comp: comp.clone(), popup, cells: vec![], hover: None, dpi, ink, dark })
    }

    pub fn apply_look(&mut self, p: GlassParams, ink: [u8; 3], dark: bool) {
        let _ = self.popup.panel.set_params(p);
        self.ink = ink;
        self.dark = dark;
    }

    pub fn set_tier(&mut self, tier: nacre_ui::glass::Tier) {
        let _ = self.popup.panel.set_tier(crate::prefs::hover_tier(tier));
    }

    pub fn is_visible(&self) -> bool {
        self.popup.is_visible()
    }

    pub fn show(
        &mut self,
        comp: &Compositor,
        gfx: &Gfx,
        windows: &[(isize, String, bool)],
        icon: Option<&CompositionDrawingSurface>,
        cx: i32,
        bottom: i32,
    ) -> Result<()> {
        let was_visible = self.popup.is_visible();
        self.clear();
        let d = self.dpi;
        let n = windows.len().min(6);
        if n == 0 {
            return Ok(());
        }
        let (tw, th) = ((200.0 * d) as i32, (125.0 * d) as i32);
        let (pad, gap, title_h) = ((12.0 * d) as i32, (6.0 * d) as i32, (20.0 * d) as i32);
        let w = pad + n as i32 * (tw + pad);
        let h = pad + th + gap + title_h + pad;
        let x = nacre_platform::monitors::at(cx, bottom - 1).area.clamp_x(cx - w / 2, w, 4);
        self.popup.set_rect(x, bottom - h, w, h)?;
        self.popup.panel.set_radius(18.0 * d)?;
        self.popup.show();
        if !was_visible && !crate::prefs::get().reduce_motion {
            self.popup.fade_in(comp, false);
        }

        let style = Style { px: (12.0 * d).round() as i32, weight: 500 };
        let inset = (6.0 * d).round();
        let rest_bg = if self.dark {
            Color { A: 22, R: 255, G: 255, B: 255 }
        } else {
            Color { A: 48, R: 255, G: 255, B: 255 }
        };
        for (i, (hwnd, title, minimized)) in windows.iter().take(n).enumerate() {
            let x0 = pad + i as i32 * (tw + pad);
            let card_r = (x0 as f32 - inset, pad as f32 - inset, tw as f32 + 2.0 * inset, (th + gap + title_h) as f32 + 2.0 * inset);
            let hover_card = make_glass_card(comp, card_r, 12.0 * d, self.dark).ok();
            if let Some(hc) = &hover_card {
                let _ = hc.SetOpacity(0.0);
                let _ = self.popup.content.Children()?.InsertAtTop(hc);
            }
            // Subtle resting translucent tile behind thumbnail area
            let tile = comp.CreateSpriteVisual()?;
            tile.SetSize(Vector2 { X: tw as f32, Y: th as f32 })?;
            tile.SetOffset(Vector3 { X: x0 as f32, Y: pad as f32, Z: 0.0 })?;
            tile.SetBrush(&comp.CreateColorBrushWithColor(rest_bg)?)?;
            let tg = comp.CreateRoundedRectangleGeometry()?;
            tg.SetSize(Vector2 { X: tw as f32, Y: th as f32 })?;
            tg.SetCornerRadius(Vector2 { X: 9.0 * d, Y: 9.0 * d })?;
            let tc = comp.CreateGeometricClip()?;
            tc.SetGeometry(&tg)?;
            tile.SetClip(&tc)?;
            self.popup.content.Children()?.InsertAtTop(&tile)?;

            let thumb = if *minimized { None } else { thumbnail::register(self.popup.hwnd.0 as isize, *hwnd) };
            if *minimized {
                if let Some(s) = icon {
                    let sz = (64.0 * d) as i32;
                    let brush = comp.CreateSurfaceBrushWithSurface(s)?;
                    brush.SetStretch(CompositionStretch::Uniform)?;
                    let sprite = comp.CreateSpriteVisual()?;
                    sprite.SetBrush(&brush)?;
                    sprite.SetSize(Vector2 { X: sz as f32, Y: sz as f32 })?;
                    sprite.SetOffset(Vector3 { X: (x0 + (tw - sz) / 2) as f32, Y: (pad + (th - sz) / 2) as f32, Z: 0.0 })?;
                    sprite.SetOpacity(0.65)?;
                    self.popup.content.Children()?.InsertAtTop(&sprite)?;
                }
            }
            if let Some(t) = thumb {
                let (sw, sh) = thumbnail::source_size(t).filter(|s| s.0 > 0 && s.1 > 0).unwrap_or((tw, th));
                let k = (tw as f32 / sw as f32).min(th as f32 / sh as f32).min(1.0);
                let (dw, dh) = (((sw as f32 * k) as i32).max(1), ((sh as f32 * k) as i32).max(1));
                let (dx, dy) = (x0 + (tw - dw) / 2, pad + (th - dh) / 2);
                thumbnail::place(t, (dx, dy, dx + dw, dy + dh), 255);
            }
            if let Some(bmp) = render(title, &style, tw, title_h) {
                let bgra = tint_text(&bmp.bgra, self.ink);
                let surface = gfx.surface_from_bgra(bmp.w, bmp.h, &bgra)?;
                let brush = comp.CreateSurfaceBrushWithSurface(&surface)?;
                brush.SetStretch(CompositionStretch::None)?;
                let sprite = comp.CreateSpriteVisual()?;
                sprite.SetBrush(&brush)?;
                sprite.SetSize(Vector2 { X: tw as f32, Y: title_h as f32 })?;
                sprite.SetOffset(Vector3 { X: x0 as f32, Y: (pad + th + gap) as f32, Z: 0.0 })?;
                self.popup.content.Children()?.InsertAtTop(&sprite)?;
            }
            self.cells.push(Cell {
                left: x0 - pad / 2,
                right: x0 + tw + pad / 2,
                hwnd: *hwnd,
                thumb,
                hover_card,
                center: Vector3 { X: card_r.2 / 2.0, Y: card_r.3 / 2.0, Z: 0.0 },
            });
        }
        Ok(())
    }

    pub fn set_hover_x(&mut self, x: i32) {
        let hit = self.cells.iter().position(|c| x >= c.left && x < c.right);
        self.set_hover(hit);
    }

    pub fn clear_hover(&mut self) {
        self.set_hover(None);
    }

    fn set_hover(&mut self, hit: Option<usize>) {
        if hit == self.hover {
            return;
        }
        if let Some(old) = self.hover.and_then(|i| self.cells.get(i)) {
            if let Some(hc) = &old.hover_card {
                let _ = crate::motion::scalar(&self.comp, hc, "Opacity", 1.0, 0.0, 120);
                let _ = hc.SetOpacity(0.0);
                let _ = crate::motion::hover_pop(&self.comp, hc, old.center, 1.0);
            }
        }
        self.hover = hit;
        if let Some(cur) = hit.and_then(|i| self.cells.get(i)) {
            if let Some(hc) = &cur.hover_card {
                let _ = crate::motion::scalar(&self.comp, hc, "Opacity", 0.0, 1.0, 120);
                let _ = hc.SetOpacity(1.0);
                let _ = crate::motion::hover_pop(&self.comp, hc, cur.center, 1.02);
            }
        }
    }

    pub fn hit(&self, x: i32) -> Option<isize> {
        self.cells.iter().find(|c| x >= c.left && x < c.right).map(|c| c.hwnd)
    }

    fn clear(&mut self) {
        self.hover = None;
        for c in self.cells.drain(..) {
            if let Some(t) = c.thumb {
                thumbnail::unregister(t);
            }
        }
        if let Ok(kids) = self.popup.content.Children() {
            let _ = kids.RemoveAll();
        }
    }

    pub fn hide(&mut self) {
        if self.popup.is_visible() || !self.cells.is_empty() {
            self.clear();
            self.popup.hide();
        }
    }

    pub fn destroy(mut self) {
        self.clear();
        let h = self.popup.hwnd;
        drop(self);
        unsafe {
            let _ = DestroyWindow(h);
        }
    }
}
