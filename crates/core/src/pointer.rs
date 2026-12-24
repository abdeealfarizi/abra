pub const BOX: f32 = 32.0;
pub const SPIN_FRAMES: u32 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointer {
    Arrow,
    Text,
    Hand,
    Cross,
    Horizontal,
    Vertical,
    DiagonalDown,
    DiagonalUp,
    Move,
    Forbidden,
    Help,
    Busy,
}

type V = (f32, f32);

const ARROW: [V; 7] = [(4.6, 3.4), (4.6, 19.6), (8.4, 16.2), (10.9, 21.9), (13.2, 20.9), (10.8, 15.3), (15.9, 14.8)];

impl Pointer {
    pub const ALL: [Pointer; 12] = [
        Pointer::Arrow,
        Pointer::Text,
        Pointer::Hand,
        Pointer::Cross,
        Pointer::Horizontal,
        Pointer::Vertical,
        Pointer::DiagonalDown,
        Pointer::DiagonalUp,
        Pointer::Move,
        Pointer::Forbidden,
        Pointer::Help,
        Pointer::Busy,
    ];

    pub fn hotspot(self, size: u32) -> (u32, u32) {
        let (x, y) = match self {
            Pointer::Arrow | Pointer::Forbidden | Pointer::Help => (4.0, 2.6),
            Pointer::Hand => (12.2, 4.4),
            _ => (16.0, 16.0),
        };
        let k = size as f32 / BOX;
        ((x * k).round() as u32, (y * k).round() as u32)
    }
}

fn segment(p: V, a: V, b: V) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
    ((p.0 - a.0 - t * dx).powi(2) + (p.1 - a.1 - t * dy).powi(2)).sqrt()
}

fn polygon(p: V, pts: &[V]) -> f32 {
    let mut d = f32::MAX;
    let mut inside = false;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        d = d.min(segment(p, a, b));
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    if inside { -d } else { d }
}

fn slab(p: V, c: V, half: V, r: f32) -> f32 {
    let (qx, qy) = ((p.0 - c.0).abs() - half.0 + r, (p.1 - c.1).abs() - half.1 + r);
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r
}

fn turn(p: V, degrees: f32) -> V {
    let (s, c) = degrees.to_radians().sin_cos();
    let (x, y) = (p.0 - 16.0, p.1 - 16.0);
    (16.0 + x * c + y * s, 16.0 - x * s + y * c)
}

fn arrow(p: V) -> f32 {
    polygon(p, &ARROW) - 0.45
}

fn double(p: V) -> f32 {
    let head = |s: f32| polygon(p, &[(16.0 + s * 9.4, 16.0), (16.0 + s * 5.0, 12.3), (16.0 + s * 5.0, 19.7)]) - 0.4;
    slab(p, (16.0, 16.0), (5.6, 1.0), 0.2).min(head(1.0)).min(head(-1.0))
}

fn hand(p: V) -> f32 {
    let fingers = [
        ((12.2, 6.3), (12.2, 18.0), 1.85),
        ((15.7, 12.6), (15.7, 18.0), 1.8),
        ((19.1, 13.3), (19.1, 18.5), 1.75),
        ((22.3, 14.7), (22.3, 19.5), 1.6),
        ((7.7, 16.4), (11.6, 21.2), 1.8),
    ];
    let palm = slab(p, (17.1, 20.6), (6.8, 5.0), 3.4).min(slab(p, (16.9, 24.6), (5.2, 3.2), 1.6));
    fingers.iter().map(|f| segment(p, f.0, f.1) - f.2).fold(palm, f32::min)
}

fn ring(p: V, c: V, r: f32, half: f32) -> f32 {
    ((((p.0 - c.0).powi(2) + (p.1 - c.1).powi(2)).sqrt()) - r).abs() - half
}

fn body(kind: Pointer, p: V) -> f32 {
    match kind {
        Pointer::Arrow | Pointer::Forbidden | Pointer::Help => arrow(p),
        Pointer::Text => {
            let y = (p.1 - 16.0).abs();
            let bow = (((p.0 - 16.0).abs() - 0.2) * 0.42).clamp(0.0, 1.1);
            slab(p, (16.0, 16.0), (0.62, 7.2), 0.2).min(slab((p.0, 16.0 + y - bow), (16.0, 23.2), (2.7, 0.6), 0.5))
        }
        Pointer::Hand => hand(p),
        Pointer::Cross => slab(p, (16.0, 16.0), (8.0, 0.55), 0.1).min(slab(p, (16.0, 16.0), (0.55, 8.0), 0.1)),
        Pointer::Horizontal => double(p),
        Pointer::Vertical => double(turn(p, 90.0)),
        Pointer::DiagonalDown => double(turn(p, 45.0)),
        Pointer::DiagonalUp => double(turn(p, -45.0)),
        Pointer::Move => double(p).min(double(turn(p, 90.0))),
        Pointer::Busy => ((p.0 - 16.0).powi(2) + (p.1 - 16.0).powi(2)).sqrt() - 8.6,
    }
}

fn over(dst: &mut [f32; 4], rgb: [f32; 3], a: f32) {
    let a = a.clamp(0.0, 1.0);
    for k in 0..3 {
        dst[k] = rgb[k] * a + dst[k] * (1.0 - a);
    }
    dst[3] = a + dst[3] * (1.0 - a);
}

fn wheel(p: V, phase: f32) -> [f32; 3] {
    let (x, y) = (p.0 - 16.0, p.1 - 16.0);
    let r = (x * x + y * y).sqrt() / 8.6;
    let hue = (y.atan2(x) / std::f32::consts::TAU + phase + r * 0.16).rem_euclid(1.0) * 6.0;
    let channel = |shift: f32| {
        let k = (hue + shift).rem_euclid(6.0);
        k.min(4.0 - k).clamp(0.0, 1.0)
    };
    let c = [channel(2.0), channel(0.0), channel(4.0)];
    let light = 0.16 + 0.12 * (1.0 - r);
    c.map(|v| (light + v * (0.98 - light)) * 255.0)
}

fn paint(kind: Pointer, p: V, soft: f32, phase: f32) -> [f32; 4] {
    let mut c = [0.0f32; 4];
    let cover = |d: f32| (0.5 - d / soft).clamp(0.0, 1.0);
    let (white, black) = ([255.0; 3], [12.0; 3]);
    let edge = match kind {
        Pointer::Text => 0.75,
        Pointer::Cross => 0.7,
        Pointer::Move => 1.9,
        _ => 1.25,
    };
    let d = body(kind, p);
    if kind == Pointer::Busy {
        let shade = body(kind, (p.0, p.1 - 0.9));
        over(&mut c, [0.0; 3], 0.24 * (1.0 - (shade / 2.4).clamp(0.0, 1.0)));
        over(&mut c, wheel(p, phase), cover(d));
        return c;
    }
    let shade = body(kind, (p.0 - 0.2, p.1 - 1.1)) - edge;
    over(&mut c, [0.0; 3], 0.3 * (1.0 - (shade / 2.6).clamp(0.0, 1.0)).powi(2));
    if kind == Pointer::Hand {
        over(&mut c, black, cover(d - 1.05));
        over(&mut c, white, cover(d));
        for x in [13.95, 17.4, 20.75] {
            over(&mut c, black, cover(segment(p, (x, 13.4 + (x - 13.95) * 0.16), (x, 18.2)) - 0.42));
        }
        return c;
    }
    over(&mut c, white, cover(d - edge));
    over(&mut c, black, cover(d));
    let at = (20.6, 21.6);
    let disc = ((p.0 - at.0).powi(2) + (p.1 - at.1).powi(2)).sqrt();
    if kind == Pointer::Forbidden {
        let mark = ring(p, at, 4.5, 0.8).min(segment(p, (at.0 - 3.2, at.1 - 3.2), (at.0 + 3.2, at.1 + 3.2)) - 0.8);
        over(&mut c, white, cover(disc - 6.2));
        over(&mut c, [110.0, 110.0, 116.0], cover(mark));
    }
    if kind == Pointer::Help {
        over(&mut c, white, cover(disc - 6.2));
        over(&mut c, [10.0, 122.0, 255.0], cover(disc - 5.3));
        let top = (at.0, at.1 - 1.2);
        let bend = if p.1 < top.1 || p.0 > top.0 { ring(p, top, 1.75, 0.55) } else { f32::MAX };
        let stem = segment(p, (at.0, at.1 + 0.55), (at.0, at.1 + 1.3)) - 0.55;
        let dot = segment(p, (at.0, at.1 + 3.0), (at.0, at.1 + 3.01)) - 0.72;
        over(&mut c, white, cover(bend.min(stem).min(dot)));
    }
    c
}

pub fn draw(kind: Pointer, size: u32, phase: f32) -> Vec<u8> {
    const SS: u32 = 3;
    let k = BOX / size as f32;
    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let mut sum = [0.0f32; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    let at = ((x as f32 + (sx as f32 + 0.5) / SS as f32) * k, (y as f32 + (sy as f32 + 0.5) / SS as f32) * k);
                    let c = paint(kind, at, k / SS as f32, phase);
                    for i in 0..4 {
                        sum[i] += c[i];
                    }
                }
            }
            let n = (SS * SS) as f32;
            let a = sum[3] / n;
            let i = ((y * size + x) * 4) as usize;
            if a > 0.002 {
                for (o, s) in [(0, 2), (1, 1), (2, 0)] {
                    out[i + o] = (sum[s] / n / a).round().clamp(0.0, 255.0) as u8;
                }
                out[i + 3] = (a * 255.0).round() as u8;
            }
        }
    }
    out
}

fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = id.to_vec();
    v.extend_from_slice(&(body.len() as u32).to_le_bytes());
    v.extend_from_slice(body);
    if body.len() % 2 == 1 {
        v.push(0);
    }
    v
}

pub fn cur_file(size: u32, hot: (u32, u32), bgra: &[u8]) -> Vec<u8> {
    let row = (size.div_ceil(32) * 4) as usize;
    let mask = row * size as usize;
    let image = 40 + bgra.len() + mask;
    let side = if size >= 256 { 0 } else { size as u8 };
    let mut v = Vec::with_capacity(22 + image);
    for w in [0u16, 2, 1] {
        v.extend_from_slice(&w.to_le_bytes());
    }
    v.extend_from_slice(&[side, side, 0, 0]);
    v.extend_from_slice(&(hot.0 as u16).to_le_bytes());
    v.extend_from_slice(&(hot.1 as u16).to_le_bytes());
    v.extend_from_slice(&(image as u32).to_le_bytes());
    v.extend_from_slice(&22u32.to_le_bytes());
    v.extend_from_slice(&40u32.to_le_bytes());
    v.extend_from_slice(&size.to_le_bytes());
    v.extend_from_slice(&(size * 2).to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&32u16.to_le_bytes());
    v.extend_from_slice(&[0; 24]);
    for line in bgra.chunks_exact((size * 4) as usize).rev() {
        v.extend_from_slice(line);
    }
    v.extend(std::iter::repeat_n(0u8, mask));
    v
}

pub fn spinner(size: u32) -> Vec<u8> {
    let hot = Pointer::Busy.hotspot(size);
    let mut frames = b"fram".to_vec();
    for f in 0..SPIN_FRAMES {
        let px = draw(Pointer::Busy, size, -(f as f32) / SPIN_FRAMES as f32);
        frames.extend(chunk(b"icon", &cur_file(size, hot, &px)));
    }
    let head: Vec<u8> = [36u32, SPIN_FRAMES, SPIN_FRAMES, 0, 0, 0, 0, 3, 1].iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut body = b"ACON".to_vec();
    body.extend(chunk(b"anih", &head));
    body.extend(chunk(b"LIST", &frames));
    chunk(b"RIFF", &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotspots_sit_on_ink_or_in_the_middle() {
        for size in [32u32, 40, 48, 64] {
            for k in Pointer::ALL {
                let (x, y) = k.hotspot(size);
                assert!(x < size && y < size);
                let px = draw(k, size, 0.0);
                let near = (-2i32..=2).flat_map(|dy| (-2i32..=2).map(move |dx| (dx, dy))).any(|(dx, dy)| {
                    let (cx, cy) = ((x as i32 + dx).clamp(0, size as i32 - 1), (y as i32 + dy).clamp(0, size as i32 - 1));
                    px[((cy as u32 * size + cx as u32) * 4 + 3) as usize] > 120
                });
                assert!(near, "{k:?} di {size}px: titik klik jauh dari gambar");
            }
        }
    }

    #[test]
    fn arrow_is_black_inside_a_white_edge() {
        let px = draw(Pointer::Arrow, 64, 0.0);
        let at = |x: u32, y: u32| &px[((y * 64 + x) * 4) as usize..][..4];
        assert!(at(13, 20)[0] < 40 && at(13, 20)[3] == 255);
        assert!(px.chunks(4).any(|p| p[0] > 240 && p[3] > 240));
        assert_eq!(at(60, 60)[3], 0);
    }

    #[test]
    fn drawings_never_touch_the_border() {
        for k in Pointer::ALL {
            let px = draw(k, 32, 0.0);
            for i in 0..32u32 {
                for (x, y) in [(i, 0), (i, 31), (0, i), (31, i)] {
                    assert!(px[((y * 32 + x) * 4 + 3) as usize] < 90, "{k:?} terpotong di ({x},{y})");
                }
            }
        }
    }

    #[test]
    fn spinner_is_a_valid_animated_file() {
        let v = spinner(32);
        assert_eq!(&v[0..4], b"RIFF");
        assert_eq!(&v[8..12], b"ACON");
        assert_eq!(u32::from_le_bytes([v[4], v[5], v[6], v[7]]) as usize + 8, v.len());
        assert_eq!(v.windows(4).filter(|w| w == b"icon").count(), SPIN_FRAMES as usize);
    }
}
