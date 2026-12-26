use super::{flat, Patch, Show};
use crate::motion::{self, Move, LIVELY, SOFT};
use crate::notch::draw::{white, Painter, WHITE};
use crate::notch::views::{ink, line, Action, Data, Frame, Region, FILL, INK};
use crate::prefs::tr;
use nacre_core::symbols::Sym;
use windows::UI::Composition::ContainerVisual;
use windows_numerics::Vector3;

const INSET: f32 = 16.0;
const GAP: f32 = 10.0;
const ROUND: f32 = 22.0;
const ICON: f32 = 30.0;
const STACK: (f32, f32, f32) = (-24.0, 11.0, 31.0);
const NEAR: f32 = 1.07;
const GROW_MS: u32 = 350;
const TURN_MS: u32 = 200;

struct Zone {
    id: usize,
    part: Patch,
    idle: ContainerVisual,
    lit: ContainerVisual,
    on: bool,
}

pub struct Zones {
    zones: Vec<Zone>,
}

fn face(p: &mut Painter, c: &ContainerVisual, r: (f32, f32, f32, f32), id: usize, on: bool) {
    let (sym, name, sub) = match id {
        0 => (Sym::Tray, tr("Simpan"), tr("taruh di Rak")),
        1 => (Sym::Phone, tr("Kirim ke HP"), tr("lewat kode QR")),
        _ => (Sym::Photo, tr("Ubah"), "JPG, PNG, ZIP"),
    };
    let (x, y, w, h) = r;
    let tint = if on { INK } else { WHITE };
    let (mid, cy, room) = (x + w / 2.0, y + h / 2.0, w - p.px(12.0));
    p.rect(c, x, y, w, h, p.px(ROUND), white(if on { 255 } else { FILL }));
    p.sym(c, sym, mid, cy + p.px(STACK.0), ICON, tint, 1.0);
    line(p, c, name, mid, cy + p.px(STACK.1), room, ink(15.0, 650, 1.0).tint(tint).center());
    line(p, c, sub, mid, cy + p.px(STACK.2), room, ink(12.0, 500, 0.7).tint(tint).center());
}

impl Zones {
    pub fn new(p: &mut Painter, root: &ContainerVisual, d: &Data, f: Frame) -> windows_core::Result<Zones> {
        let shown: Vec<usize> = (0..3).filter(|i| *i != 1 || d.send_zone).collect();
        let (pad, gap) = (p.px(INSET).round(), p.px(GAP).round());
        let n = shown.len() as f32;
        let (w, h) = (((f.w - 2.0 * pad - gap * (n - 1.0)) / n).floor(), f.h - 2.0 * pad);
        let mut zones = Vec::new();
        for (i, id) in shown.into_iter().enumerate() {
            let mut part = Patch::new(&p.comp, root)?;
            let (idle, lit) = (p.comp.CreateContainerVisual()?, p.comp.CreateContainerVisual()?);
            let x = f.x0 + pad + i as f32 * (w + gap);
            for (c, on) in [(&idle, false), (&lit, true)] {
                part.c.Children()?.InsertAtTop(c)?;
                c.SetCenterPoint(Vector3 { X: x + w / 2.0, Y: f.h / 2.0, Z: 0.0 })?;
                face(p, c, (x, pad, w, h), id, on);
            }
            lit.SetOpacity(0.0)?;
            part.regions = vec![Region { x: x - gap / 2.0, y: 0.0, w: w + gap, h: f.h, action: Action::Zone(id), vis: None, fill: None }];
            zones.push(Zone { id, part, idle, lit, on: false });
        }
        Ok(Zones { zones })
    }
}

impl Show for Zones {
    fn sync(&mut self, p: &mut Painter, d: &Data, _f: Frame) {
        for z in &mut self.zones {
            let on = d.drop_zone == Some(z.id);
            if on == z.on {
                continue;
            }
            z.on = on;
            let (size, turn) = (Move::new(GROW_MS, 0, LIVELY), Move::new(TURN_MS, 0, SOFT));
            for c in [&z.idle, &z.lit] {
                let _ = motion::vec3_by(&p.comp, c, "Scale", None, flat(if on { NEAR } else { 1.0 }), size);
            }
            let _ = motion::scalar_by(&p.comp, &z.lit, "Opacity", None, if on { 1.0 } else { 0.0 }, turn);
            if on {
                let _ = z.part.c.Parent().and_then(|r| r.Children()).and_then(|k| {
                    k.Remove(&z.part.c)?;
                    k.InsertAtTop(&z.part.c)
                });
            }
        }
    }

    fn parts(&self) -> Vec<&Patch> {
        self.zones.iter().map(|z| &z.part).collect()
    }
}
