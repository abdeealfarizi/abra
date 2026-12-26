use super::draw::{Anchor, Painter, WHITE};
use super::show::sweep::single;
use super::views::{count_text, ink, line, meeting_text, picture, rgb, spin, Data, Frame, Live, BLUE, GREEN, ORANGE, SECOND, TRACK};
use crate::prefs::tr;
use nacre_core::island::timer::format_mmss;
use nacre_core::notch::glance::{Decor, Item as Glance};
use nacre_core::notch::pills::Kind;
use nacre_core::notch::scene::Scene;
use nacre_core::notch::state::Activity;
use nacre_core::notch::verse;
use nacre_core::symbols::Sym;
use nacre_core::theme::{Preset, VisStyle};
use windows::UI::Composition::ContainerVisual;
use windows_numerics::{Vector2, Vector3};

const PAD: f32 = 10.0;
const GAP: f32 = 8.0;
const ICON: f32 = 17.0;
const ART: f32 = 20.0;
const TEXT: f32 = 13.0;
const PAUSED: f32 = 12.0;

pub fn draw(p: &mut Painter, c: &ContainerVisual, act: Activity, f: Frame, d: &Data, live: &mut Live) {
    match act {
        Activity::Item(item) => activity(p, c, item, f, d, live),
        Activity::Lyrics => lyrics(p, c, f, d, live),
        Activity::Pill => pill(p, c, f, d),
        Activity::Charging => charging(p, c, f, d),
        Activity::Glance | Activity::GlancePair => glance(p, c, f, d),
    }
}

fn activity(p: &mut Painter, c: &ContainerVisual, item: Scene, f: Frame, d: &Data, live: &mut Live) {
    match item {
        Scene::Music => {
            let right = music(p, c, f, d, live);
            if let Some(m) = &d.media {
                let x = f.x0 + p.px(PAD + ART + GAP);
                line(p, c, m.title, x, f.h / 2.0, right - p.px(GAP) - x, ink(TEXT, 500, 0.98));
            }
        }
        Scene::Focus => {
            let left = format_mmss(d.timer.remaining_secs(d.now_ms));
            parts(p, c, f, Sym::Clock, ORANGE, &d.focus.label(), &left, ORANGE);
        }
        Scene::Meeting => {
            if let Some(m) = &d.meeting {
                parts(p, c, f, Sym::Camera, GREEN, &m.title, &meeting_text(m.when), GREEN);
            }
        }
        Scene::Download => {
            if let Some(v) = &d.download {
                let sym = if v.done { Sym::Check } else if v.up { Sym::ArrowUp } else { Sym::ArrowDown };
                let tint = if v.done { GREEN } else { BLUE };
                parts(p, c, f, sym, tint, &v.name, &v.value, if v.done { GREEN } else { WHITE });
                if v.frac.is_none() && !v.done {
                    let at = f.x0 + f.w - p.px(PAD + ICON / 2.0);
                    p.ring(c, at, f.h / 2.0, 6.0, 2.0, 1.0, WHITE, TRACK);
                    if let Some((s, n)) = p.ring(c, at, f.h / 2.0, 6.0, 2.0, 0.28, WHITE, 255) {
                        spin(p, &s, n, d.now_ms);
                    }
                }
            }
        }
        Scene::Shelf => parts(p, c, f, Sym::Tray, WHITE, tr("Rak"), &count_text(d.shelf.len()), WHITE),
        Scene::Messages | Scene::Tasks => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn parts(p: &mut Painter, c: &ContainerVisual, f: Frame, sym: Sym, tint: [u8; 3], name: &str, value: &str, value_tint: [u8; 3]) {
    let cy = f.h / 2.0;
    p.sym(c, sym, f.x0 + p.px(PAD + ICON / 2.0), cy, ICON, tint, 1.0);
    let right = f.x0 + f.w - p.px(PAD);
    let used = line(p, c, value, right, cy, f.w * 0.5, ink(TEXT, 500, 0.95).tint(value_tint).right());
    let x = f.x0 + p.px(PAD + ICON + GAP);
    line(p, c, name, x, cy, right - used - p.px(GAP) - x, ink(TEXT, 500, 0.98));
}

fn music(p: &mut Painter, c: &ContainerVisual, f: Frame, d: &Data, live: &mut Live) -> f32 {
    let right = f.x0 + f.w - p.px(PAD);
    let Some(m) = &d.media else { return right };
    let cy = f.h / 2.0;
    let side = p.px(ART).round();
    let at = ((f.x0 + p.px(PAD)).round(), (cy - side / 2.0).round());
    if let Ok(v) = p.comp.CreateContainerVisual() {
        let _ = c.Children().and_then(|k| k.InsertAtTop(&v));
        let _ = v.SetSize(Vector2 { X: side, Y: side });
        let _ = v.SetCenterPoint(Vector3 { X: side / 2.0, Y: side / 2.0, Z: 0.0 });
        let _ = v.SetOffset(Vector3 { X: at.0, Y: at.1, Z: 0.0 });
        picture(p, &v, m.small, Sym::Note, (0.0, 0.0), side / p.dpi, 5.0);
        live.cover = Some((v, (at.0, at.1, side, side)));
    }
    if !m.playing {
        p.sym(c, Sym::Pause, right - p.px(PAUSED / 2.0), cy, PAUSED, WHITE, SECOND);
        return right - p.px(PAUSED);
    }
    let prefs = crate::prefs::get();
    let style = prefs.visualizer;
    live.vis = style;
    let n = style.count();
    let (w, gap, h) = match style {
        VisStyle::Bars => (p.px(2.5), p.px(2.0), p.px(14.0)),
        VisStyle::Spectrum => (p.px(1.6), p.px(0.8), p.px(14.0)),
        VisStyle::Wave => (p.px(1.0), p.px(0.5), p.px(15.0)),
        VisStyle::Dots => (p.px(3.6), p.px(1.2), p.px(3.6)),
    };
    let left = right - n as f32 * w - (n as f32 - 1.0) * gap;
    let radius = if prefs.preset == Preset::Pixel { 0.0 } else { w / 2.0 };
    let tint = m.tint.unwrap_or(WHITE);
    for i in 0..n {
        if let Some(v) = p.rect(c, left + i as f32 * (w + gap), cy - h / 2.0, w, h, radius, rgb(tint, 240)) {
            let _ = v.SetCenterPoint(Vector3 { X: w / 2.0, Y: h / 2.0, Z: 0.0 });
            let at = if style == VisStyle::Dots { (0.7, 0.7) } else { (1.0, 0.3) };
            let _ = v.SetScale(Vector3 { X: at.0, Y: at.1, Z: 1.0 });
            live.bars.push(v);
        }
    }
    left
}

pub fn current_line(d: &Data) -> String {
    d.lyrics.lines.map_or(String::new(), |l| l.current(d.lyrics.pos_ms).unwrap_or("\u{266A}").to_string())
}

fn lyrics(p: &mut Painter, c: &ContainerVisual, f: Frame, d: &Data, live: &mut Live) {
    let right = music(p, c, f, d, live) - p.px(GAP);
    let left = f.x0 + p.px(PAD + ART + GAP);
    let max = (right - left).max(p.px(20.0));
    let shown = p.fit(&current_line(d), TEXT, 600, max);
    let spans = d.lyrics.lines.and_then(|l| l.index_at(d.lyrics.pos_ms).map(|i| verse::spans(l, i))).unwrap_or_default();
    let playing = d.media.as_ref().is_some_and(|m| m.playing);
    live.lyric = single(p, c, (&shown, &spans), (left, f.h / 2.0), TEXT, d.lyrics.pos_ms, playing);
}

fn device(title: &str, sub: &str) -> Sym {
    let t = title.to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| t.contains(k));
    if sub.contains(':') || has(&["disk", "usb", "drive"]) {
        Sym::Folder
    } else if t.contains("mouse") {
        Sym::Mouse
    } else if t.contains("keyb") {
        Sym::Keyboard
    } else if has(&["buds", "airpods", "headphone", "headset", "earphone", "wh-", "wf-", "jbl", "tws"]) {
        Sym::Headphones
    } else {
        Sym::Bluetooth
    }
}

fn pill(p: &mut Painter, c: &ContainerVisual, f: Frame, d: &Data) {
    let Some(v) = &d.pill else { return };
    let (sym, tint) = match v.kind {
        Kind::Reminder => (Sym::Bell, ORANGE),
        Kind::Notice | Kind::Info => (Sym::Info, v.swatch.unwrap_or(WHITE)),
        Kind::Update => (Sym::ArrowDown, GREEN),
        Kind::Device => (device(&v.title, &v.sub), WHITE),
    };
    parts(p, c, f, sym, tint, &v.title, &v.sub, WHITE);
}

pub fn pill_width(p: &Painter, title: &str, sub: &str) -> f32 {
    let words = p.measure(title, TEXT, 500) + if sub.is_empty() { 0.0 } else { p.measure(sub, TEXT, 500) + p.px(GAP) };
    (words + p.px(2.0 * PAD + ICON + GAP + 4.0)) / p.px(1.0)
}

fn charging(p: &mut Painter, c: &ContainerVisual, f: Frame, d: &Data) {
    let (cy, right) = (f.h / 2.0, f.x0 + f.w - p.px(PAD + 2.0));
    let (pct, _) = d.battery.unwrap_or((0, true));
    line(p, c, tr("Mengisi daya"), f.x0 + p.px(PAD + 4.0), cy, f.w * 0.5, ink(TEXT, 500, 0.98));
    let w = p.battery(c, right - p.px(24.0), cy, pct, true);
    line(p, c, &format!("{pct}%"), right - w - p.px(6.0), cy, f.w * 0.3, ink(TEXT, 500, 1.0).tint(GREEN).right());
}

fn glance_icon_w(p: &Painter, item: Glance) -> f32 {
    match item {
        Glance::Battery => (24.0 * p.px(1.0)).round(),
        Glance::Clock | Glance::Date | Glance::Agenda | Glance::Wifi => p.px(16.0),
        Glance::Greeting | Glance::System => 0.0,
    }
}

fn glance_icon(p: &mut Painter, c: &ContainerVisual, item: Glance, x: f32, cy: f32, d: &Data) -> f32 {
    match item {
        Glance::Battery => {
            let (pct, ch) = d.battery.unwrap_or((0, false));
            p.battery(c, x, cy, pct, ch)
        }
        Glance::Clock | Glance::Date | Glance::Agenda | Glance::Wifi => {
            let sym = match item {
                Glance::Clock => Sym::Clock,
                Glance::Wifi => Sym::Wifi,
                _ => Sym::Calendar,
            };
            p.sym(c, sym, x + p.px(8.0), cy, 15.0, WHITE, 0.9);
            p.px(16.0)
        }
        Glance::Greeting | Glance::System => 0.0,
    }
}

fn glance(p: &mut Painter, c: &ContainerVisual, f: Frame, d: &Data) {
    let cy = f.h / 2.0;
    let th = p.px(12.5) * 1.3;
    let ty = cy - th / 2.0;
    let mut left = f.x0 + p.px(14.0);
    let right = f.x0 + f.w - p.px(16.0);
    if crate::prefs::get().capsule_decor == Decor::Dot && !d.glance.is_empty() {
        let r = p.px(6.0);
        let a = crate::prefs::accent();
        p.rect(c, left, cy - r / 2.0, r, r, r / 2.0, rgb(a, 255));
        left += p.px(12.0);
    }
    match d.glance.as_slice() {
        [] => {}
        [(Glance::Greeting, text)] => {
            let max = right - left;
            let shown = p.fit(text, 12.5, 600, max);
            p.text(c, &shown, (left + right) / 2.0, ty, 12.5, 600, WHITE, 0.95, Anchor::Center, max + p.px(2.0));
        }
        [(item, text)] => {
            let iw = glance_icon(p, c, *item, left, cy, d);
            let max = right - (left + iw + p.px(10.0));
            let shown = p.fit(text, 12.5, 600, max);
            p.text(c, &shown, right, ty, 12.5, 600, WHITE, 0.95, Anchor::Right, max + p.px(2.0));
        }
        [(a, ta), (b, tb), ..] => {
            let mid = f.x0 + f.w / 2.0;
            let iw = glance_icon(p, c, *a, left, cy, d);
            let lx = if iw > 0.0 { left + iw + p.px(7.0) } else { left };
            let lmax = (mid - p.px(5.0) - lx).max(0.0);
            let ls = p.fit(ta, 12.5, 600, lmax);
            p.text(c, &ls, lx, ty, 12.5, 600, WHITE, 0.95, Anchor::Left, lmax + p.px(2.0));
            let bw = glance_icon_w(p, *b);
            let rmax = (right - mid - p.px(5.0) - if bw > 0.0 { bw + p.px(7.0) } else { 0.0 }).max(0.0);
            let rs = p.fit(tb, 12.5, 600, rmax);
            let tw = p.measure(&rs, 12.5, 600);
            p.text(c, &rs, right, ty, 12.5, 600, WHITE, 0.95, Anchor::Right, rmax + p.px(2.0));
            if bw > 0.0 {
                glance_icon(p, c, *b, right - tw - p.px(7.0) - bw, cy, d);
            }
        }
    }
}
