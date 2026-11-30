use crate::i18n::Lang;
use crate::island::calendar::weekday;
use crate::schedule::Date;

/// 8 vibrant color tags inspired by color-coded timetable cards (Ruby, Lime, Lavender, Sky, Rose, Orange, Mint, Amber).
pub const TIMETABLE_COLORS: [[u8; 3]; 8] = [
    [225, 29, 98],   // 0: Ruby Pink (Lịch học)
    [196, 223, 114], // 1: Lime Yellow (Từ vựng / Thói quen)
    [167, 139, 250], // 2: Lavender Purple (Project / Đồ án)
    [88, 184, 255],  // 3: Sky Blue (Ôn bài)
    [244, 152, 192], // 4: Rose Pink (Research / Báo cáo)
    [251, 146, 60],  // 5: Peach Orange (Họp / Deadline)
    [74, 222, 128],  // 6: Mint Green (Cá nhân)
    [250, 204, 21],  // 7: Warm Amber (Ghi chú)
];

pub fn color_rgb(idx: u8) -> [u8; 3] {
    TIMETABLE_COLORS[(idx as usize) % TIMETABLE_COLORS.len()]
}

/// True when dark ink is more legible than white ink on top of this filled block color.
pub fn is_light_block(idx: u8) -> bool {
    matches!(idx % 8, 1 | 6 | 7)
}

/// Text color for the agenda title on light vs dark/clear surfaces.
pub fn agenda_text_rgb(idx: u8, dark_bg: bool) -> [u8; 3] {
    if dark_bg {
        match idx % 8 {
            0 => [248, 72, 126],
            1 => [212, 236, 132],
            2 => [186, 162, 255],
            3 => [110, 198, 255],
            4 => [252, 154, 198],
            5 => [255, 166, 92],
            6 => [102, 232, 152],
            _ => [255, 218, 72],
        }
    } else {
        match idx % 8 {
            0 => [198, 22, 82],
            1 => [104, 132, 24],
            2 => [116, 76, 212],
            3 => [14, 116, 204],
            4 => [206, 68, 126],
            5 => [210, 88, 14],
            6 => [22, 138, 68],
            _ => [168, 114, 8],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recur {
    Once(Date),
    /// 7-bit mask: bit 0 = Monday .. bit 6 = Sunday.
    Weekly(u8),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RepeatMode {
    #[default]
    Once,
    Weekly,
    Daily,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            Self::Once => Self::Weekly,
            Self::Weekly => Self::Daily,
            Self::Daily => Self::Once,
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Once, Lang::Vi) => "1 lần",
            (Self::Once, Lang::En) => "Once",
            (Self::Once, Lang::Es) => "1 vez",
            (Self::Once, Lang::Id) => "Sekali",
            (Self::Weekly, Lang::Vi) => "Hàng tuần",
            (Self::Weekly, Lang::En) => "Weekly",
            (Self::Weekly, Lang::Es) => "Semanal",
            (Self::Weekly, Lang::Id) => "Mingguan",
            (Self::Daily, Lang::Vi) => "Mỗi ngày",
            (Self::Daily, Lang::En) => "Daily",
            (Self::Daily, Lang::Es) => "Diario",
            (Self::Daily, Lang::Id) => "Harian",
        }
    }
}

pub fn mon_bit(date: Date) -> u8 {
    let wd = weekday(date.0, date.1, date.2); // 0=Sun..6=Sat
    let mon0 = (wd + 6) % 7; // 0=Mon..6=Sun
    1u8 << mon0
}

impl Recur {
    pub fn matches(self, date: Date) -> bool {
        match self {
            Recur::Once(d) => d == date,
            Recur::Weekly(mask) => (mask & mon_bit(date)) != 0,
        }
    }

    pub fn to_wire(self) -> String {
        match self {
            Recur::Once((y, m, d)) => format!("o:{y:04}-{m:02}-{d:02}"),
            Recur::Weekly(mask) => format!("w:{mask}"),
        }
    }

    pub fn parse_wire(s: &str) -> Option<Self> {
        if let Some(rest) = s.strip_prefix("o:") {
            let mut it = rest.split('-');
            let y: i32 = it.next()?.parse().ok()?;
            let m: u32 = it.next()?.parse().ok()?;
            let d: u32 = it.next()?.parse().ok()?;
            if (1..=12).contains(&m) && (1..=31).contains(&d) {
                return Some(Recur::Once((y, m, d)));
            }
        } else if let Some(rest) = s.strip_prefix("w:") {
            let mask: u8 = rest.parse().ok()?;
            if mask & 0x7F != 0 {
                return Some(Recur::Weekly(mask & 0x7F));
            }
        }
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimetableItem {
    pub id: u32,
    pub title: String,
    pub start_min: Option<u32>,
    pub end_min: Option<u32>,
    pub color: u8,
    pub recur: Recur,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Timetable {
    pub items: Vec<TimetableItem>,
}

fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if c == '\t' || c == '\n' || c == '\r' { ' ' } else { c })
        .collect::<String>()
        .trim()
        .chars()
        .take(140)
        .collect()
}

fn parse_hm(tok: &str) -> Option<u32> {
    let t = tok.trim();
    let (h_s, m_s) = if let Some(p) = t.split_once(':') {
        p
    } else if let Some(p) = t.split_once('h') {
        if p.1.is_empty() { (p.0, "0") } else { p }
    } else if let Some(p) = t.split_once('H') {
        if p.1.is_empty() { (p.0, "0") } else { p }
    } else if let Some(p) = t.split_once('.') {
        p
    } else {
        return None;
    };
    let h: u32 = h_s.parse().ok()?;
    let m: u32 = m_s.parse().ok()?;
    (h < 24 && m < 60).then_some(h * 60 + m)
}

fn parse_range_token(tok: &str) -> Option<(u32, u32)> {
    let (a, b) = tok.split_once('-').or_else(|| tok.split_once('–'))?;
    let s = parse_hm(a)?;
    let e = parse_hm(b)?;
    Some((s, e))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedInput {
    pub title: String,
    pub start_min: Option<u32>,
    pub end_min: Option<u32>,
    pub recur: Recur,
}

/// Parses shorthand timetable input such as:
/// - `07:30-11:15 Lịch học: Adobe Illustrator`
/// - `15:45 - 16:45 ÔN BÀI PTTK`
/// - `10:00 Họp nhóm`
/// - `hang ngay 21:45-22:00 10 TỪ VỰNG`
pub fn parse_input(input: &str, selected: Date, repeat: RepeatMode) -> Option<ParsedInput> {
    let mut words: Vec<&str> = input.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }

    let mut recur = match repeat {
        RepeatMode::Once => Recur::Once(selected),
        RepeatMode::Weekly => Recur::Weekly(mon_bit(selected)),
        RepeatMode::Daily => Recur::Weekly(0x7F),
    };

    // Optional natural recurrence prefix
    if words.len() >= 2 {
        let two = format!("{} {}", words[0].to_lowercase(), words[1].to_lowercase());
        if matches!(two.as_str(), "hàng ngày" | "hang ngay" | "mỗi ngày" | "moi ngay" | "every day") {
            recur = Recur::Weekly(0x7F);
            words.drain(..2);
        } else if matches!(two.as_str(), "hàng tuần" | "hang tuan" | "mỗi tuần" | "moi tuan" | "every week") {
            recur = Recur::Weekly(mon_bit(selected));
            words.drain(..2);
        }
    }
    if let Some(first) = words.first().map(|w| w.to_lowercase()) {
        if matches!(first.as_str(), "daily" | "harian") && words.len() > 1 {
            recur = Recur::Weekly(0x7F);
            words.remove(0);
        } else if matches!(first.as_str(), "weekly" | "mingguan") && words.len() > 1 {
            recur = Recur::Weekly(mon_bit(selected));
            words.remove(0);
        }
    }

    let mut start_min = None;
    let mut end_min = None;

    if let Some(first) = words.first().copied() {
        if let Some((s, e)) = parse_range_token(first) {
            start_min = Some(s);
            end_min = Some(e);
            words.remove(0);
        } else if let Some(s) = parse_hm(first) {
            start_min = Some(s);
            words.remove(0);
            if words.len() >= 2 && matches!(words[0], "-" | "–") {
                if let Some(e) = parse_hm(words[1]) {
                    end_min = Some(e);
                    words.drain(..2);
                }
            }
        }
    }

    if words.first().is_some_and(|w| matches!(*w, "-" | "–" | "|")) {
        words.remove(0);
    }

    let title = clean(&words.join(" "));
    if title.is_empty() {
        return None;
    }

    Some(ParsedInput { title, start_min, end_min, recur })
}

impl Timetable {
    pub fn add_parsed(&mut self, parsed: ParsedInput, color: u8) -> u32 {
        let id = self.items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
        self.items.push(TimetableItem {
            id,
            title: parsed.title,
            start_min: parsed.start_min,
            end_min: parsed.end_min,
            color: color % 8,
            recur: parsed.recur,
        });
        id
    }

    pub fn add_input(&mut self, input: &str, selected: Date, repeat: RepeatMode, color: u8) -> Option<u32> {
        let p = parse_input(input, selected, repeat)?;
        Some(self.add_parsed(p, color))
    }

    pub fn remove(&mut self, id: u32) -> bool {
        let before = self.items.len();
        self.items.retain(|i| i.id != id);
        before != self.items.len()
    }

    pub fn cycle_color(&mut self, id: u32) -> bool {
        let Some(it) = self.items.iter_mut().find(|i| i.id == id) else { return false };
        it.color = (it.color + 1) % 8;
        true
    }

    pub fn for_date(&self, date: Date) -> Vec<&TimetableItem> {
        let mut out: Vec<&TimetableItem> = self.items.iter().filter(|i| i.recur.matches(date)).collect();
        out.sort_by_key(|i| (i.start_min.unwrap_or(0), i.end_min.unwrap_or(0), i.id));
        out
    }

    pub fn month_mask(&self, year: i32, month: u32) -> u32 {
        let days = crate::island::calendar::days_in_month(year, month).min(31);
        let mut mask = 0u32;
        for d in 1..=days {
            if self.items.iter().any(|i| i.recur.matches((year, month, d))) {
                mask |= 1u32 << d;
            }
        }
        mask
    }

    pub fn to_text(&self) -> String {
        let mut out = String::from("# ABRA timetable v1\n");
        for it in &self.items {
            let s = it.start_min.map_or_else(|| "-".to_string(), |v| v.to_string());
            let e = it.end_min.map_or_else(|| "-".to_string(), |v| v.to_string());
            out.push_str(&format!("{}\t{}\t{}\t{}\t{}\t{}\n", it.id, it.recur.to_wire(), s, e, it.color, clean(&it.title)));
        }
        out
    }

    pub fn from_text(text: &str) -> Self {
        let mut items = Vec::new();
        for line in text.trim_start_matches('\u{feff}').lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = line.splitn(6, '\t').collect();
            if f.len() != 6 {
                continue;
            }
            let Ok(id) = f[0].parse::<u32>() else { continue };
            let Some(recur) = Recur::parse_wire(f[1]) else { continue };
            let start_min = f[2].parse::<u32>().ok().filter(|v| *v < 1440);
            let end_min = f[3].parse::<u32>().ok().filter(|v| *v <= 1440);
            let color = f[4].parse::<u8>().unwrap_or(0) % 8;
            let title = clean(f[5]);
            if title.is_empty() || items.iter().any(|x: &TimetableItem| x.id == id) {
                continue;
            }
            items.push(TimetableItem { id, title, start_min, end_min, color, recur });
        }
        Self { items }
    }
}

pub fn format_compact_range(start_min: Option<u32>, end_min: Option<u32>) -> String {
    match (start_min, end_min) {
        (Some(s), Some(e)) if e > s => format!("{:02}:{:02}-{:02}:{:02}", s / 60, s % 60, e / 60, e % 60),
        (Some(s), _) => format!("{:02}:{:02}", s / 60, s % 60),
        _ => String::new(),
    }
}

pub fn format_agenda_range(start_min: Option<u32>, end_min: Option<u32>, lang: Lang) -> String {
    match (start_min, end_min) {
        (Some(s), Some(e)) if e > s => format!("{:02}:{:02}\u{2013}{:02}:{:02}", s / 60, s % 60, e / 60, e % 60),
        (Some(s), _) => format!("{:02}:{:02}", s / 60, s % 60),
        _ => match lang {
            Lang::Vi => "Cả ngày".into(),
            Lang::En => "All day".into(),
            Lang::Es => "Todo el día".into(),
            Lang::Id => "Seharian".into(),
        },
    }
}

/// Sample timetable for Gallery preview (mirrors Image 2's colorful weekly layout).
pub fn sample_preview(lang: Lang) -> Timetable {
    let mut t = Timetable::default();
    let (c1, c2, v1, p1, s1, r1) = match lang {
        Lang::Vi => (
            "Lịch học: Adobe Illustrator",
            "Lịch học: Lập trình Web 1",
            "10 TỪ VỰNG",
            "FINAL PROJECT",
            "ÔN BÀI PTTK",
            "BÁO CÁO RESEARCH",
        ),
        Lang::En => (
            "Class: Design Studio",
            "Class: Web Engineering",
            "10 VOCAB",
            "FINAL PROJECT",
            "STUDY REVIEW",
            "RESEARCH REPORT",
        ),
        Lang::Es => (
            "Clase: Diseño Gráfico",
            "Clase: Prog. Web 1",
            "10 PALABRAS",
            "PROYECTO FINAL",
            "REPASO",
            "INFORME",
        ),
        Lang::Id => (
            "Kuliah: Desain Grafis",
            "Kuliah: Pemrograman Web",
            "10 KOSAKATA",
            "PROYEK AKHIR",
            "ULANG MATERI",
            "LAPORAN RISET",
        ),
    };
    let add = |t: &mut Timetable, title: &str, s: u32, e: u32, color: u8, mask: u8| {
        t.add_parsed(
            ParsedInput { title: title.into(), start_min: Some(s), end_min: Some(e), recur: Recur::Weekly(mask) },
            color,
        );
    };
    add(&mut t, c1, 7 * 60 + 30, 11 * 60 + 15, 0, 0b0001011); // T2, T3, T5
    add(&mut t, c2, 12 * 60 + 30, 15 * 60, 0, 0b0011001);     // T2, T5, T6
    add(&mut t, s1, 15 * 60 + 45, 16 * 60 + 45, 3, 0b0001011); // T2, T3, T5
    add(&mut t, v1, 15 * 60 + 45, 16 * 60 + 45, 1, 0b1111111); // Daily
    add(&mut t, p1, 8 * 60, 9 * 60, 2, 0b0110100);             // T4, T6, T7
    add(&mut t, r1, 18 * 60, 21 * 60, 4, 0b1110111);           // Almost daily
    add(&mut t, v1, 21 * 60 + 45, 22 * 60, 1, 0b1111111);      // Daily evening
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ranges_and_recurrence() {
        let sel = (2026, 11, 30); // Monday
        let p = parse_input("07:30-11:15 Lịch học: Adobe Illustrator", sel, RepeatMode::Once).unwrap();
        assert_eq!(p.title, "Lịch học: Adobe Illustrator");
        assert_eq!(p.start_min, Some(7 * 60 + 30));
        assert_eq!(p.end_min, Some(11 * 60 + 15));
        assert_eq!(p.recur, Recur::Once(sel));

        let p2 = parse_input("hàng ngày 21:45-22:00 10 TỪ VỰNG", sel, RepeatMode::Once).unwrap();
        assert_eq!(p2.title, "10 TỪ VỰNG");
        assert_eq!(p2.recur, Recur::Weekly(0x7F));
        assert_eq!(p2.start_min, Some(21 * 60 + 45));
        assert_eq!(p2.end_min, Some(22 * 60));

        let p3 = parse_input("15h45 - 16h45 ÔN BÀI PTTK", sel, RepeatMode::Weekly).unwrap();
        assert_eq!(p3.title, "ÔN BÀI PTTK");
        assert_eq!(p3.recur, Recur::Weekly(1)); // Monday bit 0
    }

    #[test]
    fn round_trips_and_matches_dates() {
        let mut tb = Timetable::default();
        let id1 = tb.add_input("07:30-11:15 Lịch học: Web 1", (2026, 11, 30), RepeatMode::Weekly, 0).unwrap();
        let id2 = tb.add_input("18:00-21:00 BÁO CÁO RESEARCH", (2026, 12, 2), RepeatMode::Once, 4).unwrap();
        assert!(tb.cycle_color(id2));

        let back = Timetable::from_text(&tb.to_text());
        assert_eq!(back, tb);
        assert_eq!(back.for_date((2026, 11, 30)).len(), 1);
        assert_eq!(back.for_date((2026, 12, 7)).len(), 1); // Next Monday matches weekly
        assert_eq!(back.for_date((2026, 12, 2)).len(), 1);
        assert_eq!(back.for_date((2026, 12, 3)).len(), 0);
        assert!(tb.remove(id1));
    }
}
