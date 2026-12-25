use super::bar::name_of;
use super::ink::{pen, point};
use super::window::{After, Win};
use crate::prefs::tr;
use nacre_core::finder::side::{self, HEAD_TEXT, HEAD_X, ICON_X, PICK_INSET, PICK_RADIUS, ROW, SYMBOL, TEXT, TEXT_X};
use nacre_core::finder::frame::{BAR, SIDE_RADIUS};
use nacre_core::finder::{trail, Area, APPS, NETWORK, RECENTS, TRASH};
use nacre_core::lift;
use nacre_core::symbols::Sym;
use nacre_platform::files::{self, Drive, Known};
use windows::UI::Composition::ContainerVisual;

const EDGE: f32 = 12.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub head: bool,
    pub label: String,
    pub place: String,
    pub sym: Sym,
    pub loose: bool,
}

#[derive(Default)]
pub struct Side {
    pub rows: Vec<Row>,
    pub at: f32,
    drawn: String,
    inner: Option<ContainerVisual>,
}

fn head(label: &str) -> Row {
    Row { head: true, label: label.to_string(), place: String::new(), sym: Sym::More, loose: false }
}

fn row(label: &str, place: &str, sym: Sym) -> Row {
    Row { head: false, label: label.to_string(), place: place.to_string(), sym, loose: false }
}

pub fn rows(drives: &[Drive]) -> Vec<Row> {
    let mut out = vec![row(tr("Terbaru"), RECENTS, Sym::ClockLine), head(tr("Favorit")), row(tr("Aplikasi"), APPS, Sym::Sticks)];
    let add = |out: &mut Vec<Row>, which: Known, label: &str, sym: Sym| {
        if let Some(p) = files::known(which) {
            out.push(row(label, &p, sym));
        }
    };
    add(&mut out, Known::Desktop, tr("Desktop"), Sym::DesktopLine);
    add(&mut out, Known::Documents, tr("Dokumen"), Sym::Doc);
    add(&mut out, Known::Downloads, tr("Unduhan"), Sym::DownCircle);
    add(&mut out, Known::Pictures, tr("Finder:Gambar"), Sym::Photo);
    add(&mut out, Known::Music, tr("Musik"), Sym::MusicNote);
    add(&mut out, Known::Movies, tr("Finder:Film"), Sym::Film);
    out.push(head(tr("Finder:Lokasi")));
    add(&mut out, Known::Cloud, "OneDrive", Sym::Cloud);
    if let Some(p) = files::known(Known::Home) {
        out.push(row(&name_of(&p), &p, Sym::House));
    }
    for d in drives {
        out.push(Row { loose: d.removable, ..row(&super::bar::drive_name(&d.label), &d.path, Sym::DriveLine) });
    }
    out.push(row(tr("Jaringan"), NETWORK, Sym::Globe));
    out.push(row(tr("Sampah"), TRASH, Sym::Trash));
    out
}

impl Win {
    fn side_heads(&self) -> Vec<bool> {
        self.side.rows.iter().map(|r| r.head).collect()
    }

    pub fn side_most(&self) -> f32 {
        let h = self.frame.side.map_or(0.0, |a| a.h);
        (side::height(&self.side_heads()) - h).max(0.0)
    }

    pub fn side_hit(&self, y: f32) -> Option<usize> {
        let a = self.frame.side?;
        side::hit(&self.side_heads(), self.side.at, y - a.y)
    }

    pub fn eject_at(&self, x: f32, y: f32) -> Option<usize> {
        let a = self.frame.side?;
        let i = self.side_hit(y)?;
        (self.side.rows.get(i)?.loose && side::on_eject(a.w, x - a.x)).then_some(i)
    }

    pub fn eject(&mut self, i: usize) {
        if let Some(r) = self.side.rows.get(i).filter(|r| r.loose) {
            self.after.push(After::Eject(r.place.clone()));
        }
    }

    pub fn leave(&mut self, drive: &str) {
        if trail::within(drive, self.desk.place()) {
            self.open_path(super::home(), false);
        }
    }

    fn side_picked(&self) -> Option<usize> {
        let here = self.desk.place();
        self.side.rows.iter().position(|r| !r.head && r.place.trim_end_matches('\\').eq_ignore_ascii_case(here.trim_end_matches('\\')))
    }

    pub fn scroll_side(&mut self, by: f32) {
        self.side.at = (self.side.at + by).clamp(0.0, self.side_most());
        if let Some(v) = &self.side.inner {
            let _ = v.SetOffset(point(0.0, -self.ink.px(self.side.at)));
        }
    }

    pub fn draw_side(&mut self) {
        let picked = self.side_picked();
        let look = format!("{:?}{:?}{}{picked:?}{:?}{:?}", self.frame.side, self.tones.side, self.key, self.drop_on, self.side.rows);
        if self.side.drawn == look {
            return;
        }
        self.side.drawn = look;
        let layer = self.layers.side.clone();
        if let Ok(kids) = layer.Children() {
            let _ = kids.RemoveAll();
        }
        self.side.inner = None;
        let Some(a) = self.frame.side else { return };
        self.side.at = self.side.at.min(self.side_most());
        let _ = self.ink.shadow(&layer, a, SIDE_RADIUS, &lift::SHEET);
        self.ink.rect(&layer, a, SIDE_RADIUS, self.tones.side, 1.0);
        let window = Area::new(a.x, a.y + BAR - 10.0, a.w, (a.h - BAR + 4.0).max(0.0));
        let Ok(clip) = self.ink.group(&layer, window, true) else { return };
        let Ok(inner) = self.ink.layer(&clip) else { return };
        let _ = inner.SetOffset(point(0.0, -self.ink.px(self.side.at)));
        let up = window.y - a.y;
        let rows = self.side.rows.clone();
        let t = self.tones;
        let quiet = if self.key { t.ink } else { t.soft };
        for (i, (r, y)) in rows.iter().zip(side::centers(&self.side_heads())).enumerate() {
            let y = y - up;
            if r.head {
                self.ink.text(&inner, &r.label, HEAD_X, y, pen(HEAD_TEXT, 600, t.soft), a.w - HEAD_X - EDGE);
                continue;
            }
            let on = picked == Some(i);
            if on {
                self.ink.rect(&inner, Area::around(a.w / 2.0, y, a.w - 2.0 * PICK_INSET, ROW), PICK_RADIUS, t.side_pick, 1.0);
            }
            let dropping = self.drop_on.as_ref() == Some(&r.place);
            if dropping {
                self.ink.rect(&inner, Area::around(a.w / 2.0, y, a.w - 2.0 * PICK_INSET, ROW), PICK_RADIUS, t.pick, 1.0);
            }
            let rgb = if dropping { t.pick_ink } else if on { t.accent } else { quiet };
            self.ink.sym(&inner, r.sym, ICON_X, y, SYMBOL, rgb);
            let room = a.w - TEXT_X - EDGE - if r.loose { 18.0 } else { 0.0 };
            let name = self.ink.middle(&r.label, TEXT, 400, room);
            self.ink.text(&inner, &name, TEXT_X, y, pen(TEXT, 400, rgb), room + 3.0);
            if r.loose {
                self.ink.sym(&inner, Sym::Eject, side::eject_x(a.w), y, side::EJECT, t.soft);
            }
        }
        self.side.inner = Some(inner);
    }
}
