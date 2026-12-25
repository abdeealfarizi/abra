pub const ICON: f32 = 128.0;
pub const GAP: f32 = 6.0;
pub const PAD: f32 = 23.5;
pub const NAME_ROOM: f32 = 23.0;
pub const NAME_PX: f32 = 13.0;
pub const RADIUS: f32 = 58.0;
pub const PICK: f32 = 120.0;
pub const PICK_RADIUS: f32 = 32.0;
pub const EDGE: f32 = 20.0;
const NAME_LIFT: f32 = 15.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub count: usize,
    pub scale: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Next,
    Back,
    First,
    Last,
    Quit,
    Hide,
    Windows,
    Cancel,
    Take,
}

impl Row {
    pub fn new(count: usize, room: f32) -> Row {
        let n = count.max(1) as f32;
        let natural = 2.0 * PAD + n * ICON + (n - 1.0) * GAP;
        let scale = ((room - 2.0 * EDGE) / natural).clamp(0.01, 1.0);
        Row { count, scale, w: natural * scale, h: (PAD + ICON) * scale + NAME_ROOM }
    }

    pub fn icon(&self, i: usize) -> (f32, f32, f32) {
        let k = self.scale;
        ((PAD + i as f32 * (ICON + GAP)) * k, PAD * k, ICON * k)
    }

    pub fn pick(&self, i: usize) -> (f32, f32, f32) {
        let (x, y, s) = self.icon(i);
        let side = PICK * self.scale;
        (x + (s - side) / 2.0, y + (s - side) / 2.0, side)
    }

    pub fn radius(&self) -> f32 {
        (RADIUS * self.scale).max(NAME_ROOM).min(self.h / 2.0)
    }

    pub fn name_y(&self) -> f32 {
        self.h - NAME_LIFT
    }

    pub fn name_margin(&self) -> f32 {
        self.radius() * 0.6
    }

    pub fn name_x(&self, i: usize, width: f32) -> f32 {
        let (x, _, s) = self.icon(i);
        let low = self.name_margin();
        (x + (s - width) / 2.0).min(self.w - low - width).max(low)
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        if y < 0.0 || y >= self.h {
            return None;
        }
        let half = GAP * self.scale / 2.0;
        (0..self.count).find(|i| {
            let (left, _, s) = self.icon(*i);
            x >= left - half && x < left + s + half
        })
    }
}

pub fn key(vk: u16, shift: bool) -> Option<Key> {
    Some(match vk {
        0x09 if shift => Key::Back,
        0x09 | 0x27 => Key::Next,
        0x25 | 0xC0 => Key::Back,
        0x24 => Key::First,
        0x23 => Key::Last,
        0x51 => Key::Quit,
        0x48 => Key::Hide,
        0x26 | 0x28 => Key::Windows,
        0x1B | 0xBE => Key::Cancel,
        0x0D => Key::Take,
        _ => return None,
    })
}

pub fn step(at: usize, len: usize, forward: bool, held: bool) -> usize {
    if len == 0 {
        return 0;
    }
    let last = len - 1;
    let at = at.min(last);
    match (forward, held) {
        (true, true) => (at + 1).min(last),
        (true, false) => (at + 1) % len,
        (false, true) => at.saturating_sub(1),
        (false, false) => (at + last) % len,
    }
}

pub fn after_removal(at: usize, gone: usize, left: usize) -> Option<usize> {
    if left == 0 {
        return None;
    }
    let at = if gone < at { at - 1 } else { at };
    Some(at.min(left - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.51
    }

    #[test]
    fn three_apps_measure_like_the_tahoe_panel() {
        let r = Row::new(3, 1440.0);
        assert!(near(r.w, 443.0) && near(r.h, 174.5), "{r:?}");
        assert_eq!(r.icon(0), (PAD, PAD, ICON));
        assert!(near(r.icon(1).0 - r.icon(0).0, 134.0));
        let (x, y, s) = r.pick(1);
        assert!(near(s, 120.0) && near(y, 27.5) && near(x + s / 2.0, r.icon(1).0 + 64.0));
        assert!(near(r.name_y(), 159.0));
        assert_eq!(r.radius(), RADIUS);
    }

    #[test]
    fn many_apps_shrink_until_the_panel_fits_the_screen() {
        let r = Row::new(20, 1440.0);
        assert!(r.w <= 1440.0 - 2.0 * EDGE + 0.01 && r.w > 1380.0, "{r:?}");
        let (x, _, s) = r.icon(19);
        assert!(s < ICON && near(r.w - (x + s), r.icon(0).0));
        assert!(near(r.h - (r.icon(0).1 + s), NAME_ROOM));
        assert!(Row::new(400, 1440.0).icon(0).2 > 0.0);
    }

    #[test]
    fn a_long_name_stays_inside_the_panel() {
        let r = Row::new(3, 1440.0);
        assert!(near(r.name_x(1, 41.0) + 20.5, r.icon(1).0 + 64.0));
        assert!(r.name_x(0, 260.0) >= r.name_margin());
        assert!(r.name_x(2, 260.0) + 260.0 <= r.w - r.name_margin() + 0.01);
        assert!(near(r.name_x(1, 900.0), r.name_margin()));
    }

    #[test]
    fn pointer_finds_the_icon_under_it() {
        let r = Row::new(3, 1440.0);
        for i in 0..3 {
            let (x, y, s) = r.icon(i);
            assert_eq!(r.hit(x + s / 2.0, y + s / 2.0), Some(i));
        }
        assert_eq!(r.hit(3.0, 80.0), None);
        assert_eq!(r.hit(r.w - 3.0, 80.0), None);
        assert_eq!(r.hit(100.0, -1.0), None);
        assert_eq!(r.hit(100.0, r.h + 1.0), None);
        assert_eq!(Row::new(0, 1440.0).hit(10.0, 10.0), None);
    }

    #[test]
    fn keys_follow_the_mac_switcher() {
        assert_eq!(key(0x09, false), Some(Key::Next));
        assert_eq!(key(0x09, true), Some(Key::Back));
        assert_eq!(key(0x27, false), Some(Key::Next));
        assert_eq!(key(0x25, false), Some(Key::Back));
        assert_eq!(key(0xC0, false), Some(Key::Back));
        assert_eq!(key(0x24, false), Some(Key::First));
        assert_eq!(key(0x23, false), Some(Key::Last));
        assert_eq!(key(0x51, false), Some(Key::Quit));
        assert_eq!(key(0x48, false), Some(Key::Hide));
        assert_eq!(key(0x26, false), Some(Key::Windows));
        assert_eq!(key(0x28, false), Some(Key::Windows));
        assert_eq!(key(0x1B, false), Some(Key::Cancel));
        assert_eq!(key(0xBE, false), Some(Key::Cancel));
        assert_eq!(key(0x0D, false), Some(Key::Take));
        assert_eq!(key(0x41, false), None);
    }

    #[test]
    fn a_new_press_wraps_but_a_held_key_stops_at_the_end() {
        assert_eq!(step(0, 3, true, false), 1);
        assert_eq!(step(2, 3, true, false), 0);
        assert_eq!(step(2, 3, true, true), 2);
        assert_eq!(step(0, 3, false, false), 2);
        assert_eq!(step(0, 3, false, true), 0);
        assert_eq!(step(0, 0, true, false), 0);
    }

    #[test]
    fn quitting_an_app_keeps_the_choice_on_its_neighbour() {
        assert_eq!(after_removal(1, 1, 2), Some(1));
        assert_eq!(after_removal(2, 2, 2), Some(1));
        assert_eq!(after_removal(2, 0, 2), Some(1));
        assert_eq!(after_removal(0, 2, 2), Some(0));
        assert_eq!(after_removal(0, 0, 0), None);
    }
}
