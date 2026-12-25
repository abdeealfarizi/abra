use super::{COMPUTER, TRASH};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Front,
    Place(String),
    Reveal(String),
}

const BIN: [&str; 2] = ["shell:recyclebinfolder", "::{645ff040-5081-101b-9f08-00aa002f954e}"];
const PC: [&str; 2] = ["shell:mycomputerfolder", "::{20d04fe0-3aea-1069-a2d8-08002b30309d}"];
const START: [&str; 4] = [
    "shell:appsfolder\\microsoft.windows.explorer",
    "::{f874310e-b6b7-47dc-bc84-b9e6b38f5903}",
    "::{679f85cb-0220-4080-b29b-5540cc05aab6}",
    "::{4336a54d-038b-4685-ab02-99bb52d3fb8b}",
];

pub fn asked(target: &str, is_folder: &dyn Fn(&str) -> bool) -> Option<Ask> {
    let plain = target.trim().trim_matches('"');
    let low = plain.to_lowercase();
    let same = |all: &[&str]| all.contains(&low.trim_start_matches("shell:::").trim_start_matches("shell:::")) || all.contains(&low.as_str());
    if same(&BIN) || low == format!("shell:{}", BIN[1]) {
        return Some(Ask::Place(TRASH.into()));
    }
    if same(&PC) || low == format!("shell:{}", PC[1]) {
        return Some(Ask::Place(COMPUTER.into()));
    }
    if same(&START) || low == "explorer.exe" || low.ends_with("\\explorer.exe") {
        return Some(Ask::Front);
    }
    let real = low.starts_with("\\\\") || low.get(1..3) == Some(":\\");
    (real && is_folder(plain)).then(|| Ask::Place(plain.to_string()))
}

pub fn revealed(program: &str, params: &str) -> Option<Ask> {
    let file = program.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    if file != "explorer.exe" && file != "explorer" {
        return None;
    }
    let rest = params.trim();
    let low = rest.to_lowercase();
    let at = low.strip_prefix("/select,").map(|r| rest.len() - r.len())?;
    let path = rest.get(at..)?.trim().trim_matches('"');
    (!path.is_empty()).then(|| Ask::Reveal(path.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(p: &str) -> bool {
        p.eq_ignore_ascii_case("D:\\Kerja") || p == "D:\\"
    }

    #[test]
    fn folders_open_and_files_do_not() {
        assert_eq!(asked("D:\\Kerja", &folder), Some(Ask::Place("D:\\Kerja".into())));
        assert_eq!(asked("\"D:\\Kerja\"", &folder), Some(Ask::Place("D:\\Kerja".into())));
        assert_eq!(asked("D:\\", &folder), Some(Ask::Place("D:\\".into())));
        assert_eq!(asked("D:\\Kerja\\a.txt", &folder), None);
        assert_eq!(asked("ms-settings:", &folder), None);
        assert_eq!(asked("https://contoh.id", &|_| true), None);
        assert_eq!(asked("", &|_| true), None);
    }

    #[test]
    fn the_file_explorer_app_brings_the_finder_forward() {
        assert_eq!(asked("C:\\Windows\\explorer.exe", &folder), Some(Ask::Front));
        assert_eq!(asked("shell:AppsFolder\\Microsoft.Windows.Explorer", &folder), Some(Ask::Front));
        assert_eq!(asked("::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}", &folder), Some(Ask::Front));
        assert_eq!(asked("C:\\Windows\\iexplorer.exe", &folder), None);
    }

    #[test]
    fn shell_names_of_the_bin_and_the_computer_are_known() {
        assert_eq!(asked("shell:RecycleBinFolder", &folder), Some(Ask::Place(TRASH.into())));
        assert_eq!(asked("::{645FF040-5081-101B-9F08-00AA002F954E}", &folder), Some(Ask::Place(TRASH.into())));
        assert_eq!(asked("shell:::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", &folder), Some(Ask::Place(COMPUTER.into())));
        assert_eq!(asked("::{21EC2020-3AEA-1069-A2DD-08002B30309D}", &folder), None);
    }

    #[test]
    fn select_shows_the_file_in_its_folder() {
        assert_eq!(revealed("explorer.exe", "/select,\"D:\\Kerja\\a b.txt\""), Some(Ask::Reveal("D:\\Kerja\\a b.txt".into())));
        assert_eq!(revealed("C:\\Windows\\explorer.exe", "/select, D:\\a.txt"), Some(Ask::Reveal("D:\\a.txt".into())));
        assert_eq!(revealed("explorer.exe", "\"D:\\Kerja\""), None);
        assert_eq!(revealed("notepad.exe", "/select,D:\\a.txt"), None);
        assert_eq!(revealed("explorer.exe", "/select,"), None);
    }
}
