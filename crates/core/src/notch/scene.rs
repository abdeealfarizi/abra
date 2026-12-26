use super::feed::Now;

pub type Rect = (f32, f32, f32, f32);

pub const ORB: f32 = 46.0;
pub const ORB_GAP: f32 = 9.0;
pub const ORB_TOP: f32 = 12.0;
pub const LABEL_MAX: f32 = 90.0;
pub const LABEL_END: f32 = 17.0;
pub const LOOSE: f32 = 30.0;
pub const LOOSE_GAP: f32 = 15.0;
pub const LOOSE_GAP_ISLAND: f32 = 7.0;
pub const LOOSE_TOP: f32 = 1.0;
pub const LYRICS_H: f32 = 164.0;
pub const MAX_TASKS: u8 = 7;
pub const WIDTH: f32 = 400.0;
pub const RADIUS: f32 = 32.0;
pub const PAD: f32 = 14.0;
pub const TASK_ROW: f32 = 42.0;
const TASK_FRAME: f32 = 126.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Music,
    Focus,
    Tasks,
    Shelf,
    Messages,
    Download,
    Meeting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Full,
    App { hover: bool },
    Choices,
    Reminder,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Idle {
    pub main: Option<Scene>,
    pub left: Option<Scene>,
    pub right: Option<Scene>,
}

fn exists(s: Scene, n: &Now) -> bool {
    match s {
        Scene::Messages => n.apps > 0,
        Scene::Download => n.download,
        Scene::Meeting => n.meeting,
        _ => true,
    }
}

pub fn scenes(n: &Now) -> Vec<Scene> {
    [Scene::Music, Scene::Focus, Scene::Tasks, Scene::Shelf, Scene::Messages, Scene::Download, Scene::Meeting].into_iter().filter(|s| exists(*s, n)).collect()
}

fn leading(n: &Now) -> Option<Scene> {
    let order = [(n.focus && n.focus_ending, Scene::Focus), (n.meeting, Scene::Meeting), (n.music, Scene::Music), (n.focus, Scene::Focus), (n.download, Scene::Download)];
    order.into_iter().find(|(on, _)| *on).map(|(_, s)| s)
}

pub fn first(n: &Now) -> Scene {
    leading(n).unwrap_or(if n.apps > 0 {
        Scene::Messages
    } else if n.shelf {
        Scene::Shelf
    } else {
        Scene::Tasks
    })
}

pub fn stay(open: Scene, n: &Now) -> Scene {
    if exists(open, n) {
        open
    } else {
        first(n)
    }
}

pub fn turn(list: &[Scene], from: Scene, step: i8) -> Scene {
    let at = list.iter().position(|s| *s == from).unwrap_or(0) as i64;
    let len = list.len().max(1) as i64;
    list.get((at + step as i64).rem_euclid(len) as usize).copied().unwrap_or(from)
}

pub fn idle(n: &Now, busy: bool) -> Idle {
    let main = if busy { None } else { leading(n) };
    let right = [(n.focus, Scene::Focus), (n.download, Scene::Download)].into_iter().find(|(on, s)| *on && Some(*s) != main).map(|(_, s)| s);
    Idle { main, left: (n.apps > 0).then_some(Scene::Messages), right }
}

pub fn panel_size(s: Scene, lyrics: bool, tasks: u8) -> (f32, f32) {
    match s {
        Scene::Music => (if lyrics { 538.0 } else { 400.0 }, 234.0),
        Scene::Focus => (430.0, 212.0),
        Scene::Tasks => (400.0, TASK_FRAME + TASK_ROW * tasks.clamp(1, MAX_TASKS) as f32),
        Scene::Shelf => (470.0, 222.0),
        Scene::Messages => (430.0, 236.0),
        Scene::Download | Scene::Meeting => (420.0, 150.0),
    }
}

pub fn card_size(c: Card) -> (f32, f32) {
    match c {
        Card::Full | Card::App { hover: true } => (430.0, 148.0),
        Card::App { hover: false } => (230.0, 32.0),
        Card::Choices => (430.0, 188.0),
        Card::Reminder => (440.0, 96.0),
    }
}

pub fn orbs(n: usize, active: usize, label_w: f32, panel_h: f32) -> Vec<Rect> {
    let width = |i: usize| if i == active { ORB + label_w.clamp(0.0, LABEL_MAX) + LABEL_END } else { ORB };
    let total = (0..n).map(width).sum::<f32>() + ORB_GAP * n.saturating_sub(1) as f32;
    let mut x = -total / 2.0;
    (0..n)
        .map(|i| {
            let r = (x, panel_h + ORB_TOP, width(i), ORB);
            x += r.2 + ORB_GAP;
            r
        })
        .collect()
}

pub fn satellite(rest_w: f32, left: bool, island: bool) -> Rect {
    let away = rest_w / 2.0 + if island { LOOSE_GAP_ISLAND } else { LOOSE_GAP };
    (if left { -away - LOOSE } else { away }, LOOSE_TOP, LOOSE, LOOSE)
}

pub fn at(list: &[Rect], x: f32, y: f32) -> Option<usize> {
    list.iter().position(|r| x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3)
}

pub fn takes_arrow(open: bool, typing: bool, inside: bool, modifiers: bool) -> bool {
    open && inside && !typing && !modifiers
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALWAYS: [Scene; 4] = [Scene::Music, Scene::Focus, Scene::Tasks, Scene::Shelf];

    #[test]
    fn the_order_never_changes_and_the_rest_only_shows_when_it_exists() {
        assert_eq!(scenes(&Now::default()), ALWAYS);
        assert_eq!(scenes(&Now { meeting: true, download: true, apps: 2, ..Now::default() }), [Scene::Music, Scene::Focus, Scene::Tasks, Scene::Shelf, Scene::Messages, Scene::Download, Scene::Meeting]);
    }

    #[test]
    fn opening_starts_with_what_is_happening() {
        assert_eq!(first(&Now::default()), Scene::Tasks);
        assert_eq!(first(&Now { apps: 1, ..Now::default() }), Scene::Messages);
        assert_eq!(first(&Now { music: true, apps: 1, ..Now::default() }), Scene::Music);
        assert_eq!(first(&Now { music: true, meeting: true, ..Now::default() }), Scene::Meeting);
    }

    #[test]
    fn a_scene_that_ended_gives_way_and_a_fixed_one_stays() {
        assert_eq!(stay(Scene::Messages, &Now { music: true, ..Now::default() }), Scene::Music);
        assert_eq!(stay(Scene::Shelf, &Now::default()), Scene::Shelf);
        assert_eq!(stay(Scene::Download, &Now { download: true, music: true, ..Now::default() }), Scene::Download);
    }

    #[test]
    fn arrows_walk_the_bubbles_and_wrap_around() {
        assert_eq!(turn(&ALWAYS, Scene::Music, -1), Scene::Shelf);
        assert_eq!(turn(&ALWAYS, Scene::Shelf, 1), Scene::Music);
        assert_eq!(turn(&ALWAYS, Scene::Focus, 1), Scene::Tasks);
        assert_eq!(turn(&[], Scene::Focus, 1), Scene::Focus);
    }

    #[test]
    fn at_rest_messages_sit_left_and_focus_or_a_download_sits_right() {
        let busy = Now { music: true, focus: true, download: true, apps: 1, ..Now::default() };
        assert_eq!(idle(&busy, false), Idle { main: Some(Scene::Music), left: Some(Scene::Messages), right: Some(Scene::Focus) });
        assert_eq!(idle(&Now { focus: true, download: true, ..Now::default() }, false), Idle { main: Some(Scene::Focus), left: None, right: Some(Scene::Download) });
        assert_eq!(idle(&busy, true), Idle { main: None, left: Some(Scene::Messages), right: Some(Scene::Focus) });
        assert_eq!(idle(&Now { shelf: true, ..Now::default() }, false), Idle::default());
        assert_eq!(idle(&Now { music: true, focus: true, focus_ending: true, ..Now::default() }, false).main, Some(Scene::Focus));
    }

    #[test]
    fn panels_have_the_approved_sizes() {
        assert_eq!([panel_size(Scene::Music, true, 0), panel_size(Scene::Music, false, 0)], [(538.0, 234.0), (400.0, 234.0)]);
        assert_eq!([panel_size(Scene::Focus, false, 0), panel_size(Scene::Shelf, false, 0), panel_size(Scene::Messages, false, 0)], [(430.0, 212.0), (470.0, 222.0), (430.0, 236.0)]);
        assert_eq!([panel_size(Scene::Download, false, 0), panel_size(Scene::Meeting, false, 0)], [(420.0, 150.0), (420.0, 150.0)]);
        assert_eq!([panel_size(Scene::Tasks, false, 0), panel_size(Scene::Tasks, false, 3), panel_size(Scene::Tasks, false, 40)], [(400.0, 168.0), (400.0, 252.0), (400.0, 420.0)]);
    }

    #[test]
    fn bubbles_are_centred_and_the_gap_between_them_is_not_clickable() {
        let row = orbs(4, 0, 34.0, 234.0);
        assert_eq!((row[0], row[1]), ((-131.0, 246.0, 97.0, 46.0), (-25.0, 246.0, 46.0, 46.0)));
        assert_eq!((at(&row, -130.0, 250.0), at(&row, -30.0, 250.0), at(&row, 0.0, 240.0)), (Some(0), None, None));
        assert!(orbs(0, 0, 34.0, 234.0).is_empty());
    }

    #[test]
    fn the_widest_row_and_the_tallest_panel_fit_the_window() {
        let widest = orbs(7, 6, 400.0, panel_size(Scene::Tasks, false, 40).1);
        assert!(widest.iter().all(|r| r.0 >= -320.0 && r.0 + r.2 <= 320.0 && r.1 + r.3 <= 520.0));
        assert_eq!(widest[6].2, 153.0);
    }

    #[test]
    fn a_loose_circle_keeps_its_distance() {
        assert_eq!((satellite(300.0, true, false), satellite(300.0, false, true)), ((-195.0, 1.0, 30.0, 30.0), (157.0, 1.0, 30.0, 30.0)));
    }

    #[test]
    fn arrow_keys_stay_with_the_other_app_unless_the_mouse_is_on_the_visor() {
        assert!(takes_arrow(true, false, true, false));
        assert!(!takes_arrow(true, false, false, false));
        assert!(!takes_arrow(true, true, true, false));
        assert!(!takes_arrow(true, false, true, true));
        assert!(!takes_arrow(false, false, true, false));
    }
}
