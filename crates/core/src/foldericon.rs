use crate::symbols::{self, Sym};

const LEFT: f32 = 0.047;
const RIGHT: f32 = 0.969;
const TAB_TOP: f32 = 0.128;
const TAB_END: f32 = 0.328;
const SLOPE_END: f32 = 0.41;
const BACK_TOP: f32 = 0.195;
const SHEET: (f32, f32, f32) = (0.082, 0.934, 0.231);
const FRONT_TOP: f32 = 0.269;
const FOOT: f32 = 0.873;
const CORNER: f32 = 0.055;
const SHEET_CORNER: f32 = 0.03;
const SIGN: f32 = 0.30;
const SIGN_RGB: [u8; 3] = [38, 132, 184];
const SIGN_ALPHA: f32 = 0.62;
const SHADE_DROP: f32 = 0.012;
const SHADE_SOFT: f32 = 0.035;
const SHADE_ALPHA: f32 = 0.22;
const SHEET_RGB: Rgb = [252.0, 252.0, 253.0];
const BACK: [Rgb; 3] = [[136.0, 218.0, 253.0], [95.0, 192.0, 236.0], [72.0, 176.0, 225.0]];
const FRONT: [Rgb; 3] = [[133.0, 214.0, 249.0], [113.0, 207.0, 246.0], [71.0, 177.0, 227.0]];

type Rgb = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Down,
    Picture,
    Music,
    Movie,
    Document,
    Desktop,
    Home,
}

impl Mark {
    fn sym(self) -> Sym {
        match self {
            Mark::Down => Sym::DownCircle,
            Mark::Picture => Sym::Photo,
            Mark::Music => Sym::MusicNote,
            Mark::Movie => Sym::Film,
            Mark::Document => Sym::Doc,
            Mark::Desktop => Sym::DesktopLine,
            Mark::Home => Sym::House,
        }
    }
}

pub fn mark_for(name: &str) -> Option<Mark> {
    Some(match name.to_ascii_lowercase().as_str() {
        "downloads" => Mark::Down,
        "pictures" => Mark::Picture,
        "music" => Mark::Music,
        "videos" => Mark::Movie,
        "documents" => Mark::Document,
        "desktop" => Mark::Desktop,
        _ => return None,
    })
}

fn plate(x: f32, y: f32, (l, t, r, b): (f32, f32, f32, f32), round: f32) -> f32 {
    let (qx, qy) = ((x - (l + r) / 2.0).abs() - (r - l) / 2.0 + round, (y - (t + b) / 2.0).abs() - (b - t) / 2.0 + round);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - round
}

fn back(x: f32, y: f32) -> f32 {
    let body = plate(x, y, (LEFT, BACK_TOP, RIGHT, FOOT), CORNER);
    let t = ((x - TAB_END) / (SLOPE_END - TAB_END)).clamp(0.0, 1.0);
    let roof = TAB_TOP + (BACK_TOP - TAB_TOP) * t * t * (3.0 - 2.0 * t);
    let tab = plate(x, y, (LEFT, TAB_TOP, SLOPE_END + CORNER, FOOT), CORNER).max(roof - y);
    if x <= SLOPE_END { body.min(tab) } else { body }
}

fn shaded(c: &[Rgb; 3], top: f32, y: f32, line: f32) -> Rgb {
    let mix = |a: Rgb, b: Rgb, t: f32| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
    let body = mix(c[1], c[2], ((y - top) / (FOOT - top)).clamp(0.0, 1.0));
    mix(c[0], body, ((y - top) / line).clamp(0.0, 1.0))
}

fn over(out: &mut [f32; 4], c: Rgb, a: f32) {
    for (o, v) in out.iter_mut().zip([c[2], c[1], c[0], 255.0]) {
        *o = v * a + *o * (1.0 - a);
    }
}

pub fn render(px: usize, mark: Option<Mark>) -> Vec<u8> {
    let n = px as f32;
    let sign = mark.filter(|_| px >= 24).map(|m| ((n * SIGN).round().max(8.0) as usize, m));
    let ink = sign.map(|(k, m)| (k, symbols::render(m.sym(), k as u32, [255, 255, 255])));
    let mut out = Vec::with_capacity(px * px * 4);
    for iy in 0..px {
        for ix in 0..px {
            let (x, y) = ((ix as f32 + 0.5) / n, (iy as f32 + 0.5) / n);
            let cover = |d: f32| (0.5 - d * n).clamp(0.0, 1.0);
            let mut c = [0.0; 4];
            let fall = plate(x, y - SHADE_DROP, (LEFT, BACK_TOP, RIGHT, FOOT), CORNER);
            over(&mut c, [0.0; 3], SHADE_ALPHA * (0.5 - fall / SHADE_SOFT).clamp(0.0, 1.0).powi(2) * f32::from(y > 0.5));
            let line = (1.5 / n).max(0.012);
            over(&mut c, shaded(&BACK, if x < SLOPE_END { TAB_TOP } else { BACK_TOP }, y, line), cover(back(x, y)));
            over(&mut c, SHEET_RGB, cover(plate(x, y, (SHEET.0, SHEET.2, SHEET.1, FOOT - CORNER), SHEET_CORNER)));
            over(&mut c, shaded(&FRONT, FRONT_TOP, y, line), cover(plate(x, y, (LEFT, FRONT_TOP, RIGHT, FOOT), CORNER)));
            if let Some((k, ink)) = &ink {
                let from = ((n - *k as f32) / 2.0 + n * 0.008).round() as usize;
                let down = (n * (FRONT_TOP + FOOT) / 2.0 - *k as f32 / 2.0).round() as usize;
                let at = |v: usize, o: usize| v.checked_sub(o).filter(|v| v < k);
                let a = at(ix, from).zip(at(iy, down)).and_then(|(u, v)| ink.get((v * k + u) * 4 + 3)).copied().unwrap_or(0);
                over(&mut c, SIGN_RGB.map(f32::from), a as f32 / 255.0 * SIGN_ALPHA);
            }
            let a = c[3].round().min(255.0);
            out.extend([c[0], c[1], c[2], a].map(|v| v.round().min(a) as u8));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(b: &[u8], px: usize, x: f32, y: f32) -> [u8; 4] {
        let i = ((y * px as f32) as usize * px + (x * px as f32) as usize) * 4;
        [b[i], b[i + 1], b[i + 2], b[i + 3]]
    }

    fn near(c: [u8; 4], rgb: (u8, u8, u8), room: i32) -> bool {
        let d = |a: u8, b: u8| (a as i32 - b as i32).abs() <= room;
        c[3] > 250 && d(c[2], rgb.0) && d(c[1], rgb.1) && d(c[0], rgb.2)
    }

    #[test]
    fn the_folder_has_the_tahoe_parts() {
        let px = 512;
        let b = render(px, None);
        assert_eq!(b.len(), px * px * 4);
        assert_eq!(at(&b, px, 0.01, 0.5)[3], 0);
        assert_eq!(at(&b, px, 0.5, 0.05)[3], 0);
        assert!(at(&b, px, 0.2, 0.15)[3] > 250);
        assert_eq!(at(&b, px, 0.7, 0.15)[3], 0);
        assert!(near(at(&b, px, 0.5, 0.25), (252, 252, 253), 6), "{:?}", at(&b, px, 0.5, 0.25));
        assert!(near(at(&b, px, 0.5, 0.32), (111, 206, 245), 10), "{:?}", at(&b, px, 0.5, 0.32));
        assert!(near(at(&b, px, 0.5, 0.84), (73, 179, 229), 10), "{:?}", at(&b, px, 0.5, 0.84));
        assert_eq!(at(&b, px, 0.5, 0.97)[3], 0);
    }

    #[test]
    fn the_folder_is_the_same_left_and_right_below_the_tab() {
        let px = 256;
        let b = render(px, None);
        for y in [0.4, 0.6, 0.8] {
            for x in [0.06, 0.2, 0.4] {
                assert_eq!(at(&b, px, x, y), at(&b, px, 1.016 - x - 1.0 / px as f32, y), "{x} {y}");
            }
        }
    }

    #[test]
    fn colour_never_exceeds_its_alpha() {
        for px in [16, 20, 32, 64, 129] {
            let b = render(px, Some(Mark::Down));
            assert!(b.as_chunks::<4>().0.iter().all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]), "{px}");
        }
    }

    #[test]
    fn a_marked_folder_carries_a_darker_sign_in_the_middle() {
        let px = 256;
        let (plain, marked) = (render(px, None), render(px, Some(Mark::Picture)));
        assert_ne!(plain, marked);
        let edge = |b: &[u8]| at(b, px, 0.1, 0.5);
        assert_eq!(edge(&plain), edge(&marked));
    }

    #[test]
    fn known_folders_get_their_sign() {
        assert_eq!(mark_for("Downloads"), Some(Mark::Down));
        assert_eq!(mark_for("pictures"), Some(Mark::Picture));
        assert_eq!(mark_for("kreativa"), None);
    }

    #[test]
    fn tiny_or_empty_sizes_do_not_break() {
        assert!(render(0, None).is_empty());
        assert_eq!(render(1, Some(Mark::Music)).len(), 4);
    }
}
