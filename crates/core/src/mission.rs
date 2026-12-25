#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const BAR: f32 = 146.0;
pub const BAR_SHUT: f32 = 40.0;
pub const SPACE_H: f32 = 90.0;
pub const SPACE_TOP: f32 = 28.0;
pub const SPACE_GAP: f32 = 32.0;
pub const RING: f32 = 3.0;
pub const RING_GAP: f32 = 1.0;
pub const LABEL_PX: f32 = 12.0;
pub const PLUS: f32 = 32.0;
pub const BIN: f32 = 20.0;
pub const SIDE: f32 = 17.0;
pub const UNDER_BAR: f32 = 28.0;
pub const OVER_DOCK: f32 = 28.0;
pub const WINDOW_GAP: f32 = 24.0;
const LABEL_Y: f32 = 131.0;
const SHUT_LABEL_GAP: f32 = 14.0;
const BROW_GAP: f32 = 8.0;
const FREE_WINS: f32 = 0.9;
const PLUS_RIGHT: f32 = 18.0;
const PLUS_Y: f32 = 72.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Space(usize),
    Bin(usize),
    Plus,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub w: f32,
    pub count: usize,
    pub open: bool,
    space_w: f32,
    gap: f32,
    brow: f32,
}

impl Rect {
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn grown(&self, by: f32) -> Rect {
        Rect { x: self.x - by, y: self.y - by, w: self.w + 2.0 * by, h: self.h + 2.0 * by }
    }

    fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

impl Bar {
    pub fn new(w: f32, aspect: f32, count: usize, open: bool) -> Bar {
        let n = count.max(1) as f32;
        let space_w = (SPACE_H * aspect).max(1.0);
        let natural = n * space_w + (n - 1.0) * SPACE_GAP;
        let room = w - 2.0 * (2.0 * PLUS_RIGHT + PLUS);
        let k = (room / natural).clamp(0.05, 1.0);
        Bar { w, count, open, space_w: space_w * k, gap: SPACE_GAP * k, brow: 0.0 }
    }

    pub fn under(self, brow: f32) -> Bar {
        Bar { brow, ..self }
    }

    fn slip(&self) -> f32 {
        let clear = if self.open { self.brow + BROW_GAP - SPACE_TOP } else { self.brow + SHUT_LABEL_GAP - BAR_SHUT / 2.0 };
        clear.max(0.0)
    }

    pub fn shut(self) -> Bar {
        Bar { open: false, ..self }
    }

    pub fn height(&self) -> f32 {
        self.slip() + if self.open { BAR } else { BAR_SHUT }
    }

    pub fn space(&self, i: usize) -> Rect {
        let n = self.count.max(1) as f32;
        let total = n * self.space_w + (n - 1.0) * self.gap;
        let h = SPACE_H * self.gap / SPACE_GAP;
        Rect { x: (self.w - total) / 2.0 + i as f32 * (self.space_w + self.gap), y: self.slip() + SPACE_TOP + (SPACE_H - h) / 2.0, w: self.space_w, h }
    }

    pub fn label_y(&self) -> f32 {
        self.slip() + if self.open { LABEL_Y } else { BAR_SHUT / 2.0 }
    }

    pub fn plus(&self) -> Rect {
        Rect { x: self.w - PLUS_RIGHT - PLUS, y: self.slip() + PLUS_Y - PLUS / 2.0, w: PLUS, h: PLUS }
    }

    pub fn bin(&self, i: usize) -> Rect {
        let s = self.space(i);
        Rect { x: s.x - BIN / 2.0, y: s.y - BIN / 2.0, w: BIN, h: BIN }
    }

    pub fn hit(&self, x: f32, y: f32, hover: Option<usize>) -> Option<Spot> {
        if !self.open || y >= self.height() {
            return None;
        }
        if let Some(i) = hover.filter(|i| self.count > 1 && *i < self.count) {
            if self.bin(i).has(x, y) {
                return Some(Spot::Bin(i));
            }
        }
        if self.plus().grown(4.0).has(x, y) {
            return Some(Spot::Plus);
        }
        (0..self.count).find(|i| {
            let s = self.space(*i);
            Rect { h: self.height() - s.y, ..s }.grown(RING + RING_GAP).has(x, y)
        }).map(Spot::Space)
    }
}

fn bounds(rects: &[Rect]) -> Rect {
    let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for q in rects {
        l = l.min(q.x);
        t = t.min(q.y);
        r = r.max(q.x + q.w);
        b = b.max(q.y + q.h);
    }
    Rect { x: l, y: t, w: r - l, h: b - t }
}

fn overlap(a: &Rect, b: &Rect, gap: f32) -> Option<(f32, f32)> {
    let ox = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x) + gap;
    let oy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y) + gap;
    (ox > 0.01 && oy > 0.01).then_some((ox, oy))
}

fn part(rects: &mut [Rect], area: Rect, gap: f32) -> bool {
    const ROUNDS: usize = 300;
    for _ in 0..ROUNDS {
        let mut moved = false;
        for i in 0..rects.len() {
            for j in i + 1..rects.len() {
                let (a, b) = (rects[i], rects[j]);
                let Some((ox, oy)) = overlap(&a, &b, gap) else { continue };
                moved = true;
                let all = bounds(rects);
                let (ca, cb) = (a.center(), b.center());
                let sideways = ox * all.w / (area.w * area.w) <= oy * all.h / (area.h * area.h);
                if sideways {
                    let push = if ca.0 <= cb.0 { ox / 2.0 } else { -ox / 2.0 };
                    rects[i].x -= push;
                    rects[j].x += push;
                } else {
                    let push = if ca.1 <= cb.1 { oy / 2.0 } else { -oy / 2.0 };
                    rects[i].y -= push;
                    rects[j].y += push;
                }
            }
        }
        if !moved {
            return true;
        }
    }
    false
}

fn spread(frames: &[Rect], area: Rect, gap: f32) -> Option<(f32, Vec<Rect>)> {
    let mut k = 1.0f32;
    let mut best = None;
    for _ in 0..6 {
        let mut rects = frames.to_vec();
        if !part(&mut rects, area, gap / k + 0.5) {
            return best;
        }
        let all = bounds(&rects);
        let fit = (area.w / all.w).min(area.h / all.h).min(1.0);
        if fit >= k - 0.0005 {
            let free = (area.w - all.w * k, area.h - all.h * k);
            let settle = |at: f32, lo: f32, room: f32| if k >= 1.0 { at.clamp(lo, lo + room.max(0.0)) } else { lo + room / 2.0 };
            let (x0, y0) = (settle(all.x, area.x, free.0), settle(all.y, area.y, free.1));
            let placed = rects.iter().map(|r| Rect { x: x0 + (r.x - all.x) * k, y: y0 + (r.y - all.y) * k, w: r.w * k, h: r.h * k }).collect();
            best = Some((k, placed));
            return best;
        }
        k = fit * 0.98;
    }
    best
}

fn lines(frames: &[Rect], area: Rect, gap: f32) -> Option<(f32, Vec<Rect>)> {
    let mut order: Vec<usize> = (0..frames.len()).collect();
    order.sort_by(|a, b| frames[*a].center().1.total_cmp(&frames[*b].center().1));
    let mut best: Option<(f32, Vec<Vec<usize>>)> = None;
    for rows in 1..=frames.len() {
        let chunks: Vec<Vec<usize>> = order.chunks(frames.len().div_ceil(rows)).map(|c| {
            let mut c = c.to_vec();
            c.sort_by(|a, b| frames[*a].center().0.total_cmp(&frames[*b].center().0));
            c
        }).collect();
        let mut k = 1.0f32;
        let mut tall = 0.0;
        for c in &chunks {
            let wide: f32 = c.iter().map(|i| frames[*i].w).sum();
            k = k.min((area.w - gap * (c.len() as f32 - 1.0)) / wide);
            tall += c.iter().map(|i| frames[*i].h).fold(0.0, f32::max);
        }
        k = k.min((area.h - gap * (chunks.len() as f32 - 1.0)) / tall);
        if k > 0.0 && best.as_ref().is_none_or(|b| k > b.0) {
            best = Some((k, chunks));
        }
    }
    let (k, chunks) = best?;
    let mut out = frames.to_vec();
    let height = |c: &[usize]| c.iter().map(|i| frames[*i].h * k).fold(0.0, f32::max);
    let total: f32 = chunks.iter().map(|c| height(c)).sum::<f32>() + gap * (chunks.len() as f32 - 1.0);
    let mut y = area.y + (area.h - total) / 2.0;
    for c in &chunks {
        let h = height(c);
        let wide: f32 = c.iter().map(|i| frames[*i].w * k).sum::<f32>() + gap * (c.len() as f32 - 1.0);
        let mut x = area.x + (area.w - wide) / 2.0;
        for i in c {
            let (w, own) = (frames[*i].w * k, frames[*i].h * k);
            out[*i] = Rect { x, y: y + (h - own) / 2.0, w, h: own };
            x += w + gap;
        }
        y += h + gap;
    }
    Some((k, out))
}

pub fn arrange(frames: &[Rect], area: Rect, gap: f32) -> Vec<Rect> {
    let mut order: Vec<usize> = (0..frames.len()).collect();
    order.sort_by(|a, b| {
        let (a, b) = (frames[*a], frames[*b]);
        (a.x + a.y).total_cmp(&(b.x + b.y)).then(a.x.total_cmp(&b.x)).then(a.w.total_cmp(&b.w))
    });
    let sorted: Vec<Rect> = order.iter().map(|i| Rect { w: frames[*i].w.max(1.0), h: frames[*i].h.max(1.0), ..frames[*i] }).collect();
    let mut out = frames.to_vec();
    for (at, i) in settle(&sorted, area, gap).into_iter().zip(order) {
        out[i] = at;
    }
    out
}

fn settle(frames: &[Rect], area: Rect, gap: f32) -> Vec<Rect> {
    if frames.is_empty() {
        return Vec::new();
    }
    match (spread(frames, area, gap), lines(frames, area, gap)) {
        (Some(a), Some(b)) => if a.0 >= b.0 * FREE_WINS { a.1 } else { b.1 },
        (Some(a), None) | (None, Some(a)) => a.1,
        (None, None) => frames.to_vec(),
    }
}

pub fn squeeze(tiles: &[Rect], area: Rect) -> Vec<Rect> {
    if tiles.is_empty() {
        return Vec::new();
    }
    let all = bounds(tiles);
    let k = (area.h / all.h).min(area.w / all.w).min(1.0);
    let cx = all.x + all.w / 2.0;
    let top = (all.y + (all.h - all.h * k) / 2.0).clamp(area.y, (area.y + area.h - all.h * k).max(area.y));
    tiles.iter().map(|t| Rect { x: cx + (t.x - cx) * k, y: top + (t.y - all.y) * k, w: t.w * k, h: t.h * k }).collect()
}

pub fn beside(tiles: &[Rect], at: Option<usize>, dx: i32, dy: i32) -> Option<usize> {
    let Some(here) = at.and_then(|i| tiles.get(i)) else {
        return (!tiles.is_empty()).then_some(0);
    };
    let (cx, cy) = here.center();
    let far = |t: &Rect| {
        let (x, y) = t.center();
        let (along, across) = ((x - cx) * dx as f32 + (y - cy) * dy as f32, (x - cx) * dy as f32 + (y - cy) * dx as f32);
        (along > 1.0).then_some(along + 2.0 * across.abs())
    };
    tiles.iter().enumerate().filter_map(|(i, t)| far(t).map(|d| (i, d))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|b| b.0).or(at)
}

pub fn bin_moves(gone: usize, here: usize) -> (i32, i32) {
    let there = gone as i32 - here as i32;
    if gone == here {
        return (0, 0);
    }
    let landing = gone.saturating_sub(1) as i32;
    let home = if here > gone { here as i32 - 1 } else { here as i32 };
    (there, home - landing)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    from: f32,
    to: f32,
    ms: f32,
}

impl Run {
    pub fn still(at: f32) -> Run {
        Run { from: at, to: at, ms: 0.0 }
    }

    pub fn new(from: f32, to: f32, full_ms: f32) -> Run {
        Run { from, to, ms: full_ms * (to - from).abs() }
    }

    pub fn at(&self, ms: f32) -> f32 {
        if self.done(ms) {
            return self.to;
        }
        let left = 1.0 - (ms / self.ms).clamp(0.0, 1.0);
        self.from + (self.to - self.from) * (1.0 - left * left * left)
    }

    pub fn done(&self, ms: f32) -> bool {
        ms >= self.ms
    }

    pub fn goal(&self) -> f32 {
        self.to
    }
}

pub fn mix(a: Rect, b: Rect, k: f32) -> Rect {
    let m = |a: f32, b: f32| a + (b - a) * k;
    Rect { x: m(a.x, b.x), y: m(a.y, b.y), w: m(a.w, b.w), h: m(a.h, b.h) }
}

pub fn seat(frame: Rect, screen: Rect) -> (Rect, bool) {
    const GRIP: f32 = 16.0;
    let seen = overlap(&frame, &screen, 0.0).is_some_and(|(w, h)| w >= GRIP && h >= GRIP);
    if seen {
        return (frame, true);
    }
    let (cx, cy) = screen.center();
    (Rect { x: cx - frame.w / 2.0, y: cy - frame.h / 2.0, ..frame }, false)
}

pub fn between(screen: (f32, f32), roof: f32, floor: Option<f32>, dpi: f32) -> Rect {
    let top = (roof + UNDER_BAR) * dpi;
    let bottom = floor.unwrap_or(screen.1) - OVER_DOCK * dpi;
    Rect { x: SIDE * dpi, y: top, w: (screen.0 - 2.0 * SIDE * dpi).max(1.0), h: (bottom - top).max(1.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    fn apart(a: &Rect, b: &Rect, gap: f32) -> bool {
        a.x + a.w + gap <= b.x + 0.6 || b.x + b.w + gap <= a.x + 0.6 || a.y + a.h + gap <= b.y + 0.6 || b.y + b.h + gap <= a.y + 0.6
    }

    fn sound(frames: &[Rect], area: Rect, gap: f32) -> Vec<Rect> {
        let out = arrange(frames, area, gap);
        assert_eq!(out.len(), frames.len());
        for (i, a) in out.iter().enumerate() {
            assert!(a.x >= area.x - 0.6 && a.y >= area.y - 0.6 && a.x + a.w <= area.x + area.w + 0.6 && a.y + a.h <= area.y + area.h + 0.6, "{i} {a:?}");
            assert!((a.w / a.h - frames[i].w / frames[i].h).abs() < 0.02, "{i} rasio");
            assert!(a.w <= frames[i].w + 0.1, "{i} membesar");
            for b in &out[i + 1..] {
                assert!(apart(a, b, gap), "{a:?} {b:?}");
            }
        }
        out
    }

    const SPREAD: Rect = Rect { x: 17.0, y: 174.0, w: 1886.0, h: 800.0 };

    #[test]
    fn windows_that_already_fit_stay_where_they_are_in_relation() {
        let out = sound(&[r(100.0, 200.0, 500.0, 400.0), r(1100.0, 260.0, 600.0, 420.0)], SPREAD, 24.0);
        assert!(out[0].x < out[1].x && out[0].y < out[1].y);
        assert!((out[0].w - 500.0).abs() < 0.1);
    }

    #[test]
    fn overlapping_windows_part_but_keep_their_sides() {
        let out = sound(&[r(100.0, 150.0, 900.0, 700.0), r(700.0, 200.0, 1000.0, 700.0), r(300.0, 500.0, 600.0, 400.0)], SPREAD, 24.0);
        assert!(out[0].x < out[1].x);
        assert!(out[2].y > out[0].y);
        let k = out[0].w / 900.0;
        assert!((out[1].w / 1000.0 - k).abs() < 0.01 && k > 0.4, "{k}");
    }

    #[test]
    fn a_pile_of_maximised_windows_opens_into_a_balanced_spread() {
        for n in 1..=12 {
            let out = sound(&vec![r(0.0, 0.0, 1920.0, 1040.0); n], SPREAD, 24.0);
            let rows = (n as f32).sqrt().ceil();
            assert!(out[0].w >= 1920.0 / (rows + 1.6), "{n}: {}", out[0].w);
        }
    }

    #[test]
    fn many_mixed_windows_still_part() {
        let mut frames = Vec::new();
        for i in 0..18 {
            let f = i as f32;
            frames.push(r(f * 37.0 % 900.0, f * 53.0 % 500.0, 300.0 + f * 41.0 % 900.0, 260.0 + f * 29.0 % 500.0));
        }
        sound(&frames, SPREAD, 24.0);
        assert!(arrange(&[], SPREAD, 24.0).is_empty());
    }

    #[test]
    fn the_spaces_bar_measures_like_tahoe() {
        let b = Bar::new(1440.0, 1.6, 4, true);
        assert_eq!(b.height(), 146.0);
        assert_eq!(b.space(0), r(384.0, 28.0, 144.0, 90.0));
        assert_eq!(b.space(3).x, 912.0);
        assert_eq!(b.label_y(), 131.0);
        assert_eq!(b.plus(), r(1390.0, 56.5, 32.0, 32.0));
    }

    #[test]
    fn the_shut_bar_shows_names_only() {
        let b = Bar::new(1440.0, 1.6, 2, false);
        assert_eq!(b.height(), BAR_SHUT);
        assert_eq!(b.label_y(), BAR_SHUT / 2.0);
        assert_eq!(b.hit(720.0, 20.0, None), None);
    }

    #[test]
    fn many_spaces_squeeze_instead_of_running_off() {
        let b = Bar::new(1440.0, 1.6, 14, true);
        assert!(b.space(0).x >= 60.0 && b.space(13).x + b.space(13).w <= b.plus().x, "{:?} {:?}", b.space(0), b.space(13));
        assert!(b.space(1).x >= b.space(0).x + b.space(0).w);
    }

    #[test]
    fn the_bar_finds_spaces_bins_and_the_plus() {
        let b = Bar::new(1440.0, 1.6, 3, true);
        let s = b.space(1);
        assert_eq!(b.hit(s.x + 70.0, s.y + 40.0, None), Some(Spot::Space(1)));
        assert_eq!(b.hit(s.x + 70.0, 131.0, None), Some(Spot::Space(1)));
        assert_eq!(b.hit(s.x + 1.0, s.y + 1.0, Some(1)), Some(Spot::Bin(1)));
        assert_eq!(b.hit(s.x + 1.0, s.y + 1.0, None), Some(Spot::Space(1)));
        assert_eq!(b.hit(1406.0, 72.0, None), Some(Spot::Plus));
        assert_eq!(b.hit(200.0, 72.0, None), None);
        assert_eq!(b.hit(720.0, 160.0, None), None);
        let alone = Bar::new(1440.0, 1.6, 1, true);
        let s = alone.space(0);
        assert_eq!(alone.hit(s.x + 1.0, s.y + 1.0, Some(0)), Some(Spot::Space(0)));
    }

    #[test]
    fn arrow_keys_walk_to_the_nearest_window_on_that_side() {
        let t = [r(0.0, 0.0, 100.0, 100.0), r(200.0, 10.0, 100.0, 100.0), r(20.0, 200.0, 100.0, 100.0)];
        assert_eq!(beside(&t, None, 1, 0), Some(0));
        assert_eq!(beside(&t, Some(0), 1, 0), Some(1));
        assert_eq!(beside(&t, Some(0), 0, 1), Some(2));
        assert_eq!(beside(&t, Some(2), 0, -1), Some(0));
        assert_eq!(beside(&t, Some(1), 1, 0), Some(1));
        assert_eq!(beside(&[], None, 1, 0), None);
    }

    #[test]
    fn throwing_a_space_away_returns_to_where_you_were() {
        assert_eq!(bin_moves(2, 0), (2, -1));
        assert_eq!(bin_moves(0, 2), (-2, 1));
        assert_eq!(bin_moves(1, 1), (0, 0));
        assert_eq!(bin_moves(0, 0), (0, 0));
        assert_eq!(bin_moves(1, 2), (-1, 1));
        assert_eq!(bin_moves(3, 1), (2, -1));
    }

    #[test]
    fn a_growing_bar_only_shrinks_the_spread() {
        let tiles = [r(100.0, 80.0, 800.0, 500.0), r(1000.0, 400.0, 600.0, 500.0)];
        let low = r(17.0, 174.0, 1886.0, 700.0);
        let out = squeeze(&tiles, low);
        let k = out[0].w / 800.0;
        assert!(k < 1.0 && (out[1].w / 600.0 - k).abs() < 0.001);
        assert!(((out[1].x - out[0].x) - 900.0 * k).abs() < 0.1 && ((out[1].y - out[0].y) - 320.0 * k).abs() < 0.1);
        assert!(out.iter().all(|t| t.y >= low.y - 0.1 && t.y + t.h <= low.y + low.h + 0.1));
        let roomy = [r(400.0, 300.0, 300.0, 200.0)];
        assert_eq!(squeeze(&roomy, low), roomy.to_vec());
        assert!(squeeze(&[], low).is_empty());
    }

    #[test]
    fn four_equal_windows_make_two_rows() {
        let stack: Vec<Rect> = (0..4).map(|i| r(360.0 + 60.0 * i as f32, 250.0 + 50.0 * i as f32, 760.0, 480.0)).collect();
        let out = sound(&stack, r(17.0, 68.0, 1886.0, 912.0), 24.0);
        assert!(out[0].w > 680.0, "{out:?}");
        assert!((out[0].y - out[1].y).abs() < 1.0 && (out[2].y - out[3].y).abs() < 1.0);
    }

    #[test]
    fn the_spread_does_not_depend_on_which_window_is_in_front() {
        let stack: Vec<Rect> = (0..4).map(|i| r(360.0 + 60.0 * i as f32, 250.0 + 50.0 * i as f32, 760.0, 480.0)).collect();
        let area = r(17.0, 94.0, 1886.0, 852.0);
        let ahead = arrange(&stack, area, 24.0);
        for order in [[3, 2, 1, 0], [3, 0, 1, 2], [1, 3, 0, 2]] {
            let mixed: Vec<Rect> = order.iter().map(|i| stack[*i]).collect();
            for (at, i) in arrange(&mixed, area, 24.0).iter().zip(order) {
                assert_eq!(*at, ahead[i]);
            }
        }
    }

    #[test]
    fn the_bar_steps_down_below_a_notch() {
        let plain = Bar::new(1440.0, 1.6, 2, true);
        assert_eq!(plain.under(0.0), plain);
        let b = plain.under(32.0);
        assert_eq!((b.height(), b.space(0).y, b.label_y()), (158.0, 40.0, 143.0));
        assert_eq!(b.plus().y, plain.plus().y + 12.0);
        assert_eq!((b.shut().height(), b.shut().label_y()), (66.0, 46.0));
        let s = b.space(1);
        assert_eq!(b.hit(s.x + 5.0, 150.0, None), Some(Spot::Space(1)));
    }

    #[test]
    fn a_run_eases_from_start_to_goal() {
        let run = Run::new(0.0, 1.0, 300.0);
        assert_eq!(run.at(0.0), 0.0);
        assert_eq!(run.at(300.0), 1.0);
        assert_eq!(run.at(900.0), 1.0);
        assert!(run.at(150.0) > 0.5 && run.at(150.0) < 0.95);
        assert!(!run.done(299.0) && run.done(300.0));
        assert!(run.at(100.0) < run.at(200.0));
    }

    #[test]
    fn a_run_turned_around_halfway_takes_only_the_way_back() {
        let back = Run::new(0.25, 0.0, 400.0);
        assert!(!back.done(99.0) && back.done(100.0));
        assert_eq!((back.at(0.0), back.at(100.0), back.goal()), (0.25, 0.0, 0.0));
    }

    #[test]
    fn a_still_run_is_done_at_once() {
        let s = Run::still(1.0);
        assert!(s.done(0.0) && s.at(0.0) == 1.0);
        assert!(Run::new(0.0, 1.0, 0.0).at(0.0) == 1.0);
    }

    #[test]
    fn mixing_moves_every_edge() {
        let (a, b) = (r(0.0, 10.0, 100.0, 50.0), r(100.0, 20.0, 50.0, 25.0));
        assert_eq!(mix(a, b, 0.0), a);
        assert_eq!(mix(a, b, 1.0), b);
        assert_eq!(mix(a, b, 0.5), r(50.0, 15.0, 75.0, 37.5));
    }

    #[test]
    fn a_window_kept_off_screen_starts_from_the_middle() {
        let screen = r(0.0, 0.0, 1920.0, 1080.0);
        assert_eq!(seat(r(100.0, 100.0, 800.0, 600.0), screen), (r(100.0, 100.0, 800.0, 600.0), true));
        assert_eq!(seat(r(-32000.0, -32000.0, 800.0, 600.0), screen), (r(560.0, 240.0, 800.0, 600.0), false));
        assert!(!seat(r(1915.0, 100.0, 800.0, 600.0), screen).1);
    }

    #[test]
    fn windows_spread_between_the_bar_and_the_dock() {
        assert_eq!(between((1920.0, 1080.0), 40.0, Some(1000.0), 1.0), r(17.0, 68.0, 1886.0, 904.0));
        assert_eq!(between((1920.0, 1080.0), 0.0, None, 1.0), r(17.0, 28.0, 1886.0, 1024.0));
        let big = between((2880.0, 1620.0), 146.0, None, 1.5);
        assert_eq!((big.x, big.y), (25.5, 261.0));
    }
}
