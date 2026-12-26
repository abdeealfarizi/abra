use crate::icons::Bitmap;
use windows::core::{implement, BOOL, HRESULT, HSTRING};
use windows::Win32::Foundation::{COLORREF, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HWND, POINT, POINTL, SIZE, S_OK};
use windows::Win32::Graphics::Gdi::{CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HGDIOBJ};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, IDataObject, CLSCTX_INPROC_SERVER, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{IDropSource, IDropSource_Impl, ReleaseStgMedium, CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::WindowsAndMessaging::{LoadCursorW, SetCursor, IDC_ARROW};
use windows::Win32::UI::Shell::{
    BHID_DataObject, CLSID_DragDropHelper, DragQueryFileW, IDragSourceHelper, IDropTargetHelper, IShellItemArray, SHCreateShellItemArrayFromIDLists, SHDoDragDrop,
    SHParseDisplayName, HDROP, SHDRAGIMAGE,
};

const MOST: u32 = 4000;

#[implement(IDropSource)]
struct Hand;

impl IDropSource_Impl for Hand_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() || keys.contains(MK_RBUTTON) {
            DRAGDROP_S_CANCEL
        } else if keys.contains(MK_LBUTTON) {
            S_OK
        } else {
            DRAGDROP_S_DROP
        }
    }

    fn GiveFeedback(&self, effect: DROPEFFECT) -> HRESULT {
        if effect.contains(DROPEFFECT_COPY) || effect.contains(DROPEFFECT_LINK) {
            return DRAGDROP_S_USEDEFAULTCURSORS;
        }
        unsafe {
            if let Ok(arrow) = LoadCursorW(None, IDC_ARROW) {
                SetCursor(Some(arrow));
            }
        }
        S_OK
    }
}

struct Lists(Vec<*mut ITEMIDLIST>);

impl Drop for Lists {
    fn drop(&mut self) {
        for p in &self.0 {
            unsafe { CoTaskMemFree(Some(*p as *const _)) };
        }
    }
}

fn parcel(paths: &[String]) -> Option<IDataObject> {
    let mut lists = Lists(Vec::new());
    for p in paths {
        let mut one: *mut ITEMIDLIST = std::ptr::null_mut();
        unsafe { SHParseDisplayName(&HSTRING::from(p.as_str()), None, &mut one, 0, None) }.ok()?;
        lists.0.push(one);
    }
    let all: Vec<*const ITEMIDLIST> = lists.0.iter().map(|p| *p as *const _).collect();
    unsafe {
        let items: IShellItemArray = SHCreateShellItemArrayFromIDLists(&all).ok()?;
        items.BindToHandler(None, &BHID_DataObject).ok()
    }
}

unsafe fn sheet(b: &Bitmap) -> Option<HBITMAP> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: b.w as i32,
            biHeight: -(b.h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let dib = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
    let size = (b.w * b.h * 4) as usize;
    if bits.is_null() || b.bgra.len() < size {
        let _ = DeleteObject(HGDIOBJ(dib.0));
        return None;
    }
    std::ptr::copy_nonoverlapping(b.bgra.as_ptr(), bits as *mut u8, size);
    Some(dib)
}

unsafe fn dress(data: &IDataObject, b: &Bitmap, grip: (i32, i32)) -> Option<()> {
    let helper: IDragSourceHelper = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok()?;
    let dib = sheet(b)?;
    let image = SHDRAGIMAGE { sizeDragImage: SIZE { cx: b.w as i32, cy: b.h as i32 }, ptOffset: POINT { x: grip.0, y: grip.1 }, hbmpDragImage: dib, crColorKey: COLORREF(0xFFFF_FFFF) };
    if helper.InitializeFromBitmap(&image, data).is_err() {
        let _ = DeleteObject(HGDIOBJ(dib.0));
    }
    Some(())
}

pub fn carry(hwnd: isize, paths: &[String], picture: Option<(Bitmap, (i32, i32))>) -> bool {
    let Some(data) = parcel(paths) else { return false };
    unsafe {
        if let Some((b, grip)) = &picture {
            let _ = dress(&data, b, *grip);
        }
        let hand: IDropSource = Hand.into();
        SHDoDragDrop(Some(HWND(hwnd as *mut _)), &data, Some(&hand), DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0 | DROPEFFECT_LINK.0)).is_ok()
    }
}

pub fn present(paths: &[String], wait: std::time::Duration) -> Option<bool> {
    let (tx, rx) = std::sync::mpsc::channel();
    let all = paths.to_vec();
    std::thread::spawn(move || {
        let _ = tx.send(all.iter().all(|p| std::path::Path::new(p).exists()));
    });
    rx.recv_timeout(wait).ok()
}

pub fn paths(data: &IDataObject) -> Vec<String> {
    let fmt = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
    let mut out = Vec::new();
    unsafe {
        let Ok(mut medium) = data.GetData(&fmt) else { return out };
        let drop = HDROP(medium.u.hGlobal.0);
        for i in 0..DragQueryFileW(drop, u32::MAX, None).min(MOST) {
            let mut buf = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
            let n = DragQueryFileW(drop, i, Some(&mut buf)) as usize;
            out.push(String::from_utf16_lossy(buf.get(..n).unwrap_or(&[])));
        }
        ReleaseStgMedium(&mut medium);
    }
    out
}

pub struct Ghost(Option<IDropTargetHelper>);

impl Default for Ghost {
    fn default() -> Ghost {
        Ghost(unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) }.ok())
    }
}

impl Ghost {
    pub fn enter(&self, hwnd: isize, data: &IDataObject, at: &POINTL, effect: DROPEFFECT) {
        if let Some(g) = &self.0 {
            let _ = unsafe { g.DragEnter(HWND(hwnd as *mut _), data, &POINT { x: at.x, y: at.y }, effect) };
        }
    }

    pub fn over(&self, at: &POINTL, effect: DROPEFFECT) {
        if let Some(g) = &self.0 {
            let _ = unsafe { g.DragOver(&POINT { x: at.x, y: at.y }, effect) };
        }
    }

    pub fn leave(&self) {
        if let Some(g) = &self.0 {
            let _ = unsafe { g.DragLeave() };
        }
    }

    pub fn drop(&self, data: &IDataObject, at: &POINTL, effect: DROPEFFECT) {
        if let Some(g) = &self.0 {
            let _ = unsafe { g.Drop(data, &POINT { x: at.x, y: at.y }, effect) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hand_drops_on_release_and_gives_up_on_escape() {
        let hand: IDropSource = Hand.into();
        unsafe {
            assert_eq!(hand.QueryContinueDrag(false, MK_LBUTTON), S_OK);
            assert_eq!(hand.QueryContinueDrag(false, MODIFIERKEYS_FLAGS(0)), DRAGDROP_S_DROP);
            assert_eq!(hand.QueryContinueDrag(true, MK_LBUTTON), DRAGDROP_S_CANCEL);
            assert_eq!(hand.QueryContinueDrag(false, MK_LBUTTON | MK_RBUTTON), DRAGDROP_S_CANCEL);
        }
    }

    #[test]
    fn only_copies_show_a_special_cursor() {
        let hand: IDropSource = Hand.into();
        unsafe {
            assert_eq!(hand.GiveFeedback(DROPEFFECT_COPY), DRAGDROP_S_USEDEFAULTCURSORS);
            assert_eq!(hand.GiveFeedback(DROPEFFECT_MOVE), S_OK);
            assert_eq!(hand.GiveFeedback(DROPEFFECT(0)), S_OK);
        }
    }

    #[test]
    fn a_file_that_is_gone_is_refused_quickly() {
        let gone = vec!["Z:\\tidak-ada\\hilang.txt".to_string()];
        let start = std::time::Instant::now();
        assert!(!carry(0, &gone, None));
        assert_eq!(present(&gone, std::time::Duration::from_millis(400)), Some(false));
        assert!(start.elapsed().as_millis() < 1000, "{:?}", start.elapsed());
    }

    #[test]
    fn a_file_that_is_there_is_found() {
        let here = vec![std::env::temp_dir().to_string_lossy().to_string()];
        assert_eq!(present(&here, std::time::Duration::from_millis(400)), Some(true));
    }
}
