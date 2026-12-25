use super::frame::BAR;

pub const ROW: f32 = 32.1;
pub const PICK_INSET: f32 = 10.0;
pub const PICK_RADIUS: f32 = 8.0;
pub const ICON_X: f32 = 28.6;
pub const TEXT_X: f32 = 46.3;
pub const HEAD_X: f32 = 16.2;
pub const TEXT: f32 = 13.0;
pub const HEAD_TEXT: f32 = 11.0;
pub const SYMBOL: f32 = 17.0;
pub const EJECT: f32 = 12.0;
const FIRST: f32 = 68.6;
const TO_HEAD: f32 = 39.4;
const FROM_HEAD: f32 = 24.4;
const FOOT: f32 = 28.0;

pub fn eject_x(wide: f32) -> f32 {
    wide - PICK_INSET - EJECT
}

pub fn on_eject(wide: f32, x: f32) -> bool {
    (x - eject_x(wide)).abs() <= EJECT
}

pub fn centers(heads: &[bool]) -> Vec<f32> {
    let mut y = FIRST;
    let mut before: Option<bool> = None;
    heads
        .iter()
        .map(|head| {
            y += match (before, head) {
                (None, _) => 0.0,
                (_, true) => TO_HEAD,
                (Some(true), false) => FROM_HEAD,
                (Some(false), false) => ROW,
            };
            before = Some(*head);
            y
        })
        .collect()
}

pub fn height(heads: &[bool]) -> f32 {
    centers(heads).last().map_or(0.0, |y| y + FOOT)
}

pub fn hit(heads: &[bool], scroll: f32, y: f32) -> Option<usize> {
    if y < BAR - 2.0 {
        return None;
    }
    centers(heads).iter().zip(heads).position(|(c, head)| !head && (y + scroll - c).abs() < ROW / 2.0)
}
