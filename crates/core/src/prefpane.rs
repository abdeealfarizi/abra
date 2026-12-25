pub const WIDE: f32 = 723.0;
pub const TALL: f32 = 624.0;
pub const LEAST: f32 = 360.0;
pub const BARS: f32 = 48.0;
pub const RADIUS: f32 = 26.0;
pub const SIDE_X: f32 = 8.0;
pub const SIDE_W: f32 = 215.0;
pub const SIDE_RADIUS: f32 = 18.0;
pub const ROW_X: f32 = 18.0;
pub const ROW_W: f32 = 195.0;
pub const SIDE_ROW: f32 = 32.0;
pub const SIDE_TOP: f32 = 157.0;
pub const GROUP_GAP: f32 = 13.0;
pub const CARD_X: f32 = 243.0;
pub const CARD_W: f32 = 460.0;
pub const CARD_R: f32 = 12.0;
pub const INSET: f32 = 10.0;
pub const TOP: f32 = 52.0;
pub const HEADER: f32 = 30.0;
pub const HEADER_MID: f32 = 12.5;
pub const LINE: f32 = 16.0;
pub const NAME_GAP: f32 = 8.0;
pub const DONATE: u8 = 9;
pub const GROUPS: [&[u8]; 4] = [&[0, 4], &[1, 2, 3], &[7, 5, 6, 8], &[DONATE]];

pub fn zoomed(screen: f32) -> f32 {
    (screen - BARS).max(LEAST)
}

pub fn tall(screen: f32) -> f32 {
    zoomed(screen).min(TALL)
}

pub fn side(groups: &[&[u8]], shown: impl Fn(u8) -> bool) -> Vec<(u8, f32)> {
    let mut out: Vec<(u8, f32)> = Vec::new();
    for g in groups {
        let from = if out.is_empty() { 0.0 } else { side_end(&out) + GROUP_GAP };
        let rows = g.iter().copied().filter(|p| shown(*p)).enumerate().map(|(i, p)| (p, from + i as f32 * SIDE_ROW));
        out.extend(rows);
    }
    out
}

pub fn side_end(rows: &[(u8, f32)]) -> f32 {
    rows.last().map_or(0.0, |r| r.1 + SIDE_ROW)
}

pub fn beside(rows: &[(u8, f32)], now: u8, down: bool) -> Option<u8> {
    let pages: Vec<u8> = rows.iter().map(|r| r.0).filter(|p| *p != DONATE).collect();
    let Some(at) = pages.iter().position(|p| *p == now) else { return pages.first().copied() };
    let to = if down { at.checked_add(1) } else { at.checked_sub(1) };
    to.and_then(|i| pages.get(i)).copied()
}

pub fn lead(first: bool, headed: bool) -> f32 {
    match (first, headed) {
        (true, _) => 0.0,
        (_, true) => 26.5,
        _ => 10.5,
    }
}

pub fn row(one: f32, lines: usize) -> f32 {
    one + lines.saturating_sub(1) as f32 * LINE
}

pub fn spread(n: usize, wide: f32, pitch: f32, right: f32) -> Vec<f32> {
    (0..n).map(|i| right - wide - (n - 1 - i) as f32 * pitch).collect()
}

pub fn pitch(least: f32, names: &[f32]) -> f32 {
    names.windows(2).map(|w| w.iter().sum::<f32>() / 2.0 + NAME_GAP).fold(least, f32::max)
}

pub fn menu_top(mid: f32, picked: usize, pad: f32, row: f32) -> f32 {
    mid - pad - (picked as f32 + 0.5) * row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_matches_the_tahoe_picture() {
        assert_eq!((WIDE, TALL), (723.0, 624.0));
        assert_eq!(CARD_X, SIDE_X + SIDE_W + 20.0);
        assert_eq!(CARD_X + CARD_W + 20.0, WIDE);
        assert_eq!(tall(1080.0), TALL);
        assert_eq!(tall(617.0), 569.0);
        assert_eq!(tall(200.0), LEAST);
    }

    #[test]
    fn zoom_fills_the_room_between_the_bars() {
        assert_eq!(zoomed(1080.0), 1032.0);
        assert_eq!(zoomed(500.0), 452.0);
    }

    #[test]
    fn sidebar_rows_sit_close_and_groups_stand_apart() {
        let rows = side(&[&[0, 4], &[1, 2]], |_| true);
        assert_eq!(rows, vec![(0, 0.0), (4, 32.0), (1, 77.0), (2, 109.0)]);
        assert_eq!(side_end(&rows), 141.0);
    }

    #[test]
    fn a_filtered_group_leaves_no_gap() {
        let rows = side(&[&[0], &[1, 2], &[3]], |p| p != 0 && p != 1 && p != 2);
        assert_eq!(rows, vec![(3, 0.0)]);
        assert_eq!(side_end(&[]), 0.0);
        let every = side(&GROUPS, |_| true);
        let mut pages: Vec<u8> = every.iter().map(|r| r.0).collect();
        pages.sort_unstable();
        assert_eq!(pages, (0..=DONATE).collect::<Vec<u8>>());
    }

    #[test]
    fn cards_stack_like_the_picture() {
        assert_eq!(lead(true, false), 0.0);
        assert_eq!(lead(true, true), 0.0);
        assert_eq!(lead(false, false), 10.5);
        assert_eq!(lead(false, true) + HEADER, 56.5);
    }

    #[test]
    fn rows_grow_with_wrapped_labels() {
        assert_eq!(row(38.0, 1), 38.0);
        assert_eq!(row(38.0, 0), 38.0);
        assert_eq!(row(38.0, 2), 54.0);
    }

    #[test]
    fn swatches_and_tiles_line_up_from_the_right() {
        let xs = spread(9, 24.0, 36.0, 450.0);
        assert_eq!((xs[0], xs[8]), (138.0, 426.0));
        assert_eq!(spread(3, 67.0, 82.0, 446.0), vec![215.0, 297.0, 379.0]);
        assert!(spread(0, 24.0, 36.0, 450.0).is_empty());
    }

    #[test]
    fn a_popup_opens_with_the_current_choice_over_the_value() {
        assert_eq!(menu_top(300.0, 0, 5.0, 24.0), 283.0);
        assert_eq!(menu_top(300.0, 2, 5.0, 24.0), 235.0);
    }

    #[test]
    fn arrows_walk_the_pages_and_stop_at_the_ends() {
        let rows = side(&GROUPS, |_| true);
        assert_eq!(beside(&rows, 0, true), Some(4));
        assert_eq!(beside(&rows, 4, true), Some(1));
        assert_eq!(beside(&rows, 1, false), Some(4));
        assert_eq!(beside(&rows, 0, false), None);
        assert_eq!(beside(&rows, 8, true), None);
    }

    #[test]
    fn arrows_enter_the_list_when_the_open_page_is_filtered_out() {
        let rows = side(&GROUPS, |p| p == 5 || p == DONATE);
        assert_eq!(beside(&rows, 0, true), Some(5));
        assert_eq!(beside(&rows, 5, true), None);
        assert_eq!(beside(&[], 0, true), None);
    }

    #[test]
    fn picture_choices_move_apart_when_their_names_are_long() {
        assert_eq!(pitch(51.0, &[42.0, 30.0, 40.0]), 51.0);
        assert_eq!(pitch(51.0, &[86.0, 42.0, 30.0]), 72.0);
        assert_eq!(pitch(51.0, &[86.0]), 51.0);
        assert_eq!(pitch(51.0, &[]), 51.0);
    }
}
