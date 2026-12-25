use super::Win;
use nacre_core::settings::Look;
use nacre_core::symbols::{self, Sym};
use nacre_platform::text::{measure, render, snap, Style};
use windows::UI::Composition::{CompositionDrawingSurface, ContainerVisual, SpriteVisual};
use windows::UI::Composition::CompositionStretch;
use windows_numerics::{Vector2, Vector3};

pub type Box4 = (f32, f32, f32, f32);

pub const LEFT: f32 = 0.0;
pub const MIDDLE: f32 = 0.5;
pub const RIGHT: f32 = 1.0;

pub struct Tones {
    pub base: [u8; 3],
    pub card: [u8; 3],
    pub track: u8,
    pub knob_well: u8,
    pub button: u8,
    pub line: u8,
    pub raised: [u8; 3],
}

impl Tones {
    pub fn of(look: &Look) -> Tones {
        if look.dark {
            Tones { base: [30, 30, 32], card: [41, 41, 43], track: 44, knob_well: 46, button: 38, line: 24, raised: [56, 56, 60] }
        } else {
            Tones { base: [255; 3], card: [247; 3], track: 25, knob_well: 27, button: 20, line: 12, raised: [255; 3] }
        }
    }
}

fn cover(px: f32, py: f32, (x, y, w, h): Box4, r: f32) -> f32 {
    super::round_sdf(px, py, (x, y, w, h), r)
}

#[allow(clippy::too_many_arguments)]
fn puffed(w: u32, h: u32, body: Box4, r: f32, fill: [u8; 3], shade: f32, soft: f32, drop: f32) -> Vec<u8> {
    let mut out = vec![0u8; (w * h * 4) as usize];
    let under = (body.0, body.1 + drop, body.2, body.3);
    for (i, px) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((i as u32 % w) as f32 + 0.5, (i as u32 / w) as f32 + 0.5);
        let inside = (0.5 - cover(x, y, body, r)).clamp(0.0, 1.0);
        let away = (1.0 - (cover(x, y, under, r) + soft * 0.4) / (soft * 1.4)).clamp(0.0, 1.0);
        let dark = shade * away * away;
        let a = inside + dark * (1.0 - inside);
        for (v, c) in px.iter_mut().zip([fill[2], fill[1], fill[0]]) {
            *v = (c as f32 * inside).round() as u8;
        }
        px[3] = (a * 255.0).round() as u8;
    }
    out
}

fn tile(n: u32, r: f32, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = vec![0u8; (n * n * 4) as usize];
    let side = n as f32;
    for (i, px) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((i as u32 % n) as f32 + 0.5, (i as u32 / n) as f32 + 0.5);
        let a = (0.5 - cover(x, y, (0.0, 0.0, side, side), r)).clamp(0.0, 1.0);
        let up = 0.22 * (1.0 - y / side);
        for (v, c) in px.iter_mut().zip([rgb[2], rgb[1], rgb[0]]) {
            *v = ((c as f32 + (255.0 - c as f32) * up) * a).round() as u8;
        }
        px[3] = (a * 255.0).round() as u8;
    }
    out
}

impl Win {
    fn middle(&mut self, style: &Style) -> f32 {
        let key = (style.px, style.weight);
        if let Some(m) = self.mids.get(&key) {
            return *m;
        }
        let (w, h) = measure("H", style);
        let mut mid = h as f32 / 2.0;
        if let Some(b) = render("H", style, w + 2, h) {
            let inked = |r: &[u8]| r.iter().any(|v| *v > 96);
            let row = (b.w * 4).max(4) as usize;
            let first = b.bgra.chunks(row).position(inked);
            let last = b.bgra.chunks(row).rposition(inked);
            if let Some((a, z)) = first.zip(last) {
                mid = (a + z + 1) as f32 / 2.0;
            }
        }
        self.mids.insert(key, mid);
        mid
    }

    fn style(&self, size: f32, weight: i32) -> Style {
        Style { px: (size * self.dpi).round() as i32, weight }
    }

    pub fn wide(&self, s: &str, size: f32, weight: i32) -> f32 {
        measure(s, &self.style(size, weight)).0 as f32
    }

    pub fn fit(&self, s: &str, size: f32, weight: i32, room: f32) -> String {
        if self.wide(s, size, weight) <= room {
            return s.to_string();
        }
        let mut kept: Vec<char> = s.chars().collect();
        while kept.pop().is_some() {
            let t = format!("{}\u{2026}", kept.iter().collect::<String>().trim_end());
            if self.wide(&t, size, weight) <= room {
                return t;
            }
        }
        String::new()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn cap(&mut self, parent: &ContainerVisual, s: &str, x: f32, cy: f32, size: f32, weight: i32, rgb: [u8; 3], alpha: f32, side: f32) -> f32 {
        let style = self.style(size, weight);
        let mid = self.middle(&style);
        let Some((surf, w, h)) = self.surface(s, style.px, weight, rgb) else { return 0.0 };
        self.stamp(parent, &surf, (x - (w - 2) as f32 * side, cy - mid), (w as f32, h as f32), alpha);
        (w - 2) as f32
    }

    fn stamp(&self, parent: &ContainerVisual, s: &CompositionDrawingSurface, (x, y): (f32, f32), (w, h): (f32, f32), alpha: f32) -> Option<SpriteVisual> {
        let make = || -> windows_core::Result<SpriteVisual> {
            let b = self.comp.CreateSurfaceBrushWithSurface(s)?;
            b.SetStretch(CompositionStretch::None)?;
            let v = self.comp.CreateSpriteVisual()?;
            v.SetBrush(&b)?;
            v.SetSize(Vector2 { X: w, Y: h })?;
            v.SetOffset(Vector3 { X: snap(x), Y: snap(y), Z: 0.0 })?;
            v.SetOpacity(alpha)?;
            parent.Children()?.InsertAtTop(&v)?;
            Ok(v)
        };
        make().ok()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sym(&mut self, parent: &ContainerVisual, s: Sym, cx: f32, cy: f32, size: f32, rgb: [u8; 3], alpha: f32) {
        let n = ((size * self.dpi).round() as u32).max(5);
        let key = format!("sym|{s:?}|{n}|{rgb:?}");
        let hit = self.cache.get(&key).cloned();
        let (surf, w, h) = match hit {
            Some(v) => v,
            None => {
                let ink = |k: u32| symbols::crop_ink(&symbols::render(s, k, rgb), k, k);
                let Some((_, w0, h0)) = ink(n) else { return };
                let Some((px, w, h)) = ink((n * n).div_ceil(w0.max(h0).max(1))) else { return };
                let Ok(sf) = self.gfx.surface_from_bgra(w, h, &px) else { return };
                let v = (sf, w as i32, h as i32);
                self.cache.insert(key, v.clone());
                v
            }
        };
        self.stamp(parent, &surf, (cx - w as f32 / 2.0, cy - h as f32 / 2.0), (w as f32, h as f32), alpha);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn puff(&mut self, parent: &ContainerVisual, (x, y, w, h): Box4, r: f32, fill: [u8; 3], shade: f32, soft: f32, drop: f32) -> Option<SpriteVisual> {
        let m = (soft + drop).ceil();
        let (bw, bh) = (snap(w), snap(h));
        let (tw, th) = ((bw + 2.0 * m) as u32, (bh + 2.0 * m) as u32);
        let key = format!("puff|{tw}x{th}|{r}|{fill:?}|{shade}|{soft}");
        let s = self.thumb_surface(key, tw, th, || puffed(tw, th, (m, m, bw, bh), r, fill, shade, soft, drop))?;
        self.stamp(parent, &s, (snap(x) - m, snap(y) - m), (tw as f32, th as f32), 1.0)
    }

    pub fn tile(&mut self, parent: &ContainerVisual, x: f32, y: f32, side: f32, r: f32, rgb: [u8; 3]) {
        let n = snap(side).max(1.0) as u32;
        let Some(s) = self.thumb_surface(format!("tile|{n}|{r}|{rgb:?}"), n, n, || tile(n, r, rgb)) else { return };
        self.stamp(parent, &s, (x, y), (n as f32, n as f32), 1.0);
    }

    pub fn dot(&mut self, parent: &ContainerVisual, key: String, (cx, cy): (f32, f32), draw: impl FnOnce() -> (u32, Vec<u8>)) {
        let hit = self.cache.get(&key).cloned();
        let (surf, n) = match hit {
            Some((s, n, _)) => (s, n),
            None => {
                let (n, px) = draw();
                let Ok(s) = self.gfx.surface_from_bgra(n, n, &px) else { return };
                self.cache.insert(key, (s.clone(), n as i32, n as i32));
                (s, n as i32)
            }
        };
        let side = n as f32;
        self.stamp(parent, &surf, (cx - side / 2.0, cy - side / 2.0), (side, side), 1.0);
    }
}
