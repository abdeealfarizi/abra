pub const WIDTH: f32 = 640.0;
pub const BAR: f32 = 56.0;
pub const RADIUS: f32 = 28.0;
pub const SMALL_BAR: f32 = 384.0;
pub const BUTTON: f32 = 53.5;
pub const BUTTON_PITCH: f32 = 64.0;
pub const MAX_RESULTS: f32 = 466.0;
pub const MAX_APPS: f32 = 546.0;
pub const SYMBOL_X: f32 = 32.0;
pub const TEXT_X: f32 = 60.0;
pub const TOP_ICON_X: f32 = WIDTH - 32.0;
pub const INSET: f32 = 20.0;
pub const CHIP_TOP: f32 = 68.0;
pub const CHIP_H: f32 = 22.0;
pub const CHIP_GAP: f32 = 8.0;
pub const CHIP_PAD: f32 = 8.5;
pub const CHIP_R: f32 = 7.0;
pub const ROW_X: f32 = 10.0;
pub const ROW_W: f32 = WIDTH - 2.0 * ROW_X;
pub const ROW_H: f32 = 56.0;
pub const ROW_R: f32 = 18.0;
pub const ROWS_BARE: f32 = 57.0;
pub const ROWS_WITH_CHIPS: f32 = 102.0;
pub const TOP_HIT_GAP: f32 = 2.0;
pub const HEAD: f32 = 30.0;
pub const FOOT: f32 = 8.0;
pub const COLS: usize = 5;
pub const GRID_X: f32 = 16.0;
pub const CELL_W: f32 = (WIDTH - 2.0 * GRID_X) / COLS as f32;
pub const CELL_H: f32 = 104.0;
pub const ICON: f32 = 62.0;
pub const GRID_WITH_CHIPS: f32 = 111.0;
pub const GRID_IN_CATEGORY: f32 = 76.5;
const LINE_BELOW: f32 = 102.0;
const LEAD_GAP: f32 = 122.0;
const TOP: f32 = 0.2;
const SHORE: f32 = 40.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cell {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub cells: Vec<Cell>,
    pub heads: Vec<(usize, f32)>,
    pub line: Option<f32>,
    pub end: f32,
}

pub fn top(screen_h: f32) -> f32 {
    screen_h * TOP
}

pub fn room(screen_h: f32, most: f32) -> f32 {
    most.min((screen_h - top(screen_h) - SHORE).floor()).max(BAR * 2.0)
}

pub fn button(i: usize) -> Cell {
    let right = SMALL_BAR + (i + 1) as f32 * BUTTON_PITCH;
    Cell { x: right - BUTTON, y: (BAR - BUTTON) / 2.0, w: BUTTON, h: BUTTON }
}

pub fn chips(widths: &[f32]) -> Vec<(f32, f32)> {
    let n = widths.len();
    if n == 0 {
        return Vec::new();
    }
    let space = WIDTH - 2.0 * INSET - (n - 1) as f32 * CHIP_GAP;
    let even = space / n as f32;
    let share = n <= 4 && widths.iter().all(|w| w + 2.0 * CHIP_PAD <= even);
    let natural: f32 = widths.iter().map(|w| w + 2.0 * CHIP_PAD).sum();
    let spare = ((space - natural) / n as f32).max(0.0);
    let mut x = INSET;
    widths
        .iter()
        .map(|w| {
            let w = if share { even } else { w + 2.0 * CHIP_PAD + spare };
            let at = (x, w);
            x += w + CHIP_GAP;
            at
        })
        .collect()
}

pub fn list(n: usize, start: f32, heads: &[usize], top_hit: bool) -> Plan {
    let mut plan = Plan::default();
    let mut y = start;
    for i in 0..n {
        if heads.contains(&i) {
            plan.heads.push((i, y));
            y += HEAD;
        }
        plan.cells.push(Cell { x: ROW_X, y, w: ROW_W, h: ROW_H });
        y += ROW_H + if top_hit && i == 0 && n > 1 { TOP_HIT_GAP } else { 0.0 };
    }
    plan.end = y + FOOT;
    plan
}

pub fn grid(n: usize, start: f32, lead: usize) -> Plan {
    let mut plan = Plan::default();
    let lead = if lead < n { lead } else { 0 };
    let below = if lead > 0 {
        plan.line = Some(start + (lead.div_ceil(COLS) - 1) as f32 * CELL_H + LINE_BELOW);
        start + (lead.div_ceil(COLS) - 1) as f32 * CELL_H + LEAD_GAP
    } else {
        start
    };
    for i in 0..n {
        let (k, from) = if i < lead { (i, start) } else { (i - lead, below) };
        plan.cells.push(Cell { x: GRID_X + (k % COLS) as f32 * CELL_W, y: from + (k / COLS) as f32 * CELL_H, w: CELL_W, h: CELL_H });
    }
    plan.end = plan.cells.last().map_or(start, |c| c.y + CELL_H);
    plan
}

pub fn step(cells: &[Cell], sel: usize, dx: i32, dy: i32) -> usize {
    let Some(last) = cells.len().checked_sub(1) else { return 0 };
    let sel = sel.min(last);
    if dy == 0 {
        return (sel as i64 + dx as i64).clamp(0, last as i64) as usize;
    }
    let Some(from) = cells.get(sel) else { return sel };
    let ahead = |c: &Cell| if dy > 0 { c.y - from.y } else { from.y - c.y };
    let Some(near) = cells.iter().map(ahead).filter(|d| *d > 0.5).min_by(f32::total_cmp) else { return sel };
    cells
        .iter()
        .enumerate()
        .filter(|(_, c)| (ahead(c) - near).abs() < 0.5)
        .min_by(|(_, a), (_, b)| (a.x - from.x).abs().total_cmp(&(b.x - from.x).abs()))
        .map_or(sel, |(i, _)| i)
}

pub fn scroll_max(end: f32, bottom: f32) -> f32 {
    (end - bottom).max(0.0)
}

pub fn reveal(scroll: f32, cell: &Cell, from: f32, bottom: f32, most: f32) -> f32 {
    let highest = (cell.y - from).max(0.0);
    let lowest = cell.y + cell.h + FOOT - bottom;
    let to = if cell.y - scroll < from {
        highest
    } else if lowest > scroll {
        lowest
    } else {
        scroll
    };
    to.clamp(0.0, most.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_open_group_fills_the_same_width_as_the_bar() {
        let last = button(3);
        assert!((last.x + last.w - WIDTH).abs() < 0.01);
        assert!(button(0).x > SMALL_BAR);
        assert!((button(1).x - button(0).x - BUTTON_PITCH).abs() < 0.01);
        assert!((button(0).y + BUTTON / 2.0 - BAR / 2.0).abs() < 0.01);
    }

    #[test]
    fn it_sits_a_fifth_down_and_never_leaves_the_screen() {
        assert_eq!(top(900.0), 180.0);
        assert_eq!(room(900.0, MAX_APPS), 546.0);
        assert_eq!(room(614.0, MAX_APPS), 451.0);
        assert!(room(200.0, MAX_APPS) >= BAR * 2.0);
    }

    #[test]
    fn a_few_chips_share_the_row_and_many_keep_their_own_width() {
        let c = chips(&[60.0, 80.0, 40.0, 70.0]);
        assert_eq!(c.len(), 4);
        assert_eq!((c[0].0, c[0].1), (20.0, 144.0));
        assert_eq!(c[3].0 + c[3].1, 620.0);
        let c = chips(&[90.0, 80.0, 50.0, 60.0, 50.0]);
        assert!((c[4].0 + c[4].1 - 620.0).abs() < 0.01);
        assert!(c[0].1 > c[2].1);
        let c = chips(&[150.0; 6]);
        assert_eq!(c[0].1, 150.0 + 2.0 * CHIP_PAD);
        assert!(c[5].0 + c[5].1 > 620.0);
        assert!(chips(&[]).is_empty());
    }

    #[test]
    fn rows_match_the_measured_search_list() {
        let p = list(3, ROWS_WITH_CHIPS, &[], true);
        let ys: Vec<f32> = p.cells.iter().map(|c| c.y).collect();
        assert_eq!(ys, [102.0, 160.0, 216.0]);
        assert_eq!((p.cells[0].x, p.cells[0].w, p.cells[0].h), (10.0, 620.0, 56.0));
        assert_eq!(p.end, 280.0);
        assert_eq!(list(1, 57.0, &[], false).end, 121.0);
    }

    #[test]
    fn headings_push_the_rows_below_them_down() {
        let p = list(3, 57.0, &[0, 2], false);
        assert_eq!(p.heads, [(0, 57.0), (2, 57.0 + HEAD + 112.0)]);
        assert_eq!(p.cells[2].y, 57.0 + 2.0 * HEAD + 112.0);
    }

    #[test]
    fn suggested_apps_are_split_from_the_rest_by_a_line() {
        let p = grid(12, GRID_WITH_CHIPS, 5);
        assert_eq!(p.line, Some(213.0));
        assert_eq!((p.cells[4].y, p.cells[5].y, p.cells[10].y), (111.0, 233.0, 337.0));
        assert_eq!(p.cells[5].x, 16.0);
        assert!((p.cells[4].x + p.cells[4].w - 624.0).abs() < 0.01);
        let p = grid(7, GRID_IN_CATEGORY, 0);
        assert_eq!((p.line, p.cells[5].y), (None, 180.5));
        assert_eq!(grid(3, 111.0, 5).line, None);
        assert_eq!(grid(0, 111.0, 0).cells.len(), 0);
    }

    #[test]
    fn arrows_walk_the_grid_by_what_is_seen() {
        let p = grid(13, GRID_WITH_CHIPS, 5);
        assert_eq!(step(&p.cells, 2, 1, 0), 3);
        assert_eq!(step(&p.cells, 2, 0, 1), 7);
        assert_eq!(step(&p.cells, 7, 0, 1), 12);
        assert_eq!(step(&p.cells, 9, 0, 1), 12);
        assert_eq!(step(&p.cells, 12, 0, 1), 12);
        assert_eq!(step(&p.cells, 1, 0, -1), 1);
        assert_eq!(step(&p.cells, 0, -1, 0), 0);
        let l = list(3, 57.0, &[], false);
        assert_eq!(step(&l.cells, 1, 0, 1), 2);
        assert_eq!(step(&[], 4, 0, 1), 0);
    }

    #[test]
    fn the_picked_cell_is_scrolled_into_view_and_no_further() {
        let p = list(20, ROWS_WITH_CHIPS, &[], true);
        let far = scroll_max(p.end, 466.0);
        assert_eq!(far, p.end - 466.0);
        assert_eq!(scroll_max(200.0, 466.0), 0.0);
        assert_eq!(reveal(0.0, &p.cells[1], ROWS_WITH_CHIPS, 466.0, far), 0.0);
        let s = reveal(0.0, &p.cells[8], ROWS_WITH_CHIPS, 466.0, far);
        assert_eq!(p.cells[8].y + p.cells[8].h - s, 466.0 - FOOT);
        assert_eq!(reveal(s, &p.cells[0], ROWS_WITH_CHIPS, 466.0, far), 0.0);
        assert_eq!(reveal(0.0, &p.cells[19], ROWS_WITH_CHIPS, 466.0, far), far);
    }
}
