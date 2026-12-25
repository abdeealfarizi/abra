use super::bar::name_of;
use super::ink::pen;
use super::views::face;
use super::window::Win;
use crate::prefs::{self, tr};
use nacre_core::fileinfo;
use nacre_core::finder::words::shares;
use nacre_core::finder::{trail, Area, Entry};
use nacre_core::i18n::Lang;
use nacre_core::symbols::Sym;

const TEXT: f32 = 11.0;
const ICON: f32 = 14.0;
const FIRST: f32 = 11.0;
const STEP: f32 = 19.0;
const EDGE: f32 = 8.0;

#[derive(Clone, Debug, Default)]
pub struct Foot {
    drawn: String,
    pub spots: Vec<(f32, f32, String)>,
}

impl Win {
    pub fn counted(&self) -> String {
        let (n, picked) = (self.desk.len(), self.desk.pick().len());
        let mut out = if picked > 0 { format!("{picked} {} {n} {}", tr("dari"), tr("dipilih")) } else { format!("{n} {}", tr("item")) };
        if let Some((free, _)) = self.room {
            out += &format!(", {} {}", fileinfo::size(free, prefs::get().lang != Lang::En), tr("tersedia"));
        }
        out
    }

    fn trail_shown(&self) -> Vec<(String, String)> {
        let mut all = trail::crumbs(&self.desk.target());
        if all.is_empty() {
            all.push((name_of(self.desk.place()), self.desk.place().to_string()));
        }
        if let [one] = self.desk.chosen().as_slice() {
            if all.last().is_none_or(|(_, p)| *p != one.path) {
                all.push((one.name.clone(), one.path.clone()));
            }
        }
        all
    }

    pub fn draw_foot(&mut self) {
        let status = self.counted();
        let path = self.trail_shown();
        let f = self.frame;
        let look = format!("{:?}{:?}{}{}{status}{path:?}", f.path, f.status, self.key, self.tones.dark);
        if self.foot.drawn == look && !self.fed {
            return;
        }
        self.foot.drawn = look;
        self.foot.spots.clear();
        let layer = self.layers.foot.clone();
        if let Ok(kids) = layer.Children() {
            let _ = kids.RemoveAll();
        }
        let t = self.tones;
        if let Some(a) = f.path {
            self.ink.rect(&layer, a, 0.0, t.base, 1.0);
            self.ink.hair(&layer, Area::new(a.x, a.y, a.w, 1.0), t.divider);
            self.draw_path(&layer, a, &path);
        }
        if let Some(a) = f.status {
            self.ink.rect(&layer, a, 0.0, t.base, 1.0);
            self.ink.hair(&layer, Area::new(a.x, a.y, a.w, 1.0), t.divider);
            self.ink.text_mid(&layer, &status, a.cx(), a.cy(), pen(TEXT, 400, t.soft), a.w - 24.0);
        }
    }

    fn draw_path(&mut self, layer: &windows::UI::Composition::ContainerVisual, a: Area, path: &[(String, String)]) {
        let t = self.tones;
        let wide: Vec<f32> = path.iter().map(|(n, _)| self.ink.width(n, TEXT, 400)).collect();
        let fixed = FIRST + (ICON + 4.0 + STEP) * path.len() as f32 - STEP + EDGE;
        let given = shares(&wide, a.w - fixed);
        let mut x = a.x + FIRST;
        let last = path.len().saturating_sub(1);
        for (i, ((name, place), room)) in path.iter().zip(given).enumerate() {
            let from = x;
            let e = Entry { name: name.clone(), path: place.clone(), dir: i < last || self.desk.pick().is_empty() || self.desk.chosen().iter().any(|e| e.dir), ..Entry::default() };
            let look = face(&e);
            if let Some((s, pw, ph)) = self.pics.get(&self.ink.gfx, place, (ICON * self.ink.d).round() as i32, look) {
                let d = self.ink.d;
                self.ink.image(layer, &s, ((x + ICON / 2.0) * d - pw / 2.0, a.cy() * d - ph / 2.0), (pw, ph), 1.0);
            }
            x += ICON + 4.0;
            if room >= TEXT / 2.0 {
                let shown = self.ink.middle(name, TEXT, 400, room + 0.5);
                self.ink.text(layer, &shown, x, a.cy(), pen(TEXT, 400, t.soft), room + 3.0);
            }
            x += room;
            self.foot.spots.push((from, x, place.clone()));
            if i < last {
                self.ink.sym(layer, Sym::ChevronRight, x + STEP / 2.0 - 2.0, a.cy(), 7.0, t.soft);
            }
            x += STEP;
        }
    }
}
