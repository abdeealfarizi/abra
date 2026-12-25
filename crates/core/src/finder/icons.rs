use super::Area;
use std::ops::Range;

pub const PITCH_X: f32 = 112.0;
pub const PITCH_Y: f32 = 118.0;
pub const ICON: f32 = 64.0;
pub const BOX: f32 = 72.0;
pub const BOX_RADIUS: f32 = 6.0;
pub const LABEL_W: f32 = 104.0;
pub const LABEL_H: f32 = 16.0;
pub const LABEL_DOWN: f32 = 46.7;
pub const TEXT: f32 = 12.0;
const FIRST: (f32, f32) = (64.5, 98.0);
const FOOT: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Icons {
    pub n: usize,
    pub cols: usize,
}

impl Icons {
    pub fn lay(w: f32, n: usize) -> Icons {
        let left = FIRST.0 - PITCH_X / 2.0;
        Icons { n, cols: ((w - left) / PITCH_X).floor().max(1.0) as usize }
    }

    fn centre(&self, i: usize) -> (f32, f32) {
        (FIRST.0 + PITCH_X * (i % self.cols) as f32, FIRST.1 + PITCH_Y * (i / self.cols) as f32)
    }

    pub fn icon(&self, i: usize) -> Area {
        let (x, y) = self.centre(i);
        Area::around(x, y, ICON, ICON)
    }

    pub fn frame(&self, i: usize) -> Area {
        let (x, y) = self.centre(i);
        Area::around(x, y, BOX, BOX)
    }

    pub fn label(&self, i: usize) -> (f32, f32) {
        let (x, y) = self.centre(i);
        (x, y + LABEL_DOWN)
    }

    fn words(&self, i: usize, wide: f32) -> Area {
        let (x, y) = self.label(i);
        Area::new(x - wide / 2.0, y - LABEL_H / 2.0, wide, 2.0 * LABEL_H)
    }

    pub fn height(&self) -> f32 {
        let rows = self.n.div_ceil(self.cols);
        if rows == 0 { 0.0 } else { FIRST.1 + PITCH_Y * (rows - 1) as f32 + LABEL_DOWN + 1.5 * LABEL_H + FOOT }
    }

    pub fn seen(&self, scroll: f32, h: f32) -> Range<usize> {
        let row = |y: f32| ((y - FIRST.1 + PITCH_Y / 2.0) / PITCH_Y).floor().max(0.0) as usize;
        let from = (row(scroll) * self.cols).min(self.n);
        from..((row(scroll + h) + 1) * self.cols).min(self.n)
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        let col = ((x - FIRST.0) / PITCH_X + 0.5).floor();
        let row = ((y - FIRST.1 + PITCH_Y / 2.0) / PITCH_Y).floor();
        if col < 0.0 || row < 0.0 || col as usize >= self.cols {
            return None;
        }
        let i = row as usize * self.cols + col as usize;
        (i < self.n && (self.frame(i).holds(x, y) || self.words(i, LABEL_W).holds(x, y))).then_some(i)
    }

    pub fn caught(&self, band: Area) -> Vec<usize> {
        self.seen(band.y, band.h).filter(|i| band.meets(&self.frame(*i)) || band.meets(&self.words(*i, ICON))).collect()
    }

    pub fn step(&self, from: usize, dx: i32, dy: i32) -> usize {
        let last = self.n.saturating_sub(1);
        let to = from as i64 + dx as i64 + dy as i64 * self.cols as i64;
        if to < 0 {
            return if dy < 0 { from } else { 0 };
        }
        let to = to as usize;
        if to <= last {
            return to;
        }
        if dy > 0 && from / self.cols == last / self.cols { from } else { last }
    }
}
