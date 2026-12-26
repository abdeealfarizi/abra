pub fn wrap(text: &str, max: f32, max_lines: usize, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        let cand = if cur.is_empty() { w.to_string() } else { format!("{cur} {w}") };
        if cur.is_empty() || measure(&cand) <= max {
            cur = cand;
            i += 1;
            continue;
        }
        lines.push(std::mem::take(&mut cur));
        if lines.len() == max_lines {
            break;
        }
    }
    if lines.len() < max_lines {
        if !cur.is_empty() {
            lines.push(cur);
        }
    } else if i < words.len() || !cur.is_empty() {
        if let Some(last) = lines.last_mut() {
            last.push('\u{2026}');
        }
    }
    lines
}

pub fn wrap_from(text: &str, first: f32, max: f32, max_lines: usize, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let last = lines.len() - 1;
        let room = if last == 0 { first } else { max };
        let joined = if lines[last].is_empty() { word.to_string() } else { format!("{} {word}", lines[last]) };
        if measure(&joined) <= room || (last > 0 && lines[last].is_empty()) {
            lines[last] = joined;
        } else if lines.len() == max_lines {
            lines[last].push('\u{2026}');
            break;
        } else {
            lines.push(word.to_string());
        }
    }
    lines
}

pub fn chop(text: &str, max: f32, max_lines: usize, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut now = String::new();
    for c in text.chars() {
        now.push(c);
        if now.chars().count() > 1 && measure(&now) > max {
            now.pop();
            lines.push(std::mem::replace(&mut now, c.to_string()));
        }
    }
    if !now.is_empty() {
        lines.push(now);
    }
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            last.push('\u{2026}');
            while measure(last) > max && last.chars().count() > 1 {
                let keep = last.chars().count() - 2;
                *last = last.chars().take(keep).chain(['\u{2026}']).collect();
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(s: &str) -> f32 {
        s.chars().count() as f32
    }

    #[test]
    fn a_message_starts_after_its_title_and_uses_the_full_width_below() {
        let m = |s: &str| s.chars().count() as f32;
        assert_eq!(wrap_from("satu dua tiga empat", 9.0, 14.0, 2, m), ["satu dua", "tiga empat"]);
        assert_eq!(wrap_from("satu dua", 2.0, 14.0, 2, m), ["", "satu dua"]);
        assert_eq!(wrap_from("satu dua tiga empat lima", 9.0, 10.0, 2, m), ["satu dua", "tiga empat\u{2026}"]);
        assert_eq!(wrap_from("satu dua", 2.0, 14.0, 1, m), ["\u{2026}"]);
        assert_eq!(wrap_from("", 9.0, 14.0, 2, m), [""]);
    }

    #[test]
    fn a_link_without_spaces_breaks_anywhere() {
        assert_eq!(chop("contoh.id/undangan", 10.0, 3, m), ["contoh.id/", "undangan"]);
        assert_eq!(chop("abcdefghijkl", 5.0, 2, m), ["abcde", "fghi\u{2026}"]);
        assert_eq!(chop("abc", 0.5, 2, m), ["a", "\u{2026}"]);
        assert!(chop("", 5.0, 2, m).is_empty());
    }

    #[test]
    fn wraps_by_measured_width_and_marks_overflow() {
        assert_eq!(wrap("Treat her better, boy", 12.0, 2, m), vec!["Treat her", "better, boy"]);
        assert_eq!(wrap("short", 12.0, 2, m), vec!["short"]);
        assert_eq!(wrap("one two three four five six", 9.0, 2, m), vec!["one two", "three\u{2026}"]);
        assert_eq!(wrap("Supercalifragilistic word", 6.0, 2, m), vec!["Supercalifragilistic", "word"]);
        assert!(wrap("   ", 10.0, 2, m).is_empty());
    }
}
