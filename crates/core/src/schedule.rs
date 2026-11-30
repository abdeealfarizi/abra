use crate::i18n::Lang;
use crate::island::calendar::{add_days, days_in_month, shift_month, weekday};
use crate::todo::{self, days_from_civil};

pub type Date = (i32, u32, u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ViewMode {
    Day,
    Week,
    #[default]
    Month,
    Year,
}

impl ViewMode {
    pub const ALL: [ViewMode; 4] = [ViewMode::Day, ViewMode::Week, ViewMode::Month, ViewMode::Year];

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "day" | "hari" | "ngay" => Some(Self::Day),
            "week" | "pekan" | "tuan" => Some(Self::Week),
            "month" | "bulan" | "thang" => Some(Self::Month),
            "year" | "tahun" | "nam" => Some(Self::Year),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Year => "year",
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Day, Lang::Id) => "Hari",
            (Self::Day, Lang::En) => "Day",
            (Self::Day, Lang::Es) => "Día",
            (Self::Day, Lang::Vi) => "Ngày",
            (Self::Week, Lang::Id) => "Pekan",
            (Self::Week, Lang::En) => "Week",
            (Self::Week, Lang::Es) => "Semana",
            (Self::Week, Lang::Vi) => "Tuần",
            (Self::Month, Lang::Id) => "Bulan",
            (Self::Month, Lang::En) => "Month",
            (Self::Month, Lang::Es) => "Mes",
            (Self::Month, Lang::Vi) => "Tháng",
            (Self::Year, Lang::Id) => "Tahun",
            (Self::Year, Lang::En) => "Year",
            (Self::Year, Lang::Es) => "Año",
            (Self::Year, Lang::Vi) => "Năm",
        }
    }

    pub fn short_label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Day, Lang::Id) => "Hr",
            (Self::Day, Lang::En) => "D",
            (Self::Day, Lang::Es) => "D",
            (Self::Day, Lang::Vi) => "Ng",
            (Self::Week, Lang::Id) => "Pk",
            (Self::Week, Lang::En) => "W",
            (Self::Week, Lang::Es) => "S",
            (Self::Week, Lang::Vi) => "Tu",
            (Self::Month, Lang::Id) => "Bl",
            (Self::Month, Lang::En) => "M",
            (Self::Month, Lang::Es) => "M",
            (Self::Month, Lang::Vi) => "Th",
            (Self::Year, Lang::Id) => "Th",
            (Self::Year, Lang::En) => "Y",
            (Self::Year, Lang::Es) => "A",
            (Self::Year, Lang::Vi) => "Nm",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WidgetTheme {
    #[default]
    Classic,
    Blush,
    Butter,
    Matcha,
    Ocean,
    Lavender,
    Sunset,
    Night,
}

impl WidgetTheme {
    pub const ALL: [WidgetTheme; 8] = [
        WidgetTheme::Classic,
        WidgetTheme::Blush,
        WidgetTheme::Butter,
        WidgetTheme::Matcha,
        WidgetTheme::Ocean,
        WidgetTheme::Lavender,
        WidgetTheme::Sunset,
        WidgetTheme::Night,
    ];

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "classic" | "macos" | "default" | "standar" | "shin" | "shin_pink" => Some(Self::Classic),
            "blush" | "rose" | "pastel" | "pink" | "sakura" => Some(Self::Blush),
            "butter" | "cream" | "yellow" | "kuning" => Some(Self::Butter),
            "matcha" | "green" | "hijau" | "mint" => Some(Self::Matcha),
            "ocean" | "laut" | "blue" | "biru" | "sky" => Some(Self::Ocean),
            "lavender" | "lavendel" | "purple" | "ungu" | "lilac" => Some(Self::Lavender),
            "sunset" | "senja" | "orange" | "amber" | "peach" => Some(Self::Sunset),
            "night" | "malam" | "dark" | "gelap" => Some(Self::Night),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Blush => "blush",
            Self::Butter => "butter",
            Self::Matcha => "matcha",
            Self::Ocean => "ocean",
            Self::Lavender => "lavender",
            Self::Sunset => "sunset",
            Self::Night => "night",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Classic => "macOS",
            Self::Blush => "Pastel Merah Muda",
            Self::Butter => "Krim Mentega",
            Self::Matcha => "Matcha",
            Self::Ocean => "Laut",
            Self::Lavender => "Lavendel",
            Self::Sunset => "Senja",
            Self::Night => "Malam",
        }
    }

    pub fn swatch_rgb(self) -> [u8; 3] {
        match self {
            Self::Classic => [236, 236, 240],
            Self::Blush => [246, 178, 204],
            Self::Butter => [252, 224, 132],
            Self::Matcha => [156, 224, 178],
            Self::Ocean => [144, 206, 255],
            Self::Lavender => [198, 172, 252],
            Self::Sunset => [255, 184, 140],
            Self::Night => [44, 44, 54],
        }
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|t| *t == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

pub fn radius_from_round(round: u8) -> f32 {
    10.0 + 26.0 * (round.min(100) as f32 / 100.0)
}

pub fn monday_first_for(week_start: u8, lang: Lang) -> bool {
    match week_start {
        1 => true,
        2 => false,
        _ => lang != Lang::En,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveStatus {
    Now,
    Soon,
    Upcoming,
    Past,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalItem {
    pub title: String,
    pub minute: Option<u32>,
    pub minutes: u32,
    pub link: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Event {
        minutes: u32,
        link: Option<String>,
        live: LiveStatus,
        color_idx: u8,
    },
    Block {
        id: u32,
        end_min: Option<u32>,
        color: u8,
        live: LiveStatus,
        weekly: bool,
    },
    Task {
        id: u32,
        done: bool,
        late: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub title: String,
    pub minute: Option<u32>,
    pub all_day: bool,
    pub kind: EntryKind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DayDots {
    pub has_event: bool,
    pub has_open_task: bool,
    pub has_done_task: bool,
}

impl DayDots {
    pub fn any(self) -> bool {
        self.has_event || self.has_open_task || self.has_done_task
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduleView {
    pub view_year: i32,
    pub view_month: u32,
    pub selected: Date,
    pub mode: ViewMode,
    pub theme: WidgetTheme,
    pub scroll: usize,
    pub adding: Option<String>,
    pub add_color: u8,
    pub add_repeat: crate::timetable::RepeatMode,
    pub caret: bool,
    pub surrogate: Option<u16>,
    pub last_today: Date,
}

impl ScheduleView {
    pub fn new(today: Date) -> Self {
        Self::with_defaults(today, ViewMode::Month, WidgetTheme::Classic)
    }

    pub fn with_defaults(today: Date, mode: ViewMode, theme: WidgetTheme) -> Self {
        Self {
            view_year: today.0,
            view_month: today.1,
            selected: today,
            mode,
            theme,
            scroll: 0,
            adding: None,
            add_color: 0,
            add_repeat: crate::timetable::RepeatMode::Once,
            caret: false,
            surrogate: None,
            last_today: today,
        }
    }

    pub fn set_mode(&mut self, mode: ViewMode) {
        if self.mode != mode {
            self.mode = mode;
            self.view_year = self.selected.0;
            self.view_month = self.selected.1;
            self.scroll = 0;
        }
    }

    pub fn toggle_theme(&mut self) {
        self.theme = self.theme.next();
    }

    pub fn sync_rollover(&mut self, today: Date) -> bool {
        if self.last_today == today {
            return false;
        }
        let was_following_today = self.selected == self.last_today && self.view_year == self.last_today.0 && self.view_month == self.last_today.1;
        self.last_today = today;
        if was_following_today {
            self.view_year = today.0;
            self.view_month = today.1;
            self.selected = today;
            self.scroll = 0;
            return true;
        }
        false
    }

    pub fn shift_month(&mut self, delta: i32, today: Date) {
        let (y, m) = shift_month(self.view_year, self.view_month, delta);
        self.view_year = y;
        self.view_month = m;
        if y == today.0 && m == today.1 {
            self.selected = today;
        } else {
            let max_d = days_in_month(y, m);
            let d = if self.selected.0 == y && self.selected.1 == m {
                self.selected.2.min(max_d)
            } else {
                1
            };
            self.selected = (y, m, d);
        }
        self.scroll = 0;
    }

    pub fn step(&mut self, delta: i32, today: Date) {
        match self.mode {
            ViewMode::Day => {
                let d = add_days(self.selected.0, self.selected.1, self.selected.2, delta);
                self.select_day(d.0, d.1, d.2);
            }
            ViewMode::Week => {
                let d = add_days(self.selected.0, self.selected.1, self.selected.2, delta * 7);
                self.select_day(d.0, d.1, d.2);
            }
            ViewMode::Month => self.shift_month(delta, today),
            ViewMode::Year => {
                let y = (self.view_year + delta).clamp(1970, 2999);
                self.view_year = y;
                if y == today.0 {
                    self.view_month = today.1;
                    self.selected = today;
                } else {
                    let max_d = days_in_month(y, self.view_month);
                    self.selected = (y, self.view_month, self.selected.2.min(max_d));
                }
                self.scroll = 0;
            }
        }
    }

    pub fn open_month(&mut self, year: i32, month: u32, today: Date) {
        let m = month.clamp(1, 12);
        self.view_year = year;
        self.view_month = m;
        self.mode = ViewMode::Month;
        if year == today.0 && m == today.1 {
            self.selected = today;
        } else {
            self.selected = (year, m, 1);
        }
        self.scroll = 0;
    }

    pub fn week_days(&self, monday_first: bool) -> [Date; 7] {
        let wd = weekday(self.selected.0, self.selected.1, self.selected.2) as i32;
        let offset = if monday_first { (wd + 6) % 7 } else { wd };
        let start = add_days(self.selected.0, self.selected.1, self.selected.2, -offset);
        std::array::from_fn(|i| add_days(start.0, start.1, start.2, i as i32))
    }

    pub fn select_day(&mut self, y: i32, m: u32, d: u32) {
        let d = d.clamp(1, days_in_month(y, m));
        self.view_year = y;
        self.view_month = m;
        self.selected = (y, m, d);
        self.scroll = 0;
    }

    pub fn jump_today(&mut self, today: Date) {
        self.view_year = today.0;
        self.view_month = today.1;
        self.selected = today;
        self.scroll = 0;
    }

    pub fn clamp_scroll(&mut self, total: usize, visible: usize) {
        let max = total.saturating_sub(visible);
        if self.scroll > max {
            self.scroll = max;
        }
    }

    pub fn scroll_by(&mut self, delta: i32, total: usize, visible: usize) -> bool {
        let max = total.saturating_sub(visible);
        let next = if delta < 0 {
            self.scroll.saturating_sub(delta.unsigned_abs() as usize)
        } else {
            (self.scroll + delta as usize).min(max)
        };
        if next == self.scroll {
            return false;
        }
        self.scroll = next;
        true
    }

    pub fn is_today(&self, today: Date) -> bool {
        self.selected == today
    }

    pub fn is_current_month(&self, today: Date) -> bool {
        self.view_year == today.0 && self.view_month == today.1
    }

    pub fn push_utf16_unit(&mut self, unit: u16) -> bool {
        let Some(text) = self.adding.as_mut() else { return false };
        match unit {
            8 => {
                text.pop();
                true
            }
            0xD800..=0xDBFF => {
                self.surrogate = Some(unit);
                false
            }
            0xDC00..=0xDFFF => {
                if let Some(hi) = self.surrogate.take() {
                    if let Ok(s) = String::from_utf16(&[hi, unit]) {
                        if text.chars().count() < 120 {
                            text.push_str(&s);
                            return true;
                        }
                    }
                }
                false
            }
            c if c >= 32 => {
                self.surrogate = None;
                if let Some(ch) = char::from_u32(c as u32) {
                    if text.chars().count() < 120 {
                        text.push(ch);
                        return true;
                    }
                }
                false
            }
            _ => false,
        }
    }
}

fn civil_year_from_days(z: i64) -> i32 {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + i64::from(m <= 2)) as i32
}

pub fn iso_week_number(date: Date) -> u32 {
    let d = days_from_civil(date.0, date.1, date.2);
    let dow = ((weekday(date.0, date.1, date.2) + 6) % 7) as i64;
    let thu = d + (3 - dow);
    let thu_year = civil_year_from_days(thu);
    let jan1 = days_from_civil(thu_year, 1, 1);
    ((thu - jan1) / 7 + 1) as u32
}

pub fn year_month_masks(year: i32, today: Date, tasks: &todo::List) -> [(u32, u32); 13] {
    let mut out = [(0u32, 0u32); 13];
    for m in 1..=12u32 {
        out[m as usize] = tasks.month_day_flags(year, m, today);
    }
    out
}

pub fn year_month_counts(year: i32, today: Date, tasks: &todo::List) -> [u16; 13] {
    let masks = year_month_masks(year, today, tasks);
    let mut counts = [0u16; 13];
    for m in 1..=12usize {
        counts[m] = (masks[m].0 | masks[m].1).count_ones() as u16;
    }
    counts
}

pub fn day_summary(entries: &[Entry], lang: Lang) -> String {
    let mut events = 0usize;
    let mut open_tasks = 0usize;
    let mut done_tasks = 0usize;
    for e in entries {
        match &e.kind {
            EntryKind::Event { .. } | EntryKind::Block { .. } => events += 1,
            EntryKind::Task { done: false, .. } => open_tasks += 1,
            EntryKind::Task { done: true, .. } => done_tasks += 1,
        }
    }
    if events == 0 && open_tasks == 0 {
        return match (done_tasks > 0, lang) {
            (true, Lang::Vi) => "Đã xong hết".into(),
            (true, Lang::En) => "All done".into(),
            (true, Lang::Id) => "Semua selesai".into(),
            (true, Lang::Es) => "Todo hecho".into(),
            (false, Lang::Vi) => "Không có lịch".into(),
            (false, Lang::En) => "No events".into(),
            (false, Lang::Id) => "Tidak ada jadwal".into(),
            (false, Lang::Es) => "Sin eventos".into(),
        };
    }
    let ev_word = match lang {
        Lang::Vi => "sự kiện",
        Lang::En => if events == 1 { "event" } else { "events" },
        Lang::Id => "acara",
        Lang::Es => if events == 1 { "evento" } else { "eventos" },
    };
    let tk_word = match lang {
        Lang::Vi => "việc",
        Lang::En => if open_tasks == 1 { "task" } else { "tasks" },
        Lang::Id => "tugas",
        Lang::Es => if open_tasks == 1 { "tarea" } else { "tareas" },
    };
    match (events, open_tasks) {
        (e, 0) => format!("{e} {ev_word}"),
        (0, t) => format!("{t} {tk_word}"),
        (e, t) => format!("{e} {ev_word} · {t} {tk_word}"),
    }
}

pub fn live_status(date: Date, today: Date, now_min: u32, start_min: u32, duration: u32) -> LiveStatus {
    let d_target = days_from_civil(date.0, date.1, date.2);
    let d_today = days_from_civil(today.0, today.1, today.2);
    if d_target < d_today {
        return LiveStatus::Past;
    }
    if d_target > d_today {
        return LiveStatus::Upcoming;
    }
    let end = start_min.saturating_add(duration.max(15));
    if now_min >= start_min && now_min < end {
        LiveStatus::Now
    } else if start_min > now_min && start_min - now_min <= 15 {
        LiveStatus::Soon
    } else if now_min >= end {
        LiveStatus::Past
    } else {
        LiveStatus::Upcoming
    }
}

pub fn merge_day(date: Date, today: Date, now_min: u32, events: &[CalItem], tasks: &todo::List) -> Vec<Entry> {
    let empty_tb = crate::timetable::Timetable::default();
    merge_day_full(date, today, now_min, events, &empty_tb, tasks)
}

pub fn merge_day_full(
    date: Date,
    today: Date,
    now_min: u32,
    events: &[CalItem],
    timetable: &crate::timetable::Timetable,
    tasks: &todo::List,
) -> Vec<Entry> {
    let now_epoch = days_from_civil(today.0, today.1, today.2) * 1440 + now_min as i64;
    let mut items: Vec<(u8, u32, u32, Entry)> = Vec::new();

    for (idx, ev) in events.iter().enumerate() {
        let all_day = ev.minute.is_none();
        let live = match ev.minute {
            Some(m) => live_status(date, today, now_min, m, ev.minutes),
            None => {
                let d_target = days_from_civil(date.0, date.1, date.2);
                let d_today = days_from_civil(today.0, today.1, today.2);
                if d_target < d_today { LiveStatus::Past } else { LiveStatus::Upcoming }
            }
        };
        let sort_min = ev.minute.map_or(0, |m| m + 2);
        items.push((
            0,
            sort_min,
            idx as u32,
            Entry {
                title: ev.title.clone(),
                minute: ev.minute,
                all_day,
                kind: EntryKind::Event {
                    minutes: ev.minutes,
                    link: ev.link.clone(),
                    live,
                    color_idx: (idx % 4) as u8,
                },
            },
        ));
    }

    for blk in timetable.for_date(date) {
        let all_day = blk.start_min.is_none();
        let dur = match (blk.start_min, blk.end_min) {
            (Some(s), Some(e)) if e > s => e - s,
            _ => 45,
        };
        let live = match blk.start_min {
            Some(m) => live_status(date, today, now_min, m, dur),
            None => {
                let d_target = days_from_civil(date.0, date.1, date.2);
                let d_today = days_from_civil(today.0, today.1, today.2);
                if d_target < d_today { LiveStatus::Past } else { LiveStatus::Upcoming }
            }
        };
        let sort_min = blk.start_min.map_or(0, |m| m + 2);
        items.push((
            0,
            sort_min,
            5_000 + blk.id,
            Entry {
                title: blk.title.clone(),
                minute: blk.start_min,
                all_day,
                kind: EntryKind::Block {
                    id: blk.id,
                    end_min: blk.end_min,
                    color: blk.color,
                    live,
                    weekly: matches!(blk.recur, crate::timetable::Recur::Weekly(_)),
                },
            },
        ));
    }

    for t in tasks.for_day(date, today) {
        let minute = t.due.map(|m| m.rem_euclid(1440) as u32);
        let all_day = minute.is_none() && t.day.is_some();
        let late = !t.done && t.due.is_some_and(|d| d <= now_epoch);
        let group = u8::from(t.done);
        let sort_min = match minute {
            Some(m) => m + 2,
            None if all_day => 1,
            None => 2000,
        };
        items.push((
            group,
            sort_min,
            10_000 + t.id,
            Entry {
                title: t.text.clone(),
                minute,
                all_day,
                kind: EntryKind::Task { id: t.id, done: t.done, late },
            },
        ));
    }

    items.sort_by_key(|(g, sm, tie, _)| (*g, *sm, *tie));
    items.into_iter().map(|(_, _, _, e)| e).collect()
}

pub fn month_dots(year: i32, month: u32, today: Date, event_days_mask: u32, tasks: &todo::List) -> [DayDots; 32] {
    let (open_mask, done_mask) = tasks.month_day_flags(year, month, today);
    let mut out = [DayDots::default(); 32];
    let days = days_in_month(year, month).min(31);
    for d in 1..=days {
        let bit = 1u32 << d;
        out[d as usize] = DayDots {
            has_event: (event_days_mask & bit) != 0,
            has_open_task: (open_mask & bit) != 0,
            has_done_task: (done_mask & bit) != 0,
        };
    }
    out
}

pub fn format_time(minute: u32, clock_24h: bool, lang: Lang) -> String {
    let m = minute % 1440;
    let (h, mm) = (m / 60, m % 60);
    if clock_24h {
        let sep = if lang == Lang::Id { '.' } else { ':' };
        format!("{h:02}{sep}{mm:02}")
    } else {
        let h12 = if h % 12 == 0 { 12 } else { h % 12 };
        let p = crate::i18n::day_period(lang, h);
        format!("{h12}:{mm:02} {p}")
    }
}

pub fn format_range(minute: u32, duration: u32, clock_24h: bool, lang: Lang) -> String {
    let start = format_time(minute, clock_24h, lang);
    if duration == 0 {
        return start;
    }
    let end = format_time(minute + duration, clock_24h, lang);
    format!("{start} – {end}")
}

pub fn format_duration(minutes: u32, lang: Lang) -> String {
    if minutes == 0 {
        return String::new();
    }
    let (h, m) = (minutes / 60, minutes % 60);
    let (hu, mu) = match lang {
        Lang::Id => ("j", "mnt"),
        Lang::En => ("h", "m"),
        Lang::Es => ("h", "min"),
        Lang::Vi => ("g", "p"),
    };
    match (h, m) {
        (0, m) => format!("{m}{mu}"),
        (h, 0) => format!("{h}{hu}"),
        (h, m) => format!("{h}{hu} {m}{mu}"),
    }
}

pub fn sample_entries(lang: Lang) -> Vec<Entry> {
    let (a, b, c) = match lang {
        Lang::Id => ("Standup tim", "Ulasan desain", "Kirim laporan"),
        Lang::En => ("Team standup", "Design review", "Send report"),
        Lang::Es => ("Reunión diaria", "Revisión de diseño", "Enviar informe"),
        Lang::Vi => ("Họp nhóm thiết kế", "Hoàn thiện báo cáo", "Gửi báo cáo tuần"),
    };
    vec![
        Entry {
            title: a.into(),
            minute: Some(9 * 60 + 30),
            all_day: false,
            kind: EntryKind::Event {
                minutes: 30,
                link: Some("https://meet.example.com".into()),
                live: LiveStatus::Now,
                color_idx: 0,
            },
        },
        Entry {
            title: b.into(),
            minute: Some(14 * 60),
            all_day: false,
            kind: EntryKind::Task { id: 1, done: false, late: false },
        },
        Entry {
            title: c.into(),
            minute: Some(16 * 60 + 30),
            all_day: false,
            kind: EntryKind::Task { id: 2, done: true, late: false },
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::todo::Civil;

    #[test]
    fn navigation_handles_month_year_and_today_rollover() {
        let today = (2026, 11, 26);
        let mut v = ScheduleView::new(today);
        assert!(v.is_today(today));
        assert!(v.is_current_month(today));
        assert_eq!(v.mode, ViewMode::Month);
        assert_eq!(v.theme, WidgetTheme::Classic);

        v.shift_month(1, today);
        assert_eq!((v.view_year, v.view_month, v.selected), (2026, 12, (2026, 12, 1)));
        assert!(!v.is_today(today));

        v.shift_month(1, today);
        assert_eq!((v.view_year, v.view_month, v.selected), (2027, 1, (2027, 1, 1)));

        v.jump_today(today);
        assert_eq!((v.view_year, v.view_month, v.selected), (2026, 11, today));

        assert!(v.sync_rollover((2026, 11, 27)));
        assert_eq!(v.selected, (2026, 11, 27));

        v.select_day(2026, 12, 5);
        assert!(!v.sync_rollover((2026, 11, 28)));
        assert_eq!(v.selected, (2026, 12, 5));
    }

    #[test]
    fn view_modes_step_week_and_year_drilldown() {
        let today = (2026, 11, 26); // Thursday
        let mut v = ScheduleView::new(today);

        v.set_mode(ViewMode::Day);
        v.step(1, today);
        assert_eq!(v.selected, (2026, 11, 27));
        v.step(-2, today);
        assert_eq!(v.selected, (2026, 11, 25));

        v.set_mode(ViewMode::Week);
        let wk_mon = v.week_days(true);
        assert_eq!(wk_mon[0], (2026, 11, 23));
        assert_eq!(wk_mon[6], (2026, 11, 29));
        let wk_sun = v.week_days(false);
        assert_eq!(wk_sun[0], (2026, 11, 22));
        assert_eq!(wk_sun[6], (2026, 11, 28));
        v.step(1, today);
        assert_eq!(v.selected, (2026, 12, 2));
        assert_eq!((v.view_year, v.view_month), (2026, 12));

        v.set_mode(ViewMode::Year);
        v.step(1, today);
        assert_eq!(v.view_year, 2027);
        v.open_month(2027, 4, today);
        assert_eq!(v.mode, ViewMode::Month);
        assert_eq!(v.selected, (2027, 4, 1));

        v.toggle_theme();
        assert_eq!(v.theme, WidgetTheme::Blush);
        v.toggle_theme();
        assert_eq!(v.theme, WidgetTheme::Butter);
        assert_eq!(WidgetTheme::parse("shin"), Some(WidgetTheme::Classic));
        assert_eq!(WidgetTheme::parse("blush"), Some(WidgetTheme::Blush));
        for t in WidgetTheme::ALL {
            assert_eq!(WidgetTheme::parse(t.key()), Some(t));
        }
        assert!(monday_first_for(1, Lang::En));
        assert!(!monday_first_for(2, Lang::Vi));
        assert!(monday_first_for(0, Lang::Vi));
        assert!(!monday_first_for(0, Lang::En));
        assert!((radius_from_round(0) - 10.0).abs() < 1e-4);
        assert!((radius_from_round(100) - 36.0).abs() < 1e-4);
    }

    #[test]
    fn iso_weeks_and_year_counts_and_day_summary() {
        assert_eq!(iso_week_number((2026, 1, 1)), 1);
        assert_eq!(iso_week_number((2026, 11, 26)), 48);
        assert_eq!(iso_week_number((2023, 1, 1)), 52);
        assert_eq!(iso_week_number((2020, 12, 31)), 53);

        let today = (2026, 11, 26);
        let now = Civil { year: 2026, month: 11, day: 26, hour: 10, minute: 0 };
        let mut list = todo::List::default();
        list.add_on_date("09:00 Họp sáng", (2026, 3, 15), now);
        list.add_on_date("14:00 Review", (2026, 11, 26), now);
        list.add_on_date("16:00 Deploy", (2026, 11, 28), now);
        let counts = year_month_counts(2026, today, &list);
        assert_eq!(counts[3], 1);
        assert_eq!(counts[11], 2);
        assert_eq!(counts[1], 0);

        let vi_samples = sample_entries(Lang::Vi);
        assert_eq!(day_summary(&vi_samples, Lang::Vi), "1 sự kiện · 1 việc");
        assert_eq!(day_summary(&[], Lang::Vi), "Không có lịch");
    }

    #[test]
    fn merges_calendar_events_and_tasks_chronologically() {
        let today = (2026, 11, 26);
        let now = Civil { year: 2026, month: 11, day: 26, hour: 10, minute: 0 };
        let mut list = todo::List::default();
        let t_late = list.add_on_date("09:00 Morning standup prep", today, now).unwrap();
        let t_mid = list.add_on_date("13:00 Lunch with Alex", today, now).unwrap();
        let t_done = list.add_on_date("11:00 Done task", today, now).unwrap();
        list.toggle(t_done);

        let events = vec![
            CalItem { title: "Company holiday".into(), minute: None, minutes: 0, link: None },
            CalItem { title: "Design sync".into(), minute: Some(10 * 60), minutes: 45, link: Some("https://meet.example.com".into()) },
            CalItem { title: "Quick check-in".into(), minute: Some(10 * 60 + 10), minutes: 15, link: None },
        ];

        let merged = merge_day(today, today, 10 * 60, &events, &list);
        let titles: Vec<&str> = merged.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, vec!["Company holiday", "Morning standup prep", "Design sync", "Quick check-in", "Lunch with Alex", "Done task"]);

        assert!(matches!(merged[1].kind, EntryKind::Task { id, done: false, late: true } if id == t_late));
        assert!(matches!(merged[2].kind, EntryKind::Event { live: LiveStatus::Now, .. }));
        assert!(matches!(merged[3].kind, EntryKind::Event { live: LiveStatus::Soon, .. }));
        assert!(matches!(merged[4].kind, EntryKind::Task { id, done: false, late: false } if id == t_mid));
        assert!(matches!(merged[5].kind, EntryKind::Task { id, done: true, .. } if id == t_done));
    }

    #[test]
    fn month_dots_combines_events_and_tasks() {
        let today = (2026, 11, 26);
        let now = Civil { year: 2026, month: 11, day: 26, hour: 10, minute: 0 };
        let mut list = todo::List::default();
        list.add_on_date("15:00 Demo", (2026, 11, 26), now);
        let d2 = list.add_on_date("Archive notes", (2026, 11, 28), now).unwrap();
        list.toggle(d2);

        let event_mask = (1u32 << 26) | (1u32 << 30);
        let dots = month_dots(2026, 11, today, event_mask, &list);
        assert!(dots[26].has_event && dots[26].has_open_task && !dots[26].has_done_task);
        assert!(!dots[28].has_event && !dots[28].has_open_task && dots[28].has_done_task);
        assert!(dots[30].has_event && !dots[30].has_open_task);
        assert!(!dots[1].any());
    }

    #[test]
    fn scroll_clamps_and_utf16_handles_surrogates() {
        let mut v = ScheduleView::new((2026, 11, 26));
        assert!(!v.scroll_by(-1, 5, 3));
        assert!(v.scroll_by(1, 5, 3));
        assert_eq!(v.scroll, 1);
        assert!(v.scroll_by(10, 5, 3));
        assert_eq!(v.scroll, 2);
        v.clamp_scroll(2, 3);
        assert_eq!(v.scroll, 0);

        v.adding = Some(String::new());
        assert!(v.push_utf16_unit('A' as u16));
        // Calendar emoji U+1F4C5 -> surrogate pair 0xD83D, 0xDCC5
        assert!(!v.push_utf16_unit(0xD83D));
        assert!(v.push_utf16_unit(0xDCC5));
        assert_eq!(v.adding.as_deref(), Some("A\u{1F4C5}"));
        assert!(v.push_utf16_unit(8));
        assert_eq!(v.adding.as_deref(), Some("A"));
    }

    #[test]
    fn formats_times_ranges_and_durations() {
        assert_eq!(format_time(14 * 60 + 30, true, Lang::En), "14:30");
        assert_eq!(format_time(14 * 60 + 30, true, Lang::Id), "14.30");
        assert_eq!(format_time(14 * 60 + 30, true, Lang::Vi), "14:30");
        assert_eq!(format_time(14 * 60 + 30, false, Lang::En), "2:30 PM");
        assert_eq!(format_time(14 * 60 + 30, false, Lang::Vi), "2:30 CH");
        assert_eq!(format_range(9 * 60, 45, true, Lang::En), "09:00 – 09:45");
        assert_eq!(format_duration(90, Lang::En), "1h 30m");
        assert_eq!(format_duration(90, Lang::Vi), "1g 30p");
        assert_eq!(format_duration(30, Lang::Id), "30mnt");
        assert_eq!(ViewMode::Year.label(Lang::Vi), "Năm");
    }
}
