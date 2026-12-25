use nacre_core::display::Area;
use nacre_ui::host::{attach, Surface};
use windows::core::PCWSTR;
use windows::UI::Composition::{Compositor, ContainerVisual};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::Result;
use windows_numerics::Vector2;

pub struct Pane {
    pub hwnd: HWND,
    surface: Option<Surface>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Feel {
    Keys,
    Still,
    Ghost,
}

impl Pane {
    pub fn new(comp: &Compositor, class: PCWSTR, proc: WNDPROC, feel: Feel) -> Result<Pane> {
        let extra = match feel {
            Feel::Keys => WINDOW_EX_STYLE(0),
            Feel::Still => WS_EX_NOACTIVATE,
            Feel::Ghost => WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED,
        };
        let hwnd = unsafe {
            let hi: HINSTANCE = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: proc, hInstance: hi, lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
            CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | extra, class, PCWSTR::null(), WS_POPUP, 0, 0, 10, 10, None, None, Some(hi), None)?
        };
        let mut pane = Pane { hwnd, surface: None };
        if feel == Feel::Ghost {
            unsafe {
                let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
            }
        }
        pane.surface = Some(attach(comp, hwnd, (10.0, 10.0))?);
        Ok(pane)
    }

    pub fn id(&self) -> isize {
        self.hwnd.0 as isize
    }

    pub fn root(&self) -> Result<ContainerVisual> {
        self.surface.as_ref().map(|s| s.root.clone()).ok_or_else(windows_core::Error::empty)
    }

    pub fn place(&self, a: Area) -> Result<()> {
        unsafe {
            let _ = SetWindowPos(self.hwnd, None, a.x, a.y, a.w, a.h, SWP_NOACTIVATE | SWP_NOZORDER);
        }
        self.root()?.SetSize(Vector2 { X: a.w as f32, Y: a.h as f32 })
    }

    pub fn show(&self, under: Option<&Pane>) {
        let order = under.map_or(HWND_TOPMOST, |p| p.hwnd);
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(order), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }

    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        self.surface = None;
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
