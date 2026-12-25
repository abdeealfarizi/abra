use crate::i18n::{tr, Lang};
use crate::todo::days_from_civil;

const KINDS: [(&str, &[&str]); 12] = [
    ("Dokumen PDF", &["pdf"]),
    ("Berkas Gambar", &["png", "jpg", "jpeg", "gif", "webp", "heic", "bmp", "svg", "tif", "tiff", "ico"]),
    ("Film", &["mp4", "mov", "mkv", "avi", "webm", "wmv", "m4v"]),
    ("Berkas Audio", &["mp3", "wav", "flac", "m4a", "aac", "ogg", "wma"]),
    ("Dokumen Word", &["doc", "docx", "odt", "rtf"]),
    ("Lembar Kerja", &["xls", "xlsx", "csv", "ods"]),
    ("Presentasi", &["ppt", "pptx", "odp", "key"]),
    ("Dokumen Teks", &["txt", "md", "log", "json", "xml", "yml", "yaml", "toml", "ini", "cfg"]),
    ("Arsip", &["zip", "rar", "7z", "tar", "gz", "iso"]),
    ("Kode Sumber", &["py", "js", "ts", "jsx", "tsx", "rs", "c", "cpp", "h", "hpp", "cs", "java", "kt", "go", "rb", "php", "sh", "bat", "cmd", "ps1", "css", "sql", "lua", "swift", "dart"]),
    ("Halaman Web", &["html", "htm", "mht"]),
    ("Aplikasi", &["exe", "msi", "lnk", "appref-ms"]),
];

pub fn kind(name: &str, is_dir: bool) -> &'static str {
    if is_dir {
        return "Folder";
    }
    let ending = match name.rsplit_once('.') {
        Some((stem, e)) if !stem.is_empty() => e.to_lowercase(),
        _ => return "Berkas",
    };
    KINDS.iter().find(|(_, all)| all.contains(&ending.as_str())).map_or("Berkas", |(k, _)| k)
}

pub fn size(bytes: u64, comma: bool) -> String {
    let b = bytes as f64;
    let text = match bytes {
        0 => "0 KB".to_string(),
        1..=999 => format!("{bytes} B"),
        1_000..=999_999 => format!("{:.0} KB", (b / 1e3).min(999.0)),
        1_000_000..=999_999_999 => format!("{:.1} MB", b / 1e6),
        _ => format!("{:.2} GB", b / 1e9),
    };
    if comma { text.replace('.', ",") } else { text }
}

const MONTHS: [[&str; 12]; 3] = [
    ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"],
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
    ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"],
];

fn clock(h: u32, mi: u32, dot: &str, full_day: bool) -> String {
    if full_day {
        return format!("{h:02}{dot}{mi:02}");
    }
    let twelve = if h.is_multiple_of(12) { 12 } else { h % 12 };
    format!("{twelve}{dot}{mi:02} {}", if h < 12 { "AM" } else { "PM" })
}

pub fn moment((y, mo, d, h, mi): (i32, u32, u32, u32, u32), (ty, tm, td): (i32, u32, u32), lang: Lang, full_day: bool) -> String {
    let named = match days_from_civil(ty, tm, td) - days_from_civil(y, mo, d) {
        0 => Some("Hari ini"),
        1 => Some("Kemarin"),
        _ => None,
    };
    let row = match lang {
        Lang::Id => &MONTHS[0],
        Lang::En => &MONTHS[1],
        Lang::Es => &MONTHS[2],
    };
    let month = row.get((mo.max(1) - 1) as usize).copied().unwrap_or("");
    match (lang, named) {
        (Lang::Id, Some(n)) => format!("{n} pukul {}", clock(h, mi, ".", full_day)),
        (Lang::Id, None) => format!("{d} {month} {y} {}", clock(h, mi, ".", full_day)),
        (Lang::En, Some(n)) => format!("{} at {}", tr(lang, n), clock(h, mi, ":", full_day)),
        (Lang::En, None) => format!("{month} {d}, {y} at {}", clock(h, mi, ":", full_day)),
        (Lang::Es, Some(n)) => format!("{}, {}", tr(lang, n), clock(h, mi, ":", full_day)),
        (Lang::Es, None) => format!("{d} {month} {y}, {}", clock(h, mi, ":", full_day)),
    }
}

pub fn stamp((y, mo, d, h, mi): (i32, u32, u32, u32, u32), (ty, tm, td): (i32, u32, u32), lang: Lang, full_day: bool) -> String {
    let named = match days_from_civil(ty, tm, td) - days_from_civil(y, mo, d) {
        0 => Some("Hari ini"),
        1 => Some("Kemarin"),
        _ => None,
    };
    let (dot, day) = match (lang, named) {
        (Lang::Id, Some(n)) => (".", format!("{n} ")),
        (_, Some(n)) => (":", format!("{}, ", tr(lang, n))),
        (Lang::Id, None) => (".", format!("{d:02}/{mo:02}/{y} ")),
        (Lang::En, None) => (":", format!("{mo}/{d}/{y}, ")),
        (Lang::Es, None) => (":", format!("{d}/{mo}/{y}, ")),
    };
    format!("{day}{}", clock(h, mi, dot, full_day))
}

pub fn folder(path: &str) -> &str {
    let mut parts = path.rsplit(['\\', '/']);
    parts.next();
    parts.next().unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kind_comes_from_the_ending() {
        assert_eq!(kind("Laporan.PDF", false), "Dokumen PDF");
        assert_eq!(kind("foto.jpeg", false), "Berkas Gambar");
        assert_eq!(kind("Folder.pdf", true), "Folder");
        assert_eq!(kind("tanpa akhiran", false), "Berkas");
        assert_eq!(kind("arsip.tar.gz", false), "Arsip");
        assert_eq!(kind(".gitignore", false), "Berkas");
    }

    #[test]
    fn sizes_read_like_finder() {
        assert_eq!(size(0, false), "0 KB");
        assert_eq!(size(512, false), "512 B");
        assert_eq!(size(999_499, false), "999 KB");
        assert_eq!(size(5_640_000, false), "5.6 MB");
        assert_eq!(size(5_640_000, true), "5,6 MB");
        assert_eq!(size(2_345_000_000, true), "2,35 GB");
    }

    #[test]
    fn dates_follow_the_language_and_the_clock() {
        let t = (2025, 1, 30, 16, 5);
        let now = (2026, 3, 1);
        assert_eq!(stamp(t, now, Lang::Id, true), "30/01/2025 16.05");
        assert_eq!(stamp(t, now, Lang::Id, false), "30/01/2025 4.05 PM");
        assert_eq!(stamp(t, now, Lang::En, false), "1/30/2025, 4:05 PM");
        assert_eq!(stamp((2025, 1, 30, 0, 5), now, Lang::Es, false), "30/1/2025, 12:05 AM");
    }

    #[test]
    fn the_finder_says_at_between_day_and_clock() {
        let now = (2026, 3, 1);
        assert_eq!(moment((2026, 3, 1, 9, 5), now, Lang::Id, true), "Hari ini pukul 09.05");
        assert_eq!(moment((2026, 3, 1, 9, 36), now, Lang::En, false), "Today at 9:36 AM");
        assert_eq!(moment((2026, 2, 28, 19, 21), now, Lang::En, false), "Yesterday at 7:21 PM");
        assert_eq!(moment((2025, 9, 12, 7, 28), now, Lang::En, false), "Sep 12, 2025 at 7:28 AM");
        assert_eq!(moment((2025, 9, 12, 7, 28), now, Lang::Id, true), "12 Sep 2025 07.28");
        assert_eq!(moment((2026, 2, 28, 8, 0), now, Lang::Es, true), "Ayer, 08:00");
    }

    #[test]
    fn code_and_pages_have_their_own_kind() {
        assert_eq!(kind("skrip.py", false), "Kode Sumber");
        assert_eq!(kind("indeks.html", false), "Halaman Web");
        assert_eq!(kind("pasang.exe", false), "Aplikasi");
    }

    #[test]
    fn the_last_two_days_are_named() {
        assert_eq!(stamp((2026, 3, 1, 9, 5), (2026, 3, 1), Lang::Id, true), "Hari ini 09.05");
        assert_eq!(stamp((2026, 2, 28, 19, 21), (2026, 3, 1), Lang::En, false), "Yesterday, 7:21 PM");
        assert_eq!(stamp((2025, 12, 31, 8, 0), (2026, 1, 1), Lang::Es, true), "Ayer, 08:00");
        assert_eq!(stamp((2026, 3, 2, 8, 0), (2026, 3, 1), Lang::Id, true), "02/03/2026 08.00");
        assert_eq!(stamp((2026, 2, 27, 8, 0), (2026, 3, 1), Lang::Id, true), "27/02/2026 08.00");
    }

    #[test]
    fn the_folder_is_the_one_right_above() {
        assert_eq!(folder("D:\\Kerja\\Kuliah\\bab1.docx"), "Kuliah");
        assert_eq!(folder("D:\\bab1.docx"), "D:");
        assert_eq!(folder("bab1.docx"), "");
    }
}
