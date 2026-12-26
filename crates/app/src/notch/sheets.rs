use super::draw::{white, Painter};
use super::show::{button, button_w, main, plain, BUTTON_H};
use super::views::{bar, ink, line, picture, rgb, round_icon, Action, Data, Frame, Region, BLUE, FILL, FILL_STRONG, GREEN, SECOND, THIRD};
use crate::prefs::tr;
use nacre_core::notch::scene::PAD;
use nacre_core::notch::state::{Sheet, CODE};
use nacre_core::notch::typeset;
use nacre_core::quick::Op;
use nacre_core::symbols::Sym;
use windows::UI::Composition::{CompositionDrawingSurface, ContainerVisual};

const CODE_PAD: f32 = 7.0;
pub const CODE_INK: f32 = CODE - 2.0 * CODE_PAD;

pub fn draw(p: &mut Painter, c: &ContainerVisual, s: Sheet, f: Frame, d: &Data, regions: &mut Vec<Region>) {
    match s {
        Sheet::Send => send(p, c, f, d, regions),
        Sheet::Convert => convert(p, c, f, d, regions),
        Sheet::Code => code(p, c, f, d, regions),
    }
}

fn square(p: &Painter, c: &ContainerVisual, f: Frame, qr: Option<&CompositionDrawingSurface>, px: f32) -> f32 {
    let (x, y, s) = (f.x0 + p.px(PAD), p.px(PAD), p.px(CODE));
    p.rect(c, x, y, s, s, p.px(14.0), white(255));
    if let Some(q) = qr {
        p.place(c, q, x + (s - px) / 2.0, y + (s - px) / 2.0, px, px, 1.0);
    }
    x + s + p.px(16.0)
}

fn send(p: &mut Painter, c: &ContainerVisual, f: Frame, d: &Data, regions: &mut Vec<Region>) {
    let Some(s) = &d.send else { return };
    let end = f.x0 + f.w - p.px(16.0);
    if s.error {
        let x = f.x0 + p.px(20.0);
        line(p, c, tr("Kirim tidak bisa dimulai"), x, p.px(52.0), end - x, ink(16.0, 700, 1.0));
        line(p, c, tr("Sambungkan PC ke Wi-Fi dulu"), x, p.px(74.0), end - x, ink(12.5, 500, SECOND));
        button(p, c, tr("Tutup"), (x, p.px(96.0)), 0.0, plain(), Action::SheetClose, regions);
        return;
    }
    let x = square(p, c, f, s.qr, s.qr_px);
    let head = if s.done { tr("Terkirim") } else { tr("Pindai dengan kamera HP") };
    line(p, c, head, x, p.px(30.0), end - x, ink(16.0, 700, 1.0));
    line(p, c, &s.title, x, p.px(51.0), end - x, ink(12.5, 500, SECOND));
    if s.frac > 0.0 || s.done {
        bar(p, c, x, p.px(74.0), end - x, Some(if s.done { 1.0 } else { s.frac }), rgb(if s.done { GREEN } else { BLUE }, 255));
        line(p, c, &s.status, x, p.px(90.0), end - x, ink(12.0, 500, SECOND));
    } else {
        line(p, c, tr("HP dan PC harus di Wi-Fi yang sama"), x, p.px(68.0), end - x, ink(12.5, 500, SECOND));
    }
    button(p, c, if s.done { tr("Selesai") } else { tr("Batal") }, (x, p.px(PAD + CODE - BUTTON_H)), 0.0, if s.done { main() } else { plain() }, Action::SheetClose, regions);
}

fn code(p: &mut Painter, c: &ContainerVisual, f: Frame, d: &Data, regions: &mut Vec<Region>) {
    let Some(q) = &d.qr else { return };
    let end = f.x0 + f.w - p.px(16.0);
    let x = square(p, c, f, q.surface, q.px);
    line(p, c, tr("Pindai dengan kamera HP"), x, p.px(30.0), end - x, ink(16.0, 700, 1.0));
    let room = end - x;
    let measure = |s: &str| p.measure(s, 12.5, 500);
    let lines = if q.text.contains(' ') { typeset::wrap(q.text, room, 3, measure) } else { typeset::chop(q.text, room, 3, measure) };
    for (i, l) in lines.iter().enumerate() {
        line(p, c, l, x, p.px(51.0 + 17.0 * i as f32), room, ink(12.5, 500, SECOND));
    }
    button(p, c, tr("Tutup"), (x, p.px(PAD + CODE - BUTTON_H)), 0.0, plain(), Action::SheetClose, regions);
}

pub fn chip(op: Op) -> &'static str {
    match op {
        Op::Half => tr("Kecilkan 50%"),
        Op::Jpg => tr("Jadikan JPG"),
        Op::Png => tr("Jadikan PNG"),
        Op::Zip => tr("Jadikan ZIP"),
    }
}

fn convert(p: &mut Painter, c: &ContainerVisual, f: Frame, d: &Data, regions: &mut Vec<Region>) {
    let Some(q) = &d.quick else { return };
    let (left, end) = (f.x0 + p.px(PAD), f.x0 + f.w - p.px(PAD));
    let cy = p.px(PAD + 22.0);
    picture(p, c, q.art, Sym::Doc, (left, p.px(PAD)), 44.0, if q.art.is_some() { 0.0 } else { 9.0 });
    round_icon(p, c, (Sym::Cross, 14.0), (end - p.px(16.0), cy), None, Action::SheetClose, regions);
    let x = left + p.px(56.0);
    let room = end - p.px(40.0) - x;
    line(p, c, &q.name, x, cy - p.px(9.0), room, ink(16.0, 700, 1.0));
    let sub = if q.status.is_empty() { tr("File asli tidak berubah") } else { &q.status };
    line(p, c, sub, x, cy + p.px(10.5), room, ink(12.5, 500, SECOND));
    let mut at = left;
    for op in Op::ALL.iter().enumerate().filter(|(i, _)| q.ops.contains(&(*i as u8))) {
        let (i, op) = (op.0 as u8, *op.1);
        let y = p.px(PAD + 44.0 + 12.0);
        if q.busy.is_some() {
            let (w, h) = (button_w(p, chip(op)), p.px(BUTTON_H));
            p.rect(c, at, y, w, h, h / 2.0, white(if q.busy == Some(i) { FILL_STRONG } else { FILL }));
            line(p, c, chip(op), at + w / 2.0, y + h / 2.0, w, ink(13.5, 650, if q.busy == Some(i) { 0.95 } else { THIRD }).center());
            at += w + p.px(6.0);
        } else {
            at += button(p, c, chip(op), (at, y), 0.0, plain(), Action::QuickOp(i), regions) + p.px(6.0);
        }
    }
}
