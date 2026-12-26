use super::spring;
use nacre_core::notch::shade;
use nacre_ui::gfx::Gfx;
use nacre_ui::host::Surface;
use std::collections::HashMap;
use windows::core::w;
use windows::UI::Composition::{CompositionBrush, CompositionObject, CompositionStretch, Compositor, ContainerVisual, SpriteVisual};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::{Interface, HSTRING};
use windows_numerics::{Vector2, Vector3};

type Key = (i32, i32, i32, bool);

const ORB_LOOK: (f32, f32, f32) = (22.0, 8.0, 0.3);

pub struct Shadow {
    pub hwnd: HWND,
    comp: Compositor,
    _surface: Surface,
    stage: ContainerVisual,
    sprite: SpriteVisual,
    orbs: Vec<SpriteVisual>,
    brushes: HashMap<Key, (CompositionBrush, f32, f32)>,
    key: Key,
    pub pad: f32,
    pub island: f32,
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

impl Shadow {
    pub fn new(comp: &Compositor, size: (i32, i32), pad: f32) -> windows_core::Result<Shadow> {
        unsafe {
            let hi: HINSTANCE = GetModuleHandleW(None)?.into();
            let class = w!("AbraNotchShadow");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: class, ..Default::default() });
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED,
                class,
                w!("abra-notch-shadow"),
                WS_POPUP,
                0, 0, size.0, size.1,
                None, None, Some(hi), None,
            )?;
            let _ = SetLayeredWindowAttributes(hwnd, windows::Win32::Foundation::COLORREF(0), 255, LWA_ALPHA);
            let surface = nacre_ui::host::attach(comp, hwnd, (size.0 as f32, size.1 as f32))?;
            let stage = comp.CreateContainerVisual()?;
            surface.root.Children()?.InsertAtTop(&stage)?;
            let sprite = comp.CreateSpriteVisual()?;
            sprite.SetOpacity(0.0)?;
            stage.Children()?.InsertAtTop(&sprite)?;
            Ok(Shadow { hwnd, comp: comp.clone(), _surface: surface, stage, sprite, orbs: Vec::new(), brushes: HashMap::new(), key: (0, 0, 0, false), pad, island: 0.0 })
        }
    }

    pub fn place_window(&self, notch: HWND, x: i32, y: i32, w: i32, h: i32) {
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(notch), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        let _ = self._surface.root.SetSize(Vector2 { X: w as f32, Y: h as f32 });
    }

    pub fn set_visible(&self, on: bool) {
        unsafe {
            let _ = ShowWindow(self.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }

    fn brush(&mut self, gfx: &Gfx, radius: f32, blur: f32, dy: f32, filled: bool) -> Option<(CompositionBrush, f32, f32)> {
        let key = (radius.round() as i32, blur.round() as i32, dy.round() as i32, filled);
        if let Some(b) = self.brushes.get(&key) {
            return Some(b.clone());
        }
        let s = if filled { shade::filled(radius, blur, dy) } else { shade::rounded(radius, blur, dy) };
        let make = || -> windows_core::Result<CompositionBrush> {
            let surf = gfx.surface_from_bgra(s.w, s.h, &s.bgra)?;
            let src = self.comp.CreateSurfaceBrushWithSurface(&surf)?;
            src.SetStretch(CompositionStretch::Fill)?;
            let ng = self.comp.CreateNineGridBrush()?;
            ng.SetSource(&src)?;
            let (l, t, r, b) = s.insets;
            ng.SetInsetsWithValues(l, t, r, b)?;
            ng.cast()
        };
        let b = (make().ok()?, s.margin as f32, s.dy as f32);
        if self.brushes.len() > 16 {
            self.brushes.clear();
        }
        self.brushes.insert(key, b.clone());
        Some(b)
    }

    pub fn follow(&mut self, gfx: &Gfx, body: (f32, f32, f32, f32), radius: f32, look: (f32, f32, f32), spring_params: Option<(f32, u32)>) {
        let (blur, dy, opacity) = look;
        let filled = super::body::is_black();
        let Some((brush, m, dy)) = self.brush(gfx, radius, blur, dy, filled) else { return };
        let key = (radius.round() as i32, blur.round() as i32, dy.round() as i32, filled);
        if key != self.key {
            let _ = self.sprite.SetBrush(&brush);
            self.key = key;
        }
        let (x, y, w, h) = (body.0 + self.pad - m, body.1 - m, body.2 + 2.0 * m, body.3 + 2.0 * m + dy);
        match spring_params {
            None => {
                let _ = self.sprite.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 });
                let _ = self.sprite.SetSize(Vector2 { X: w, Y: h });
                let _ = self.sprite.SetOpacity(opacity);
            }
            Some((ratio, period)) => {
                let o: CompositionObject = self.sprite.cast().unwrap();
                spring(&self.comp, &o, "Offset.X", x, ratio, period);
                spring(&self.comp, &o, "Offset.Y", y, ratio, period);
                spring(&self.comp, &o, "Size.X", w, ratio, period);
                spring(&self.comp, &o, "Size.Y", h, ratio, period);
                let _ = fade(&self.comp, &o, opacity, 160);
            }
        }
    }

    pub fn orbs(&mut self, gfx: &Gfx, rects: &[(f32, f32, f32, f32)], dpi: f32, spring_params: Option<(f32, u32)>) {
        let shown = self.orbs.len();
        if rects.is_empty() {
            for s in self.orbs.drain(..) {
                let _ = self.stage.Children().and_then(|k| k.Remove(&s));
            }
            return;
        }
        let round = rects.first().map_or(1.0, |r| r.3 / 2.0);
        let Some((brush, m, dy)) = self.brush(gfx, round, ORB_LOOK.0 * dpi, ORB_LOOK.1 * dpi, false) else { return };
        while self.orbs.len() > rects.len() {
            if let Some(s) = self.orbs.pop() {
                let _ = self.stage.Children().and_then(|k| k.Remove(&s));
            }
        }
        while self.orbs.len() < rects.len() {
            let Ok(s) = self.comp.CreateSpriteVisual() else { return };
            let _ = s.SetBrush(&brush);
            let _ = self.stage.Children().and_then(|k| k.InsertAtBottom(&s));
            self.orbs.push(s);
        }
        for (i, (s, r)) in self.orbs.iter().zip(rects).enumerate() {
            let (x, y, w, h) = (r.0 + self.pad - m, r.1 - m, r.2 + 2.0 * m, r.3 + 2.0 * m + dy);
            match spring_params.filter(|_| i < shown) {
                Some((ratio, period)) => {
                    let Ok(o) = s.cast::<CompositionObject>() else { continue };
                    for (prop, to) in [("Offset.X", x), ("Offset.Y", y), ("Size.X", w), ("Size.Y", h)] {
                        spring(&self.comp, &o, prop, to, ratio, period);
                    }
                }
                None => {
                    let _ = s.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 });
                    let _ = s.SetSize(Vector2 { X: w, Y: h });
                    let by = crate::motion::Move::new(260, 160 + 30 * i as u32, crate::motion::SOFT);
                    let _ = crate::motion::scalar_by(&self.comp, s, "Opacity", Some(0.0), ORB_LOOK.2, by);
                }
            }
        }
    }

    pub fn stage_y(&self, y: f32, ratio: f32, period: u32) {
        let o: CompositionObject = self.stage.cast().unwrap();
        spring(&self.comp, &o, "Offset.Y", y + self.island, ratio, period);
    }

    pub fn set_island(&mut self, gap: f32, shown: bool) {
        if (gap - self.island).abs() < 0.5 {
            return;
        }
        self.island = gap;
        if shown {
            if let Ok(o) = self.stage.cast::<CompositionObject>() {
                let _ = o.StopAnimation(&HSTRING::from("Offset.Y"));
            }
            let _ = self.stage.SetOffset(Vector3 { X: 0.0, Y: gap, Z: 0.0 });
        }
    }
}

fn fade(comp: &Compositor, o: &CompositionObject, to: f32, ms: u32) -> windows_core::Result<()> {
    let a = comp.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(1.0, to)?;
    a.SetDuration(windows::Foundation::TimeSpan { Duration: ms as i64 * 10_000 })?;
    o.StartAnimation(&HSTRING::from("Opacity"), &a)
}
