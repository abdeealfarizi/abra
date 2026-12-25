use super::{arc, circle, line, poly, ring, rrect, Sym, P};

const W: f32 = 0.09;

pub const ALL: [Sym; 48] = [
    Sym::Lens,
    Sym::Docs,
    Sym::Sticks,
    Sym::FolderLine,
    Sym::Layers,
    Sym::PlayLine,
    Sym::Laptop,
    Sym::Sleep,
    Sym::TriangleLeft,
    Sym::LockLine,
    Sym::Person,
    Sym::Trash,
    Sym::Photo,
    Sym::Doc,
    Sym::FolderPlus,
    Sym::FolderGo,
    Sym::Undo,
    Sym::Redo,
    Sym::Scissors,
    Sym::Copy,
    Sym::Clipboard,
    Sym::SelectAll,
    Sym::Printer,
    Sym::Expand,
    Sym::ZoomIn,
    Sym::ZoomOut,
    Sym::Sort,
    Sym::Sparkles,
    Sym::Widgets,
    Sym::More,
    Sym::SaveDown,
    Sym::Star,
    Sym::Globe,
    Sym::TileLeft,
    Sym::TileRight,
    Sym::TileTop,
    Sym::TileBottom,
    Sym::TileTopLeft,
    Sym::TileTopRight,
    Sym::TileBottomLeft,
    Sym::TileBottomRight,
    Sym::TileFill,
    Sym::TileCenter,
    Sym::Location,
    Sym::AirDrop,
    Sym::Cast,
    Sym::Contrast,
    Sym::Viewfinder,
];

fn stroke(d: f32) -> bool {
    d.abs() - W / 2.0 <= 0.0
}

fn lines(p: P, w: f32, all: &[(P, P)]) -> bool {
    all.iter().any(|(a, b)| line(p, *a, *b, w) <= 0.0)
}

fn frame(p: P) -> bool {
    stroke(rrect(p, (0.5, 0.5), (0.42, 0.33), 0.10))
}

fn pane(p: P, c: P, h: P) -> bool {
    frame(p) || rrect(p, c, h, 0.03) <= 0.0
}

fn folder(p: P) -> bool {
    stroke(poly(p, &[(0.08, 0.20), (0.37, 0.20), (0.46, 0.30), (0.92, 0.30), (0.92, 0.82), (0.08, 0.82)]))
}

fn star(p: P, c: P, r: f32) -> bool {
    let (x, y) = ((p.0 - c.0).abs() / r, (p.1 - c.1).abs() / r);
    x.sqrt() + y.sqrt() <= 1.12 && x <= 1.0 && y <= 1.0
}

fn uturn(p: P) -> bool {
    let bend = (0.62, 0.57);
    lines(p, W, &[((0.14, 0.36), (0.62, 0.36)), ((0.62, 0.78), (0.38, 0.78)), ((0.14, 0.36), (0.33, 0.17)), ((0.14, 0.36), (0.33, 0.55))])
        || (p.0 >= bend.0 && ring(p, bend, 0.21, W) <= 0.0)
}

fn lens(p: P) -> bool {
    ring(p, (0.42, 0.42), 0.31, W) <= 0.0 || line(p, (0.66, 0.66), (0.90, 0.90), 0.11) <= 0.0 || line(p, (0.29, 0.42), (0.55, 0.42), 0.08) <= 0.0
}

pub fn shape(sym: Sym, p: P) -> bool {
    let mirror = (1.0 - p.0, p.1);
    match sym {
        Sym::Sticks => {
            let leg = |a: P, b: P| line(p, a, b, 0.10) <= 0.0;
            let bar = leg((0.09, 0.67), (0.56, 0.67)) || leg((0.80, 0.67), (0.91, 0.67));
            let right = leg((0.43, 0.13), (0.48, 0.21)) || leg((0.58, 0.40), (0.83, 0.86));
            let left = leg((0.58, 0.13), (0.29, 0.64)) || line(p, (0.21, 0.81), (0.18, 0.86), 0.12) <= 0.0;
            bar || right || left
        }
        Sym::FolderLine => {
            let body = poly(p, &[(0.144, 0.229), (0.248, 0.229), (0.359, 0.326), (0.856, 0.326), (0.856, 0.771), (0.144, 0.771)]) - 0.074;
            body.abs() <= 0.032 || line(p, (0.18, 0.363), (0.82, 0.363), 0.055) <= 0.0
        }
        Sym::Lens => ring(p, (0.417, 0.417), 0.344, 0.068) <= 0.0 || line(p, (0.668, 0.668), (0.905, 0.905), 0.10) <= 0.0,
        Sym::Docs => {
            let sheet = |p: P| poly(p, &[(0.221, 0.309), (0.382, 0.309), (0.597, 0.524), (0.597, 0.866), (0.221, 0.866)]) - 0.067;
            let fold = |p: P| lines(p, 0.058, &[((0.396, 0.25), (0.396, 0.544)), ((0.396, 0.544), (0.66, 0.544))]);
            let (front, q) = (sheet(p), (p.0 - 0.181, p.1 + 0.181));
            front.abs() <= 0.031 || (front <= 0.0 && fold(p)) || (front > 0.0 && (sheet(q).abs() <= 0.031 || (sheet(q) <= 0.0 && fold(q))))
        }
        Sym::Layers => {
            let sheet = |y: f32| poly(p, &[(0.5, y - 0.20), (0.81, y), (0.5, y + 0.20), (0.19, y)]) - 0.066;
            let (above, below) = (sheet(0.336), sheet(0.664));
            above.abs() <= 0.031 || (above > 0.0 && below.abs() <= 0.031)
        }
        Sym::PlayLine => stroke(poly(p, &[(0.24, 0.14), (0.86, 0.5), (0.24, 0.86)])),
        Sym::Laptop => stroke(rrect(p, (0.5, 0.44), (0.34, 0.24), 0.07)) || line(p, (0.07, 0.79), (0.93, 0.79), 0.10) <= 0.0,
        Sym::Sleep => ring(p, (0.5, 0.5), 0.40, W) <= 0.0 || (circle(p, (0.5, 0.5), 0.40) <= 0.0 && (p.1 - 0.58).abs() <= W / 2.0),
        Sym::TriangleLeft => stroke(poly(p, &[(0.14, 0.5), (0.80, 0.14), (0.80, 0.86)])),
        Sym::LockLine => {
            stroke(rrect(p, (0.5, 0.67), (0.29, 0.23), 0.07))
                || (p.1 <= 0.32 && arc(p, (0.5, 0.31), 0.18, W, 1.5708) <= 0.0)
                || lines(p, W, &[((0.32, 0.31), (0.32, 0.42)), ((0.68, 0.31), (0.68, 0.42))])
        }
        Sym::Person => {
            let inside = circle(p, (0.5, 0.5), 0.38) <= 0.0;
            ring(p, (0.5, 0.5), 0.41, 0.08) <= 0.0 || circle(p, (0.5, 0.40), 0.135) <= 0.0 || (inside && circle(p, (0.5, 0.90), 0.30) <= 0.0)
        }
        Sym::Trash => {
            lines(p, W, &[((0.12, 0.25), (0.88, 0.25)), ((0.21, 0.25), (0.27, 0.90)), ((0.79, 0.25), (0.73, 0.90)), ((0.27, 0.90), (0.73, 0.90))])
                || (p.1 <= 0.25 && stroke(rrect(p, (0.5, 0.20), (0.13, 0.10), 0.05)))
                || lines(p, 0.065, &[((0.41, 0.40), (0.43, 0.76)), ((0.59, 0.40), (0.57, 0.76))])
        }
        Sym::Photo => frame(p) || circle(p, (0.33, 0.39), 0.07) <= 0.0 || lines(p, 0.08, &[((0.14, 0.74), (0.38, 0.55)), ((0.38, 0.55), (0.53, 0.68)), ((0.53, 0.68), (0.68, 0.50)), ((0.68, 0.50), (0.88, 0.70))]),
        Sym::Doc => {
            stroke(poly(p, &[(0.20, 0.08), (0.56, 0.08), (0.80, 0.32), (0.80, 0.92), (0.20, 0.92)])) || lines(p, W, &[((0.55, 0.10), (0.55, 0.34)), ((0.55, 0.34), (0.78, 0.34))])
        }
        Sym::FolderPlus => folder(p) || lines(p, 0.08, &[((0.5, 0.42), (0.5, 0.70)), ((0.36, 0.56), (0.64, 0.56))]),
        Sym::FolderGo => folder(p) || lines(p, 0.08, &[((0.33, 0.56), (0.66, 0.56)), ((0.54, 0.44), (0.66, 0.56)), ((0.54, 0.68), (0.66, 0.56))]),
        Sym::Undo => uturn(p),
        Sym::Redo => uturn(mirror),
        Sym::Scissors => {
            ring(p, (0.22, 0.26), 0.13, W) <= 0.0 || ring(p, (0.22, 0.74), 0.13, W) <= 0.0 || lines(p, W, &[((0.33, 0.33), (0.92, 0.72)), ((0.33, 0.67), (0.92, 0.28))])
        }
        Sym::Copy => {
            let front = rrect(p, (0.63, 0.62), (0.26, 0.30), 0.08);
            stroke(front) || (front > 0.10 && stroke(rrect(p, (0.37, 0.38), (0.26, 0.30), 0.08)))
        }
        Sym::Clipboard => stroke(rrect(p, (0.5, 0.55), (0.32, 0.37), 0.09)) || rrect(p, (0.5, 0.18), (0.17, 0.10), 0.05) <= 0.0,
        Sym::SelectAll => {
            let (dx, dy) = ((p.0 - 0.5).abs(), (p.1 - 0.5).abs());
            (stroke(rrect(p, (0.5, 0.5), (0.41, 0.41), 0.10)) && (dx.min(dy) > 0.24 || dx.min(dy) < 0.09)) || lines(p, 0.08, &[((0.32, 0.42), (0.68, 0.42)), ((0.32, 0.59), (0.56, 0.59))])
        }
        Sym::Printer => {
            let paper = rrect(p, (0.5, 0.74), (0.23, 0.17), 0.04);
            stroke(paper) || (paper > 0.0 && stroke(rrect(p, (0.5, 0.51), (0.42, 0.22), 0.09))) || (p.1 < 0.29 && stroke(rrect(p, (0.5, 0.26), (0.24, 0.17), 0.05)))
        }
        Sym::Expand => lines(
            p,
            W,
            &[((0.13, 0.13), (0.41, 0.41)), ((0.13, 0.13), (0.42, 0.13)), ((0.13, 0.13), (0.13, 0.42)), ((0.87, 0.87), (0.59, 0.59)), ((0.87, 0.87), (0.58, 0.87)), ((0.87, 0.87), (0.87, 0.58))],
        ),
        Sym::ZoomIn => lens(p) || line(p, (0.42, 0.29), (0.42, 0.55), 0.08) <= 0.0,
        Sym::ZoomOut => lens(p),
        Sym::Sort => lines(
            p,
            W,
            &[((0.30, 0.86), (0.30, 0.14)), ((0.30, 0.14), (0.13, 0.32)), ((0.30, 0.14), (0.47, 0.32)), ((0.70, 0.14), (0.70, 0.86)), ((0.70, 0.86), (0.53, 0.68)), ((0.70, 0.86), (0.87, 0.68))],
        ),
        Sym::Sparkles => star(p, (0.40, 0.57), 0.36) || star(p, (0.78, 0.23), 0.19),
        Sym::Widgets => {
            stroke(rrect(p, (0.28, 0.28), (0.17, 0.17), 0.07)) || stroke(rrect(p, (0.72, 0.28), (0.17, 0.17), 0.07)) || stroke(rrect(p, (0.5, 0.73), (0.39, 0.16), 0.07))
        }
        Sym::More => ring(p, (0.5, 0.5), 0.41, 0.08) <= 0.0 || [0.31, 0.5, 0.69].iter().any(|x| circle(p, (*x, 0.5), 0.06) <= 0.0),
        Sym::SaveDown => {
            (stroke(rrect(p, (0.5, 0.63), (0.32, 0.28), 0.08)) && !((p.0 - 0.5).abs() < 0.12 && p.1 < 0.45)) || lines(p, W, &[((0.5, 0.08), (0.5, 0.64)), ((0.35, 0.49), (0.5, 0.64)), ((0.65, 0.49), (0.5, 0.64))])
        }
        Sym::Star => {
            let mut pts = [(0.0, 0.0); 10];
            for (i, q) in pts.iter_mut().enumerate() {
                let a = i as f32 * std::f32::consts::PI / 5.0 - std::f32::consts::FRAC_PI_2;
                let r = if i % 2 == 0 { 0.42 } else { 0.19 };
                *q = (0.5 + r * a.cos(), 0.53 + r * a.sin());
            }
            poly(p, &pts).abs() - 0.04 <= 0.0
        }
        Sym::Globe => {
            let r = circle(p, (0.5, 0.5), 0.41);
            let meridian = (((p.0 - 0.5) / 0.18).powi(2) + ((p.1 - 0.5) / 0.41).powi(2)).sqrt();
            r.abs() <= 0.04 || (r <= 0.0 && (((meridian - 1.0) * 0.18).abs() <= 0.035 || (p.0 - 0.5).abs() <= 0.035 || (p.1 - 0.5).abs() <= 0.035))
        }
        Sym::TileLeft => pane(p, (0.29, 0.5), (0.12, 0.225)),
        Sym::TileRight => pane(mirror, (0.29, 0.5), (0.12, 0.225)),
        Sym::TileTop => pane(p, (0.5, 0.36), (0.32, 0.085)),
        Sym::TileBottom => pane(p, (0.5, 0.64), (0.32, 0.085)),
        Sym::TileTopLeft => pane(p, (0.32, 0.38), (0.14, 0.10)),
        Sym::TileTopRight => pane(mirror, (0.32, 0.38), (0.14, 0.10)),
        Sym::TileBottomLeft => pane(p, (0.32, 0.62), (0.14, 0.10)),
        Sym::TileBottomRight => pane(mirror, (0.32, 0.62), (0.14, 0.10)),
        Sym::TileFill => pane(p, (0.5, 0.5), (0.32, 0.225)),
        Sym::TileCenter => pane(p, (0.5, 0.5), (0.18, 0.125)),
        Sym::Location => stroke(poly(p, &[(0.10, 0.47), (0.88, 0.12), (0.53, 0.90), (0.48, 0.52)])),
        Sym::AirDrop => circle(p, (0.5, 0.52), 0.075) <= 0.0 || [0.18, 0.30, 0.42].iter().any(|r| arc(p, (0.5, 0.52), *r, 0.07, 2.35) <= 0.0),
        Sym::Cast => poly(p, &[(0.5, 0.60), (0.27, 0.90), (0.73, 0.90)]) <= 0.03 || [0.16, 0.29, 0.42].iter().any(|r| arc(p, (0.5, 0.50), *r, 0.075, 2.15) <= 0.0),
        Sym::Contrast => ring(p, (0.5, 0.5), 0.41, W) <= 0.0 || (p.0 >= 0.5 && circle(p, (0.5, 0.5), 0.41) <= 0.0),
        Sym::Viewfinder => {
            let (dx, dy) = ((p.0 - 0.5).abs(), (p.1 - 0.5).abs());
            let corners = stroke(rrect(p, (0.5, 0.5), (0.42, 0.42), 0.14)) && dx.min(dy) > 0.22;
            let body = rrect(p, (0.5, 0.53), (0.21, 0.15), 0.05) <= 0.0 || rrect(p, (0.5, 0.40), (0.09, 0.06), 0.03) <= 0.0;
            corners || (body && ring(p, (0.5, 0.53), 0.085, 0.045) > 0.0)
        }
        other => super::finder::shape(other, p),
    }
}
