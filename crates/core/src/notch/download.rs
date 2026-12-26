use crate::i18n::Lang;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Store,
    Steam,
    Browser,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    pub source: Source,
    pub app: String,
    pub name: String,
    pub percent: Option<f32>,
    pub bytes: u64,
}

pub const DONE_LINGER_MS: u32 = 3500;
const RECENT_MS: i64 = 5000;
pub const STALL_MS: u32 = RECENT_MS as u32 + 250;
const ENOUGH_MS: i64 = 500;

#[derive(Clone, Debug, Default)]
pub struct Rate {
    marks: Vec<(u64, i64)>,
    now: i64,
    name: String,
}

impl Rate {
    pub fn follow(&mut self, d: &Download, now_ms: i64) {
        if self.name != d.name {
            self.marks.clear();
            self.name = d.name.clone();
        }
        self.push(d.bytes, now_ms);
    }

    pub fn push(&mut self, bytes: u64, now_ms: i64) {
        self.now = now_ms;
        match self.marks.last() {
            Some((b, _)) if *b == bytes => return,
            Some((b, _)) if *b > bytes => self.marks.clear(),
            _ => {}
        }
        self.marks.push((bytes, now_ms));
        self.marks.retain(|(_, at)| now_ms - at <= RECENT_MS);
    }

    pub fn speed(&self) -> Option<u64> {
        let ((a, from), (b, to)) = (self.marks.first()?, self.marks.last()?);
        let ms = to - from;
        (ms >= ENOUGH_MS && self.now - to <= RECENT_MS).then(|| (b - a) * 1000 / ms as u64)
    }

    pub fn left(&self, bytes: u64, percent: f32) -> Option<u32> {
        let speed = self.speed().filter(|s| *s > 0 && percent > 0.0)?;
        let rest = bytes as f64 * (100.0 - percent.min(100.0)) as f64 / percent as f64;
        Some((rest / speed as f64).ceil() as u32)
    }
}

fn comma(v: f64, digits: usize, lang: Lang) -> String {
    let s = format!("{v:.digits$}");
    if lang == Lang::En { s } else { s.replace('.', ",") }
}

pub fn pace(speed: u64, left: Option<u32>, lang: Lang) -> String {
    let every = if lang == Lang::Id { "dtk" } else { "s" };
    let fast = if speed >= 1_000_000 { format!("{} MB/{every}", comma(speed as f64 / 1e6, 1, lang)) } else { format!("{} KB/{every}", speed / 1000) };
    let Some(s) = left.filter(|s| *s > 0) else { return fast };
    let (n, unit) = match (s, lang) {
        (0..60, _) => (s, every),
        (60..3600, Lang::Id) => (s.div_ceil(60), "mnt"),
        (60..3600, _) => (s.div_ceil(60), "min"),
        (_, Lang::Id) => (s.div_ceil(3600), "jam"),
        _ => (s.div_ceil(3600), "h"),
    };
    match lang {
        Lang::Id => format!("{fast}, {n} {unit} lagi"),
        Lang::En => format!("{fast}, {n} {unit} left"),
        Lang::Es => format!("{fast}, quedan {n} {unit}"),
    }
}

pub fn size_parts(bytes: u64, lang: Lang) -> Option<(String, &'static str)> {
    let b = bytes as f64;
    match bytes {
        0 => None,
        1..1_000_000 => Some((comma(b / 1e3, 0, lang), "KB")),
        1_000_000..1_000_000_000 => Some((comma(b / 1e6, 0, lang), "MB")),
        _ => Some((comma(b / 1e9, 1, lang), "GB")),
    }
}

pub fn label(d: &Download) -> String {
    match d.percent {
        Some(p) => format!("{}", p.clamp(0.0, 100.0).floor() as u32),
        None => size_short(d.bytes),
    }
}

pub fn size_short(b: u64) -> String {
    const K: f64 = 1000.0;
    let f = b as f64;
    if f < K * K {
        format!("{}K", (f / K).round() as u64)
    } else if f < K * K * K {
        format!("{}M", (f / (K * K)).round() as u64)
    } else {
        let g = f / (K * K * K);
        if g < 10.0 {
            format!("{:.1}G", g)
        } else {
            format!("{}G", g.round() as u64)
        }
    }
}

pub fn ring_bitmap(n: u32, r: f32, w: f32, part: f32, rgb: [u8; 3], alpha: u8) -> Vec<u8> {
    curve(n, r, w, (0.0, part.clamp(0.0, 1.0) * 360.0), rgb, alpha)
}

fn curve(n: u32, r: f32, w: f32, (a0, a1): (f32, f32), rgb: [u8; 3], alpha: u8) -> Vec<u8> {
    let mut out = vec![0u8; (n * n * 4) as usize];
    if a1 <= a0 {
        return out;
    }
    let c = n as f32 / 2.0;
    let at = |deg: f32| {
        let t = deg.to_radians();
        (c + r * t.sin(), c - r * t.cos())
    };
    let (e0, e1) = (at(a0), at(a1));
    let span = a1 - a0;
    for y in 0..n {
        for x in 0..n {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (dx, dy) = (px - c, py - c);
            let ang = dx.atan2(-dy).to_degrees().rem_euclid(360.0);
            let rel = (ang - a0).rem_euclid(360.0);
            let d = if rel <= span {
                ((dx * dx + dy * dy).sqrt() - r).abs() - w / 2.0
            } else {
                let d0 = ((px - e0.0).powi(2) + (py - e0.1).powi(2)).sqrt();
                let d1 = ((px - e1.0).powi(2) + (py - e1.1).powi(2)).sqrt();
                d0.min(d1) - w / 2.0
            };
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let a = (cov * alpha as f32).round() as u32;
            let i = ((y * n + x) * 4) as usize;
            out[i] = (rgb[2] as u32 * a / 255) as u8;
            out[i + 1] = (rgb[1] as u32 * a / 255) as u8;
            out[i + 2] = (rgb[0] as u32 * a / 255) as u8;
            out[i + 3] = a as u8;
        }
    }
    out
}

pub fn vdf_value<'a>(text: &'a str, key: &'a str) -> Option<&'a str> {
    vdf_values(text, key).next()
}

pub fn vdf_values<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
    text.lines().filter_map(move |line| {
        let mut parts = line.split('"').skip(1).step_by(2);
        let k = parts.next()?;
        if !k.eq_ignore_ascii_case(key) {
            return None;
        }
        parts.next()
    })
}

pub fn steam_libraries(vdf: &str) -> Vec<String> {
    vdf_values(vdf, "path").map(|p| p.replace("\\\\", "\\")).collect()
}

const STEAM_RUNNING: u64 = 256 | 1024 | 1_048_576;
const STEAM_PAUSED: u64 = 512;

pub fn steam_progress(acf: &str) -> Option<(String, u64, u64)> {
    let flags: u64 = vdf_value(acf, "StateFlags")?.parse().ok()?;
    if flags & STEAM_RUNNING == 0 || flags & STEAM_PAUSED != 0 {
        return None;
    }
    let total: u64 = vdf_value(acf, "BytesToDownload")?.parse().ok()?;
    let done: u64 = vdf_value(acf, "BytesDownloaded").and_then(|v| v.parse().ok()).unwrap_or(0);
    if total == 0 || done >= total {
        return None;
    }
    Some((vdf_value(acf, "name").unwrap_or("Steam").to_string(), done, total))
}

pub fn primary(list: &[Download]) -> Option<&Download> {
    list.iter().max_by(|a, b| a.percent.is_some().cmp(&b.percent.is_some()).then(a.bytes.cmp(&b.bytes)))
}

pub fn amount(d: &Download, lang: Lang) -> String {
    let part = d.percent.unwrap_or(0.0).clamp(0.0, 100.0) as f64 / 100.0;
    let have = d.bytes as f64;
    let all = if part > 0.0 { have / part } else { have };
    if have <= 0.0 {
        return String::new();
    }
    let (unit, div, digits) = if all >= 1e9 { ("GB", 1e9, 1) } else { ("MB", 1e6, 0) };
    let show = |v: f64| {
        let s = format!("{:.digits$}", v / div);
        if lang == Lang::En { s } else { s.replace('.', ",") }
    };
    let of = match lang {
        Lang::Id => "dari",
        Lang::En => "of",
        Lang::Es => "de",
    };
    if part > 0.0 && part < 1.0 {
        format!("{} {of} {} {unit}", show(have), show(all))
    } else {
        format!("{} {unit}", show(have))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dl(percent: Option<f32>, bytes: u64) -> Download {
        Download { source: if percent.is_some() { Source::Store } else { Source::Browser }, app: String::new(), name: "x".into(), percent, bytes }
    }

    #[test]
    fn the_amount_reads_like_a_sentence_in_every_language() {
        let d = |bytes: u64, percent| Download { source: Source::Browser, app: String::new(), name: String::new(), percent, bytes };
        assert_eq!(amount(&d(3_200_000_000, Some(64.0)), Lang::Id), "3,2 dari 5,0 GB");
        assert_eq!(amount(&d(3_200_000_000, Some(64.0)), Lang::En), "3.2 of 5.0 GB");
        assert_eq!(amount(&d(12_000_000, Some(50.0)), Lang::Es), "12 de 24 MB");
        assert_eq!(amount(&d(900_000_000, Some(50.0)), Lang::Id), "0,9 dari 1,8 GB");
        assert_eq!(amount(&d(12_000_000, None), Lang::Id), "12 MB");
        assert_eq!(amount(&d(0, Some(0.0)), Lang::Id), "");
    }

    #[test]
    fn a_ring_starts_at_the_top_and_turns_clockwise() {
        let ink = |part: f32, x: usize, y: usize| ring_bitmap(41, 16.0, 4.0, part, [255, 255, 255], 255)[(y * 41 + x) * 4 + 3] > 200;
        let (right, bottom, left) = ((36, 20), (20, 36), (4, 20));
        assert!(ink(0.5, right.0, right.1) && !ink(0.5, left.0, left.1));
        assert!(!ink(0.2, bottom.0, bottom.1) && ink(0.6, bottom.0, bottom.1));
        assert!([right, bottom, left, (20, 4)].iter().all(|(x, y)| ink(1.0, *x, *y)));
        assert!(ring_bitmap(41, 16.0, 4.0, 0.0, [255, 255, 255], 255).iter().all(|b| *b == 0));
    }

    #[test]
    fn labels() {
        assert_eq!(label(&dl(Some(38.7), 0)), "38");
        assert_eq!(label(&dl(Some(99.99), 0)), "99");
        assert_eq!(label(&dl(Some(100.0), 0)), "100");
        assert_eq!(label(&dl(Some(-3.0), 0)), "0");
        assert_eq!(label(&dl(None, 640_000)), "640K");
        assert_eq!(label(&dl(None, 12_400_000)), "12M");
        assert_eq!(label(&dl(None, 1_440_000_000)), "1.4G");
        assert_eq!(label(&dl(None, 23_000_000_000)), "23G");
    }

    #[test]
    fn steam_manifest() {
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\t\"570\"\n\t\"name\"\t\t\"Game Uji\"\n\t\"StateFlags\"\t\t\"1026\"\n\t\"BytesToDownload\"\t\t\"2000\"\n\t\"BytesDownloaded\"\t\t\"500\"\n}\n";
        assert_eq!(steam_progress(acf), Some(("Game Uji".to_string(), 500, 2000)));
        assert_eq!(steam_progress(&acf.replace("1026", "4")), None, "terpasang penuh");
        assert_eq!(steam_progress(&acf.replace("1026", "1538")), None, "dijeda");
        assert_eq!(steam_progress(&acf.replace("\"500\"", "\"2000\"")), None, "selesai");
        let lib = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}\n";
        assert_eq!(steam_libraries(lib), vec!["C:\\Program Files (x86)\\Steam".to_string(), "D:\\SteamLibrary".to_string()]);
    }

    #[test]
    fn primary_prefers_known_percent() {
        let list = vec![dl(None, 9_000_000), dl(Some(40.0), 100), dl(Some(10.0), 50)];
        assert_eq!(primary(&list).unwrap().percent, Some(40.0));
        assert!(primary(&[]).is_none());
    }

    #[test]
    fn speed_and_time_left_come_from_the_recent_past() {
        let mut r = Rate::default();
        r.push(0, 0);
        assert_eq!(r.speed(), None);
        r.push(2_000_000, 1000);
        assert_eq!((r.speed(), r.left(2_000_000, 50.0)), (Some(2_000_000), Some(1)));
        assert_eq!((r.left(2_000_000, 0.0), r.left(2_000_000, 100.0)), (None, Some(0)));
        r.push(2_000_000, 7000);
        assert_eq!(r.speed(), None, "berhenti");
    }

    #[test]
    fn a_new_download_starts_counting_again() {
        let mut r = Rate::default();
        r.push(9_000_000, 0);
        r.push(10_000_000, 1000);
        r.push(500, 1500);
        assert_eq!(r.speed(), None);
        r.push(1_000_500, 2500);
        assert_eq!(r.speed(), Some(1_000_000));
    }

    #[test]
    fn another_file_does_not_inherit_the_speed() {
        let file = |name: &str, bytes| Download { source: Source::Browser, app: String::new(), name: name.into(), percent: Some(10.0), bytes };
        let mut r = Rate::default();
        r.follow(&file("a.zip", 0), 0);
        r.follow(&file("a.zip", 1_000_000), 1000);
        assert_eq!(r.speed(), Some(1_000_000));
        r.follow(&file("b.zip", 90_000_000), 2000);
        assert_eq!(r.speed(), None);
    }

    #[test]
    fn pace_reads_like_a_sentence() {
        assert_eq!(pace(12_400_000, Some(20), Lang::Id), "12,4 MB/dtk, 20 dtk lagi");
        assert_eq!(pace(12_400_000, Some(20), Lang::En), "12.4 MB/s, 20 s left");
        assert_eq!(pace(12_400_000, Some(20), Lang::Es), "12,4 MB/s, quedan 20 s");
        assert_eq!(pace(640_000, Some(61), Lang::Id), "640 KB/dtk, 2 mnt lagi");
        assert_eq!(pace(640_000, Some(3600), Lang::Id), "640 KB/dtk, 1 jam lagi");
        assert_eq!(pace(640_000, Some(5400), Lang::En), "640 KB/s, 2 h left");
        assert_eq!(pace(640_000, Some(5400), Lang::Es), "640 KB/s, quedan 2 h");
        assert_eq!(pace(5_000_000, None, Lang::Id), "5,0 MB/dtk");
        assert_eq!(pace(999_999_999, Some(0), Lang::Id), "1000,0 MB/dtk");
    }

    #[test]
    fn a_size_splits_into_number_and_unit() {
        assert_eq!(size_parts(340_000_000, Lang::Id), Some(("340".into(), "MB")));
        assert_eq!(size_parts(1_240_000_000, Lang::Id), Some(("1,2".into(), "GB")));
        assert_eq!(size_parts(1_240_000_000, Lang::En), Some(("1.2".into(), "GB")));
        assert_eq!(size_parts(12_000, Lang::En), Some(("12".into(), "KB")));
        assert_eq!(size_parts(0, Lang::En), None);
    }

    #[test]
    fn a_download_that_stops_growing_loses_its_speed() {
        let mut r = Rate::default();
        r.follow(&dl(Some(10.0), 1_000_000), 0);
        r.follow(&dl(Some(20.0), 2_000_000), 1000);
        assert!(r.speed().is_some());
        r.follow(&dl(Some(20.0), 2_000_000), 1000 + STALL_MS as i64);
        assert_eq!(r.speed(), None);
    }
}
