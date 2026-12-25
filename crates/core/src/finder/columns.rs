use super::Area;
use std::ops::Range;

pub const WIDTH: f32 = 230.0;
pub const ROW: f32 = 22.0;
pub const ROW_RADIUS: f32 = 6.0;
pub const INSET: f32 = 7.0;
pub const ICON_X: f32 = 21.4;
pub const NAME_X: f32 = 33.7;
pub const ARROW_IN: f32 = 16.0;
pub const TOP: f32 = 57.6;
const FOOT: f32 = 6.0;

#[derive(Clone, Copy, Debug)]
pub struct Panes {
    pub n: usize,
    pub w: f32,
}

impl Panes {
    pub fn left(&self, i: usize, scroll: f32) -> f32 {
        WIDTH * i as f32 - scroll
    }

    pub fn most(&self) -> f32 {
        (WIDTH * self.n as f32 - self.w).max(0.0)
    }

    pub fn reveal(&self, i: usize, scroll: f32) -> f32 {
        let left = WIDTH * i as f32;
        let least = (left + WIDTH - self.w).max(0.0);
        scroll.clamp(least.min(left), left).min(self.most())
    }

    pub fn hit(&self, x: f32, scroll: f32) -> Option<usize> {
        let at = ((x + scroll) / WIDTH).floor();
        (at >= 0.0 && (at as usize) < self.n).then_some(at as usize)
    }
}

pub fn row(i: usize) -> Area {
    Area::new(INSET, TOP + ROW * i as f32, WIDTH - 2.0 * INSET, ROW)
}

pub fn height(n: usize) -> f32 {
    TOP + ROW * n as f32 + FOOT
}

pub fn seen(scroll: f32, h: f32, n: usize) -> Range<usize> {
    let at = |y: f32| ((y - TOP) / ROW).floor().max(0.0) as usize;
    at(scroll).min(n)..(at(scroll + h) + 1).min(n)
}

pub fn hit(y: f32, n: usize) -> Option<usize> {
    let at = ((y - TOP) / ROW).floor();
    (at >= 0.0 && (at as usize) < n).then_some(at as usize)
}
