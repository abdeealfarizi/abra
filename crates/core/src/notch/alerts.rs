use crate::notices::Notice;

pub const HOLD_MS: u32 = 5000;
pub const LEAVE_MS: u32 = 1500;
pub const POLL_MS: u32 = 400;
pub const GIVE_UP_AFTER: u8 = 2;
pub const KEEP: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Off,
    App,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toast {
    Plain,
    Reply,
    Buttons,
    Special,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    list: Vec<(String, Show)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub source: String,
    pub app: String,
    pub count: usize,
    pub last: Vec<Notice>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Face {
    pub title: String,
    pub body: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Inbox {
    known: Vec<u32>,
    unread: Vec<Notice>,
}

impl Show {
    pub fn from_setting(v: u8) -> Show {
        match v {
            0 => Show::Off,
            1 => Show::App,
            _ => Show::Full,
        }
    }
}

const NAMES: [(Show, &str); 3] = [(Show::Off, "off"), (Show::App, "app"), (Show::Full, "full")];

impl Rules {
    pub fn parse(text: &str) -> Rules {
        let mut rules = Rules::default();
        for line in text.lines() {
            let Some((source, word)) = line.split_once('\t') else { continue };
            if let Some((show, _)) = NAMES.iter().find(|(_, n)| *n == word.trim()) {
                rules.set(source, *show);
            }
        }
        rules
    }

    pub fn text(&self) -> String {
        self.list.iter().filter_map(|(source, show)| NAMES.iter().find(|(s, _)| s == show).map(|(_, n)| format!("{source}\t{n}\n"))).collect()
    }

    pub fn set(&mut self, source: &str, show: Show) {
        if source.is_empty() || source.contains(['\t', '\n', '\r']) {
            return;
        }
        self.list.retain(|(s, _)| s != source);
        self.list.push((source.to_string(), show));
    }

    pub fn of(&self, source: &str, all: Show) -> Show {
        if all == Show::Off {
            return Show::Off;
        }
        self.list.iter().find(|(s, _)| s == source).map_or(all, |(_, show)| *show)
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

pub fn takes(show: Show, toast: Toast) -> bool {
    show != Show::Off && toast != Toast::Special
}

pub fn face(n: &Notice, show: Show) -> Face {
    if show != Show::Full {
        return Face { title: n.app.clone(), body: None };
    }
    let title = if n.title.trim().is_empty() { &n.app } else { &n.title };
    Face { title: title.clone(), body: (!n.body.trim().is_empty()).then(|| n.body.clone()) }
}

impl Inbox {
    pub fn update(&mut self, list: &[Notice], since: i64) -> Vec<Notice> {
        let mut fresh: Vec<Notice> = list.iter().filter(|n| n.at >= since && !self.known.contains(&n.id)).cloned().collect();
        fresh.sort_by_key(|n| (n.at, n.id));
        self.known = list.iter().map(|n| n.id).collect();
        self.unread.retain(|n| self.known.contains(&n.id));
        self.unread.extend(fresh.iter().cloned());
        fresh
    }

    pub fn apps(&self) -> Vec<Group> {
        let mut out: Vec<Group> = Vec::new();
        for n in self.unread.iter().rev() {
            match out.iter_mut().find(|g| g.source == n.source) {
                Some(g) => {
                    g.count += 1;
                    if g.last.len() < KEEP {
                        g.last.insert(0, n.clone());
                    }
                }
                None => out.push(Group { source: n.source.clone(), app: n.app.clone(), count: 1, last: vec![n.clone()] }),
            }
        }
        out
    }

    pub fn clear(&mut self, source: &str) -> Vec<u32> {
        let gone = self.unread.iter().filter(|n| n.source == source).map(|n| n.id).collect();
        self.unread.retain(|n| n.source != source);
        gone
    }

    pub fn all(&self) -> Vec<&Notice> {
        let mut out: Vec<&Notice> = self.unread.iter().collect();
        out.sort_by_key(|n| std::cmp::Reverse((n.at, n.id)));
        out
    }

    pub fn remove(&mut self, id: u32) -> bool {
        let before = self.unread.len();
        self.unread.retain(|n| n.id != id);
        self.unread.len() != before
    }
}

const CODE_WORDS: [&str; 11] = ["kode", "code", "otp", "verifikasi", "verification", "verificaci\u{f3}n", "pin", "passcode", "sandi", "c\u{f3}digo", "codigo"];
const SALE_WORDS: [&str; 7] = ["promo", "voucher", "diskon", "discount", "kupon", "coupon", "cup\u{f3}n"];
const MONEY: [&str; 5] = ["rp", "idr", "usd", "eur", "mxn"];

struct Token {
    text: String,
    before: String,
}

fn tokens(text: &str) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    let (mut word, mut gap) = (String::new(), String::new());
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            word.extend(ch.to_lowercase());
        } else {
            if !word.is_empty() {
                out.push(Token { text: std::mem::take(&mut word), before: std::mem::take(&mut gap) });
            }
            gap.push(ch);
        }
    }
    if !word.is_empty() {
        out.push(Token { text: word, before: gap });
    }
    out
}

pub fn code(text: &str) -> Option<String> {
    let all = tokens(text);
    let has = |words: &[&str]| all.iter().any(|t| words.contains(&t.text.as_str()));
    if !has(&CODE_WORDS) || has(&SALE_WORDS) {
        return None;
    }
    let digits = |i: usize| all.get(i).is_some_and(|t| t.text.chars().all(|c| c.is_ascii_digit()));
    let glued = |i: usize| all.get(i).is_some_and(|t| t.before == "-");
    for (i, t) in all.iter().enumerate().filter(|(i, _)| digits(*i)) {
        let next = all.get(i + 1).filter(|n| digits(i + 1) && matches!(n.before.as_str(), " " | "-"));
        if let Some(n) = next.filter(|n| t.text.len() == 3 && n.text.len() == 3) {
            return Some(format!("{}{}", t.text, n.text));
        }
        let money = i.checked_sub(1).and_then(|p| all.get(p)).is_some_and(|p| MONEY.contains(&p.text.as_str()));
        let part = (glued(i) && i > 0 && digits(i - 1)) || (glued(i + 1) && digits(i + 1));
        let year = t.text.len() == 4 && (t.text.starts_with("19") || t.text.starts_with("20"));
        if (4..=8).contains(&t.text.len()) && !money && !part && !year {
            return Some(t.text.clone());
        }
    }
    None
}

pub fn gives_up(polls: u8, answered: bool) -> bool {
    !answered && polls >= GIVE_UP_AFTER
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: u32, source: &str, at: i64) -> Notice {
        Notice { id, app: source.to_uppercase(), source: source.into(), title: format!("Judul {id}"), body: "Isi".into(), at }
    }

    #[test]
    fn each_app_can_differ_from_the_general_choice() {
        let rules = Rules::parse("app.a\tapp\nrusak\napp.b\toff\napp.c\tapa\n");
        assert_eq!(rules.of("app.a", Show::Full), Show::App);
        assert_eq!(rules.of("app.b", Show::Full), Show::Off);
        assert_eq!(rules.of("app.c", Show::Full), Show::Full, "baris rusak diabaikan");
        assert_eq!(Rules::parse("app.a\tfull\n").of("app.a", Show::Off), Show::Off, "mati berarti mati untuk semua");
    }

    #[test]
    fn rules_survive_saving() {
        let mut rules = Rules::default();
        rules.set("wa", Show::App);
        rules.set("wa", Show::Off);
        rules.set("surat", Show::Full);
        rules.set("ta\tb", Show::App);
        let again = Rules::parse(&rules.text());
        assert_eq!((again.of("wa", Show::Full), again.of("surat", Show::App)), (Show::Off, Show::Full));
        assert_eq!(rules.text().lines().count(), 2, "nama bertab ditolak, tidak dobel");
        assert!(Rules::parse("").is_empty() && !again.is_empty());
    }

    #[test]
    fn calls_and_muted_apps_stay_with_windows() {
        assert!(!takes(Show::Full, Toast::Special));
        assert!(!takes(Show::Off, Toast::Plain));
        assert!(takes(Show::App, Toast::Reply) && takes(Show::Full, Toast::Buttons));
        assert_eq!([0, 1, 2, 9].map(Show::from_setting), [Show::Off, Show::App, Show::Full, Show::Full]);
    }

    #[test]
    fn a_flood_from_one_app_is_one_group() {
        let flood: Vec<Notice> = (0..20).map(|i| note(i, "wa", 100 + i as i64)).collect();
        let mut inbox = Inbox::default();
        assert_eq!(inbox.update(&flood, 0).len(), 20);
        let apps = inbox.apps();
        assert_eq!((apps.len(), apps[0].count, apps[0].last.len()), (1, 20, KEEP));
        assert_eq!(apps[0].last.last().map(|n| n.id), Some(19), "yang terbaru paling bawah");
        assert!(inbox.update(&flood, 0).is_empty(), "yang sudah dikenal tidak muncul lagi");
    }

    #[test]
    fn what_leaves_windows_leaves_the_panel() {
        let mut inbox = Inbox::default();
        inbox.update(&[note(1, "wa", 5), note(2, "surat", 9)], 0);
        assert_eq!(inbox.apps().iter().map(|g| g.source.as_str()).collect::<Vec<_>>(), ["surat", "wa"]);
        inbox.update(&[note(1, "wa", 5)], 0);
        assert_eq!(inbox.apps().len(), 1);
        assert_eq!(inbox.clear("wa"), [1]);
        assert!(inbox.apps().is_empty());
        assert!(inbox.update(&[note(1, "wa", 5)], 0).is_empty(), "yang dibersihkan tidak kembali");
    }

    #[test]
    fn what_came_before_abra_started_is_not_news() {
        let mut inbox = Inbox::default();
        assert!(inbox.update(&[note(1, "wa", 50)], 100).is_empty());
        assert!(inbox.apps().is_empty());
        assert_eq!(inbox.update(&[note(1, "wa", 50), note(2, "wa", 101)], 100).iter().map(|n| n.id).collect::<Vec<_>>(), [2]);
    }

    #[test]
    fn login_codes_are_found() {
        assert_eq!(code("Kode verifikasi kamu 482913.").as_deref(), Some("482913"));
        assert_eq!(code("Your code is 482 913").as_deref(), Some("482913"));
        assert_eq!(code("G-482913 is your Google verification code").as_deref(), Some("482913"));
        assert_eq!(code("OTP: 4821").as_deref(), Some("4821"));
        assert_eq!(code("Tu c\u{f3}digo es 55-1234. V\u{e1}lido 10 minutos").as_deref(), None);
        assert_eq!(code("Tu c\u{f3}digo es 551234. V\u{e1}lido 10 minutos").as_deref(), Some("551234"));
    }

    #[test]
    fn other_numbers_are_not_codes() {
        for text in ["Kode promo 202512, diskon 50%", "Transfer Rp 150000 berhasil", "Shopping 123456 selesai", "Kode bayar Rp 150000", "Kode baru di tahun 2026", "Kode 123456789012", "Rapat jam 1430", ""] {
            assert_eq!(code(text), None, "{text}");
        }
    }

    #[test]
    fn a_banner_nobody_can_show_goes_back_to_windows() {
        assert!(!gives_up(0, false));
        assert!(!gives_up(GIVE_UP_AFTER - 1, false));
        assert!(gives_up(GIVE_UP_AFTER, false));
        assert!(gives_up(u8::MAX, false));
        assert!(!gives_up(GIVE_UP_AFTER + 9, true));
        assert!(GIVE_UP_AFTER as u32 * POLL_MS <= 1000);
    }

    #[test]
    fn one_message_can_be_thrown_away_without_the_others() {
        let mut inbox = Inbox::default();
        inbox.update(&[note(5, "wa", 10), note(7, "surat", 30), note(9, "wa", 20)], 0);
        assert_eq!(inbox.all().iter().map(|n| n.id).collect::<Vec<_>>(), [7, 9, 5]);
        assert!(inbox.remove(7) && !inbox.remove(7));
        assert_eq!(inbox.all().iter().map(|n| n.id).collect::<Vec<_>>(), [9, 5]);
        assert!(inbox.update(&[note(5, "wa", 10), note(7, "surat", 30), note(9, "wa", 20)], 0).is_empty(), "yang dibuang tidak muncul lagi");
    }

    #[test]
    fn a_name_only_app_never_shows_its_text() {
        let n = note(1, "wa", 10);
        assert_eq!(face(&n, Show::App), Face { title: "WA".into(), body: None });
        assert_eq!(face(&n, Show::Full), Face { title: "Judul 1".into(), body: Some("Isi".into()) });
        assert_eq!(face(&Notice { title: String::new(), ..n.clone() }, Show::Full), Face { title: "WA".into(), body: Some("Isi".into()) });
        assert_eq!(face(&Notice { body: " ".into(), ..n }, Show::Full).body, None);
    }
}
