use super::draw::{white, Anchor, Painter, WHITE};
use super::{alert, compact, field, sheets};
use crate::prefs::tr;
use nacre_core::island::timer::Timer;
use nacre_core::notch::glance::Item as Glance;
use nacre_core::notch::scene::Rect;
use nacre_core::notch::state::{Look, View};
use nacre_core::symbols::Sym;
use windows::UI::Color;
use windows::UI::Composition::{CompositionDrawingSurface, ContainerVisual, SpriteVisual};
use windows_numerics::Vector3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    PlayPause,
    Next,
    Prev,
    Seek(f32, f32),
    Field,
    Cover,
    Verse,
    Dial,
    FocusToggle,
    FocusStop,
    ShelfItem(usize),
    ShelfSend,
    ShelfConvert,
    ShelfClear,
    Zone(usize),
    QuickOp(u8),
    SheetClose,
    MeetingJoin,
    DownloadOpen,
    DownloadFile,
    TodoToggle(u32),
    News(u32),
    NewsOpen(u32),
    NewsReply(u32),
    NewsCode(u32),
    Card(CardAct),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardAct {
    Open,
    Reply,
    More,
    Close,
    Code,
    Show(u8),
    Later,
    Done,
}

#[derive(Clone)]
pub struct Region {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub action: Action,
    pub vis: Option<ContainerVisual>,
    pub fill: Option<SpriteVisual>,
}

impl Region {
    pub fn hit(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

#[derive(Clone, Copy)]
pub struct Frame {
    pub x0: f32,
    pub w: f32,
    pub h: f32,
}

pub struct Data<'a> {
    pub battery: Option<(u8, bool)>,
    pub timer: &'a Timer,
    pub now_ms: i64,
    pub glance: Vec<(Glance, String)>,
    pub media: Option<MediaView<'a>>,
    pub lyrics: LyricsView<'a>,
    pub shelf: Vec<FileView<'a>>,
    pub rack: RackView,
    pub deck: DeckView<'a>,
    pub drop_zone: Option<usize>,
    pub send_zone: bool,
    pub privacy: (bool, bool),
    pub download: Option<DownloadView>,
    pub send: Option<SendView<'a>>,
    pub pill: Option<PillView>,
    pub focus: FocusView,
    pub quick: Option<QuickView<'a>>,
    pub qr: Option<QrView<'a>>,
    pub meeting: Option<MeetingView>,
    pub tasks: TasksView,
    pub field: field::FieldView,
    pub apps: Vec<AppView<'a>>,
    pub card: Option<alert::CardView<'a>>,
    pub grab: Option<super::grab::Grab>,
    pub mouse: Option<(f32, f32)>,
}

pub struct FileView<'a> {
    pub path: &'a str,
    pub name: &'a str,
    pub art: Option<&'a super::rack::Thumb>,
}

pub struct RackView {
    pub pick: Option<usize>,
    pub flip: bool,
    pub lost: bool,
}

pub struct NewsView<'a> {
    pub id: u32,
    pub title: String,
    pub sub: String,
    pub body: String,
    pub age: String,
    pub logo: Option<&'a CompositionDrawingSurface>,
    pub tint: [u8; 3],
    pub code: Option<String>,
}

#[derive(Default)]
pub struct DeckView<'a> {
    pub cards: Vec<NewsView<'a>>,
    pub total: usize,
    pub reply: bool,
    pub copied: bool,
}

pub struct AppView<'a> {
    pub count: usize,
    pub logo: Option<&'a CompositionDrawingSurface>,
}

pub struct TasksView {
    pub rows: Vec<TodoRow>,
    pub open: usize,
    pub done: usize,
    pub total: usize,
}

pub struct QuickView<'a> {
    pub name: String,
    pub art: Option<&'a CompositionDrawingSurface>,
    pub ops: Vec<u8>,
    pub busy: Option<u8>,
    pub status: String,
}

pub struct QrView<'a> {
    pub surface: Option<&'a CompositionDrawingSurface>,
    pub px: f32,
    pub text: &'a str,
}

pub struct MeetingView {
    pub title: String,
    pub when: nacre_core::quick::When,
    pub span: String,
    pub link: bool,
}

pub struct FocusView {
    pub cat: usize,
    pub names: [String; nacre_core::focus::CATS],
    pub stage: nacre_core::focus::Stage,
    pub round: u8,
    pub today: nacre_core::focus::Today,
}

impl FocusView {
    pub fn label(&self) -> String {
        if self.stage == nacre_core::focus::Stage::Break {
            tr("Istirahat").to_string()
        } else {
            self.names[self.cat.min(nacre_core::focus::CATS - 1)].clone()
        }
    }
}

pub struct PillView {
    pub kind: nacre_core::notch::pills::Kind,
    pub title: String,
    pub sub: String,
    pub swatch: Option<[u8; 3]>,
}

pub struct TodoRow {
    pub id: u32,
    pub text: String,
    pub done: bool,
    pub due: String,
    pub late: bool,
}

pub struct SendView<'a> {
    pub qr: Option<&'a CompositionDrawingSurface>,
    pub qr_px: f32,
    pub title: String,
    pub status: String,
    pub frac: f32,
    pub done: bool,
    pub error: bool,
}

pub type Date = (i32, u32, u32);

pub struct DownloadView {
    pub name: String,
    pub value: String,
    pub big: (String, &'static str),
    pub detail: String,
    pub frac: Option<f32>,
    pub done: bool,
    pub up: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LyrState {
    Idle,
    Loading,
    Ready,
    Missing,
}

#[derive(Clone, Copy)]
pub struct LyricsView<'a> {
    pub lines: Option<&'a nacre_core::notch::lyrics::Lyrics>,
    pub pos_ms: i64,
}

pub struct MediaView<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub playing: bool,
    pub pos_ms: i64,
    pub dur_ms: i64,
    pub can_seek: bool,
    pub art: Option<&'a CompositionDrawingSurface>,
    pub small: Option<&'a CompositionDrawingSurface>,
    pub tint: Option<[u8; 3]>,
}

#[derive(Default)]
pub struct Live {
    pub bars: Vec<SpriteVisual>,
    pub vis: nacre_core::theme::VisStyle,
    pub lyric: Option<ContainerVisual>,
    pub cover: Option<(ContainerVisual, Rect)>,
}

pub const PINK: [u8; 3] = [255, 100, 130];
pub const ORANGE: [u8; 3] = [255, 159, 10];
pub const BLUE: [u8; 3] = [10, 132, 255];
pub const GREEN: [u8; 3] = [48, 209, 88];
pub const INK: [u8; 3] = [0, 0, 0];
pub const SECOND: f32 = 0.62;
pub const THIRD: f32 = 0.40;
pub const FILL: u8 = 26;
pub const FILL_STRONG: u8 = 46;
pub const TRACK: u8 = 51;
pub const ROUND: f32 = 32.0;

pub fn rgb(c: [u8; 3], a: u8) -> Color {
    Color { A: a, R: c[0], G: c[1], B: c[2] }
}

pub fn kids(c: &ContainerVisual) -> i32 {
    c.Children().and_then(|k| k.Count()).unwrap_or(0)
}

pub fn group_since(c: &ContainerVisual, n0: i32) -> Option<ContainerVisual> {
    let col = c.Children().ok()?;
    let mut all = Vec::new();
    let it = col.First().ok()?;
    while it.HasCurrent().unwrap_or(false) {
        all.push(it.Current().ok()?);
        let _ = it.MoveNext();
    }
    let added = all.get(n0.max(0) as usize..)?;
    if added.is_empty() {
        return None;
    }
    let g = c.Compositor().ok()?.CreateContainerVisual().ok()?;
    let gk = g.Children().ok()?;
    for v in added {
        col.Remove(v).ok()?;
        gk.InsertAtTop(v).ok()?;
    }
    col.InsertAtTop(&g).ok()?;
    Some(g)
}

pub struct Ink {
    pub size: f32,
    pub weight: i32,
    pub rgb: [u8; 3],
    pub alpha: f32,
    pub side: Anchor,
}

pub fn ink(size: f32, weight: i32, alpha: f32) -> Ink {
    Ink { size, weight, rgb: WHITE, alpha, side: Anchor::Left }
}

impl Ink {
    pub fn tint(self, rgb: [u8; 3]) -> Ink {
        Ink { rgb, ..self }
    }

    pub fn right(self) -> Ink {
        Ink { side: Anchor::Right, ..self }
    }

    pub fn center(self) -> Ink {
        Ink { side: Anchor::Center, ..self }
    }
}

pub fn line(p: &mut Painter, c: &ContainerVisual, s: &str, x: f32, cy: f32, max: f32, i: Ink) -> f32 {
    if s.is_empty() || max <= 0.0 {
        return 0.0;
    }
    let shown = p.fit(s, i.size, i.weight, max);
    let top = cy - p.px(i.size) * 0.65;
    p.text(c, &shown, x, top, i.size, i.weight, i.rgb, i.alpha, i.side, max + p.px(4.0));
    p.measure(&shown, i.size, i.weight)
}

pub fn disc(p: &Painter, c: &ContainerVisual, cx: f32, cy: f32, d: f32, fill: Color) {
    p.rect(c, cx - d / 2.0, cy - d / 2.0, d, d, d / 2.0, fill);
}

pub fn within(a: &CompositionDrawingSurface, w: f32, h: f32) -> (f32, f32) {
    let size = a.Size().map(|z| (z.Width, z.Height)).unwrap_or((1.0, 1.0));
    let k = (w / size.0.max(1.0)).min(h / size.1.max(1.0));
    ((size.0 * k).round(), (size.1 * k).round())
}

pub fn picture(p: &mut Painter, c: &ContainerVisual, art: Option<&CompositionDrawingSurface>, spare: Sym, at: (f32, f32), side: f32, radius: f32) {
    let (x, y, s, r) = (at.0, at.1, p.px(side), p.px(radius));
    match art {
        Some(a) => {
            let (w, h) = within(a, s, s);
            p.image(c, a, x + (s - w) / 2.0, y + (s - h) / 2.0, w, h, r);
        }
        None => {
            p.rect(c, x, y, s, s, r.max(s * 0.24), white(FILL_STRONG));
            p.sym(c, spare, x + s / 2.0, y + s / 2.0, side * 0.5, WHITE, 0.85);
        }
    }
}

pub fn round_icon(p: &mut Painter, c: &ContainerVisual, (sym, size): (Sym, f32), (cx, cy): (f32, f32), fill: Option<Color>, action: Action, regions: &mut Vec<Region>) {
    let d = p.px(ROUND);
    let n0 = kids(c);
    let glow = p.rect(c, cx - d / 2.0, cy - d / 2.0, d, d, d / 2.0, fill.unwrap_or(white(FILL)));
    if fill.is_none() {
        hide(&glow);
    }
    p.sym(c, sym, cx, cy, size, WHITE, 0.95);
    regions.push(Region { x: cx - d / 2.0, y: cy - d / 2.0, w: d, h: d, action, vis: group_since(c, n0), fill: if fill.is_none() { glow } else { None } });
}

pub fn hide(v: &Option<SpriteVisual>) {
    if let Some(v) = v {
        let _ = v.SetOpacity(0.0);
    }
}


pub fn badge(p: &mut Painter, c: &ContainerVisual, n: usize, right: f32, cy: f32) -> f32 {
    let text = if n > 99 { "99+".to_string() } else { n.to_string() };
    let h = p.px(18.0);
    let w = (p.measure(&text, 11.0, 600) + p.px(10.0)).max(h);
    p.rect(c, right - w, cy - h / 2.0, w, h, h / 2.0, white(FILL_STRONG));
    line(p, c, &text, right - w / 2.0, cy, w, ink(11.0, 600, 0.95).center());
    w
}

pub fn bar(p: &Painter, c: &ContainerVisual, x: f32, cy: f32, w: f32, part: Option<f32>, tint: Color) {
    let h = p.px(4.0);
    p.rect(c, x, cy - h / 2.0, w, h, h / 2.0, white(TRACK));
    if let Some(part) = part.filter(|v| *v > 0.0) {
        p.rect(c, x, cy - h / 2.0, (w * part.clamp(0.0, 1.0)).max(h), h, h / 2.0, tint);
    }
}

pub fn focus_part(d: &Data) -> f32 {
    let all = (d.timer.duration * 1000).max(1) as f32;
    (d.timer.remaining_ms(d.now_ms) as f32 / all).clamp(0.0, 1.0)
}

pub fn count_text(n: usize) -> String {
    match crate::prefs::get().lang {
        nacre_core::i18n::Lang::Id => format!("{n} berkas"),
        nacre_core::i18n::Lang::En => format!("{n} {}", if n == 1 { "file" } else { "files" }),
        nacre_core::i18n::Lang::Es => format!("{n} {}", if n == 1 { "archivo" } else { "archivos" }),
    }
}

pub fn meeting_text(w: nacre_core::quick::When) -> String {
    use nacre_core::quick::When;
    let lang = crate::prefs::get().lang;
    match (w, lang) {
        (When::Soon(m), nacre_core::i18n::Lang::Id) => format!("{m} mnt"),
        (When::Soon(m), _) => format!("{m} min"),
        (When::Live(_), _) => tr("Sekarang").to_string(),
    }
}

pub fn spin(p: &Painter, v: &SpriteVisual, n: f32, now_ms: i64) {
    use windows::Foundation::TimeSpan;
    use windows::UI::Composition::{AnimationIterationBehavior, CompositionEasingFunction};
    use windows_core::{Interface, HSTRING};
    const PERIOD: i64 = 1100;
    let go = || -> windows_core::Result<()> {
        let phase = (now_ms.rem_euclid(PERIOD)) as f32 / PERIOD as f32 * 360.0;
        v.SetCenterPoint(Vector3 { X: n / 2.0, Y: n / 2.0, Z: 0.0 })?;
        let lin: CompositionEasingFunction = p.comp.CreateLinearEasingFunction()?.cast()?;
        let a = p.comp.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(0.0, phase)?;
        a.InsertKeyFrameWithEasingFunction(1.0, phase + 360.0, &lin)?;
        a.SetDuration(TimeSpan { Duration: PERIOD * 10_000 })?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        v.StartAnimation(&HSTRING::from("RotationAngleInDegrees"), &a)
    };
    let _ = go();
}

fn privacy_dots(p: &Painter, c: &ContainerVisual, f: Frame, (mic, cam): (bool, bool)) {
    let (r, cy) = (p.px(3.0), f.h / 2.0);
    let mut x = f.x0 + f.w - p.px(7.0);
    for (on, tint) in [(mic, ORANGE), (cam, GREEN)] {
        if on {
            p.rect(c, x - r, cy - r, 2.0 * r, 2.0 * r, r, rgb(tint, 255));
            x -= p.px(9.0);
        }
    }
}

pub fn draw(p: &mut Painter, c: &ContainerVisual, look: Look, f: Frame, d: &Data, regions: &mut Vec<Region>, live: &mut Live) {
    match look.view {
        View::Rest | View::Open(_) | View::Drop => {}
        View::Compact(a) => compact::draw(p, c, a, f, d, live),
        View::Card(card) => alert::draw(p, c, card, f, d, regions),
        View::Sheet(s) => sheets::draw(p, c, s, f, d, regions),
    }
    if !look.view.big() && (d.privacy.0 || d.privacy.1) {
        privacy_dots(p, c, f, d.privacy);
    }
}
