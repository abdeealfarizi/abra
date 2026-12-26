use super::draw::{white, Painter, WHITE};
use super::show::{self, BUTTON_H};
use super::views::{badge, disc, hide, ink, line, picture, round_icon, AppView, CardAct, Data, DeckView, Frame, NewsView, rgb, Region, FILL, INK, ORANGE, PINK, SECOND};
use super::views::Action;
use super::{kill, post, timer, Notch, NOTCH_HWND, T_ALERT, WM_LOGO, WM_NOTICES};
use crate::motion;
use crate::prefs::tr;
use nacre_core::i18n::Lang;
use nacre_core::notch::alerts::{self, Group, Inbox, Rules, Show, Toast, HOLD_MS, LEAVE_MS};
use nacre_core::notch::scene::{card_size, Card, Scene, PAD};
use nacre_core::notch::state::{Event, Mode};
use nacre_core::notch::{deck, glow, tint, typeset};
use nacre_core::notices::Notice;
use nacre_core::symbols::Sym;
use nacre_platform::icons;
use nacre_platform::wins::banner;
use nacre_platform::{clipboard, log};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use windows::UI::Composition::{CompositionDrawingSurface, ContainerVisual};
use windows_numerics::Vector3;

const EDGE: (f32, f32) = (18.0, 16.0);
const LOGO: f32 = 46.0;
const SMALL_LOGO: f32 = 17.0;
const GAP: f32 = 14.0;
const TITLE: f32 = 16.0;
const TIGHT: f32 = 14.0;
const BODY: f32 = 14.5;
const BODY_LINE: f32 = 19.5;
const DISC: f32 = 48.0;
const PULSE: f32 = 1.55;
const PULSE_MS: u32 = 1500;
const COPIED_MS: u32 = 1200;
const REMIND_MS: u32 = 7000;
const AGAIN_MS: u32 = 900;
pub const SNOOZE: i64 = 10;
pub const MORE_FOCUS: i64 = 5;

const DEALT: usize = 4;
const GREY: [u8; 3] = [142, 142, 147];

type Arrival = (Vec<Notice>, Option<Toast>, bool);

static ARRIVED: Mutex<Option<Arrival>> = Mutex::new(None);
static UNREAD: AtomicBool = AtomicBool::new(false);
static READING: AtomicBool = AtomicBool::new(false);

pub fn on_notices(list: Vec<Notice>, toast: Option<Toast>) {
    let live = toast.is_some() || banner::showing().is_some();
    let mut slot = ARRIVED.lock().unwrap_or_else(|e| e.into_inner());
    let (kept, was) = slot.take().map_or((None, false), |(_, t, l)| (t, l));
    *slot = Some((list, toast.or(kept), live || was));
    drop(slot);
    let h = NOTCH_HWND.load(Ordering::Relaxed);
    if h != 0 {
        post(h, WM_NOTICES);
    }
}

pub fn has_unread() -> bool {
    UNREAD.load(Ordering::Relaxed)
}

pub fn reads_notices() -> bool {
    READING.load(Ordering::Relaxed)
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    News { notice: Notice, count: usize, show: Show, toast: Toast, code: Option<String> },
    Task { id: u32, title: String, due: String },
    Focus { title: String, sub: String },
}

pub struct Shown {
    what: What,
    hover: bool,
    choosing: bool,
    copied: bool,
}

#[derive(Default)]
pub struct Alerts {
    inbox: Inbox,
    rules: Rules,
    since: i64,
    shown: Option<Shown>,
    waiting: VecDeque<What>,
    logos: HashMap<String, Option<CompositionDrawingSurface>>,
    asked: Vec<String>,
    tints: HashMap<String, [u8; 3]>,
    live: Option<(u32, Toast)>,
    copied: Option<u32>,
    worker: Option<icons::Worker>,
}

pub struct CardView<'a> {
    pub what: &'a What,
    pub logo: Option<&'a CompositionDrawingSurface>,
    pub lines: Vec<String>,
    pub copied: bool,
}

fn rules_file() -> PathBuf {
    crate::paths::config_dir().join("visor_apps.txt")
}

pub fn forget_rules() {
    let _ = std::fs::remove_file(rules_file());
    let h = NOTCH_HWND.load(Ordering::Relaxed);
    if h != 0 {
        post(h, super::WM_RULES);
    }
}

pub fn has_rules() -> bool {
    !Rules::parse(&std::fs::read_to_string(rules_file()).unwrap_or_default()).is_empty()
}

fn everyone() -> Show {
    Show::from_setting(crate::prefs::get().visor_notices)
}

impl Alerts {
    pub fn new() -> Alerts {
        let since = if std::env::var_os("NACRE_TEST_NOTICES").is_some() { 0 } else { nacre_platform::notices::unix_now() };
        Alerts { since, rules: Rules::parse(&std::fs::read_to_string(rules_file()).unwrap_or_default()), ..Alerts::default() }
    }

    pub fn reload(&mut self) {
        self.rules = Rules::parse(&std::fs::read_to_string(rules_file()).unwrap_or_default());
    }

    fn show(&self, source: &str) -> Show {
        self.rules.of(source, everyone())
    }

    pub fn groups(&self) -> Vec<Group> {
        self.inbox.apps().into_iter().filter(|g| self.show(&g.source) != Show::Off).collect()
    }

    pub fn tint(&self, held: Option<u32>) -> Option<[u8; 3]> {
        self.deck(held).cards.first().map(|n| n.tint)
    }

    pub fn glow(&self) -> glow::Trio {
        match self.shown.as_ref().map(|s| &s.what) {
            Some(What::News { notice, .. }) => glow::shades(self.tints.get(&notice.source).copied().unwrap_or(GREY)),
            Some(What::Focus { .. }) => glow::of(Scene::Focus),
            _ => glow::of(Scene::Tasks),
        }
    }

    pub fn uncopy(&mut self) {
        self.copied = None;
    }

    fn replies(&self, id: u32) -> bool {
        self.live == Some((id, Toast::Reply)) && banner::showing().is_some()
    }

    pub fn deck(&self, held: Option<u32>) -> DeckView<'_> {
        let all: Vec<&Notice> = self.inbox.all().into_iter().filter(|n| self.show(&n.source) != Show::Off).collect();
        let ids: Vec<u32> = all.iter().map(|n| n.id).collect();
        let cards: Vec<NewsView> = deck::stack(&ids, held)
            .into_iter()
            .take(DEALT)
            .filter_map(|id| all.iter().find(|n| n.id == id))
            .map(|n| {
                let show = self.show(&n.source);
                let face = alerts::face(n, show);
                let sub = if face.title == n.app { tr("Notifikasi baru").to_string() } else { n.app.clone() };
                NewsView {
                    id: n.id,
                    title: face.title,
                    sub,
                    body: face.body.unwrap_or_default(),
                    age: crate::notices::age_label(n.at),
                    logo: self.logo(&n.source),
                    tint: self.tints.get(&n.source).copied().unwrap_or(GREY),
                    code: (show == Show::Full).then(|| alerts::code(&format!("{} {}", n.title, n.body))).flatten(),
                }
            })
            .collect();
        let top = cards.first().map(|n| n.id);
        DeckView { total: all.len(), reply: top.is_some_and(|id| self.replies(id)), copied: top.is_some() && top == self.copied, cards }
    }

    pub fn logo(&self, source: &str) -> Option<&CompositionDrawingSurface> {
        self.logos.get(source).and_then(|l| l.as_ref())
    }

    pub fn open(&self) -> bool {
        self.shown.is_some()
    }

    pub fn view(&self, p: &Painter) -> Option<CardView<'_>> {
        let s = self.shown.as_ref()?;
        let (logo, lines) = match &s.what {
            What::News { notice, .. } => (self.logo(&notice.source), body(p, &s.what)),
            _ => (None, Vec::new()),
        };
        Some(CardView { what: &s.what, logo, lines, copied: s.copied })
    }

    pub fn card(&self) -> Option<Card> {
        let s = self.shown.as_ref()?;
        Some(match &s.what {
            _ if s.choosing => Card::Choices,
            What::News { show: Show::Full, .. } => Card::Full,
            What::News { .. } => Card::App { hover: s.hover },
            _ => Card::Reminder,
        })
    }
}

fn body(p: &Painter, what: &What) -> Vec<String> {
    let What::News { notice, show, .. } = what else { return Vec::new() };
    if *show != Show::Full || notice.body.trim().is_empty() {
        return Vec::new();
    }
    let room = p.px(card_size(Card::Full).0 - 2.0 * EDGE.0 - LOGO - GAP);
    typeset::wrap(&notice.body, room, 2, |s| p.measure(s, BODY, 500))
}

fn code_label(code: &str, copied: bool) -> String {
    if copied {
        tr("Tersalin").to_string()
    } else {
        format!("{} {code}", tr("Salin"))
    }
}

impl Notch {
    pub(super) fn sync_reading(&self) {
        let on = !self.off && !self.overlap.fullscreen && crate::prefs::get().visor_notices != 0;
        READING.store(on, Ordering::Relaxed);
        banner::claim(on);
    }

    pub(super) fn on_arrived(&mut self) {
        let Some((list, toast, live)) = ARRIVED.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        let fresh = self.alerts.inbox.update(&list, self.alerts.since);
        UNREAD.store(!self.alerts.groups().is_empty(), Ordering::Relaxed);
        self.ask_logos();
        if let (Some(kind), Some((_, now))) = (toast, self.alerts.live.as_mut()) {
            *now = kind;
        }
        if let Some(kind) = toast {
            if let Some(Shown { what: What::News { toast, show, .. }, .. }) = self.alerts.shown.as_mut() {
                *toast = kind;
                if !alerts::takes(*show, kind) {
                    self.alerts.shown = None;
                    kill(self.hwnd, T_ALERT);
                    banner::give_back();
                }
            }
        }
        if let Some(notice) = fresh.into_iter().max_by_key(|n| (n.at, n.id)) {
            banner::answer();
            let show = self.alerts.show(&notice.source);
            let kind = toast.unwrap_or(Toast::Plain);
            self.alerts.live = Some((notice.id, kind));
            if !live || everyone() == Show::Off {
                self.refresh();
                return;
            }
            if !alerts::takes(show, kind) {
                banner::give_back();
            } else if !matches!(self.mode, Mode::Open | Mode::Drop) {
                self.show_news(notice, show, kind);
                return;
            }
        }
        self.refresh();
        self.light_up(None);
    }

    fn show_news(&mut self, notice: Notice, show: Show, toast: Toast) {
        if self.alerts.shown.as_ref().is_some_and(|s| !matches!(s.what, What::News { .. }) || s.choosing) {
            self.refresh();
            return;
        }
        let count = self.alerts.groups().iter().find(|g| g.source == notice.source).map_or(1, |g| g.count);
        let code = (show == Show::Full).then(|| alerts::code(&format!("{} {}", notice.title, notice.body))).flatten();
        let hover = self.alerts.shown.as_ref().is_some_and(|s| s.hover);
        self.put_card(What::News { notice, count, show, toast, code }, hover, HOLD_MS);
    }

    fn put_card(&mut self, what: What, hover: bool, ms: u32) {
        self.alerts.shown = Some(Shown { what, hover, choosing: false, copied: false });
        timer(self.hwnd, T_ALERT, ms);
        self.update_visibility();
        self.refresh();
    }

    fn queue_card(&mut self, what: What) {
        if self.alerts.shown.as_ref().is_some_and(|s| !matches!(s.what, What::News { .. })) {
            self.alerts.waiting.push_back(what);
        } else {
            self.put_card(what, false, REMIND_MS);
        }
    }

    fn next_card(&mut self) {
        if let Some(what) = self.alerts.waiting.pop_front() {
            self.put_card(what, false, REMIND_MS);
        }
    }

    pub(super) fn remind(&mut self, id: u32, title: String, due: String) {
        self.queue_card(What::Task { id, title, due });
    }

    pub(super) fn focus_ended(&mut self, title: String, sub: String) {
        self.queue_card(What::Focus { title, sub });
    }

    pub(super) fn keep_card(&self) {
        if self.alerts.open() {
            timer(self.hwnd, T_ALERT, REMIND_MS);
        }
    }

    pub(super) fn close_card(&mut self) {
        kill(self.hwnd, T_ALERT);
        if self.alerts.shown.take().is_some() {
            self.update_visibility();
            self.refresh();
            self.next_card();
        }
    }

    pub(super) fn card_due(&mut self) {
        let busy = self.alerts.shown.as_ref().is_some_and(|s| (self.tracking && !s.copied) || s.choosing && self.tracking);
        if busy || matches!(self.mode, Mode::Open | Mode::Drop) {
            timer(self.hwnd, T_ALERT, AGAIN_MS);
        } else {
            self.close_card();
        }
    }

    pub(super) fn card_hover(&mut self, on: bool) {
        let Some(s) = self.alerts.shown.as_mut() else { return };
        if !on {
            timer(self.hwnd, T_ALERT, LEAVE_MS);
        }
        let grows = matches!(s.what, What::News { .. });
        if on && grows && !s.hover {
            s.hover = true;
            self.refresh();
        }
    }

    pub(super) fn card_act(&mut self, act: CardAct) {
        let Some(s) = self.alerts.shown.as_mut() else { return };
        let what = s.what.clone();
        match (act, &what) {
            (CardAct::Open, What::News { notice, toast, .. }) => {
                if *toast == Toast::Buttons {
                    banner::give_back();
                } else {
                    crate::notices::press(notice.clone());
                }
                self.close_card();
            }
            (CardAct::Open, What::Task { .. }) => {
                self.alerts.shown = None;
                self.scene = Some(nacre_core::notch::scene::Scene::Tasks);
                self.dispatch(Event::Click);
                self.next_card();
            }
            (CardAct::Reply, What::News { .. }) => {
                crate::notices::reply();
                self.close_card();
            }
            (CardAct::Close, What::News { notice, .. }) => {
                crate::notices::shut_banner();
                crate::notices::drop_ids(vec![notice.id]);
                self.close_card();
            }
            (CardAct::Code, What::News { code: Some(code), .. }) => {
                s.copied = clipboard::copy_secret(code);
                timer(self.hwnd, T_ALERT, COPIED_MS);
                self.render();
            }
            (CardAct::More, What::News { .. }) => {
                s.choosing = !s.choosing;
                self.refresh();
            }
            (CardAct::Show(v), What::News { notice, .. }) => self.choose(&notice.source, Show::from_setting(v)),
            (CardAct::Later, What::Task { id, .. }) => {
                let (id, now) = (*id, crate::tasks::now_minutes());
                crate::tasks::with(|l| l.snooze(id, now, SNOOZE));
                crate::tasks::changed();
                self.close_card();
            }
            (CardAct::Done, What::Task { id, .. }) => {
                let id = *id;
                crate::tasks::with(|l| {
                    if l.get(id).is_some_and(|t| !t.done) {
                        l.toggle(id);
                    }
                });
                crate::tasks::changed();
                self.close_card();
            }
            (CardAct::Later, What::Focus { .. }) => {
                self.start_focus(Some(MORE_FOCUS));
                self.close_card();
            }
            _ => self.close_card(),
        }
    }

    fn choose(&mut self, source: &str, show: Show) {
        self.alerts.rules.set(source, show);
        let _ = std::fs::create_dir_all(crate::paths::config_dir());
        if let Err(e) = std::fs::write(rules_file(), self.alerts.rules.text()) {
            log::line("visor", &format!("pilihan aplikasi gagal disimpan: {e}"));
        }
        if show == Show::Off {
            self.alerts.inbox.clear(source);
            self.close_card();
            return;
        }
        if let Some(Shown { what: What::News { show: now, code, .. }, choosing, .. }) = self.alerts.shown.as_mut() {
            *now = show;
            *code = None;
            *choosing = false;
        }
        self.refresh();
    }

    fn ask_logos(&mut self) {
        let want: Vec<String> = self.alerts.inbox.apps().into_iter().map(|g| g.source).filter(|s| !self.alerts.asked.contains(s)).collect();
        if want.is_empty() {
            return;
        }
        let px = (44.0 * self.dpi).round() as i32;
        let hw = self.hwnd.0 as isize;
        let worker = self.alerts.worker.get_or_insert_with(|| icons::spawn_dressed_worker(px, crate::switcher::dress, move || post(hw, WM_LOGO)));
        for source in want {
            if worker.requests.send(format!("shell:AppsFolder\\{source}")).is_ok() {
                self.alerts.asked.push(source);
            }
        }
    }

    pub(super) fn on_logos(&mut self) {
        let Some(w) = &self.alerts.worker else { return };
        for (path, bmp) in w.results.try_iter().collect::<Vec<_>>() {
            let source = path.trim_start_matches("shell:AppsFolder\\").to_string();
            if let Some(c) = bmp.as_ref().and_then(|b| tint::from_art(&b.bgra, b.w, b.h)) {
                self.alerts.tints.insert(source.clone(), c);
            }
            let surface = bmp.and_then(|b| self.paint.gfx.surface_from_bgra(b.w, b.h, &b.bgra).ok());
            self.alerts.logos.insert(source, surface);
        }
        self.render();
        self.light_up(None);
    }

    pub(super) fn drop_logos(&mut self) {
        self.alerts.logos.clear();
        self.alerts.asked.clear();
        self.alerts.worker = None;
        self.ask_logos();
    }

    pub(super) fn open_news(&mut self, id: u32) {
        let Some(n) = self.alerts.inbox.all().into_iter().find(|n| n.id == id).cloned() else { return };
        crate::notices::press(n);
        self.held = false;
        self.drop_keys();
        self.dispatch(Event::Leave);
    }

    pub(super) fn reply_news(&mut self, id: u32) {
        if !self.alerts.replies(id) {
            return self.open_news(id);
        }
        crate::notices::reply();
        self.held = false;
        self.dispatch(Event::Leave);
    }

    pub(super) fn copy_news(&mut self, id: u32) {
        let code = self.alerts.deck(None).cards.into_iter().find(|n| n.id == id).and_then(|n| n.code);
        if code.is_some_and(|c| clipboard::copy_secret(&c)) {
            self.alerts.copied = Some(id);
            timer(self.hwnd, super::T_NOTE, COPIED_MS);
            self.render();
        }
    }

    pub(super) fn toss_news(&mut self, id: u32) {
        if self.alerts.replies(id) {
            crate::notices::shut_banner();
        }
        self.alerts.inbox.remove(id);
        crate::notices::drop_ids(vec![id]);
        self.after_toss();
    }

    pub(super) fn toss_all(&mut self) {
        let ids: Vec<u32> = self.alerts.inbox.all().iter().map(|n| n.id).collect();
        for id in &ids {
            self.alerts.inbox.remove(*id);
        }
        crate::notices::drop_ids(ids);
        self.after_toss();
    }

    fn after_toss(&mut self) {
        UNREAD.store(!self.alerts.groups().is_empty(), Ordering::Relaxed);
        self.refresh();
        self.light_up(None);
    }

    pub(super) fn test_alert(&mut self, kind: &str) {
        let note = |app: &str, title: &str, body: &str| Notice { id: 9001, app: app.into(), source: "uji.pesan".into(), title: title.into(), body: body.into(), at: nacre_platform::notices::unix_now() + 5 };
        let (kind, near) = kind.strip_suffix('+').map_or((kind, false), |k| (k, true));
        let (n, show, toast) = match kind {
            "app" => (note("Pesan", "Dina", "Jadi ketemu jam berapa?"), Show::App, Toast::Reply),
            "en" => (note("Messages", "Dina", "What time are we meeting? I'm already at the station."), Show::Full, Toast::Reply),
            "code" => (note("Pesan", "Bank Contoh", "Kode verifikasi kamu 482913. Jangan berikan ke siapa pun."), Show::Full, Toast::Plain),
            "long" => (note("Pesan", "Kelompok belajar 日本語 dan العربية dengan nama yang panjang sekali", "お疲れ様です。明日の会議は午後三時からです。 Tolong bawa catatan minggu lalu, ya, dan jangan lupa buku latihannya juga."), Show::Full, Toast::Reply),
            "buttons" => (note("Kalender", "Rapat mingguan", "15.00 sampai 15.30 di ruang besar"), Show::Full, Toast::Buttons),
            "reminder" => return self.remind(0, "Telepon dokter gigi".into(), "15.30".into()),
            "timer" => return self.focus_ended(format!("{} {}", tr("Kerja"), tr("selesai")), format!("{} 5 {}", tr("Istirahat"), tr("menit"))),
            _ => (note("Pesan", "Dina", "Jadi ketemu jam berapa? Aku sudah di stasiun, tinggal nunggu kereta yang jam empat."), Show::Full, Toast::Reply),
        };
        self.alerts.inbox.update(std::slice::from_ref(&n), 0);
        self.ask_logos();
        self.show_news(n, show, toast);
        if near {
            self.card_hover(true);
        }
        if kind == "choices" {
            self.card_act(CardAct::More);
        }
    }
}

pub fn apps<'a>(groups: &'a [Group], alerts: &'a Alerts) -> Vec<AppView<'a>> {
    groups
        .iter()
        .map(|g| AppView {
            count: g.count,
            logo: alerts.logo(&g.source),
        })
        .collect()
}

pub fn draw(p: &mut Painter, c: &ContainerVisual, card: Card, f: Frame, d: &Data, regions: &mut Vec<Region>) {
    let Some(v) = &d.card else { return };
    match (card, v.what) {
        (Card::Choices, What::News { notice, .. }) => choices(p, c, f, v, notice, regions),
        (Card::App { hover: false }, What::News { notice, count, .. }) => strip(p, c, f, v, &notice.app, *count),
        (_, What::News { .. }) => news(p, c, f, v, regions),
        (_, What::Task { title, due, .. }) => reminder(p, c, f, (title, &format!("{} {due}", tr("Pengingat"))), (Sym::Bell, PINK), &later_label(SNOOZE), regions),
        (_, What::Focus { title, sub }) => reminder(p, c, f, (title, sub), (Sym::Stopwatch, ORANGE), &later_label(MORE_FOCUS), regions),
    }
}

fn minute() -> &'static str {
    match crate::prefs::get().lang {
        Lang::Id => "mnt",
        _ => "min",
    }
}

fn later_label(minutes: i64) -> String {
    format!("+{minutes} {}", minute())
}

fn strip(p: &mut Painter, c: &ContainerVisual, f: Frame, v: &CardView, app: &str, count: usize) {
    let cy = f.h / 2.0;
    picture(p, c, v.logo, Sym::Bell, (f.x0 + p.px(10.0), cy - p.px(SMALL_LOGO / 2.0)), SMALL_LOGO, 0.0);
    let right = f.x0 + f.w - p.px(10.0);
    let value = if count > 1 { new_label(count) } else { tr("Notifikasi baru").to_string() };
    let used = line(p, c, &value, right, cy, f.w * 0.55, ink(12.5, 500, SECOND).right());
    let x = f.x0 + p.px(10.0 + SMALL_LOGO + 8.0);
    line(p, c, app, x, cy, right - used - p.px(8.0) - x, ink(12.5, 500, 0.98));
}

fn new_label(n: usize) -> String {
    match crate::prefs::get().lang {
        Lang::Id => format!("{n} baru"),
        Lang::En => format!("{n} new"),
        Lang::Es => format!("{n} nuevas"),
    }
}

fn news(p: &mut Painter, c: &ContainerVisual, f: Frame, v: &CardView, regions: &mut Vec<Region>) {
    let What::News { notice, count, show, toast, code } = v.what else { return };
    let full = *show == Show::Full;
    let end = f.x0 + f.w - p.px(EDGE.0);
    picture(p, c, v.logo, Sym::Bell, (f.x0 + p.px(EDGE.0), p.px(EDGE.1)), LOGO, 0.0);
    let x = f.x0 + p.px(EDGE.0 + LOGO + GAP);
    let right = if *count > 1 { end - badge(p, c, *count, end, p.px(EDGE.1 + 10.0)) - p.px(8.0) } else { end };
    let (title, sub) = if full { (notice.title.as_str(), notice.app.as_str()) } else { (notice.app.as_str(), tr("Notifikasi baru")) };
    line(p, c, title, x, p.px(EDGE.1 + 10.0), right - x, ink(TITLE, 700, 1.0));
    let first = p.px(EDGE.1 + 21.0 + BODY_LINE / 2.0);
    if v.lines.is_empty() {
        line(p, c, sub, x, first, end - x, ink(BODY, 500, SECOND));
    }
    for (i, l) in v.lines.iter().enumerate() {
        line(p, c, l, x, first + p.px(BODY_LINE) * i as f32, end - x + p.px(4.0), ink(BODY, 500, 0.92));
    }
    let y = f.h - p.px(EDGE.1 + BUTTON_H);
    let mut at = x;
    let copy = code.as_ref().map(|k| (code_label(k, v.copied), CardAct::Code));
    let reply = (full && *toast == Toast::Reply).then(|| (tr("Balas").to_string(), CardAct::Reply));
    let first = copy.or(reply);
    let alone = first.is_none();
    if let Some((label, act)) = first {
        at += show::button(p, c, &label, (at, y), 0.0, show::main(), Action::Card(act), regions) + p.px(8.0);
    }
    let label = if *toast == Toast::Buttons { tr("Tindakan") } else { tr("Buka") };
    show::button(p, c, label, (at, y), 0.0, if alone { show::main() } else { show::plain() }, Action::Card(CardAct::Open), regions);
    let (cy, r) = (y + p.px(BUTTON_H / 2.0), p.px(show::ICON / 2.0));
    show::icon_button(p, c, (Sym::Cross, 13.0), (end - r, cy), false, Action::Card(CardAct::Close), regions);
    show::icon_button(p, c, (Sym::More, 18.0), (end - 3.0 * r - p.px(2.0), cy), false, Action::Card(CardAct::More), regions);
    regions.push(Region { x: f.x0, y: 0.0, w: f.w, h: f.h, action: Action::Card(CardAct::Open), vis: None, fill: None });
}

fn choices(p: &mut Painter, c: &ContainerVisual, f: Frame, v: &CardView, notice: &Notice, regions: &mut Vec<Region>) {
    let What::News { show, .. } = v.what else { return };
    let (left, end) = (f.x0 + p.px(PAD), f.x0 + f.w - p.px(PAD));
    let cy = p.px(PAD + 16.0);
    picture(p, c, v.logo, Sym::Bell, (left, cy - p.px(14.0)), 28.0, 0.0);
    round_icon(p, c, (Sym::Cross, 13.0), (end - p.px(16.0), cy), None, Action::Card(CardAct::More), regions);
    let x = left + p.px(38.0);
    line(p, c, &format!("{} {}", tr("Notifikasi"), notice.app), x, cy, end - p.px(40.0) - x, ink(15.0, 700, 1.0));
    for (i, (value, text, on)) in [(2, tr("Dengan isi"), *show == Show::Full), (1, tr("Nama aplikasi saja"), *show == Show::App), (0, tr("Jangan tampilkan di Visor"), false)].into_iter().enumerate() {
        let (y, h) = (p.px(PAD + 40.0 + 40.0 * i as f32), p.px(40.0));
        let glow = p.rect(c, left, y, end - left, h, p.px(12.0), white(FILL));
        hide(&glow);
        line(p, c, text, left + p.px(10.0), y + h / 2.0, end - left - p.px(50.0), ink(14.0, if on { 650 } else { 500 }, 1.0));
        if on {
            p.sym(c, Sym::Check, end - p.px(18.0), y + h / 2.0, 16.0, WHITE, 1.0);
        }
        regions.push(Region { x: left, y, w: end - left, h, action: Action::Card(CardAct::Show(value)), vis: None, fill: glow });
    }
}

fn pulse(p: &Painter, c: &ContainerVisual, mid: f32, cy: f32, tint: [u8; 3]) {
    if crate::prefs::get().reduce_motion {
        return;
    }
    let side = p.px(DISC);
    let Some(ring) = p.rect(c, mid - side / 2.0, cy - side / 2.0, side, side, side / 2.0, rgb(tint, 128)) else { return };
    let half = Vector3 { X: side / 2.0, Y: side / 2.0, Z: 0.0 };
    let _ = ring.SetCenterPoint(half);
    let _ = motion::ripple(&p.comp, &ring, PULSE, PULSE_MS);
}

fn reminder(p: &mut Painter, c: &ContainerVisual, f: Frame, (title, sub): (&str, &str), (sym, tint): (Sym, [u8; 3]), later: &str, regions: &mut Vec<Region>) {
    let end = f.x0 + f.w - p.px(EDGE.0);
    let (mid, cy) = (f.x0 + p.px(EDGE.0 + DISC / 2.0), f.h / 2.0);
    pulse(p, c, mid, cy, tint);
    disc(p, c, mid, cy, p.px(DISC), rgb(tint, 255));
    p.sym(c, sym, mid, cy, 23.0, INK, 1.0);
    let y = cy - p.px(BUTTON_H / 2.0);
    let done = tr("Selesai");
    let mut right = end - show::button_w(p, done).round();
    show::button(p, c, done, (right, y), 0.0, show::main(), Action::Card(CardAct::Done), regions);
    right -= p.px(8.0) + show::button_w(p, later).round();
    show::button(p, c, later, (right, y), 0.0, show::plain(), Action::Card(CardAct::Later), regions);
    let x = mid + p.px(DISC / 2.0 + GAP);
    let room = right - p.px(10.0) - x;
    let size = if p.measure(title, TITLE, 700) <= room { TITLE } else { TIGHT };
    let lines = if size == TITLE { vec![title.to_string()] } else { typeset::wrap(title, room, 2, |s| p.measure(s, TIGHT, 700)) };
    let step = p.px(size * 1.2);
    let mut at = cy - (step * lines.len() as f32 + p.px(17.0)) / 2.0 + step / 2.0;
    for l in &lines {
        line(p, c, l, x, at, room, ink(size, 700, 1.0));
        at += step;
    }
    line(p, c, sub, x, at - step / 2.0 + p.px(9.5), room, ink(12.5, 500, SECOND));
    regions.push(Region { x: f.x0, y: 0.0, w: f.w, h: f.h, action: Action::Card(CardAct::Open), vis: None, fill: None });
}
