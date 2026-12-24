pub const TITLE: f32 = 44.0;

pub fn fit(image: (u32, u32), work: (i32, i32), scale: f32) -> (u32, u32) {
    let (iw, ih) = (image.0.max(1) as f32, image.1.max(1) as f32);
    let room = (work.0 as f32 * 0.66, work.1 as f32 * 0.78 - TITLE * scale);
    let k = (room.0 / iw).min(room.1 / ih).min(1.0);
    ((iw * k).round().max(1.0) as u32, (ih * k).round().max(1.0) as u32)
}

pub fn window(content: (u32, u32), scale: f32) -> (u32, u32) {
    let least = (380.0 * scale) as u32;
    (content.0.max(least), content.1.max((120.0 * scale) as u32) + (TITLE * scale).round() as u32)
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
        assert_eq!(fit((400, 300), (1920, 1040), 1.0), (400, 300));
        let (w, h) = fit((4000, 3000), (1920, 1040), 1.0);
        assert!(h <= 768 && w <= 1268 && (w as f32 / h as f32 - 4.0 / 3.0).abs() < 0.01, "{w}x{h}");
        assert_eq!(window((100, 50), 1.0), (380, 164));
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
