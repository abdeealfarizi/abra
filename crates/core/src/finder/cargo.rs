use super::trail::{is_virtual, parent};
use super::TRASH;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    None,
    Copy,
    Move,
    Trash,
}

fn plain(p: &str) -> String {
    p.trim_end_matches('\\').to_lowercase()
}

fn disk(p: &str) -> String {
    let low = plain(p);
    match low.strip_prefix("\\\\") {
        Some(share) => share.split('\\').take(2).collect::<Vec<_>>().join("\\"),
        None => low.split('\\').next().unwrap_or("").to_string(),
    }
}

pub fn verb(from: &[String], into: &str, copy: bool, shift: bool) -> Verb {
    if from.is_empty() || into.is_empty() {
        return Verb::None;
    }
    if into == TRASH {
        return Verb::Trash;
    }
    let to = plain(into);
    let inside = |p: &String| to == plain(p) || to.starts_with(&format!("{}\\", plain(p)));
    if is_virtual(into) || from.iter().any(inside) {
        return Verb::None;
    }
    if copy {
        return Verb::Copy;
    }
    if from.iter().all(|p| parent(p).is_some_and(|home| plain(&home) == to)) {
        return Verb::None;
    }
    if shift || from.iter().all(|p| disk(p) == disk(into)) {
        return Verb::Move;
    }
    Verb::Copy
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(list: &[&str]) -> Vec<String> {
        list.iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn the_same_disk_moves_and_another_disk_copies() {
        let one = all(&["C:\\Kerja\\a.txt"]);
        assert_eq!(verb(&one, "C:\\Arsip", false, false), Verb::Move);
        assert_eq!(verb(&one, "D:\\Arsip", false, false), Verb::Copy);
        assert_eq!(verb(&one, "D:\\Arsip", false, true), Verb::Move);
        assert_eq!(verb(&one, "C:\\Arsip", true, false), Verb::Copy);
        assert_eq!(verb(&all(&["\\\\server\\bagi\\a.txt"]), "\\\\server\\bagi\\b", false, false), Verb::Move);
        assert_eq!(verb(&all(&["\\\\server\\bagi\\a.txt"]), "\\\\server\\lain", false, false), Verb::Copy);
    }

    #[test]
    fn dropping_where_it_already_lives_does_nothing_unless_copying() {
        let one = all(&["C:\\Kerja\\a.txt"]);
        assert_eq!(verb(&one, "c:\\kerja\\", false, false), Verb::None);
        assert_eq!(verb(&one, "C:\\Kerja", true, false), Verb::Copy);
        assert_eq!(verb(&all(&["C:\\a.txt"]), "C:\\", false, false), Verb::None);
        assert_eq!(verb(&all(&["C:\\Kerja\\a.txt", "C:\\Lain\\b.txt"]), "C:\\Kerja", false, false), Verb::Move);
    }

    #[test]
    fn a_folder_never_goes_into_itself() {
        let dir = all(&["C:\\Kerja"]);
        assert_eq!(verb(&dir, "C:\\Kerja", false, false), Verb::None);
        assert_eq!(verb(&dir, "C:\\Kerja\\Dalam", true, false), Verb::None);
        assert_eq!(verb(&dir, "C:\\Kerja lama", false, false), Verb::Move);
    }

    #[test]
    fn the_trash_takes_files_and_other_lists_do_not() {
        let one = all(&["C:\\Kerja\\a.txt"]);
        assert_eq!(verb(&one, TRASH, false, false), Verb::Trash);
        assert_eq!(verb(&one, super::super::RECENTS, false, false), Verb::None);
        assert_eq!(verb(&one, "", false, false), Verb::None);
        assert_eq!(verb(&[], "C:\\Kerja", false, false), Verb::None);
    }
}
