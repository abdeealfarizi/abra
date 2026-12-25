use crate::files::{each, label};
use nacre_core::finder::trail::{leaf, parent};
use std::cell::RefCell;
use std::rc::Rc;
use windows::core::{implement, w, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Shell::{
    FileOperation, FOLDERID_RecycleBinFolder, IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem, SHCreateItemFromParsingName,
    FILEOPERATION_FLAGS, FOFX_ADDUNDORECORD, FOFX_RECYCLEONDELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOCONFIRMMKDIR, FOF_NO_UI, FOF_WANTNUKEWARNING, SIGDN_FILESYSPATH,
};
use windows_core::{Ref, Result};

const CF_HDROP: u32 = 15;
const EFFECT_COPY: u32 = 1;
const EFFECT_MOVE: u32 = 2;
const HEAD: usize = 20;

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Moved { from: String, to: String },
    Made(String),
    Binned { from: String, bin: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Trash(Vec<String>),
    Copy { from: Vec<String>, into: String },
    Move { from: Vec<String>, into: String },
    CopyAs { from: Vec<(String, String)>, into: String },
    Rename { path: String, name: String },
    NewFolder { into: String, name: String },
    Undo(Vec<Step>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub steps: Vec<Step>,
    pub ok: bool,
}

type Log = Rc<RefCell<Vec<Step>>>;

#[implement(IFileOperationProgressSink)]
struct Sink(Log);

fn path_of(item: &Ref<IShellItem>) -> Option<String> {
    item.as_ref().and_then(|i| label(i, SIGDN_FILESYSPATH))
}

impl Sink_Impl {
    fn note(&self, hr: HRESULT, step: Option<Step>) -> Result<()> {
        if let (true, Some(s), Ok(mut log)) = (hr.is_ok(), step, self.0.try_borrow_mut()) {
            log.push(s);
        }
        Ok(())
    }

    fn moved(&self, hr: HRESULT, from: Ref<IShellItem>, to: Ref<IShellItem>) -> Result<()> {
        self.note(hr, path_of(&from).zip(path_of(&to)).map(|(from, to)| Step::Moved { from, to }))
    }

    fn made(&self, hr: HRESULT, new: Ref<IShellItem>) -> Result<()> {
        self.note(hr, path_of(&new).map(Step::Made))
    }
}

impl IFileOperationProgressSink_Impl for Sink_Impl {
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostRenameItem(&self, _: u32, item: Ref<IShellItem>, _: &PCWSTR, hr: HRESULT, new: Ref<IShellItem>) -> Result<()> {
        self.moved(hr, item, new)
    }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostMoveItem(&self, _: u32, item: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, hr: HRESULT, new: Ref<IShellItem>) -> Result<()> {
        self.moved(hr, item, new)
    }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, hr: HRESULT, new: Ref<IShellItem>) -> Result<()> {
        self.made(hr, new)
    }
    fn PreDeleteItem(&self, _: u32, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PostDeleteItem(&self, _: u32, item: Ref<IShellItem>, hr: HRESULT, new: Ref<IShellItem>) -> Result<()> {
        self.note(hr, path_of(&item).zip(path_of(&new)).map(|(from, bin)| Step::Binned { from, bin }))
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, hr: HRESULT, new: Ref<IShellItem>) -> Result<()> {
        self.made(hr, new)
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

fn item(path: &str) -> Result<IShellItem> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(path), None) }
}

fn binned(bin: &str) -> Option<IShellItem> {
    let mut found = None;
    each(&FOLDERID_RecycleBinFolder, |i| {
        if found.is_none() && label(&i, SIGDN_FILESYSPATH).is_some_and(|p| p.eq_ignore_ascii_case(bin)) {
            found = Some(i);
        }
    })
    .ok()?;
    found
}

fn back(op: &IFileOperation, step: &Step) -> Result<()> {
    let home = |path: &str| item(&parent(path).unwrap_or_default());
    unsafe {
        match step {
            Step::Made(path) => op.DeleteItem(&item(path)?, None),
            Step::Moved { from, to } if parent(from) == parent(to) => op.RenameItem(&item(to)?, &HSTRING::from(leaf(from)), None),
            Step::Moved { from, to } => op.MoveItem(&item(to)?, &home(from)?, &HSTRING::from(leaf(from)), None),
            Step::Binned { from, bin } => {
                let old = binned(bin).ok_or_else(windows_core::Error::empty)?;
                op.MoveItem(&old, &home(from)?, &HSTRING::from(leaf(from)), None)
            }
        }
    }
}

fn load(op: &IFileOperation, job: &Job) -> Result<()> {
    unsafe {
        match job {
            Job::Trash(all) => all.iter().try_for_each(|p| op.DeleteItem(&item(p)?, None)),
            Job::Copy { from, into } => {
                let into = item(into)?;
                from.iter().try_for_each(|p| op.CopyItem(&item(p)?, &into, None, None))
            }
            Job::Move { from, into } => {
                let into = item(into)?;
                from.iter().try_for_each(|p| op.MoveItem(&item(p)?, &into, None, None))
            }
            Job::CopyAs { from, into } => {
                let into = item(into)?;
                from.iter().try_for_each(|(p, name)| op.CopyItem(&item(p)?, &into, &HSTRING::from(name.as_str()), None))
            }
            Job::Rename { path, name } => op.RenameItem(&item(path)?, &HSTRING::from(name.as_str()), None),
            Job::NewFolder { into, name } => op.NewItem(&item(into)?, FILE_ATTRIBUTE_DIRECTORY.0, &HSTRING::from(name.as_str()), None, None),
            Job::Undo(steps) => {
                let mut any = false;
                for s in steps.iter().rev() {
                    any |= back(op, s).is_ok();
                }
                if any { Ok(()) } else { Err(windows_core::Error::empty()) }
            }
        }
    }
}

fn perform(job: &Job, owner: isize, quiet: bool, log: &Log) -> Result<bool> {
    let quiet = if quiet { FOF_NO_UI } else { FILEOPERATION_FLAGS(0) };
    unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        op.SetOperationFlags(FOF_ALLOWUNDO | FOFX_ADDUNDORECORD | FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING | FOF_NOCONFIRMMKDIR | quiet | deletes(job))?;
        if owner != 0 {
            op.SetOwnerWindow(HWND(owner as *mut _))?;
        }
        let sink: IFileOperationProgressSink = Sink(log.clone()).into();
        let seat = op.Advise(&sink)?;
        let done = load(&op, job).and_then(|_| op.PerformOperations());
        let whole = done.is_ok() && !op.GetAnyOperationsAborted()?.as_bool();
        let _ = op.Unadvise(seat);
        done?;
        Ok(whole)
    }
}

fn deletes(job: &Job) -> FILEOPERATION_FLAGS {
    match job {
        Job::Trash(_) | Job::Undo(_) => FOF_NOCONFIRMATION,
        _ => FILEOPERATION_FLAGS(0),
    }
}

fn run(job: &Job, owner: isize, quiet: bool) -> Report {
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
    let log: Log = Rc::default();
    let ok = perform(job, owner, quiet, &log);
    if let Err(e) = &ok {
        crate::log::line("finder", &format!("operasi berkas gagal: {:?}", e.code()));
    }
    let steps = log.take();
    if com {
        unsafe { CoUninitialize() };
    }
    Report { ok: ok.unwrap_or(false), steps }
}

pub fn start(job: Job, owner: isize, done: impl FnOnce(Report) + Send + 'static) {
    let made = std::thread::Builder::new().name("abra-berkas".into()).spawn(move || done(run(&job, owner, false)));
    if let Err(e) = made {
        crate::log::line("finder", &format!("thread berkas gagal: {e}"));
    }
}

pub fn pack(paths: &[String]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEAD);
    for word in [HEAD as u32, 0, 0, 0, 1] {
        out.extend(word.to_le_bytes());
    }
    for unit in paths.iter().flat_map(|p| p.encode_utf16().chain([0])).chain([0]) {
        out.extend(unit.to_le_bytes());
    }
    out
}

pub fn unpack(blob: &[u8]) -> Vec<String> {
    let word = |at: usize| blob.get(at..at + 4).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes);
    let (Some(from), Some(1)) = (word(0), word(16)) else { return Vec::new() };
    let units: Vec<u16> = blob.get(from as usize..).unwrap_or(&[]).as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
    units.split(|u| *u == 0).take_while(|p| !p.is_empty()).map(String::from_utf16_lossy).collect()
}

unsafe fn put(format: u32, bytes: &[u8]) -> Option<()> {
    let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).ok()?;
    let p = GlobalLock(h) as *mut u8;
    if p.is_null() {
        return None;
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
    let _ = GlobalUnlock(h);
    SetClipboardData(format, Some(HANDLE(h.0))).ok()?;
    Some(())
}

unsafe fn get(format: u32) -> Option<Vec<u8>> {
    let h = windows::Win32::Foundation::HGLOBAL(GetClipboardData(format).ok()?.0);
    let p = GlobalLock(h) as *const u8;
    if p.is_null() {
        return None;
    }
    let bytes = std::slice::from_raw_parts(p, GlobalSize(h)).to_vec();
    let _ = GlobalUnlock(h);
    Some(bytes)
}

fn with_clipboard<R>(owner: isize, f: impl FnOnce() -> Option<R>) -> Option<R> {
    unsafe { OpenClipboard(Some(HWND(owner as *mut _))) }.ok()?;
    let out = f();
    unsafe {
        let _ = CloseClipboard();
    }
    out
}

fn effect_format() -> u32 {
    unsafe { RegisterClipboardFormatW(w!("Preferred DropEffect")) }
}

pub fn copy(owner: isize, paths: &[String], cut: bool) -> bool {
    let effect = if cut { EFFECT_MOVE } else { EFFECT_COPY };
    with_clipboard(owner, || unsafe {
        EmptyClipboard().ok()?;
        put(CF_HDROP, &pack(paths))?;
        put(effect_format(), &effect.to_le_bytes())
    })
    .is_some()
}

pub fn can_paste() -> bool {
    unsafe { IsClipboardFormatAvailable(CF_HDROP) }.is_ok()
}

pub fn pasted(owner: isize) -> Option<(Vec<String>, bool)> {
    with_clipboard(owner, || unsafe {
        let paths = unpack(&get(CF_HDROP)?);
        let cut = get(effect_format()).and_then(|b| b.first().copied()).is_some_and(|b| b as u32 & EFFECT_MOVE != 0);
        (!paths.is_empty()).then_some((paths, cut))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn scratch(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("abra-ops-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        std::fs::canonicalize(&p).map(|c| PathBuf::from(c.to_string_lossy().trim_start_matches("\\\\?\\"))).unwrap()
    }

    fn text(p: &Path) -> String {
        p.to_string_lossy().to_string()
    }

    fn go(job: Job) -> Report {
        std::thread::spawn(move || run(&job, 0, true)).join().unwrap()
    }

    #[test]
    fn a_new_folder_is_made_renamed_and_undone() {
        let p = scratch("new");
        let made = go(Job::NewFolder { into: text(&p), name: "folder baru".into() });
        assert!(made.ok && p.join("folder baru").is_dir(), "{made:?}");
        let named = go(Job::Rename { path: text(&p.join("folder baru")), name: "arsip".into() });
        assert!(named.ok && p.join("arsip").is_dir());
        assert_eq!(named.steps, [Step::Moved { from: text(&p.join("folder baru")), to: text(&p.join("arsip")) }]);
        assert!(go(Job::Undo(named.steps)).ok);
        assert!(p.join("folder baru").is_dir() && !p.join("arsip").exists());
        std::fs::remove_dir_all(&p).unwrap();
    }

    #[test]
    fn a_trashed_file_comes_back_with_undo() {
        let p = scratch("trash");
        let f = p.join("catatan uji abra.txt");
        std::fs::write(&f, b"isi").unwrap();
        let gone = go(Job::Trash(vec![text(&f)]));
        assert!(gone.ok && !f.exists(), "{gone:?}");
        assert!(matches!(&gone.steps[..], [Step::Binned { from, .. }] if *from == text(&f)), "{gone:?}");
        assert!(go(Job::Undo(gone.steps)).ok);
        assert_eq!(std::fs::read(&f).unwrap(), b"isi");
        std::fs::remove_dir_all(&p).unwrap();
    }

    #[test]
    fn files_move_and_copy_and_both_can_be_undone() {
        let p = scratch("move");
        std::fs::create_dir(p.join("sub")).unwrap();
        std::fs::write(p.join("a.txt"), b"a").unwrap();
        let moved = go(Job::Move { from: vec![text(&p.join("a.txt"))], into: text(&p.join("sub")) });
        assert!(moved.ok && p.join("sub/a.txt").exists() && !p.join("a.txt").exists());
        assert!(go(Job::Undo(moved.steps)).ok && p.join("a.txt").exists());
        let twin = go(Job::CopyAs { from: vec![(text(&p.join("a.txt")), "a salinan.txt".into())], into: text(&p) });
        assert_eq!(twin.steps, [Step::Made(text(&p.join("a salinan.txt")))]);
        assert!(p.join("a salinan.txt").exists());
        std::fs::remove_dir_all(&p).unwrap();
    }

    #[test]
    fn a_missing_file_fails_without_touching_anything() {
        let p = scratch("missing");
        let r = go(Job::Trash(vec![text(&p.join("tidak ada"))]));
        assert!(!r.ok && r.steps.is_empty());
        std::fs::remove_dir_all(&p).unwrap();
    }

    #[test]
    fn copied_paths_survive_the_clipboard_shape() {
        let all = vec!["C:\\a b\\\u{1F600}.txt".to_string(), "D:\\x".to_string()];
        assert_eq!(unpack(&pack(&all)), all);
        assert!(unpack(&[]).is_empty() && unpack(&[20, 0, 0]).is_empty() && unpack(&[0xFF; 24]).is_empty());
    }
}
