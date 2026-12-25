use crate::fileinfo;
use crate::symbols::{self, Sym};

const LEFT: f32 = 0.145;
const RIGHT: f32 = 0.855;
const TOP: f32 = 0.03;
const FOOT: f32 = 0.955;
const CORNER: f32 = 0.05;
const FOLD: f32 = 0.205;
const FOLD_CORNER: f32 = 0.035;
const SHADE_DROP: f32 = 0.014;
const SHADE_SOFT: f32 = 0.05;
const SHADE_ALPHA: f32 = 0.26;
const EDGE_ALPHA: f32 = 0.13;
const LINE_FROM: f32 = 0.205;
const LINE_STEP: f32 = 0.062;
const LINE_H: f32 = 0.017;
const LINE_ENDS: [f32; 8] = [0.58, 0.60, 0.74, 0.77, 0.70, 0.76, 0.73, 0.50];
const ZIP_END: f32 = 0.56;
const TOOTH: f32 = 0.034;
const SMALLEST_LABEL: usize = 40;
const LONGEST: usize = 5;

pub const EMBLEM: (f32, f32, f32) = (0.5, 0.485, 0.42);
pub const LABEL_Y: f32 = 0.825;
pub const LABEL_SIZE: f32 = 0.125;
pub const LABEL_RGB: [u8; 3] = [142, 142, 147];

type Rgb = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Blank,
    Lines,
    Zip,
    Sign(Sym),
}

pub fn page_for(name: &str) -> Page {
    match fileinfo::kind(name, false) {
        "Dokumen Teks" => Page::Lines,
        "Arsip" => Page::Zip,
        "Berkas Audio" => Page::Sign(Sym::MusicNote),
        "Film" => Page::Sign(Sym::Film),
        "Berkas Gambar" => Page::Sign(Sym::Photo),
        _ => Page::Blank,
    }
}

pub fn ending(name: &str) -> Option<&str> {
    name.rsplit_once('.').filter(|(stem, e)| !stem.is_empty() && !e.is_empty() && e.chars().all(|c| c.is_ascii_alphanumeric())).map(|(_, e)| e)
}

pub fn label(name: &str) -> Option<String> {
    ending(name).filter(|e| e.len() <= LONGEST).map(|e| e.to_ascii_uppercase())
}

pub fn has_label(px: usize) -> bool {
    px >= SMALLEST_LABEL
}

fn page(x: f32, y: f32) -> f32 {
    let (qx, qy) = ((x - (LEFT + RIGHT) / 2.0).abs() - (RIGHT - LEFT) / 2.0 + CORNER, (y - (TOP + FOOT) / 2.0).abs() - (FOOT - TOP) / 2.0 + CORNER);
    let plate = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - CORNER;
    plate.max(slant(x, y))
}

fn slant(x: f32, y: f32) -> f32 {
    ((x - (RIGHT - FOLD)) - (y - TOP)) * std::f32::consts::FRAC_1_SQRT_2
}

fn flap(x: f32, y: f32) -> f32 {
    let (l, b) = (RIGHT - FOLD, TOP + FOLD);
    let (dx, dy) = (l + FOLD_CORNER - x, y - (b - FOLD_CORNER));
    let round = if dx > 0.0 && dy > 0.0 { dx.hypot(dy) - FOLD_CORNER } else { (l - x).max(y - b) };
    round.max(slant(x, y))
}

fn over(out: &mut [f32; 4], c: Rgb, a: f32) {
    for (o, v) in out.iter_mut().zip([c[2], c[1], c[0], 255.0]) {
        *o = v * a + *o * (1.0 - a);
    }
}

fn line(x: f32, y: f32) -> f32 {
    LINE_ENDS.iter().enumerate().fold(f32::MAX, |d, (i, end)| {
        let cy = LINE_FROM + LINE_STEP * i as f32;
        d.min(((y - cy).abs() - LINE_H / 2.0).max(0.235 - x).max(x - end))
    })
}

fn zipper(x: f32, y: f32) -> f32 {
    let row = ((y - TOP) / TOOTH).floor();
    let side = if row as i32 % 2 == 0 { -1.0 } else { 1.0 };
    let (cx, cy) = (0.5 + side * 0.014, TOP + (row + 0.5) * TOOTH);
    let tooth = ((x - cx).abs() - 0.030).max((y - cy).abs() - TOOTH * 0.27).max(y - ZIP_END).max(TOP + 0.01 - y);
    let pull = ((x - 0.5).abs() - 0.038).max((y - (ZIP_END + 0.055)).abs() - 0.065);
    let hole = ((x - 0.5).abs() - 0.017).max((y - (ZIP_END + 0.075)).abs() - 0.025);
    tooth.min(pull.max(-hole))
}

pub fn render(px: usize, kind: Page) -> Vec<u8> {
    let n = px as f32;
    let sign = match kind {
        Page::Sign(s) => {
            let k = (n * EMBLEM.2 * 0.9).round().max(6.0) as usize;
            Some((k, symbols::render(s, k as u32, [255, 255, 255])))
        }
        _ => None,
    };
    let mut out = Vec::with_capacity(px * px * 4);
    for iy in 0..px {
        for ix in 0..px {
            let (x, y) = ((ix as f32 + 0.5) / n, (iy as f32 + 0.5) / n);
            let cover = |d: f32| (0.5 - d * n).clamp(0.0, 1.0);
            let mut c = [0.0; 4];
            over(&mut c, [0.0; 3], SHADE_ALPHA * (0.5 - page(x, y - SHADE_DROP) / SHADE_SOFT).clamp(0.0, 1.0).powi(2));
            let d = page(x, y);
            let sheet = cover(d);
            over(&mut c, [255.0 - 7.0 * ((y - TOP) / (FOOT - TOP)).clamp(0.0, 1.0); 3], sheet);
            over(&mut c, [0.0; 3], EDGE_ALPHA * sheet * (1.0 - cover(d + 1.0 / n)));
            let ink = match kind {
                Page::Lines => 0.42 * cover(line(x, y)).min(if n < 40.0 { 0.8 } else { 1.0 }),
                Page::Zip => 0.44 * cover(zipper(x, y)),
                _ => 0.0,
            };
            over(&mut c, [60.0, 60.0, 67.0], ink * sheet);
            let f = flap(x, y);
            over(&mut c, [0.0; 3], 0.16 * sheet * (0.5 - f / 0.045).clamp(0.0, 1.0).powi(2));
            let deep = ((x - (RIGHT - FOLD)) + (TOP + FOLD - y)) / FOLD;
            over(&mut c, [232.0 + 16.0 * (1.0 - deep).clamp(0.0, 1.0); 3], cover(f));
            if let Some((k, pic)) = &sign {
                let from = |c: f32| (n * c - *k as f32 / 2.0).round() as usize;
                let at = |v: usize, o: usize| v.checked_sub(o).filter(|v| v < k);
                let a = at(ix, from(EMBLEM.0)).zip(at(iy, from(EMBLEM.1))).and_then(|(u, v)| pic.get((v * k + u) * 4 + 3)).copied().unwrap_or(0);
                over(&mut c, [142.0, 142.0, 147.0], a as f32 / 255.0 * sheet);
            }
            let a = c[3].round().min(255.0);
            out.extend([c[0], c[1], c[2], a].map(|v| v.round().min(a) as u8));
        }
    }
    out
}

pub fn lay(page: &mut [u8], px: usize, pic: &[u8], (w, h): (usize, usize), (x, y): (i32, i32), alpha: f32) {
    for iy in 0..h {
        for ix in 0..w {
            let (tx, ty) = (x + ix as i32, y + iy as i32);
            if tx < 0 || ty < 0 || tx >= px as i32 || ty >= px as i32 {
                continue;
            }
            let (from, to) = ((iy * w + ix) * 4, (ty as usize * px + tx as usize) * 4);
            let (Some(s), Some(t)) = (pic.get(from..from + 4), page.get_mut(to..to + 4)) else { continue };
            let keep = 1.0 - s[3] as f32 / 255.0 * alpha;
            for (t, s) in t.iter_mut().zip(s) {
                *t = (*s as f32 * alpha + *t as f32 * keep).round().min(255.0) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(b: &[u8], px: usize, x: f32, y: f32) -> [u8; 4] {
        let i = ((y * px as f32) as usize * px + (x * px as f32) as usize) * 4;
        [b[i], b[i + 1], b[i + 2], b[i + 3]]
    }

    #[test]
    fn the_page_follows_the_ending() {
        assert_eq!(page_for("Catatan.TXT"), Page::Lines);
        assert_eq!(page_for("a.zip"), Page::Zip);
        assert_eq!(page_for("lagu.mp3"), Page::Sign(Sym::MusicNote));
        assert_eq!(page_for("film.mkv"), Page::Sign(Sym::Film));
        assert_eq!(page_for("laporan.docx"), Page::Blank);
        assert_eq!(page_for("tanpa akhiran"), Page::Blank);
    }

    #[test]
    fn the_label_is_the_ending_in_capitals() {
        assert_eq!(label("Laporan.docx").as_deref(), Some("DOCX"));
        assert_eq!(label("arsip.tar.gz").as_deref(), Some("GZ"));
        assert_eq!(label("tanpa akhiran"), None);
        assert_eq!(label(".gitignore"), None);
        assert_eq!(label("data.terlalupanjang"), None);
        assert_eq!(label("versi 1.0 akhir"), None);
    }

    #[test]
    fn the_page_is_white_with_a_folded_corner() {
        let px = 256;
        let b = render(px, Page::Blank);
        assert_eq!(b.len(), px * px * 4);
        assert_eq!(at(&b, px, 0.03, 0.5)[3], 0);
        assert_eq!(at(&b, px, 0.835, 0.045)[3], 0);
        let mid = at(&b, px, 0.5, 0.5);
        assert!(mid[3] == 255 && mid[0] > 244, "{mid:?}");
        let fold = at(&b, px, 0.68, 0.18);
        assert!(fold[3] == 255 && fold[0] < mid[0], "{fold:?}");
    }

    #[test]
    fn lines_and_zippers_leave_ink_on_the_page() {
        let px = 128;
        let blank = render(px, Page::Blank);
        for p in [Page::Lines, Page::Zip, Page::Sign(Sym::Film)] {
            let b = render(px, p);
            let ink = b.chunks(4).zip(blank.chunks(4)).filter(|(a, c)| a[0] < c[0]).count();
            assert!((60..px * px / 3).contains(&ink), "{p:?} {ink}");
        }
    }

    #[test]
    fn colours_never_pass_their_alpha() {
        for p in [Page::Blank, Page::Lines, Page::Zip] {
            assert!(render(33, p).chunks(4).all(|c| c[0].max(c[1]).max(c[2]) <= c[3]));
        }
    }

    #[test]
    fn a_picture_lands_on_the_page_where_it_is_told() {
        let mut page = render(64, Page::Blank);
        let dot = [0u8, 0, 200, 255].repeat(16);
        lay(&mut page, 64, &dot, (4, 4), (30, 30), 1.0);
        assert_eq!(&page[(31 * 64 + 31) * 4..(31 * 64 + 31) * 4 + 4], &[0, 0, 200, 255]);
        lay(&mut page, 64, &dot, (4, 4), (62, 62), 1.0);
        lay(&mut page, 64, &dot, (4, 4), (-2, -2), 0.5);
        assert_eq!(page.len(), 64 * 64 * 4);
    }
}
