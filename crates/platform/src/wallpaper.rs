use crate::icons::Bitmap;
use nacre_core::display::Area;
use nacre_core::lens::{covers, place, Fit};
use windows::core::{w, BOOL, HSTRING};
use windows::Win32::Foundation::{GENERIC_READ, HWND, LPARAM};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGR, IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper, DWPOS_CENTER, DWPOS_FILL, DWPOS_FIT, DWPOS_STRETCH};
use windows::Win32::UI::WindowsAndMessaging::{EnumChildWindows, EnumWindows, GetClassNameW, GetShellWindow, GetWindowThreadProcessId, IsWindowVisible};

fn source(screen: Area) -> Option<(String, Fit)> {
    unsafe {
        let desk: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok()?;
        let fit = match desk.GetPosition().ok()? {
            DWPOS_FILL => Fit::Fill,
            DWPOS_FIT => Fit::Contain,
            DWPOS_STRETCH => Fit::Stretch,
            DWPOS_CENTER => Fit::Center,
            _ => return None,
        };
        for i in 0..desk.GetMonitorDevicePathCount().ok()? {
            let Ok(id) = desk.GetMonitorDevicePathAt(i) else { continue };
            let here = desk.GetMonitorRECT(id).is_ok_and(|r| r.left == screen.x && r.top == screen.y);
            let path = here.then(|| desk.GetWallpaper(id).ok()).flatten();
            CoTaskMemFree(Some(id.0 as *const _));
            if let Some(p) = path {
                let text = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as *const _));
                return text.filter(|t| !t.is_empty()).map(|t| (t, fit));
            }
        }
        None
    }
}

struct Probe {
    shell: u32,
    live: bool,
}

unsafe extern "system" fn child(h: HWND, l: LPARAM) -> BOOL {
    let p = &mut *(l.0 as *mut Probe);
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, Some(&mut pid));
    if pid != p.shell && pid != std::process::id() && IsWindowVisible(h).as_bool() {
        p.live = true;
    }
    BOOL::from(!p.live)
}

unsafe extern "system" fn top(h: HWND, l: LPARAM) -> BOOL {
    let mut name = [0u16; 16];
    let n = GetClassNameW(h, &mut name).max(0) as usize;
    if name[..n] == *w!("WorkerW").as_wide() || name[..n] == *w!("Progman").as_wide() {
        let _ = EnumChildWindows(Some(h), Some(child), l);
    }
    BOOL::from(!(*(l.0 as *const Probe)).live)
}

pub fn is_live() -> bool {
    unsafe {
        let mut p = Probe { shell: 0, live: false };
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut p.shell));
        let _ = EnumWindows(Some(top), LPARAM(&mut p as *mut _ as isize));
        p.live
    }
}

pub fn stamp(screen: Area) -> String {
    if is_live() {
        return "hidup".into();
    }
    let Some((path, fit)) = source(screen) else { return "kosong".into() };
    let changed = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    format!("{path}|{fit:?}|{changed:?}")
}

pub fn crop(screen: Area, rect: Area) -> Option<Bitmap> {
    if rect.w <= 0 || rect.h <= 0 || is_live() {
        return None;
    }
    let (path, fit) = source(screen)?;
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let decoder = factory.CreateDecoderFromFilename(&HSTRING::from(path.as_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let (mut iw, mut ih) = (0u32, 0u32);
        frame.GetSize(&mut iw, &mut ih).ok()?;
        let p = place(fit, (iw, ih), screen.size())?;
        let local = ((rect.x - screen.x) as f32, (rect.y - screen.y) as f32, rect.w as f32, rect.h as f32);
        if !covers(&p, local) {
            return None;
        }
        let (sw, sh) = (p.w.round().max(1.0) as u32, p.h.round().max(1.0) as u32);
        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler.Initialize(&frame, sw, sh, WICBitmapInterpolationModeFant).ok()?;
        let x = (local.0 - p.x).round().clamp(0.0, (sw as f32 - local.2).max(0.0)) as i32;
        let y = (local.1 - p.y).round().clamp(0.0, (sh as f32 - local.3).max(0.0)) as i32;
        let clip = factory.CreateBitmapClipper().ok()?;
        clip.Initialize(&scaler, &WICRect { X: x, Y: y, Width: rect.w, Height: rect.h }).ok()?;
        let conv = factory.CreateFormatConverter().ok()?;
        conv.Initialize(&clip, &GUID_WICPixelFormat32bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let mut bgra = vec![0u8; (rect.w * rect.h * 4) as usize];
        conv.CopyPixels(std::ptr::null(), rect.w as u32 * 4, &mut bgra).ok()?;
        Some(Bitmap { w: rect.w as u32, h: rect.h as u32, bgra })
    }
}
