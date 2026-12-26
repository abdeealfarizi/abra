pub const SIDE: f32 = 172.0;
pub const MAX: u8 = 60;
const OUTER: f32 = 80.0;

pub fn angle(dx: f32, dy: f32) -> f32 {
    if dx == 0.0 && dy == 0.0 {
        return 0.0;
    }
    dx.atan2(0.0 - dy).to_degrees().rem_euclid(360.0)
}

pub fn minutes_at(angle: f32) -> f32 {
    let m = angle.rem_euclid(360.0) / 6.0;
    if m < 0.5 {
        MAX as f32
    } else {
        m
    }
}

pub fn turned(raw: f32, from: f32, to: f32) -> f32 {
    raw + ((to - from + 180.0).rem_euclid(360.0) - 180.0) / 6.0
}

pub fn shown(raw: f32) -> u8 {
    raw.round().clamp(1.0, MAX as f32) as u8
}

pub fn lit(left_secs: u32) -> u8 {
    left_secs.div_ceil(60).min(MAX as u32) as u8
}

pub fn tick(i: u8) -> ((f32, f32), (f32, f32)) {
    let (sin, cos) = (i as f32 * 6.0).to_radians().sin_cos();
    let at = |r: f32| (SIDE / 2.0 + sin * r, SIDE / 2.0 - cos * r);
    (at(if i.is_multiple_of(5) { 68.0 } else { 72.0 }), at(OUTER))
}

pub fn face(secs: i64) -> String {
    let s = secs.max(0);
    format!("{}:{:02}", s / 60, s % 60)
}

pub fn paint(side: u32, lit: u8, hot: [u8; 3]) -> Vec<u8> {
    let mut out = vec![0u8; side as usize * side as usize * 4];
    let k = side as f32 / SIDE;
    let mark = |out: &mut [u8], i: u8, half: f32, color: [u8; 3], alpha: f32| {
        let ((ax, ay), (bx, by)) = tick(i);
        let (a, b) = ((ax * k, ay * k), (bx * k, by * k));
        let half = half * k;
        let reach = half + 1.0;
        let range = |p: f32, q: f32| ((p.min(q) - reach).floor().max(0.0) as u32, ((p.max(q) + reach).ceil().max(0.0) as u32).min(side));
        let ((x0, x1), (y0, y1)) = (range(a.0, b.0), range(a.1, b.1));
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = (dx * dx + dy * dy).max(1e-6);
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                let t = ((px * dx + py * dy) / long).clamp(0.0, 1.0);
                let away = (px - t * dx).hypot(py - t * dy);
                let cover = (half + 0.5 - away).clamp(0.0, 1.0) * alpha;
                if cover <= 0.0 {
                    continue;
                }
                let at = (y as usize * side as usize + x as usize) * 4;
                let Some(px) = out.get_mut(at..at + 4) else { continue };
                for (d, s) in px.iter_mut().zip([color[2], color[1], color[0], 255]) {
                    *d = (s as f32 * cover + *d as f32 * (1.0 - cover)).round() as u8;
                }
            }
        }
    };
    for i in 0..MAX {
        let (color, alpha) = if i < lit { (hot, 1.0) } else { ([255; 3], 0.2) };
        mark(&mut out, i, 1.5, color, alpha);
    }
    if lit > 0 {
        mark(&mut out, lit % MAX, 2.5, [255; 3], 1.0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_top_is_sixty_and_it_runs_clockwise() {
        assert_eq!([minutes_at(angle(0.0, -1.0)), minutes_at(angle(1.0, 0.0)), minutes_at(angle(0.0, 1.0)), minutes_at(angle(-1.0, 0.0))], [60.0, 15.0, 30.0, 45.0]);
        assert_eq!(angle(0.0, 0.0), 0.0);
    }

    #[test]
    fn dragging_past_the_top_stops_instead_of_jumping() {
        assert_eq!((shown(turned(59.0, 354.0, 6.0)), shown(turned(1.0, 6.0, 354.0))), (60, 1));
        assert_eq!(shown(turned(turned(59.0, 354.0, 6.0), 6.0, 348.0)), 58);
        assert_eq!(turned(20.0, 120.0, 150.0), 25.0);
    }

    #[test]
    fn marks_follow_the_time_left_and_a_long_timer_lights_them_all() {
        assert_eq!([lit(90 * 60), lit(25 * 60), lit(61), lit(1), lit(0)], [60, 25, 2, 1, 0]);
    }

    #[test]
    fn every_fifth_mark_is_longer() {
        assert_eq!(tick(0), ((86.0, 18.0), (86.0, 6.0)));
        let length = |i: u8| {
            let ((ax, ay), (bx, by)) = tick(i);
            ((ax - bx).powi(2) + (ay - by).powi(2)).sqrt()
        };
        assert!((length(5) - 12.0).abs() < 0.01 && (length(1) - 8.0).abs() < 0.01);
    }

    #[test]
    fn the_clock_counts_minutes_even_past_an_hour() {
        assert_eq!([face(25 * 60), face(245), face(90 * 60), face(180 * 60), face(-3)], ["25:00", "4:05", "90:00", "180:00", "0:00"]);
    }

    #[test]
    fn the_painted_dial_lights_the_marks_that_are_left() {
        let side = 344;
        let img = paint(side, 15, [255, 159, 10]);
        assert_eq!(img.len(), (side * side * 4) as usize);
        let at = |i: u8| {
            let ((ax, ay), (bx, by)) = tick(i);
            let (x, y) = ((ax + bx).round() as usize, (ay + by).round() as usize);
            let k = (y * side as usize + x) * 4;
            [img[k], img[k + 1], img[k + 2], img[k + 3]]
        };
        assert_eq!(at(7), [10, 159, 255, 255]);
        assert_eq!(at(15), [255, 255, 255, 255]);
        assert_eq!(at(30), [51, 51, 51, 51]);
        assert_eq!(img[((172 * 344 + 172) * 4) as usize + 3], 0);
        assert!(paint(0, 5, [0, 0, 0]).is_empty());
    }

    #[test]
    fn a_full_dial_keeps_its_head_at_the_top() {
        let img = paint(172, 60, [255, 159, 10]);
        assert_eq!(img[(12 * 172 + 86) * 4], 255);
    }
}
