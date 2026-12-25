pub const HEIGHT: f32 = 10.2;
pub const HALF: f32 = 13.5;
pub const INDENT: f32 = 27.0;
pub const GAP: f32 = 2.7;

const TIP: f32 = 6.0;
const SLOPE: f32 = 50.0;
const BITS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Line(f32, f32),
    Curve([f32; 6]),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub start: (f32, f32),
    pub steps: Vec<Step>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub w: f32,
    pub h: f32,
    pub radius: f32,
    pub beak: f32,
    pub scale: f32,
}

pub fn head(scale: f32) -> f32 {
    (HEIGHT * scale).round()
}

pub fn place(anchor: f32, left: f32, width: f32, radius: f32, scale: f32) -> Option<f32> {
    let at = anchor - left;
    let room = radius + HALF * scale;
    (at >= room && at <= width - room).then_some(at)
}

impl Shape {
    fn foot(&self) -> f32 {
        let (s, c) = SLOPE.to_radians().sin_cos();
        (HALF * self.scale * s - head(self.scale) * c) / (1.0 - c) - TIP * self.scale
    }

    pub fn outline(&self, inset: f32) -> Outline {
        let (k, i) = (self.scale, inset);
        let top = head(k);
        let slope = SLOPE.to_radians();
        let (l, r, b) = (i, self.w - i, self.h - i);
        let corner = (self.radius - i).max(0.0);
        let near = self.radius;
        let (foot, tip) = (self.foot() + i, (TIP * k - i).max(0.0));
        let lift = top - self.foot();
        let mut pen = Pen { steps: Vec::new() };
        let quarter = std::f32::consts::FRAC_PI_2;
        pen.steps.push(Step::Line(self.beak - HALF * k, top + i));
        pen.arc((self.beak - HALF * k, lift), foot, quarter, quarter - slope);
        pen.arc((self.beak, TIP * k), tip, -quarter - slope, -quarter + slope);
        pen.arc((self.beak + HALF * k, lift), foot, quarter + slope, quarter);
        pen.steps.push(Step::Line(self.w - near, top + i));
        pen.arc((self.w - near, top + near), corner, -quarter, 0.0);
        pen.steps.push(Step::Line(r, self.h - near));
        pen.arc((self.w - near, self.h - near), corner, 0.0, quarter);
        pen.steps.push(Step::Line(near, b));
        pen.arc((near, self.h - near), corner, quarter, 2.0 * quarter);
        pen.steps.push(Step::Line(l, top + near));
        pen.arc((near, top + near), corner, 2.0 * quarter, 3.0 * quarter);
        Outline { start: (near, top + i), steps: pen.steps }
    }
}

struct Pen {
    steps: Vec<Step>,
}

impl Pen {
    fn arc(&mut self, (cx, cy): (f32, f32), r: f32, from: f32, to: f32) {
        let pull = 4.0 / 3.0 * ((to - from) / 4.0).tan() * r;
        let ((s0, c0), (s1, c1)) = (from.sin_cos(), to.sin_cos());
        let (a, b) = ((cx + r * c0, cy + r * s0), (cx + r * c1, cy + r * s1));
        self.steps.push(Step::Line(a.0, a.1));
        self.steps.push(Step::Curve([a.0 - pull * s0, a.1 + pull * c0, b.0 + pull * s1, b.1 - pull * c1, b.0, b.1]));
    }
}

impl Outline {
    pub fn curves(&self) -> Vec<[f32; 6]> {
        let mut at = self.start;
        self.steps
            .iter()
            .map(|step| {
                let c = match *step {
                    Step::Line(x, y) => [at.0, at.1, x, y, x, y],
                    Step::Curve(c) => c,
                };
                at = (c[4], c[5]);
                c
            })
            .collect()
    }

    pub fn points(&self) -> Vec<(f32, f32)> {
        let mut out = vec![self.start];
        let mut at = self.start;
        for step in &self.steps {
            match *step {
                Step::Line(x, y) => {
                    at = (x, y);
                    out.push(at);
                }
                Step::Curve([x1, y1, x2, y2, x3, y3]) => {
                    for n in 1..=BITS {
                        let t = n as f32 / BITS as f32;
                        let u = 1.0 - t;
                        let mix = |p0: f32, p1: f32, p2: f32, p3: f32| u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3;
                        out.push((mix(at.0, x1, x2, x3), mix(at.1, y1, y2, y3)));
                    }
                    at = (x3, y3);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tahoe() -> Shape {
        Shape { w: 398.0, h: 360.0, radius: 26.0, beak: 54.0, scale: 2.0 }
    }

    fn half_width(o: &Outline, y: f32) -> f32 {
        let p = o.points();
        let mut best = f32::MAX;
        for k in 0..p.len() {
            let ((x0, y0), (x1, y1)) = (p[k], p[(k + 1) % p.len()]);
            if (y0 - y) * (y1 - y) <= 0.0 && y0 != y1 {
                let x = x0 + (x1 - x0) * (y - y0) / (y1 - y0);
                if x > 54.0 {
                    best = best.min(x - 54.0);
                }
            }
        }
        best
    }

    #[test]
    fn the_beak_matches_the_tahoe_photo() {
        let o = tahoe().outline(0.0);
        for (down, half) in [(1.6, 6.0), (7.6, 11.0), (13.6, 16.0), (17.6, 21.0)] {
            let got = half_width(&o, down);
            assert!((got - half).abs() < 1.6, "{down}: {got} vs {half}");
        }
        let top = o.points().iter().map(|p| p.1).fold(f32::MAX, f32::min);
        assert!(top.abs() < 0.01, "{top}");
    }

    #[test]
    fn the_outline_is_one_closed_smooth_line_inside_its_box() {
        for inset in [0.0, 0.5] {
            let p = tahoe().outline(inset).points();
            assert!(p.len() > 60);
            assert!(p.iter().all(|(x, y)| (inset - 0.01..=398.0 - inset + 0.01).contains(x) && (inset - 0.01..=360.0 - inset + 0.01).contains(y)));
            let (a, b) = (p[0], p[p.len() - 1]);
            assert!((a.0 - b.0).hypot(a.1 - b.1) < 0.01, "{a:?} {b:?}");
            let turns = (1..p.len() - 1).filter_map(|k| {
                let (u, v) = ((p[k].0 - p[k - 1].0, p[k].1 - p[k - 1].1), (p[k + 1].0 - p[k].0, p[k + 1].1 - p[k].1));
                let (lu, lv) = (u.0.hypot(u.1), v.0.hypot(v.1));
                (lu > 0.01 && lv > 0.01).then(|| ((u.0 * v.0 + u.1 * v.1) / lu / lv).clamp(-1.0, 1.0).acos().to_degrees())
            });
            for t in turns {
                assert!(t < 16.0, "patah {t}");
            }
        }
    }

    #[test]
    fn the_inner_line_keeps_the_same_distance_everywhere() {
        let (outer, inner) = (tahoe().outline(0.0).points(), tahoe().outline(1.0).points());
        for q in &inner {
            let near = (0..outer.len() - 1).map(|k| gap(*q, outer[k], outer[k + 1])).fold(f32::MAX, f32::min);
            assert!((near - 1.0).abs() < 0.12, "{q:?}: {near}");
        }
    }

    fn gap(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
        (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
    }

    #[test]
    fn the_beak_follows_its_button_until_the_corner() {
        assert_eq!(place(192.0, 165.0, 198.0, 13.0, 1.0), Some(27.0));
        assert_eq!(place(20.0, 4.0, 198.0, 13.0, 1.0), None);
        assert_eq!(place(200.0, 4.0, 198.0, 13.0, 1.0), None);
        assert_eq!(place(60.0, 4.0, 198.0, 13.0, 1.0), Some(56.0));
        assert_eq!(place(384.0, 330.0, 396.0, 26.0, 2.0), Some(54.0));
        assert_eq!(place(20.0, 4.0, 40.0, 13.0, 1.0), None);
    }
}
