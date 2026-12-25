use nacre_core::finder::{Entry, APPS, COMPUTER, NETWORK, RECENTS, TRASH};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use windows::core::{GUID, HSTRING, PWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Storage::EnhancedStorage::{PKEY_DateModified, PKEY_Size};
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::SystemServices::{SFGAO_FOLDER, SFGAO_STREAM};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_NetworkFolder, FOLDERID_Pictures, FOLDERID_Profile,
    FOLDERID_RecycleBinFolder, FOLDERID_SkyDrive, FOLDERID_Videos, IEnumShellItems, IShellItem, IShellItem2, SHEmptyRecycleBinW, SHGetKnownFolderItem,
    SHGetKnownFolderPath, KF_FLAG_DEFAULT, SIGDN, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
};
use windows_core::Interface;

const DIRECTORY: u32 = 0x10;
const HIDDEN: u32 = 0x2;
const SYSTEM: u32 = 0x4;
const RECENT: usize = 60;
const NO_DISC: u32 = 1;
const REMOVABLE: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    Gone,
    Denied,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    Desktop,
    Documents,
    Downloads,
    Pictures,
    Music,
    Movies,
    Home,
    Cloud,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drive {
    pub path: String,
    pub label: String,
    pub free: u64,
    pub total: u64,
    pub removable: bool,
}

impl From<std::io::Error> for Trouble {
    fn from(e: std::io::Error) -> Trouble {
        match e.kind() {
            std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory => Trouble::Gone,
            std::io::ErrorKind::PermissionDenied => Trouble::Denied,
            _ => Trouble::Other,
        }
    }
}

fn entry(name: String, path: String, meta: &std::fs::Metadata) -> Entry {
    let bits = meta.file_attributes();
    let dir = bits & DIRECTORY != 0;
    let hidden = bits & HIDDEN != 0 || name.starts_with('.');
    Entry { name, path, dir, size: if dir { 0 } else { meta.len() }, changed: meta.last_write_time() as i64, hidden }
}

pub fn describe(path: &str) -> Option<Entry> {
    let meta = std::fs::metadata(path).ok()?;
    let name = Path::new(path).file_name().map_or_else(|| path.to_string(), |n| n.to_string_lossy().to_string());
    Some(entry(name, path.to_string(), &meta))
}

fn folder(path: &str, hidden: bool) -> Result<Vec<Entry>, Trouble> {
    let mut out = Vec::new();
    for item in std::fs::read_dir(path)? {
        let Ok(item) = item else { continue };
        let Ok(meta) = item.metadata() else { continue };
        let locked = meta.file_attributes() & (HIDDEN | SYSTEM) == HIDDEN | SYSTEM;
        let e = entry(item.file_name().to_string_lossy().to_string(), item.path().to_string_lossy().to_string(), &meta);
        if !locked && (hidden || !e.hidden) {
            out.push(e);
        }
    }
    Ok(out)
}

pub fn read(place: &str, hidden: bool) -> Result<Vec<Entry>, Trouble> {
    match place {
        RECENTS => Ok(crate::recent::list(RECENT).iter().filter_map(|(_, p)| describe(p)).collect()),
        APPS => Ok(apps()),
        COMPUTER => Ok(drives().into_iter().map(|d| Entry { name: d.label, path: d.path, dir: true, size: d.total, ..Entry::default() }).collect()),
        TRASH => shell_folder(&FOLDERID_RecycleBinFolder),
        NETWORK => shell_folder(&FOLDERID_NetworkFolder),
        _ => folder(place, hidden),
    }
}

fn apps() -> Vec<Entry> {
    let mut all = crate::apps::snapshot();
    if all.is_empty() {
        all = crate::apps::load();
    }
    all.into_iter().map(|a| Entry { name: a.name, path: a.path, ..Entry::default() }).collect()
}

pub(crate) fn taken(p: PWSTR) -> Option<String> {
    let text = unsafe { p.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    text
}

pub(crate) fn label(item: &IShellItem, kind: SIGDN) -> Option<String> {
    taken(unsafe { item.GetDisplayName(kind) }.ok()?)
}

pub(crate) fn each(id: &GUID, mut f: impl FnMut(IShellItem)) -> Result<(), Trouble> {
    unsafe {
        let root: IShellItem = SHGetKnownFolderItem(id, KF_FLAG_DEFAULT, None).map_err(|_| Trouble::Other)?;
        let all: IEnumShellItems = root.BindToHandler(None, &BHID_EnumItems).map_err(|_| Trouble::Other)?;
        loop {
            let mut batch: [Option<IShellItem>; 16] = Default::default();
            let mut got = 0u32;
            if all.Next(&mut batch, Some(&mut got)).is_err() || got == 0 {
                return Ok(());
            }
            batch.into_iter().take(got as usize).flatten().for_each(&mut f);
        }
    }
}

fn shell_folder(id: &GUID) -> Result<Vec<Entry>, Trouble> {
    let mut out = Vec::new();
    each(id, |item| {
        let Some(name) = label(&item, SIGDN_NORMALDISPLAY) else { return };
        let Some(path) = label(&item, SIGDN_FILESYSPATH).or_else(|| label(&item, SIGDN_DESKTOPABSOLUTEPARSING)) else { return };
        let bits = unsafe { item.GetAttributes(SFGAO_FOLDER | SFGAO_STREAM) }.map_or(0, |b| b.0);
        let dir = bits & (SFGAO_FOLDER.0 | SFGAO_STREAM.0) == SFGAO_FOLDER.0;
        let more: Option<IShellItem2> = item.cast().ok();
        let size = more.as_ref().and_then(|m| unsafe { m.GetUInt64(&PKEY_Size) }.ok()).unwrap_or(0);
        let when = more.and_then(|m| unsafe { m.GetFileTime(&PKEY_DateModified) }.ok()).map_or(0, |t| ((t.dwHighDateTime as i64) << 32) | t.dwLowDateTime as i64);
        out.push(Entry { name, path, dir, size: if dir { 0 } else { size }, changed: when, hidden: false });
    })?;
    Ok(out)
}

pub fn empty_trash(owner: isize) -> bool {
    unsafe { SHEmptyRecycleBinW(Some(HWND(owner as *mut _)), None, 0) }.is_ok()
}

pub fn known(which: Known) -> Option<String> {
    let (id, under) = match which {
        Known::Desktop => (&FOLDERID_Desktop, "Desktop"),
        Known::Documents => (&FOLDERID_Documents, "Documents"),
        Known::Downloads => (&FOLDERID_Downloads, "Downloads"),
        Known::Pictures => (&FOLDERID_Pictures, "Pictures"),
        Known::Music => (&FOLDERID_Music, "Music"),
        Known::Movies => (&FOLDERID_Videos, "Videos"),
        Known::Home => (&FOLDERID_Profile, ""),
        Known::Cloud => (&FOLDERID_SkyDrive, "OneDrive"),
    };
    let path = match std::env::var_os("NACRE_TEST_HOME") {
        Some(home) if under.is_empty() => home.to_string_lossy().to_string(),
        Some(home) => PathBuf::from(home).join(under).to_string_lossy().to_string(),
        None => taken(unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }.ok()?)?,
    };
    Path::new(&path).is_dir().then_some(path)
}

pub fn space(path: &str) -> Option<(u64, u64)> {
    let (mut free, mut total) = (0u64, 0u64);
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(path), Some(&mut free), Some(&mut total), None) }.ok()?;
    Some((free, total))
}

pub fn drives() -> Vec<Drive> {
    let mask = unsafe { GetLogicalDrives() };
    (0u8..26)
        .filter(|i| mask >> i & 1 == 1)
        .filter_map(|i| {
            let letter = (b'A' + i) as char;
            let path = format!("{letter}:\\");
            let root = HSTRING::from(path.as_str());
            let kind = unsafe { GetDriveTypeW(&root) };
            if kind == NO_DISC {
                return None;
            }
            let (free, total) = space(&path)?;
            let mut name = [0u16; 261];
            let named = unsafe { GetVolumeInformationW(&root, Some(&mut name), None, None, None, None) }.is_ok();
            let end = name.iter().position(|c| *c == 0).unwrap_or(0);
            let label = String::from_utf16_lossy(&name[..end]);
            let label = if named && !label.trim().is_empty() { label } else { format!("{letter}:") };
            Some(Drive { path, label, free, total, removable: kind == REMOVABLE })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("abra-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn a_folder_is_read_with_sizes_and_kinds() {
        let p = scratch("read");
        std::fs::create_dir(p.join("map")).unwrap();
        std::fs::write(p.join("isi.txt"), b"halo").unwrap();
        let mut all = read(&p.to_string_lossy(), false).unwrap();
        all.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(all.len(), 2);
        assert!(!all[0].dir && all[0].size == 4 && all[0].name == "isi.txt" && all[0].changed > 0);
        assert!(all[1].dir && all[1].path.ends_with("\\map"));
        std::fs::remove_dir_all(&p).unwrap();
    }

    #[test]
    fn dot_files_stay_hidden_until_they_are_asked_for() {
        let p = scratch("dots");
        std::fs::write(p.join(".rahasia"), b"x").unwrap();
        std::fs::write(p.join("biasa.txt"), b"x").unwrap();
        let names = |h: bool| read(&p.to_string_lossy(), h).unwrap().into_iter().map(|e| (e.name, e.hidden)).collect::<Vec<_>>();
        assert_eq!(names(false), vec![("biasa.txt".to_string(), false)]);
        assert_eq!(names(true).len(), 2);
        assert!(names(true).contains(&(".rahasia".to_string(), true)));
        std::fs::remove_dir_all(&p).unwrap();
    }

    #[test]
    fn a_missing_folder_says_so() {
        let p = scratch("gone");
        std::fs::remove_dir_all(&p).unwrap();
        assert_eq!(read(&p.to_string_lossy(), false), Err(Trouble::Gone));
        assert_eq!(describe(&p.to_string_lossy()), None);
    }

    #[test]
    fn a_file_is_not_a_folder() {
        let p = scratch("file");
        std::fs::write(p.join("a"), b"x").unwrap();
        assert!(read(&p.join("a").to_string_lossy(), false).is_err());
        std::fs::remove_dir_all(&p).unwrap();
    }

    #[test]
    fn the_system_drive_is_listed_with_its_room() {
        let all = drives();
        assert!(all.iter().any(|d| d.total > 0 && d.free <= d.total && d.path.ends_with(":\\")), "{all:?}");
        assert!(all.iter().all(|d| !d.label.is_empty()));
    }
}
