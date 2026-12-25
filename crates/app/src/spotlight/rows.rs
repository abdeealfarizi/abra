use super::{Filter, HitKind, Spot, Token};
use crate::{paths, prefs};
use nacre_core::appcat::{self, Cat};
use nacre_core::i18n::Lang;
use nacre_core::spotlayout as lay;
use nacre_core::spotlight::{self as model, Mode, ACTIONS};
use nacre_core::{clipstack, fileinfo, search, todo};
use nacre_platform::filesearch::Hit;
use nacre_platform::{clipboard, time};

const ROWS_NO_CHIPS: f32 = 66.0;
const MANY: usize = 200;

pub const FTYPES: [(&str, &[&str]); 4] = [
    ("Gambar", &["png", "jpg", "jpeg", "gif", "webp", "heic", "bmp", "svg", "tif", "tiff"]),
    ("Video", &["mp4", "mov", "mkv", "avi", "webm", "wmv", "m4v"]),
    ("Dokumen", &["pdf", "doc", "docx", "txt", "md", "rtf", "odt", "xls", "xlsx", "csv", "ppt", "pptx"]),
    ("Musik", &["mp3", "wav", "flac", "m4a", "aac", "ogg", "wma"]),
];

#[derive(Clone, PartialEq)]
pub enum RKind {
    App,
    Calc,
    Web,
    Action(usize),
    File,
    Clip,
    ClipImage(u64, u32, u32),
    TaskAdd,
    Task(u32),
}

#[derive(Clone)]
pub struct Row {
    pub kind: RKind,
    pub title: String,
    pub sub: String,
    pub path: String,
    pub place: String,
    pub visual: bool,
}

impl Row {
    fn new(kind: RKind, title: impl Into<String>, sub: impl Into<String>, path: impl Into<String>) -> Row {
        Row { kind, title: title.into(), sub: sub.into(), path: path.into(), place: String::new(), visual: false }
    }
}

pub enum Run {
    Nothing,
    Close,
    Open(String),
    Action(&'static str),
    Copy(String),
    CopyImage(u64),
}

fn of_type(path: &str, t: Option<usize>) -> bool {
    let Some((_, all)) = t.and_then(|t| FTYPES.get(t)) else { return true };
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    all.contains(&ext.as_str())
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else if b == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn action_title(a: &model::ActionDef) -> String {
    prefs::tr(a.title).to_string()
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn file_row(h: &Hit) -> Row {
    let s = prefs::get();
    let kind = fileinfo::kind(&h.name, h.is_dir);
    let mut parts = vec![prefs::tr(kind).to_string()];
    if !h.is_dir {
        parts.push(fileinfo::size(h.size, s.lang != Lang::En));
    }
    if let Some(t) = h.changed {
        let now = time::local_now();
        parts.push(fileinfo::stamp(t, (now.year, now.month, now.day), s.lang, s.clock_24h));
    }
    let mut row = Row::new(RKind::File, h.name.clone(), parts.join(" \u{00B7} "), h.path.clone());
    row.place = fileinfo::folder(&h.path).to_string();
    row.visual = matches!(kind, "Berkas Gambar" | "Film");
    row
}

fn clip_row(e: &clipboard::Entry, sub_tail: String) -> Row {
    match e.image {
        Some((id, w, h)) => Row::new(
            RKind::ClipImage(id, w, h),
            format!("{} {w}\u{00D7}{h}", capital(prefs::tr("gambar"))),
            format!("{} \u{00B7} {sub_tail}", capital(prefs::tr("gambar"))),
            id.to_string(),
        ),
        None => {
            let first = e.text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_string();
            let kind = if clipstack::parse_color(&e.text).is_some() { prefs::tr("warna") } else { prefs::tr("teks") };
            Row::new(RKind::Clip, first, format!("{} \u{00B7} {sub_tail}", capital(kind)), e.text.clone())
        }
    }
}

fn clip_time(at: i64) -> String {
    let now = time::local_now();
    let now_secs = (now.hour * 3600 + now.minute * 60 + now.second) as i64;
    let age = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) - at;
    let t = (now_secs - age).rem_euclid(86_400);
    let (h, m) = ((t / 3600) as u32, ((t % 3600) / 60) as u32);
    if prefs::get().clock_24h {
        format!("{h:02}.{m:02}")
    } else {
        format!("{}:{m:02} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" })
    }
}

impl Spot {
    pub(super) fn query(&self) -> String {
        self.field.text().trim().to_string()
    }

    pub(super) fn as_grid(&self) -> bool {
        !prefs::get().spot_list && match self.mode {
            Mode::Apps => true,
            Mode::Files => self.query().is_empty(),
            _ => false,
        }
    }

    pub(super) fn chip_items(&self) -> Vec<(String, HitKind)> {
        let types = || FTYPES.iter().enumerate().map(|(i, (l, _))| (prefs::tr(l).to_string(), HitKind::Pick(Token::Type(i)))).collect();
        match (self.mode, self.token) {
            (Mode::Search, None) => [Filter::Apps, Filter::Files, Filter::Actions].into_iter().map(|f| (prefs::tr(f.title()).to_string(), HitKind::Pick(Token::Filter(f)))).collect(),
            (Mode::Search, Some(Token::Filter(Filter::Files))) | (Mode::Files, None) => types(),
            (Mode::Apps, None) => appcat::ALL.into_iter().map(|c| (prefs::tr(c.title()).to_string(), HitKind::Pick(Token::Cat(c)))).collect(),
            _ => Vec::new(),
        }
    }

    pub(super) fn first_row(&self) -> f32 {
        let chips = !self.chip_items().is_empty();
        match (self.mode, self.as_grid(), chips) {
            (_, true, true) => lay::GRID_WITH_CHIPS,
            (_, true, false) => lay::GRID_IN_CATEGORY,
            (_, false, true) => lay::ROWS_WITH_CHIPS,
            (Mode::Actions | Mode::Clipboard | Mode::Tasks, ..) => lay::ROWS_BARE,
            _ => ROWS_NO_CHIPS,
        }
    }

    fn file_type(&self) -> Option<usize> {
        if let Some(Token::Type(t)) = self.token { Some(t) } else { None }
    }

    fn suggestions(&self) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        let key = |p: &str| p.replace('/', "\\").to_lowercase();
        for f in ["pins.txt", "recents.txt"] {
            let text = std::fs::read_to_string(paths::config_dir().join(f)).unwrap_or_default();
            for line in text.lines() {
                let p = key(line.split('\t').next().unwrap_or("").trim());
                let found = self.apps.iter().position(|a| !p.is_empty() && key(&a.path) == p);
                if let Some(i) = found.filter(|i| !out.contains(i)) {
                    out.push(i);
                }
                if out.len() >= lay::COLS {
                    return out;
                }
            }
        }
        let rest: Vec<usize> = self.sorted_apps(None).into_iter().filter(|i| !out.contains(i)).take(lay::COLS - out.len()).collect();
        out.extend(rest);
        out
    }

    fn sorted_apps(&self, cat: Option<Cat>) -> Vec<usize> {
        let mut v: Vec<(String, usize)> = self
            .apps
            .iter()
            .enumerate()
            .filter(|(_, a)| cat.is_none_or(|c| appcat::guess(&a.name, &a.path) == c))
            .map(|(i, a)| (a.name.to_lowercase(), i))
            .collect();
        v.sort();
        v.into_iter().map(|(_, i)| i).collect()
    }

    fn app_row(&self, i: usize) -> Option<Row> {
        let a = self.apps.get(i)?;
        let sub = if self.mode == Mode::Apps { appcat::guess(&a.name, &a.path).title() } else { "Aplikasi" };
        Some(Row::new(RKind::App, a.name.clone(), prefs::tr(sub), a.path.clone()))
    }

    fn action_row(&self, i: usize) -> Option<Row> {
        ACTIONS.get(i).map(|a| Row::new(RKind::Action(i), action_title(a), "", a.id))
    }

    fn search_rows(&self, q: &str) -> Vec<Row> {
        let mut rows = Vec::new();
        let only = match self.token {
            Some(Token::Filter(f)) => Some(f),
            Some(Token::Type(_)) => Some(Filter::Files),
            _ => None,
        };
        let shows = |f: Filter| only.is_none() || only == Some(f);
        if only.is_none() {
            if let Some(v) = search::eval(q) {
                rows.push(Row::new(RKind::Calc, format!("= {}", search::format_number(v)), prefs::tr("Hasil kalkulator"), ""));
            }
        }
        if shows(Filter::Apps) {
            rows.extend(search::rank(q, &self.names, if only.is_some() { MANY } else { 5 }).into_iter().filter_map(|i| self.app_row(i)));
        }
        if shows(Filter::Actions) {
            let ranked = model::rank_actions(q, &self.quick, &|a| action_title(a));
            rows.extend(ranked.into_iter().take(if only.is_some() { MANY } else { 2 }).filter_map(|i| self.action_row(i)));
        }
        if shows(Filter::Files) {
            let t = self.file_type();
            rows.extend(self.files.iter().filter(|h| of_type(&h.path, t)).take(if only.is_some() { MANY } else { 6 }).map(file_row));
        }
        if only.is_none() {
            rows.push(Row::new(
                RKind::Web,
                format!("{} \u{201C}{q}\u{201D}", prefs::tr("Cari di web:")),
                prefs::tr("Pencarian web"),
                format!("https://www.google.com/search?q={}", url_encode(q)),
            ));
        }
        rows
    }

    fn recent_rows(&self) -> Vec<Row> {
        let recents = self.recents.lock().map(|r| r.clone()).unwrap_or_default();
        let t = self.file_type();
        recents.iter().filter(|h| of_type(&h.path, t)).map(file_row).collect()
    }

    fn filter_rows(&self) -> Vec<Row> {
        match self.token {
            Some(Token::Filter(Filter::Apps)) => self.sorted_apps(None).into_iter().filter_map(|i| self.app_row(i)).collect(),
            Some(Token::Filter(Filter::Actions)) => self.action_rows(""),
            Some(Token::Filter(Filter::Files) | Token::Type(_)) => self.recent_rows(),
            _ => Vec::new(),
        }
    }

    fn app_rows(&mut self, q: &str) -> Vec<Row> {
        let cat = if let Some(Token::Cat(c)) = self.token { Some(c) } else { None };
        let found = if q.is_empty() {
            self.sorted_apps(cat)
        } else {
            let fits = |i: &usize| self.apps.get(*i).is_some_and(|a| cat.is_none_or(|c| appcat::guess(&a.name, &a.path) == c));
            search::rank(q, &self.names, MANY).into_iter().filter(fits).collect()
        };
        let lead = if q.is_empty() && cat.is_none() && self.as_grid() { self.suggestions() } else { Vec::new() };
        self.lead = lead.len();
        lead.into_iter().chain(found).filter_map(|i| self.app_row(i)).collect()
    }

    fn action_rows(&self, q: &str) -> Vec<Row> {
        let order = if q.is_empty() {
            let usual = ACTIONS.len().min(5);
            let mut rest: Vec<usize> = (usual..ACTIONS.len()).collect();
            rest.sort_by_key(|&i| ACTIONS.get(i).map(|a| action_title(a).to_lowercase()));
            (0..usual).chain(rest).collect()
        } else {
            model::rank_actions(q, &self.quick, &|a| action_title(a))
        };
        order.into_iter().filter_map(|i| self.action_row(i)).collect()
    }

    fn task_rows(q: &str) -> Vec<Row> {
        let (lang, now) = (crate::tasks::lang(), crate::tasks::now());
        let mut rows = Vec::new();
        if !q.is_empty() {
            let (text, due) = todo::parse(q, now);
            let sub = match due {
                Some(d) => format!("{} \u{00B7} {}", prefs::tr("Pengingat"), todo::due_label_lang(d, now, lang)),
                None => prefs::tr("Tekan Enter untuk menambah").to_string(),
            };
            rows.push(Row::new(RKind::TaskAdd, format!("{} \u{201C}{text}\u{201D}", prefs::tr("Tambah")), sub, q));
        }
        let ql = q.to_lowercase();
        for t in crate::tasks::snapshot().ordered() {
            if !ql.is_empty() && !t.text.to_lowercase().contains(&ql) {
                continue;
            }
            let mut sub = prefs::tr(if t.done { "Selesai" } else { "Belum selesai" }).to_string();
            if let Some(d) = t.due {
                sub = format!("{sub} \u{00B7} {}", todo::due_label_lang(d, now, lang));
            }
            rows.push(Row::new(RKind::Task(t.id), t.text.clone(), sub, if t.done { "1" } else { "" }));
        }
        rows
    }

    fn clip_rows(&mut self, q: &str) -> Vec<Row> {
        let ql = q.to_lowercase();
        let image_word = prefs::tr("gambar").to_lowercase();
        let fits = |e: &clipboard::Entry| ql.is_empty() || if e.image.is_none() { e.text.to_lowercase().contains(&ql) } else { image_word.contains(&ql) };
        let pinned: Vec<clipboard::Entry> = clipboard::pins()
            .into_iter()
            .map(|p| match p {
                clipboard::Pin::Text(t) => clipboard::Entry { at: 0, text: t, image: None },
                clipboard::Pin::Image { id, w, h } => clipboard::Entry { at: 0, text: String::new(), image: Some((id, w, h)) },
            })
            .filter(|e| fits(e))
            .collect();
        let mut rows: Vec<Row> = pinned.iter().map(|e| clip_row(e, prefs::tr("Disematkan").to_string())).collect();
        self.pinned = rows.len();
        for e in clipboard::history().into_iter().filter(|e| fits(e) && !clipboard::is_pinned(e)) {
            rows.push(clip_row(&e, format!("{} {}", prefs::tr("Disalin"), clip_time(e.at))));
        }
        if self.pinned > 0 {
            self.heads.push((0, prefs::tr("Disematkan").to_string()));
            if rows.len() > self.pinned {
                self.heads.push((self.pinned, prefs::tr("Terbaru").to_string()));
            }
        }
        rows
    }

    pub(super) fn rebuild_rows(&mut self) {
        self.heads.clear();
        (self.lead, self.pinned, self.sel, self.scroll) = (0, 0, 0, 0.0);
        let q = self.query();
        self.rows = match self.mode {
            Mode::Search if q.is_empty() => self.filter_rows(),
            Mode::Search => self.search_rows(&q),
            Mode::Apps => self.app_rows(&q),
            Mode::Files if q.is_empty() => self.recent_rows(),
            Mode::Files => {
                let t = self.file_type();
                self.files.iter().filter(|h| of_type(&h.path, t)).map(file_row).collect()
            }
            Mode::Actions => self.action_rows(&q),
            Mode::Tasks => Self::task_rows(&q),
            Mode::Clipboard => self.clip_rows(&q),
        };
        let at = self.first_row();
        self.plan = if self.as_grid() {
            lay::grid(self.rows.len(), at, self.lead)
        } else {
            let heads: Vec<usize> = self.heads.iter().map(|h| h.0).collect();
            lay::list(self.rows.len(), at, &heads, self.mode == Mode::Search)
        };
    }

    pub(super) fn rebuild_keeping(&mut self) {
        let (sel, scroll) = (self.sel, self.scroll);
        self.rebuild_rows();
        self.sel = sel.min(self.rows.len().saturating_sub(1));
        self.scroll = scroll.min(lay::scroll_max(self.plan.end, self.panel_h()));
    }

    pub(super) fn take_run(&mut self) -> Run {
        let Some(r) = self.rows.get(self.sel).cloned() else { return Run::Nothing };
        match r.kind {
            RKind::App | RKind::Web | RKind::File => Run::Open(r.path),
            RKind::Calc => Run::Action("calc"),
            RKind::Action(i) => ACTIONS.get(i).map_or(Run::Nothing, |a| Run::Action(a.id)),
            RKind::Clip => Run::Copy(r.path),
            RKind::ClipImage(id, _, _) => Run::CopyImage(id),
            RKind::TaskAdd => {
                crate::tasks::with(|l| l.add(&r.path, crate::tasks::now()));
                crate::tasks::changed();
                self.field.clear();
                self.rebuild_rows();
                self.render();
                Run::Nothing
            }
            RKind::Task(id) => {
                crate::tasks::with(|l| l.toggle(id));
                crate::notch::dismiss_pill(&format!("todo:{id}"));
                crate::tasks::changed();
                self.rebuild_keeping();
                self.render();
                Run::Nothing
            }
        }
    }
}
