pub const DRAG_START: f32 = 4.0;
const THROW: f32 = 90.0;
const AWAY: f32 = 460.0;
const TILT_MAX: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Open,
    Toss,
    Back,
}

pub fn let_go(dx: f32, moved: bool, inside: bool) -> Fate {
    match (moved, inside) {
        (false, true) => Fate::Open,
        (true, _) if release(dx).is_some() => Fate::Toss,
        _ => Fate::Back,
    }
}

pub fn release(dx: f32) -> Option<f32> {
    (dx.abs() > THROW).then_some(AWAY * dx.signum())
}

pub fn tilt(dx: f32) -> f32 {
    (dx / 40.0).clamp(-TILT_MAX, TILT_MAX)
}

pub fn back(depth: usize) -> (f32, f32, f32) {
    match depth {
        0 => (0.0, 1.0, 1.0),
        1 => (12.0, 0.94, 0.65),
        2 => (23.0, 0.88, 0.35),
        _ => (23.0, 0.88, 0.0),
    }
}

pub fn shade(rgb: [u8; 3]) -> [u8; 3] {
    let base = [0x1b_u8, 0x1b, 0x1e];
    std::array::from_fn(|i| (rgb[i] as f32 * 0.3 + base[i] as f32 * 0.7).round() as u8)
}

pub fn stack(newest_first: &[u32], held: Option<u32>) -> Vec<u32> {
    let held = held.filter(|h| newest_first.contains(h));
    held.into_iter().chain(newest_first.iter().copied().filter(|id| Some(*id) != held)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_clear_swipe_throws_a_card_away() {
        assert_eq!([release(0.0), release(90.0), release(91.0), release(-91.0)], [None, None, Some(460.0), Some(-460.0)]);
    }

    #[test]
    fn cards_tilt_with_the_hand_and_wait_behind() {
        assert_eq!([tilt(80.0), tilt(-900.0), tilt(900.0)], [2.0, -9.0, 9.0]);
        assert_eq!([back(0), back(1), back(2)], [(0.0, 1.0, 1.0), (12.0, 0.94, 0.65), (23.0, 0.88, 0.35)]);
        assert_eq!(back(7).2, 0.0);
    }

    #[test]
    fn a_new_message_does_not_replace_the_card_being_held() {
        assert_eq!(stack(&[9, 7, 5], Some(5)), [5, 9, 7]);
        assert_eq!(stack(&[9, 7], Some(5)), [9, 7]);
        assert_eq!(stack(&[9, 7], None), [9, 7]);
    }

    #[test]
    fn a_card_takes_a_third_of_its_app_colour() {
        assert_eq!(shade([0x25, 0xb3, 0x5a]), [30, 73, 48]);
        assert_eq!(shade([0x1b, 0x1b, 0x1e]), [0x1b, 0x1b, 0x1e]);
    }

    #[test]
    fn a_card_opens_only_when_let_go_where_it_was_pressed() {
        assert_eq!(let_go(0.0, false, true), Fate::Open);
        assert_eq!(let_go(1.0, false, false), Fate::Back);
        assert_eq!(let_go(400.0, true, false), Fate::Toss);
        assert_eq!(let_go(-400.0, true, true), Fate::Toss);
        assert_eq!(let_go(10.0, true, true), Fate::Back);
    }
}
