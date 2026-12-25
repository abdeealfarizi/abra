pub fn target_index(centers: &[f32], x: f32) -> usize {
    centers.iter().filter(|c| **c < x).count()
}

pub fn move_to<T>(v: &mut Vec<T>, from: usize, to: usize) -> bool {
    if from >= v.len() {
        return false;
    }
    let to = to.min(v.len());
    let dest = if to > from { to - 1 } else { to };
    if dest == from {
        return false;
    }
    let item = v.remove(from);
    v.insert(dest, item);
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tok {
    Pin(usize),
    Sep,
}

pub fn drop_with_separators(tokens: &[Tok], centers: &[f32], from: usize, x: f32) -> Vec<Tok> {
    let Some(p) = tokens.iter().position(|t| *t == Tok::Pin(from)) else { return tokens.to_vec() };
    if centers.len() != tokens.len() {
        return tokens.to_vec();
    }
    let mut rest: Vec<(Tok, f32)> = tokens.iter().copied().zip(centers.iter().copied()).collect();
    rest.remove(p);
    let at = rest.iter().filter(|(_, c)| *c < x).count();
    let mut out: Vec<Tok> = rest.into_iter().map(|(t, _)| t).collect();
    out.insert(at, Tok::Pin(from));
    out.dedup_by(|a, b| *a == Tok::Sep && *b == Tok::Sep);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_counts_centers_to_the_left() {
        let c = [10.0, 30.0, 50.0];
        assert_eq!(target_index(&c, 0.0), 0);
        assert_eq!(target_index(&c, 35.0), 2);
        assert_eq!(target_index(&c, 999.0), 3);
    }

    #[test]
    fn moving_right_and_left_works() {
        let mut v = vec!['a', 'b', 'c', 'd'];
        assert!(move_to(&mut v, 0, 3));
        assert_eq!(v, ['b', 'c', 'a', 'd']);
        assert!(move_to(&mut v, 3, 0));
        assert_eq!(v, ['d', 'b', 'c', 'a']);
    }

    #[test]
    fn dropping_in_place_changes_nothing() {
        let mut v = vec![1, 2, 3];
        assert!(!move_to(&mut v, 1, 1));
        assert!(!move_to(&mut v, 1, 2));
        assert_eq!(v, [1, 2, 3]);
        assert!(!move_to(&mut v, 9, 0));
    }

    use Tok::{Pin as P, Sep as S};

    fn row() -> (Vec<Tok>, Vec<f32>) {
        let t = vec![P(0), P(1), S, P(2), S, P(3), P(4)];
        let c = (0..t.len()).map(|i| i as f32 * 10.0).collect();
        (t, c)
    }

    #[test]
    fn dragging_right_across_zero_one_two_separators() {
        let (t, c) = row();
        assert_eq!(drop_with_separators(&t, &c, 0, 15.0), [P(1), P(0), S, P(2), S, P(3), P(4)]);
        assert_eq!(drop_with_separators(&t, &c, 0, 25.0), [P(1), S, P(0), P(2), S, P(3), P(4)]);
        assert_eq!(drop_with_separators(&t, &c, 0, 45.0), [P(1), S, P(2), S, P(0), P(3), P(4)]);
    }

    #[test]
    fn dragging_left_across_zero_one_two_separators() {
        let (t, c) = row();
        assert_eq!(drop_with_separators(&t, &c, 4, 45.0), [P(0), P(1), S, P(2), S, P(4), P(3)]);
        assert_eq!(drop_with_separators(&t, &c, 4, 25.0), [P(0), P(1), S, P(4), P(2), S, P(3)]);
        assert_eq!(drop_with_separators(&t, &c, 4, 15.0), [P(0), P(1), P(4), S, P(2), S, P(3)]);
    }

    #[test]
    fn dropping_just_left_or_right_of_a_separator_picks_that_side() {
        let (t, c) = row();
        assert_eq!(drop_with_separators(&t, &c, 3, 19.0), [P(0), P(1), P(3), S, P(2), S, P(4)]);
        assert_eq!(drop_with_separators(&t, &c, 3, 21.0), [P(0), P(1), S, P(3), P(2), S, P(4)]);
    }

    #[test]
    fn separators_stay_put_when_their_pin_moves() {
        let (t, c) = row();
        assert_eq!(drop_with_separators(&t, &c, 1, 55.0), [P(0), S, P(2), S, P(3), P(1), P(4)]);
        assert_eq!(drop_with_separators(&t, &c, 1, 12.0), t);
    }

    #[test]
    fn trailing_separator_stays_and_accepts_drops_on_both_sides() {
        let t = [P(0), P(1), S];
        let c = [0.0, 10.0, 20.0];
        assert_eq!(drop_with_separators(&t, &c, 0, 25.0), [P(1), S, P(0)]);
        assert_eq!(drop_with_separators(&t, &c, 1, 25.0), [P(0), S, P(1)]);
        assert_eq!(drop_with_separators(&t, &c, 0, 15.0), [P(1), P(0), S]);
    }

    #[test]
    fn leading_separator_stays_and_accepts_drops_on_both_sides() {
        assert_eq!(drop_with_separators(&[P(0), S], &[0.0, 10.0], 0, 15.0), [S, P(0)]);
        let t = [S, P(0), P(1)];
        let c = [0.0, 10.0, 20.0];
        assert_eq!(drop_with_separators(&t, &c, 1, -5.0), [P(1), S, P(0)]);
        assert_eq!(drop_with_separators(&t, &c, 1, 5.0), [S, P(1), P(0)]);
    }

    #[test]
    fn only_adjacent_separators_collapse() {
        let t = [P(0), S, P(1), S, P(2)];
        let c = [0.0, 10.0, 20.0, 30.0, 40.0];
        assert_eq!(drop_with_separators(&t, &c, 1, 5.0), [P(0), P(1), S, P(2)]);
        assert_eq!(drop_with_separators(&t, &c, 1, 99.0), [P(0), S, P(2), P(1)]);
        assert_eq!(drop_with_separators(&t, &c, 9, 5.0), t);
    }

    #[test]
    fn to_beyond_the_end_appends() {
        let mut v = vec![1, 2, 3];
        assert!(move_to(&mut v, 0, 99));
        assert_eq!(v, [2, 3, 1]);
    }
}
