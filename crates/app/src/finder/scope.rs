use super::bar::name_of;
use super::ink::pen;
use super::window::Win;
use crate::prefs::tr;
use nacre_core::finder::frame::BAR;
use nacre_core::finder::scope::{self, Scope};
use nacre_core::finder::Area;

#[derive(Clone, Debug, Default)]
pub struct Reach {
    pub scope: Scope,
    drawn: String,
    all: Vec<Area>,
}

impl Win {
    pub fn searched_place(&self) -> String {
        match self.reach.scope {
            Scope::Everywhere => tr("PC Ini").to_string(),
            Scope::Here => name_of(self.desk.place()),
        }
    }

    pub fn search_root(&self) -> String {
        match self.reach.scope {
            Scope::Everywhere => String::new(),
            Scope::Here => self.desk.place().to_string(),
        }
    }

    pub fn scope_at(&self, x: f32, y: f32) -> Option<usize> {
        let a = self.frame.scope?;
        scope::hit(&self.reach.all, x - a.x, y - a.y)
    }

    pub fn use_scope(&mut self, i: usize) {
        let Some(want) = scope::choices(self.desk.place()).get(i).copied() else { return };
        if self.reach.scope != want {
            self.reach.scope = want;
            self.run_search();
        }
    }

    pub fn draw_scope(&mut self) {
        let Some(a) = self.frame.scope else {
            if !self.reach.drawn.is_empty() {
                self.reach.drawn.clear();
                self.reach.all.clear();
                if let Ok(kids) = self.layers.scope.Children() {
                    let _ = kids.RemoveAll();
                }
            }
            return;
        };
        let here = name_of(self.desk.place());
        let hot = self.scope_at(self.hover.at.0, self.hover.at.1).filter(|_| self.hover.spot == Some(nacre_core::finder::frame::Spot::Scope));
        let look = format!("{a:?}{here}{:?}{hot:?}{}{}{}", self.reach.scope, self.key, self.tones.dark, self.ink.d);
        if self.reach.drawn == look {
            return;
        }
        self.reach.drawn = look;
        let layer = self.layers.scope.clone();
        if let Ok(kids) = layer.Children() {
            let _ = kids.RemoveAll();
        }
        let t = self.tones;
        self.ink.rect(&layer, Area::new(a.x, 0.0, a.w, BAR + a.h), 0.0, t.base, 1.0);
        self.ink.hair(&layer, Area::new(a.x, a.bottom(), a.w, 1.0), t.divider);
        let label = format!("{}:", tr("Cari"));
        let label_wide = self.ink.width(&label, scope::TEXT, 400);
        self.ink.text(&layer, &label, a.x + scope::LABEL_X, a.cy(), pen(scope::TEXT, 400, t.soft), label_wide + 3.0);
        let all = scope::choices(self.desk.place());
        let names: Vec<String> = all.iter().map(|s| if *s == Scope::Here { format!("\u{201C}{here}\u{201D}") } else { tr("PC Ini").to_string() }).collect();
        let wide: Vec<f32> = names.iter().map(|n| self.ink.width(n, scope::TEXT, 500)).collect();
        self.reach.all = scope::lay(label_wide, &wide, a.w);
        for (i, ((s, name), at)) in all.iter().zip(&names).zip(self.reach.all.clone()).enumerate() {
            let at = at.moved(a.x, a.y);
            let on = self.reach.scope == *s;
            if on {
                self.ink.rect(&layer, at, at.h / 2.0, t.pill_pick, 1.0);
            } else if hot == Some(i) {
                self.ink.rect(&layer, at, at.h / 2.0, t.ink, 0.07);
            }
            let room = at.w - 2.0 * scope::PAD;
            if room > scope::TEXT {
                let shown = self.ink.middle(name, scope::TEXT, 500, room + 0.5);
                self.ink.text_mid(&layer, &shown, at.cx(), at.cy(), pen(scope::TEXT, 500, if on && self.key { t.ink } else { t.soft }), room + 3.0);
            }
        }
    }
}
