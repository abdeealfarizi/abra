use super::io;
use super::window::{with, After, Win, T_SPRING};
use crate::spotlight::pics;
use nacre_core::finder::cargo::{verb, Verb};
use nacre_core::finder::frame::Spot;
use nacre_platform::filedrag::{self, Ghost};
use nacre_platform::fileops::Job;
use nacre_platform::icons::Bitmap;
use nacre_platform::text::{self, Style};
use std::cell::RefCell;
use windows::core::implement;
use windows::Win32::Foundation::{HWND, POINT, POINTL};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{
    IDropTarget, IDropTarget_Impl, OleInitialize, RegisterDragDrop, RevokeDragDrop, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_MOVE, DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::{MK_CONTROL, MK_SHIFT, MODIFIERKEYS_FLAGS};

const SPRING_MS: u32 = 900;
const SIDE: f32 = 64.0;
const STEP: f32 = 7.0;
const STACK: usize = 3;
const BADGE: f32 = 20.0;
const BADGE_TEXT: f32 = 12.0;
const RED: [u8; 3] = [255, 59, 48];

#[implement(IDropTarget)]
struct Door {
    hwnd: isize,
    ghost: Ghost,
    cargo: RefCell<Vec<String>>,
}

fn effect(v: Verb) -> DROPEFFECT {
    match v {
        Verb::None => DROPEFFECT_NONE,
        Verb::Copy => DROPEFFECT_COPY,
        Verb::Move | Verb::Trash => DROPEFFECT_MOVE,
    }
}

impl Door {
    fn window(&self) -> HWND {
        HWND(self.hwnd as *mut _)
    }

    fn ask(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL) -> DROPEFFECT {
        let mut p = POINT { x: pt.x, y: pt.y };
        unsafe {
            let _ = ScreenToClient(self.window(), &mut p);
        }
        let cargo = self.cargo.borrow().clone();
        let (copy, shift) = (keys.0 & MK_CONTROL.0 != 0, keys.0 & MK_SHIFT.0 != 0);
        effect(with(self.window(), |w| w.carried_over(p.x, p.y, &cargo, copy, shift)).unwrap_or(Verb::None))
    }
}

impl IDropTarget_Impl for Door_Impl {
    fn DragEnter(&self, data: windows_core::Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> windows_core::Result<()> {
        let Some(data) = data.as_ref() else { return Ok(()) };
        *self.cargo.borrow_mut() = filedrag::paths(data);
        let e = self.ask(keys, pt);
        self.ghost.enter(self.hwnd, data, pt, e);
        if let Some(out) = unsafe { out.as_mut() } {
            *out = e;
        }
        Ok(())
    }

    fn DragOver(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> windows_core::Result<()> {
        let e = self.ask(keys, pt);
        self.ghost.over(pt, e);
        if let Some(out) = unsafe { out.as_mut() } {
            *out = e;
        }
        Ok(())
    }

    fn DragLeave(&self) -> windows_core::Result<()> {
        self.cargo.borrow_mut().clear();
        with(self.window(), |w| w.carried_away());
        self.ghost.leave();
        Ok(())
    }

    fn Drop(&self, data: windows_core::Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> windows_core::Result<()> {
        let Some(data) = data.as_ref() else { return Ok(()) };
        let e = self.ask(keys, pt);
        self.ghost.drop(data, pt, e);
        let cargo = std::mem::take(&mut *self.cargo.borrow_mut());
        with(self.window(), |w| w.let_down(cargo, keys.0 & MK_CONTROL.0 != 0, keys.0 & MK_SHIFT.0 != 0));
        if let Some(out) = unsafe { out.as_mut() } {
            *out = if e == DROPEFFECT_MOVE { DROPEFFECT_NONE } else { e };
        }
        Ok(())
    }
}

pub fn accept(hwnd: HWND) {
    unsafe {
        let _ = OleInitialize(None);
        let door: IDropTarget = Door { hwnd: hwnd.0 as isize, ghost: Ghost::default(), cargo: RefCell::default() }.into();
        if let Err(e) = RegisterDragDrop(hwnd, &door) {
            nacre_platform::log::line("finder", &format!("seret-lepas gagal didaftarkan: {e}"));
        }
    }
}

pub fn refuse(hwnd: HWND) {
    unsafe {
        let _ = RevokeDragDrop(hwnd);
    }
}

fn badge(n: usize, d: f32) -> Option<Bitmap> {
    let word = n.to_string();
    let style = Style { px: (BADGE_TEXT * d).round() as i32, weight: 600 };
    let (tw, th) = text::measure(&word, &style);
    let t = text::render(&word, &style, tw, th)?;
    let h = (BADGE * d).round() as u32;
    let w = h.max(t.w + (10.0 * d) as u32);
    let r = h as f32 / 2.0;
    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let far = (px - px.clamp(r, w as f32 - r)).hypot(py - r) - r;
            let a = (0.5 - far).clamp(0.0, 1.0);
            bgra.extend([RED[2] as f32 * a, RED[1] as f32 * a, RED[0] as f32 * a, 255.0 * a].map(|v| v.round() as u8));
        }
    }
    let mut out = Bitmap { w, h, bgra };
    let (x, y) = ((w as i32 - t.w as i32) / 2, (h as i32 - t.h as i32) / 2);
    over(&mut out, &t, x, y, 1.0);
    Some(out)
}

fn over(to: &mut Bitmap, b: &Bitmap, x: i32, y: i32, alpha: f32) {
    for row in 0..b.h as i32 {
        for col in 0..b.w as i32 {
            let (tx, ty) = (x + col, y + row);
            if tx < 0 || ty < 0 || tx >= to.w as i32 || ty >= to.h as i32 {
                continue;
            }
            let (from, at) = (((row as u32 * b.w + col as u32) * 4) as usize, ((ty as u32 * to.w + tx as u32) * 4) as usize);
            let (Some(s), Some(t)) = (b.bgra.get(from..from + 4), to.bgra.get_mut(at..at + 4)) else { continue };
            let left = 1.0 - s[3] as f32 / 255.0 * alpha;
            for (t, s) in t.iter_mut().zip(s) {
                *t = (*s as f32 * alpha + *t as f32 * left).round().min(255.0) as u8;
            }
        }
    }
}

impl Win {
    pub fn begin_drag(&mut self) {
        let all = self.chosen_paths();
        if all.is_empty() || [nacre_core::finder::TRASH, nacre_core::finder::APPS].contains(&self.desk.place()) {
            return;
        }
        self.hold = super::input::Hold::None;
        unsafe {
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
        }
        self.after.push(After::Drag(all));
    }

    pub fn ghost(&self) -> Option<(Bitmap, (i32, i32))> {
        let d = self.ink.d;
        let side = (SIDE * d).round() as u32;
        let chosen = self.desk.chosen();
        let shown = chosen.len().min(STACK);
        let step = (STEP * d).round() as u32;
        let n = side + step * (shown.max(1) as u32 - 1) + (BADGE * d / 2.0) as u32;
        let mut out = Bitmap { w: n, h: n, bgra: vec![0; (n * n * 4) as usize] };
        for (i, e) in chosen.iter().take(shown).enumerate().collect::<Vec<_>>().into_iter().rev() {
            let b = pics::at_once(&e.path, side as i32, super::views::face(e));
            let at = step as i32 * i as i32;
            over(&mut out, &b, at + (side as i32 - b.w as i32) / 2, at + (side as i32 - b.h as i32) / 2, 0.9);
        }
        if chosen.len() > 1 {
            if let Some(b) = badge(chosen.len(), d) {
                let x = (n - b.w.min(n)) as i32;
                over(&mut out, &b, x, 0, 1.0);
            }
        }
        Some((out, (side as i32 / 2, side as i32 / 2)))
    }

    fn place_under(&self, x: f32, y: f32, cargo: &[String]) -> (Option<String>, bool) {
        let folder = |p: &String| !cargo.contains(p);
        match self.frame.spot(x, y) {
            Spot::Side => (self.side_hit(y).and_then(|i| self.side.rows.get(i)).map(|r| r.place.clone()), true),
            Spot::Path => (self.foot.spots.iter().find(|s| x >= s.0 && x < s.1).map(|s| s.2.clone()), true),
            Spot::Body => {
                let under = self.hit(x, y).and_then(|(roll, i)| self.cell_entry(roll, i)).filter(|e| e.dir).map(|e| e.path.clone()).filter(folder);
                if under.is_some() {
                    return (under, true);
                }
                let pane = self.desk.panes().get(self.roll_under(x)).filter(|_| self.desk.view() == nacre_core::finder::View::Columns);
                (Some(pane.map_or_else(|| self.desk.place().to_string(), |p| p.place.clone())), false)
            }
            _ => (None, false),
        }
    }

    pub fn carried_over(&mut self, x: i32, y: i32, cargo: &[String], copy: bool, shift: bool) -> Verb {
        let (x, y) = self.points(x, y);
        self.hover.at = (x, y);
        let (place, exact) = self.place_under(x, y, cargo);
        let v = place.as_ref().map_or(Verb::None, |p| verb(cargo, p, copy, shift));
        let lit = place.filter(|_| exact && v != Verb::None);
        if self.drop_on != lit {
            self.quiet(T_SPRING);
            if lit.as_ref().is_some_and(|p| !nacre_core::finder::trail::is_virtual(p)) {
                self.alarm(T_SPRING, SPRING_MS);
            }
            self.drop_on = lit;
        }
        v
    }

    pub fn carried_away(&mut self) {
        self.quiet(T_SPRING);
        self.drop_on = None;
    }

    pub fn spring(&mut self) {
        if let Some(p) = self.drop_on.take() {
            self.open_path(p, false);
        }
    }

    pub fn let_down(&mut self, cargo: Vec<String>, copy: bool, shift: bool) {
        self.carried_away();
        let (x, y) = self.hover.at;
        let Some(into) = self.place_under(x, y, &cargo).0 else { return };
        match verb(&cargo, &into, copy, shift) {
            Verb::None => {}
            Verb::Copy => self.bring(cargo, into, false),
            Verb::Move => self.bring(cargo, into, true),
            Verb::Trash => io::run(self.id(), Job::Trash(cargo)),
        }
    }
}
