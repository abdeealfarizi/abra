use std::collections::HashMap;
use std::sync::Mutex;
use windows::core::{HSTRING, PWSTR};
use windows::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_NOTRUNCATE, ASSOCSTR_EXECUTABLE};

const NOBODY: [&str; 6] = ["openwith.exe", "rundll32.exe", "explorer.exe", "applicationframehost.exe", "dllhost.exe", "shell32.dll"];

static KNOWN: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);

fn ask(ending: &str) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let found = unsafe { AssocQueryStringW(ASSOCF_NOTRUNCATE, ASSOCSTR_EXECUTABLE, &HSTRING::from(format!(".{ending}")), None, Some(PWSTR(buf.as_mut_ptr())), &mut len) };
    if found.is_err() {
        return None;
    }
    let text = String::from_utf16_lossy(buf.get(..(len as usize).saturating_sub(1))?);
    let file = text.rsplit('\\').next().unwrap_or("").to_ascii_lowercase();
    (!file.is_empty() && !NOBODY.contains(&file.as_str()) && std::path::Path::new(&text).is_file()).then_some(text)
}

pub fn app_for(ending: &str) -> Option<String> {
    let key = ending.to_ascii_lowercase();
    let mut all = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    all.get_or_insert_with(HashMap::new).entry(key).or_insert_with_key(|k| ask(k)).clone()
}

#[cfg(test)]
mod tests {
    use super::app_for;

    #[test]
    fn an_unknown_ending_has_no_app() {
        assert_eq!(app_for("abra-tidak-ada"), None);
    }

    #[test]
    fn a_known_ending_points_to_a_real_program() {
        if let Some(p) = app_for("html") {
            assert!(std::path::Path::new(&p).is_file(), "{p}");
        }
    }
}
