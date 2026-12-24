use nacre_core::pointer::{cur_file, draw, spinner, Pointer};
use std::path::Path;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RRF_NOEXPAND};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    LoadImageW, SetSystemCursor, SystemParametersInfoW, HCURSOR, IMAGE_CURSOR, LR_LOADFROMFILE, OCR_APPSTARTING, OCR_CROSS, OCR_HAND, OCR_HELP, OCR_IBEAM, OCR_NO,
    OCR_NORMAL, OCR_SIZEALL, OCR_SIZENESW, OCR_SIZENS, OCR_SIZENWSE, OCR_SIZEWE, OCR_WAIT, SPI_SETCURSORS, SYSTEM_CURSOR_ID, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

const SET: [(SYSTEM_CURSOR_ID, Pointer, &str); 13] = [
    (OCR_NORMAL, Pointer::Arrow, "panah.cur"),
    (OCR_APPSTARTING, Pointer::Arrow, "panah.cur"),
    (OCR_IBEAM, Pointer::Text, "teks.cur"),
    (OCR_HAND, Pointer::Hand, "tangan.cur"),
    (OCR_CROSS, Pointer::Cross, "silang.cur"),
    (OCR_SIZEWE, Pointer::Horizontal, "datar.cur"),
    (OCR_SIZENS, Pointer::Vertical, "tegak.cur"),
    (OCR_SIZENWSE, Pointer::DiagonalDown, "miring1.cur"),
    (OCR_SIZENESW, Pointer::DiagonalUp, "miring2.cur"),
    (OCR_SIZEALL, Pointer::Move, "geser.cur"),
    (OCR_NO, Pointer::Forbidden, "larang.cur"),
    (OCR_HELP, Pointer::Help, "bantuan.cur"),
    (OCR_WAIT, Pointer::Busy, "tunggu.ani"),
];

pub fn restore(flag: &Path) {
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    let _ = std::fs::remove_file(flag);
}

pub fn flagged(flag: &Path) -> bool {
    flag.exists()
}

pub fn recover_leftover(flag: &Path) -> bool {
    if flagged(flag) {
        restore(flag);
        true
    } else {
        false
    }
}

fn number(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let mut v = 0u32;
    let mut size = 4u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut size)) }.is_ok().then_some(v)
}

pub fn is_standard(arrow: &str, kind: Option<u32>) -> bool {
    let file = arrow.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    kind.unwrap_or(0) == 0 && (file.is_empty() || file.starts_with("aero_arrow"))
}

pub fn chosen_by_user() -> bool {
    let mut buf = [0u16; 260];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
    let ok = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Control Panel\\Cursors"), w!("Arrow"), flags, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) }.is_ok();
    let end = buf.iter().position(|c| *c == 0).unwrap_or(0);
    let arrow = if ok { String::from_utf16_lossy(&buf[..end]) } else { String::new() };
    !is_standard(&arrow, number(w!("Software\\Microsoft\\Accessibility"), w!("CursorType")))
}

pub fn size() -> u32 {
    let base = number(w!("Control Panel\\Cursors"), w!("CursorBaseSize")).unwrap_or(32).clamp(32, 128);
    let dpi = unsafe { GetDpiForSystem() }.max(96);
    (base * dpi / 96).clamp(32, 256)
}

pub fn build(dir: &Path, size: u32) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mark = dir.join(format!("ukuran-{size}-{}", env!("CARGO_PKG_VERSION")));
    if mark.exists() {
        return Ok(());
    }
    for (_, kind, name) in SET {
        let data = if kind == Pointer::Busy { spinner(size) } else { cur_file(size, kind.hotspot(size), &draw(kind, size, 0.0)) };
        std::fs::write(dir.join(name), data)?;
    }
    for old in std::fs::read_dir(dir)?.flatten().filter(|f| f.file_name().to_string_lossy().starts_with("ukuran-")) {
        let _ = std::fs::remove_file(old.path());
    }
    std::fs::write(mark, b"")
}

pub fn load(dir: &Path, name: &str, size: u32) -> Option<HCURSOR> {
    let path = HSTRING::from(dir.join(name).as_os_str());
    unsafe { LoadImageW(None, &path, IMAGE_CURSOR, size as i32, size as i32, LR_LOADFROMFILE) }.ok().map(|h| HCURSOR(h.0))
}

pub fn apply(dir: &Path, flag: &Path) -> Result<usize, String> {
    let size = size();
    build(dir, size).map_err(|e| e.to_string())?;
    let ready: Vec<(SYSTEM_CURSOR_ID, HCURSOR)> = SET.iter().filter_map(|(id, _, name)| Some((*id, load(dir, name, size)?))).collect();
    if ready.len() != SET.len() {
        return Err(format!("hanya {} dari {} kursor terbaca", ready.len(), SET.len()));
    }
    std::fs::write(flag, b"").map_err(|e| e.to_string())?;
    Ok(ready.into_iter().filter(|(id, c)| unsafe { SetSystemCursor(*c, *id) }.is_ok()).count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn personal_and_accessible_cursors_are_left_alone() {
        assert!(is_standard("", None));
        assert!(is_standard(r"%SystemRoot%\cursors\aero_arrow.cur", Some(0)));
        assert!(is_standard(r"C:\Windows\cursors\aero_arrow_l.cur", None));
        assert!(!is_standard(r"C:\Users\x\Cursors\naruto.cur", None));
        assert!(!is_standard(r"%SystemRoot%\cursors\aero_arrow.cur", Some(6)));
    }

    #[test]
    fn windows_accepts_every_drawn_cursor() {
        let dir = std::env::temp_dir().join(format!("abra-kursor-uji-{}", std::process::id()));
        for size in [32, 40, 64] {
            build(&dir, size).unwrap();
            for (_, kind, name) in SET {
                assert!(load(&dir, name, size).is_some(), "{kind:?} ditolak Windows pada {size}px");
            }
        }
        for f in std::fs::read_dir(&dir).unwrap().flatten() {
            let _ = std::fs::remove_file(f.path());
        }
        let _ = std::fs::remove_dir(&dir);
    }
}
