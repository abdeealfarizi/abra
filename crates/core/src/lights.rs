pub const DIAMETER: f32 = 12.0;
pub const PITCH: f32 = 20.0;
pub const PAD: f32 = 4.0;
pub const LEFT: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Close,
    Minimize,
    Zoom,
}

impl Button {
    pub const ALL: [Button; 3] = [Button::Close, Button::Minimize, Button::Zoom];

    pub fn index(self) -> usize {
        match self {
            Button::Close => 0,
            Button::Minimize => 1,
            Button::Zoom => 2,
        }
    }

    fn colors(self) -> ([u8; 3], [u8; 3], [u8; 3]) {
        match self {
            Button::Close => ([255, 95, 87], [226, 70, 63], [77, 0, 0]),
            Button::Minimize => ([254, 188, 46], [225, 161, 22], [153, 87, 0]),
            Button::Zoom => ([40, 200, 64], [18, 172, 40], [0, 100, 0]),
        }
    }
}

pub fn size(scale: f32) -> (u32, u32) {
    let w = (2.0 * PAD + DIAMETER + 2.0 * PITCH) * scale;
    let h = (2.0 * PAD + DIAMETER) * scale;
    (w.ceil() as u32, h.ceil() as u32)
}

pub fn center(b: Button, scale: f32) -> (f32, f32) {
    ((PAD + DIAMETER / 2.0 + b.index() as f32 * PITCH) * scale, (PAD + DIAMETER / 2.0) * scale)
}

pub fn origin(frame_x: i32, caption_center_y: i32, scale: f32) -> (i32, i32) {
    let (_, h) = size(scale);
    (frame_x + ((LEFT - PAD) * scale).round() as i32, caption_center_y - h as i32 / 2)
}

pub fn hit(x: f32, y: f32, scale: f32) -> Option<Button> {
    let r = (DIAMETER / 2.0 + 1.0) * scale;
    Button::ALL.into_iter().find(|b| {
        let (cx, cy) = center(*b, scale);
        (x - cx).powi(2) + (y - cy).powi(2) <= r * r
    })
}

fn segment_dist(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    ((p.0 - a.0 - t * dx).powi(2) + (p.1 - a.1 - t * dy).powi(2)).sqrt()
}

fn in_triangle(p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let side = |p1: (f32, f32), p2: (f32, f32)| (p.0 - p2.0) * (p1.1 - p2.1) - (p1.0 - p2.0) * (p.1 - p2.1);
    let (d1, d2, d3) = (side(a, b), side(b, c), side(c, a));
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

fn glyph(b: Button, u: f32, v: f32) -> bool {
    let p = (u, v);
    match b {
        Button::Close => segment_dist(p, (-2.4, -2.4), (2.4, 2.4)) <= 0.6 || segment_dist(p, (-2.4, 2.4), (2.4, -2.4)) <= 0.6,
        Button::Minimize => segment_dist(p, (-3.0, 0.0), (3.0, 0.0)) <= 0.65,
        Button::Zoom => in_triangle(p, (-3.1, -3.1), (1.3, -3.1), (-3.1, 1.3)) || in_triangle(p, (3.1, 3.1), (-1.3, 3.1), (3.1, -1.3)),
    }
}

pub fn render(scale: f32, glyphs: bool, pressed: Option<Button>) -> (u32, u32, Vec<u8>) {
    render_some(scale, glyphs, pressed, &Button::ALL, 0)
}

pub fn render_some(scale: f32, glyphs: bool, pressed: Option<Button>, live: &[Button], grey: u8) -> (u32, u32, Vec<u8>) {
    let (w, h) = size(scale);
    let mut out = vec![0u8; (w * h * 4) as usize];
    const SS: usize = 4;
    let r = DIAMETER / 2.0;
    for py in 0..h {
        for px in 0..w {
            let mut acc = [0f32; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = (px as f32 + (sx as f32 + 0.5) / SS as f32) / scale;
                    let y = (py as f32 + (sy as f32 + 0.5) / SS as f32) / scale;
                    for b in Button::ALL {
                        let (cx, cy) = center(b, 1.0);
                        let (u, v) = (x - cx, y - cy);
                        let d = (u * u + v * v).sqrt();
                        if d > r {
                            continue;
                        }
                        let c = shade(b, (u, v), live.contains(&b), grey, glyphs, pressed == Some(b));
                        acc[0] += c[2] as f32;
                        acc[1] += c[1] as f32;
                        acc[2] += c[0] as f32;
                        acc[3] += 255.0;
                    }
                }
            }
            let n = (SS * SS) as f32;
            let i = ((py * w + px) * 4) as usize;
            for k in 0..4 {
                out[i + k] = (acc[k] / n).round().min(255.0) as u8;
            }
        }
    }
    (w, h, out)
}

pub const BIG: f32 = 14.0;

fn shade(b: Button, (u, v): (f32, f32), on: bool, grey: u8, glyphs: bool, pressed: bool) -> [u8; 3] {
    let (fill, border, mark) = if on { b.colors() } else { ([grey; 3], [grey; 3], [grey; 3]) };
    if glyphs && glyph(b, u, v) {
        return mark;
    }
    let c = if u.hypot(v) > DIAMETER / 2.0 - 0.5 { border } else { fill };
    if pressed { c.map(|k| (k as f32 * 0.82) as u8) } else { c }
}

pub fn dot(b: Button, scale: f32, glyphs: bool, pressed: bool, grey: Option<u8>) -> (u32, Vec<u8>) {
    const SS: usize = 5;
    let k = scale * BIG / DIAMETER;
    let n = (BIG * scale).ceil() as usize + 2;
    let half = (n * SS) as f32 / 2.0;
    let mut out = Vec::with_capacity(n * n * 4);
    for i in 0..n * n {
        let mut sum = [0.0; 4];
        for j in 0..SS * SS {
            let at = |cell: usize, sub: usize| ((cell * SS + sub) as f32 + 0.5 - half) / SS as f32 / k;
            let p = (at(i % n, j % SS), at(i / n, j / SS));
            if p.0.hypot(p.1) <= DIAMETER / 2.0 {
                let c = shade(b, p, grey.is_none(), grey.unwrap_or(0), glyphs, pressed);
                for (s, v) in sum.iter_mut().zip([c[2], c[1], c[0], 255]) {
                    *s += v as f32;
                }
            }
        }
        out.extend(sum.map(|v| (v / (SS * SS) as f32).round() as u8));
    }
    (n as u32, out)
}

pub struct Layer<'a> {
    pub bgra: &'a [u8],
    pub w: u32,
    pub h: u32,
    pub x: i32,
    pub y: i32,
    pub tint: Option<[u8; 3]>,
}

pub fn compose(w: u32, h: u32, bg: [u8; 3], radius: f32, layers: &[Layer]) -> Vec<u8> {
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let a = if fx < radius && fy < radius {
                let d = ((fx - radius).powi(2) + (fy - radius).powi(2)).sqrt();
                (radius - d + 0.5).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let i = ((y * w + x) * 4) as usize;
            out[i] = (bg[2] as f32 * a).round() as u8;
            out[i + 1] = (bg[1] as f32 * a).round() as u8;
            out[i + 2] = (bg[0] as f32 * a).round() as u8;
            out[i + 3] = (255.0 * a).round() as u8;
        }
    }
    blend(&mut out, w, h, layers);
    out
}

pub fn blend(out: &mut [u8], w: u32, h: u32, layers: &[Layer]) {
    for l in layers {
        for ly in 0..l.h as i32 {
            let y = l.y + ly;
            if y < 0 || y >= h as i32 {
                continue;
            }
            for lx in 0..l.w as i32 {
                let x = l.x + lx;
                if x < 0 || x >= w as i32 {
                    continue;
                }
                let s = ((ly as u32 * l.w + lx as u32) * 4) as usize;
                let sa = l.bgra[s + 3] as f32 / 255.0;
                if sa <= 0.0 {
                    continue;
                }
                let src = match l.tint {
                    Some(t) => [t[2] as f32 * sa, t[1] as f32 * sa, t[0] as f32 * sa],
                    None => [l.bgra[s] as f32, l.bgra[s + 1] as f32, l.bgra[s + 2] as f32],
                };
                let d = ((y as u32 * w + x as u32) * 4) as usize;
                for k in 0..3 {
                    out[d + k] = (src[k] + out[d + k] as f32 * (1.0 - sa)).round().min(255.0) as u8;
                }
                out[d + 3] = (sa * 255.0 + out[d + 3] as f32 * (1.0 - sa)).round().min(255.0) as u8;
            }
        }
    }
}

pub fn title_color(bg: [u8; 3]) -> [u8; 3] {
    let lum = 0.2126 * bg[0] as f32 + 0.7152 * bg[1] as f32 + 0.0722 * bg[2] as f32;
    if lum > 140.0 {
        [38, 38, 38]
    } else {
        [236, 236, 236]
    }
}

pub fn title_x(frame_w: i32, text_w: i32, left_limit: i32, right_limit: i32) -> Option<i32> {
    if text_w <= 0 || right_limit - left_limit < text_w {
        return None;
    }
    Some(((frame_w - text_w) / 2).clamp(left_limit, right_limit - text_w))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Fill,
    Center,
}

impl Tile {
    pub const ALL: [Tile; 10] = [
        Tile::Left,
        Tile::Right,
        Tile::Top,
        Tile::Bottom,
        Tile::TopLeft,
        Tile::TopRight,
        Tile::BottomLeft,
        Tile::BottomRight,
        Tile::Fill,
        Tile::Center,
    ];
}

pub fn tile_rect(tile: Tile, work: (i32, i32, i32, i32), gap: i32, current: (i32, i32)) -> (i32, i32, i32, i32) {
    let (x, y, w, h) = work;
    let (ix, iy, iw, ih) = (x + gap, y + gap, w - 2 * gap, h - 2 * gap);
    let half_w = (iw - gap) / 2;
    let half_h = (ih - gap) / 2;
    let right_x = ix + iw - half_w;
    let bottom_y = iy + ih - half_h;
    match tile {
        Tile::Left => (ix, iy, half_w, ih),
        Tile::Right => (right_x, iy, half_w, ih),
        Tile::Top => (ix, iy, iw, half_h),
        Tile::Bottom => (ix, bottom_y, iw, half_h),
        Tile::TopLeft => (ix, iy, half_w, half_h),
        Tile::TopRight => (right_x, iy, half_w, half_h),
        Tile::BottomLeft => (ix, bottom_y, half_w, half_h),
        Tile::BottomRight => (right_x, bottom_y, half_w, half_h),
        Tile::Fill => (ix, iy, iw, ih),
        Tile::Center => {
            let (cw, ch) = (current.0.min(iw), current.1.min(ih));
            (x + (w - cw) / 2, y + (h - ch) / 2, cw, ch)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_buttons_twenty_points_apart() {
        assert_eq!(size(1.0), (60, 20));
        assert_eq!(size(1.5), (90, 30));
        assert_eq!(center(Button::Close, 1.0), (10.0, 10.0));
        assert_eq!(center(Button::Zoom, 2.0), (100.0, 20.0));
    }

    #[test]
    fn one_big_light_sits_in_the_middle_of_its_picture() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for b in Button::ALL {
                let (n, px) = dot(b, scale, false, false, None);
                assert_eq!(px.len(), (n * n * 4) as usize);
                let a = |x: u32, y: u32| px[((y * n + x) * 4 + 3) as usize];
                let across = (0..n).map(|x| a(x, n / 2) as f32 / 255.0).sum::<f32>() / scale;
                assert!((across - BIG).abs() < 0.8, "{b:?} {scale} {across}");
                let ink = |left: bool| (0..n * n).filter(|i| (i % n < n / 2) == left).map(|i| px[(i * 4 + 3) as usize] as f32).sum::<f32>();
                assert!((ink(true) - ink(false)).abs() / ink(true) < 0.20, "{b:?} {scale}");
            }
        }
    }

    #[test]
    fn a_grey_light_has_no_sign() {
        let (_, off) = dot(Button::Close, 1.0, true, false, Some(212));
        assert_eq!(off, dot(Button::Zoom, 1.0, false, false, Some(212)).1);
    }

    #[test]
    fn hit_finds_each_button_and_misses_the_gaps() {
        assert_eq!(hit(10.0, 10.0, 1.0), Some(Button::Close));
        assert_eq!(hit(30.0, 10.0, 1.0), Some(Button::Minimize));
        assert_eq!(hit(75.0, 15.0, 1.5), Some(Button::Zoom));
        assert_eq!(hit(20.0, 2.0, 1.0), None);
        assert_eq!(hit(59.0, 10.0, 1.0), None);
    }

    #[test]
    fn origin_puts_first_button_twelve_points_from_the_left() {
        assert_eq!(origin(100, 216, 1.0), (108, 206));
        let (x, y) = origin(0, 30, 1.25);
        assert_eq!((x, y), (10, 18));
    }

    #[test]
    fn render_is_premultiplied_and_glyphs_only_on_hover() {
        let (w, h, plain) = render(1.0, false, None);
        assert_eq!(plain.len(), (w * h * 4) as usize);
        assert!(plain.chunks(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
        let mid = ((10 * w + 10) * 4) as usize;
        assert_eq!(&plain[mid..mid + 4], &[87, 95, 255, 255]);
        let corner = 0;
        assert_eq!(plain[corner + 3], 0);
        let (_, _, hover) = render(1.0, true, None);
        assert_ne!(plain, hover);
        let (_, _, down) = render(1.0, false, Some(Button::Minimize));
        let m = ((10 * w + 30) * 4) as usize;
        assert!(down[m + 2] < plain[m + 2]);
    }

    #[test]
    fn compose_rounds_the_corner_and_blends_layers() {
        let mask = vec![255u8; 4 * 4 * 4];
        let out = compose(20, 10, [200, 100, 50], 8.0, &[Layer { bgra: &mask, w: 4, h: 4, x: 10, y: 2, tint: Some([0, 0, 0]) }]);
        assert_eq!(out[3], 0);
        let mid = ((5 * 20 + 18) * 4) as usize;
        assert_eq!(&out[mid..mid + 4], &[50, 100, 200, 255]);
        let t = ((3 * 20 + 11) * 4) as usize;
        assert_eq!(&out[t..t + 4], &[0, 0, 0, 255]);
    }

    #[test]
    fn title_is_centered_but_kept_clear_of_the_buttons() {
        assert_eq!(title_color([255, 255, 255]), [38, 38, 38]);
        assert_eq!(title_color([32, 32, 32]), [236, 236, 236]);
        assert_eq!(title_x(800, 100, 70, 660), Some(350));
        assert_eq!(title_x(300, 200, 70, 300), Some(70));
        assert_eq!(title_x(300, 250, 70, 300), None);
    }

    #[test]
    fn tiles_split_the_work_area_with_even_gaps() {
        let work = (0, 0, 1000, 800);
        assert_eq!(tile_rect(Tile::Left, work, 10, (0, 0)), (10, 10, 485, 780));
        assert_eq!(tile_rect(Tile::Right, work, 10, (0, 0)), (505, 10, 485, 780));
        assert_eq!(tile_rect(Tile::Bottom, work, 10, (0, 0)), (10, 405, 980, 385));
        assert_eq!(tile_rect(Tile::BottomRight, work, 0, (0, 0)), (500, 400, 500, 400));
        assert_eq!(tile_rect(Tile::Fill, (100, 50, 1000, 800), 0, (0, 0)), (100, 50, 1000, 800));
        assert_eq!(tile_rect(Tile::Center, work, 10, (400, 300)), (300, 250, 400, 300));
        assert_eq!(tile_rect(Tile::Center, work, 10, (2000, 300)), (10, 250, 980, 300));
    }
}
