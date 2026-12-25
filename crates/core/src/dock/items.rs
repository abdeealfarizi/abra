#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pin {
    pub path: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Win {
    pub hwnd: isize,
    pub path: String,
    pub title: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub key: String,
    pub name: String,
    pub path: String,
    pub pinned: bool,
    pub hwnds: Vec<isize>,
}

impl Item {
    pub fn running(&self) -> bool {
        !self.hwnds.is_empty()
    }
}

pub fn key_of(path: &str) -> String {
    path.replace('/', "\\").to_lowercase().split('\\').map(stable_segment).collect::<Vec<_>>().join("\\")
}

fn is_version(s: &str) -> bool {
    s.contains('.') && s.chars().all(|c| c.is_ascii_digit() || c == '.')
}

fn package_parts(seg: &str) -> Option<(&str, &str, &str)> {
    let parts: Vec<&str> = seg.split('_').collect();
    if parts.len() == 5 && is_version(parts[1]) && !parts[0].is_empty() && !parts[4].is_empty() {
        Some((parts[0], parts[3], parts[4]))
    } else {
        None
    }
}

fn stable_segment(seg: &str) -> String {
    if let Some(v) = seg.strip_prefix("app-") {
        if is_version(v) || v.chars().all(|c| c.is_ascii_digit()) && !v.is_empty() {
            return "app-*".to_string();
        }
    }
    match package_parts(seg) {
        Some((name, resource, publisher)) => format!("{name}__{resource}__{publisher}"),
        None => seg.to_string(),
    }
}

pub fn package_family(path: &str) -> Option<String> {
    let p = path.replace('/', "\\");
    let lower = p.to_lowercase();
    let at = lower.find("\\windowsapps\\")? + "\\windowsapps\\".len();
    let seg = p[at..].split('\\').next()?;
    let (name, _, publisher) = package_parts(seg)?;
    Some(format!("{name}_{publisher}"))
}

fn display_name(w: &Win) -> String {
    if !w.name.trim().is_empty() {
        return w.name.trim().to_string();
    }
    if w.path.to_lowercase().starts_with("shell:") {
        let t = w.title.split(" - ").next().unwrap_or(&w.title).trim();
        if !t.is_empty() {
            return t.to_string();
        }
    }
    name_from_path(&w.path)
}

pub fn name_from_path(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let stem = match file.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => file,
    };
    for suffix in [".Root", ".Desktop", ".App", ".Win32", ".x64"] {
        if let Some(base) = stem.strip_suffix(suffix) {
            if !base.is_empty() {
                return base.to_string();
            }
        }
    }
    stem.to_string()
}

pub fn stale_name(stored: &str, old: &[String], fresh: &str) -> bool {
    let (stored, fresh) = (stored.trim(), fresh.trim());
    !fresh.is_empty() && stored != fresh && old.iter().any(|o| !o.trim().is_empty() && o.trim() == stored)
}

pub const SEPARATOR_LINE: &str = "#separator";
pub const LEADING_SEPARATOR: &str = "";

pub fn parse_pins(text: &str, name_for: &dyn Fn(&str) -> String) -> (Vec<Pin>, Vec<String>) {
    let mut pins: Vec<Pin> = Vec::new();
    let mut seps: Vec<String> = Vec::new();
    for l in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if l == SEPARATOR_LINE {
            let k = pins.last().map(|p| key_of(&p.path)).unwrap_or_default();
            if !seps.contains(&k) {
                seps.push(k);
            }
            continue;
        }
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        pins.push(match l.split_once('\t') {
            Some((p, n)) if !n.trim().is_empty() => Pin { path: p.to_string(), name: n.trim().to_string() },
            _ => Pin { path: l.to_string(), name: name_for(l) },
        });
    }
    (pins, seps)
}

pub fn format_pins(pins: &[Pin], seps: &[String]) -> String {
    let mut out = String::new();
    if !pins.is_empty() && seps.iter().any(|k| k == LEADING_SEPARATOR) {
        out += SEPARATOR_LINE;
        out.push('\n');
    }
    for p in pins {
        out += &format!("{}\t{}\n", p.path, p.name);
        if seps.contains(&key_of(&p.path)) {
            out += SEPARATOR_LINE;
            out.push('\n');
        }
    }
    out
}

pub fn hand_over_separator(pins: &[Pin], seps: &mut Vec<String>, key: &str) {
    let Some(at) = pins.iter().position(|p| key_of(&p.path) == key) else { return };
    if !seps.iter().any(|k| k == key) {
        return;
    }
    seps.retain(|k| k != key);
    let prev = if at == 0 { LEADING_SEPARATOR.to_string() } else { key_of(&pins[at - 1].path) };
    if !seps.contains(&prev) {
        seps.push(prev);
    }
}

pub fn separator_after(items: &[Item], i: usize, seps: &[String]) -> bool {
    items.get(i).is_some_and(|it| it.pinned && seps.contains(&it.key))
}

pub fn separator_before_pins(items: &[Item], seps: &[String]) -> bool {
    items.first().is_some_and(|it| it.pinned) && seps.iter().any(|k| k == LEADING_SEPARATOR)
}

pub fn merge(pins: &[Pin], wins: &[Win], recent: &dyn Fn(isize) -> i64, seen: &mut Vec<String>) -> Vec<Item> {
    let mut items: Vec<Item> = pins
        .iter()
        .map(|p| Item { key: key_of(&p.path), name: p.name.clone(), path: p.path.clone(), pinned: true, hwnds: vec![] })
        .collect();

    let mut extra: Vec<Item> = Vec::new();
    for w in wins {
        let key = key_of(&w.path);
        let slot = items.iter_mut().chain(extra.iter_mut()).find(|i| i.key == key);
        match slot {
            Some(i) => {
                if i.hwnds.is_empty() && !w.path.is_empty() {
                    i.path = w.path.clone();
                }
                i.hwnds.push(w.hwnd);
            }
            None => extra.push(Item {
                key,
                name: display_name(w),
                path: w.path.clone(),
                pinned: false,
                hwnds: vec![w.hwnd],
            }),
        }
    }

    seen.retain(|k| extra.iter().any(|i| &i.key == k));
    for i in &extra {
        if !seen.contains(&i.key) {
            seen.push(i.key.clone());
        }
    }
    extra.sort_by_key(|i| seen.iter().position(|k| k == &i.key).unwrap_or(usize::MAX));
    items.extend(extra);

    for i in &mut items {
        i.hwnds.sort_by_key(|h| std::cmp::Reverse(recent(*h)));
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(p: &str) -> Pin {
        Pin { path: p.into(), name: name_from_path(p) }
    }
    fn win(h: isize, p: &str) -> Win {
        Win { hwnd: h, path: p.into(), title: String::new(), name: String::new() }
    }

    #[test]
    fn pins_come_first_in_pin_order_even_when_not_running() {
        let mut seen = vec![];
        let items = merge(&[pin("C:\\a.exe"), pin("C:\\b.exe")], &[], &|_| 0, &mut seen);
        assert_eq!(items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert!(items.iter().all(|i| i.pinned && !i.running()));
    }

    #[test]
    fn running_pinned_app_gets_its_windows_and_stays_in_place() {
        let mut seen = vec![];
        let items = merge(&[pin("C:\\a.exe"), pin("C:\\b.exe")], &[win(5, "c:\\B.EXE")], &|_| 0, &mut seen);
        assert!(!items[0].running());
        assert_eq!(items[1].hwnds, vec![5]);
    }

    #[test]
    fn updated_store_app_still_matches_its_old_pin() {
        let old = "C:\\Program Files\\WindowsApps\\Claude_5.11492.2.0_x64__pzs8sxrjxfjjc\\app\\claude.exe";
        let new = "C:\\Program Files\\WindowsApps\\Claude_5.11492.5.0_x64__pzs8sxrjxfjjc\\app\\claude.exe";
        assert_eq!(key_of(old), key_of(new));
        let mut seen = vec![];
        let items = merge(&[pin(old)], &[win(7, new)], &|_| 0, &mut seen);
        assert_eq!(items.len(), 1);
        assert!(items[0].pinned && items[0].running());
        assert_eq!(items[0].path, new);
        assert_eq!(package_family(old).as_deref(), Some("Claude_pzs8sxrjxfjjc"));
        assert_eq!(package_family("C:\\Windows\\notepad.exe"), None);
    }

    #[test]
    fn squirrel_versioned_folder_is_ignored_in_key() {
        assert_eq!(key_of("C:\\Users\\u\\AppData\\Local\\Discord\\app-1.0.9001\\Discord.exe"), key_of("C:\\Users\\u\\AppData\\Local\\Discord\\app-1.0.9002\\Discord.exe"));
        assert_ne!(key_of("C:\\a\\app-data\\x.exe"), key_of("C:\\a\\app-1.0\\x.exe"));
    }

    #[test]
    fn unpinned_apps_keep_first_seen_order_across_calls() {
        let mut seen = vec![];
        merge(&[], &[win(1, "C:\\x.exe")], &|_| 0, &mut seen);
        let items = merge(&[], &[win(2, "C:\\y.exe"), win(1, "C:\\x.exe")], &|_| 0, &mut seen);
        assert_eq!(items[0].name, "x");
        assert_eq!(items[1].name, "y");
    }

    #[test]
    fn closed_apps_are_forgotten_so_they_reappear_last() {
        let mut seen = vec![];
        merge(&[], &[win(1, "C:\\x.exe"), win(2, "C:\\y.exe")], &|_| 0, &mut seen);
        merge(&[], &[win(2, "C:\\y.exe")], &|_| 0, &mut seen);
        let items = merge(&[], &[win(2, "C:\\y.exe"), win(1, "C:\\x.exe")], &|_| 0, &mut seen);
        assert_eq!(items[0].name, "y");
        assert_eq!(items[1].name, "x");
    }

    #[test]
    fn windows_of_one_app_are_grouped_and_sorted_by_recent_focus() {
        let mut seen = vec![];
        let recent = |h: isize| match h {
            10 => 100,
            11 => 300,
            12 => 200,
            _ => 0,
        };
        let items = merge(&[], &[win(10, "C:\\x.exe"), win(11, "C:\\x.exe"), win(12, "C:\\x.exe")], &recent, &mut seen);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].hwnds, vec![11, 12, 10]);
    }

    #[test]
    fn store_apps_are_named_from_their_window_title() {
        let mut seen = vec![];
        let w = Win { hwnd: 1, path: "shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".into(), title: "Calculator - Standard".into(), name: String::new() };
        let items = merge(&[], &[w], &|_| 0, &mut seen);
        assert_eq!(items[0].name, "Calculator");
    }

    #[test]
    fn friendly_name_from_metadata_wins_over_file_stem() {
        let mut seen = vec![];
        let w = Win { hwnd: 1, path: "C:\\Office\\WINWORD.EXE".into(), title: "Doc1 - Word".into(), name: "Microsoft Word".into() };
        let items = merge(&[], &[w], &|_| 0, &mut seen);
        assert_eq!(items[0].name, "Microsoft Word");
    }

    fn names(pins: &[Pin]) -> Vec<&str> {
        pins.iter().map(|p| p.name.as_str()).collect()
    }

    #[test]
    fn separator_lines_attach_to_the_pin_before_them() {
        let text = "#separator\nC:\\a.exe\tA\n#separator\n#separator\n# komentar\nC:\\b.exe\tB\nC:\\c.exe\tC\n#separator\n";
        let (pins, seps) = parse_pins(text, &|p| name_from_path(p));
        assert_eq!(names(&pins), ["A", "B", "C"]);
        assert_eq!(seps, vec![LEADING_SEPARATOR.to_string(), key_of("C:\\a.exe"), key_of("C:\\c.exe")]);
    }

    #[test]
    fn old_style_files_still_parse_without_separators() {
        let (pins, seps) = parse_pins("\u{feff}C:\\a.exe\tA\r\n\r\nC:\\x\\b.exe\r\n", &|p| name_from_path(p));
        assert_eq!(names(&pins), ["A", "b"]);
        assert!(seps.is_empty());
    }

    #[test]
    fn separators_round_trip_and_follow_their_pin_when_reordered() {
        let mut pins = vec![pin("C:\\a.exe"), pin("C:\\b.exe"), pin("C:\\c.exe")];
        let seps = vec![key_of("C:\\a.exe"), key_of("C:\\gone.exe")];
        let text = format_pins(&pins, &seps);
        assert_eq!(text, "C:\\a.exe\ta\n#separator\nC:\\b.exe\tb\nC:\\c.exe\tc\n");
        let (back, back_seps) = parse_pins(&text, &|p| name_from_path(p));
        assert_eq!(back, pins);
        assert_eq!(back_seps, vec![key_of("C:\\a.exe")]);
        crate::dock::reorder::move_to(&mut pins, 0, 2);
        assert_eq!(format_pins(&pins, &back_seps), "C:\\b.exe\tb\nC:\\a.exe\ta\n#separator\nC:\\c.exe\tc\n");
    }

    #[test]
    fn leading_and_trailing_separators_round_trip() {
        let pins = vec![pin("C:\\a.exe"), pin("C:\\b.exe")];
        let seps = vec![key_of("C:\\b.exe"), LEADING_SEPARATOR.to_string()];
        let text = format_pins(&pins, &seps);
        assert_eq!(text, "#separator\nC:\\a.exe\ta\nC:\\b.exe\tb\n#separator\n");
        let (back, back_seps) = parse_pins(&text, &|p| name_from_path(p));
        assert_eq!(back, pins);
        assert_eq!(back_seps, vec![LEADING_SEPARATOR.to_string(), key_of("C:\\b.exe")]);
        assert_eq!(format_pins(&[], &back_seps), "");
    }

    #[test]
    fn unpinning_the_app_before_a_separator_keeps_the_separator() {
        let (a, b, c) = (key_of("C:\\a.exe"), key_of("C:\\b.exe"), key_of("C:\\c.exe"));
        let pins = [pin("C:\\a.exe"), pin("C:\\b.exe"), pin("C:\\c.exe")];
        let mut seps = vec![b.clone()];
        hand_over_separator(&pins, &mut seps, &b);
        assert_eq!(seps, vec![a.clone()]);
        hand_over_separator(&pins, &mut seps, &a);
        assert_eq!(seps, vec![LEADING_SEPARATOR.to_string()]);
        hand_over_separator(&pins, &mut seps, &c);
        assert_eq!(seps, vec![LEADING_SEPARATOR.to_string()]);
        let mut both = vec![a.clone(), b.clone()];
        hand_over_separator(&pins, &mut both, &b);
        assert_eq!(both, vec![a]);
    }

    #[test]
    fn separators_show_at_both_ends_of_the_pinned_group() {
        let mut seen = vec![];
        let pins = [pin("C:\\a.exe"), pin("C:\\b.exe")];
        let seps = vec![LEADING_SEPARATOR.to_string(), key_of("C:\\b.exe")];
        let items = merge(&pins, &[win(1, "C:\\x.exe")], &|_| 0, &mut seen);
        assert!(separator_before_pins(&items, &seps));
        assert!(!separator_after(&items, 0, &seps));
        assert!(separator_after(&items, 1, &seps), "pemisah di ujung kanan tetap tampil");
        assert!(!separator_after(&items, 2, &seps));
        assert!(!separator_after(&items, 9, &seps));
        let only_running = merge(&[], &[win(1, "C:\\x.exe")], &|_| 0, &mut seen);
        assert!(!separator_before_pins(&only_running, &seps));
    }

    #[test]
    fn names_come_from_file_stem() {
        assert_eq!(name_from_path("C:\\Program Files\\App\\my.app.exe"), "my.app");
        assert_eq!(name_from_path("noext"), "noext");
    }

    #[test]
    fn stale_name_only_replaces_untouched_names() {
        let old = vec!["WhatsApp.Root".to_string(), "WhatsApp".to_string(), String::new()];
        assert!(stale_name("WhatsApp.Root", &old, "WhatsApp"));
        assert!(!stale_name("WhatsApp", &old, "WhatsApp"));
        assert!(!stale_name("Chat", &old, "WhatsApp"));
        assert!(!stale_name("WhatsApp.Root", &old, ""));
        assert!(!stale_name("", &old, "WhatsApp"));
    }
}
