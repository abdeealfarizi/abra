use crate::i18n::Lang;
use crate::schedule::Date;
use crate::todo::{days_from_civil, Civil};

fn escape_note(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars().take(400) {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

fn unescape_note(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => out.push('\n'),
                Some('\\') => out.push('\\'),
                Some(o) => {
                    out.push('\\');
                    out.push(o);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StickyNote {
    pub id: u32,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StickyStore {
    pub notes: Vec<StickyNote>,
}

impl StickyStore {
    pub fn text(&self, id: u32) -> &str {
        self.notes.iter().find(|n| n.id == id).map_or("", |n| n.text.as_str())
    }

    pub fn set_text(&mut self, id: u32, text: String) {
        if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) {
            n.text = text;
        } else {
            self.notes.push(StickyNote { id, text });
        }
    }

    pub fn remove(&mut self, id: u32) {
        self.notes.retain(|n| n.id != id);
    }

    pub fn to_text(&self) -> String {
        let mut out = String::from("# ABRA stickies v1\n");
        for n in &self.notes {
            out.push_str(&format!("{}\t{}\n", n.id, escape_note(&n.text)));
        }
        out
    }

    pub fn from_text(s: &str) -> Self {
        let mut notes = Vec::new();
        for line in s.trim_start_matches('\u{feff}').lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let Some((id_s, body)) = line.split_once('\t') else { continue };
            let Ok(id) = id_s.parse::<u32>() else { continue };
            if notes.iter().any(|n: &StickyNote| n.id == id) {
                continue;
            }
            notes.push(StickyNote { id, text: unescape_note(body) });
        }
        Self { notes }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Habit {
    pub id: u32,
    pub name: String,
    pub color: u8,
    /// Sorted unique civil day numbers (`days_from_civil`).
    pub done_days: Vec<i64>,
}

impl Habit {
    pub fn is_done(&self, day: i64) -> bool {
        self.done_days.binary_search(&day).is_ok()
    }

    pub fn toggle_day(&mut self, day: i64) {
        match self.done_days.binary_search(&day) {
            Ok(pos) => {
                self.done_days.remove(pos);
            }
            Err(pos) => {
                self.done_days.insert(pos, day);
                if self.done_days.len() > 400 {
                    let drop = self.done_days.len() - 400;
                    self.done_days.drain(..drop);
                }
            }
        }
    }

    /// Consecutive completed days ending today (or yesterday if today isn't ticked yet).
    pub fn streak(&self, today: i64) -> u32 {
        let mut cur = if self.is_done(today) {
            today
        } else if self.is_done(today - 1) {
            today - 1
        } else {
            return 0;
        };
        let mut count = 0u32;
        while self.is_done(cur) {
            count += 1;
            cur -= 1;
        }
        count
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HabitStore {
    pub habits: Vec<Habit>,
}

impl HabitStore {
    pub fn add(&mut self, name: &str, color: u8) -> Option<u32> {
        let clean: String = name
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect::<String>()
            .trim()
            .chars()
            .take(60)
            .collect();
        if clean.is_empty() {
            return None;
        }
        let id = self.habits.iter().map(|h| h.id).max().unwrap_or(0) + 1;
        self.habits.push(Habit { id, name: clean, color: color % 8, done_days: Vec::new() });
        Some(id)
    }

    pub fn remove(&mut self, id: u32) -> bool {
        let before = self.habits.len();
        self.habits.retain(|h| h.id != id);
        before != self.habits.len()
    }

    pub fn toggle_day(&mut self, id: u32, day: i64) -> bool {
        let Some(h) = self.habits.iter_mut().find(|h| h.id == id) else { return false };
        h.toggle_day(day);
        true
    }

    pub fn cycle_color(&mut self, id: u32) -> bool {
        let Some(h) = self.habits.iter_mut().find(|h| h.id == id) else { return false };
        h.color = (h.color + 1) % 8;
        true
    }

    pub fn to_text(&self) -> String {
        let mut out = String::from("# ABRA habits v1\n");
        for h in &self.habits {
            let days: Vec<String> = h.done_days.iter().map(|d| d.to_string()).collect();
            out.push_str(&format!("{}\t{}\t{}\t{}\n", h.id, h.color, days.join(","), h.name));
        }
        out
    }

    pub fn from_text(s: &str) -> Self {
        let mut habits = Vec::new();
        for line in s.trim_start_matches('\u{feff}').lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = line.splitn(4, '\t').collect();
            if f.len() != 4 {
                continue;
            }
            let Ok(id) = f[0].parse::<u32>() else { continue };
            let color = f[1].parse::<u8>().unwrap_or(0) % 8;
            let mut done_days: Vec<i64> = f[2].split(',').filter_map(|x| x.trim().parse::<i64>().ok()).collect();
            done_days.sort_unstable();
            done_days.dedup();
            let name = f[3].trim().to_string();
            if name.is_empty() || habits.iter().any(|h: &Habit| h.id == id) {
                continue;
            }
            habits.push(Habit { id, name, color, done_days });
        }
        Self { habits }
    }
}

pub fn sample_habits(today: Date, lang: Lang) -> HabitStore {
    let tday = days_from_civil(today.0, today.1, today.2);
    let (n1, n2) = match lang {
        Lang::Vi => ("Học 10 Từ Vựng", "Làm Nghiên Cứu"),
        Lang::En => ("Learn 10 Words", "Daily Research"),
        Lang::Es => ("10 Palabras", "Investigación"),
        Lang::Id => ("Hafal 10 Kosakata", "Riset Harian"),
    };
    let mut s = HabitStore::default();
    if let Some(id1) = s.add(n1, 4) {
        for off in 0..7 {
            s.toggle_day(id1, tday - off);
        }
    }
    if let Some(id2) = s.add(n2, 5) {
        for off in 0..5 {
            s.toggle_day(id2, tday - off);
        }
    }
    s
}

/// Parses quick deadline input:
/// - `3/12 Nộp báo cáo` or `03/12/2026 Nộp báo cáo`
/// - `4d Đóng học phí` / `5ngay Báo cáo`
/// - `mai Gửi email` / `besok ...` / `tomorrow ...`
/// - `hom nay Kiểm tra` / `today ...`
pub fn parse_deadline_input(input: &str, today: Date, _now: Civil) -> Option<(String, Date)> {
    let mut words: Vec<&str> = input.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    let today_days = days_from_civil(today.0, today.1, today.2);
    let mut target: Option<Date> = None;

    if words.len() >= 2 {
        let two = format!("{} {}", words[0].to_lowercase(), words[1].to_lowercase());
        if matches!(two.as_str(), "hôm nay" | "hom nay" | "hari ini") {
            target = Some(today);
            words.drain(..2);
        } else if matches!(two.as_str(), "ngày mai" | "ngay mai") {
            target = Some(crate::todo::civil_from_days(today_days + 1));
            words.drain(..2);
        }
    }

    if target.is_none() {
        let first = words[0].to_lowercase();
        if matches!(first.as_str(), "mai" | "besok" | "tomorrow" | "mañana") && words.len() > 1 {
            target = Some(crate::todo::civil_from_days(today_days + 1));
            words.remove(0);
        } else if matches!(first.as_str(), "today" | "hoy") && words.len() > 1 {
            target = Some(today);
            words.remove(0);
        } else if let Some(days_off) = parse_day_offset(&first) {
            if words.len() > 1 {
                target = Some(crate::todo::civil_from_days(today_days + days_off));
                words.remove(0);
            }
        } else if let Some(d) = parse_ddmm(&first, today) {
            if words.len() > 1 {
                target = Some(d);
                words.remove(0);
            }
        }
    }

    if words.first().is_some_and(|w| matches!(*w, "-" | "–")) {
        words.remove(0);
    }
    let title = words.join(" ").trim().to_string();
    if title.is_empty() {
        return None;
    }
    let date = target.unwrap_or_else(|| crate::todo::civil_from_days(today_days + 1));
    Some((title, date))
}

fn parse_day_offset(tok: &str) -> Option<i64> {
    let digits: String = tok.chars().take_while(|c| c.is_ascii_digit()).collect();
    let unit = &tok[digits.len()..];
    let n: i64 = digits.parse().ok().filter(|n| *n > 0 && *n <= 365)?;
    match unit {
        "d" | "day" | "days" | "n" | "ngay" | "ngày" | "hari" => Some(n),
        "w" | "wk" | "tuan" | "tuần" => Some(n * 7),
        _ => None,
    }
}

fn parse_ddmm(tok: &str, today: Date) -> Option<Date> {
    let parts: Vec<&str> = tok.split(['/', '-']).collect();
    if parts.len() != 2 && parts.len() != 3 {
        return None;
    }
    let d: u32 = parts[0].parse().ok()?;
    let m: u32 = parts[1].parse().ok()?;
    if !(1..=12).contains(&m) || d == 0 {
        return None;
    }
    let y = if parts.len() == 3 {
        let yr: i32 = parts[2].parse().ok()?;
        if yr < 100 { 2000 + yr } else { yr }
    } else {
        let cand = (today.0, m, d.min(crate::island::calendar::days_in_month(today.0, m)));
        if days_from_civil(cand.0, cand.1, cand.2) + 30 < days_from_civil(today.0, today.1, today.2) {
            today.0 + 1
        } else {
            today.0
        }
    };
    let max_d = crate::island::calendar::days_in_month(y, m);
    (d <= max_d).then_some((y, m, d))
}

pub fn countdown_label(diff_days: i64, lang: Lang) -> String {
    match diff_days {
        d if d < 0 => match lang {
            Lang::Vi => format!("Trễ {}ng", -d),
            Lang::En => format!("{}d late", -d),
            Lang::Es => format!("-{}d", -d),
            Lang::Id => format!("Lewat {}h", -d),
        },
        0 => match lang {
            Lang::Vi => "Hôm nay".into(),
            Lang::En => "Today".into(),
            Lang::Es => "Hoy".into(),
            Lang::Id => "Hari ini".into(),
        },
        1 => match lang {
            Lang::Vi => "Ngày mai".into(),
            Lang::En => "Tomorrow".into(),
            Lang::Es => "Mañana".into(),
            Lang::Id => "Besok".into(),
        },
        d => match lang {
            Lang::Vi => format!("{d} ngày"),
            Lang::En => format!("{d} days"),
            Lang::Es => format!("{d} días"),
            Lang::Id => format!("{d} hari"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sticky_store_round_trip() {
        let mut s = StickyStore::default();
        s.set_text(1, "Nhớ nghỉ ngơi\nUống nước nhé!".into());
        s.set_text(2, "Check \\ path".into());
        let back = StickyStore::from_text(&s.to_text());
        assert_eq!(back, s);
        assert_eq!(back.text(1), "Nhớ nghỉ ngơi\nUống nước nhé!");
    }

    #[test]
    fn habit_streak_and_round_trip() {
        let mut hs = HabitStore::default();
        let id = hs.add("Học 10 Từ Vựng", 4).unwrap();
        let today = days_from_civil(2026, 11, 30);
        hs.toggle_day(id, today - 2);
        hs.toggle_day(id, today - 1);
        assert_eq!(hs.habits[0].streak(today), 2);
        hs.toggle_day(id, today);
        assert_eq!(hs.habits[0].streak(today), 3);
        let back = HabitStore::from_text(&hs.to_text());
        assert_eq!(back, hs);
    }

    #[test]
    fn parses_deadlines() {
        let today = (2026, 11, 30);
        let now = Civil { year: 2026, month: 11, day: 30, hour: 15, minute: 0 };
        assert_eq!(parse_deadline_input("3/12 Nộp báo cáo", today, now), Some(("Nộp báo cáo".into(), (2026, 12, 3))));
        assert_eq!(parse_deadline_input("4d Rekon BS", today, now), Some(("Rekon BS".into(), (2026, 12, 4))));
        assert_eq!(parse_deadline_input("mai Đóng học phí", today, now), Some(("Đóng học phí".into(), (2026, 12, 1))));
    }
}
