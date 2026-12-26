const SMOOTH: i32 = 232;
const LEAST: i32 = 3;
const MOST: i32 = 8;
const CONTRAST: f32 = 0.8;
const FLATTEN: f32 = 0.1;
const LEAK: f32 = 0.3;
const UPRIGHT: f32 = 0.78;
const STAY: f32 = 0.3;
const CLOSER: f32 = -0.0075;
const CLOSER_FROM: i32 = 12;
const ONE_ROW: f32 = 0.25;
const FORGIVEN: f32 = 0.7;
const SHARED: f32 = 0.6;
const TINY: f32 = 0.0001;
const FIRM: f32 = 0.7;

pub fn baseline(box_h: i32, fine_line: i32, fine_ascent: i32, fine: i32) -> i32 {
    let fine = fine.max(1) as f32;
    let top = (box_h as f32 * fine - fine_line as f32) / 2.0;
    ((top + fine_ascent as f32) / fine).round() as i32
}

pub fn keep(edges: &[i32], dots: i32, room: i32) -> Option<usize> {
    if edges.last().is_none_or(|e| *e <= room) {
        return None;
    }
    Some(edges.iter().take_while(|e| **e + dots <= room).count())
}

pub fn plain(text: &str) -> bool {
    text.chars().all(|c| {
        matches!(c as u32,
            0x20..=0x2FF | 0x370..=0x482 | 0x48A..=0x58F | 0x1E00..=0x1FFF
            | 0x2010..=0x2027 | 0x2030..=0x205E | 0x20A0..=0x20C0 | 0x2100..=0x22FF
            | 0x3000..=0x3029 | 0x3030..=0x3098 | 0x309B..=0x30FF | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7A3 | 0xFF01..=0xFFEE)
    })
}

pub fn fold(px: i32) -> Option<i32> {
    (px > 0).then(|| SMOOTH / px).filter(|n| *n >= LEAST).map(|n| n.min(MOST))
}

pub struct Heights {
    pub x: f32,
    pub cap: f32,
    pub tall: f32,
    pub over: f32,
}

pub struct Rungs(Vec<(f32, f32)>);

impl Rungs {
    pub fn new(h: &Heights) -> Rungs {
        let leak = (h.over - FLATTEN).max(h.over * LEAK);
        let x = h.x.round().max(1.0);
        let (mut cap, mut tall) = (h.cap.round(), h.tall.round());
        let apart = (h.tall - h.cap).max(0.0);
        if tall <= cap && apart > ONE_ROW {
            let (down, up) = (h.cap - cap + 1.0, tall + 1.0 - h.tall);
            if down.min(up) <= FORGIVEN {
                if down <= up { cap -= 1.0 } else { tall += 1.0 }
            }
        }
        let mut all = vec![(-leak, -h.over)];
        let mut climb = |drawn: f32, real: f32| {
            if all.last().is_none_or(|l| drawn > l.0 + TINY && real > l.1 + TINY) {
                all.push((drawn, real));
            }
        };
        climb(1.0, 1.0);
        climb(x - 1.0, h.x - 1.0);
        climb(x + leak, h.x + h.over);
        climb(cap - 1.0, h.cap - 1.0);
        if tall > cap {
            climb(cap + leak, h.cap + h.over);
            climb(tall, h.tall);
        } else {
            climb(cap + leak, h.cap + h.over.max(apart * SHARED));
        }
        Rungs(all)
    }

    pub fn source(&self, y: f32) -> f32 {
        let (Some(first), Some(last)) = (self.0.first(), self.0.last()) else { return y };
        if y <= first.0 {
            return first.1 + y - first.0;
        }
        for pair in self.0.windows(2) {
            if let [(d0, r0), (d1, r1)] = pair {
                if y <= *d1 {
                    return r0 + (r1 - r0) * (y - d0) / (d1 - d0);
                }
            }
        }
        last.1 + y - last.0
    }
}

pub struct Page<'a> {
    pub ink: &'a [u8],
    pub stride: usize,
    pub step: usize,
    pub lit: usize,
}

pub fn shrink(page: &Page, w: usize, h: usize, fine: usize, base: i32, rungs: &Rungs) -> Vec<u8> {
    let (fine, step) = (fine.max(1), page.step.max(1));
    let mut out = vec![0u8; w * h];
    let (rows, wide) = (h * fine, w * fine * step);
    if w == 0 || h == 0 || page.stride < wide || page.ink.len() < page.stride * rows {
        return out;
    }
    let mut stack = vec![0u32; w * (rows + 1)];
    for (y, line) in page.ink.chunks_exact(page.stride).take(rows).enumerate() {
        let (above, here) = stack.split_at_mut((y + 1) * w);
        if line[..wide].iter().all(|v| *v == 0) {
            here[..w].copy_from_slice(&above[y * w..]);
            continue;
        }
        for ((sum, up), cells) in here.iter_mut().zip(&above[y * w..]).zip(line[..wide].chunks_exact(fine * step)) {
            *sum = up + cells.iter().map(|c| *c as u32).sum::<u32>();
        }
    }
    let edge = |y: f32| ((base as f32 - rungs.source(y)) * fine as f32).clamp(0.0, rows as f32);
    let full = (fine * page.lit.max(1) * 255) as f32;
    for (y, line) in out.chunks_exact_mut(w).enumerate() {
        let (top, end) = (edge((base - y as i32) as f32), edge((base - y as i32 - 1) as f32));
        let tall = end - top;
        if tall <= TINY {
            continue;
        }
        let at = |v: f32| (v as usize, v.fract());
        let ((t, tf), (e, ef)) = (at(top), at(end));
        let level = |row: usize, part: f32, x: usize| {
            let get = |r: usize| stack.get(r.min(rows) * w + x).copied().unwrap_or(0) as f32;
            get(row) + (get(row + 1) - get(row)) * part
        };
        for (x, v) in line.iter_mut().enumerate() {
            let share = (level(e, ef, x) - level(t, tf, x)) / (tall * full);
            if share <= 0.0 {
                continue;
            }
            *v = (share.clamp(0.0, 1.0).powf(CONTRAST) * 255.0).round() as u8;
        }
    }
    out
}

pub fn stems(ink: &[u8], w: usize) -> Vec<(i32, i32)> {
    if w == 0 || ink.len() < w {
        return Vec::new();
    }
    let rows = (ink.len() / w) as f32;
    let mut out = Vec::new();
    let mut from = None;
    for x in 0..=w {
        let solid = x < w && ink.chunks_exact(w).filter_map(|r| r.get(x)).map(|v| *v as f32).sum::<f32>() >= rows * 255.0 * UPRIGHT;
        match (solid, from) {
            (true, None) => from = Some(x as i32),
            (false, Some(l)) => {
                out.push((l, x as i32));
                from = None;
            }
            _ => {}
        }
    }
    out
}

fn crisp(l: i32, r: i32, fine: i32) -> f32 {
    let mut sum = 0.0;
    let mut p = l.div_euclid(fine);
    while p * fine < r {
        let part = (r.min((p + 1) * fine) - l.max(p * fine)) as f32 / fine as f32;
        sum += part * part;
        p += 1;
    }
    sum * fine as f32 / (r - l).max(1) as f32
}

pub fn nudge(at: i32, stems: &[(i32, i32)], fine: i32) -> i32 {
    let fine = fine.max(1);
    if stems.is_empty() {
        return 0;
    }
    let score = |d: i32| {
        let sharp: f32 = stems.iter().map(|(l, r)| crisp(at + d + l, at + d + r, fine)).sum();
        sharp / stems.len() as f32 - STAY * (d as f32 / fine as f32).powi(2)
    };
    let mut best = (0, score(0));
    for d in (1..=fine / 2).flat_map(|d| [d, -d]) {
        let s = score(d);
        if s > best.1 + TINY {
            best = (d, s);
        }
    }
    best.0
}

pub fn tracking(px: i32, fine: i32) -> f32 {
    if px < CLOSER_FROM { 0.0 } else { CLOSER * (px * fine) as f32 }
}

pub fn spaced(edges: &[i32], by: f32) -> Vec<i32> {
    edges.iter().enumerate().map(|(i, e)| e + ((i + 1) as f32 * by).round() as i32).collect()
}

pub fn firm(alpha: u8) -> u8 {
    ((alpha as f32 / 255.0).powf(FIRM) * 255.0).round() as u8
}

pub fn solid(weight: i32) -> i32 {
    match weight {
        ..=449 => 500,
        450..=600 => 600,
        _ => 700,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_letters_get_firmer_without_touching_empty_or_full_pixels() {
        assert_eq!((firm(0), firm(255)), (0, 255));
        assert!((firm(128) as i32 - 157).abs() <= 1, "{}", firm(128));
        assert!((1..=255u8).all(|a| firm(a) >= a && firm(a) >= firm(a - 1)));
    }

    #[test]
    fn text_on_black_is_one_step_heavier() {
        assert_eq!([400, 500, 600, 650, 700, 750].map(solid), [500, 600, 600, 700, 700, 700]);
    }

    #[test]
    fn letters_are_widened_only_as_far_as_windows_still_smooths_them() {
        let all: Vec<Option<i32>> = [9, 12, 29, 30, 33, 40, 50, 64, 77, 78, 200].map(fold).to_vec();
        assert_eq!(all, [Some(8), Some(8), Some(8), Some(7), Some(7), Some(5), Some(4), Some(3), Some(3), None, None]);
        assert_eq!(fold(0), None);
    }

    #[test]
    fn letters_stand_on_a_whole_pixel_near_the_true_centre() {
        assert_eq!(baseline(16, 126, 101, 8), 13);
        assert_eq!(baseline(21, 165, 132, 8), 17);
        assert_eq!(baseline(19, 145, 116, 8), 15);
        assert_eq!(baseline(40, 145, 116, 8), 25);
    }

    #[test]
    fn text_that_fits_is_left_alone() {
        assert_eq!(keep(&[10, 20, 30], 6, 30), None);
        assert_eq!(keep(&[], 6, 30), None);
    }

    #[test]
    fn long_text_keeps_room_for_the_dots() {
        assert_eq!(keep(&[10, 20, 30, 40], 6, 30), Some(2));
        assert_eq!(keep(&[10, 20, 30, 40], 10, 30), Some(2));
        assert_eq!(keep(&[10, 20, 30, 40], 11, 30), Some(1));
        assert_eq!(keep(&[10, 20, 30, 40], 40, 30), Some(0));
    }

    #[test]
    fn only_simple_scripts_take_the_sharp_route() {
        assert!(plain("Buka Pengaturan \u{2014} 21.7 MB \u{00B7} \u{201C}ok\u{201D}"));
        assert!(plain("\u{8A2D}\u{5B9A} \u{041F}\u{0440}\u{0438}\u{0432}\u{0435}\u{0442}"));
        assert!(!plain("halo \u{1F600}"));
        assert!(!plain("\u{0645}\u{0631}\u{062D}\u{0628}\u{0627}"));
        assert!(!plain("e\u{0301}"));
        assert!(!plain("\u{E700}"));
        assert!(!plain("a\u{200D}b"));
        assert!(plain(""));
    }

    fn inter(px: f32) -> Heights {
        Heights { x: 0.5459 * px, cap: 0.7275 * px, tall: 0.7565 * px, over: 0.0117 * px }
    }

    #[test]
    fn every_kind_of_letter_ends_on_a_pixel_row() {
        let mut off = Vec::new();
        for px in 9..=60 {
            let h = inter(px as f32);
            let r = Rungs::new(&h);
            for (kind, top) in [("x", h.x), ("H", h.cap), ("d", h.tall), ("dasar", 0.0)] {
                let near = (0..80).map(|row| (r.source(row as f32) - top).abs()).fold(f32::MAX, f32::min);
                if near > 0.21 {
                    off.push((px, kind, near));
                }
            }
        }
        assert!(off.is_empty(), "{off:?}");
    }

    #[test]
    fn no_letter_grows_or_shrinks_more_than_the_eye_forgives() {
        let mut off = Vec::new();
        for px in 11..=60 {
            let h = inter(px as f32);
            let r = Rungs::new(&h);
            for (kind, top) in [("x", h.x), ("H", h.cap), ("d", h.tall)] {
                let drawn = (0..80 * 50).map(|v| v as f32 / 50.0).find(|v| r.source(*v) >= top).unwrap();
                if (drawn - top).abs() > 0.75 {
                    off.push((px, kind, top, drawn));
                }
            }
        }
        assert!(off.is_empty(), "{off:?}");
    }

    #[test]
    fn heights_only_ever_climb() {
        for px in 8..=77 {
            let r = Rungs::new(&inter(px as f32));
            let mut last = f32::MIN;
            for step in -px * 4..px * 8 {
                let v = r.source(step as f32 / 4.0);
                assert!(v > last, "px {px} di {step}: {v} {last}");
                last = v;
            }
        }
        let flat = Rungs::new(&Heights { x: 0.0, cap: 0.0, tall: 0.0, over: 0.0 });
        assert!(flat.source(3.0) > flat.source(2.0));
    }

    #[test]
    fn a_small_curve_hardly_leaks_into_the_next_row() {
        let h = inter(13.0);
        let r = Rungs::new(&h);
        assert!(r.source(-0.06) <= -h.over, "{}", r.source(-0.06));
        assert!(r.source(7.06) >= h.x + h.over, "{}", r.source(7.06));
    }

    fn page(ink: &[u8], stride: usize) -> Page<'_> {
        Page { ink, stride, step: 1, lit: 1 }
    }

    #[test]
    fn a_wider_page_with_colour_bytes_gives_the_same_letter() {
        let r = Rungs::new(&Heights { x: 1.0, cap: 1.0, tall: 1.0, over: 0.0 });
        let plain = [255u8, 0, 0, 0, 255, 255, 0, 0].repeat(4);
        let wide: Vec<u8> = plain.chunks(8).flat_map(|r| r.iter().flat_map(|v| [*v, *v, *v, 0]).chain([9; 12]).collect::<Vec<_>>()).collect();
        let a = shrink(&page(&plain, 8), 2, 1, 4, 1, &r);
        let b = shrink(&Page { ink: &wide, stride: 44, step: 4, lit: 3 }, 2, 1, 4, 1, &r);
        assert!(a[0] > 0 && a[1] > a[0]);
        assert_eq!(a, b);
    }

    #[test]
    fn a_letter_is_shrunk_in_both_directions() {
        let r = Rungs::new(&Heights { x: 2.0, cap: 3.0, tall: 3.0, over: 0.0 });
        let (w, h, fine) = (2usize, 4usize, 4usize);
        let mut ink = vec![0u8; w * fine * h * fine];
        for y in 4..12 {
            for x in 0..4 {
                ink[y * w * fine + x] = 255;
            }
        }
        let out = shrink(&page(&ink, w * fine), w, h, fine, 3, &r);
        assert_eq!(out, vec![0, 0, 255, 0, 255, 0, 0, 0]);
    }

    #[test]
    fn half_covered_pixels_are_lifted_but_ends_stay_put() {
        let r = Rungs::new(&Heights { x: 1.0, cap: 1.0, tall: 1.0, over: 0.0 });
        let row = [255u8, 255, 0, 0, 255, 255, 255, 255, 0, 0, 0, 0];
        let out = shrink(&page(&row.repeat(4), 12), 3, 1, 4, 1, &r);
        assert!((140..=152).contains(&out[0]), "{}", out[0]);
        assert_eq!((out[1], out[2]), (255, 0));
    }

    #[test]
    fn a_short_buffer_gives_blank_pixels_instead_of_a_crash() {
        let r = Rungs::new(&inter(13.0));
        assert_eq!(shrink(&page(&[], 8), 2, 1, 4, 1, &r), vec![0, 0]);
        assert!(shrink(&page(&[], 0), 0, 5, 8, 4, &r).is_empty());
    }

    #[test]
    fn upright_strokes_are_found_in_a_letter() {
        let row = [0u8, 0, 255, 255, 255, 0, 0, 0, 120, 0, 255, 255, 255, 255];
        assert_eq!(stems(&row.repeat(5), 14), vec![(2, 5), (10, 14)]);
        assert!(stems(&[], 14).is_empty());
        assert!(stems(&[255; 4], 0).is_empty());
    }

    #[test]
    fn a_stroke_between_two_pixels_moves_onto_one() {
        assert_eq!(nudge(0, &[(4, 12)], 8), 4);
        assert_eq!(nudge(0, &[(2, 10)], 8), -2);
        assert_eq!(nudge(8, &[(0, 8)], 8), 0);
        assert_eq!(nudge(5, &[], 8), 0);
        for at in 0..16 {
            for l in 0..16 {
                assert!(nudge(at, &[(l, l + 9), (l + 36, l + 45)], 8).abs() <= 4);
            }
        }
    }

    #[test]
    fn letters_sit_a_touch_closer_like_on_a_mac() {
        assert_eq!(tracking(11, 8), 0.0);
        assert!((tracking(13, 8) + 0.78).abs() < 0.01);
        assert_eq!(spaced(&[60, 120, 180], -0.75), vec![59, 118, 178]);
        assert_eq!(spaced(&[], -0.75), Vec::<i32>::new());
    }
}
