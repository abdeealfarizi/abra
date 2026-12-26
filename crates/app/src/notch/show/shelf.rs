use super::{button, button_w, flat, main, plain, spot, Gone, Patch, Show};
use crate::motion::{self, Move, BOUNCE, SOFT};
use crate::notch::draw::{clip, Painter, WHITE};
use crate::notch::views::{count_text, ink, line, rgb, within, Action, Data, FileView, Frame, Region, SECOND};
use crate::prefs::tr;
use nacre_core::notch::fan::{self, Pose, CARD};
use nacre_core::symbols::Sym;
use windows::UI::Color;
use windows::UI::Composition::{CompositionBackfaceVisibility, CompositionBorderMode, ContainerVisual, DropShadow};
use windows_numerics::{Matrix4x4, Vector2, Vector3};

pub const CODE: f32 = 80.0;
pub const TURNED: f32 = 1.16;
const TURNED_Y: f32 = -6.0;
const TOP: f32 = 24.0;
const FAN_H: f32 = 160.0;
const ROUND: f32 = 13.0;
const DEPTH: f32 = 700.0;
const EDGE: f32 = 18.0;
const FOOT: f32 = 16.0;
const ICON: f32 = 56.0;
const PAPER: [u8; 3] = [0xf4, 0xf4, 0xf6];
const PEN: [u8; 3] = [0x1d, 0x1d, 0x1f];
const MOVE_MS: u32 = 450;

struct Leaf {
    path: String,
    face: String,
    back: String,
    c: ContainerVisual,
    turn: ContainerVisual,
    front: ContainerVisual,
    rear: ContainerVisual,
    shade: DropShadow,
    pose: Option<Pose>,
    turned: bool,
}

pub struct Shelf {
    fan: Patch,
    foot: Patch,
    leaves: Vec<Leaf>,
    gone: Gone,
    order: Vec<String>,
    span: (f32, f32),
}

impl Leaf {
    fn new(p: &Painter, path: &str, at: (f32, f32)) -> windows_core::Result<Leaf> {
        let (w, h) = (p.px(CARD.0).round(), p.px(CARD.1).round());
        let mid = spot(w / 2.0, h / 2.0);
        let c = p.comp.CreateContainerVisual()?;
        c.SetSize(Vector2 { X: w, Y: h })?;
        c.SetOffset(spot(at.0, at.1))?;
        c.SetCenterPoint(mid)?;
        let stand = p.comp.CreateContainerVisual()?;
        let d = p.px(DEPTH);
        stand.SetTransformMatrix(Matrix4x4 { M11: 1.0, M22: 1.0, M33: 1.0, M44: 1.0, M31: mid.X / d, M32: mid.Y / d, M34: -1.0 / d, ..Default::default() })?;
        c.Children()?.InsertAtTop(&stand)?;
        let turn = p.comp.CreateContainerVisual()?;
        turn.SetSize(Vector2 { X: w, Y: h })?;
        turn.SetCenterPoint(mid)?;
        turn.SetRotationAxis(Vector3 { X: 0.0, Y: 1.0, Z: 0.0 })?;
        stand.Children()?.InsertAtTop(&turn)?;
        let under = p.comp.CreateSpriteVisual()?;
        let shade = p.comp.CreateDropShadow()?;
        shade.SetColor(Color { A: 255, R: 0, G: 0, B: 0 })?;
        under.SetSize(Vector2 { X: w, Y: h })?;
        under.SetShadow(&shade)?;
        turn.Children()?.InsertAtBottom(&under)?;
        let side = |back: bool| -> windows_core::Result<ContainerVisual> {
            let v = p.comp.CreateContainerVisual()?;
            v.SetSize(Vector2 { X: w, Y: h })?;
            v.SetClip(&clip(&p.comp, w, h, p.px(ROUND))?)?;
            v.SetBackfaceVisibility(CompositionBackfaceVisibility::Hidden)?;
            v.SetBorderMode(CompositionBorderMode::Soft)?;
            if back {
                v.SetCenterPoint(mid)?;
                v.SetRotationAxis(Vector3 { X: 0.0, Y: 1.0, Z: 0.0 })?;
                v.SetRotationAngleInDegrees(180.0)?;
            }
            turn.Children()?.InsertAtTop(&v)?;
            Ok(v)
        };
        let (front, rear) = (side(false)?, side(true)?);
        Ok(Leaf { path: path.to_string(), face: String::new(), back: String::new(), c, turn, front, rear, shade, pose: None, turned: false })
    }

    fn paint(&mut self, p: &mut Painter, file: &FileView) {
        let key = file.art.map_or("kosong", |a| if a.full { "isi" } else { "ikon" }).to_string();
        if key == self.face {
            return;
        }
        self.face = key;
        let c = self.front.clone();
        let _ = c.Children().and_then(|k| k.RemoveAll());
        let (w, h) = (p.px(CARD.0).round(), p.px(CARD.1).round());
        p.rect(&c, 0.0, 0.0, w, h, 0.0, rgb(PAPER, 255));
        match file.art {
            Some(a) if a.full => drop(p.image(&c, &a.surface, 0.0, 0.0, w, h, 0.0)),
            Some(a) => {
                let (iw, ih) = within(&a.surface, p.px(ICON), p.px(ICON));
                p.image(&c, &a.surface, ((w - iw) / 2.0).round(), ((h - ih) / 2.0 - p.px(8.0)).round(), iw, ih, 0.0);
            }
            None => p.sym(&c, Sym::Doc, w / 2.0, h / 2.0 - p.px(8.0), 34.0, PEN, 0.45),
        }
        if let Some((ext, tint)) = fan::chip(file.name) {
            let (cw, ch) = ((p.measure(&ext, 11.0, 750) + p.px(14.0)).round(), p.px(19.0).round());
            let (x, y) = (p.px(9.0).round(), (h - p.px(9.0) - ch).round());
            p.rect(&c, x, y, cw, ch, p.px(7.0), rgb(tint, 255));
            line(p, &c, &ext, x + cw / 2.0, y + ch / 2.0, cw, ink(11.0, 750, 1.0).center());
        }
    }

    fn paint_back(&mut self, p: &mut Painter, d: &Data) {
        let Some(s) = &d.send else { return };
        let key = format!("{}{}{}", s.qr.is_some(), s.qr_px, s.title);
        if key == self.back {
            return;
        }
        self.back = key;
        let c = self.rear.clone();
        let _ = c.Children().and_then(|k| k.RemoveAll());
        let (w, h) = (p.px(CARD.0).round(), p.px(CARD.1).round());
        p.rect(&c, 0.0, 0.0, w, h, 0.0, rgb(WHITE, 255));
        if let Some(q) = s.qr {
            let side = s.qr_px / TURNED;
            p.image(&c, q, (w - side) / 2.0, p.px(8.0), side, side, 0.0);
        }
        line(p, &c, tr("Pindai"), w / 2.0, h - p.px(14.0), w, ink(11.0, 650, 1.0).tint(PEN).center());
    }

    fn settle(&mut self, p: &Painter, to: Pose, home: (f32, f32), turned: bool, picked: bool) {
        let _ = self.shade.SetBlurRadius(p.px(if picked { 34.0 } else { 22.0 }));
        let _ = self.shade.SetOffset(spot(0.0, p.px(if picked { 16.0 } else { 8.0 })));
        let _ = self.shade.SetOpacity(if picked { 0.55 } else { 0.4 });
        if self.turned != turned {
            self.turned = turned;
            let _ = motion::scalar_by(&p.comp, &self.turn, "RotationAngleInDegrees", None, if turned { 180.0 } else { 0.0 }, Move::new(MOVE_MS, 0, BOUNCE));
        }
        if self.pose == Some(to) {
            return;
        }
        if self.pose.replace(to).is_none() {
            let _ = motion::scalar_by(&p.comp, &self.c, "Opacity", Some(0.0), 1.0, Move::new(MOVE_MS / 2, 0, SOFT));
        }
        let by = Move::new(MOVE_MS, 0, BOUNCE);
        let _ = motion::scalar_by(&p.comp, &self.c, "Offset.X", None, home.0 + p.px(to.x), by);
        let _ = motion::scalar_by(&p.comp, &self.c, "Offset.Y", None, home.1 + p.px(to.y), by);
        let _ = motion::scalar_by(&p.comp, &self.c, "RotationAngleInDegrees", None, to.angle, by);
        let _ = motion::vec3_by(&p.comp, &self.c, "Scale", None, flat(to.scale), by);
    }
}

impl Shelf {
    pub fn new(p: &mut Painter, root: &ContainerVisual) -> windows_core::Result<Shelf> {
        Ok(Shelf { fan: Patch::new(&p.comp, root)?, foot: Patch::new(&p.comp, root)?, leaves: Vec::new(), gone: Gone::default(), order: Vec::new(), span: (0.0, 0.0) })
    }

    fn over(&self, p: Option<(f32, f32)>, tall: f32) -> bool {
        p.is_some_and(|(x, y)| x >= self.span.0 && x < self.span.1 && y >= 0.0 && y < tall)
    }

    fn deal(&mut self, p: &mut Painter, d: &Data, f: Frame) {
        let (n, pick) = (d.shelf.len(), d.rack.pick);
        let seen = fan::window(n, pick);
        let shown = d.shelf.get(seen.clone()).unwrap_or(&[]);
        let count = shown.len();
        let half = p.px((count as f32 - 1.0).max(0.0) * 41.0 + CARD.0 / 2.0 + 8.0);
        let mid = f.x0 + f.w / 2.0;
        self.span = if count == 0 { (0.0, 0.0) } else { (mid - half, mid + half) };
        let spread = self.over(d.mouse, p.px(FAN_H)) && !d.rack.flip;
        let home = ((mid - p.px(CARD.0) / 2.0).round(), p.px(TOP).round());
        self.gone.sweep(&self.fan.c);
        let (stay, leave): (Vec<Leaf>, Vec<Leaf>) = self.leaves.drain(..).partition(|l| shown.iter().any(|s| s.path == l.path));
        self.leaves = stay;
        for l in leave {
            let by = Move::new(MOVE_MS / 2, 0, SOFT);
            let _ = motion::scalar_by(&p.comp, &l.c, "Opacity", None, 0.0, by);
            let _ = motion::vec3_by(&p.comp, &l.c, "Scale", None, flat(0.8), by);
            self.gone.push(l.c);
        }
        self.fan.regions.clear();
        for (k, file) in shown.iter().enumerate() {
            let picked = pick == Some(seen.start + k);
            let turned = picked && d.rack.flip;
            let mut to = fan::pose(k, count, spread, picked);
            if turned {
                (to.y, to.scale) = (TURNED_Y, TURNED);
            }
            if !self.leaves.iter().any(|l| l.path == file.path) {
                let Ok(l) = Leaf::new(p, file.path, home) else { continue };
                let _ = self.fan.c.Children().and_then(|c| c.InsertAtTop(&l.c));
                self.leaves.push(l);
            }
            let Some(l) = self.leaves.iter_mut().find(|l| l.path == file.path) else { continue };
            l.paint(p, file);
            if turned {
                l.paint_back(p, d);
            }
            l.settle(p, to, home, turned, picked);
            let (w, h) = (p.px(CARD.0 * to.scale), p.px(CARD.1 * to.scale));
            let (cx, cy) = (mid + p.px(to.x), p.px(TOP + CARD.1 / 2.0 + to.y));
            let r = Region { x: cx - w / 2.0, y: cy - h / 2.0, w, h, action: Action::ShelfItem(seen.start + k), vis: None, fill: None };
            self.fan.regions.insert(if picked { 0 } else { self.fan.regions.first().is_some_and(|r| Some(r.action) == pick.map(Action::ShelfItem)) as usize }, r);
        }
        self.stack(shown.iter().enumerate().filter(|(k, _)| pick != Some(seen.start + k)).map(|(_, s)| s.path).chain(pick.and_then(|i| d.shelf.get(i)).map(|s| s.path)));
    }

    fn stack<'a>(&mut self, low_to_high: impl Iterator<Item = &'a str>) {
        let order: Vec<String> = low_to_high.map(str::to_string).collect();
        if order == self.order {
            return;
        }
        if let Ok(k) = self.fan.c.Children() {
            for path in &order {
                if let Some(l) = self.leaves.iter().find(|l| l.path == *path) {
                    let _ = k.Remove(&l.c);
                    let _ = k.InsertAtTop(&l.c);
                }
            }
        }
        self.order = order;
    }

    fn write(&mut self, p: &mut Painter, d: &Data, f: Frame) {
        let (n, flip, lost) = (d.shelf.len(), d.rack.flip, d.rack.lost);
        let name = d.rack.pick.and_then(|i| d.shelf.get(i)).map_or("", |s| s.name);
        let failed = d.send.as_ref().is_some_and(|s| s.error);
        let sub = if lost {
            tr("Berkas sudah tidak ada").to_string()
        } else if failed {
            tr("Sambungkan PC ke Wi-Fi dulu").to_string()
        } else if let Some(s) = d.send.as_ref().filter(|_| flip) {
            if s.done || s.frac > 0.0 { s.status.clone() } else { tr("Pindai dengan kamera HP").to_string() }
        } else {
            format!("{}. {}", count_text(n), tr("Seret keluar untuk memakai"))
        };
        let send = d.send_zone;
        self.foot.draw(p, format!("{n}{flip}{send}\u{1}{name}\u{1}{sub}"), |p, c, regions| {
            if n == 0 {
                let mid = f.x0 + f.w / 2.0;
                p.sym(c, Sym::Tray, mid, p.px(70.0), 36.0, WHITE, 0.9);
                line(p, c, tr("Rak kosong"), mid, p.px(118.0), f.w, ink(17.0, 650, 1.0).center());
                let hint = if lost { sub.as_str() } else { tr("Seret berkas ke Visor untuk menaruhnya di sini.") };
                line(p, c, hint, mid, p.px(142.0), f.w - p.px(2.0 * EDGE), ink(13.0, 500, SECOND).center());
                return;
            }
            let y = f.h - p.px(FOOT + super::BUTTON_H);
            let cy = y + p.px(super::BUTTON_H / 2.0);
            let mut right = f.x0 + f.w - p.px(EDGE);
            let mut keys = Vec::new();
            if flip {
                keys.push((tr("Selesai"), main(), Action::ShelfSend));
            } else {
                keys.push((tr("Ubah"), if send { plain() } else { main() }, Action::ShelfConvert));
                if send {
                    keys.push((tr("Kirim ke HP"), main(), Action::ShelfSend));
                }
            }
            for (label, look, action) in keys {
                right -= button_w(p, label).round();
                button(p, c, label, (right, y), 0.0, look, action, regions);
                right -= p.px(8.0);
            }
            let x = f.x0 + p.px(EDGE);
            line(p, c, name, x, cy - p.px(9.5), right - x, ink(15.0, 650, 1.0));
            line(p, c, &sub, x, cy + p.px(10.0), right - x, ink(12.5, 500, 0.66));
        });
    }
}

impl Show for Shelf {
    fn sync(&mut self, p: &mut Painter, d: &Data, f: Frame) {
        self.deal(p, d, f);
        self.write(p, d, f);
    }

    fn parts(&self) -> Vec<&Patch> {
        vec![&self.fan, &self.foot]
    }

    fn zone(&self, x: f32, y: f32) -> usize {
        self.over(Some((x, y)), self.leaves.first().and_then(|l| l.c.Size().ok()).map_or(0.0, |s| s.Y * FAN_H / CARD.1)) as usize
    }
}
