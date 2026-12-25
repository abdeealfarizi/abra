//! Reads the desktop wallpaper behind a strip at the top of a monitor and returns its
//! average luminance, so a transparent bar can pick a text colour that stays readable.

use nacre_core::display::Area;
use nacre_core::wallpaper::{self as wp, Fit};
use windows::core::PCWSTR;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};

/// Wallpaper luminance (0 to 1) behind the top `strip_h` pixels of `mon`; `virt` is the
/// virtual desktop, used when the wallpaper spans every monitor. `None` when Windows
/// will not say what the wallpaper is.
pub fn top_luminance(mon: Area, virt: Area, strip_h: i32) -> Option<f32> {
    unsafe {
        let dw: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok()?;
        let solid = dw
            .GetBackgroundColor()
            .map(|c| wp::luminance([(c.0 & 0xFF) as u8, ((c.0 >> 8) & 0xFF) as u8, ((c.0 >> 16) & 0xFF) as u8]))
            .unwrap_or(0.0);
        // Monitor not found: say nothing, so the bar keeps its usual white text. A found
        // monitor with no picture shows only the solid colour.
        let path = path_for(&dw, mon)?;
        if path.is_empty() {
            return Some(solid);
        }
        let fit = dw.GetPosition().map(|p| Fit::from_dwpos(p.0)).unwrap_or(Fit::Fill);
        // Windows broadcasts setting changes often; only decode when the picture, its
        // placement or the monitors actually changed (Spotlight rewrites the same file).
        let stamp = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let key = Key { path: path.clone(), fit, stamp, mon, virt, strip_h, solid: solid.to_bits() };
        let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((k, v)) = cache.as_ref() {
            if *k == key {
                return Some(*v);
            }
        }
        let canvas = match fit {
            Fit::Span => ((virt.x - mon.x) as f32, (virt.y - mon.y) as f32, virt.w as f32, virt.h as f32),
            _ => (0.0, 0.0, mon.w as f32, mon.h as f32),
        };
        // A picture Windows shows but WIC cannot read: unknown, not "solid colour".
        let (lum, cover) = sample(&path, fit, canvas, mon.w as f32, strip_h as f32)?;
        let v = wp::behind(Some((lum, cover)), solid, 0.0);
        crate::log::line("wallpaper", &format!("fit {fit:?} image {lum:.3} cover {cover:.2} solid {solid:.3} -> {v:.3}"));
        *cache = Some((key, v));
        Some(v)
    }
}

#[derive(PartialEq)]
struct Key {
    path: String,
    fit: Fit,
    stamp: Option<std::time::SystemTime>,
    mon: Area,
    virt: Area,
    strip_h: i32,
    solid: u32,
}

static CACHE: std::sync::Mutex<Option<(Key, f32)>> = std::sync::Mutex::new(None);

/// The wallpaper file of the monitor whose rectangle is `mon`.
unsafe fn path_for(dw: &IDesktopWallpaper, mon: Area) -> Option<String> {
    let n = dw.GetMonitorDevicePathCount().ok()?;
    for i in 0..n {
        let Ok(id) = dw.GetMonitorDevicePathAt(i) else { continue };
        let hit = dw
            .GetMonitorRECT(PCWSTR(id.0))
            .map(|r| r.left == mon.x && r.top == mon.y && r.right - r.left == mon.w && r.bottom - r.top == mon.h)
            .unwrap_or(false);
        let path = if hit { dw.GetWallpaper(PCWSTR(id.0)).ok() } else { None };
        CoTaskMemFree(Some(id.0 as *const _));
        if let Some(p) = path {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            return Some(s);
        }
    }
    None
}

/// Average luminance of the image under the strip and the share of the strip it covers.
unsafe fn sample(path: &str, fit: Fit, canvas: (f32, f32, f32, f32), mon_w: f32, strip_h: f32) -> Option<(f32, f32)> {
    let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
    let decoder = factory
        .CreateDecoderFromFilename(&windows::core::HSTRING::from(path), None, windows::Win32::Foundation::GENERIC_READ, WICDecodeMetadataCacheOnDemand)
        .ok()?;
    let frame = decoder.GetFrame(0).ok()?;
    let (mut iw, mut ih) = (0u32, 0u32);
    frame.GetSize(&mut iw, &mut ih).ok()?;
    let placed = wp::place(fit, (iw, ih), canvas);
    // No part of the picture under the strip (e.g. Fit with bands): only the solid colour shows.
    let Some(src) = wp::strip_source(fit, placed, (iw, ih), mon_w, strip_h) else { return Some((0.0, 0.0)) };
    let clipper = factory.CreateBitmapClipper().ok()?;
    clipper.Initialize(&frame, &WICRect { X: src.x as i32, Y: src.y as i32, Width: src.w as i32, Height: src.h as i32 }).ok()?;
    let (sw, sh) = (src.w.min(256), src.h.min(8));
    let scaler = factory.CreateBitmapScaler().ok()?;
    scaler.Initialize(&clipper, sw, sh, WICBitmapInterpolationModeFant).ok()?;
    let conv = factory.CreateFormatConverter().ok()?;
    conv.Initialize(&scaler, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)
        .ok()?;
    let mut buf = vec![0u8; (sw * sh * 4) as usize];
    conv.CopyPixels(std::ptr::null(), sw * 4, &mut buf).ok()?;
    let n = (sw * sh) as f32;
    let sum: f32 = buf.chunks_exact(4).map(|p| wp::luminance([p[2], p[1], p[0]])).sum();
    Some((sum / n, src.cover))
}
