#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mood {
    Cheerful,
    Busy,
    Chill,
}

type P = (f32, f32);
type Rgba = [u8; 4];

fn len(a: P, b: P) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

fn circle(p: P, c: P, r: f32) -> f32 {
    len(p, c) - r
}

fn ellipse(p: P, c: P, rx: f32, ry: f32) -> f32 {
    let dx = (p.0 - c.0) / rx;
    let dy = (p.1 - c.1) / ry;
    ((dx * dx + dy * dy).sqrt() - 1.0) * rx.min(ry)
}

fn capsule(p: P, a: P, b: P, r: f32) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 <= 1e-6 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0) };
    len(p, (a.0 + t * dx, a.1 + t * dy)) - r
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

fn blend(dst: &mut [f32; 4], src: Rgba) {
    let sa = src[3] as f32 / 255.0;
    let inv = 1.0 - sa;
    dst[0] = src[0] as f32 * sa + dst[0] * inv;
    dst[1] = src[1] as f32 * sa + dst[1] * inv;
    dst[2] = src[2] as f32 * sa + dst[2] * inv;
    dst[3] = sa + dst[3] * inv;
}

fn head_sdf(p: P) -> f32 {
    // Classic potato/chubby-cheek chibi silhouette inspired by Shin
    let dome = ellipse(p, (0.47, 0.43), 0.26, 0.24);
    let cheek = circle(p, (0.65, 0.54), 0.155);
    let chin = ellipse(p, (0.48, 0.57), 0.23, 0.135);
    smin(smin(dome, cheek, 0.08), chin, 0.06)
}

fn sample_shin(p: P, mood: Mood) -> [f32; 4] {
    let mut c = [0.0f32; 4];

    const HALO_BG: Rgba = [255, 224, 238, 255];
    const HALO_RIM: Rgba = [255, 138, 184, 240];
    const INK: Rgba = [36, 23, 32, 255];
    const HAIR: Rgba = [32, 24, 34, 255];
    const SKIN: Rgba = [255, 224, 194, 255];
    const BLUSH: Rgba = [255, 122, 168, 150];
    const SHIRT: Rgba = [255, 71, 126, 255];
    const COLLAR: Rgba = [255, 212, 102, 255];
    const MOUTH: Rgba = [235, 68, 112, 255];
    const WHITE: Rgba = [255, 255, 255, 255];
    const SPARKLE: Rgba = [255, 206, 86, 255];

    // 1. Soft sakura circular badge backdrop
    let badge = circle(p, (0.50, 0.52), 0.45);
    if badge <= 0.0 {
        blend(&mut c, HALO_BG);
        if badge > -0.028 {
            blend(&mut c, HALO_RIM);
        }

        // 2. Iconic coral-red shirt + yellow collar accent at bottom of badge
        let torso = ellipse(p, (0.49, 0.87), 0.28, 0.21);
        if torso <= 0.0 {
            blend(&mut c, SHIRT);
            if torso > -0.024 {
                blend(&mut c, INK);
            }
            if ellipse(p, (0.49, 0.72), 0.13, 0.06) <= 0.0 {
                blend(&mut c, COLLAR);
            }
        }
    }

    // 3. Left ear
    let ear = circle(p, (0.21, 0.49), 0.082);
    if ear <= 0.024 {
        blend(&mut c, if ear <= 0.0 { SKIN } else { INK });
        if circle(p, (0.215, 0.495), 0.032) <= 0.0 {
            blend(&mut c, [238, 178, 150, 140]);
        }
    }

    // 4. Chubby-cheeked chibi head with ink outline
    let head = head_sdf(p);
    if head <= 0.026 {
        blend(&mut c, if head <= 0.0 { SKIN } else { INK });
    }

    // 5. Short black buzz hair cap + sideburn tuft
    if head <= 0.022 {
        let hairline = 0.305 + 0.045 * ((p.0 - 0.47) * 3.8).powi(2) - if p.0 < 0.34 { (0.34 - p.0) * 0.42 } else { 0.0 };
        let sideburn = capsule(p, (0.24, 0.36), (0.26, 0.46), 0.032) <= 0.0;
        let top_cap = p.1 < hairline && p.0 < 0.72;
        if top_cap || sideburn {
            blend(&mut c, HAIR);
        }
    }

    // 6. Rosy kawaii pink blush on both cheeks
    if head <= -0.01 {
        if ellipse(p, (0.33, 0.56), 0.068, 0.038) <= 0.0 || ellipse(p, (0.64, 0.56), 0.078, 0.044) <= 0.0 {
            blend(&mut c, BLUSH);
        }
    }

    // 7. Signature thick caterpillar eyebrows!
    let (lb, rb) = match mood {
        Mood::Cheerful => (
            capsule(p, (0.32, 0.36), (0.43, 0.33), 0.038),
            capsule(p, (0.53, 0.33), (0.64, 0.36), 0.038),
        ),
        Mood::Busy => (
            capsule(p, (0.32, 0.33), (0.44, 0.37), 0.039),
            capsule(p, (0.52, 0.37), (0.64, 0.33), 0.039),
        ),
        Mood::Chill => (
            capsule(p, (0.32, 0.34), (0.43, 0.32), 0.036),
            capsule(p, (0.53, 0.32), (0.64, 0.34), 0.036),
        ),
    };
    if lb <= 0.0 || rb <= 0.0 {
        blend(&mut c, INK);
    }

    // 8. Eyes
    match mood {
        Mood::Chill => {
            // Happy smiling crescent eyes (^ ^)
            let le = (circle(p, (0.39, 0.495), 0.055).abs() - 0.015 <= 0.0) && p.1 < 0.49;
            let re = (circle(p, (0.58, 0.495), 0.055).abs() - 0.015 <= 0.0) && p.1 < 0.49;
            if le || re {
                blend(&mut c, INK);
            }
        }
        Mood::Cheerful | Mood::Busy => {
            let le = circle(p, (0.39, 0.465), 0.054);
            let re = circle(p, (0.58, 0.465), 0.054);
            if le <= 0.0 || re <= 0.0 {
                blend(&mut c, INK);
                if circle(p, (0.375, 0.448), 0.020) <= 0.0 || circle(p, (0.565, 0.448), 0.020) <= 0.0 {
                    blend(&mut c, WHITE);
                }
            }
        }
    }

    // 9. Mouth
    match mood {
        Mood::Cheerful => {
            let m = ellipse(p, (0.50, 0.605), 0.045, 0.038);
            if m <= 0.012 {
                blend(&mut c, if m <= 0.0 { MOUTH } else { INK });
            }
        }
        Mood::Busy => {
            if capsule(p, (0.46, 0.605), (0.54, 0.598), 0.015) <= 0.0 {
                blend(&mut c, INK);
            }
        }
        Mood::Chill => {
            let grin = ellipse(p, (0.50, 0.595), 0.068, 0.042);
            if grin <= 0.012 && p.1 >= 0.585 {
                blend(&mut c, if grin <= 0.0 { MOUTH } else { INK });
            }
        }
    }

    // 10. Kawaii floating 4-point sparkle star at top-right
    let sp = (p.0 - 0.84, p.1 - 0.17);
    let star = (sp.0.abs().powf(0.6) + sp.1.abs().powf(0.6)) <= 0.22;
    if star {
        blend(&mut c, SPARKLE);
    }

    c
}

pub fn render_shin(px: u32, mood: Mood) -> Vec<u8> {
    let n = px.max(12);
    let mut out = vec![0u8; (n * n * 4) as usize];
    const SS: u32 = 4;
    let inv = 1.0 / (SS * SS) as f32;
    for y in 0..n {
        for x in 0..n {
            let mut acc = [0.0f32; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    let fx = (x as f32 + (sx as f32 + 0.5) / SS as f32) / n as f32;
                    let fy = (y as f32 + (sy as f32 + 0.5) / SS as f32) / n as f32;
                    let s = sample_shin((fx, fy), mood);
                    for k in 0..4 {
                        acc[k] += s[k];
                    }
                }
            }
            let a = (acc[3] * inv).clamp(0.0, 1.0);
            let i = ((y * n + x) * 4) as usize;
            // Premultiplied BGRA for Windows.UI.Composition
            let r = (acc[0] * inv).clamp(0.0, 255.0).round() as u8;
            let g = (acc[1] * inv).clamp(0.0, 255.0).round() as u8;
            let b = (acc[2] * inv).clamp(0.0, 255.0).round() as u8;
            let au = (a * 255.0).round().clamp(0.0, 255.0) as u8;
            out[i] = b.min(au);
            out[i + 1] = g.min(au);
            out[i + 2] = r.min(au);
            out[i + 3] = au;
        }
    }
    out
}

pub fn render_sakura(px: u32, rgb: [u8; 3]) -> Vec<u8> {
    let n = px.max(10);
    let mut out = vec![0u8; (n * n * 4) as usize];
    const SS: u32 = 3;
    let n2 = (SS * SS) as f32;
    for y in 0..n {
        for x in 0..n {
            let mut hit = 0u32;
            for sy in 0..SS {
                for sx in 0..SS {
                    let fx = (x as f32 + (sx as f32 + 0.5) / SS as f32) / n as f32 - 0.5;
                    let fy = (y as f32 + (sy as f32 + 0.5) / SS as f32) / n as f32 - 0.5;
                    let r = (fx * fx + fy * fy).sqrt();
                    let a = fy.atan2(fx);
                    // 5-petal sakura blossom with delicate notched tips
                    let wave = (5.0 * a).cos();
                    let notch = (10.0 * a).cos().max(0.0) * 0.04;
                    let petal_r = 0.29 + 0.16 * wave - notch;
                    if r <= petal_r && r >= 0.06 {
                        hit += 1;
                    }
                }
            }
            if hit == 0 {
                continue;
            }
            let a = (hit as f32 / n2 * 255.0).round() as u32;
            let i = ((y * n + x) * 4) as usize;
            out[i] = (rgb[2] as u32 * a / 255) as u8;
            out[i + 1] = (rgb[1] as u32 * a / 255) as u8;
            out[i + 2] = (rgb[0] as u32 * a / 255) as u8;
            out[i + 3] = a as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shin_renders_premultiplied_and_differs_by_mood() {
        let a = render_shin(48, Mood::Cheerful);
        let b = render_shin(48, Mood::Busy);
        let c = render_shin(48, Mood::Chill);
        assert_ne!(a, b);
        assert_ne!(a, c);
        for buf in [&a, &b, &c] {
            let opaque = buf.chunks_exact(4).filter(|p| p[3] > 200).count();
            assert!(opaque > 600, "mascot badge should be filled: {opaque}");
            for p in buf.chunks_exact(4) {
                assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3], "must be premultiplied BGRA");
            }
        }
    }

    #[test]
    fn sakura_blossom_is_premultiplied_and_centered() {
        let s = render_sakura(32, [255, 110, 165]);
        let filled = s.chunks_exact(4).filter(|p| p[3] > 128).count();
        assert!(filled > 150 && filled < 32 * 32 * 3 / 4);
        assert_eq!(s[((16 * 32 + 16) * 4 + 3) as usize], 0, "center pistil cutout");
    }
}
