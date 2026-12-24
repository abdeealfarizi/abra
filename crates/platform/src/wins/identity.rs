use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};

pub fn aumid(hwnd: isize) -> Option<String> {
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(HWND(hwnd as *mut _)).ok()?;
        let mut pv = store.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let s = PropVariantToStringAlloc(&pv).ok().and_then(|p| {
            let text = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const _));
            text
        });
        let _ = PropVariantClear(&mut pv);
        s.filter(|t| !t.is_empty())
    }
}

pub fn shell_path(aumid: &str) -> String {
    format!("shell:AppsFolder\\{aumid}")
}

static PACKAGED: std::sync::Mutex<Option<std::collections::HashMap<String, Option<String>>>> = std::sync::Mutex::new(None);

fn attr(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag;
    while let Some(at) = rest.find(name) {
        let before = rest[..at].chars().last();
        let after = &rest[at + name.len()..];
        if before.is_some_and(char::is_whitespace) {
            if let Some(v) = after.trim_start().strip_prefix('=') {
                let v = v.trim_start();
                let q = v.chars().next().filter(|c| *c == '"' || *c == '\'')?;
                return v[1..].split(q).next().map(str::to_string);
            }
        }
        rest = after;
    }
    None
}

fn manifest_app_id(manifest: &str, exe_rel: &str) -> Option<String> {
    let norm = |s: &str| s.replace('/', "\\").trim_start_matches(".\\").to_lowercase();
    let want = norm(exe_rel);
    let apps: Vec<(String, Option<String>)> = manifest
        .split("<Application")
        .skip(1)
        .filter(|s| s.starts_with(char::is_whitespace))
        .filter_map(|s| {
            let tag = &s[..s.find('>')?];
            Some((attr(tag, "Id")?, attr(tag, "Executable")))
        })
        .collect();
    if let Some((id, _)) = apps.iter().find(|(_, exe)| exe.as_deref().is_some_and(|e| norm(e) == want)) {
        return Some(id.clone());
    }
    match apps.as_slice() {
        [(id, _)] => Some(id.clone()),
        _ => None,
    }
}

fn package_dir(path: &str) -> Option<(String, String)> {
    let p = path.replace('/', "\\");
    let at = p.to_lowercase().find("\\windowsapps\\")? + "\\windowsapps\\".len();
    let (seg, rel) = p[at..].split_once('\\')?;
    Some((format!("{}{seg}", &p[..at]), rel.to_string()))
}

fn resolve_packaged(path: &str) -> Option<String> {
    let family = nacre_core::dock::items::package_family(path)?;
    let (dir, rel) = package_dir(path)?;
    let manifest = std::fs::read_to_string(format!("{dir}\\AppxManifest.xml")).ok()?;
    let id = manifest_app_id(&manifest, &rel)?;
    Some(shell_path(&format!("{family}!{id}")))
}

pub fn packaged_shell_path(path: &str) -> Option<String> {
    let path = path.split('?').next().unwrap_or(path);
    let lower = path.replace('/', "\\").to_lowercase();
    if lower.starts_with("shell:") || !lower.contains("\\windowsapps\\") {
        return None;
    }
    if let Some(hit) = PACKAGED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).get(&lower) {
        return hit.clone();
    }
    let r = resolve_packaged(path);
    if let Some(sp) = &r {
        crate::log::line("ikon", &format!("paket: {path} -> {sp}"));
    }
    PACKAGED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert(lower, r.clone());
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    const MULTI: &str = r#"<?xml version="1.0"?><Package><Identity Name="X" /><Applications>
<Application Id="Main" Executable="Main.exe" EntryPoint="Windows.FullTrustApplication"><uap:VisualElements DisplayName="X" /></Application>
<Application Id='Tool' Executable='tools/Helper.exe'></Application>
</Applications></Package>"#;

    const WHATSAPP: &str = r"C:\Program Files\WindowsApps\5319275A.WhatsAppDesktop_2.2645.101.0_x64__cv1g1gvanyjgm\WhatsApp.Root.exe";

    #[test]
    fn picks_application_by_executable() {
        assert_eq!(manifest_app_id(MULTI, "main.exe").as_deref(), Some("Main"));
        assert_eq!(manifest_app_id(MULTI, r"Tools\Helper.exe").as_deref(), Some("Tool"));
        assert_eq!(manifest_app_id(MULTI, "Other.exe"), None);
    }

    #[test]
    fn single_application_wins_without_match() {
        let one = r#"<Applications><Application Id="App" Executable="WhatsApp.Root.exe" EntryPoint="Windows.FullTrustApplication"></Application></Applications>"#;
        assert_eq!(manifest_app_id(one, "WhatsApp.Root.exe").as_deref(), Some("App"));
        assert_eq!(manifest_app_id(one, r"sub\Updater.exe").as_deref(), Some("App"));
        assert_eq!(manifest_app_id("<Applications></Applications>", "a.exe"), None);
    }

    #[test]
    fn subfolder_executable() {
        let m = r#"<Application Id="App" Executable="Notepad\Notepad.exe"/><Application Id="Other" Executable="x.exe"/>"#;
        assert_eq!(manifest_app_id(m, r"Notepad\Notepad.exe").as_deref(), Some("App"));
    }

    #[test]
    fn splits_package_dir() {
        let (dir, rel) = package_dir(WHATSAPP).unwrap();
        assert_eq!(dir, r"C:\Program Files\WindowsApps\5319275A.WhatsAppDesktop_2.2645.101.0_x64__cv1g1gvanyjgm");
        assert_eq!(rel, "WhatsApp.Root.exe");
        assert_eq!(package_dir(r"C:\Apps\foo.exe"), None);
    }

    #[test]
    fn non_packaged_paths_are_ignored() {
        assert_eq!(packaged_shell_path(r"C:\Windows\notepad.exe"), None);
        assert_eq!(packaged_shell_path(r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), None);
        assert_eq!(packaged_shell_path(r"C:\Users\u\AppData\Local\Microsoft\WindowsApps\wt.exe"), None);
        assert_eq!(packaged_shell_path(r"C:\Users\u\AppData\Local\Microsoft\WindowsApps\Microsoft.WindowsTerminal_8wekyb3d8bbwe\wt.exe"), None);
    }
}
