use nacre_core::beak::Shape;
use nacre_core::lift;
use nacre_ui::gfx::Gfx;
use nacre_ui::host::{attach, Surface};
use windows::core::w;
use windows::UI::Composition::{CompositionNineGridBrush, CompositionStretch, Compositor, SpriteVisual};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::Result;
use windows_numerics::{Vector2, Vector3};

pub type Body = (f32, f32, f32, f32);

pub struct Lift {
    pub hwnd: HWND,
    comp: Compositor,
    surface: Surface,
    sprite: SpriteVisual,
    drawn: Option<(i32, i32)>,
    margin: i32,
    parts: Vec<SpriteVisual>,
    cast: &'static lift::Cast,
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub fn shade(comp: &Compositor, gfx: &Gfx, radius: f32, scale: f32, cast: &lift::Cast) -> Result<(CompositionNineGridBrush, i32)> {
    let l = lift::render_cast(radius, scale, cast);
    let src = comp.CreateSurfaceBrushWithSurface(&gfx.surface_from_bgra(l.side, l.side, &l.bgra)?)?;
    src.SetStretch(CompositionStretch::Fill)?;
    let grid = comp.CreateNineGridBrush()?;
    grid.SetSource(&src)?;
    grid.SetInsets(l.margin as f32 + (radius * scale).floor())?;
    Ok((grid, l.margin as i32))
}

impl Lift {
    pub fn new(comp: &Compositor) -> Result<Lift> {
        let hwnd = unsafe {
            let hi: HINSTANCE = GetModuleHandleW(None)?.into();
            let class = w!("AbraLift");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: class, ..Default::default() });
            let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED;
            let hwnd = CreateWindowExW(ex, class, w!("abra-lift"), WS_POPUP, 0, 0, 10, 10, None, None, Some(hi), None)?;
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
            hwnd
        };
        let build = || -> Result<(Surface, SpriteVisual)> {
            let surface = attach(comp, hwnd, (10.0, 10.0))?;
            let sprite = comp.CreateSpriteVisual()?;
            surface.root.Children()?.InsertAtTop(&sprite)?;
            Ok((surface, sprite))
        };
        match build() {
            Ok((surface, sprite)) => Ok(Lift { hwnd, comp: comp.clone(), surface, sprite, drawn: None, margin: 0, parts: Vec::new(), cast: &lift::PANEL }),
            Err(e) => {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                Err(e)
            }
        }
    }

    pub fn window(comp: &Compositor) -> Result<Lift> {
        let mut l = Lift::new(comp)?;
        l.cast = &lift::WINDOW;
        Ok(l)
    }

    fn paint(&mut self, gfx: &Gfx, radius: f32, scale: f32) -> Result<()> {
        let key = ((radius * 10.0) as i32, (scale * 100.0) as i32);
        if self.drawn == Some(key) {
            return Ok(());
        }
        let l = lift::render_cast(radius, scale, self.cast);
        let src = self.comp.CreateSurfaceBrushWithSurface(&gfx.surface_from_bgra(l.side, l.side, &l.bgra)?)?;
        src.SetStretch(CompositionStretch::Fill)?;
        let grid = self.comp.CreateNineGridBrush()?;
        grid.SetSource(&src)?;
        grid.SetInsets(l.inset)?;
        self.sprite.SetBrush(&grid)?;
        self.margin = l.margin as i32;
        self.drawn = Some(key);
        Ok(())
    }

    pub fn show(&mut self, gfx: &Gfx, under: HWND, body: (i32, i32, i32, i32), radius: f32, scale: f32, fade: bool) -> Result<()> {
        self.paint(gfx, radius, scale)?;
        self.place(under, body, fade)
    }

    fn place(&self, under: HWND, body: (i32, i32, i32, i32), fade: bool) -> Result<()> {
        let m = self.margin;
        let (w, h) = (body.2 + 2 * m, body.3 + 2 * m);
        let size = Vector2 { X: w as f32, Y: h as f32 };
        self.surface.root.SetSize(size)?;
        self.sprite.SetSize(size)?;
        unsafe {
            SetWindowPos(self.hwnd, Some(under), body.0 - m, body.1 - m, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
        }
        if fade {
            crate::motion::scalar(&self.comp, &self.sprite, "Opacity", 0.0, 1.0, 170)?;
        }
        Ok(())
    }

    pub fn show_beak(&mut self, gfx: &Gfx, under: HWND, at: (i32, i32), shape: &Shape, fade: bool) -> Result<()> {
        let s = lift::render_beak(shape);
        self.sprite.SetBrush(&self.comp.CreateSurfaceBrushWithSurface(&gfx.surface_from_bgra(s.w, s.h, &s.bgra)?)?)?;
        self.drawn = None;
        self.margin = s.margin as i32;
        self.place(under, (at.0, at.1, shape.w as i32, shape.h as i32), fade)
    }

    pub fn cover(&mut self, gfx: &Gfx, under: HWND, area: (i32, i32, i32, i32), radius: f32, scale: f32, bodies: &[Body]) -> Result<()> {
        let (grid, margin) = shade(&self.comp, gfx, radius, scale, &lift::PANEL)?;
        self.margin = margin;
        self.sprite.SetSize(Vector2 { X: 0.0, Y: 0.0 })?;
        for old in self.parts.drain(..) {
            self.surface.root.Children()?.Remove(&old)?;
        }
        for body in bodies {
            let part = self.comp.CreateSpriteVisual()?;
            part.SetBrush(&grid)?;
            let (at, size) = self.around(*body);
            part.SetOffset(at)?;
            part.SetSize(size)?;
            self.surface.root.Children()?.InsertAtTop(&part)?;
            self.parts.push(part);
        }
        let m = self.margin;
        let (w, h) = (area.2 + 2 * m, area.3 + 2 * m);
        self.surface.root.SetSize(Vector2 { X: w as f32, Y: h as f32 })?;
        unsafe { SetWindowPos(self.hwnd, Some(under), area.0 - m, area.1 - m, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW) }
    }

    fn around(&self, b: Body) -> (Vector3, Vector2) {
        let m = 2.0 * self.margin as f32;
        (Vector3 { X: b.0, Y: b.1, Z: 0.0 }, Vector2 { X: b.2 + m, Y: b.3 + m })
    }

    pub fn follow(&self, body: Body, spring: Option<(f32, u32)>) -> Result<()> {
        let Some(part) = self.parts.first() else { return Ok(()) };
        let (at, size) = self.around(body);
        match spring {
            Some((ratio, ms)) => {
                for (prop, v) in [("Offset.X", at.X), ("Offset.Y", at.Y), ("Size.X", size.X), ("Size.Y", size.Y)] {
                    crate::motion::spring(&self.comp, part, prop, v, ratio, ms)?;
                }
                Ok(())
            }
            None => {
                part.SetOffset(at)?;
                part.SetSize(size)
            }
        }
    }

    pub fn fade(&self, from: f32, to: f32, ms: u32) -> Result<()> {
        crate::motion::scalar(&self.comp, &self.surface.root, "Opacity", from, to, ms)
    }

    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

impl Drop for Lift {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
