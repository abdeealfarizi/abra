#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flaw {
    Empty,
    Letter,
    Ending,
    Reserved,
    Long,
}

const LONGEST: usize = 255;
const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];

fn split(name: &str, dir: bool) -> (&str, &str) {
    match name.rfind('.') {
        Some(at) if at > 0 && !dir => name.split_at(at),
        _ => (name, ""),
    }
}

pub fn stem_len(name: &str, dir: bool) -> usize {
    split(name, dir).0.chars().count()
}

fn reserved(name: &str) -> bool {
    let low = name.split('.').next().unwrap_or("").trim().to_ascii_lowercase();
    let port = low.strip_prefix("com").or(low.strip_prefix("lpt")).is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9']));
    port || RESERVED.contains(&low.as_str())
}

pub fn check(name: &str) -> Result<(), Flaw> {
    if name.trim().is_empty() {
        return Err(Flaw::Empty);
    }
    if name.chars().any(|c| c.is_control() || "\\/:*?\"<>|".contains(c)) {
        return Err(Flaw::Letter);
    }
    if name.encode_utf16().count() > LONGEST {
        return Err(Flaw::Long);
    }
    if name.ends_with(['.', ' ']) {
        return Err(Flaw::Ending);
    }
    if reserved(name) { Err(Flaw::Reserved) } else { Ok(()) }
}

pub fn numbered(stem: &str, ending: &str, taken: &dyn Fn(&str) -> bool) -> String {
    let plain = format!("{stem}{ending}");
    if !taken(&plain) {
        return plain;
    }
    (2u32..).map(|n| format!("{stem} {n}{ending}")).find(|n| !taken(n)).unwrap_or(plain)
}

pub fn free_name(name: &str, taken: &dyn Fn(&str) -> bool) -> String {
    numbered(name, "", taken)
}

pub fn copy_name(name: &str, dir: bool, word: &str, taken: &dyn Fn(&str) -> bool) -> String {
    let (stem, ending) = split(name, dir);
    let bare = stem.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
    let mark = format!(" {word}");
    if bare.ends_with(&mark) && bare.len() > mark.len() {
        return (2u32..).map(|n| format!("{bare} {n}{ending}")).find(|n| n != name && !taken(n)).unwrap_or_default();
    }
    numbered(&format!("{stem}{mark}"), ending, taken)
}

pub const FIELD_PAD: f32 = 4.0;
const FIELD_LEAST: f32 = 24.0;
const CARET_ROOM: f32 = 2.0;

pub fn hug(text: f32, most: f32) -> f32 {
    (text + 2.0 * FIELD_PAD + CARET_ROOM).max(FIELD_LEAST).min(most)
}

pub fn slide(caret: f32, room: f32) -> f32 {
    (caret - room + CARET_ROOM).max(0.0)
}
