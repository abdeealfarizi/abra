use super::ink::{extent, point};
use nacre_core::finder::frame::RADIUS;
use nacre_core::lift::{render_cast, WINDOW, WINDOW_BACK};
use nacre_ui::gfx::Gfx;
use nacre_ui::host::{attach, Surface};
use windows::core::w;
use windows::UI::Composition::{CompositionStretch, Compositor, SpriteVisual};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::Result;

pub struct Shade {
    hwnd: HWND,
    comp: Compositor,
    surface: Surface,
    sprite: SpriteVisual,
    margin: i32,
    drawn: Option<(bool, i32)>,
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

impl Shade {
    pub fn new(comp: &Compositor) -> Result<Shade> {
        let hwnd = unsafe {
            let hi: HINSTANCE = GetModuleHandleW(None)?.into();
            let class = w!("AbraFinderShade");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: class, ..Default::default() });
            let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED;
            let hwnd = CreateWindowExW(ex, class, w!("abra-finder-shade"), WS_POPUP, 0, 0, 10, 10, None, None, Some(hi), None)?;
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
            Ok((surface, sprite)) => Ok(Shade { hwnd, comp: comp.clone(), surface, sprite, margin: 0, drawn: None }),
            Err(e) => {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                Err(e)
            }
        }
    }

    pub fn paint(&mut self, gfx: &Gfx, key: bool, scale: f32) -> Result<()> {
        let want = (key, (scale * 100.0) as i32);
        if self.drawn == Some(want) {
            return Ok(());
        }
        let l = render_cast(RADIUS, scale, if key { &WINDOW } else { &WINDOW_BACK });
        let src = self.comp.CreateSurfaceBrushWithSurface(&gfx.surface_from_bgra(l.side, l.side, &l.bgra)?)?;
        src.SetStretch(CompositionStretch::Fill)?;
        let grid = self.comp.CreateNineGridBrush()?;
        grid.SetSource(&src)?;
        grid.SetInsets(l.inset)?;
        self.sprite.SetBrush(&grid)?;
        self.margin = l.margin as i32;
        self.drawn = Some(want);
        Ok(())
    }

    pub fn follow(&self, under: HWND, r: &RECT) {
        let m = self.margin;
        let (w, h) = (r.right - r.left + 2 * m, r.bottom - r.top + 2 * m);
        let size = extent(w as f32, h as f32);
        let _ = self.surface.root.SetSize(size);
        let _ = self.sprite.SetSize(size);
        let _ = self.sprite.SetOffset(point(0.0, 0.0));
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(under), r.left - m, r.top - m, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }

    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

impl Drop for Shade {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
