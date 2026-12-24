use crate::icons::Bitmap;
use windows::core::HSTRING;
use windows::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW, GetTextExtentPoint32W,
    SelectObject, SetBkMode, SetTextColor, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DIB_RGB_COLORS, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FF_DONTCARE, HGDIOBJ,
    OUT_DEFAULT_PRECIS, TRANSPARENT, VARIABLE_PITCH,
};

pub const ICON_FACE: &str = "Segoe Fluent Icons";
pub const BUNDLED_FACE: &str = "ABRA Inter";

static PREFERRED: std::sync::OnceLock<&'static [&'static str]> = std::sync::OnceLock::new();

pub fn prefer(faces: &'static [&'static str]) {
    let _ = PREFERRED.set(faces);
}

pub fn text_face() -> &'static str {
    static FACE: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    FACE.get_or_init(|| {
        let bundled = load_bundled_fonts();
        let first = pick_face(bundled, font_exists("Segoe UI Variable Text"));
        let wanted = PREFERRED.get().and_then(|list| list.iter().copied().find(|f| (*f == BUNDLED_FACE && bundled) || (*f != BUNDLED_FACE && font_exists(f))));
        if let Some(w) = wanted.filter(|w| *w != first) {
            if renders_latin(w) {
                crate::log::line("font", &format!("memakai font pilihan {w}"));
                return w;
            }
        }
        for f in [first, "Segoe UI Variable Text", "Segoe UI", "Arial"] {
            if renders_latin(f) {
                if f != first {
                    crate::log::line("font", &format!("{first} tidak bisa menggambar huruf Latin; memakai {f}"));
                }
                return f;
            }
        }
        "Segoe UI"
    })
}

const SAMPLE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

pub fn renders_latin(face: &str) -> bool {
    use windows::Win32::Graphics::Gdi::{GetGlyphIndicesW, GGI_MARK_NONEXISTING_GLYPHS};
    unsafe {
        let dc = CreateCompatibleDC(None);
        let f = font(&Style { px: 16, weight: 400 }, face);
        let old = SelectObject(dc, HGDIOBJ(f.0));
        let wide: Vec<u16> = SAMPLE.encode_utf16().collect();
        let mut out = vec![0u16; wide.len()];
        let n = GetGlyphIndicesW(dc, &HSTRING::from(SAMPLE), wide.len() as i32, out.as_mut_ptr(), GGI_MARK_NONEXISTING_GLYPHS);
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(f.0));
        let _ = DeleteDC(dc);
        n as usize == wide.len() && out.iter().all(|g| *g != 0xFFFF)
    }
}

pub fn pick_face(bundled_inter: bool, segoe_variable: bool) -> &'static str {
    if bundled_inter {
        BUNDLED_FACE
    } else if segoe_variable {
        "Segoe UI Variable Text"
    } else {
        "Segoe UI"
    }
}

fn load_bundled_fonts() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let Some(dir) = exe.parent().map(|d| d.join("fonts")) else { return false };
    register_fonts_in(&dir)
}

pub fn register_fonts_in(dir: &std::path::Path) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::{AddFontResourceExW, FONT_RESOURCE_CHARACTERISTICS};
    let Ok(rd) = std::fs::read_dir(dir) else { return false };
    let mut inter = false;
    for e in rd.flatten() {
        let p = e.path();
        let ok = p.extension().and_then(|x| x.to_str()).map(|x| x.eq_ignore_ascii_case("ttf") || x.eq_ignore_ascii_case("otf")).unwrap_or(false);
        if ok {
            let w: Vec<u16> = p.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
            let added = unsafe { AddFontResourceExW(PCWSTR(w.as_ptr()), FONT_RESOURCE_CHARACTERISTICS(0x10), None) };
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
            if added > 0 && name.starts_with("inter-regular") {
                inter = true;
            }
        }
    }
    inter
}

fn font_exists(face: &str) -> bool {
    use windows::Win32::Foundation::LPARAM;
    use windows::Win32::Graphics::Gdi::{EnumFontFamiliesExW, LOGFONTW, TEXTMETRICW};
    unsafe extern "system" fn found(_: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, lp: LPARAM) -> i32 {
        *(lp.0 as *mut bool) = true;
        0
    }
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut lf = LOGFONTW { lfCharSet: DEFAULT_CHARSET, ..Default::default() };
        for (i, c) in face.encode_utf16().take(31).enumerate() {
            lf.lfFaceName[i] = c;
        }
        let mut hit = false;
        EnumFontFamiliesExW(dc, &lf, Some(found), LPARAM(&mut hit as *mut bool as isize), 0);
        let _ = DeleteDC(dc);
        hit
    }
}

pub struct Style {
    pub px: i32,
    pub weight: i32,
}

fn font(style: &Style, face: &str) -> windows::Win32::Graphics::Gdi::HFONT {
    unsafe {
        CreateFontW(
            -style.px,
            0,
            0,
            0,
            style.weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            (VARIABLE_PITCH.0 | FF_DONTCARE.0) as u32,
            &HSTRING::from(face),
        )
    }
}

pub fn measure(text: &str, style: &Style) -> (i32, i32) {
    measure_face(text, style, text_face())
}

pub fn measure_face(text: &str, style: &Style, face: &str) -> (i32, i32) {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let big = Style { px: style.px * SS, weight: style.weight };
        let f = font(&big, face);
        let old = SelectObject(dc, HGDIOBJ(f.0));
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut sz = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &wide, &mut sz);
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(f.0));
        let _ = DeleteDC(dc);
        ((sz.cx + SS - 1) / SS, (sz.cy + SS - 1) / SS)
    }
}

pub fn render(text: &str, style: &Style, w: i32, h: i32) -> Option<Bitmap> {
    render_face(text, style, text_face(), w, h)
}

pub fn render_face(text: &str, style: &Style, face: &str, w: i32, h: i32) -> Option<Bitmap> {
    if w <= 0 || h <= 0 || text.is_empty() {
        return None;
    }
    let big = render_raw(text, &Style { px: style.px * SS, weight: style.weight }, face, w * SS, h * SS)?;
    let (w, h, s) = (w as usize, h as usize, SS as usize);
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0u32;
            for dy in 0..s {
                let row = ((y * s + dy) * w * s + x * s) * 4;
                for dx in 0..s {
                    sum += big.bgra[row + dx * 4 + 3] as u32;
                }
            }
            let a = (sum / (s * s) as u32) as u8;
            out[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&[a, a, a, a]);
        }
    }
    Some(Bitmap { w: w as u32, h: h as u32, bgra: out })
}

const SS: i32 = 3;

fn render_raw(text: &str, style: &Style, face: &str, w: i32, h: i32) -> Option<Bitmap> {
    if w <= 0 || h <= 0 || text.is_empty() {
        return None;
    }
    unsafe {
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let dib = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        if bits.is_null() {
            let _ = DeleteDC(dc);
            return None;
        }
        let old_bmp = SelectObject(dc, HGDIOBJ(dib.0));
        let f = font(style, face);
        let old_font = SelectObject(dc, HGDIOBJ(f.0));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0x00FF_FFFF));
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let mut rc = RECT { left: 0, top: 0, right: w, bottom: h };
        DrawTextW(dc, &mut wide, &mut rc, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);

        let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
        let mut out = vec![0u8; src.len()];
        for (s, d) in src.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
            let a = s[0].max(s[1]).max(s[2]);
            d.copy_from_slice(&[a, a, a, a]);
        }
        SelectObject(dc, old_font);
        SelectObject(dc, old_bmp);
        let _ = DeleteObject(HGDIOBJ(f.0));
        let _ = DeleteObject(HGDIOBJ(dib.0));
        let _ = DeleteDC(dc);
        Some(Bitmap { w: w as u32, h: h as u32, bgra: out })
    }
}

// Bitmap teks 1:1 tanpa stretch; offset pecahan (mis. 2.5) membuat compositor
// menyampel ulang secara bilinear sehingga teks buram. Bulatkan ke piksel utuh.
// floor(v + 0.5) dipakai karena konsisten terhadap geseran (tidak seperti round()
// yang menjauhi nol pada .5 negatif).
pub fn snap(v: f32) -> f32 {
    (v + 0.5).floor()
}

// Offset lokal anak bila induknya dipasang di snap(parent): posisi absolut anak
// (snap(parent) + hasil) jatuh tepat di snap(parent + local), tanpa selisih 1 px
// yang muncul bila induk dan anak dibulatkan masing-masing.
pub fn snap_in(parent: f32, local: f32) -> f32 {
    snap(parent + local) - snap(parent)
}

#[cfg(test)]
mod tests {
    use super::{pick_face, renders_latin, snap, snap_in, text_face};

    #[test]
    fn snap_lands_on_whole_pixels() {
        assert_eq!(snap(2.5), 3.0);
        assert_eq!(snap(3.5), 4.0);
        assert_eq!(snap(13.49), 13.0);
        assert_eq!(snap(18.0), 18.0);
        assert_eq!(snap(-0.5), 0.0);
        assert_eq!(snap(-167.5), -167.0);
        assert_eq!(snap(-2.6), -3.0);
        // konsisten terhadap geseran bilangan bulat
        for v in [-3.5f32, -0.25, 0.5, 9.5, 12.75] {
            assert_eq!(snap(v + 7.0), snap(v) + 7.0);
        }
    }

    #[test]
    fn snap_in_keeps_absolute_position_whole_under_a_fractional_parent() {
        // 125 %: view_top = 167.5; induk dipasang di snap(167.5) = 168
        let parent = 167.5f32;
        for local in [-167.5f32, -170.25, -179.5, 9.5, 0.0, 3.4] {
            let abs = snap(parent) + snap_in(parent, local);
            assert_eq!(abs, snap(parent + local));
            assert_eq!(abs.fract(), 0.0);
        }
        // membulatkan induk dan anak masing-masing meleset 1 px; snap_in tidak
        assert_eq!(snap(parent) + snap(-167.5), 1.0);
        assert_eq!(snap(parent) + snap_in(parent, -167.5), 0.0);
        // induk sudah utuh: sama dengan membulatkan offset lokal saja
        assert_eq!(snap_in(56.0, -13.5), snap(-13.5));
    }

    #[test]
    fn never_picks_fonts_installed_by_the_user() {
        assert_eq!(pick_face(true, true), super::BUNDLED_FACE);
        assert_eq!(pick_face(false, true), "Segoe UI Variable Text");
        assert_eq!(pick_face(false, false), "Segoe UI");
        for f in [pick_face(true, false), pick_face(false, true), pick_face(false, false)] {
            assert!(!f.contains("SF Pro"));
        }
    }

    #[test]
    fn bundled_family_has_its_own_name_and_every_weight() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("assets").join("fonts");
        assert!(super::register_fonts_in(&dir));
        let w: Vec<i32> = [400, 500, 600, 700]
            .iter()
            .map(|wt| super::measure_face("Sedang Diputar Sab 21 Nov", &super::Style { px: 40, weight: *wt }, super::BUNDLED_FACE).0)
            .collect();
        assert!(w.windows(2).all(|p| p[0] < p[1]), "Regular, Medium, SemiBold dan Bold harus berbeda: {w:?}");
        assert_ne!(super::BUNDLED_FACE, "Inter", "nama keluarga harus unik supaya tidak bentrok dengan Inter di sistem");
    }

    #[test]
    fn real_faces_render_latin_and_a_missing_face_still_falls_back() {
        assert!(renders_latin("Segoe UI"));
        assert!(renders_latin("Arial"));
        assert!(!text_face().is_empty());
        assert!(renders_latin(text_face()));
    }
}
