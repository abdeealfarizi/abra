#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

const LAG: f32 = 0.72;
pub const HANDOFF: f32 = 0.7;
const NECK: f32 = 1.55;

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn smoother(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn progress(i: usize, n: usize, tau: f32) -> f32 {
    let v = (i as f32 + 0.5) / n.max(1) as f32;
    ((tau * (1.0 + LAG) - LAG * (1.0 - v)) / 1.0).clamp(0.0, 1.0)
}

pub fn slice(i: usize, n: usize, tau: f32, win: Rect, icon: Rect) -> ((f32, f32), (f32, f32)) {
    let n = n.max(1);
    let sh = win.h / n as f32;
    let y_of = |j: usize| -> f32 {
        let down = smoother(progress(j, n, tau));
        lerp(win.y + j as f32 * sh, icon.y + j as f32 * icon.h / n as f32, down)
    };
    let s = progress(i, n, tau);
    let y = y_of(i);
    let y_next = if i + 1 < n { y_of(i + 1) } else { y + lerp(sh, icon.h / n as f32, smoother(s)) };
    let row_h = (y_next - y).max(0.0);
    let k = smooth(s * NECK);
    let width = lerp(win.w, icon.w, k).max(1.0);
    let cx = lerp(win.x + win.w / 2.0, icon.x + icon.w / 2.0, k);
    ((cx - width / 2.0, y), (width / win.w.max(1.0), ((row_h + 1.5) / sh.max(0.001)).max(0.001)))
}

pub fn edge(j: usize, n: usize, tau: f32, win: Rect, icon: Rect) -> (f32, f32, f32) {
    let n = n.max(1);
    let j = j.min(n);
    let v = j as f32 / n as f32;
    let p = (tau * (1.0 + LAG) - LAG * (1.0 - v)).clamp(0.0, 1.0);
    let y = lerp(win.y + v * win.h, icon.y + v * icon.h, smoother(p));
    let k = smooth(p * NECK);
    let width = lerp(win.w, icon.w, k).max(1.0);
    let cx = lerp(win.x + win.w / 2.0, icon.x + icon.w / 2.0, k);
    (cx - width / 2.0, cx + width / 2.0, y)
}

pub fn strip_matrix(top: (f32, f32, f32), bottom: (f32, f32, f32), w: f32, sh: f32) -> [f32; 16] {
    let (w, sh) = (w.max(1.0), sh.max(0.001));
    let w0 = (top.1 - top.0).max(0.5);
    let r = w0 / (bottom.1 - bottom.0).max(0.5);
    [
        w0 / w, 0.0, 0.0, 0.0,
        (r * bottom.0 - top.0) / sh, (r * bottom.2 - top.2) / sh, 0.0, (r - 1.0) / sh,
        0.0, 0.0, 1.0, 0.0,
        top.0, top.2, 0.0, 1.0,
    ]
}

pub fn tau_at(t: f32, restore: bool) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if restore {
        let r = 1.0 - (1.0 - t).powi(3);
        1.0 - smoother(r)
    } else {
        smooth(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIN: Rect = Rect { x: 200.0, y: 100.0, w: 800.0, h: 600.0 };
    const ICON: Rect = Rect { x: 900.0, y: 1000.0, w: 48.0, h: 48.0 };

    #[test]
    fn starts_as_the_window_and_ends_in_the_icon() {
        let n = 60;
        for i in [0, 30, 59] {
            let ((x, y), (sx, _)) = slice(i, n, 0.0, WIN, ICON);
            assert!((x - WIN.x).abs() < 0.01 && (y - (WIN.y + i as f32 * 10.0)).abs() < 0.01 && (sx - 1.0).abs() < 1e-4);
            let ((x, y), (sx, _)) = slice(i, n, 1.0, WIN, ICON);
            assert!((x - ICON.x).abs() < 0.01, "irisan {i} x={x}");
            assert!(y >= ICON.y - 0.01 && y <= ICON.y + ICON.h, "irisan {i} y={y}");
            assert!((sx - ICON.w / WIN.w).abs() < 1e-3);
        }
    }

    #[test]
    fn bottom_slices_lead_and_narrow_first_forming_a_funnel() {
        let n = 60;
        let tau = 0.45;
        let w_top = slice(0, n, tau, WIN, ICON).1 .0;
        let w_mid = slice(30, n, tau, WIN, ICON).1 .0;
        let w_bot = slice(59, n, tau, WIN, ICON).1 .0;
        assert!(w_top > w_mid && w_mid > w_bot, "corong: atas {w_top} > tengah {w_mid} > bawah {w_bot}");
        assert!(progress(59, n, tau) > progress(0, n, tau));
    }

    #[test]
    fn neighbouring_slices_change_smoothly() {
        let n = 80;
        for k in 0..=20 {
            let tau = k as f32 / 20.0;
            for i in 1..n {
                let a = slice(i - 1, n, tau, WIN, ICON).1 .0;
                let b = slice(i, n, tau, WIN, ICON).1 .0;
                assert!((a - b).abs() < 0.08, "lompatan lebar di tau={tau} irisan {i}: {a} → {b}");
            }
        }
    }

    #[test]
    fn slices_stay_joined_without_gaps() {
        let n = 60;
        for k in 0..=24 {
            let tau = k as f32 / 24.0;
            for i in 0..n - 1 {
                let ((_, y), (_, sy)) = slice(i, n, tau, WIN, ICON);
                let ((_, y2), _) = slice(i + 1, n, tau, WIN, ICON);
                let bottom = y + sy * (WIN.h / n as f32);
                assert!(bottom >= y2 - 0.01, "celah di tau={tau} irisan {i}: bawah {bottom} < atas berikutnya {y2}");
            }
        }
    }

    #[test]
    fn restore_is_already_the_full_window_at_handoff() {
        let n = 120;
        let tau = tau_at(HANDOFF, true);
        for i in 0..n {
            let ((x, y), (sx, sy)) = slice(i, n, tau, WIN, ICON);
            let y0 = WIN.y + i as f32 * WIN.h / n as f32;
            assert!((x - WIN.x).abs() < 0.5 && (y - y0).abs() < 0.5, "irisan {i} belum di tempat: x={x} y={y}");
            assert!((sx - 1.0).abs() < 1e-3 && sy >= 1.0, "irisan {i} belum penuh: sx={sx} sy={sy}");
        }
    }

    #[test]
    fn timing_curves_cover_the_full_range() {
        assert_eq!(tau_at(0.0, false), 0.0);
        assert!((tau_at(1.0, false) - 1.0).abs() < 1e-6);
        assert!((tau_at(0.0, true) - 1.0).abs() < 1e-6);
        assert!(tau_at(1.0, true).abs() < 1e-6);
        assert!(tau_at(0.35, true) < 0.5);
    }

    fn apply(m: &[f32; 16], u: f32, v: f32) -> (f32, f32) {
        let x = u * m[0] + v * m[4] + m[12];
        let y = u * m[1] + v * m[5] + m[13];
        let w = u * m[3] + v * m[7] + m[15];
        (x / w, y / w)
    }

    fn close(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5
    }

    #[test]
    fn strips_are_trapezoids_that_meet_edge_to_edge() {
        let n = 120;
        let sh = WIN.h / n as f32;
        for restore in [false, true] {
            for k in 0..=40 {
                let tau = tau_at(k as f32 / 40.0, restore);
                for i in 0..n {
                    let (a, b) = (edge(i, n, tau, WIN, ICON), edge(i + 1, n, tau, WIN, ICON));
                    let m = strip_matrix(a, b, WIN.w, sh);
                    assert!(close(apply(&m, 0.0, 0.0), (a.0, a.2)) && close(apply(&m, WIN.w, 0.0), (a.1, a.2)), "atas irisan {i} tau={tau}");
                    assert!(close(apply(&m, 0.0, sh), (b.0, b.2)) && close(apply(&m, WIN.w, sh), (b.1, b.2)), "bawah irisan {i} tau={tau}");
                    if i + 1 < n {
                        let next = strip_matrix(b, edge(i + 2, n, tau, WIN, ICON), WIN.w, sh);
                        assert!(close(apply(&m, 0.0, sh), apply(&next, 0.0, 0.0)) && close(apply(&m, WIN.w, sh), apply(&next, WIN.w, 0.0)), "tangga di irisan {i} tau={tau}");
                    }
                    let (l, mid, r) = (apply(&m, 0.0, 0.0), apply(&m, 0.0, sh / 2.0), apply(&m, 0.0, sh));
                    let cross = (mid.0 - l.0) * (r.1 - l.1) - (mid.1 - l.1) * (r.0 - l.0);
                    let len = ((r.0 - l.0).powi(2) + (r.1 - l.1).powi(2)).sqrt().max(1e-3);
                    assert!((cross / len).abs() < 0.5, "tepi kiri irisan {i} tidak lurus tau={tau}");
                }
            }
        }
    }

    #[test]
    fn edges_start_as_the_window_and_end_in_the_icon() {
        let n = 60;
        for j in [0, 30, 60] {
            let (l, r, y) = edge(j, n, 0.0, WIN, ICON);
            assert!((l - WIN.x).abs() < 0.01 && (r - WIN.x - WIN.w).abs() < 0.01 && (y - WIN.y - j as f32 * 10.0).abs() < 0.01);
            let (l, r, y) = edge(j, n, 1.0, WIN, ICON);
            assert!((l - ICON.x).abs() < 0.01 && (r - ICON.x - ICON.w).abs() < 0.01 && y >= ICON.y - 0.01 && y <= ICON.y + ICON.h + 0.01);
        }
    }
}
