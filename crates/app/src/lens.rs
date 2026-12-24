use nacre_core::display::Area;
use nacre_core::lens::{refract, shape, soften, Picture};
use nacre_platform::icons::Bitmap;
use nacre_platform::wallpaper;
use std::sync::Mutex;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Request {
    pub screen: Area,
    pub card: Area,
    pub radius: f32,
    pub scale: f32,
    pub sigma: f32,
    pub saturation: f32,
}

pub struct Ready {
    pub request: Request,
    pub stamp: String,
    pub image: Option<Bitmap>,
}

static READY: Mutex<Vec<(isize, Ready)>> = Mutex::new(Vec::new());

fn build(r: &Request) -> Option<Bitmap> {
    let mut behind = wallpaper::crop(r.screen, r.card)?;
    soften(&mut behind.bgra, behind.w, behind.h, (r.sigma * 0.35).max(0.6));
    let s = shape(r.card.w as f32, r.card.h as f32, r.radius, r.scale);
    let bgra = refract(&s, &Picture { w: behind.w, h: behind.h, bgra: &behind.bgra }, (0.0, 0.0), r.saturation);
    Some(Bitmap { w: s.w, h: s.h, bgra })
}

pub fn request(r: Request, known: String, owner: isize, hwnd: HWND, msg: u32) {
    let target = hwnd.0 as isize;
    let _ = std::thread::Builder::new().name("abra-lens".into()).spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let stamp = wallpaper::stamp(r.screen);
        if stamp != known {
            let image = build(&r);
            let mut all = READY.lock().unwrap_or_else(|e| e.into_inner());
            all.retain(|k| k.0 != owner);
            all.push((owner, Ready { request: r, stamp, image }));
        }
        unsafe {
            if com {
                CoUninitialize();
            }
            let _ = PostMessageW(Some(HWND(target as *mut _)), msg, WPARAM(0), LPARAM(owner));
        }
    });
}

pub fn take(owner: isize) -> Option<Ready> {
    let mut all = READY.lock().unwrap_or_else(|e| e.into_inner());
    let at = all.iter().position(|k| k.0 == owner)?;
    Some(all.swap_remove(at).1)
}
