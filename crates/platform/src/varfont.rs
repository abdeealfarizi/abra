use std::cell::OnceCell;
use std::mem::ManuallyDrop;
use windows::core::{Interface, HSTRING};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory6, IDWriteFontCollection2, IDWriteFontFace, IDWriteFontFace5, IDWriteFontResource, IDWriteTextFormat3, DWRITE_CLUSTER_METRICS,
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_AXIS_TAG_OPTICAL_SIZE, DWRITE_FONT_AXIS_TAG_WEIGHT, DWRITE_FONT_AXIS_VALUE, DWRITE_FONT_FAMILY_MODEL_TYPOGRAPHIC, DWRITE_FONT_METRICS,
    DWRITE_FONT_SIMULATIONS_NONE, DWRITE_GLYPH_RUN, DWRITE_GRID_FIT_MODE_DISABLED, DWRITE_MEASURING_MODE_NATURAL, DWRITE_RENDERING_MODE1_NATURAL_SYMMETRIC,
    DWRITE_TEXTURE_ALIASED_1x1, DWRITE_TEXT_ANTIALIAS_MODE_GRAYSCALE, DWRITE_WORD_WRAPPING_NO_WRAP,
};

pub const FACE: &str = "Segoe UI Variable Text";
const FAMILY: &str = "Segoe UI Variable";
const OPTICAL: (f32, f32) = (8.0, 36.0);
const ENDLESS: f32 = 1.0e6;

struct Book {
    factory: IDWriteFactory6,
    fonts: IDWriteFontCollection2,
    resource: IDWriteFontResource,
}

thread_local! {
    static BOOK: OnceCell<Option<Book>> = const { OnceCell::new() };
}

impl Book {
    fn open() -> windows::core::Result<Option<Book>> {
        unsafe {
            let factory: IDWriteFactory6 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let fonts = factory.GetSystemFontCollection(false, DWRITE_FONT_FAMILY_MODEL_TYPOGRAPHIC)?;
            let (mut at, mut there) = (0u32, windows::core::BOOL(0));
            fonts.FindFamilyName(&HSTRING::from(FAMILY), &mut at, &mut there)?;
            if !there.as_bool() {
                return Ok(None);
            }
            let face: IDWriteFontFace5 = fonts.GetFontFamily(at)?.GetFont(0)?.CreateFontFace()?.cast()?;
            let resource = face.GetFontResource()?;
            Ok(resource.HasVariations().as_bool().then_some(Book { factory, fonts, resource }))
        }
    }
}

pub struct Cut {
    factory: IDWriteFactory6,
    face: IDWriteFontFace,
    format: IDWriteTextFormat3,
    px: f32,
    pub line: i32,
    pub ascent: i32,
}

pub struct Shape {
    pub left: i32,
    pub top: i32,
    pub w: usize,
    pub h: usize,
    pub ink: Vec<u8>,
}

fn axes(weight: i32, optical: f32) -> [DWRITE_FONT_AXIS_VALUE; 2] {
    [
        DWRITE_FONT_AXIS_VALUE { axisTag: DWRITE_FONT_AXIS_TAG_WEIGHT, value: weight as f32 },
        DWRITE_FONT_AXIS_VALUE { axisTag: DWRITE_FONT_AXIS_TAG_OPTICAL_SIZE, value: optical.clamp(OPTICAL.0, OPTICAL.1) },
    ]
}

impl Cut {
    pub fn new(px: i32, weight: i32, fold: i32) -> Option<Cut> {
        BOOK.with(|b| b.get_or_init(|| Book::open().ok().flatten()).as_ref().and_then(|b| Cut::from(b, px, weight, fold).ok()))
    }

    fn from(b: &Book, px: i32, weight: i32, fold: i32) -> windows::core::Result<Cut> {
        let (axes, big) = (axes(weight, px as f32), (px * fold) as f32);
        let mut m = DWRITE_FONT_METRICS::default();
        unsafe {
            let face: IDWriteFontFace = b.resource.CreateFontFace(DWRITE_FONT_SIMULATIONS_NONE, &axes)?.cast()?;
            let format = b.factory.CreateTextFormat(&HSTRING::from(FAMILY), &b.fonts, &axes, big, &HSTRING::from("en-us"))?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            face.GetMetrics(&mut m);
            let k = big / (m.designUnitsPerEm as f32).max(1.0);
            let (up, down) = ((m.ascent as f32 * k).round() as i32, (m.descent as f32 * k).round() as i32);
            Ok(Cut { factory: b.factory.clone(), face, format, px: big, line: up + down, ascent: up })
        }
    }

    fn glyphs(&self, chars: &[char]) -> Option<Vec<u16>> {
        let codes: Vec<u32> = chars.iter().map(|c| *c as u32).collect();
        let mut out = vec![0u16; codes.len()];
        unsafe { self.face.GetGlyphIndices(codes.as_ptr(), codes.len() as u32, out.as_mut_ptr()) }.ok()?;
        out.iter().all(|g| *g != 0).then_some(out)
    }

    pub fn covers(&self, text: &str) -> bool {
        self.glyphs(&text.chars().collect::<Vec<_>>()).is_some()
    }

    pub fn edges(&self, wide: &[u16]) -> Option<Vec<i32>> {
        let mut found = vec![DWRITE_CLUSTER_METRICS::default(); wide.len()];
        let mut n = 0u32;
        unsafe {
            let layout = self.factory.CreateTextLayout(wide, &self.format, ENDLESS, ENDLESS).ok()?;
            layout.GetClusterMetrics(Some(&mut found), &mut n).ok()?;
        }
        let (mut out, mut at) = (Vec::with_capacity(wide.len()), 0.0f32);
        for m in found.iter().take(n as usize) {
            let parts = m.length.max(1);
            for i in 1..=parts {
                out.push((at + m.width * i as f32 / parts as f32).round() as i32);
            }
            at += m.width;
        }
        (out.len() == wide.len()).then_some(out)
    }

    pub fn draw(&self, text: &str, steps: &[i32]) -> Option<Shape> {
        let chars: Vec<char> = text.chars().collect();
        let glyphs = self.glyphs(&chars)?;
        if steps.len() != glyphs.len() {
            return None;
        }
        let steps: Vec<f32> = steps.iter().map(|s| *s as f32).collect();
        let mut run = DWRITE_GLYPH_RUN {
            fontFace: ManuallyDrop::new(Some(self.face.clone())),
            fontEmSize: self.px,
            glyphCount: glyphs.len() as u32,
            glyphIndices: glyphs.as_ptr(),
            glyphAdvances: steps.as_ptr(),
            ..Default::default()
        };
        let made = unsafe {
            self.factory.CreateGlyphRunAnalysis(
                &run,
                None,
                DWRITE_RENDERING_MODE1_NATURAL_SYMMETRIC,
                DWRITE_MEASURING_MODE_NATURAL,
                DWRITE_GRID_FIT_MODE_DISABLED,
                DWRITE_TEXT_ANTIALIAS_MODE_GRAYSCALE,
                0.0,
                0.0,
            )
        };
        unsafe { ManuallyDrop::drop(&mut run.fontFace) };
        let seen = made.ok()?;
        let r = unsafe { seen.GetAlphaTextureBounds(DWRITE_TEXTURE_ALIASED_1x1) }.ok()?;
        let (w, h) = ((r.right - r.left).max(0) as usize, (r.bottom - r.top).max(0) as usize);
        let mut ink = vec![0u8; w * h];
        if !ink.is_empty() {
            unsafe { seen.CreateAlphaTexture(DWRITE_TEXTURE_ALIASED_1x1, &r, &mut ink) }.ok()?;
        }
        Some(Shape { left: r.left, top: -r.top, w, h, ink })
    }
}
