use super::feed::Now;
use super::scene::{card_size, idle, panel_size, Card, Idle, Scene, PAD, RADIUS, WIDTH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenOn {
    Hover,
    Click,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Rest,
    Peek,
    Open,
    Drop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Enter,
    Leave,
    Dwell,
    Click,
    DragEnter,
    DragLeave,
    Dropped,
    Escape,
}

pub fn step(mode: Mode, ev: Event, open_on: OpenOn, hovering: bool) -> Mode {
    let rest = if hovering { Mode::Peek } else { Mode::Rest };
    match (mode, ev) {
        (_, Event::DragEnter) => Mode::Drop,
        (Mode::Drop, Event::DragLeave) => rest,
        (Mode::Drop, Event::Dropped) => Mode::Open,
        (Mode::Drop, _) => Mode::Drop,
        (Mode::Rest, Event::Enter) => Mode::Peek,
        (Mode::Peek, Event::Leave) => Mode::Rest,
        (Mode::Peek, Event::Dwell) if open_on == OpenOn::Hover => Mode::Open,
        (Mode::Rest | Mode::Peek, Event::Click) => Mode::Open,
        (Mode::Open, Event::Leave) => Mode::Rest,
        (Mode::Open, Event::Escape) => rest,
        (m, _) => m,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Item(Scene),
    Lyrics,
    Pill,
    Charging,
    Glance,
    GlancePair,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Send,
    Convert,
    Code,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Live {
    pub now: Now,
    pub lyric: bool,
    pub charging: bool,
    pub pill: bool,
    pub glance: bool,
    pub glance_pair: bool,
}

pub fn activity(l: &Live) -> (Option<Activity>, Idle) {
    let busy = l.pill || l.charging;
    let around = idle(&l.now, busy);
    let act = match around.main {
        _ if l.pill => Some(Activity::Pill),
        _ if l.charging => Some(Activity::Charging),
        Some(Scene::Music) if l.lyric => Some(Activity::Lyrics),
        Some(scene) => Some(Activity::Item(scene)),
        None if l.glance && l.glance_pair => Some(Activity::GlancePair),
        None if l.glance => Some(Activity::Glance),
        None => None,
    };
    (act, around)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Rest,
    Compact(Activity),
    Card(Card),
    Open(Scene),
    Sheet(Sheet),
    Drop,
}

impl View {
    pub fn big(self) -> bool {
        !matches!(self, View::Rest | View::Compact(_) | View::Card(Card::App { hover: false }))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub view: View,
    pub peek: bool,
    pub fit: (f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    pub act: Option<Activity>,
    pub card: Option<Card>,
    pub sheet: Option<Sheet>,
    pub scene: Scene,
    pub lyrics: bool,
    pub tasks: u8,
    pub wide: f32,
}

impl Default for Stage {
    fn default() -> Self {
        Stage { act: None, card: None, sheet: None, scene: Scene::Tasks, lyrics: false, tasks: 0, wide: 0.0 }
    }
}

pub fn look(mode: Mode, stage: &Stage) -> Look {
    let small = |peek| match stage.card {
        Some(c) => Look { view: View::Card(c), peek: false, fit: (0.0, 0.0) },
        None => Look { view: stage.act.map_or(View::Rest, View::Compact), peek, fit: (if stage.act == Some(Activity::Pill) { stage.wide } else { 0.0 }, 0.0) },
    };
    match mode {
        Mode::Rest => small(false),
        Mode::Peek => small(true),
        Mode::Open => match stage.sheet {
            Some(s) => Look { view: View::Sheet(s), peek: false, fit: (0.0, 0.0) },
            None => Look { view: View::Open(stage.scene), peek: false, fit: panel_size(stage.scene, stage.lyrics, stage.tasks) },
        },
        Mode::Drop => Look { view: View::Drop, peek: false, fit: (0.0, 0.0) },
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub w: f32,
    pub h: f32,
    pub radius: f32,
}

pub const PEEK_GROW: (f32, f32) = (16.0, 5.0);
pub const PILL_W: (f32, f32) = (200.0, 360.0);
pub const DROP: (f32, f32) = (480.0, 164.0);
pub const CODE: f32 = 120.0;
const REST: Size = Size { w: 184.0, h: 32.0, radius: 12.0 };

pub fn size(l: Look, dpi: f32) -> Size {
    let small = |w: f32| Size { w, ..REST };
    let big = |w: f32, h: f32| Size { w, h, radius: RADIUS };
    let mut z = match l.view {
        View::Rest => REST,
        View::Compact(Activity::Lyrics | Activity::Item(Scene::Music) | Activity::GlancePair) => small(300.0),
        View::Compact(Activity::Item(Scene::Meeting)) => small(270.0),
        View::Compact(Activity::Item(Scene::Focus)) => small(186.0),
        View::Compact(Activity::Item(Scene::Download)) => small(250.0),
        View::Compact(Activity::Item(_)) => small(200.0),
        View::Compact(Activity::Pill) => small(l.fit.0.clamp(PILL_W.0, PILL_W.1)),
        View::Compact(Activity::Charging | Activity::Glance) => small(220.0),
        View::Card(c) => {
            let (w, h) = card_size(c);
            Size { w, h, radius: if l.view.big() { RADIUS } else { REST.radius } }
        }
        View::Open(_) => big(l.fit.0, l.fit.1),
        View::Sheet(Sheet::Send | Sheet::Code) => big(WIDTH, CODE + 2.0 * PAD),
        View::Sheet(Sheet::Convert) => big(WIDTH, 120.0),
        View::Drop => big(DROP.0, DROP.1),
    };
    if l.peek && !l.view.big() {
        z = Size { w: z.w + PEEK_GROW.0, h: z.h + PEEK_GROW.1, radius: z.radius };
    }
    Size { w: z.w * dpi, h: z.h * dpi, radius: z.radius * dpi }
}

pub fn springs(old: Look, new: Look) -> (f32, u32) {
    match (old.view.big(), new.view.big()) {
        (false, true) => (motion::OPEN_RATIO, motion::OPEN_PERIOD_MS),
        (true, false) => (motion::CLOSE_RATIO, motion::CLOSE_PERIOD_MS),
        (false, false) if old.view == new.view => (motion::PEEK_RATIO, motion::PEEK_PERIOD_MS),
        _ => (motion::SWAP_RATIO, motion::SWAP_PERIOD_MS),
    }
}

pub fn shadow(l: Look) -> (f32, f32, f32) {
    (18.0, 4.0, if l.peek || l.view.big() { 0.34 } else { 0.24 })
}

pub mod motion {
    pub const PEEK_RATIO: f32 = 0.9;
    pub const PEEK_PERIOD_MS: u32 = 34;
    pub const OPEN_RATIO: f32 = 0.78;
    pub const OPEN_PERIOD_MS: u32 = 68;
    pub const CLOSE_RATIO: f32 = 1.0;
    pub const CLOSE_PERIOD_MS: u32 = 45;
    pub const SWAP_RATIO: f32 = 0.84;
    pub const SWAP_PERIOD_MS: u32 = 55;
    pub const CONTENT_DELAY_MS: u32 = 60;
    pub const CONTENT_FADE_MS: u32 = 170;
    pub const CONTENT_SCALE_FROM: f32 = 0.96;
    pub const CONTENT_RISE_DP: f32 = 6.0;
    pub const CLOSE_FADE_MS: u32 = 90;
    pub const SWAP_FADE_MS: u32 = 120;
    pub const LYRIC_SWAP_MS: u32 = 220;
    pub const LYRIC_RISE_DP: f32 = 8.0;
    pub const LEAVE_GRACE_MS: u32 = 260;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step_on(m: Mode, e: Event, hovering: bool) -> Mode {
        step(m, e, OpenOn::Hover, hovering)
    }

    fn rest(act: Option<Activity>) -> Look {
        look(Mode::Rest, &Stage { act, ..Stage::default() })
    }

    #[test]
    fn hover_peeks_then_dwell_opens_and_leaving_closes() {
        assert_eq!(step_on(Mode::Rest, Event::Enter, true), Mode::Peek);
        assert_eq!(step_on(Mode::Peek, Event::Dwell, true), Mode::Open);
        assert_eq!(step_on(Mode::Open, Event::Leave, false), Mode::Rest);
        assert_eq!(step(Mode::Peek, Event::Dwell, OpenOn::Click, true), Mode::Peek);
        assert_eq!(step(Mode::Peek, Event::Click, OpenOn::Click, true), Mode::Open);
        assert_eq!(step_on(Mode::Rest, Event::Click, false), Mode::Open);
    }

    #[test]
    fn dragging_files_shows_targets_and_dropping_opens_the_panel() {
        for from in [Mode::Rest, Mode::Peek, Mode::Open] {
            assert_eq!(step_on(from, Event::DragEnter, false), Mode::Drop);
        }
        assert_eq!(step_on(Mode::Drop, Event::Leave, false), Mode::Drop);
        assert_eq!(step_on(Mode::Drop, Event::DragLeave, false), Mode::Rest);
        assert_eq!(step_on(Mode::Drop, Event::DragLeave, true), Mode::Peek);
        assert_eq!(step_on(Mode::Drop, Event::Dropped, true), Mode::Open);
    }

    #[test]
    fn escape_closes_and_peeks_when_the_pointer_is_still_there() {
        assert_eq!(step_on(Mode::Open, Event::Escape, true), Mode::Peek);
        assert_eq!(step_on(Mode::Open, Event::Escape, false), Mode::Rest);
        assert_eq!(step_on(Mode::Rest, Event::Escape, false), Mode::Rest);
    }

    #[test]
    fn the_shape_shows_the_first_activity_and_circles_for_the_rest() {
        let now = Now { music: true, focus: true, download: true, apps: 2, ..Now::default() };
        let l = Live { now, ..Live::default() };
        let around = Idle { main: Some(Scene::Music), left: Some(Scene::Messages), right: Some(Scene::Focus) };
        assert_eq!(activity(&l), (Some(Activity::Item(Scene::Music)), around));
        assert_eq!(activity(&Live { lyric: true, ..l }), (Some(Activity::Lyrics), around));
        let meeting = activity(&Live { now: Now { meeting: true, ..now }, lyric: true, ..l });
        assert_eq!(meeting, (Some(Activity::Item(Scene::Meeting)), Idle { main: Some(Scene::Meeting), ..around }));
    }

    #[test]
    fn short_news_keeps_the_running_activity_as_a_circle() {
        let now = Now { focus: true, ..Now::default() };
        let focus = Idle { right: Some(Scene::Focus), ..Idle::default() };
        assert_eq!(activity(&Live { now, pill: true, ..Live::default() }), (Some(Activity::Pill), focus));
        assert_eq!(activity(&Live { now, charging: true, ..Live::default() }), (Some(Activity::Charging), focus));
        assert_eq!(activity(&Live { pill: true, charging: true, ..Live::default() }), (Some(Activity::Pill), Idle::default()));
    }

    #[test]
    fn greeting_and_modules_only_fill_an_empty_shape() {
        let l = Live { glance: true, ..Live::default() };
        assert_eq!(activity(&l).0, Some(Activity::Glance));
        assert_eq!(activity(&Live { glance_pair: true, ..l }).0, Some(Activity::GlancePair));
        assert_eq!(activity(&Live { now: Now { shelf: true, ..Now::default() }, ..l }).0, Some(Activity::Glance));
        assert_eq!(activity(&Live { now: Now { focus: true, ..Now::default() }, ..l }).0, Some(Activity::Item(Scene::Focus)));
        assert_eq!(activity(&Live::default()), (None, Idle::default()));
    }

    #[test]
    fn a_card_replaces_the_small_shape_but_never_the_open_panel() {
        let card = Card::Full;
        let stage = Stage { card: Some(card), scene: Scene::Music, ..Stage::default() };
        assert_eq!(look(Mode::Rest, &stage).view, View::Card(card));
        let peek = look(Mode::Peek, &stage);
        assert_eq!((peek.view, peek.peek), (View::Card(card), false));
        assert_eq!(look(Mode::Open, &stage).view, View::Open(Scene::Music));
        assert_eq!(look(Mode::Drop, &stage).view, View::Drop);
    }

    #[test]
    fn a_sheet_takes_over_the_open_panel() {
        let stage = Stage { sheet: Some(Sheet::Convert), ..Stage::default() };
        assert_eq!(look(Mode::Open, &stage).view, View::Sheet(Sheet::Convert));
        assert_eq!(look(Mode::Rest, &stage).view, View::Rest);
    }

    #[test]
    fn compact_sizes_match_the_design() {
        let at = |l: Look| size(l, 1.0);
        let small = |w| Size { w, h: 32.0, radius: 12.0 };
        assert_eq!(at(rest(None)), small(184.0));
        for (scene, w) in [(Scene::Music, 300.0), (Scene::Focus, 186.0), (Scene::Download, 250.0), (Scene::Meeting, 270.0)] {
            assert_eq!(at(rest(Some(Activity::Item(scene)))), small(w), "{scene:?}");
        }
        assert_eq!(at(rest(Some(Activity::Lyrics))), small(300.0));
        assert_eq!(at(look(Mode::Peek, &Stage::default())), Size { w: 200.0, h: 37.0, radius: 12.0 });
    }

    #[test]
    fn short_news_is_as_wide_as_its_words() {
        let pill = |wide: f32| size(look(Mode::Rest, &Stage { act: Some(Activity::Pill), wide, ..Stage::default() }), 1.0).w;
        assert_eq!((pill(90.0), pill(264.0), pill(900.0)), (PILL_W.0, 264.0, PILL_W.1));
    }

    #[test]
    fn big_shapes_match_the_design() {
        let open = |scene, lyrics, tasks| size(look(Mode::Open, &Stage { scene, lyrics, tasks, ..Stage::default() }), 1.0);
        assert_eq!(open(Scene::Music, true, 0), Size { w: 538.0, h: 234.0, radius: 32.0 });
        assert_eq!((open(Scene::Music, false, 0).w, open(Scene::Tasks, false, 3).h), (400.0, 252.0));
        assert_eq!(size(look(Mode::Open, &Stage { scene: Scene::Focus, ..Stage::default() }), 1.5), Size { w: 645.0, h: 318.0, radius: 48.0 });
        assert_eq!(size(look(Mode::Drop, &Stage::default()), 1.0), Size { w: 480.0, h: 164.0, radius: 32.0 });
        let sheet = |s| size(look(Mode::Open, &Stage { sheet: Some(s), ..Stage::default() }), 1.0).h;
        assert_eq!((sheet(Sheet::Send), sheet(Sheet::Code), sheet(Sheet::Convert)), (148.0, 148.0, 120.0));
        let card = |c| size(look(Mode::Rest, &Stage { card: Some(c), ..Stage::default() }), 1.0);
        assert_eq!(card(Card::Full), Size { w: 430.0, h: 148.0, radius: 32.0 });
        assert_eq!(card(Card::App { hover: true }), card(Card::Full));
        assert_eq!(card(Card::Reminder), Size { w: 440.0, h: 96.0, radius: 32.0 });
        assert_eq!(card(Card::Choices), Size { w: 430.0, h: 188.0, radius: 32.0 });
        assert_eq!(card(Card::App { hover: false }), Size { w: 230.0, h: 32.0, radius: 12.0 });
    }

    #[test]
    fn springs_follow_the_kind_of_change() {
        let small = rest(None);
        let peek = look(Mode::Peek, &Stage::default());
        let open = |scene, tasks| look(Mode::Open, &Stage { scene, tasks, ..Stage::default() });
        let (music, tasks) = (open(Scene::Music, 0), open(Scene::Tasks, 2));
        assert_eq!(springs(small, music), (motion::OPEN_RATIO, motion::OPEN_PERIOD_MS));
        assert_eq!(springs(music, small), (motion::CLOSE_RATIO, motion::CLOSE_PERIOD_MS));
        assert_eq!(springs(music, tasks), (motion::SWAP_RATIO, motion::SWAP_PERIOD_MS));
        assert_eq!(springs(tasks, open(Scene::Tasks, 3)), (motion::SWAP_RATIO, motion::SWAP_PERIOD_MS));
        assert_eq!(springs(small, peek), (motion::PEEK_RATIO, motion::PEEK_PERIOD_MS));
    }

    #[test]
    fn the_shadow_only_deepens_when_active() {
        let (b0, y0, o0) = shadow(rest(None));
        let (b1, y1, o1) = shadow(look(Mode::Open, &Stage::default()));
        assert!(o0 < 0.3 && o1 > o0);
        assert_eq!((b0, y0), (b1, y1));
    }
}
