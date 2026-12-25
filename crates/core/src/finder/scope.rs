use super::trail::is_virtual;
use super::Area;

pub const HEIGHT: f32 = 28.0;
pub const TEXT: f32 = 11.0;
pub const LABEL_X: f32 = 14.0;
pub const PAD: f32 = 9.0;
const BUTTON: f32 = 20.0;
const AFTER_LABEL: f32 = 7.0;
const GAP: f32 = 4.0;
const EDGE: f32 = 12.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    Everywhere,
    Here,
}

pub fn choices(place: &str) -> &'static [Scope] {
    if is_virtual(place) { &[Scope::Everywhere] } else { &[Scope::Everywhere, Scope::Here] }
}

pub fn lay(label: f32, wide: &[f32], room: f32) -> Vec<Area> {
    let mut x = LABEL_X + label + AFTER_LABEL;
    wide.iter()
        .map(|w| {
            let w = (w + 2.0 * PAD).min(room - EDGE - x).max(0.0);
            let a = Area::new(x, (HEIGHT - BUTTON) / 2.0, w, BUTTON);
            x += w + GAP;
            a
        })
        .collect()
}

pub fn hit(all: &[Area], x: f32, y: f32) -> Option<usize> {
    all.iter().position(|a| a.holds(x, y))
}
