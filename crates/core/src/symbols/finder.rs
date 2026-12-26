use super::{circle, line, poly, ring, rrect, Sym, P};

const W: f32 = 0.075;

pub const ALL: [Sym; 26] = [
    Sym::ChevronLeft,
    Sym::ListLines,
    Sym::ColumnsLine,
    Sym::GalleryLine,
    Sym::GroupLine,
    Sym::GridLine,
    Sym::ShareUp,
    Sym::TagLine,
    Sym::Dots,
    Sym::DesktopLine,
    Sym::DownCircle,
    Sym::MusicNote,
    Sym::Film,
    Sym::House,
    Sym::DriveLine,
    Sym::Cloud,
    Sym::ClockLine,
    Sym::ChevronUp,
    Sym::Pencil,
    Sym::Eject,
    Sym::Nib,
    Sym::QuarterTurn,
    Sym::Bell,
    Sym::Cross,
    Sym::Camera,
    Sym::Phone,
];

fn stroke(d: f32) -> bool {
    d.abs() - W / 2.0 <= 0.0
}

fn lines(p: P, w: f32, all: &[(P, P)]) -> bool {
    all.iter().any(|(a, b)| line(p, *a, *b, w) <= 0.0)
}

fn cloud(p: P) -> f32 {
    let puffs = [((0.30, 0.60), 0.20), ((0.50, 0.44), 0.24), ((0.73, 0.59), 0.18)];
    let base = rrect(p, (0.515, 0.67), (0.39, 0.125), 0.125);
    puffs.iter().map(|(c, r)| circle(p, *c, *r)).fold(base, f32::min)
}

pub fn shape(sym: Sym, p: P) -> bool {
    match sym {
        Sym::ChevronUp => lines(p, 0.1, &[((0.22, 0.62), (0.5, 0.36)), ((0.5, 0.36), (0.78, 0.62))]),
        Sym::ChevronLeft => lines(p, 0.1, &[((0.62, 0.22), (0.36, 0.5)), ((0.36, 0.5), (0.62, 0.78))]),
        Sym::ListLines => [0.24, 0.5, 0.76].iter().any(|y| circle(p, (0.12, *y), 0.05) <= 0.0 || line(p, (0.30, *y), (0.92, *y), W) <= 0.0),
        Sym::GridLine => [(0.28, 0.28), (0.72, 0.28), (0.28, 0.72), (0.72, 0.72)].iter().any(|c| stroke(rrect(p, *c, (0.155, 0.155), 0.05))),
        Sym::ColumnsLine => {
            let frame = rrect(p, (0.5, 0.5), (0.44, 0.34), 0.09);
            stroke(frame) || (frame <= 0.0 && [0.353, 0.647].iter().any(|x| (p.0 - x).abs() <= W / 2.0))
        }
        Sym::GalleryLine => stroke(rrect(p, (0.5, 0.36), (0.42, 0.22), 0.08)) || [0.14, 0.38, 0.62, 0.86].iter().any(|x| stroke(rrect(p, (*x, 0.80), (0.055, 0.055), 0.03))),
        Sym::GroupLine => {
            let row = |y: f32| [0.16, 0.5, 0.84].iter().any(|x| rrect(p, (*x, y), (0.105, 0.105), 0.035) <= 0.0);
            row(0.20) || row(0.80) || line(p, (0.06, 0.5), (0.94, 0.5), W) <= 0.0
        }
        Sym::ShareUp => {
            let tray = stroke(rrect(p, (0.5, 0.64), (0.30, 0.27), 0.08));
            (tray && !((p.0 - 0.5).abs() < 0.13 && p.1 < 0.5)) || lines(p, W, &[((0.5, 0.07), (0.5, 0.60)), ((0.35, 0.21), (0.5, 0.07)), ((0.65, 0.21), (0.5, 0.07))])
        }
        Sym::TagLine => {
            let body = poly(p, &[(0.16, 0.16), (0.50, 0.16), (0.86, 0.52), (0.52, 0.86), (0.16, 0.50)]) - 0.045;
            stroke(body) || circle(p, (0.32, 0.32), 0.055) <= 0.0
        }
        Sym::Dots => [0.16, 0.5, 0.84].iter().any(|x| circle(p, (*x, 0.5), 0.085) <= 0.0),
        Sym::DesktopLine => stroke(rrect(p, (0.5, 0.5), (0.44, 0.33), 0.09)) || line(p, (0.10, 0.31), (0.90, 0.31), W) <= 0.0 || rrect(p, (0.5, 0.70), (0.24, 0.05), 0.03) <= 0.0,
        Sym::DownCircle => ring(p, (0.5, 0.5), 0.41, W) <= 0.0 || lines(p, W, &[((0.5, 0.29), (0.5, 0.69)), ((0.33, 0.53), (0.5, 0.70)), ((0.67, 0.53), (0.5, 0.70))]),
        Sym::MusicNote => {
            let head = |c: P| (((p.0 - c.0) / 0.13).powi(2) + ((p.1 - c.1) / 0.095).powi(2)) <= 1.0;
            head((0.27, 0.78)) || head((0.71, 0.70)) || lines(p, W, &[((0.365, 0.78), (0.365, 0.24)), ((0.805, 0.70), (0.805, 0.15))]) || line(p, (0.365, 0.24), (0.805, 0.15), 0.14) <= 0.0
        }
        Sym::Film => {
            let frame = rrect(p, (0.5, 0.5), (0.42, 0.34), 0.08);
            let holes = [0.30, 0.5, 0.70].iter().any(|y| ((p.1 - y).abs() <= W / 2.0) && ((p.0 - 0.5).abs() > 0.24));
            stroke(frame) || (frame <= 0.0 && (holes || [0.26, 0.74].iter().any(|x| (p.0 - x).abs() <= W / 2.0) || ((p.1 - 0.5).abs() <= W / 2.0 && (p.0 - 0.5).abs() <= 0.24)))
        }
        Sym::House => {
            let roof = lines(p, W, &[((0.07, 0.50), (0.5, 0.13)), ((0.5, 0.13), (0.93, 0.50))]);
            roof || lines(p, W, &[((0.20, 0.42), (0.20, 0.86)), ((0.80, 0.42), (0.80, 0.86)), ((0.20, 0.86), (0.80, 0.86)), ((0.41, 0.86), (0.41, 0.60)), ((0.59, 0.86), (0.59, 0.60)), ((0.41, 0.60), (0.59, 0.60))])
        }
        Sym::DriveLine => {
            let shell = poly(p, &[(0.24, 0.27), (0.76, 0.27), (0.90, 0.56), (0.90, 0.73), (0.10, 0.73), (0.10, 0.56)]) - 0.04;
            stroke(shell) || (shell <= 0.0 && (p.1 - 0.55).abs() <= W / 2.0) || circle(p, (0.76, 0.66), 0.045) <= 0.0
        }
        Sym::Pencil => {
            let body = poly(p, &[(0.12, 0.88), (0.21, 0.65), (0.73, 0.13), (0.87, 0.27), (0.35, 0.79)]) - 0.03;
            stroke(body) || (body <= 0.0 && line(p, (0.62, 0.24), (0.76, 0.38), W) <= 0.0)
        }
        Sym::Nib => {
            let fine = 0.06;
            let legs = lines(p, fine, &[((0.41, 0.56), (0.30, 0.95)), ((0.59, 0.56), (0.70, 0.95))]);
            ring(p, (0.5, 0.5), 0.45, fine) <= 0.0 || (circle(p, (0.5, 0.5), 0.45) <= 0.0 && (legs || poly(p, &[(0.5, 0.20), (0.385, 0.58), (0.615, 0.58)]) <= 0.0))
        }
        Sym::QuarterTurn => {
            let bend = ring(p, (0.70, 0.345), 0.235, 0.06) <= 0.0 && p.0 >= 0.70 && p.1 <= 0.42;
            rrect(p, (0.38, 0.66), (0.31, 0.31), 0.07).abs() <= 0.03 || bend || poly(p, &[(0.52, 0.11), (0.71, 0.0), (0.71, 0.22)]) <= 0.0
        }
        Sym::Bell => {
            let dome = circle(p, (0.5, 0.36), 0.25) <= 0.0;
            let skirt = poly(p, &[(0.25, 0.36), (0.75, 0.36), (0.80, 0.62), (0.90, 0.76), (0.10, 0.76), (0.20, 0.62)]) <= 0.0;
            dome || skirt || circle(p, (0.5, 0.10), 0.055) <= 0.0 || (circle(p, (0.5, 0.80), 0.12) <= 0.0 && p.1 > 0.81)
        }
        Sym::Cross => lines(p, 0.12, &[((0.14, 0.14), (0.86, 0.86)), ((0.86, 0.14), (0.14, 0.86))]),
        Sym::Camera => rrect(p, (0.37, 0.5), (0.31, 0.25), 0.09) <= 0.0 || poly(p, &[(0.77, 0.50), (0.93, 0.36), (0.93, 0.64)]) - 0.045 <= 0.0,
        Sym::Phone => stroke(rrect(p, (0.5, 0.5), (0.25, 0.42), 0.10)) || line(p, (0.43, 0.80), (0.57, 0.80), W) <= 0.0,
        Sym::Eject => poly(p, &[(0.5, 0.18), (0.86, 0.58), (0.14, 0.58)]) <= 0.04 || rrect(p, (0.5, 0.80), (0.40, 0.065), 0.04) <= 0.0,
        Sym::Cloud => stroke(cloud(p)),
        Sym::ClockLine => ring(p, (0.5, 0.5), 0.41, W) <= 0.0 || lines(p, W, &[((0.5, 0.25), (0.5, 0.52)), ((0.5, 0.52), (0.31, 0.52))]),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::super::render;
    use super::*;

    #[test]
    fn every_finder_symbol_draws_its_own_picture() {
        let all: Vec<Vec<u8>> = ALL.iter().map(|s| render(*s, 48, [0, 0, 0])).collect();
        for (i, a) in all.iter().enumerate() {
            let ink = a.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count() as f32 / (48.0 * 48.0);
            assert!((0.03..0.65).contains(&ink), "{:?} {ink}", ALL[i]);
            assert!(all[..i].iter().all(|b| a != b), "{:?}", ALL[i]);
        }
    }
}
