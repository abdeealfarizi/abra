//! Which text colour reads best on the strip of wallpaper behind a transparent Rail.
//!
//! Pure maths, no Windows calls: the platform layer reads the wallpaper file, its
//! placement mode and the solid background colour, samples the pixels this module
//! points it at, and asks whether dark text beats white text on the result.

/// How Windows lays the wallpaper image on a monitor (`DESKTOP_WALLPAPER_POSITION`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Center,
    Tile,
    Stretch,
    Fit,
    Fill,
    Span,
}

impl Fit {
    pub fn from_dwpos(v: i32) -> Fit {
        match v {
            0 => Fit::Center,
            1 => Fit::Tile,
            2 => Fit::Stretch,
            3 => Fit::Fit,
            5 => Fit::Span,
            _ => Fit::Fill,
        }
    }
}

/// Where the image lands, in pixels relative to the monitor's top-left corner. It can
/// start above or left of the monitor and run past it when the image is cropped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Lays an `img` (width, height) on a `canvas` (x, y, w, h) given relative to the
/// monitor: the monitor itself, or the whole virtual desktop for `Span`.
pub fn place(fit: Fit, img: (u32, u32), canvas: (f32, f32, f32, f32)) -> Placed {
    let (iw, ih) = (img.0.max(1) as f32, img.1.max(1) as f32);
    let (cx, cy, cw, ch) = canvas;
    let scaled = |k: f32| {
        let (w, h) = (iw * k, ih * k);
        Placed { x: cx + (cw - w) / 2.0, y: cy + (ch - h) / 2.0, w, h }
    };
    match fit {
        Fit::Stretch => Placed { x: cx, y: cy, w: cw, h: ch },
        Fit::Fit => scaled((cw / iw).min(ch / ih)),
        Fit::Fill | Fit::Span => scaled((cw / iw).max(ch / ih)),
        Fit::Center => scaled(1.0),
        Fit::Tile => Placed { x: cx, y: cy, w: iw, h: ih },
    }
}

/// The part of the image shown under the strip `[0, mon_w] x [0, strip_h]`, in image
/// pixels, and the share of the strip it covers (the rest shows the background colour).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Source {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub cover: f32,
}

pub fn strip_source(fit: Fit, p: Placed, img: (u32, u32), mon_w: f32, strip_h: f32) -> Option<Source> {
    let (iw, ih) = (img.0, img.1);
    if iw == 0 || ih == 0 || mon_w <= 0.0 || strip_h <= 0.0 {
        return None;
    }
    if fit == Fit::Tile {
        // The tile repeats from the corner, so the strip always shows the tile's top rows.
        let w = (mon_w as u32).clamp(1, iw);
        let h = (strip_h.ceil() as u32).clamp(1, ih);
        return Some(Source { x: 0, y: 0, w, h, cover: 1.0 });
    }
    let x0 = p.x.max(0.0);
    let x1 = (p.x + p.w).min(mon_w);
    let y0 = p.y.max(0.0);
    let y1 = (p.y + p.h).min(strip_h);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (kx, ky) = (iw as f32 / p.w, ih as f32 / p.h);
    let sx0 = (((x0 - p.x) * kx).floor() as u32).min(iw - 1);
    let sy0 = (((y0 - p.y) * ky).floor() as u32).min(ih - 1);
    let sx1 = (((x1 - p.x) * kx).ceil() as u32).clamp(sx0 + 1, iw);
    let sy1 = (((y1 - p.y) * ky).ceil() as u32).clamp(sy0 + 1, ih);
    let cover = ((x1 - x0) * (y1 - y0) / (mon_w * strip_h)).clamp(0.0, 1.0);
    Some(Source { x: sx0, y: sy0, w: sx1 - sx0, h: sy1 - sy0, cover })
}

pub fn srgb_to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Relative luminance (WCAG) of an sRGB colour.
pub fn luminance(rgb: [u8; 3]) -> f32 {
    0.2126 * srgb_to_linear(rgb[0]) + 0.7152 * srgb_to_linear(rgb[1]) + 0.0722 * srgb_to_linear(rgb[2])
}

fn contrast(a: f32, b: f32) -> f32 {
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    (hi + 0.05) / (lo + 0.05)
}

/// True when `dark` text has more contrast than white on a background of luminance `bg`.
pub fn prefers_dark_text(bg: f32, dark: [u8; 3]) -> bool {
    contrast(luminance(dark), bg) > contrast(1.0, bg)
}

/// Luminance behind the bar: the sampled image where it covers the strip, the solid
/// background colour elsewhere, then darkened by the bar's own black shade (`shade`
/// is its average opacity, 0 to 1).
pub fn behind(image: Option<(f32, f32)>, solid: f32, shade: f32) -> f32 {
    let mixed = match image {
        Some((lum, cover)) => lum * cover + solid * (1.0 - cover),
        None => solid,
    };
    mixed * (1.0 - shade.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: [u8; 3] = [18, 18, 22];

    #[test]
    fn fill_crops_the_sides_of_a_wide_image_and_keeps_its_top_rows() {
        // 3840x1080 image on a 1920x1080 monitor: scale 1, half the width hangs off each side.
        let p = place(Fit::Fill, (3840, 1080), (0.0, 0.0, 1920.0, 1080.0));
        assert_eq!(p, Placed { x: -960.0, y: 0.0, w: 3840.0, h: 1080.0 });
        let s = strip_source(Fit::Fill, p, (3840, 1080), 1920.0, 27.0).unwrap();
        assert_eq!((s.x, s.y, s.w, s.h), (960, 0, 1920, 27));
        assert_eq!(s.cover, 1.0);
    }

    #[test]
    fn fill_on_a_tall_image_reads_rows_from_the_cropped_middle() {
        // 1000x2000 on 1920x1080: scale 1.92, image is 3840 tall, 1380 px cut above.
        let p = place(Fit::Fill, (1000, 2000), (0.0, 0.0, 1920.0, 1080.0));
        let s = strip_source(Fit::Fill, p, (1000, 2000), 1920.0, 27.0).unwrap();
        assert_eq!(s.x, 0);
        assert_eq!(s.w, 1000);
        // 1380 / 1.92 = 718.75 -> row 718; 27 px of screen are ~14 rows of image.
        assert_eq!(s.y, 718);
        assert!(s.h >= 14 && s.h <= 16, "{}", s.h);
    }

    #[test]
    fn fit_with_bars_above_shows_only_the_background_colour() {
        // A wide image fitted leaves bands above and below: the strip sees no image.
        let p = place(Fit::Fit, (1920, 400), (0.0, 0.0, 1920.0, 1080.0));
        assert!(p.y > 27.0);
        assert_eq!(strip_source(Fit::Fit, p, (1920, 400), 1920.0, 27.0), None);
    }

    #[test]
    fn a_small_centred_image_covers_part_of_the_strip() {
        let p = place(Fit::Center, (960, 1080), (0.0, 0.0, 1920.0, 1080.0));
        let s = strip_source(Fit::Center, p, (960, 1080), 1920.0, 27.0).unwrap();
        assert_eq!((s.x, s.y, s.w, s.h), (0, 0, 960, 27));
        assert!((s.cover - 0.5).abs() < 1e-6);
    }

    #[test]
    fn stretch_and_tile_read_from_the_top_left() {
        let p = place(Fit::Stretch, (800, 600), (0.0, 0.0, 1920.0, 1080.0));
        let s = strip_source(Fit::Stretch, p, (800, 600), 1920.0, 27.0).unwrap();
        assert_eq!((s.x, s.y, s.w), (0, 0, 800));
        assert!(s.h == 15 || s.h == 16, "{}", s.h);
        let p = place(Fit::Tile, (64, 64), (0.0, 0.0, 1920.0, 1080.0));
        let s = strip_source(Fit::Tile, p, (64, 64), 1920.0, 27.0).unwrap();
        assert_eq!((s.x, s.y, s.w, s.h, s.cover), (0, 0, 64, 27, 1.0));
    }

    #[test]
    fn span_on_the_right_monitor_reads_the_right_half() {
        // Two 1920x1080 monitors side by side; the Rail is on the right one, whose
        // virtual desktop canvas therefore starts at x = -1920.
        let p = place(Fit::Span, (3840, 1080), (-1920.0, 0.0, 3840.0, 1080.0));
        let s = strip_source(Fit::Span, p, (3840, 1080), 1920.0, 27.0).unwrap();
        assert_eq!((s.x, s.w), (1920, 1920));
    }

    #[test]
    fn dark_text_only_wins_on_light_backgrounds() {
        assert!(!prefers_dark_text(luminance([0, 0, 0]), INK));
        assert!(!prefers_dark_text(luminance([60, 70, 90]), INK));
        assert!(!prefers_dark_text(luminance([100, 100, 100]), INK));
        assert!(prefers_dark_text(luminance([150, 150, 150]), INK));
        assert!(prefers_dark_text(luminance([230, 235, 240]), INK));
        assert!(prefers_dark_text(luminance([255, 255, 255]), INK));
    }

    #[test]
    fn the_bar_shade_and_the_background_colour_are_mixed_in() {
        let white = luminance([255, 255, 255]);
        assert!((behind(Some((white, 1.0)), 0.0, 0.0) - 1.0).abs() < 1e-6);
        assert!((behind(Some((white, 0.5)), 0.0, 0.0) - 0.5).abs() < 1e-6);
        assert!((behind(None, 0.2, 0.0) - 0.2).abs() < 1e-6);
        assert!((behind(Some((1.0, 1.0)), 0.0, 0.1) - 0.9).abs() < 1e-6);
    }

    #[test]
    fn unknown_positions_fall_back_to_fill() {
        assert_eq!(Fit::from_dwpos(4), Fit::Fill);
        assert_eq!(Fit::from_dwpos(42), Fit::Fill);
        assert_eq!(Fit::from_dwpos(5), Fit::Span);
    }
}
