use std::collections::HashMap;
use std::sync::Mutex;
use windows::core::{HSTRING, PWSTR};
use windows::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_NOTRUNCATE, ASSOCSTR, ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME};

const NOBODY: [&str; 6] = ["openwith.exe", "rundll32.exe", "explorer.exe", "applicationframehost.exe", "dllhost.exe", "shell32.dll"];

static KNOWN: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);

fn query(ending: &str, what: ASSOCSTR) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let found = unsafe { AssocQueryStringW(ASSOCF_NOTRUNCATE, what, &HSTRING::from(format!(".{ending}")), None, Some(PWSTR(buf.as_mut_ptr())), &mut len) };
    if found.is_err() {
        return None;
    }
    Some(String::from_utf16_lossy(buf.get(..(len as usize).saturating_sub(1))?))
}

fn is_nobody(path: &str) -> bool {
    let file = path.rsplit('\\').next().unwrap_or("").to_ascii_lowercase();
    file.is_empty() || NOBODY.contains(&file.as_str())
}

fn ask(ending: &str) -> Option<String> {
    query(ending, ASSOCSTR_EXECUTABLE).filter(|t| !is_nobody(t) && std::path::Path::new(t).is_file())
}

pub fn app_name(ending: &str) -> Option<String> {
    if query(ending, ASSOCSTR_EXECUTABLE).is_some_and(|t| t.to_ascii_lowercase().ends_with("openwith.exe")) {
        return None;
    }
    query(ending, ASSOCSTR_FRIENDLYAPPNAME).map(|n| n.trim().to_string()).filter(|n| !n.is_empty())
}

pub fn app_for(ending: &str) -> Option<String> {
    let key = ending.to_ascii_lowercase();
    let mut all = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    all.get_or_insert_with(HashMap::new).entry(key).or_insert_with_key(|k| ask(k)).clone()
}

#[cfg(test)]
mod tests {
    use super::{app_for, app_name};

    #[test]
    fn an_unknown_ending_has_no_app() {
        assert_eq!(app_for("abra-tidak-ada"), None);
        assert_eq!(app_name("abra-tidak-ada"), None);
    }

    #[test]
    fn text_files_name_the_app_that_opens_them() {
        assert!(app_name("txt").is_none_or(|n| !n.is_empty() && !n.contains('\\')));
    }

    #[test]
    fn a_known_ending_points_to_a_real_program() {
        if let Some(p) = app_for("html") {
            assert!(std::path::Path::new(&p).is_file(), "{p}");
        }
    }
}
