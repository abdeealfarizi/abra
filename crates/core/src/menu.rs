pub type Rect = (i32, i32, i32, i32);

pub const PAD: f32 = 5.0;
pub const ROW_H: f32 = 24.0;
pub const SEPARATOR_H: f32 = 11.0;
pub const SEPARATOR_INSET: f32 = 16.0;
pub const RADIUS: f32 = 13.0;
pub const TEXT: f32 = 13.0;
pub const EDGE: f32 = 17.0;
const MARK_W: f32 = 13.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Columns {
    pub mark: f32,
    pub bare: f32,
    pub icon: f32,
    pub text: f32,
}

pub fn columns(marks: bool, icons: bool) -> Columns {
    let shift = if marks { MARK_W } else { 0.0 };
    let bare = EDGE + shift;
    Columns { mark: 16.0, bare, icon: 25.0 + shift, text: if icons { 42.0 + shift } else { bare } }
}

pub fn flyout(parent: Rect, row_y: i32, size: (i32, i32), area: Rect, overlap: i32) -> (i32, i32) {
    let right = parent.0 + parent.2 - overlap;
    let left = parent.0 + overlap - size.0;
    let edge = area.0 + area.2;
    let x = if right + size.0 <= edge {
        right
    } else if left >= area.0 {
        left
    } else {
        (edge - size.0).max(area.0)
    };
    (x, row_y.min(area.1 + area.3 - size.1).max(area.1))
}

pub fn step(usable: &[bool], from: Option<usize>, down: bool) -> Option<usize> {
    let n = usable.len();
    let start = match (from, down) {
        (Some(i), _) => i,
        (None, true) => n.checked_sub(1)?,
        (None, false) => 0,
    };
    (1..=n).map(|k| if down { (start + k) % n } else { (start + n - k % n) % n }).find(|i| usable[*i])
}

pub fn nest<T>(flat: Vec<(u8, T)>, attach: &impl Fn(&mut T, Vec<T>)) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    let mut it = flat.into_iter().peekable();
    let Some(base) = it.peek().map(|f| f.0) else { return out };
    while let Some((depth, item)) = it.next() {
        if depth <= base {
            out.push(item);
            continue;
        }
        let mut group = vec![(depth, item)];
        while let Some(next) = it.next_if(|f| f.0 > base) {
            group.push(next);
        }
        let kids = nest(group, attach);
        if let Some(parent) = out.last_mut() {
            attach(parent, kids);
        }
    }
    out
}

pub const GLOW: u8 = 199;

pub fn glow(accent: [u8; 3]) -> [u8; 3] {
    let top = accent.iter().copied().max().unwrap_or(0).max(1) as f32;
    accent.map(|v| (top * 0.98 * (v as f32 / top).powf(1.2)).round() as u8)
}

pub fn ink_on(rgb: [u8; 3]) -> [u8; 3] {
    let lin = |v: u8| (v as f32 / 255.0).powf(2.2);
    let bright = 0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2]);
    if bright > 0.6 { [24, 24, 28] } else { [255, 255, 255] }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = (0, 0, 1920, 1080);

    #[test]
    fn the_hot_row_looks_like_the_tahoe_photo() {
        let over = |under: [u8; 3]| {
            let (g, a) = (glow([10, 132, 255]), GLOW as f32 / 255.0);
            [0, 1, 2].map(|k| g[k] as f32 * a + under[k] as f32 * (1.0 - a))
        };
        let (bright, dim) = (over([226, 246, 255]), over([186, 195, 211]));
        for (got, want) in bright.iter().zip([56.0, 142.0, 250.0]) {
            assert!((got - want).abs() < 7.0, "{bright:?}");
        }
        for (got, want) in dim.iter().zip([25.0, 119.0, 226.0]) {
            assert!((got - want).abs() < 24.0, "{dim:?}");
        }
        assert!(bright[1] - dim[1] > 8.0);
        assert_eq!(glow([0, 0, 0]), [0, 0, 0]);
        assert_eq!(glow([255, 255, 255]), [250, 250, 250]);
    }

    #[test]
    fn submenu_opens_beside_its_row() {
        assert_eq!(flyout((100, 100, 200, 300), 180, (150, 120), SCREEN, 4), (296, 180));
    }

    #[test]
    fn submenu_flips_left_at_the_screen_edge() {
        assert_eq!(flyout((1700, 100, 200, 300), 180, (150, 120), SCREEN, 4), (1554, 180));
    }

    #[test]
    fn submenu_stays_on_its_screen() {
        assert_eq!(flyout((100, 900, 200, 170), 1040, (150, 200), SCREEN, 4), (296, 880));
        let narrow = (0, 0, 300, 200);
        let (x, y) = flyout((50, 0, 200, 200), 0, (280, 400), narrow, 4);
        assert_eq!((x, y), (20, 0));
    }

    #[test]
    fn arrow_keys_skip_separators_and_wrap() {
        let rows = [true, false, true, true];
        assert_eq!(step(&rows, None, true), Some(0));
        assert_eq!(step(&rows, None, false), Some(3));
        assert_eq!(step(&rows, Some(0), true), Some(2));
        assert_eq!(step(&rows, Some(2), false), Some(0));
        assert_eq!(step(&rows, Some(3), true), Some(0));
        assert_eq!(step(&rows, Some(0), false), Some(3));
        assert_eq!(step(&[false, false], None, true), None);
        assert_eq!(step(&[], None, true), None);
    }

    #[test]
    fn flat_entries_become_a_tree() {
        #[derive(Debug, PartialEq)]
        struct Node(&'static str, Vec<Node>);
        let flat = [(0, "Baru"), (0, "Buka Dengan"), (1, "Teks"), (1, "Lainnya"), (2, "Pilih"), (1, "Atur"), (0, "Tutup")];
        let tree = nest(flat.into_iter().map(|(d, n)| (d, Node(n, vec![]))).collect(), &|p: &mut Node, kids| p.1 = kids);
        let names: Vec<_> = tree.iter().map(|n| n.0).collect();
        assert_eq!(names, ["Baru", "Buka Dengan", "Tutup"]);
        let inner: Vec<_> = tree[1].1.iter().map(|n| n.0).collect();
        assert_eq!(inner, ["Teks", "Lainnya", "Atur"]);
        assert_eq!(tree[1].1[1].1[0].0, "Pilih");
    }

    #[test]
    fn columns_match_the_measured_tahoe_menus() {
        let plain = columns(false, false);
        assert_eq!(plain.text, 17.0);
        let icons = columns(false, true);
        assert_eq!((icons.bare, icons.icon, icons.text), (17.0, 25.0, 42.0));
    }

    #[test]
    fn check_marks_get_their_own_column_before_icons() {
        let both = columns(true, true);
        let icons = columns(false, true);
        assert!(both.mark < both.icon && both.icon < both.text);
        assert_eq!(both.icon - icons.icon, both.text - icons.text);
        assert_eq!(columns(true, false).text, columns(true, false).bare);
    }

    #[test]
    fn highlighted_text_stays_legible_on_every_accent() {
        assert_eq!(ink_on([10, 132, 255]), [255, 255, 255]);
        assert_eq!(ink_on([48, 209, 88]), [255, 255, 255]);
        assert_eq!(ink_on([255, 204, 0]), [24, 24, 28]);
        assert_eq!(ink_on([255, 255, 255]), [24, 24, 28]);
    }
}
