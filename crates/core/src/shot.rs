use crate::i18n::Lang;

pub fn file_stem(lang: Lang, date: (i32, u32, u32), time: (u32, u32, u32)) -> String {
    let (y, mo, d) = date;
    let (h, mi, s) = time;
    let stamp = format!("{y:04}-{mo:02}-{d:02}");
    let clock = format!("{h:02}.{mi:02}.{s:02}");
    match lang {
        Lang::Id => format!("Gambar Layar {stamp} pukul {clock}"),
        Lang::Es => format!("Captura de pantalla {stamp} a las {clock}"),
        _ => format!("Screenshot {stamp} at {clock}"),
    }
}

pub fn unique_name(stem: &str, taken: impl Fn(&str) -> bool) -> String {
    let first = format!("{stem}.png");
    if !taken(&first) {
        return first;
    }
    (2..1000).map(|n| format!("{stem} ({n}).png")).find(|n| !taken(n)).unwrap_or(first)
}

pub fn normalize(a: (i32, i32), b: (i32, i32)) -> (i32, i32, i32, i32) {
    let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
    let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
    (x0, y0, x1 - x0, y1 - y0)
}

pub fn crop(src: &[u8], src_w: u32, src_h: u32, rect: (i32, i32, i32, i32)) -> Option<(u32, u32, Vec<u8>)> {
    let x0 = rect.0.clamp(0, src_w as i32);
    let y0 = rect.1.clamp(0, src_h as i32);
    let x1 = (rect.0 + rect.2).clamp(0, src_w as i32);
    let y1 = (rect.1 + rect.3).clamp(0, src_h as i32);
    let (w, h) = ((x1 - x0) as u32, (y1 - y0) as u32);
    if w < 2 || h < 2 {
        return None;
    }
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in y0..y1 {
        let start = ((y as u32 * src_w + x0 as u32) * 4) as usize;
        out.extend_from_slice(&src[start..start + (w * 4) as usize]);
    }
    Some((w, h, out))
}

pub fn thumb_size(w: u32, h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if w == 0 || h == 0 {
        return (1, 1);
    }
    let k = (max_w as f32 / w as f32).min(max_h as f32 / h as f32).min(1.0);
    (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1))
}

pub fn fills(bgra: &[u8], w: u32, h: u32) -> bool {
    let (w, h) = (w as usize, h as usize);
    w > 0 && h > 0 && [0, w - 1, (h - 1) * w, h * w - 1].iter().all(|i| bgra.get(i * 4 + 3) == Some(&255))
}

pub fn downscale(src: &[u8], w: u32, h: u32, tw: u32, th: u32) -> Vec<u8> {
    let mut out = vec![0u8; (tw * th * 4) as usize];
    for ty in 0..th {
        let sy0 = ty * h / th;
        let sy1 = ((ty + 1) * h / th).max(sy0 + 1).min(h);
        for tx in 0..tw {
            let sx0 = tx * w / tw;
            let sx1 = ((tx + 1) * w / tw).max(sx0 + 1).min(w);
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    let i = ((sy * w + sx) * 4) as usize;
                    for k in 0..4 {
                        acc[k] += src[i + k] as u32;
                    }
                    n += 1;
                }
            }
            let o = ((ty * tw + tx) * 4) as usize;
            for k in 0..4 {
                out[o + k] = (acc[k] / n.max(1)) as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_macos_in_each_language() {
        assert_eq!(file_stem(Lang::Id, (2026, 12, 24), (22, 5, 9)), "Gambar Layar 2026-12-24 pukul 22.05.09");
        assert_eq!(file_stem(Lang::En, (2026, 1, 2), (7, 30, 0)), "Screenshot 2026-01-02 at 07.30.00");
        assert_eq!(file_stem(Lang::Es, (2026, 1, 2), (7, 30, 0)), "Captura de pantalla 2026-01-02 a las 07.30.00");
    }

    #[test]
    fn duplicate_names_get_a_number() {
        assert_eq!(unique_name("A", |_| false), "A.png");
        assert_eq!(unique_name("A", |n| n == "A.png" || n == "A (2).png"), "A (3).png");
    }

    #[test]
    fn selection_and_crop_work_in_any_drag_direction() {
        assert_eq!(normalize((50, 40), (10, 20)), (10, 20, 40, 20));
        let src: Vec<u8> = (0..4 * 4 * 4).map(|i| i as u8).collect();
        let (w, h, px) = crop(&src, 4, 4, (1, 1, 2, 2)).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(&px[0..4], &src[20..24]);
        assert!(crop(&src, 4, 4, (3, 3, 1, 1)).is_none());
        assert_eq!(crop(&src, 4, 4, (-5, -5, 100, 100)).map(|c| (c.0, c.1)), Some((4, 4)));
    }

    #[test]
    fn thumbnails_keep_the_aspect_ratio() {
        assert_eq!(thumb_size(1920, 1080, 240, 240), (240, 135));
        assert_eq!(thumb_size(100, 50, 240, 240), (100, 50));
        let px = downscale(&[255, 0, 0, 255, 0, 0, 255, 255], 2, 1, 1, 1);
        assert_eq!(px, vec![127, 0, 127, 255]);
    }

    #[test]
    fn a_picture_fills_its_corners_and_an_icon_does_not() {
        let full = vec![255u8; 4 * 4 * 4];
        let mut icon = full.clone();
        icon[3] = 0;
        assert_eq!((fills(&full, 4, 4), fills(&icon, 4, 4), fills(&[], 0, 0), fills(&full, 9, 9)), (true, false, false, false));
    }
}
