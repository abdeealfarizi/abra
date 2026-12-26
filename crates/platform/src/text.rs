use crate::icons::Bitmap;
use crate::varfont::{self, Cut};
use nacre_core::glyphs;
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW, ExtTextOutW, GdiFlush, GetTextExtentExPointW,
    GetGlyphOutlineW, GetTextExtentPoint32W, GetTextMetricsW, ETO_OPTIONS, FIXED, GDI_ERROR, GET_GLYPH_OUTLINE_FORMAT, GGO_GRAY8_BITMAP, GGO_METRICS, GLYPHMETRICS, HBITMAP, HDC, HFONT, MAT2, TEXTMETRICW,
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
    let (face, wide) = (suited(text, style, face), text.encode_utf16().collect::<Vec<u16>>());
    if let (true, Some(fold)) = (face == varfont::FACE, fitting(text, face, style.px)) {
        let nib = nib(style, fold, face);
        let end = glyphs::spaced(&nib.edges(&wide), glyphs::tracking(style.px, fold)).last().copied().unwrap_or(0);
        return ((end + fold - 1) / fold, (nib.line + fold - 1) / fold);
    }
    let coarse = nib(style, SS, face);
    let mut sz = SIZE::default();
    unsafe {
        let _ = GetTextExtentPoint32W(coarse.dc, &wide, &mut sz);
    }
    let (w, h) = ((sz.cx + SS - 1) / SS, (sz.cy + SS - 1) / SS);
    match fitting(text, face, style.px) {
        Some(fold) => {
            let end = glyphs::spaced(&nib(style, fold, face).edges(&wide), glyphs::tracking(style.px, fold)).last().copied();
            (end.map_or(w, |e| (e + fold - 1) / fold), h)
        }
        None => (w, h),
    }
}

fn suited<'a>(text: &str, style: &Style, face: &'a str) -> &'a str {
    if face != varfont::FACE {
        return face;
    }
    let ready = !text.is_empty() && glyphs::plain(text) && nib(style, wide_fold(style.px), face).cut.as_ref().is_some_and(|c| c.covers(text));
    if ready { face } else { OLD_FACE }
}

fn wide_fold(px: i32) -> i32 {
    glyphs::fold(px).unwrap_or(SS)
}

fn fitting(text: &str, face: &str, px: i32) -> Option<i32> {
    let fold = if face == varfont::FACE && px > 0 { Some(wide_fold(px)) } else { glyphs::fold(px) };
    fold.filter(|_| face != ICON_FACE && !text.is_empty() && glyphs::plain(text))
}

pub fn render(text: &str, style: &Style, w: i32, h: i32) -> Option<Bitmap> {
    render_face(text, style, text_face(), w, h)
}

pub fn render_face(text: &str, style: &Style, face: &str, w: i32, h: i32) -> Option<Bitmap> {
    if w <= 0 || h <= 0 || text.is_empty() {
        return None;
    }
    let face = suited(text, style, face);
    if let Some(b) = fitting(text, face, style.px).and_then(|fold| render_fitted(text, style, face, w, h, fold)) {
        return Some(b);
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
const OLD_FACE: &str = "Segoe UI";

const FINE: i32 = 8;
const DOTS: u16 = 0x2026;
const SHEET_W: i32 = 1600;
const SHEET_H: i32 = 200;

const MOST_NIBS: usize = 48;
const LAST_LETTER: char = '\u{52F}';

struct Nib {
    cut: Option<Cut>,
    dc: HDC,
    font: HFONT,
    line: i32,
    ascent: i32,
    heights: OnceCell<Option<glyphs::Heights>>,
    stems: RefCell<HashMap<char, Vec<(i32, i32)>>>,
}

type NibBook = HashMap<(String, i32, i32, i32), Rc<Nib>>;

thread_local! {
    static NIBS: RefCell<NibBook> = RefCell::new(HashMap::new());
    static SHEET: RefCell<Option<Sheet>> = const { RefCell::new(None) };
}

fn nib(style: &Style, fold: i32, face: &str) -> Rc<Nib> {
    let big = Style { px: style.px * fold, weight: style.weight };
    NIBS.with(|n| {
        let mut n = n.borrow_mut();
        let key = (face.to_string(), big.px, big.weight, fold);
        if let Some(found) = n.get(&key) {
            return found.clone();
        }
        if n.len() >= MOST_NIBS {
            n.clear();
        }
        let cut = if face == varfont::FACE { Cut::new(style.px, style.weight, fold) } else { None };
        let fresh = Rc::new(Nib::new(&big, face, cut));
        n.insert(key, fresh.clone());
        fresh
    })
}

impl Nib {
    fn new(style: &Style, face: &str, cut: Option<Cut>) -> Nib {
        let mut m = TEXTMETRICW::default();
        let (dc, font) = (unsafe { CreateCompatibleDC(None) }, font(style, face));
        unsafe {
            SelectObject(dc, HGDIOBJ(font.0));
            let _ = GetTextMetricsW(dc, &mut m);
        }
        let (line, ascent) = cut.as_ref().map_or((m.tmHeight, m.tmAscent), |c| (c.line, c.ascent));
        Nib { cut, dc, font, line, ascent, heights: OnceCell::new(), stems: RefCell::default() }
    }

    fn edges(&self, wide: &[u16]) -> Vec<i32> {
        if let Some(c) = &self.cut {
            return c.edges(wide).unwrap_or_default();
        }
        let mut out = vec![0i32; wide.len()];
        let mut size = SIZE::default();
        let ok = unsafe { GetTextExtentExPointW(self.dc, PCWSTR(wide.as_ptr()), wide.len() as i32, 0, None, Some(out.as_mut_ptr()), &mut size) };
        if ok.as_bool() { out } else { Vec::new() }
    }

    fn glyph(&self, c: char, how: GET_GLYPH_OUTLINE_FORMAT, into: Option<&mut Vec<u8>>) -> Option<GLYPHMETRICS> {
        let one = FIXED { fract: 0, value: 1 };
        let same = MAT2 { eM11: one, eM22: one, ..Default::default() };
        let mut m = GLYPHMETRICS::default();
        unsafe {
            let size = GetGlyphOutlineW(self.dc, c as u32, how, &mut m, 0, None, &same);
            if size == GDI_ERROR as u32 {
                return None;
            }
            if let Some(buf) = into {
                buf.resize(size as usize, 0);
                if size > 0 && GetGlyphOutlineW(self.dc, c as u32, how, &mut m, size, Some(buf.as_mut_ptr() as *mut _), &same) == GDI_ERROR as u32 {
                    return None;
                }
            }
        }
        Some(m)
    }

    fn bounds(&self, c: char) -> Option<(i32, i32)> {
        if let Some(cut) = &self.cut {
            return cut.draw(&c.to_string(), &[0]).map(|s| (s.top, s.h as i32));
        }
        self.glyph(c, GGO_METRICS, None).map(|m| (m.gmptGlyphOrigin.y, m.gmBlackBoxY as i32))
    }

    fn picture(&self, c: char) -> Option<varfont::Shape> {
        if let Some(cut) = &self.cut {
            return cut.draw(&c.to_string(), &[0]);
        }
        let mut raw = Vec::new();
        let m = self.glyph(c, GGO_GRAY8_BITMAP, Some(&mut raw))?;
        let w = m.gmBlackBoxX as usize;
        if w == 0 {
            return None;
        }
        let ink: Vec<u8> = raw.chunks_exact(w.next_multiple_of(4)).filter_map(|r| r.get(..w)).flatten().map(|v| ((*v as u32 * 255) / 64).min(255) as u8).collect();
        Some(varfont::Shape { left: m.gmptGlyphOrigin.x, top: m.gmptGlyphOrigin.y, w, h: ink.len() / w, ink })
    }

    fn heights(&self, fold: i32) -> Option<&glyphs::Heights> {
        self.heights
            .get_or_init(|| {
                let box_of = |c: char| self.bounds(c).map(|(top, tall)| (top as f32 / fold as f32, tall as f32 / fold as f32));
                let ((x, _), (cap, _), (tall, _), (top, deep)) = (box_of('x')?, box_of('H')?, box_of('d')?, box_of('o')?);
                Some(glyphs::Heights { x, cap, tall, over: (deep - top).clamp(0.0, x / 8.0) })
            })
            .as_ref()
    }

    fn strokes(&self, c: char, x_height: usize) -> Vec<(i32, i32)> {
        let Some(m) = self.picture(c) else { return Vec::new() };
        let top = m.top - x_height as i32;
        if m.w == 0 || top < 0 {
            return Vec::new();
        }
        match m.ink.get(top as usize * m.w..(top as usize + x_height) * m.w) {
            Some(ink) => glyphs::stems(ink, m.w).into_iter().map(|(l, r)| (l + m.left, r + m.left)).collect(),
            None => Vec::new(),
        }
    }

    fn starts(&self, text: &str, edges: &[i32], fold: i32, x: f32) -> Vec<i32> {
        let mut known = self.stems.borrow_mut();
        let mut at = 0;
        text.chars()
            .zip(edges)
            .map(|(ch, edge)| {
                let from = std::mem::replace(&mut at, *edge);
                if ch > LAST_LETTER || !ch.is_alphanumeric() {
                    return from;
                }
                let strokes = known.entry(ch).or_insert_with(|| self.strokes(ch, (x * fold as f32).round() as usize));
                from + glyphs::nudge(from, strokes, fold)
            })
            .collect()
    }
}

impl Drop for Nib {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(HGDIOBJ(self.font.0));
        }
    }
}

struct Sheet {
    dc: HDC,
    dib: HBITMAP,
    first: HGDIOBJ,
    bits: *mut u8,
    w: i32,
    h: i32,
}

impl Sheet {
    fn new(w: i32, h: i32) -> Option<Sheet> {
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
        unsafe {
            let dc = CreateCompatibleDC(None);
            let Ok(dib) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(dc);
                return None;
            };
            let first = SelectObject(dc, HGDIOBJ(dib.0));
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0x00FF_FFFF));
            let s = Sheet { dc, dib, first, bits: bits as *mut u8, w, h };
            (!s.bits.is_null()).then_some(s)
        }
    }

    fn stride(&self) -> usize {
        self.w as usize * 4
    }

    fn write(&mut self, nib: &Nib, rows: i32, x: i32, y: i32, wide: &[u16], steps: &[i32]) -> Option<&[u8]> {
        if rows > self.h || steps.len() != wide.len() {
            return None;
        }
        let used = self.stride() * rows as usize;
        unsafe {
            std::ptr::write_bytes(self.bits, 0, used);
            let before = SelectObject(self.dc, HGDIOBJ(nib.font.0));
            let ok = ExtTextOutW(self.dc, x, y, ETO_OPTIONS(0), None, PCWSTR(wide.as_ptr()), wide.len() as u32, Some(steps.as_ptr()));
            let _ = GdiFlush();
            SelectObject(self.dc, before);
            ok.as_bool().then(|| std::slice::from_raw_parts(self.bits, used))
        }
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.first);
            let _ = DeleteObject(HGDIOBJ(self.dib.0));
            let _ = DeleteDC(self.dc);
        }
    }
}

pub fn stops(text: &str, style: &Style) -> Vec<f32> {
    stops_face(text, style, text_face())
}

fn stops_face(text: &str, style: &Style, face: &str) -> Vec<f32> {
    let face = suited(text, style, face);
    let fold = fitting(text, face, style.px);
    let by = fold.map_or(0.0, |f| glyphs::tracking(style.px, f));
    let fold = fold.unwrap_or(FINE);
    let wide: Vec<u16> = text.encode_utf16().collect();
    let edges = glyphs::spaced(&nib(style, fold, face).edges(&wide), by);
    let mut out = vec![0.0];
    let mut unit = 0usize;
    for ch in text.chars() {
        unit += ch.len_utf16();
        out.push(edges.get(unit - 1).copied().unwrap_or(0) as f32 / fold as f32);
    }
    out
}

fn laid(s: &varfont::Shape, at: (i32, i32), cols: usize, rows: usize) -> Vec<u8> {
    let mut out = vec![0u8; cols * rows];
    if s.w == 0 {
        return out;
    }
    let skip = (-at.0).max(0) as usize;
    let x = at.0.max(0) as usize;
    for (i, line) in s.ink.chunks_exact(s.w).enumerate() {
        let y = at.1 + i as i32;
        if y < 0 || y as usize >= rows || x >= cols || skip >= s.w {
            continue;
        }
        let n = (s.w - skip).min(cols - x);
        let to = y as usize * cols + x;
        if let (Some(d), Some(l)) = (out.get_mut(to..to + n), line.get(skip..skip + n)) {
            d.copy_from_slice(l);
        }
    }
    out
}

fn render_fitted(text: &str, style: &Style, face: &str, w: i32, h: i32, fold: i32) -> Option<Bitmap> {
    let nib = nib(style, fold, face);
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let mut edges = glyphs::spaced(&nib.edges(&wide), glyphs::tracking(style.px, fold));
    if edges.len() != wide.len() || wide.len() != text.chars().count() {
        return None;
    }
    let dots = nib.edges(&[DOTS]).first().copied().unwrap_or(0);
    if let Some(n) = glyphs::keep(&edges, dots, w * fold) {
        wide.truncate(n);
        edges.truncate(n);
        wide.push(DOTS);
        edges.push(edges.last().copied().unwrap_or(0) + dots);
    }
    let heights = nib.heights(fold)?;
    let mut starts = nib.starts(&String::from_utf16_lossy(&wide), &edges, fold, heights.x);
    starts.push(edges.last().copied().unwrap_or(0));
    let steps: Vec<i32> = starts.iter().zip(starts.iter().skip(1)).map(|(a, b)| b - a).collect();
    let base = glyphs::baseline(h, nib.line, nib.ascent, fold);
    let (cols, rows) = (w * fold, h * fold);
    let from = starts.first().copied().unwrap_or(0);
    if let Some(cut) = &nib.cut {
        let shape = cut.draw(&String::from_utf16_lossy(&wide), &steps)?;
        let ink = laid(&shape, (from + shape.left, base * fold - shape.top), cols as usize, rows as usize);
        let page = glyphs::Page { ink: &ink, stride: cols as usize, step: 1, lit: 1 };
        let alpha = glyphs::shrink(&page, w as usize, h as usize, fold as usize, base, &glyphs::Rungs::new(heights));
        return Some(Bitmap { w: w as u32, h: h as u32, bgra: alpha.into_iter().flat_map(|a| [a; 4]).collect() });
    }
    let alpha = SHEET.with(|s| {
        let mut s = s.borrow_mut();
        if s.as_ref().is_none_or(|s| s.w < cols || s.h < rows || s.w > cols.max(SHEET_W) * 2) {
            *s = Sheet::new(cols.max(SHEET_W), rows.max(SHEET_H));
        }
        let sheet = s.as_mut()?;
        let stride = sheet.stride();
        let ink = sheet.write(&nib, rows, from, base * fold - nib.ascent, &wide, &steps)?;
        Some(glyphs::shrink(&glyphs::Page { ink, stride, step: 4, lit: 3 }, w as usize, h as usize, fold as usize, base, &glyphs::Rungs::new(heights)))
    })?;
    Some(Bitmap { w: w as u32, h: h as u32, bgra: alpha.into_iter().flat_map(|a| [a; 4]).collect() })
}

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

    fn bundled() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("assets").join("fonts");
        assert!(super::register_fonts_in(&dir));
    }

    #[test]
    fn caret_stops_line_up_with_the_drawn_letters() {
        bundled();
        let style = super::Style { px: 25, weight: 400 };
        let s = super::stops_face("ab\u{1F600}c", &style, super::BUNDLED_FACE);
        assert_eq!(s.len(), 5);
        assert_eq!(s[0], 0.0);
        assert!(s.windows(2).all(|p| p[0] < p[1]), "{s:?}");
        let word = super::stops_face("Aplikasi", &style, super::BUNDLED_FACE);
        let w = super::measure_face("Aplikasi", &style, super::BUNDLED_FACE).0 as f32;
        assert!((word[8] - w).abs() <= 1.5, "{} {w}", word[8]);
        assert_eq!(super::stops_face("", &style, super::BUNDLED_FACE), [0.0]);
    }

    fn rows(b: &crate::icons::Bitmap) -> Vec<u8> {
        b.bgra.chunks_exact((b.w * 4) as usize).map(|r| r.as_chunks::<4>().0.iter().map(|p| p[3]).max().unwrap_or(0)).collect()
    }

    #[test]
    fn big_letters_keep_smooth_curves() {
        let steep = |px: i32| {
            let b = super::render("SOS", &super::Style { px, weight: 500 }, px * 3, px * 2).unwrap();
            let at = |x: u32, y: u32| b.bgra[((y * b.w + x) * 4 + 3) as usize] as i32;
            let (mut hard, mut all) = (0, 0);
            for x in 0..b.w {
                for y in 1..b.h {
                    let d = (at(x, y) - at(x, y - 1)).abs();
                    all += (d > 20) as i32;
                    hard += (d > 235) as i32;
                }
            }
            hard as f32 / all as f32
        };
        for px in [28, 30, 33, 40, 50, 64, 76, 90] {
            assert!(steep(px) < 0.30, "px {px}: {:.2}", steep(px));
        }
    }

    #[test]
    fn letters_end_on_a_clean_pixel_row_at_every_size() {
        bundled();
        let mut soft = Vec::new();
        for face in [super::BUNDLED_FACE, "Segoe UI"] {
            for px in 11..=30 {
                for weight in [400, 600] {
                    let style = super::Style { px, weight };
                    let (w, h) = super::measure_face("HEH", &style, face);
                    let b = super::render_face("HEH", &style, face, w + 2, h).unwrap();
                    let r = rows(&b);
                    let last = r.iter().rposition(|v| *v > 12).unwrap();
                    if r[last] < 215 {
                        soft.push((face, px, weight, r[last]));
                    }
                }
            }
        }
        assert!(soft.is_empty(), "{} ukuran masih kabur: {soft:?}", soft.len());
    }

    fn letter_height(c: &str, px: i32, weight: i32, face: &str) -> f32 {
        let style = super::Style { px, weight };
        let (w, h) = super::measure_face(c, &style, face);
        let b = super::render_face(c, &style, face, w + 2, h).unwrap();
        rows(&b).iter().map(|v| (*v as f32 / 255.0).powf(1.25)).sum()
    }

    #[test]
    fn small_letters_keep_the_shape_the_font_gave_them() {
        bundled();
        let mut off = Vec::new();
        for px in 11..=30 {
            for weight in [400, 600] {
                for (c, tall) in [("u", 1118.0 / 2048.0), ("H", 1490.0 / 2048.0)] {
                    let (got, want) = (letter_height(c, px, weight, super::BUNDLED_FACE), tall * px as f32);
                    if (got - want).abs() > 0.8 {
                        off.push((c, px, weight, got, want));
                    }
                }
            }
        }
        assert!(off.is_empty(), "{} huruf berubah bentuk: {off:?}", off.len());
    }

    #[test]
    fn a_line_of_text_is_drawn_fast_enough_for_a_full_window() {
        bundled();
        let style = super::Style { px: 13, weight: 500 };
        let round = |face: &str| {
            let from = std::time::Instant::now();
            for i in 0..40 {
                let t = format!("Laporan akhir proyek {i}.docx");
                let (w, h) = super::measure_face(&t, &style, face);
                assert!(super::render_face(&t, &style, face, w + 2, h).is_some());
            }
            from.elapsed() / 40
        };
        for face in [super::BUNDLED_FACE, SMOOTH_FACE] {
            let (cold, warm) = (round(face), round(face));
            println!("{face}: {cold:?} pertama, {warm:?} berikutnya per teks");
            assert!(warm.as_millis() < 40, "{face} {warm:?}");
        }
    }

    #[test]
    fn long_titles_end_inside_their_box() {
        bundled();
        let style = super::Style { px: 13, weight: 400 };
        let b = super::render_face("Judul yang sangat panjang sekali", &style, super::BUNDLED_FACE, 80, 16).unwrap();
        let ink = |x: usize| (0..16usize).map(|y| b.bgra[(y * 80 + x) * 4 + 3]).max().unwrap_or(0);
        assert_eq!((b.w, b.h), (80, 16));
        assert!((60..80).any(|x| ink(x) > 60));
        assert!(super::render_face("Halo \u{1F600} \u{0645}\u{0631}", &style, super::BUNDLED_FACE, 80, 16).is_some());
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

    const SMOOTH_FACE: &str = "Segoe UI Variable Text";

    #[test]
    fn windows_own_font_keeps_every_weight_apart() {
        if !super::font_exists(SMOOTH_FACE) {
            return;
        }
        let mut wide = Vec::new();
        let mut ink = Vec::new();
        for weight in [400, 500, 600, 650, 700] {
            let style = super::Style { px: 26, weight };
            let (w, h) = super::measure_face("Kopi masih hangat di meja", &super::Style { px: 200, weight }, SMOOTH_FACE);
            wide.push(w);
            let (sw, _) = super::measure_face("Kopi masih hangat", &style, SMOOTH_FACE);
            let b = super::render_face("Kopi masih hangat", &style, SMOOTH_FACE, sw + 2, h).unwrap();
            ink.push(b.bgra.iter().skip(3).step_by(4).map(|v| *v as u64).sum::<u64>());
        }
        assert!(wide.windows(2).all(|p| p[0] < p[1]), "{wide:?}");
        assert!(ink.windows(2).all(|p| p[0] < p[1]), "{ink:?}");
    }

    #[test]
    fn windows_own_font_stands_on_clean_rows_and_still_draws_other_scripts() {
        if !super::font_exists(SMOOTH_FACE) {
            return;
        }
        for px in 11..=30 {
            for weight in [400, 500, 650] {
                let style = super::Style { px, weight };
                let (w, h) = super::measure_face("HEH", &style, SMOOTH_FACE);
                let r = rows(&super::render_face("HEH", &style, SMOOTH_FACE, w + 2, h).unwrap());
                let last = r.iter().rposition(|v| *v > 12).unwrap();
                assert!(r[last] >= 215, "px {px} tebal {weight}: {}", r[last]);
            }
        }
        for text in ["\u{6771}\u{4EAC}", "\u{645}\u{631}\u{62D}\u{628}\u{627}", "Halo \u{1F600}"] {
            let style = super::Style { px: 25, weight: 650 };
            let (w, h) = super::measure_face(text, &style, SMOOTH_FACE);
            let b = super::render_face(text, &style, SMOOTH_FACE, w + 2, h).unwrap();
            assert!(rows(&b).iter().any(|v| *v > 100), "{text}");
        }
    }

    #[test]
    fn real_faces_render_latin_and_a_missing_face_still_falls_back() {
        assert!(renders_latin("Segoe UI"));
        assert!(renders_latin("Arial"));
        assert!(!text_face().is_empty());
        assert!(renders_latin(text_face()));
    }
}
