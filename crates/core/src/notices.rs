use crate::display::Area;
use crate::widgets::{Kind, CELL, GAP};

pub const WIDE: f32 = 2.0 * CELL + GAP;
pub const EDGE: f32 = 16.0;
pub const TOP: f32 = 16.0;
pub const RADIUS: f32 = 22.0;
pub const ICON: f32 = 32.0;
pub const ICON_X: f32 = 12.5;
pub const TEXT_X: f32 = 58.0;
pub const TEXT_END: f32 = 14.0;
pub const FIRST_LINE: f32 = 20.0;
pub const LINE: f32 = 16.2;
pub const BODY_LINES: usize = 4;
pub const DOT: f32 = 19.3;
const PAD: f32 = 23.8;
const CARD_GAP: f32 = 8.0;
const HEADING_ABOVE: f32 = 16.0;
const HEADING_BELOW: f32 = 8.3;
const WIDGETS_ABOVE: f32 = 16.8;
const PILL: (f32, f32) = (85.6, 23.4);
const PILL_ABOVE: f32 = 16.5;
const LESS: f32 = 96.0;
const PEEK: f32 = 7.0;
const PEEK_IN: f32 = 11.0;
const MAX_PEEKS: usize = 2;
const DOT_REACH: f32 = 14.0;

pub type Rect = (f32, f32, f32, f32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub id: u32,
    pub app: String,
    pub source: String,
    pub title: String,
    pub body: String,
    pub at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stack {
    pub source: String,
    pub items: Vec<usize>,
    pub fresh: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Row {
    Card { stack: usize, item: usize },
    Behind { stack: usize, depth: usize },
    Heading,
    Clear,
    Name(usize),
    Less(usize),
    Drop(usize),
    Widget(usize),
    Edit,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub row: Row,
    pub rect: Rect,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Column {
    pub rows: Vec<Placed>,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Age {
    Now,
    Minutes(i64),
    Hours(i64),
    Days(i64),
}

pub fn stacks(list: &[Notice], seen: i64) -> Vec<Stack> {
    let mut order: Vec<usize> = (0..list.len()).collect();
    order.sort_by_key(|i| list.get(*i).map(|n| (std::cmp::Reverse(n.at), std::cmp::Reverse(n.id))));
    let mut out: Vec<Stack> = Vec::new();
    for i in order {
        let Some(n) = list.get(i) else { continue };
        match out.iter_mut().find(|s| s.source == n.source) {
            Some(s) => s.items.push(i),
            None => out.push(Stack { source: n.source.clone(), items: vec![i], fresh: n.at > seen }),
        }
    }
    out.sort_by_key(|s| !s.fresh);
    out
}

pub fn pack(kinds: &[Kind]) -> Vec<(u32, u32)> {
    let mut rows = 0;
    let mut hole = None;
    kinds
        .iter()
        .map(|k| {
            if k.cells().0 == 1 {
                if let Some(at) = hole.take() {
                    return at;
                }
                hole = Some((1, rows));
            }
            rows += 1;
            (0, rows - 1)
        })
        .collect()
}

pub fn column(stacks: &[Stack], open: Option<&str>, lines: impl Fn(usize) -> usize, kinds: &[Kind]) -> Column {
    let mut rows = Vec::new();
    let mut y = 0.0;
    let old = stacks.iter().position(|s| !s.fresh);
    for (i, s) in stacks.iter().enumerate() {
        if old == Some(i) {
            y += if i > 0 { HEADING_ABOVE - CARD_GAP } else { 0.0 };
            rows.push(Placed { row: Row::Heading, rect: (0.0, y, WIDE, DOT) });
            rows.push(Placed { row: Row::Clear, rect: (WIDE - DOT, y, DOT, DOT) });
            y += DOT + HEADING_BELOW;
        }
        let spread = s.items.len() > 1 && open == Some(s.source.as_str());
        if spread {
            rows.push(Placed { row: Row::Name(i), rect: (0.0, y, WIDE, DOT) });
            rows.push(Placed { row: Row::Drop(i), rect: (WIDE - DOT, y, DOT, DOT) });
            rows.push(Placed { row: Row::Less(i), rect: (WIDE - DOT - 6.0 - LESS, y, LESS, DOT) });
            y += DOT + HEADING_BELOW;
        }
        for item in s.items.iter().take(if spread { usize::MAX } else { 1 }) {
            let h = PAD + LINE * (1 + lines(*item)) as f32;
            let peeks = if spread { 0 } else { (s.items.len() - 1).min(MAX_PEEKS) };
            for depth in (1..=peeks).rev() {
                let k = depth as f32;
                rows.push(Placed { row: Row::Behind { stack: i, depth }, rect: (PEEK_IN * k, y + PEEK * k, WIDE - 2.0 * PEEK_IN * k, h) });
            }
            rows.push(Placed { row: Row::Card { stack: i, item: *item }, rect: (0.0, y, WIDE, h) });
            y += h + PEEK * peeks as f32 + CARD_GAP;
        }
    }
    if !stacks.is_empty() {
        y += WIDGETS_ABOVE - CARD_GAP;
    }
    let top = y;
    for (i, (at, kind)) in pack(kinds).iter().zip(kinds).enumerate() {
        let (w, h) = crate::widgets::size_of(*kind, 1.0);
        let rect = (at.0 as f32 * (CELL + GAP), top + at.1 as f32 * (CELL + GAP), w, h);
        rows.push(Placed { row: Row::Widget(i), rect });
        y = y.max(rect.1 + h);
    }
    if !kinds.is_empty() {
        y += PILL_ABOVE;
    }
    rows.push(Placed { row: Row::Edit, rect: ((WIDE - PILL.0) / 2.0, y, PILL.0, PILL.1) });
    Column { rows, height: y + PILL.1 }
}

fn within(r: Rect, x: f32, y: f32) -> bool {
    x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
}

pub fn hit(c: &Column, x: f32, y: f32) -> Option<Row> {
    let at = |small: bool| {
        c.rows.iter().rev().find(|p| {
            let live = match p.row {
                Row::Clear | Row::Less(_) | Row::Drop(_) => small,
                Row::Heading | Row::Name(_) => false,
                _ => !small,
            };
            live && within(p.rect, x, y)
        })
    };
    at(true).or_else(|| at(false)).map(|p| p.row)
}

pub fn on_dot(card: Rect, x: f32, y: f32) -> bool {
    let (dx, dy) = (x - card.0 - 4.0, y - card.1 - 4.0);
    dx * dx + dy * dy <= DOT_REACH * DOT_REACH
}

pub fn scroll(at: f32, by: f32, height: f32, room: f32) -> f32 {
    (at + by).clamp(0.0, (height - room).max(0.0))
}

pub fn age(at: i64, now: i64) -> Age {
    match (now - at).max(0) {
        s if s < 60 => Age::Now,
        s if s < 3600 => Age::Minutes(s / 60),
        s if s < 86_400 => Age::Hours(s / 3600),
        s => Age::Days(s / 86_400),
    }
}

pub fn wording(app: &str, texts: &[String]) -> (String, String) {
    let clean = |t: &String| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let title = texts.first().map(clean).filter(|t| !t.is_empty()).unwrap_or_else(|| app.to_string());
    let body: Vec<String> = texts.iter().skip(1).map(clean).filter(|t| !t.is_empty()).collect();
    (title, body.join(" "))
}

pub fn banner_spot(at: (i32, i32, i32, i32), area: Area, bar: i32) -> Option<(i32, i32)> {
    let to = (area.x + area.w - at.2, bar);
    (at.3 > 0 && (at.0, at.1) != to).then_some(to)
}

pub fn banner_away(at: (i32, i32, i32, i32), top: i32) -> Option<(i32, i32)> {
    (at.1 + at.3 > top).then_some((at.0, top - at.3 - 100))
}

pub fn rests_like_banner(cloaked: bool, w: i32, h: i32) -> bool {
    cloaked && w >= 200 && h == 0
}

pub fn to_text(list: &[Kind]) -> String {
    list.iter().map(|k| k.key()).collect::<Vec<_>>().join("\n")
}

pub fn from_text(text: &str) -> Vec<Kind> {
    text.lines().filter_map(Kind::parse).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: u32, source: &str, at: i64) -> Notice {
        Notice { id, app: source.to_uppercase(), source: source.into(), title: format!("Judul {id}"), body: "Isi".into(), at }
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.6
    }

    fn find(c: &Column, row: Row) -> Rect {
        c.rows.iter().find(|p| p.row == row).map(|p| p.rect).unwrap_or_else(|| panic!("{row:?}"))
    }

    #[test]
    fn stacks_group_by_app_with_the_newest_first() {
        let list = [note(1, "surat", 10), note(2, "obrolan", 30), note(3, "surat", 40), note(4, "berita", 20)];
        let s = stacks(&list, 100);
        assert_eq!(s.iter().map(|s| s.items.clone()).collect::<Vec<_>>(), [vec![2, 0], vec![1], vec![3]]);
        assert!(s.iter().all(|s| !s.fresh));
    }

    #[test]
    fn stacks_that_arrived_since_the_last_look_come_first() {
        let list = [note(1, "surat", 10), note(2, "obrolan", 30)];
        let s = stacks(&list, 20);
        assert_eq!(s.iter().map(|s| s.fresh).collect::<Vec<_>>(), [true, false]);
    }

    #[test]
    fn the_column_matches_the_tahoe_picture() {
        let list = [note(1, "disk", 50), note(2, "surat", 10)];
        let s = stacks(&list, 20);
        let c = column(&s, None, |i| if i == 0 { 2 } else { 1 }, &[Kind::WorldClock, Kind::WorldClock]);
        let first = find(&c, Row::Card { stack: 0, item: 0 });
        assert!(near(first.1, 0.0) && near(first.3, 72.3) && near(first.2, 344.0));
        assert!(near(find(&c, Row::Heading).1 + find(&c, Row::Heading).3 / 2.0, 97.8));
        let second = find(&c, Row::Card { stack: 1, item: 1 });
        assert!(near(second.1, 115.9) && near(second.3, 56.3), "{second:?}");
        let a = find(&c, Row::Widget(0));
        assert!(near(a.1, 189.0) && near(a.3, 164.0) && near(a.2, 344.0), "{a:?}");
        let b = find(&c, Row::Widget(1));
        assert!(near(b.1, 369.0));
        let pill = find(&c, Row::Edit);
        assert!(near(pill.1, 549.5) && near(pill.3, 23.5), "{pill:?}");
        assert!(near(pill.0 + pill.2 / 2.0, 172.0));
    }

    #[test]
    fn nothing_old_means_no_heading() {
        let c = column(&stacks(&[note(1, "a", 50)], 20), None, |_| 1, &[]);
        assert!(c.rows.iter().all(|p| p.row != Row::Heading));
        let c = column(&[], None, |_| 1, &[Kind::Clock]);
        assert_eq!(c.rows.iter().map(|p| p.row).collect::<Vec<_>>(), [Row::Widget(0), Row::Edit]);
        assert!(near(c.rows[0].rect.1, 0.0));
    }

    #[test]
    fn a_closed_stack_shows_one_card_and_the_edges_behind_it() {
        let list = [note(1, "a", 1), note(2, "a", 2), note(3, "a", 3), note(4, "a", 4)];
        let s = stacks(&list, 10);
        let c = column(&s, None, |_| 1, &[]);
        let cards = c.rows.iter().filter(|p| matches!(p.row, Row::Card { .. })).count();
        assert_eq!(cards, 1);
        let behind: Vec<Rect> = c.rows.iter().filter(|p| matches!(p.row, Row::Behind { .. })).map(|p| p.rect).collect();
        assert_eq!(behind.len(), 2);
        let front = find(&c, Row::Card { stack: 0, item: 3 });
        assert!(behind.iter().all(|r| r.0 > front.0 && r.2 < front.2 && r.1 + r.3 > front.1 + front.3));
        let pair = column(&stacks(&list[..2], 10), None, |_| 1, &[]);
        assert_eq!(pair.rows.iter().filter(|p| matches!(p.row, Row::Behind { .. })).count(), 1);
    }

    #[test]
    fn an_open_stack_lists_every_card_under_its_app_name() {
        let list = [note(1, "a", 1), note(2, "a", 2), note(3, "b", 3)];
        let s = stacks(&list, 10);
        let c = column(&s, Some("a"), |_| 1, &[]);
        assert_eq!(c.rows.iter().filter(|p| matches!(p.row, Row::Card { stack: 1, .. })).count(), 2);
        assert!(c.rows.iter().any(|p| p.row == Row::Name(1)));
        assert!(c.rows.iter().any(|p| p.row == Row::Less(1)));
        assert!(c.rows.iter().all(|p| !matches!(p.row, Row::Behind { .. })));
        let alone = column(&s, Some("b"), |_| 1, &[]);
        assert!(alone.rows.iter().all(|p| !matches!(p.row, Row::Name(_))));
    }

    #[test]
    fn small_widgets_share_a_row_and_fill_holes() {
        let spots = pack(&[Kind::Clock, Kind::WorldClock, Kind::Calendar, Kind::Month]);
        assert_eq!(spots, [(0, 0), (0, 1), (1, 0), (0, 2)]);
        assert_eq!(pack(&[]), []);
    }

    #[test]
    fn rows_never_overlap() {
        let list: Vec<Notice> = (0..9).map(|i| note(i, ["a", "b", "c"][i as usize % 3], i as i64)).collect();
        for open in [None, Some("a"), Some("c")] {
            let c = column(&stacks(&list, 5), open, |i| 1 + i % 4, &[Kind::Clock, Kind::WorldClock]);
            let solid: Vec<Rect> = c.rows.iter().filter(|p| !matches!(p.row, Row::Behind { .. } | Row::Clear | Row::Name(_))).map(|p| p.rect).collect();
            for (i, a) in solid.iter().enumerate() {
                for b in &solid[i + 1..] {
                    let apart = a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1;
                    assert!(apart, "{a:?} {b:?}");
                }
            }
            assert!(solid.iter().all(|r| r.1 + r.3 <= c.height + 0.01));
        }
    }

    #[test]
    fn a_point_finds_the_topmost_row() {
        let c = column(&stacks(&[note(1, "a", 1)], 10), None, |_| 1, &[Kind::WorldClock]);
        let clear = find(&c, Row::Clear);
        assert_eq!(hit(&c, clear.0 + 5.0, clear.1 + 5.0), Some(Row::Clear));
        let card = find(&c, Row::Card { stack: 0, item: 0 });
        assert_eq!(hit(&c, 20.0, card.1 + 10.0), Some(Row::Card { stack: 0, item: 0 }));
        assert_eq!(hit(&c, 20.0, card.1 + card.3 + 4.0), None);
        assert_eq!(hit(&c, -4.0, card.1 + 10.0), None);
    }

    #[test]
    fn the_close_dot_sits_on_the_corner_of_its_card() {
        let card = (0.0, 100.0, 344.0, 56.0);
        assert!(on_dot(card, 2.0, 102.0));
        assert!(!on_dot(card, 30.0, 102.0));
        assert!(!on_dot(card, 2.0, 130.0));
    }

    #[test]
    fn scrolling_stops_at_both_ends() {
        assert_eq!(scroll(0.0, -40.0, 900.0, 600.0), 0.0);
        assert_eq!(scroll(280.0, 60.0, 900.0, 600.0), 300.0);
        assert_eq!(scroll(20.0, 60.0, 500.0, 600.0), 0.0);
    }

    #[test]
    fn ages_read_like_the_mac() {
        assert_eq!(age(1000, 1000), Age::Now);
        assert_eq!(age(1000, 1059), Age::Now);
        assert_eq!(age(1000, 1060), Age::Minutes(1));
        assert_eq!(age(1000, 1000 + 3599), Age::Minutes(59));
        assert_eq!(age(1000, 1000 + 7200), Age::Hours(2));
        assert_eq!(age(1000, 1000 + 86_400), Age::Days(1));
        assert_eq!(age(5000, 1000), Age::Now);
    }

    #[test]
    fn toast_texts_become_a_title_and_a_body() {
        let t = |v: &[&str]| wording("Surat", &v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(t(&["Halo", "baris\nsatu", "  baris dua "]), ("Halo".into(), "baris satu baris dua".into()));
        assert_eq!(t(&["", "cuma isi"]), ("Surat".into(), "cuma isi".into()));
        assert_eq!(t(&["cuma judul"]), ("cuma judul".into(), String::new()));
        assert_eq!(t(&[]), ("Surat".into(), String::new()));
    }

    #[test]
    fn a_windows_banner_moves_under_the_menu_bar() {
        let area = Area { x: 0, y: 0, w: 1920, h: 1080 };
        assert_eq!(banner_spot((1524, 880, 396, 152), area, 30), Some((1524, 30)));
        assert_eq!(banner_spot((1524, 30, 396, 152), area, 30), None);
        assert_eq!(banner_spot((1524, 1032, 396, 0), area, 30), None);
        let left = Area { x: -1920, y: 0, w: 1920, h: 1080 };
        assert_eq!(banner_spot((-396, 700, 396, 300), left, 30), Some((-396, 30)));
    }

    #[test]
    fn the_resting_banner_window_is_a_flat_line() {
        assert!(rests_like_banner(true, 396, 0));
        assert!(!rests_like_banner(true, 1, 1));
        assert!(!rests_like_banner(false, 396, 0));
        assert!(!rests_like_banner(true, 396, 900));
    }

    #[test]
    fn the_widget_list_survives_a_round_trip() {
        let list = [Kind::Calendar, Kind::WorldClock];
        assert_eq!(from_text(&to_text(&list)), list);
        assert_eq!(from_text("clock\nngawur\n\nmonth"), [Kind::Clock, Kind::Month]);
    }

    #[test]
    fn a_hidden_banner_rests_above_every_monitor() {
        assert_eq!(banner_away((1524, 880, 396, 152), -1080), Some((1524, -1332)));
        assert_eq!(banner_away((1524, -1332, 396, 152), -1080), None);
        assert_eq!(banner_away((1524, 880, 396, 0), 0), Some((1524, -100)));
    }
}
