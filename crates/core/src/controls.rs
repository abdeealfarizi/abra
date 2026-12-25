pub const COLS: usize = 4;

pub mod tile {
    pub const CELL: f32 = 64.0;
    pub const GAP: f32 = 12.0;
    pub const RADIUS: f32 = 32.0;
    pub const MARGIN: f32 = 14.0;
    pub const TOP: f32 = 8.0;
    pub const DISC: f32 = 36.0;
    pub const DISC_INSET: f32 = 14.0;
    pub const TEXT_X: f32 = 56.0;
    pub const TEXT: f32 = 13.0;
    pub const NOTE: f32 = 11.0;
    pub const TRACK_H: f32 = 4.0;
    pub const TRACK_Y: f32 = 42.0;
    pub const CHIP_H: f32 = 26.0;
    pub const CHIP_GAP: f32 = 6.0;
    pub const EDIT_H: f32 = 24.0;
    pub const EDIT_GAP: f32 = 16.0;

    pub fn track(width: f32, output_button: bool) -> (f32, f32) {
        let (x, right) = if output_button { (30.0, 73.0) } else { (32.0, 34.0) };
        let span = width - x - right;
        if span >= TRACK_H { (x, span) } else { (0.0, width.max(TRACK_H)) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Wifi,
    Bluetooth,
    Hotspot,
    Share,
    Airplane,
    NowPlaying,
    Stage,
    Mirror,
    Focus,
    DarkMode,
    Screenshot,
    Display,
    Sound,
    Battery,
    Lock,
    Mission,
    Apps,
    Calculator,
    Timer,
}

pub const ALL: [Kind; 19] = [
    Kind::Wifi,
    Kind::Bluetooth,
    Kind::Hotspot,
    Kind::Share,
    Kind::Airplane,
    Kind::NowPlaying,
    Kind::Stage,
    Kind::Mirror,
    Kind::Focus,
    Kind::DarkMode,
    Kind::Screenshot,
    Kind::Display,
    Kind::Sound,
    Kind::Battery,
    Kind::Lock,
    Kind::Mission,
    Kind::Apps,
    Kind::Calculator,
    Kind::Timer,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Connectivity,
    Display,
    Sound,
    Media,
    Battery,
    Utilities,
}

impl Category {
    pub const ALL: [Category; 6] = [Category::Connectivity, Category::Display, Category::Sound, Category::Media, Category::Battery, Category::Utilities];

    pub fn title(self) -> &'static str {
        match self {
            Category::Connectivity => "Konektivitas",
            Category::Display => "Layar & Kecerahan",
            Category::Sound => "Suara",
            Category::Media => "Playing",
            Category::Battery => "Baterai",
            Category::Utilities => "Utilitas",
        }
    }
}

impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Kind::Wifi => "wifi",
            Kind::Bluetooth => "bluetooth",
            Kind::Hotspot => "hotspot",
            Kind::Share => "share",
            Kind::Airplane => "airplane",
            Kind::NowPlaying => "nowplaying",
            Kind::Stage => "stage",
            Kind::Mirror => "mirror",
            Kind::Focus => "focus",
            Kind::DarkMode => "dark",
            Kind::Screenshot => "screenshot",
            Kind::Display => "display",
            Kind::Sound => "sound",
            Kind::Battery => "battery",
            Kind::Lock => "lock",
            Kind::Mission => "mission",
            Kind::Apps => "apps",
            Kind::Calculator => "calculator",
            Kind::Timer => "timer",
        }
    }

    pub fn parse(s: &str) -> Option<Kind> {
        ALL.into_iter().find(|k| k.key() == s.trim())
    }

    pub fn size(self) -> (usize, usize) {
        match self {
            Kind::Wifi | Kind::Bluetooth | Kind::Hotspot | Kind::Share | Kind::Focus | Kind::Battery => (2, 1),
            Kind::NowPlaying => (2, 2),
            Kind::Display | Kind::Sound => (4, 1),
            _ => (1, 1),
        }
    }

    pub fn category(self) -> Category {
        match self {
            Kind::Wifi | Kind::Bluetooth | Kind::Hotspot | Kind::Share | Kind::Airplane | Kind::Mirror => Category::Connectivity,
            Kind::Display | Kind::DarkMode => Category::Display,
            Kind::Sound => Category::Sound,
            Kind::NowPlaying => Category::Media,
            Kind::Battery => Category::Battery,
            _ => Category::Utilities,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Kind::Wifi => "Wi-Fi",
            Kind::Bluetooth => "Bluetooth",
            Kind::Hotspot => "Hotspot",
            Kind::Share => "Berbagi",
            Kind::Airplane => "Mode Pesawat",
            Kind::NowPlaying => "Playing",
            Kind::Stage => "Scene",
            Kind::Mirror => "Pencerminan Layar",
            Kind::Focus => "Fokus",
            Kind::DarkMode => "Mode Gelap",
            Kind::Screenshot => "Tangkapan Layar",
            Kind::Display => "Layar",
            Kind::Sound => "Suara",
            Kind::Battery => "Baterai",
            Kind::Lock => "Kunci Layar",
            Kind::Mission => "Overview",
            Kind::Apps => "Aplikasi",
            Kind::Calculator => "Kalkulator",
            Kind::Timer => "Timer",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Size {
    pub w: usize,
    pub h: usize,
}

impl Size {
    pub const S: Size = Size { w: 1, h: 1 };
    pub const M: Size = Size { w: 2, h: 1 };
    pub const L: Size = Size { w: 2, h: 2 };

    pub fn key(self) -> String {
        format!("{}x{}", self.w, self.h)
    }

    pub fn parse(s: &str) -> Option<Size> {
        match s.trim() {
            "s" => Some(Size::S),
            "m" => Some(Size::M),
            "l" => Some(Size::L),
            t => {
                let (a, b) = t.split_once('x')?;
                Some(Size { w: a.trim().parse().ok()?, h: b.trim().parse().ok()? })
            }
        }
    }
}

impl Kind {
    pub fn resizable(self) -> bool {
        true
    }

    pub fn max_size(self) -> Size {
        match self {
            Kind::NowPlaying => Size { w: 4, h: 4 },
            _ => Size { w: 4, h: 2 },
        }
    }

    pub fn default_size(self) -> Size {
        let (w, h) = self.size();
        Size { w, h }
    }

    pub fn clamp(self, w: usize, h: usize) -> Size {
        let m = self.max_size();
        Size { w: w.clamp(1, m.w.min(COLS)), h: h.clamp(1, m.h) }
    }

    pub fn dims(self, s: Size) -> (usize, usize) {
        let c = self.clamp(s.w, s.h);
        (c.w, c.h)
    }
}

pub fn cells_for(span: f32, cell: f32, gap: f32) -> usize {
    (((span + gap) / (cell + gap)).round().max(1.0)) as usize
}

pub fn default_layout() -> Vec<Kind> {
    vec![Kind::Wifi, Kind::NowPlaying, Kind::Bluetooth, Kind::Share, Kind::Stage, Kind::Mission, Kind::DarkMode, Kind::Screenshot, Kind::Focus, Kind::Display, Kind::Sound]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub kind: Kind,
    pub col: usize,
    pub row: usize,
    pub w: usize,
    pub h: usize,
}

pub fn layout(kinds: &[Kind]) -> (Vec<Placed>, usize) {
    layout_sized(kinds, &|k| k.default_size())
}

pub fn layout_sized(kinds: &[Kind], size_of: &dyn Fn(Kind) -> Size) -> (Vec<Placed>, usize) {
    let mut occ: Vec<[bool; COLS]> = Vec::new();
    let mut out = Vec::new();
    for &k in kinds {
        let (w, h) = k.dims(size_of(k));
        let mut row = 0;
        'find: loop {
            while occ.len() < row + h {
                occ.push([false; COLS]);
            }
            for col in 0..=(COLS - w) {
                let free = (0..h).all(|dy| (0..w).all(|dx| !occ[row + dy][col + dx]));
                if free {
                    for dy in 0..h {
                        for dx in 0..w {
                            occ[row + dy][col + dx] = true;
                        }
                    }
                    out.push(Placed { kind: k, col, row, w, h });
                    break 'find;
                }
            }
            row += 1;
        }
    }
    (out, occ.len())
}

pub fn to_text(kinds: &[Kind]) -> String {
    kinds.iter().map(|k| k.key()).collect::<Vec<_>>().join(",")
}

pub fn from_text(s: &str) -> Vec<Kind> {
    let mut v: Vec<Kind> = Vec::new();
    for part in s.split(',') {
        if let Some(k) = Kind::parse(part.split(':').next().unwrap_or("")) {
            if !v.contains(&k) {
                v.push(k);
            }
        }
    }
    if v.is_empty() { default_layout() } else { v }
}

pub fn to_text_sized(kinds: &[Kind], sizes: &std::collections::HashMap<Kind, Size>) -> String {
    kinds
        .iter()
        .map(|k| match sizes.get(k) {
            Some(s) if *s != k.default_size() => format!("{}:{}", k.key(), s.key()),
            _ => k.key().to_string(),
        })
        .collect::<Vec<_>>()
        .join(",")
}

pub fn from_text_sized(s: &str) -> (Vec<Kind>, std::collections::HashMap<Kind, Size>) {
    let kinds = from_text(s);
    let mut sizes = std::collections::HashMap::new();
    for part in s.split(',') {
        let mut it = part.split(':');
        if let (Some(k), Some(sz)) = (it.next().and_then(Kind::parse), it.next().and_then(Size::parse)) {
            if k.resizable() {
                sizes.insert(k, sz);
            }
        }
    }
    (kinds, sizes)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Still,
    Waiting,
    Playing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Redraw {
    Now,
    Staged,
    Later,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Entrance {
    stage: Stage,
    late: bool,
}

impl Entrance {
    pub fn open(&mut self) {
        *self = Entrance { stage: Stage::Waiting, late: false };
    }

    pub fn play(&mut self) {
        self.stage = Stage::Playing;
    }

    pub fn news(&mut self) -> Redraw {
        match self.stage {
            Stage::Still => Redraw::Now,
            Stage::Waiting => Redraw::Staged,
            Stage::Playing => {
                self.late = true;
                Redraw::Later
            }
        }
    }

    pub fn settle(&mut self) -> bool {
        self.stage = Stage::Still;
        std::mem::take(&mut self.late)
    }

    pub fn close(&mut self) {
        *self = Entrance::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_is_as_wide_as_the_measured_tahoe_panel() {
        assert_eq!(COLS as f32 * tile::CELL + (COLS - 1) as f32 * tile::GAP, 292.0);
        assert_eq!(2.0 * tile::CELL + tile::GAP, 140.0);
        assert_eq!((tile::CELL - tile::DISC) / 2.0, tile::DISC_INSET);
    }

    #[test]
    fn slider_tracks_leave_room_for_their_icons() {
        assert_eq!(tile::track(292.0, false), (32.0, 226.0));
        assert_eq!(tile::track(292.0, true), (30.0, 189.0));
        let (x, w) = tile::track(64.0, false);
        assert!(x >= 0.0 && w >= tile::TRACK_H);
    }

    #[test]
    fn single_cells_become_circles() {
        assert_eq!(tile::RADIUS * 2.0, tile::CELL);
    }

    #[test]
    fn default_layout_matches_reference_rows() {
        let (p, rows) = layout(&default_layout());
        let at = |k: Kind| p.iter().find(|x| x.kind == k).copied().unwrap();
        assert_eq!((at(Kind::Wifi).col, at(Kind::Wifi).row), (0, 0));
        assert_eq!((at(Kind::NowPlaying).col, at(Kind::NowPlaying).row), (2, 0));
        assert_eq!((at(Kind::Bluetooth).col, at(Kind::Bluetooth).row), (0, 1));
        assert_eq!((at(Kind::Share).col, at(Kind::Share).row), (0, 2));
        assert_eq!((at(Kind::Stage).col, at(Kind::Stage).row), (2, 2));
        assert_eq!((at(Kind::Mission).col, at(Kind::Mission).row), (3, 2));
        assert_eq!(at(Kind::Display).w, 4);
        assert_eq!(at(Kind::Sound).row, at(Kind::Display).row + 1);
        assert!(rows >= 6);
    }

    #[test]
    fn sizes_change_dims_and_round_trip() {
        use std::collections::HashMap;
        assert_eq!(Kind::Focus.dims(Size::L), (2, 2));
        assert_eq!(Kind::Stage.dims(Size::M), (2, 1));
        assert_eq!(Kind::Sound.dims(Size::S), (1, 1));
        assert_eq!(Kind::Sound.dims(Size { w: 9, h: 9 }), (4, 2));
        assert_eq!(Kind::NowPlaying.dims(Size { w: 4, h: 4 }), (4, 4));
        assert_eq!(Size::parse("3x2"), Some(Size { w: 3, h: 2 }));
        assert_eq!(Size::parse("l"), Some(Size::L));
        assert_eq!(cells_for(82.0 * 2.0 + 14.0, 82.0, 14.0), 2);
        assert_eq!(cells_for(10.0, 82.0, 14.0), 1);
        let mut sizes = HashMap::new();
        sizes.insert(Kind::Focus, Size::L);
        sizes.insert(Kind::Stage, Size::M);
        sizes.insert(Kind::Sound, Size { w: 1, h: 2 });
        let kinds = vec![Kind::Wifi, Kind::Focus, Kind::Stage, Kind::Sound];
        let text = to_text_sized(&kinds, &sizes);
        assert_eq!(text, "wifi,focus:2x2,stage:2x1,sound:1x2");
        let (k2, s2) = from_text_sized(&text);
        assert_eq!(k2, kinds);
        assert_eq!(s2.get(&Kind::Focus), Some(&Size::L));
        let (p, _) = layout_sized(&kinds, &|k| *sizes.get(&k).unwrap_or(&k.default_size()));
        assert_eq!(p.iter().find(|x| x.kind == Kind::Focus).map(|x| (x.w, x.h)), Some((2, 2)));
    }

    #[test]
    fn no_overlap_and_inside_grid() {
        let (p, _) = layout(&ALL);
        for (i, a) in p.iter().enumerate() {
            assert!(a.col + a.w <= COLS);
            for b in &p[i + 1..] {
                let overlap = a.col < b.col + b.w && b.col < a.col + a.w && a.row < b.row + b.h && b.row < a.row + a.h;
                assert!(!overlap, "{:?} tumpang tindih {:?}", a.kind, b.kind);
            }
        }
        assert_eq!(p.len(), ALL.len());
    }

    #[test]
    fn text_round_trip_and_fallback() {
        let l = default_layout();
        assert_eq!(from_text(&to_text(&l)), l);
        assert_eq!(from_text(""), default_layout());
        assert_eq!(from_text("wifi,wifi,nope,sound"), vec![Kind::Wifi, Kind::Sound]);
    }

    #[test]
    fn news_before_the_entrance_keeps_the_stagger() {
        let mut e = Entrance::default();
        assert_eq!(e.news(), Redraw::Now);
        e.open();
        assert_eq!(e.news(), Redraw::Staged);
        assert_eq!(e.news(), Redraw::Staged);
        e.play();
        assert!(!e.settle());
    }

    #[test]
    fn news_during_the_entrance_waits_for_its_end() {
        let mut e = Entrance::default();
        e.open();
        e.play();
        assert_eq!(e.news(), Redraw::Later);
        assert!(e.settle());
        assert_eq!(e.news(), Redraw::Now);
        assert!(!e.settle());
    }

    #[test]
    fn closing_forgets_the_waiting_news() {
        let mut e = Entrance::default();
        e.open();
        e.play();
        e.news();
        e.close();
        assert_eq!(e.news(), Redraw::Now);
        e.open();
        e.play();
        assert!(!e.settle());
    }
}
