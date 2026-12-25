use crate::beak::{head, Shape, HALF};

pub const REACH: f32 = 20.0;
pub const DROP: f32 = 4.0;

pub struct Lift {
    pub side: u32,
    pub margin: u32,
    pub inset: f32,
    pub bgra: Vec<u8>,
}

const SPREAD: f32 = 8.0;
const DEPTH: f32 = 0.27;
const LINE: f32 = 0.30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cast {
    pub reach: f32,
    pub drop: f32,
    pub spread: f32,
    pub depth: f32,
    pub line: f32,
}

pub const PANEL: Cast = Cast { reach: REACH, drop: DROP, spread: SPREAD, depth: DEPTH, line: LINE };
pub const WINDOW: Cast = Cast { reach: 64.0, drop: 18.0, spread: 19.0, depth: 0.44, line: 0.24 };
pub const WINDOW_BACK: Cast = Cast { reach: 56.0, drop: 9.0, spread: 11.0, depth: 0.30, line: 0.20 };
pub const SHEET: Cast = Cast { reach: 12.0, drop: 1.0, spread: 4.0, depth: 0.10, line: 0.07 };
const LINE_W: f32 = 1.1;

fn distance(x: f32, y: f32, lo: f32, hi: f32, r: f32) -> f32 {
    let cx = x.clamp(lo + r, (hi - r).max(lo + r));
    let cy = y.clamp(lo + r, (hi - r).max(lo + r));
    (x - cx).hypot(y - cy) - r
}

fn ink(d: f32, dropped: f32, s: f32, c: &Cast) -> u8 {
    let outside = (d + 0.5).clamp(0.0, 1.0);
    if outside <= 0.0 {
        return 0;
    }
    let shade = c.depth * tail(dropped / s / c.spread);
    let line = c.line * (1.0 - d.max(0.0) / s / LINE_W).max(0.0);
    ((1.0 - (1.0 - shade) * (1.0 - line)) * outside * 255.0).round() as u8
}

fn tail(z: f32) -> f32 {
    let t = 1.0 / (1.0 + 0.2316419 * z.abs());
    let poly = t * (0.319_381_54 + t * (-0.356_563_78 + t * (1.781_477_9 + t * (-1.821_255_9 + t * 1.330_274_5))));
    let upper = (-0.5 * z * z).exp() * 0.398_942_3 * poly;
    if z >= 0.0 { upper } else { 1.0 - upper }
}

pub fn render(radius: f32, scale: f32) -> Lift {
    render_cast(radius, scale, &PANEL)
}

pub fn render_cast(radius: f32, scale: f32, c: &Cast) -> Lift {
    let s = scale.max(0.5);
    let r = (radius * s).max(1.0);
    let margin = (c.reach * s).ceil();
    let inset = (margin + r + c.drop * s).ceil();
    let side = (2.0 * inset + 2.0) as u32;
    let (lo, hi) = (margin, side as f32 - margin);
    let mut bgra = vec![0u8; (side * side * 4) as usize];
    for y in 0..side {
        for x in 0..side {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let a = ink(distance(px, py, lo, hi, r), distance(px, py - c.drop * s, lo, hi, r), s, c);
            if let Some(px) = bgra.get_mut(((y * side + x) * 4 + 3) as usize) {
                *px = a;
            }
        }
    }
    Lift { side, margin: margin as u32, inset, bgra }
}

pub struct Shade {
    pub w: u32,
    pub h: u32,
    pub margin: u32,
    pub bgra: Vec<u8>,
}

pub fn render_beak(shape: &Shape) -> Shade {
    let s = shape.scale.max(0.5);
    let margin = (REACH * s).ceil() as u32;
    let (w, h) = (shape.w as u32 + 2 * margin, shape.h as u32 + 2 * margin);
    let line = shape.outline(0.0).points();
    let top = head(s);
    let near = |x: f32, y: f32| (x - shape.beak).abs() < (HALF + REACH) * s && y < top + REACH * s;
    let gap = |x: f32, y: f32| if near(x, y) { to_line(&line, x, y) } else { to_body(shape, top, x, y) };
    let mut bgra = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5 - margin as f32, y as f32 + 0.5 - margin as f32);
            let body = to_body(shape, top, px, py);
            if body < -1.0 {
                continue;
            }
            let a = ink(gap(px, py), gap(px, py - DROP * s), s, &PANEL);
            if let Some(px) = bgra.get_mut(((y * w + x) * 4 + 3) as usize) {
                *px = a;
            }
        }
    }
    Shade { w, h, margin, bgra }
}

fn to_body(shape: &Shape, top: f32, x: f32, y: f32) -> f32 {
    let r = shape.radius;
    let cx = x.clamp(r, (shape.w - r).max(r));
    let cy = y.clamp(top + r, (shape.h - r).max(top + r));
    (x - cx).hypot(y - cy) - r
}

fn to_line(line: &[(f32, f32)], x: f32, y: f32) -> f32 {
    let (mut best, mut inside) = (f32::MAX, false);
    for pair in line.windows(2) {
        let &[(x0, y0), (x1, y1)] = pair else { continue };
        let (dx, dy) = (x1 - x0, y1 - y0);
        let t = (((x - x0) * dx + (y - y0) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
        best = best.min((x - x0 - t * dx).hypot(y - y0 - t * dy));
        if (y0 > y) != (y1 > y) && x < x0 + dx * (y - y0) / dy {
            inside = !inside;
        }
    }
    if inside { -best } else { best }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn darkness(l: &Lift, x: f32, y: f32) -> f32 {
        let (x, y) = ((x as u32).min(l.side - 1), (y as u32).min(l.side - 1));
        l.bgra[((y * l.side + x) * 4 + 3) as usize] as f32 / 255.0
    }

    #[test]
    fn side_shadow_follows_the_measured_tahoe_menu() {
        let l = render(13.0, 2.0);
        let mid = l.side as f32 / 2.0 + DROP * 2.0;
        let edge = l.side as f32 - l.margin as f32;
        for (points, want) in [(2.0, 0.102), (4.0, 0.078), (6.0, 0.063), (8.0, 0.035), (12.0, 0.016)] {
            let got = darkness(&l, edge + points * 2.0, mid);
            assert!((got - want).abs() < 0.02, "{points}: {got} vs {want}");
        }
    }

    #[test]
    fn a_thin_dark_line_hugs_the_edge() {
        let l = render(13.0, 2.0);
        let mid = l.side as f32 / 2.0;
        let edge = l.side as f32 - l.margin as f32;
        let (line, next) = (darkness(&l, edge, mid), darkness(&l, edge + 3.0, mid));
        assert!((0.28..0.40).contains(&line) && next < 0.16, "{line} {next}");
    }

    #[test]
    fn the_shadow_falls_downwards() {
        let l = render(13.0, 2.0);
        let (mid, m) = (l.side as f32 / 2.0, l.margin as f32);
        let above = darkness(&l, mid, m - 5.0);
        let below = darkness(&l, mid, l.side as f32 - m + 4.0);
        assert!(below > above + 0.04, "{below} {above}");
    }

    #[test]
    fn nothing_is_drawn_behind_the_glass_or_at_the_rim_of_the_bitmap() {
        for s in [1.0, 1.25, 1.5, 2.0] {
            let l = render(13.0, s);
            assert_eq!(l.bgra.len(), (l.side * l.side * 4) as usize);
            let mid = l.side as f32 / 2.0;
            assert_eq!(darkness(&l, mid, mid), 0.0);
            assert_eq!(darkness(&l, l.margin as f32 + 2.0, mid), 0.0);
            assert!(darkness(&l, 0.0, mid) < 0.02);
            assert!(2.0 * l.inset < l.side as f32);
        }
    }

    #[test]
    fn a_window_in_front_throws_a_deeper_shadow_that_still_fades_out() {
        for s in [1.0, 1.5, 2.0] {
            let (front, back) = (render_cast(26.0, s, &WINDOW), render_cast(26.0, s, &WINDOW_BACK));
            let under = |l: &Lift, d: f32| darkness(l, l.side as f32 / 2.0, l.side as f32 - l.margin as f32 + d * s);
            assert!(under(&front, 6.0) > 0.25 && under(&front, 6.0) > under(&back, 6.0) + 0.05);
            assert!(darkness(&front, front.side as f32 / 2.0, front.side as f32 - 1.0) < 0.02);
            assert!(darkness(&front, 0.0, front.side as f32 / 2.0) < 0.02);
        }
    }

    #[test]
    fn the_shadow_hugs_the_beak_and_joins_the_body() {
        let shape = Shape { w: 396.0, h: 340.0, radius: 26.0, beak: 54.0, scale: 2.0 };
        let s = render_beak(&shape);
        let m = s.margin as f32;
        let dark = |x: f32, y: f32| s.bgra[((((y + m) as u32) * s.w + (x + m) as u32) * 4 + 3) as usize] as f32 / 255.0;
        assert_eq!(s.bgra.len(), (s.w * s.h * 4) as usize);
        assert_eq!(dark(54.0, 10.0), 0.0);
        assert_eq!(dark(200.0, 120.0), 0.0);
        assert!(dark(54.0, -1.0) > 0.25, "{}", dark(54.0, -1.0));
        assert!(dark(200.0, 19.0) > 0.25, "{}", dark(200.0, 19.0));
        assert!((0.01..0.2).contains(&dark(75.0, 8.0)), "{}", dark(75.0, 8.0));
        let plain = render(13.0, 2.0);
        let mid = plain.side as f32 / 2.0;
        for down in [3.0, 8.0, 14.0, 24.0] {
            let want = darkness(&plain, mid, plain.side as f32 - plain.margin as f32 + down);
            let got = dark(200.0, 340.0 + down);
            assert!((got - want).abs() < 0.03, "{down}: {got} vs {want}");
        }
        for x in 0..60 {
            let (a, b) = (dark(60.0 + x as f32 * 2.0, 14.0), dark(62.0 + x as f32 * 2.0, 14.0));
            assert!((a - b).abs() < 0.32 && !(x > 25 && (a - b).abs() > 0.02), "lompat di {x}: {a} {b}");
        }
    }
}
