const PASSES: usize = 3;

fn smear(line: &[f32], sums: &mut Vec<f32>, out: &mut [f32], whole: usize, part: f32) {
    sums.clear();
    sums.push(0.0);
    let mut total = 0.0;
    for v in line {
        total += v;
        sums.push(total);
    }
    let n = line.len();
    let scale = 1.0 / (2.0 * whole as f32 + 1.0 + 2.0 * part);
    let pick = |i: Option<usize>| i.and_then(|i| line.get(i)).copied().unwrap_or(0.0);
    for (i, o) in out.iter_mut().enumerate().take(n) {
        let body = sums[(i + whole + 1).min(n)] - sums[i.saturating_sub(whole)];
        *o = (body + part * (pick(i.checked_sub(whole + 1)) + pick(Some(i + whole + 1)))) * scale;
    }
}

pub fn soften(bgra: &[u8], w: u32, h: u32, radius: f32) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    if radius <= 0.0 || bgra.is_empty() || bgra.len() != w * h * 4 {
        return bgra.to_vec();
    }
    let half = ((4.0 * radius * radius + 1.0).sqrt() - 1.0) / 2.0;
    let (whole, part) = (half as usize, half.fract());
    let mut out = vec![0u8; bgra.len()];
    let mut plane = vec![0f32; w * h];
    let mut sums = Vec::with_capacity(w.max(h) + 1);
    let mut line = vec![0f32; w.max(h)];
    let mut soft = vec![0f32; w.max(h)];
    for channel in 0..4 {
        for (p, px) in plane.iter_mut().zip(bgra.as_chunks::<4>().0) {
            *p = px[channel] as f32;
        }
        for _ in 0..PASSES {
            for row in plane.chunks_exact_mut(w) {
                smear(row, &mut sums, &mut soft[..w], whole, part);
                row.copy_from_slice(&soft[..w]);
            }
            for x in 0..w {
                for (l, v) in line.iter_mut().zip(plane.iter().skip(x).step_by(w)) {
                    *l = *v;
                }
                smear(&line[..h], &mut sums, &mut soft[..h], whole, part);
                for (v, s) in plane.iter_mut().skip(x).step_by(w).zip(&soft) {
                    *v = *s;
                }
            }
        }
        for (px, p) in out.as_chunks_mut::<4>().0.iter_mut().zip(&plane) {
            px[channel] = p.round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot(n: usize) -> Vec<u8> {
        let mut v = vec![0u8; n * n * 4];
        let i = (n / 2 * n + n / 2) * 4;
        v[i..i + 4].copy_from_slice(&[255; 4]);
        v
    }

    fn alpha(v: &[u8]) -> f32 {
        v.iter().skip(3).step_by(4).map(|a| *a as f32).sum()
    }

    #[test]
    fn no_radius_or_a_wrong_size_changes_nothing() {
        assert_eq!(soften(&dot(9), 9, 9, 0.0), dot(9));
        assert_eq!(soften(&dot(9), 90, 90, 3.0), dot(9));
        assert!(soften(&[], 0, 0, 3.0).is_empty());
    }

    #[test]
    fn a_block_spreads_without_losing_ink() {
        let (n, mut v) = (31usize, vec![0u8; 31 * 31 * 4]);
        for y in 10..21 {
            for x in 10..21 {
                v[(y * n + x) * 4..(y * n + x) * 4 + 4].copy_from_slice(&[255; 4]);
            }
        }
        let s = soften(&v, 31, 31, 2.0);
        assert!((alpha(&s) / alpha(&v) - 1.0).abs() < 0.03);
        let at = |x: usize, y: usize| s[(y * n + x) * 4 + 3];
        assert!(at(8, 15) > 0 && at(10, 15) < 255 && at(15, 15) > 200);
        assert_eq!((at(8, 15), at(15, 8)), (at(22, 15), at(15, 22)));
    }

    #[test]
    fn a_wider_radius_is_softer() {
        let peak = |r: f32| soften(&dot(41), 41, 41, r).iter().copied().max().unwrap_or(0);
        assert!(peak(1.0) > peak(2.0) && peak(2.0) >= peak(4.0));
    }
}
