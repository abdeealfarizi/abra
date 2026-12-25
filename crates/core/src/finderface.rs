type Rgb = [f32; 3];

const CORNER: f32 = 0.225;
const LEFT: (Rgb, Rgb) = ([58.0, 178.0, 255.0], [8.0, 104.0, 238.0]);
const RIGHT: (Rgb, Rgb) = ([250.0, 253.0, 255.0], [198.0, 224.0, 250.0]);
const INK: Rgb = [14.0, 38.0, 84.0];
const EYES: [f32; 2] = [0.295, 0.705];
const EYE_Y: (f32, f32) = (0.315, 0.425);
const EYE_R: f32 = 0.027;
const MOUTH: (f32, f32, f32) = (0.5, 0.36, 0.385);
const MOUTH_FROM: f32 = 0.615;
const MOUTH_R: f32 = 0.0225;
const SWAY: f32 = 0.05;

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

fn seam(y: f32) -> f32 {
    0.5 + SWAY * (y * std::f32::consts::TAU * 0.75 + 0.5).sin()
}

fn eye(x: f32, y: f32) -> f32 {
    EYES.iter().map(|ex| (x - ex).hypot(y - y.clamp(EYE_Y.0, EYE_Y.1)) - EYE_R).fold(f32::MAX, f32::min)
}

fn mouth(x: f32, y: f32) -> f32 {
    let (cx, cy, r) = MOUTH;
    let (dx, dy) = (x - cx, y - cy);
    let low = MOUTH_FROM - cy;
    if dy >= low {
        return (dx.hypot(dy) - r).abs() - MOUTH_R;
    }
    let end = (r * r - low * low).max(0.0).sqrt();
    (dx.abs() - end).hypot(y - MOUTH_FROM) - MOUTH_R
}

pub fn render(n: u32) -> Vec<u8> {
    let side = n as f32;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for iy in 0..n {
        for ix in 0..n {
            let (x, y) = ((ix as f32 + 0.5) / side, (iy as f32 + 0.5) / side);
            let cover = |d: f32| (0.5 - d * side).clamp(0.0, 1.0);
            let (qx, qy) = ((x - 0.5).abs() - 0.5 + CORNER, (y - 0.5).abs() - 0.5 + CORNER);
            let sheet = cover(qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - CORNER);
            let blue = cover(x - seam(y));
            let c = mix(mix(RIGHT.0, RIGHT.1, y), mix(LEFT.0, LEFT.1, y), blue);
            let c = mix(c, INK, cover(eye(x, y).min(mouth(x, y))));
            out.extend([c[2] * sheet, c[1] * sheet, c[0] * sheet, 255.0 * sheet].map(|v| v.round() as u8));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(px: &[u8], n: usize, x: f32, y: f32) -> [u8; 4] {
        let i = ((y * n as f32) as usize * n + (x * n as f32) as usize) * 4;
        [px[i + 2], px[i + 1], px[i], px[i + 3]]
    }

    #[test]
    fn the_face_is_blue_on_the_left_and_pale_on_the_right() {
        let px = render(128);
        let (l, r) = (at(&px, 128, 0.12, 0.5), at(&px, 128, 0.88, 0.5));
        assert!(l[2] > 200 && l[0] < 80, "{l:?}");
        assert!(r[0] > 200 && r[2] > 230, "{r:?}");
        assert_eq!(at(&px, 128, 0.01, 0.01)[3], 0);
    }

    #[test]
    fn two_eyes_and_a_smile_are_dark() {
        let px = render(128);
        for (x, y) in [(0.295, 0.37), (0.705, 0.37), (0.5, 0.745)] {
            let c = at(&px, 128, x, y);
            assert!(c[0] < 40 && c[2] < 110, "{x},{y}: {c:?}");
        }
        assert!(crate::iconplate::is_rounded_square(&render(256), 256));
    }
}
