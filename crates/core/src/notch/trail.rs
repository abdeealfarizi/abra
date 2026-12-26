use super::scene::Rect;

const OVERSHOOT: f32 = 0.05;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Trail {
    now: Option<Rect>,
    swept: Option<Rect>,
}

impl Trail {
    pub fn step(&mut self, to: Rect) -> Rect {
        let past = beyond(self.now.unwrap_or(to), to);
        let room = cover(cover(self.swept.unwrap_or(to), to), past);
        (self.now, self.swept) = (Some(to), Some(room));
        room
    }

    pub fn rest(&mut self, at: Rect) -> Rect {
        (self.now, self.swept) = (Some(at), Some(at));
        at
    }

    pub fn swept(&self) -> Option<Rect> {
        self.swept
    }
}

fn cover(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.0.min(b.0), a.1.min(b.1));
    (x, y, (a.0 + a.2).max(b.0 + b.2) - x, (a.1 + a.3).max(b.1 + b.3) - y)
}

fn beyond(from: Rect, to: Rect) -> Rect {
    let past = |a: f32, b: f32| b + (b - a) * OVERSHOOT;
    let (x, y) = (past(from.0, to.0), past(from.1, to.1));
    (x, y, past(from.0 + from.2, to.0 + to.2) - x, past(from.1 + from.3, to.1 + to.3) - y)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MUSIC: Rect = (100.0, 0.0, 800.0, 400.0);
    const FOCUS: Rect = (200.0, 0.0, 600.0, 360.0);

    fn holds(outer: Rect, inner: Rect) -> bool {
        outer.0 <= inner.0 && outer.1 <= inner.1 && outer.0 + outer.2 >= inner.0 + inner.2 && outer.1 + outer.3 >= inner.1 + inner.3
    }

    #[test]
    fn a_shape_seen_for_the_first_time_is_cut_exactly() {
        assert_eq!(Trail::default().step(FOCUS), FOCUS);
    }

    #[test]
    fn a_shrinking_shape_keeps_its_old_room_until_it_rests() {
        let mut t = Trail::default();
        t.rest(MUSIC);
        assert!(holds(t.step(FOCUS), MUSIC));
        assert_eq!(t.rest(FOCUS), FOCUS);
        assert_eq!(t.step(FOCUS), FOCUS);
    }

    #[test]
    fn asking_again_halfway_does_not_cut_the_old_room() {
        let mut t = Trail::default();
        t.rest(MUSIC);
        let first = t.step(FOCUS);
        assert_eq!(t.step(FOCUS), first);
        assert!(holds(first, MUSIC));
    }

    #[test]
    fn a_growing_shape_has_room_for_the_spring_to_overshoot() {
        let mut t = Trail::default();
        t.rest(FOCUS);
        let r = t.step(MUSIC);
        assert!(r.0 < MUSIC.0 && r.0 + r.2 > MUSIC.0 + MUSIC.2 && r.1 + r.3 > MUSIC.1 + MUSIC.3);
        assert_eq!(r.1, 0.0);
    }

    #[test]
    fn a_moving_button_is_covered_along_the_whole_way() {
        let (from, to) = ((500.0, 418.0, 46.0, 46.0), (440.0, 378.0, 110.0, 46.0));
        let mut t = Trail::default();
        t.rest(from);
        let r = t.step(to);
        assert!(holds(r, from) && holds(r, to));
    }

    #[test]
    fn turning_back_halfway_covers_every_place_it_has_been() {
        let mut t = Trail::default();
        t.rest(MUSIC);
        t.step(FOCUS);
        let r = t.step((300.0, 0.0, 400.0, 500.0));
        assert!(holds(r, MUSIC) && holds(r, (300.0, 0.0, 400.0, 500.0)));
    }
}
