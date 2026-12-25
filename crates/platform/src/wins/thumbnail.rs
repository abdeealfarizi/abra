use nacre_core::display::Area;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_RECTSOURCE, DWM_TNP_VISIBLE,
};
use windows::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowRect};

pub fn register(dest: isize, src: isize) -> Option<isize> {
    unsafe { DwmRegisterThumbnail(HWND(dest as *mut _), HWND(src as *mut _)).ok() }
}

pub fn source_size(handle: isize) -> Option<(i32, i32)> {
    unsafe { DwmQueryThumbnailSourceSize(handle).ok().map(|s| (s.cx, s.cy)) }
}

pub fn place(handle: isize, rect: (i32, i32, i32, i32), opacity: u8) {
    let props = DWM_THUMBNAIL_PROPERTIES {
        dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
        rcDestination: RECT { left: rect.0, top: rect.1, right: rect.2, bottom: rect.3 },
        fVisible: true.into(),
        opacity,
        ..Default::default()
    };
    unsafe {
        let _ = DwmUpdateThumbnailProperties(handle, &props);
    }
}

pub fn unregister(handle: isize) {
    unsafe {
        let _ = DwmUnregisterThumbnail(handle);
    }
}

pub struct Live {
    handle: isize,
    crop: Option<RECT>,
}

fn rect(a: Area) -> RECT {
    RECT { left: a.x, top: a.y, right: a.right(), bottom: a.bottom() }
}

fn window_area(hwnd: isize) -> Option<Area> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(HWND(hwnd as *mut _), &mut r).ok()? };
    Some(Area::new(r.left, r.top, r.right - r.left, r.bottom - r.top))
}

fn rehearsal_desktop() -> Option<isize> {
    std::env::var("NACRE_TEST_DESKTOP").ok()?.parse().ok()
}

impl Live {
    pub fn of(dest: isize, src: isize, part: Option<Area>) -> Option<Live> {
        let handle = register(dest, src)?;
        let whole = window_area(src);
        let crop = part.zip(whole).filter(|(_, w)| source_size(handle) == Some(w.size())).map(|(p, w)| rect(Area { x: p.x - w.x, y: p.y - w.y, ..p }));
        Some(Live { handle, crop })
    }

    pub fn whole(dest: isize, src: isize) -> Option<(Area, Live)> {
        let at = window_area(src)?;
        Some((at, Live::of(dest, src, None)?))
    }

    pub fn desktop(dest: isize, screen: Area) -> Option<Live> {
        let shell = rehearsal_desktop().unwrap_or(unsafe { GetShellWindow() }.0 as isize);
        if shell == 0 {
            return None;
        }
        Live::of(dest, shell, Some(screen)).filter(|l| l.crop.is_some())
    }

    pub fn place(&self, at: Area, opacity: u8) {
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | if self.crop.is_some() { DWM_TNP_RECTSOURCE } else { 0 },
            rcDestination: rect(at),
            rcSource: self.crop.unwrap_or_default(),
            fVisible: (opacity > 0).into(),
            opacity,
            ..Default::default()
        };
        unsafe {
            let _ = DwmUpdateThumbnailProperties(self.handle, &props);
        }
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        unregister(self.handle);
    }
}
