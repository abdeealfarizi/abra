const GLASS_INDEX: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Fill,
    Contain,
    Stretch,
    Center,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub fn place(fit: Fit, image: (u32, u32), screen: (i32, i32)) -> Option<Placement> {
    let (iw, ih) = (image.0 as f32, image.1 as f32);
    let (sw, sh) = (screen.0 as f32, screen.1 as f32);
    if iw < 1.0 || ih < 1.0 || sw < 1.0 || sh < 1.0 {
        return None;
    }
    let (w, h) = match fit {
        Fit::Stretch => (sw, sh),
        Fit::Center => (iw, ih),
        Fit::Fill => {
            let k = (sw / iw).max(sh / ih);
            (iw * k, ih * k)
        }
        Fit::Contain => {
            let k = (sw / iw).min(sh / ih);
            (iw * k, ih * k)
        }
    };
    Some(Placement { x: (sw - w) / 2.0, y: (sh - h) / 2.0, w, h })
}

pub fn covers(p: &Placement, rect: (f32, f32, f32, f32)) -> bool {
    rect.0 >= p.x - 0.5 && rect.1 >= p.y - 0.5 && rect.0 + rect.2 <= p.x + p.w + 0.5 && rect.1 + rect.3 <= p.y + p.h + 0.5
}

pub fn bend(depth: f32, bezel: f32, thickness: f32) -> f32 {
    if bezel <= 0.0 || depth >= bezel {
        return 0.0;
    }
    let t = (depth / bezel).clamp(0.02, 1.0);
    let rest = 1.0 - t;
    let profile = (1.0 - rest.powi(4)).powf(0.25);
    let slope = rest.powi(3) / profile.powi(3).max(1e-4) * (thickness / bezel);
    let incoming = slope.atan();
    let refracted = (incoming.sin() / GLASS_INDEX).asin();
    profile * thickness * (incoming - refracted).tan()
}

pub fn edge(x: f32, y: f32, w: f32, h: f32, radius: f32) -> (f32, f32, f32) {
    let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
    let (cx, cy) = (x - w / 2.0, y - h / 2.0);
    let (qx, qy) = (cx.abs() - (w / 2.0 - r), cy.abs() - (h / 2.0 - r));
    let (sx, sy) = (if cx < 0.0 { 1.0 } else { -1.0 }, if cy < 0.0 { 1.0 } else { -1.0 });
    if qx > 0.0 && qy > 0.0 {
        let len = (qx * qx + qy * qy).sqrt().max(1e-4);
        return (r - len, sx * qx / len, sy * qy / len);
    }
    if qx > qy {
        (r - qx, sx, 0.0)
    } else {
        (r - qy, 0.0, sy)
    }
}

pub struct Picture<'a> {
    pub w: u32,
    pub h: u32,
    pub bgra: &'a [u8],
}

impl Picture<'_> {
    fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let fx = (x - 0.5).clamp(0.0, self.w as f32 - 1.0);
        let fy = (y - 0.5).clamp(0.0, self.h as f32 - 1.0);
        let (x0, y0) = (fx as u32, fy as u32);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (kx, ky) = (fx - x0 as f32, fy - y0 as f32);
        let px = |x: u32, y: u32| {
            let i = ((y * self.w + x) * 4) as usize;
            [self.bgra[i] as f32, self.bgra[i + 1] as f32, self.bgra[i + 2] as f32]
        };
        let (a, b, c, d) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
        std::array::from_fn(|k| (a[k] * (1.0 - kx) + b[k] * kx) * (1.0 - ky) + (c[k] * (1.0 - kx) + d[k] * kx) * ky)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub w: u32,
    pub h: u32,
    pub radius: f32,
    pub bezel: f32,
    pub thickness: f32,
}

pub fn shape(w: f32, h: f32, radius: f32, scale: f32) -> Shape {
    let bezel = (18.0 * scale).min(h * 0.3).min(w * 0.3).max(1.0);
    Shape { w: w.round().max(1.0) as u32, h: h.round().max(1.0) as u32, radius, bezel, thickness: bezel * 1.6 }
}

pub fn refract(s: &Shape, behind: &Picture, origin: (f32, f32), saturation: f32) -> Vec<u8> {
    let mut out = vec![0u8; (s.w * s.h * 4) as usize];
    let (w, h) = (s.w as f32, s.h as f32);
    for y in 0..s.h {
        for x in 0..s.w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (depth, nx, ny) = edge(px, py, w, h, s.radius);
            if depth <= -0.5 || depth >= s.bezel {
                continue;
            }
            let cover = (depth + 0.5).clamp(0.0, 1.0);
            let t = (depth / s.bezel).clamp(0.0, 1.0);
            let fade = 1.0 - ((t - 0.55) / 0.45).clamp(0.0, 1.0).powi(2);
            let push = bend(depth.max(0.0), s.bezel, s.thickness);
            let c = behind.at(origin.0 + px + nx * push, origin.1 + py + ny * push);
            let grey = 0.072 * c[0] + 0.715 * c[1] + 0.213 * c[2];
            let a = cover * fade;
            let i = ((y * s.w + x) * 4) as usize;
            for k in 0..3 {
                out[i + k] = ((grey + (c[k] - grey) * saturation).clamp(0.0, 255.0) * a).round() as u8;
            }
            out[i + 3] = (255.0 * a).round() as u8;
        }
    }
    out
}

pub fn soften(bgra: &mut [u8], w: u32, h: u32, sigma: f32) {
    let r = ((sigma * sigma * 4.0 + 1.0).sqrt() / 2.0).round() as i32;
    if r < 1 || w == 0 || h == 0 {
        return;
    }
    let (w, h) = (w as usize, h as usize);
    let mut line = vec![[0u32; 3]; w.max(h)];
    for _ in 0..3 {
        for y in 0..h {
            box_line(bgra, &mut line, w, r, |i| (y * w + i) * 4);
        }
        for x in 0..w {
            box_line(bgra, &mut line, h, r, |i| (i * w + x) * 4);
        }
    }
}

fn box_line(bgra: &mut [u8], line: &mut [[u32; 3]], n: usize, r: i32, at: impl Fn(usize) -> usize) {
    for (i, slot) in line.iter_mut().enumerate().take(n) {
        let p = at(i);
        *slot = [bgra[p] as u32, bgra[p + 1] as u32, bgra[p + 2] as u32];
    }
    let pick = |i: i32| line[i.clamp(0, n as i32 - 1) as usize];
    let size = (2 * r + 1) as u32;
    let mut sum = [0u32; 3];
    for i in -r..=r {
        let v = pick(i);
        (0..3).for_each(|k| sum[k] += v[k]);
    }
    for i in 0..n as i32 {
        let p = at(i as usize);
        (0..3).for_each(|k| bgra[p + k] = ((sum[k] + size / 2) / size) as u8);
        let (add, sub) = (pick(i + r + 1), pick(i - r));
        (0..3).for_each(|k| sum[k] = sum[k] + add[k] - sub[k]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| {
            let c = f(x, y);
            [c[0], c[1], c[2], 255]
        }).collect()
    }

    #[test]
    fn glass_bends_most_at_the_rim_and_not_at_all_inside() {
        let at = |d: f32| bend(d, 20.0, 32.0);
        assert!(at(1.0) > at(5.0) && at(5.0) > at(12.0) && at(12.0) > 0.0, "{} {} {}", at(1.0), at(5.0), at(12.0));
        assert_eq!(at(20.0), 0.0);
        assert!(at(0.0).is_finite() && at(0.0) < 32.0);
        assert_eq!(bend(3.0, 0.0, 10.0), 0.0);
    }

    #[test]
    fn edge_points_inward_from_every_side() {
        assert_eq!(edge(50.0, 2.0, 100.0, 60.0, 10.0), (2.0, 0.0, 1.0));
        assert_eq!(edge(98.0, 30.0, 100.0, 60.0, 10.0), (2.0, -1.0, 0.0));
        let (d, nx, ny) = edge(0.0, 0.0, 100.0, 60.0, 10.0);
        assert!(d < 0.0 && nx > 0.0 && ny > 0.0);
    }

    #[test]
    fn grey_wallpaper_never_turns_red_or_blue() {
        let src = picture(160, 100, |x, y| [if (x / 7 + y / 5) % 2 == 0 { 230 } else { 20 }; 3]);
        let s = shape(120.0, 60.0, 18.0, 1.0);
        let out = refract(&s, &Picture { w: 160, h: 100, bgra: &src }, (20.0, 20.0), 1.8);
        assert!(out.chunks(4).any(|p| p[3] > 200));
        for p in out.chunks(4) {
            assert!(p[0].abs_diff(p[1]) <= 1 && p[1].abs_diff(p[2]) <= 1, "pinggiran berwarna: {p:?}");
        }
    }

    #[test]
    fn the_middle_stays_clear_and_the_rim_shows_what_is_further_in() {
        let src = picture(200, 120, |x, _| [x as u8, x as u8, x as u8]);
        let s = shape(160.0, 80.0, 20.0, 1.0);
        let out = refract(&s, &Picture { w: 200, h: 120, bgra: &src }, (20.0, 20.0), 1.0);
        let at = |x: u32, y: u32| &out[((y * s.w + x) * 4) as usize..][..4];
        assert_eq!(at(80, 40)[3], 0);
        assert!(at(1, 40)[0] as f32 > 21.0 + 3.0, "tepi kiri mengambil gambar dari dalam: {:?}", at(1, 40));
        assert!((at(158, 40)[0] as f32) < 178.0 - 3.0);
    }

    #[test]
    fn wallpaper_placement_matches_windows() {
        assert_eq!(place(Fit::Fill, (1000, 1000), (1920, 1080)), Some(Placement { x: 0.0, y: -420.0, w: 1920.0, h: 1920.0 }));
        let fit = place(Fit::Contain, (1000, 1000), (1920, 1080)).unwrap();
        assert!(!covers(&fit, (0.0, 1000.0, 1920.0, 80.0)));
        assert!(covers(&place(Fit::Stretch, (10, 10), (1920, 1080)).unwrap(), (0.0, 1000.0, 1920.0, 80.0)));
        assert_eq!(place(Fit::Fill, (0, 10), (10, 10)), None);
    }

    #[test]
    fn softening_keeps_the_average() {
        let mut px = picture(40, 40, |x, _| [if x < 20 { 0 } else { 200 }; 3]);
        soften(&mut px, 40, 40, 4.0);
        let mid = px[((20 * 40 + 20) * 4) as usize];
        assert!((80..=140).contains(&mid), "{mid}");
        assert!(px[0] < 5 && px[(39 * 4) as usize] > 195);
    }
}
