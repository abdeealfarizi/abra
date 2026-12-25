use super::columns::{self, Panes};
use super::frame::{Frame, Shape, Spot, Tool};
use super::gallery::Strip;
use super::icons::Icons;
use super::list::{self, Lines, Widths};
use super::order::{find, natural, sort, Key, Order};
use super::pick::Pick;
use super::rename::{check, copy_name, free_name, stem_len, Flaw};
use super::side;
use super::trail::{crumbs, parent, Trail};
use super::words::{middle, shares, wrap};
use super::*;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

fn file(name: &str, size: u64, changed: i64) -> Entry {
    Entry { name: name.into(), path: format!("C:\\x\\{name}"), size, changed, ..Entry::default() }
}

fn dir(name: &str, changed: i64) -> Entry {
    Entry { dir: true, ..file(name, 0, changed) }
}

fn names(all: &[Entry]) -> Vec<&str> {
    all.iter().map(|e| e.name.as_str()).collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.1
}

fn mono(s: &str) -> f32 {
    s.chars().count() as f32 * 6.0
}

#[test]
fn names_are_ordered_like_a_person_reads_them() {
    assert_eq!(natural("foto 2.jpg", "Foto 10.jpg"), Ordering::Less);
    assert_eq!(natural("a", "B"), Ordering::Less);
    assert_eq!(natural("bab 007", "bab 7"), Ordering::Less);
    assert_eq!(natural("file99999999999999999999999", "file100000000000000000000000"), Ordering::Less);
    assert_ne!(natural("Same", "same"), Ordering::Equal);
}

#[test]
fn folders_mix_with_files_like_on_a_mac() {
    let mut all = [file("zebra.txt", 1, 1), dir("map", 2), file("apel.txt", 3, 3)];
    sort(&mut all, Order::default());
    assert_eq!(names(&all), ["apel.txt", "map", "zebra.txt"]);
}

#[test]
fn a_new_column_starts_in_its_usual_direction_and_flips_on_the_second_click() {
    let by_date = Order::default().chosen(Key::Changed);
    assert!(by_date.down);
    assert!(!by_date.chosen(Key::Changed).down);
    assert!(!by_date.chosen(Key::Name).down);
    let mut all = [file("a", 5, 10), dir("map", 30), file("b", 50, 20)];
    sort(&mut all, by_date);
    assert_eq!(names(&all), ["map", "b", "a"]);
    sort(&mut all, Order::default().chosen(Key::Size));
    assert_eq!(names(&all), ["b", "a", "map"]);
}

#[test]
fn typing_letters_jumps_to_the_closest_name() {
    let all = [file("apel", 0, 0), file("Jeruk", 0, 0), file("mangga", 0, 0)];
    let list: Vec<&Entry> = all.iter().collect();
    assert_eq!(find(&list, "je"), Some(1));
    assert_eq!(find(&list, "k"), Some(2));
    assert_eq!(find(&list, "zz"), Some(2));
    assert_eq!(find(&[], "a"), None);
}

#[test]
fn back_and_forward_forget_the_future_after_a_new_step() {
    let mut t = Trail::new("C:\\a");
    t.go("C:\\b");
    t.go("C:\\b");
    t.go("C:\\c");
    assert!(t.back() && t.back() && !t.back());
    assert_eq!(t.here(), "C:\\a");
    assert!(t.forward());
    t.go("C:\\d");
    assert!(!t.can_forward() && t.can_back());
    assert_eq!(t.here(), "C:\\d");
}

#[test]
fn every_folder_knows_the_one_above_it() {
    assert_eq!(parent("C:\\a\\b").as_deref(), Some("C:\\a"));
    assert_eq!(parent("C:\\a").as_deref(), Some("C:\\"));
    assert_eq!(parent("C:\\").as_deref(), Some(COMPUTER));
    assert_eq!(parent("\\\\srv\\share\\x").as_deref(), Some("\\\\srv\\share"));
    assert_eq!(parent("\\\\srv\\share"), None);
    assert_eq!(parent(COMPUTER), None);
    assert_eq!(parent(TRASH), None);
    let all = crumbs("C:\\a\\b");
    assert_eq!(all, [("C:".to_string(), "C:\\".to_string()), ("a".into(), "C:\\a".into()), ("b".into(), "C:\\a\\b".into())]);
}

#[test]
fn clicks_pick_like_finder() {
    let mut p = Pick::default();
    p.click(3);
    p.extend(6);
    assert_eq!(p.items(), [3, 4, 5, 6]);
    p.extend(1);
    assert_eq!(p.items(), [1, 2, 3]);
    p.toggle(2);
    assert_eq!(p.items(), [1, 3]);
    p.toggle(9);
    assert_eq!((p.items(), p.lead()), (vec![1, 3, 9], Some(9)));
    p.all(3);
    assert_eq!(p.items(), [0, 1, 2]);
    p.clear();
    assert!(p.is_empty() && p.lead().is_none());
}

#[test]
fn a_drag_box_adds_to_what_was_picked_before() {
    let mut p = Pick::default();
    p.click(1);
    let before = p.clone();
    p.band(&before, &[2, 3], false);
    assert_eq!(p.items(), [2, 3]);
    p.band(&before, &[1, 2], true);
    assert_eq!(p.items(), [2]);
}

#[test]
fn a_refresh_keeps_the_same_files_picked() {
    let mut p = Pick::default();
    p.click(0);
    p.toggle(2);
    p.remap(|i| [Some(1), None, None][i]);
    assert_eq!((p.items(), p.lead()), (vec![1], Some(1)));
}

#[test]
fn renaming_keeps_the_ending_out_of_the_way() {
    assert_eq!(stem_len("laporan akhir.pdf", false), 13);
    assert_eq!(stem_len("foto.v2", true), 7);
    assert_eq!(stem_len(".gitignore", false), 10);
    assert_eq!(stem_len("\u{1F600}a.png", false), 2);
}

#[test]
fn names_windows_refuses_are_caught_before_saving() {
    assert_eq!(check("catatan 1.txt"), Ok(()));
    assert_eq!(check("  "), Err(Flaw::Empty));
    for bad in ["a/b", "a\\b", "a:b", "a*", "a?", "a\"", "a<", "a>", "a|", "a\u{7}"] {
        assert_eq!(check(bad), Err(Flaw::Letter), "{bad}");
    }
    assert_eq!(check("akhir."), Err(Flaw::Ending));
    assert_eq!(check("akhir "), Err(Flaw::Ending));
    assert_eq!(check("con.txt"), Err(Flaw::Reserved));
    assert_eq!(check("COM7"), Err(Flaw::Reserved));
    assert_eq!(check("console"), Ok(()));
    assert_eq!(check(&"x".repeat(256)), Err(Flaw::Long));
}

#[test]
fn new_folders_and_copies_get_a_free_name() {
    let taken = |n: &str| ["folder baru", "folder baru 2", "a salinan.txt", "map salinan"].contains(&n);
    assert_eq!(free_name("folder baru", &taken), "folder baru 3");
    assert_eq!(free_name("lain", &taken), "lain");
    assert_eq!(copy_name("a.txt", false, "salinan", &taken), "a salinan 2.txt");
    assert_eq!(copy_name("map", true, "salinan", &taken), "map salinan 2");
    assert_eq!(copy_name("b salinan.txt", false, "salinan", &taken), "b salinan 2.txt");
}

#[test]
fn the_toolbar_sits_where_the_tahoe_photo_has_it() {
    let f = Frame::lay(977.0, 633.0, &Shape { side: Some(169.0), title: 84.0, ..Shape::default() });
    let s = f.side.unwrap();
    assert_eq!((s.x, s.y, s.w, s.h), (8.0, 8.0, 169.0, 617.0));
    assert!(near(f.nav.x, 185.0) && near(f.nav.w, 73.0) && near(f.nav.h, 36.0) && near(f.nav.y, 8.0));
    assert!(near(f.title.x, 270.5));
    let (v, g, m) = (f.views.unwrap(), f.group.unwrap(), f.more.unwrap());
    assert!(near(v.x, 575.0) && near(v.w, 148.0));
    assert!(near(g.x, 739.0) && near(g.w, 47.0));
    assert!(near(m.x, 804.0) && near(m.w, 110.0));
    assert!(near(f.search.cx(), 950.5) && near(f.search.right(), 969.0));
    for (i, x) in [595.0, 630.7, 668.2, 703.6].into_iter().enumerate() {
        assert!((f.segment(i).unwrap().cx() - x).abs() < 1.6, "{i}");
    }
    assert_eq!((f.body.x, f.body.y, f.body.right(), f.body.bottom()), (177.0, 0.0, 977.0, 633.0));
}

#[test]
fn a_wide_window_shows_the_search_field_and_a_narrow_one_drops_tools() {
    let wide = Frame::lay(1371.0, 800.0, &Shape { side: Some(210.0), title: 200.0, ..Shape::default() });
    assert!(wide.field && wide.search.w > 150.0);
    let small = Frame::lay(977.0, 633.0, &Shape { side: Some(169.0), title: 84.0, ..Shape::default() });
    assert!(!small.field);
    let asked = Frame::lay(977.0, 633.0, &Shape { side: Some(169.0), title: 84.0, searching: true, ..Shape::default() });
    assert!(asked.field);
    let tiny = Frame::lay(480.0, 300.0, &Shape { side: Some(169.0), title: 84.0, ..Shape::default() });
    assert!(tiny.group.is_none() && tiny.title.w >= 40.0);
    assert!(tiny.search.right() <= 480.0);
}

#[test]
fn bars_at_the_bottom_shorten_the_content() {
    let f = Frame::lay(977.0, 633.0, &Shape { side: None, title: 84.0, path: true, status: true, ..Shape::default() });
    assert!(near(f.path.unwrap().y, 578.0) && near(f.status.unwrap().y, 606.0));
    assert_eq!((f.body.x, f.body.bottom()), (0.0, 578.0));
    assert!(near(f.nav.x, 96.0));
}

#[test]
fn every_part_of_the_window_answers_the_mouse() {
    let f = Frame::lay(977.0, 633.0, &Shape { side: Some(169.0), title: 84.0, ..Shape::default() });
    assert_eq!(f.spot(26.0, 26.5), Spot::Light(0));
    assert_eq!(f.spot(72.0, 26.0), Spot::Light(2));
    assert_eq!(f.spot(203.0, 26.0), Spot::Tool(Tool::Back));
    assert_eq!(f.spot(240.0, 26.0), Spot::Tool(Tool::Forward));
    assert_eq!(f.spot(668.0, 26.0), Spot::Tool(Tool::View(View::Columns)));
    assert_eq!(f.spot(760.0, 26.0), Spot::Tool(Tool::Group));
    assert_eq!(f.spot(822.0, 26.0), Spot::Tool(Tool::Share));
    assert_eq!(f.spot(896.0, 26.0), Spot::Tool(Tool::More));
    assert_eq!(f.spot(950.0, 26.0), Spot::Tool(Tool::Search));
    assert_eq!(f.spot(400.0, 26.0), Spot::Drag);
    assert_eq!(f.spot(100.0, 20.0), Spot::Drag);
    assert_eq!(f.spot(100.0, 200.0), Spot::Side);
    assert_eq!(f.spot(400.0, 200.0), Spot::Body);
    assert_eq!(f.spot(-5.0, 200.0), Spot::Nowhere);
}

#[test]
fn icons_follow_the_tahoe_grid() {
    let g = Icons::lay(800.0, 5);
    assert_eq!(g.cols, 7);
    let c = g.icon(0);
    assert!(near(c.cx(), 64.5) && near(g.icon(1).cx() - c.cx(), 112.0));
    assert_eq!((c.w, c.h), (64.0, 64.0));
    assert!(near(g.label(0).1 - c.cy(), 46.7));
    assert_eq!(g.hit(c.cx(), c.cy()), Some(0));
    assert_eq!(g.hit(c.cx() + 56.0, c.cy()), None);
    assert_eq!(g.hit(g.icon(4).cx(), c.cy()), Some(4));
    assert_eq!(g.hit(g.icon(5).cx(), c.cy()), None);
}

#[test]
fn a_huge_folder_only_draws_what_is_on_screen() {
    let g = Icons::lay(800.0, 50_000);
    let seen = g.seen(200_000.0, 633.0);
    assert!(seen.len() <= 60 && !seen.is_empty(), "{}", seen.len());
    assert!(seen.end <= 50_000);
    assert_eq!(Icons::lay(800.0, 0).seen(0.0, 633.0), 0..0);
    let l = Lines { n: 50_000 };
    let seen = l.seen(100_000.0, 633.0);
    assert!(seen.len() <= 40 && seen.contains(&5000), "{seen:?}");
}

#[test]
fn a_drag_box_catches_only_the_icons_it_touches() {
    let g = Icons::lay(800.0, 9);
    let (a, b) = (g.icon(0), g.icon(1));
    let hit = g.caught(Area::between((a.x - 4.0, a.y), (b.x + 4.0, a.y + 4.0)));
    assert_eq!(hit, [0, 1]);
    assert_eq!(g.caught(Area::between((a.x - 6.0, 0.0), (a.x - 8.0, 900.0))), Vec::<usize>::new());
}

#[test]
fn arrows_walk_the_icons_without_falling_off() {
    let g = Icons::lay(800.0, 9);
    assert_eq!(g.step(0, 1, 0), 1);
    assert_eq!(g.step(0, -1, 0), 0);
    assert_eq!(g.step(1, 0, 1), 8);
    assert_eq!(g.step(5, 0, 1), 8);
    assert_eq!(g.step(8, 0, 1), 8);
    assert_eq!(g.step(8, 0, -1), 1);
}

#[test]
fn list_rows_are_twenty_points_and_start_below_the_header() {
    let l = Lines { n: 5 };
    assert!(near(l.row(0).cy(), 94.2) && near(l.row(1).cy(), 114.2));
    assert_eq!(l.hit(l.row(3).cy()), Some(3));
    assert_eq!(l.hit(l.row(4).bottom() + 1.0), None);
    assert_eq!(l.hit(60.0), None);
}

#[test]
fn list_columns_match_the_photo_and_drop_when_narrow() {
    let c = Widths::default().lay(744.0);
    assert!(near(c.date.unwrap(), 338.5) && near(c.size.unwrap(), 518.5) && near(c.kind.unwrap(), 615.5));
    let slim = Widths::default().lay(380.0);
    assert!(slim.kind.is_none() && slim.name >= 150.0);
    assert_eq!(list::header_at(&c, 100.0), Key::Name);
    assert_eq!(list::header_at(&c, 400.0), Key::Changed);
    assert_eq!(list::header_at(&c, 560.0), Key::Size);
    assert_eq!(list::header_at(&c, 700.0), Key::Kind);
}

#[test]
fn opened_folders_show_their_files_right_below() {
    let root = "C:\\r";
    let sub = Entry { path: "C:\\r\\map".into(), ..dir("map", 0) };
    let kids = HashMap::from([
        (root.to_string(), vec![file("a", 0, 0), sub.clone(), file("z", 0, 0)]),
        (sub.path.clone(), vec![file("isi 10", 0, 0), file("isi 2", 0, 0)]),
    ]);
    let open = HashSet::from([sub.path.clone()]);
    let out = list::flatten(root, &kids, &open, Order::default());
    let seen: Vec<(&str, u8, bool)> = out.iter().map(|l| (l.entry.name.as_str(), l.depth, l.open)).collect();
    assert_eq!(seen, [("a", 0, false), ("map", 0, true), ("isi 2", 1, false), ("isi 10", 1, false), ("z", 0, false)]);
    let looped = HashMap::from([(root.to_string(), vec![Entry { path: root.into(), ..dir("r", 0) }])]);
    assert_eq!(list::flatten(root, &looped, &HashSet::from([root.to_string()]), Order::default()).len(), 1);
}

#[test]
fn columns_sit_side_by_side_and_scroll_to_the_newest() {
    let p = Panes { n: 5, w: 800.0 };
    assert_eq!(p.left(2, 0.0), 2.0 * columns::WIDTH);
    assert_eq!(p.most(), 5.0 * columns::WIDTH - 800.0);
    assert_eq!(p.reveal(4, 0.0), p.most());
    assert_eq!(p.reveal(0, p.most()), 0.0);
    assert_eq!(p.hit(10.0, 0.0), Some(0));
    assert_eq!(p.hit(790.0, p.most()), Some(4));
    assert_eq!(Panes { n: 2, w: 800.0 }.most(), 0.0);
    assert!(near(columns::row(0).cy(), 68.6) && near(columns::row(1).cy(), 90.6));
    assert_eq!(columns::hit(columns::row(7).cy(), 8), Some(7));
    assert_eq!(columns::hit(columns::row(8).cy(), 8), None);
}

#[test]
fn the_gallery_strip_keeps_the_chosen_photo_in_view() {
    let s = Strip { n: 40, w: 560.0, h: 610.0 };
    assert!(near(s.thumb(0, 0.0).cx(), 50.0) && near(s.thumb(1, 0.0).cx() - 50.0, 95.5));
    assert!(near(s.thumb(0, 0.0).cy(), 546.0));
    let at = s.reveal(30, 0.0);
    let t = s.thumb(30, at);
    assert!(t.x >= 0.0 && t.right() <= 560.0);
    assert_eq!(s.hit(t.cx(), t.cy(), at), Some(30));
    assert_eq!(s.hit(t.cx(), 100.0, at), None);
    assert_eq!(Strip { n: 1, w: 560.0, h: 610.0 }.reveal(0, 90.0), 0.0);
}

#[test]
fn the_sidebar_has_the_tahoe_rhythm() {
    let y = side::centers(&[false, false, true, false, false, true, false]);
    for (got, want) in y.iter().zip([68.6, 100.7, 140.0, 164.6, 196.6, 236.0, 260.4]) {
        assert!((got - want).abs() < 0.8, "{got} {want}");
    }
    let heads = [false, false, true, false];
    assert_eq!(side::hit(&heads, 0.0, 164.0), Some(3));
    assert_eq!(side::hit(&heads, 0.0, 140.0), None);
    assert_eq!(side::hit(&heads, 32.0, 68.6), Some(1));
    assert_eq!(side::hit(&heads, 32.0, 30.0), None);
}

#[test]
fn long_names_keep_their_ending() {
    assert_eq!(middle("pendek.txt", &mono, 90.0), "pendek.txt");
    let cut = middle("nama berkas yang sangat panjang sekali.pdf", &mono, 90.0);
    assert!(mono(&cut) <= 90.0 && cut.contains('\u{2026}') && cut.ends_with(".pdf"), "{cut}");
    assert_eq!(middle("abc", &mono, 2.0), "\u{2026}");
}

#[test]
fn icon_labels_wrap_to_two_lines() {
    assert_eq!(wrap("Aqua and Bondi.pdf", &mono, 72.0), ["Aqua and", "Bondi.pdf"]);
    assert_eq!(wrap("Aqua_and_Bondi-preview.ibooks", &mono, 100.0), ["Aqua_and_Bondi-", "preview.ibooks"]);
    let long = wrap("tanpaspasisamasekalidisinijuga.txt", &mono, 60.0);
    assert!(long.len() == 2 && long.iter().all(|l| mono(l) <= 60.0) && long[1].ends_with("txt"), "{long:?}");
    assert_eq!(wrap("satu", &mono, 60.0), ["satu"]);
    assert_eq!(wrap("\u{1F600}\u{1F600}\u{1F600}", &mono, 6.0).len(), 2);
}

#[test]
fn a_long_path_keeps_its_last_name_and_its_short_names_whole() {
    assert_eq!(shares(&[10.0, 20.0, 30.0], 100.0), vec![10.0, 20.0, 30.0]);
    assert_eq!(shares(&[10.0, 80.0, 90.0, 40.0], 110.0), vec![10.0, 30.0, 30.0, 40.0]);
    assert_eq!(shares(&[50.0, 200.0], 120.0), vec![0.0, 120.0]);
    assert!(shares(&[], 50.0).is_empty());
}

#[test]
fn the_name_field_hugs_its_text_but_stays_in_the_label() {
    use super::rename::{hug, slide, FIELD_PAD};
    assert_eq!(hug(40.0, 104.0), 40.0 + 2.0 * FIELD_PAD + 2.0);
    assert_eq!(hug(300.0, 104.0), 104.0);
    assert_eq!(hug(0.0, 104.0), 24.0);
    assert_eq!(hug(0.0, 10.0), 10.0);
    assert_eq!(slide(30.0, 96.0), 0.0);
    assert_eq!(slide(120.0, 96.0), 26.0);
}

#[test]
fn the_scope_bar_pushes_the_items_down_and_answers_the_mouse() {
    let shape = Shape { side: Some(169.0), title: 84.0, searching: true, path: true, ..Shape::default() };
    let calm = Frame::lay(977.0, 633.0, &shape);
    assert_eq!((calm.scope, calm.body.y), (None, 0.0));
    let f = Frame::lay(977.0, 633.0, &Shape { scope: true, ..shape });
    let bar = f.scope.expect("ada bar cakupan");
    assert_eq!((bar.x, bar.y, bar.right(), bar.h), (177.0, 52.0, 977.0, 28.0));
    assert_eq!((f.body.x, f.body.y, f.body.bottom()), (177.0, 28.0, calm.body.bottom()));
    assert_eq!(f.path, calm.path);
    assert_eq!(f.spot(300.0, 60.0), Spot::Scope);
    assert_eq!(f.spot(300.0, 81.0), Spot::Body);
    assert_eq!(f.spot(60.0, 60.0), Spot::Side);
    assert_eq!(calm.spot(300.0, 60.0), Spot::Body);
}

#[test]
fn search_scopes_offer_the_folder_only_when_there_is_one() {
    use super::scope::{choices, Scope};
    assert_eq!(Scope::default(), Scope::Everywhere);
    assert_eq!(choices("C:\\Kerja"), [Scope::Everywhere, Scope::Here]);
    for place in [super::RECENTS, super::APPS, super::TRASH, super::COMPUTER, super::NETWORK] {
        assert_eq!(choices(place), [Scope::Everywhere], "{place}");
    }
}

#[test]
fn scope_buttons_line_up_and_the_long_folder_name_gives_way() {
    use super::scope::{hit, lay, HEIGHT, LABEL_X};
    let all = lay(26.0, &[34.0, 52.0], 800.0);
    assert_eq!(all.len(), 2);
    assert!(all[0].x > LABEL_X + 26.0 && all[1].x > all[0].right());
    assert!(all.iter().all(|a| a.y >= 0.0 && a.bottom() <= HEIGHT && (a.cy() - HEIGHT / 2.0).abs() < 0.01));
    assert!(all[0].w > 34.0 && all[1].w > 52.0);
    assert_eq!(hit(&all, all[1].cx(), HEIGHT / 2.0), Some(1));
    assert_eq!(hit(&all, all[1].right() + 5.0, HEIGHT / 2.0), None);
    let tight = lay(26.0, &[34.0, 900.0], 300.0);
    assert_eq!(tight[0], all[0]);
    assert!(tight[1].right() <= 300.0 && tight[1].w > 100.0);
    assert!(lay(26.0, &[34.0, 900.0], 60.0).iter().all(|a| a.w >= 0.0));
    assert_eq!(hit(&[], 5.0, 5.0), None);
}

#[test]
fn a_place_knows_which_drive_it_sits_on() {
    use super::trail::within;
    for (root, place, on) in [("E:\\", "E:\\", true), ("E:\\", "e:\\Foto\\2026", true), ("E:\\", "E:", true), ("E:\\", "C:\\E:\\", false), ("E:\\Foto", "E:\\Fotokopi", false), ("E:\\", super::RECENTS, false), ("", "C:\\", false)] {
        assert_eq!(within(root, place), on, "{root} {place}");
    }
}

#[test]
fn the_eject_button_sits_at_the_end_of_its_row() {
    use super::side::{eject_x, on_eject, PICK_INSET};
    let w = 169.0;
    assert!(eject_x(w) < w - PICK_INSET && eject_x(w) > w - 40.0);
    assert!(on_eject(w, eject_x(w)) && on_eject(w, eject_x(w) + 8.0));
    assert!(!on_eject(w, 60.0) && !on_eject(w, eject_x(w) - 14.0));
}

#[test]
fn the_round_corner_can_be_grabbed_where_it_is_seen() {
    use super::frame::{pull, LIGHT, LIGHT_AT, RADIUS};
    let (w, h) = (977.0, 633.0);
    let seen = RADIUS * (1.0 - std::f32::consts::FRAC_1_SQRT_2) + 1.0;
    for (x, y, want) in [(w - seen, h - seen, (1, 1)), (seen, h - seen, (-1, 1)), (w - seen, seen, (1, -1)), (seen, seen, (-1, -1))] {
        assert_eq!(pull((w, h), x, y), Some(want), "{x} {y}");
    }
    assert_eq!(pull((w, h), w - 2.0, 300.0), Some((1, 0)));
    assert_eq!(pull((w, h), 2.0, 300.0), Some((-1, 0)));
    assert_eq!(pull((w, h), 400.0, 1.0), Some((0, -1)));
    assert_eq!(pull((w, h), 400.0, h - 2.0), Some((0, 1)));
    assert_eq!(pull((w, h), 400.0, 300.0), None);
    assert_eq!(pull((w, h), 400.0, 8.0), None);
    assert_eq!(pull((w, h), LIGHT_AT.0 - LIGHT / 2.0, LIGHT_AT.1 - LIGHT / 2.0), None);
}
