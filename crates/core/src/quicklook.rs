pub const TITLE: f32 = 38.0;
pub const SIDE: f32 = 5.5;
pub const RADIUS: f32 = 20.0;
pub const INNER_RADIUS: f32 = 15.0;
pub const DOT: f32 = 12.0;
pub const DOTS: [f32; 2] = [18.0, 38.0];
pub const NAME_AT: f32 = 52.0;
pub const OPEN_PAD: f32 = 12.5;
const OPEN_BOX: (f32, f32, f32) = (8.0, 8.0, 22.0);
const TOOLS_FROM_OPEN: [f32; 3] = [102.0, 62.0, 23.3];
const REACH: f32 = 16.0;
const LEAST: (f32, f32) = (380.0, 120.0);
const MOST: (f32, f32) = (0.84, 0.80);

fn shrink(image: (u32, u32), room: (f32, f32)) -> (u32, u32) {
    let (iw, ih) = (image.0.max(1) as f32, image.1.max(1) as f32);
    let k = (room.0 / iw).min(room.1 / ih).min(1.0);
    ((iw * k).round().max(1.0) as u32, (ih * k).round().max(1.0) as u32)
}

pub fn fit(image: (u32, u32), screen: (i32, i32), scale: f32) -> (u32, u32) {
    shrink(image, (screen.0 as f32 * MOST.0 - 2.0 * SIDE * scale, screen.1 as f32 * MOST.1 - (TITLE + SIDE) * scale))
}

pub fn fill(image: (u32, u32), screen: (i32, i32), scale: f32) -> (u32, u32) {
    shrink(image, (screen.0 as f32, screen.1 as f32 - TITLE * scale))
}

pub fn window(content: (u32, u32), scale: f32) -> (u32, u32) {
    let (w, h) = (content.0.max((LEAST.0 * scale) as u32), content.1.max((LEAST.1 * scale) as u32));
    (w + (2.0 * SIDE * scale).round() as u32, h + ((TITLE + SIDE) * scale).round() as u32)
}

pub fn stage(window: (u32, u32), scale: f32) -> (i32, i32, u32, u32) {
    let (side, top) = ((SIDE * scale).round(), (TITLE * scale).round());
    let w = window.0.saturating_sub((2.0 * SIDE * scale).round() as u32);
    let h = window.1.saturating_sub(((TITLE + SIDE) * scale).round() as u32);
    (side as i32, top as i32, w, h)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Close,
    Full,
    Tool(usize),
    Open,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bar {
    pub open: (f32, f32, f32, f32),
    pub tools: Vec<f32>,
}

impl Bar {
    pub fn new(width: f32, open: f32, tools: usize) -> Bar {
        let x = width - OPEN_BOX.0 - open;
        let skip = TOOLS_FROM_OPEN.len().saturating_sub(tools);
        Bar { open: (x, OPEN_BOX.1, open, OPEN_BOX.2), tools: TOOLS_FROM_OPEN.iter().skip(skip).map(|d| x - d).collect() }
    }

    pub fn title_room(&self) -> f32 {
        self.tools.first().copied().unwrap_or(self.open.0) - 14.0 - NAME_AT
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<Spot> {
        if !(0.0..TITLE).contains(&y) {
            return None;
        }
        let near = |c: f32, r: f32| (x - c).abs() <= r;
        if near(DOTS[0], DOT / 2.0 + 3.0) {
            return Some(Spot::Close);
        }
        if near(DOTS[1], DOT / 2.0 + 3.0) {
            return Some(Spot::Full);
        }
        if (self.open.0..self.open.0 + self.open.2).contains(&x) {
            return Some(Spot::Open);
        }
        self.tools.iter().position(|c| near(*c, REACH)).map(Spot::Tool)
    }
}

pub fn turned(bgra: &[u8], w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    let (w, h) = (w as usize, h as usize);
    let mut out = Vec::with_capacity(w * h * 4);
    for x in (0..w).rev() {
        for y in 0..h {
            let i = (y * w + x) * 4;
            out.extend_from_slice(bgra.get(i..i + 4).unwrap_or(&[0; 4]));
        }
    }
    (out, h as u32, w as u32)
}

pub fn size_label(bytes: u64) -> String {
    let steps = [(1_000_000_000_000.0, "TB"), (1_000_000_000.0, "GB"), (1_000_000.0, "MB"), (1000.0, "KB")];
    match steps.iter().find(|s| bytes as f64 >= s.0) {
        Some((unit, name)) => {
            let v = bytes as f64 / unit;
            if v >= 100.0 || *name == "KB" { format!("{} {name}", v.round() as u64) } else { format!("{v:.1} {name}") }
        }
        None => format!("{bytes} byte"),
    }
}

pub fn text(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }
    let wide = |le: bool| {
        let units: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        String::from_utf16_lossy(&units)
    };
    let raw = match bytes {
        [0xFF, 0xFE, ..] => wide(true),
        [0xFE, 0xFF, ..] => wide(false),
        _ => {
            let b = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
            if b.contains(&0) {
                return None;
            }
            match std::str::from_utf8(b) {
                Ok(s) => s.to_string(),
                Err(e) if e.valid_up_to() + 4 >= b.len() && e.valid_up_to() > 0 => String::from_utf8_lossy(&b[..e.valid_up_to()]).into_owned(),
                Err(_) => b.iter().map(|c| *c as char).collect(),
            }
        }
    };
    let odd = raw.chars().filter(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t' | '\u{c}')).count();
    (odd * 50 <= raw.chars().count()).then_some(raw)
}

pub fn lines(text: &str, columns: usize, most: usize) -> Vec<String> {
    let mut out = Vec::new();
    for l in text.lines() {
        let clean: Vec<char> = l.replace('\t', "    ").chars().filter(|c| !c.is_control()).collect();
        if clean.is_empty() {
            out.push(String::new());
        }
        for part in clean.chunks(columns.max(1)) {
            out.push(part.iter().collect());
        }
        if out.len() >= most {
            out.truncate(most);
            break;
        }
    }
    out
}

pub fn is_file_list(window_class: &str, focus_class: &str) -> bool {
    match window_class {
        "CabinetWClass" => matches!(focus_class, "DirectUIHWND" | "SysListView32"),
        "Progman" | "WorkerW" => focus_class == "SysListView32",
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_shrink_to_fit_but_are_never_blown_up() {
        assert_eq!(fit((400, 300), (1920, 1080), 1.0), (400, 300));
        let (w, h) = fit((4000, 3000), (1920, 1080), 1.0);
        assert!((w as f32 / h as f32 - 4.0 / 3.0).abs() < 0.01, "{w}x{h}");
        let all = window((w, h), 1.0);
        assert!(all.0 <= 1613 && all.1 <= 865, "{all:?}");
    }

    #[test]
    fn a_wallpaper_opens_as_large_as_on_the_measured_macbook() {
        let (w, h) = window(fit((6016, 3384), (2880, 1800), 2.0), 2.0);
        assert!((w as f32 / 2.0 - 1207.0).abs() < 8.0 && (h as f32 / 2.0 - 716.5).abs() < 5.0, "{w}x{h}");
    }

    #[test]
    fn the_frame_leaves_a_thin_edge_around_the_picture() {
        assert_eq!(window((1000, 600), 1.0), (1011, 644));
        assert_eq!(window((2000, 1200), 2.0), (2022, 1287));
        assert_eq!(window((100, 50), 1.0).0, 391);
        assert_eq!(stage((1011, 644), 1.0), (6, 38, 1000, 600));
        assert_eq!(stage((2022, 1287), 2.0), (11, 76, 2000, 1200));
    }

    #[test]
    fn full_screen_fills_the_display_below_the_title() {
        let (w, h) = fill((4000, 2000), (1920, 1080), 1.0);
        assert_eq!((w, h), (1920, 960));
        let small = fill((400, 300), (1920, 1080), 1.0);
        assert_eq!(small, (400, 300));
        assert!(fill((3000, 3000), (1920, 1080), 1.0).1 <= 1080 - 38);
    }

    #[test]
    fn tools_line_up_from_the_right_like_tahoe() {
        let b = Bar::new(1207.0, 137.0, 3);
        assert_eq!(b.open, (1062.0, 8.0, 137.0, 22.0));
        assert_eq!(b.tools, vec![960.0, 1000.0, 1038.7]);
        assert_eq!(b.hit(18.0, 19.0), Some(Spot::Close));
        assert_eq!(b.hit(38.0, 19.0), Some(Spot::Full));
        assert_eq!(b.hit(1000.0, 19.0), Some(Spot::Tool(1)));
        assert_eq!(b.hit(1100.0, 19.0), Some(Spot::Open));
        assert_eq!(b.hit(600.0, 19.0), None);
        assert_eq!(b.hit(1000.0, 200.0), None);
        assert_eq!(b.title_room(), 960.0 - 14.0 - 52.0);
        assert_eq!(Bar::new(400.0, 80.0, 0).title_room(), 400.0 - 8.0 - 80.0 - 14.0 - 52.0);
    }

    #[test]
    fn a_quarter_turn_moves_every_pixel() {
        let src: Vec<u8> = (0..6u8).flat_map(|v| [v; 4]).collect();
        let (px, w, h) = turned(&src, 3, 2);
        assert_eq!((w, h), (2, 3));
        assert_eq!(px.chunks(4).map(|c| c[0]).collect::<Vec<_>>(), vec![2, 5, 1, 4, 0, 3]);
    }

    #[test]
    fn sizes_read_like_finder() {
        assert_eq!(size_label(512), "512 byte");
        assert_eq!(size_label(48_300), "48 KB");
        assert_eq!(size_label(5_240_000), "5.2 MB");
        assert_eq!(size_label(734_000_000), "734 MB");
    }

    #[test]
    fn text_is_told_apart_from_binary() {
        assert_eq!(text(b"halo\nABRA").as_deref(), Some("halo\nABRA"));
        assert_eq!(text(&[0xFF, 0xFE, b'a', 0, b'b', 0]).as_deref(), Some("ab"));
        assert_eq!(text(&[1, 2, 0, 4, 5]), None);
        assert_eq!(text(&[1, 2, 3, 4, 5, 6]), None);
        let mut cut = "kopi é".as_bytes().to_vec();
        cut.pop();
        assert_eq!(text(&cut).as_deref(), Some("kopi "));
    }

    #[test]
    fn long_lines_wrap_and_stop_at_the_page() {
        assert_eq!(lines("abcdef\n\n\tx", 4, 10), vec!["abcd", "ef", "", "    ", "x"]);
        assert_eq!(lines("a\nb\nc\nd", 80, 2), vec!["a", "b"]);
    }

    #[test]
    fn space_is_left_alone_while_renaming_or_searching() {
        assert!(is_file_list("CabinetWClass", "DirectUIHWND"));
        assert!(is_file_list("Progman", "SysListView32"));
        assert!(!is_file_list("CabinetWClass", "Edit"));
        assert!(!is_file_list("CabinetWClass", "Microsoft.UI.Content.DesktopChildSiteBridge"));
        assert!(!is_file_list("Chrome_WidgetWin_1", "DirectUIHWND"));
    }
}
