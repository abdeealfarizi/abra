use super::frame::{SIDE, SIDE_LEAST, SIDE_MOST};
use super::View;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Habits {
    pub view: View,
    pub side_w: u16,
    pub side: bool,
    pub path: bool,
    pub status: bool,
    pub hidden: bool,
}

impl Default for Habits {
    fn default() -> Habits {
        Habits { view: View::Icons, side_w: SIDE as u16, side: true, path: false, status: false, hidden: false }
    }
}

const NAMES: [(View, &str); 4] = [(View::Icons, "icons"), (View::List, "list"), (View::Columns, "columns"), (View::Gallery, "gallery")];

impl Habits {
    pub fn text(&self) -> String {
        let view = NAMES.iter().find(|(v, _)| *v == self.view).map_or("icons", |(_, n)| n);
        let bit = |b: bool| u8::from(b);
        format!("{view},{},{},{},{},{}", self.side_w, bit(self.side), bit(self.path), bit(self.status), bit(self.hidden))
    }

    pub fn parse(text: &str) -> Habits {
        let mut out = Habits::default();
        for (i, part) in text.split(',').map(str::trim).enumerate() {
            let on = part == "1";
            match i {
                0 => out.view = NAMES.iter().find(|(_, n)| *n == part).map_or(View::Icons, |(v, _)| *v),
                1 => out.side_w = part.parse::<f32>().ok().filter(|w| w.is_finite()).unwrap_or(SIDE).clamp(SIDE_LEAST, SIDE_MOST) as u16,
                2 => out.side = on,
                3 => out.path = on,
                4 => out.status = on,
                5 => out.hidden = on,
                _ => {}
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn habits_survive_a_round_trip() {
        let h = Habits { view: View::Columns, side_w: 211, side: false, path: true, status: true, hidden: true };
        assert_eq!(h.text(), "columns,211,0,1,1,1");
        assert_eq!(Habits::parse(&h.text()), h);
        assert_eq!(Habits::parse(&Habits::default().text()), Habits::default());
    }

    #[test]
    fn broken_habits_fall_back() {
        assert_eq!(Habits::parse(""), Habits::default());
        assert_eq!(Habits::parse("aneh,NaN,1").side_w, SIDE as u16);
        assert_eq!(Habits::parse("list,9999,1").side_w, SIDE_MOST as u16);
        assert_eq!(Habits::parse("list,-4,1").side_w, SIDE_LEAST as u16);
        assert_eq!(Habits::parse("list").view, View::List);
    }
}
