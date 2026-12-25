use super::desk::{Desk, How};
use super::order::Key;
use super::{Entry, View};

fn file(at: &str, name: &str) -> Entry {
    Entry { name: name.into(), path: format!("{at}\\{name}"), size: 10, ..Entry::default() }
}

fn dir(at: &str, name: &str) -> Entry {
    Entry { dir: true, size: 0, ..file(at, name) }
}

fn home(view: View) -> Desk {
    let mut d = Desk::new("C:\\r", view);
    assert_eq!(d.wanted(), ["C:\\r"]);
    d.arrive("C:\\r", vec![file("C:\\r", "c.txt"), dir("C:\\r", "b"), file("C:\\r", "a.txt")]);
    assert!(d.wanted().is_empty());
    d
}

fn names(d: &Desk) -> Vec<&str> {
    (0..d.len()).filter_map(|i| d.entry(i)).map(|e| e.name.as_str()).collect()
}

fn chosen(d: &Desk) -> Vec<&str> {
    d.chosen().into_iter().map(|e| e.name.as_str()).collect()
}

#[test]
fn a_folder_arrives_sorted_and_empty_handed() {
    let d = home(View::Icons);
    assert_eq!(names(&d), ["a.txt", "b", "c.txt"]);
    assert!(d.chosen().is_empty() && d.ready());
    assert_eq!(d.target(), "C:\\r");
}

#[test]
fn a_late_answer_for_another_folder_changes_nothing() {
    let mut d = home(View::Icons);
    d.select(0, How::Only);
    d.arrive("C:\\lain", vec![file("C:\\lain", "x")]);
    assert_eq!(names(&d), ["a.txt", "b", "c.txt"]);
    assert_eq!(chosen(&d), ["a.txt"]);
}

#[test]
fn a_refresh_or_new_order_keeps_the_same_files_chosen() {
    let mut d = home(View::List);
    d.select(1, How::Only);
    d.select(2, How::Toggle);
    d.arrive("C:\\r", vec![file("C:\\r", "c.txt"), dir("C:\\r", "b"), file("C:\\r", "0.txt")]);
    assert_eq!(names(&d), ["0.txt", "b", "c.txt"]);
    assert_eq!(chosen(&d), ["b", "c.txt"]);
    d.sort_by(Key::Name);
    assert_eq!(names(&d), ["c.txt", "b", "0.txt"]);
    assert_eq!(chosen(&d), ["c.txt", "b"]);
}

#[test]
fn a_new_folder_is_chosen_as_soon_as_it_shows_up() {
    let mut d = home(View::Icons);
    d.wish(vec!["C:\\r\\zz".into()]);
    d.arrive("C:\\r", vec![file("C:\\r", "a.txt")]);
    assert!(d.chosen().is_empty());
    d.arrive("C:\\r", vec![file("C:\\r", "a.txt"), dir("C:\\r", "zz")]);
    assert_eq!(chosen(&d), ["zz"]);
}

#[test]
fn moving_between_folders_clears_and_going_back_finds_the_folder_again() {
    let mut d = home(View::Icons);
    d.select(1, How::Only);
    d.go("C:\\r\\b");
    assert!(d.chosen().is_empty() && !d.ready() && d.is_empty());
    assert_eq!(d.wanted(), ["C:\\r\\b"]);
    d.arrive("C:\\r\\b", vec![file("C:\\r\\b", "dalam.txt")]);
    assert!(d.up());
    assert_eq!(d.place(), "C:\\r");
    d.arrive("C:\\r", vec![dir("C:\\r", "b"), file("C:\\r", "a.txt")]);
    assert_eq!(chosen(&d), ["b"]);
    assert!(d.back() && d.place() == "C:\\r\\b");
}

#[test]
fn list_arrows_open_and_close_folders_like_finder() {
    let mut d = home(View::List);
    d.select(1, How::Only);
    d.step(1, 0, false, 1);
    assert_eq!(d.wanted(), ["C:\\r\\b"]);
    d.arrive("C:\\r\\b", vec![file("C:\\r\\b", "dalam.txt")]);
    assert_eq!(names(&d), ["a.txt", "b", "dalam.txt", "c.txt"]);
    assert_eq!(chosen(&d), ["b"]);
    d.step(0, 1, false, 1);
    assert_eq!(chosen(&d), ["dalam.txt"]);
    d.step(-1, 0, false, 1);
    assert_eq!(chosen(&d), ["b"]);
    d.step(-1, 0, false, 1);
    assert_eq!(names(&d), ["a.txt", "b", "c.txt"]);
}

#[test]
fn arrows_start_at_an_end_and_shift_extends() {
    let mut d = home(View::Icons);
    d.step(0, 1, false, 2);
    assert_eq!(chosen(&d), ["a.txt"]);
    d.step(1, 0, true, 2);
    assert_eq!(chosen(&d), ["a.txt", "b"]);
    d.select_none();
    d.step(0, -1, false, 2);
    assert_eq!(chosen(&d), ["c.txt"]);
}

#[test]
fn columns_open_a_new_pane_for_every_folder() {
    let mut d = home(View::Columns);
    assert_eq!(d.panes().len(), 1);
    d.select_in(0, 1, How::Only);
    assert_eq!(d.wanted(), ["C:\\r\\b"]);
    d.arrive("C:\\r\\b", vec![dir("C:\\r\\b", "dua"), file("C:\\r\\b", "dalam.txt")]);
    assert_eq!(d.panes().len(), 2);
    assert_eq!(d.pane(), 0);
    assert_eq!(d.target(), "C:\\r\\b");
    d.step(1, 0, false, 1);
    assert_eq!((d.pane(), chosen(&d)), (1, vec!["dalam.txt"]));
    assert_eq!(d.panes()[0].picked, Some(1));
    d.step(-1, 0, false, 1);
    assert_eq!((d.pane(), chosen(&d)), (0, vec!["b"]));
    d.select_in(0, 0, How::Only);
    assert_eq!(d.panes().len(), 1);
    d.step(1, 0, false, 1);
    assert_eq!(d.pane(), 0);
}

#[test]
fn a_deleted_folder_takes_its_columns_along() {
    let mut d = home(View::Columns);
    d.select_in(0, 1, How::Only);
    d.arrive("C:\\r\\b", vec![file("C:\\r\\b", "dalam.txt")]);
    d.select_in(1, 0, How::Only);
    d.arrive("C:\\r", vec![file("C:\\r", "a.txt")]);
    assert_eq!((d.panes().len(), d.pane()), (1, 0));
    assert!(d.chosen().is_empty());
}

#[test]
fn search_results_replace_the_folder_until_cleared() {
    let mut d = home(View::Icons);
    d.select(0, How::Only);
    d.found(Some(vec![file("C:\\r\\b", "temu.txt")]));
    assert_eq!(names(&d), ["temu.txt"]);
    assert!(d.chosen().is_empty());
    d.found(None);
    assert_eq!(names(&d), ["a.txt", "b", "c.txt"]);
}

#[test]
fn typing_jumps_and_switching_view_keeps_the_choice() {
    let mut d = home(View::Icons);
    d.typed("c");
    assert_eq!(chosen(&d), ["c.txt"]);
    d.show(View::Columns);
    assert_eq!(chosen(&d), ["c.txt"]);
    d.show(View::List);
    assert_eq!(chosen(&d), ["c.txt"]);
}

#[test]
fn everything_shown_is_watched() {
    let mut d = home(View::List);
    d.select(1, How::Only);
    d.step(1, 0, false, 1);
    d.arrive("C:\\r\\b", vec![]);
    assert_eq!(d.watched(), ["C:\\r", "C:\\r\\b"]);
}

#[test]
fn an_empty_folder_survives_every_key() {
    for v in View::ALL {
        let mut d = Desk::new("C:\\k", v);
        d.arrive("C:\\k", vec![]);
        for (x, y) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            d.step(x, y, true, 3);
        }
        d.typed("q");
        d.select(5, How::Extend);
        d.select_all();
        assert!(d.chosen().is_empty(), "{v:?}");
    }
}

#[test]
fn a_mouse_click_picks_the_item_in_every_view() {
    for view in View::ALL {
        let mut d = home(view);
        d.select_in(0, 1, How::Only);
        assert_eq!(chosen(&d), ["b"], "{view:?}");
        d.select_in(0, 0, How::Toggle);
        assert_eq!(chosen(&d), ["a.txt", "b"], "{view:?}");
        d.select_in(0, 0, How::Only);
        d.select_in(0, 2, How::Extend);
        assert_eq!(chosen(&d), ["a.txt", "b", "c.txt"], "{view:?}");
        d.select_in(0, 9, How::Only);
        d.select_in(7, 1, How::Only);
        assert_eq!(chosen(&d), ["a.txt", "b", "c.txt"], "{view:?}");
    }
}
