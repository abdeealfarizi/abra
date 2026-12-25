use super::Area;
use std::ops::Range;

pub const PITCH: f32 = 95.5;
pub const THUMB: f32 = 48.0;
pub const BOX: f32 = 54.0;
pub const INFO: f32 = 241.0;
pub const LABEL_DOWN: f32 = 38.0;
pub const LABEL_W: f32 = 88.0;
const FIRST: f32 = 50.0;
const UP: f32 = 64.0;
const STAGE_TOP: f32 = 84.0;
const STAGE_FOOT: f32 = 124.0;
const STAGE_SIDE: f32 = 24.0;

#[derive(Clone, Copy, Debug)]
pub struct Strip {
    pub n: usize,
    pub w: f32,
    pub h: f32,
}

impl Strip {
    pub fn thumb(&self, i: usize, scroll: f32) -> Area {
        Area::around(FIRST + PITCH * i as f32 - scroll, self.h - UP, BOX, BOX)
    }

    pub fn stage(&self) -> Area {
        Area::new(STAGE_SIDE, STAGE_TOP, (self.w - 2.0 * STAGE_SIDE).max(1.0), (self.h - STAGE_TOP - STAGE_FOOT).max(1.0))
    }

    pub fn most(&self) -> f32 {
        (2.0 * FIRST + PITCH * self.n.saturating_sub(1) as f32 - self.w).max(0.0)
    }

    pub fn reveal(&self, i: usize, scroll: f32) -> f32 {
        let at = PITCH * i as f32;
        let least = at + 2.0 * FIRST - self.w;
        scroll.min(at).max(least).clamp(0.0, self.most())
    }

    pub fn seen(&self, scroll: f32) -> Range<usize> {
        let at = |x: f32| ((x - FIRST) / PITCH + 0.5).floor().max(0.0) as usize;
        at(scroll).min(self.n)..(at(scroll + self.w) + 1).min(self.n)
    }

    pub fn hit(&self, x: f32, y: f32, scroll: f32) -> Option<usize> {
        let at = ((x + scroll - FIRST) / PITCH + 0.5).floor();
        (y >= self.h - UP - BOX / 2.0 && y < self.h && at >= 0.0 && (at as usize) < self.n).then_some(at as usize)
    }
}
