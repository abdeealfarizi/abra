pub type Rgb = [u8; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tones {
    pub dark: bool,
    pub base: Rgb,
    pub side: Rgb,
    pub side_pick: Rgb,
    pub ink: Rgb,
    pub soft: Rgb,
    pub faint: Rgb,
    pub line: Rgb,
    pub divider: Rgb,
    pub stripe: Rgb,
    pub pick: Rgb,
    pub pick_ink: Rgb,
    pub parent: Rgb,
    pub frame: Rgb,
    pub pill: Rgb,
    pub pill_pick: Rgb,
    pub accent: Rgb,
    pub light_off: u8,
}

const DEEP: f32 = 1.15;
const CEILING: f32 = 225.0;
const PALE: f32 = 165.0;

fn deep(c: Rgb) -> Rgb {
    c.map(|v| ((v as f32 / 255.0).powf(DEEP) * CEILING).round() as u8)
}

fn brightness(c: Rgb) -> f32 {
    0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32
}

impl Tones {
    pub fn of(dark: bool, key: bool, accent: Rgb) -> Tones {
        let gray = |light: u8, night: u8| [if dark { night } else { light }; 3];
        let ink = gray(38, 223);
        let soft = gray(128, 152);
        let parent = gray(212, 70);
        let pick = if key { deep(accent) } else { parent };
        let pick_ink = match key {
            false => ink,
            true if brightness(pick) > PALE => [0; 3],
            true => [255; 3],
        };
        Tones {
            dark,
            base: gray(255, 30),
            side: if dark { [40, 40, 42] } else { [248, 248, 249] },
            side_pick: gray(239, 62),
            ink,
            soft,
            faint: gray(190, 92),
            line: gray(226, 58),
            divider: gray(232, 52),
            stripe: if dark { [38, 38, 39] } else { [244, 245, 245] },
            pick,
            pick_ink,
            parent,
            frame: gray(226, 66),
            pill: if dark { [52, 52, 54] } else { [249, 249, 249] },
            pill_pick: gray(226, 86),
            accent: if key { accent } else { soft },
            light_off: if dark { 84 } else { 212 },
        }
    }
}
