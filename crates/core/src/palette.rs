use crate::lights::Tile;

pub const ICON_W: f32 = 25.0;
pub const ICON_H: f32 = 20.0;
pub const LEFT: f32 = 20.0;
pub const PITCH: f32 = 45.0;
pub const MID: f32 = 18.0;
pub const ROW_H: f32 = 40.0;
pub const HEAD_H: f32 = 28.0;
pub const MENU_W: f32 = 198.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Fill,
    Center,
    Halves,
    HalvesFlipped,
    LeftAndQuarters,
    RightAndQuarters,
    Quarters,
}

const STROKE: f32 = 1.75;
const FRAME_R: f32 = 3.5;
const PANE_R: f32 = 0.8;
const FADED_FRAME: f32 = 0.50;
const FADED_PANE: f32 = 0.31;
const COLS: [f32; 4] = [3.1, 12.1, 13.1, 22.0];
const ROWS: [f32; 4] = [3.3, 9.5, 10.6, 16.8];

pub fn plans(more: bool) -> [[Plan; 4]; 2] {
    if more {
        [
            [Plan::TopLeft, Plan::TopRight, Plan::BottomLeft, Plan::BottomRight],
            [Plan::Center, Plan::HalvesFlipped, Plan::RightAndQuarters, Plan::Quarters],
        ]
    } else {
        [[Plan::Left, Plan::Right, Plan::Top, Plan::Bottom], [Plan::Fill, Plan::Halves, Plan::LeftAndQuarters, Plan::Quarters]]
    }
}

pub fn hit(x: f32, y: f32, count: usize) -> Option<usize> {
    let start = LEFT - (PITCH - ICON_W) / 2.0;
    if x < start || !(0.0..ROW_H).contains(&y) {
        return None;
    }
    let i = ((x - start) / PITCH) as usize;
    (i < count).then_some(i)
}

impl Plan {
    pub const ALL: [Plan; 15] = [
        Plan::Left,
        Plan::Right,
        Plan::Top,
        Plan::Bottom,
        Plan::TopLeft,
        Plan::TopRight,
        Plan::BottomLeft,
        Plan::BottomRight,
        Plan::Fill,
        Plan::Center,
        Plan::Halves,
        Plan::HalvesFlipped,
        Plan::LeftAndQuarters,
        Plan::RightAndQuarters,
        Plan::Quarters,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(i: usize) -> Option<Plan> {
        Plan::ALL.get(i).copied()
    }

    pub fn slots(self) -> &'static [Tile] {
        match self {
            Plan::Left => &[Tile::Left],
            Plan::Right => &[Tile::Right],
            Plan::Top => &[Tile::Top],
            Plan::Bottom => &[Tile::Bottom],
            Plan::TopLeft => &[Tile::TopLeft],
            Plan::TopRight => &[Tile::TopRight],
            Plan::BottomLeft => &[Tile::BottomLeft],
            Plan::BottomRight => &[Tile::BottomRight],
            Plan::Fill => &[Tile::Fill],
            Plan::Center => &[Tile::Center],
            Plan::Halves => &[Tile::Left, Tile::Right],
            Plan::HalvesFlipped => &[Tile::Right, Tile::Left],
            Plan::LeftAndQuarters => &[Tile::Left, Tile::TopRight, Tile::BottomRight],
            Plan::RightAndQuarters => &[Tile::Right, Tile::TopLeft, Tile::BottomLeft],
            Plan::Quarters => &[Tile::TopLeft, Tile::TopRight, Tile::BottomLeft, Tile::BottomRight],
        }
    }
}

fn pane(tile: Tile) -> (f32, f32, f32, f32) {
    let [x0, x1, x2, x3] = COLS;
    let [y0, y1, y2, y3] = ROWS;
    match tile {
        Tile::Left => (x0, y0, x1, y3),
        Tile::Right => (x2, y0, x3, y3),
        Tile::Top => (x0, y0, x3, y1),
        Tile::Bottom => (x0, y2, x3, y3),
        Tile::TopLeft => (x0, y0, x1, y1),
        Tile::TopRight => (x2, y0, x3, y1),
        Tile::BottomLeft => (x0, y2, x1, y3),
        Tile::BottomRight => (x2, y2, x3, y3),
        Tile::Fill => (x0, y0, x3, y3),
        Tile::Center => (7.0, 6.0, 18.0, 14.0),
    }
}

fn depth(x: f32, y: f32, r: (f32, f32, f32, f32), radius: f32) -> f32 {
    let (cx, cy) = ((r.0 + r.2) / 2.0, (r.1 + r.3) / 2.0);
    let qx = (x - cx).abs() - (r.2 - r.0) / 2.0 + radius;
    let qy = (y - cy).abs() - (r.3 - r.1) / 2.0 + radius;
    radius - qx.max(0.0).hypot(qy.max(0.0)) - qx.max(qy).min(0.0)
}

pub fn render(plan: Plan, scale: f32, rgb: [u8; 3]) -> (u32, u32, Vec<u8>) {
    let s = scale.max(0.1);
    let (w, h) = ((ICON_W * s).round().max(1.0) as u32, (ICON_H * s).round().max(1.0) as u32);
    let faded = matches!(plan, Plan::Halves | Plan::HalvesFlipped | Plan::LeftAndQuarters | Plan::RightAndQuarters);
    let cover = |d: f32| (d * s + 0.5).clamp(0.0, 1.0);
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for py in 0..h {
        for px in 0..w {
            let (x, y) = ((px as f32 + 0.5) / s, (py as f32 + 0.5) / s);
            let edge = depth(x, y, (0.0, 0.0, ICON_W, ICON_H), FRAME_R);
            let mut a = cover(edge).min(cover(STROKE - edge)) * if faded { FADED_FRAME } else { 1.0 };
            for (i, tile) in plan.slots().iter().enumerate() {
                let strength = if faded && i > 0 { FADED_PANE } else { 1.0 };
                a = a.max(cover(depth(x, y, pane(*tile), PANE_R)) * strength);
            }
            let lit = |c: u8| (c as f32 * a).round() as u8;
            out.extend_from_slice(&[lit(rgb[2]), lit(rgb[1]), lit(rgb[0]), (a * 255.0).round() as u8]);
        }
    }
    (w, h, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(plan: Plan, x: f32, y: f32) -> u8 {
        let (w, h, px) = render(plan, 2.0, [0, 0, 0]);
        assert_eq!((w, h), (50, 40));
        px[(((y * 2.0) as u32 * w + (x * 2.0) as u32) * 4 + 3) as usize]
    }

    #[test]
    fn the_menu_offers_the_same_eight_plans_as_tahoe() {
        let [moves, fills] = plans(false);
        assert_eq!(moves, [Plan::Left, Plan::Right, Plan::Top, Plan::Bottom]);
        assert_eq!(fills, [Plan::Fill, Plan::Halves, Plan::LeftAndQuarters, Plan::Quarters]);
    }

    #[test]
    fn holding_alt_offers_the_corners_instead() {
        let [moves, fills] = plans(true);
        assert_eq!(moves, [Plan::TopLeft, Plan::TopRight, Plan::BottomLeft, Plan::BottomRight]);
        assert_eq!(fills, [Plan::Center, Plan::HalvesFlipped, Plan::RightAndQuarters, Plan::Quarters]);
    }

    #[test]
    fn the_active_window_takes_the_first_slot() {
        assert_eq!(Plan::Left.slots(), [Tile::Left]);
        assert_eq!(Plan::Halves.slots(), [Tile::Left, Tile::Right]);
        assert_eq!(Plan::HalvesFlipped.slots(), [Tile::Right, Tile::Left]);
        assert_eq!(Plan::LeftAndQuarters.slots(), [Tile::Left, Tile::TopRight, Tile::BottomRight]);
        assert_eq!(Plan::Quarters.slots(), [Tile::TopLeft, Tile::TopRight, Tile::BottomLeft, Tile::BottomRight]);
    }

    #[test]
    fn every_plan_survives_the_trip_through_a_menu_id() {
        for p in Plan::ALL {
            assert_eq!(Plan::from_index(p.index()), Some(p));
        }
        assert_eq!(Plan::from_index(Plan::ALL.len()), None);
    }

    #[test]
    fn hit_finds_the_icon_under_the_pointer() {
        assert_eq!(hit(32.0, 18.0, 4), Some(0));
        assert_eq!(hit(77.0, 18.0, 4), Some(1));
        assert_eq!(hit(167.0, 10.0, 4), Some(3));
        assert_eq!(hit(167.0, 18.0, 3), None);
        assert_eq!(hit(4.0, 18.0, 4), None);
        assert_eq!(hit(32.0, 41.0, 4), None);
        assert_eq!(hit(-3.0, -1.0, 4), None);
    }

    #[test]
    fn icons_fill_only_the_part_the_window_will_take() {
        assert!(alpha(Plan::Left, 8.0, 10.0) > 200);
        assert_eq!(alpha(Plan::Left, 18.0, 10.0), 0);
        assert!(alpha(Plan::Right, 18.0, 10.0) > 200);
        assert!(alpha(Plan::Top, 12.0, 6.0) > 200);
        assert_eq!(alpha(Plan::Top, 12.0, 14.0), 0);
        assert!(alpha(Plan::Fill, 12.0, 10.0) > 200);
        assert!(alpha(Plan::Left, 12.0, 0.7) > 200);
    }

    #[test]
    fn slots_for_other_windows_are_drawn_faded() {
        let (own, other) = (alpha(Plan::Halves, 8.0, 10.0), alpha(Plan::Halves, 18.0, 10.0));
        assert!(own > 200 && other > 40 && other < 120, "{own} {other}");
        let edge = alpha(Plan::Halves, 12.0, 0.7);
        assert!(edge > other && edge < own, "{edge}");
        assert!(alpha(Plan::Quarters, 18.0, 14.0) > 200);
    }

    #[test]
    fn a_strange_scale_never_panics() {
        for s in [0.0, 0.1, 1.0, 1.25, 1.5, 3.0] {
            let (w, h, px) = render(Plan::Quarters, s, [255, 255, 255]);
            assert_eq!(px.len(), (w * h * 4) as usize);
        }
    }
}
