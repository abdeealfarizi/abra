use crate::todo::{self, Civil};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Focus(u8),
    Task { text: String, due: Option<i64> },
}

pub const MAX_FOCUS: i64 = 180;

fn session(input: &str) -> Option<u8> {
    let joined: String = match input.split_whitespace().collect::<Vec<_>>()[..] {
        [one] => one.to_string(),
        [n, unit] => format!("{n}{unit}"),
        _ => return None,
    };
    todo::span(&joined).filter(|m| *m <= MAX_FOCUS).and_then(|m| u8::try_from(m).ok())
}

pub fn read(input: &str, now: Civil) -> Option<Entry> {
    if let Some(minutes) = session(input) {
        return Some(Entry::Focus(minutes));
    }
    let (text, due) = todo::parse(input, now);
    (!text.is_empty()).then_some(Entry::Task { text, due })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Civil = Civil { year: 2026, month: 12, day: 25, hour: 14, minute: 26 };

    #[test]
    fn a_bare_duration_starts_a_focus_session() {
        assert_eq!(read("25m", NOW), Some(Entry::Focus(25)));
        assert_eq!(read(" 90 menit ", NOW), Some(Entry::Focus(90)));
        assert_eq!(read("2 jam", NOW), Some(Entry::Focus(120)));
        assert_eq!(read("1h", NOW), Some(Entry::Focus(60)));
    }

    #[test]
    fn a_duration_too_long_for_a_session_stays_text() {
        assert_eq!(read("999m", NOW), Some(Entry::Task { text: "999m".into(), due: None }));
        assert_eq!(read("0m", NOW), Some(Entry::Task { text: "0m".into(), due: None }));
    }

    #[test]
    fn a_time_or_duration_before_words_is_a_reminder() {
        let at = NOW.minutes();
        assert_eq!(read("25m Telepon", NOW), Some(Entry::Task { text: "Telepon".into(), due: Some(at + 25) }));
        assert_eq!(read("15.30 Telepon klien", NOW), Some(Entry::Task { text: "Telepon klien".into(), due: Some(at + 64) }));
    }

    #[test]
    fn plain_words_are_a_task_and_blank_is_nothing() {
        assert_eq!(read("Beli kopi \u{2615}", NOW), Some(Entry::Task { text: "Beli kopi \u{2615}".into(), due: None }));
        assert_eq!(read("   ", NOW), None);
        assert_eq!(read("", NOW), None);
    }
}
