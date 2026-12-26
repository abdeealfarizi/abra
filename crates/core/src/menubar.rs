#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: u32,
    pub width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub id: u32,
    pub x: f32,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    pub left: f32,
    pub right: f32,
}

pub const BAR_H: f32 = 30.0;
pub const PILL_H: f32 = 22.0;
pub const LOGO_W: f32 = 44.0;
pub const ICON_W: f32 = 34.0;
pub const BATTERY_W: f32 = 42.0;
pub const EDGE: f32 = 5.0;
pub const CLOCK_PAD: f32 = 14.0;

const BRIGHT_WALLPAPER: f32 = 165.0;

pub fn ink_is_dark(bgra: &[u8]) -> bool {
    let (sum, n) = bgra.as_chunks::<4>().0.iter().fold((0.0f32, 0u32), |(s, n), p| (s + 0.0722 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.2126 * p[2] as f32, n + 1));
    n > 0 && sum / n as f32 > BRIGHT_WALLPAPER
}

pub fn layout(screen_w: f32, margin: f32, left: &[Item], right: &[Item], gap: Option<Gap>) -> (Vec<Placed>, Vec<Placed>) {
    let left_limit = gap.map(|g| g.left - margin).unwrap_or(screen_w - margin);
    let mut l_out = Vec::new();
    let mut x = margin;
    for it in left {
        if x + it.width > left_limit {
            break;
        }
        l_out.push(Placed { id: it.id, x, w: it.width });
        x += it.width;
    }
    let right_limit = gap.map(|g| g.right + margin).unwrap_or(margin);
    let mut r_out = Vec::new();
    let mut rx = screen_w - margin;
    for it in right {
        if rx - it.width < right_limit {
            break;
        }
        rx -= it.width;
        r_out.push(Placed { id: it.id, x: rx, w: it.width });
    }
    (l_out, r_out)
}

pub fn hit(placed: &[Placed], x: f32) -> Option<u32> {
    placed.iter().find(|p| x >= p.x && x < p.x + p.w).map(|p| p.id)
}

pub fn handed(under: Option<u32>, from: u32) -> Option<u32> {
    under.filter(|id| *id != from)
}

pub fn bar_height(dpi: f32, notch_height_dp: Option<f32>) -> f32 {
    (notch_height_dp.unwrap_or(BAR_H) * dpi).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(ws: &[f32]) -> Vec<Item> {
        ws.iter().enumerate().map(|(i, w)| Item { id: i as u32, width: *w }).collect()
    }

    #[test]
    fn bar_text_turns_dark_only_on_bright_wallpapers() {
        let strip = |b: u8, g: u8, r: u8| [b, g, r, 255].repeat(64);
        assert!(!ink_is_dark(&strip(179, 122, 36)), "langit biru bawaan Tahoe memakai teks putih");
        assert!(!ink_is_dark(&strip(20, 20, 20)));
        assert!(ink_is_dark(&strip(250, 250, 250)));
        assert!(ink_is_dark(&strip(200, 225, 235)));
        assert!(!ink_is_dark(&[]));
    }

    #[test]
    fn a_click_that_closes_one_panel_opens_the_other_item() {
        assert_eq!(handed(Some(7), 9), Some(7));
        assert_eq!(handed(Some(9), 9), None);
        assert_eq!(handed(None, 9), None);
    }

    #[test]
    fn no_gap_places_everything() {
        let (l, r) = layout(1000.0, 10.0, &items(&[40.0, 60.0]), &items(&[30.0, 30.0]), None);
        assert_eq!(l.iter().map(|p| p.id).collect::<Vec<_>>(), vec![0, 1]);
        assert_eq!(l[1].x, 50.0);
        assert_eq!(r[0].x, 960.0);
        assert_eq!(r[1].x, 930.0);
    }

    #[test]
    fn left_items_hidden_before_notch() {
        let gap = Gap { left: 200.0, right: 400.0 };
        let (l, _) = layout(1000.0, 10.0, &items(&[60.0, 60.0, 60.0, 60.0]), &[], Some(gap));
        assert_eq!(l.len(), 3);
    }

    #[test]
    fn right_items_stop_at_notch() {
        let gap = Gap { left: 100.0, right: 900.0 };
        let (_, r) = layout(1000.0, 10.0, &[], &items(&[40.0, 40.0, 40.0]), Some(gap));
        assert_eq!(r.len(), 2);
    }

    #[test]
    fn hit_finds_item() {
        let (l, _) = layout(1000.0, 10.0, &items(&[40.0, 60.0]), &[], None);
        assert_eq!(hit(&l, 15.0), Some(0));
        assert_eq!(hit(&l, 60.0), Some(1));
        assert_eq!(hit(&l, 500.0), None);
    }

    #[test]
    fn bar_height_matches_notch_when_present() {
        assert_eq!(bar_height(1.25, Some(32.0)), 40.0);
        assert_eq!(bar_height(1.0, None), 30.0);
        assert_eq!(bar_height(1.5, None), 45.0);
    }
}
