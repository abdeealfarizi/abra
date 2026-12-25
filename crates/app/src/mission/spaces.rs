use super::pane::{Feel, Pane};
use crate::label::Label;
use crate::prefs;
use nacre_core::display::Area;
use nacre_core::mission::{Bar, Rect, Spot, BIN, LABEL_PX, RING, RING_GAP};
use nacre_platform::text::Style;
use nacre_platform::wins::thumbnail::Live;
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::{GlassPanel, GlassParams};
use windows::core::w;
use windows::UI::Color;
use windows::UI::Composition::{CompositionStrokeCap, Compositor, ContainerVisual, ShapeVisual};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{DefWindowProcW, HTTRANSPARENT, WM_NCHITTEST};
use windows_core::Result;
use windows_numerics::{Vector2, Vector3};

const RING_RADIUS: f32 = 6.0;
const SHADE_H: f32 = 8.0;
const SHADE_INK: u8 = 58;
const RISE: f32 = 20.0;
const CROSS: f32 = 18.5;
const CROSS_LINE: f32 = 2.0;
const LABEL_INK: f32 = 0.85;

pub struct Guest {
    pub hwnd: isize,
    pub frame: Area,
    pub desk: usize,
}

#[derive(Clone, Copy)]
pub struct Desks<'a> {
    pub names: &'a [String],
    pub here: usize,
    pub guests: &'a [Guest],
}

struct Mini {
    desk: usize,
    part: Rect,
    live: Live,
}

pub struct Spaces {
    pub bar: Bar,
    layer: ContainerVisual,
    names: ContainerVisual,
    full: ContainerVisual,
    panel: GlassPanel,
    shade: ContainerVisual,
    bin: Option<Pane>,
    minis: Vec<Mini>,
    area: Area,
    dpi: f32,
    shut_h: f32,
    open_h: f32,
    grown: f32,
    lifted: f32,
}

pub fn outline(comp: &Compositor, r: Rect, radius: f32, line: f32, color: Color) -> Result<ShapeVisual> {
    let v = comp.CreateShapeVisual()?;
    let geo = comp.CreateRoundedRectangleGeometry()?;
    geo.SetOffset(Vector2 { X: line / 2.0, Y: line / 2.0 })?;
    geo.SetSize(Vector2 { X: (r.w - line).max(0.0), Y: (r.h - line).max(0.0) })?;
    geo.SetCornerRadius(Vector2 { X: (radius - line / 2.0).max(0.0), Y: (radius - line / 2.0).max(0.0) })?;
    let shape = comp.CreateSpriteShapeWithGeometry(&geo)?;
    shape.SetStrokeBrush(&comp.CreateColorBrushWithColor(color)?)?;
    shape.SetStrokeThickness(line)?;
    v.Shapes()?.Append(&shape)?;
    v.SetSize(Vector2 { X: r.w, Y: r.h })?;
    v.SetOffset(Vector3 { X: r.x, Y: r.y, Z: 0.0 })?;
    Ok(v)
}

#[allow(clippy::too_many_arguments)]
fn button(comp: &Compositor, r: Rect, fill: Color, rim: Color, ink: Color, arm: f32, line: f32, turned: bool) -> Result<ShapeVisual> {
    let v = comp.CreateShapeVisual()?;
    let half = r.w / 2.0;
    let geo = comp.CreateEllipseGeometry()?;
    geo.SetCenter(Vector2 { X: half, Y: half })?;
    geo.SetRadius(Vector2 { X: half - 0.5, Y: half - 0.5 })?;
    let disc = comp.CreateSpriteShapeWithGeometry(&geo)?;
    disc.SetFillBrush(&comp.CreateColorBrushWithColor(fill)?)?;
    disc.SetStrokeBrush(&comp.CreateColorBrushWithColor(rim)?)?;
    disc.SetStrokeThickness(1.0)?;
    v.Shapes()?.Append(&disc)?;
    let a = arm / 2.0;
    let strokes = if turned {
        let d = a * std::f32::consts::FRAC_1_SQRT_2;
        [((-d, -d), (d, d)), ((-d, d), (d, -d))]
    } else {
        [((-a, 0.0), (a, 0.0)), ((0.0, -a), (0.0, a))]
    };
    for (from, to) in strokes {
        let l = comp.CreateLineGeometry()?;
        l.SetStart(Vector2 { X: half + from.0, Y: half + from.1 })?;
        l.SetEnd(Vector2 { X: half + to.0, Y: half + to.1 })?;
        let s = comp.CreateSpriteShapeWithGeometry(&l)?;
        s.SetStrokeBrush(&comp.CreateColorBrushWithColor(ink)?)?;
        s.SetStrokeThickness(line)?;
        s.SetStrokeStartCap(CompositionStrokeCap::Round)?;
        s.SetStrokeEndCap(CompositionStrokeCap::Round)?;
        v.Shapes()?.Append(&s)?;
    }
    v.SetSize(Vector2 { X: r.w, Y: r.w })?;
    v.SetOffset(Vector3 { X: r.x, Y: r.y, Z: 0.0 })?;
    Ok(v)
}

unsafe extern "system" fn ghost_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

impl Spaces {
    pub fn new(comp: &Compositor, gfx: &Gfx, front: &Pane, area: Area, dpi: f32, bar: Bar, desks: &Desks) -> Result<Spaces> {
        let Desks { names, here, guests } = *desks;
        let look = prefs::spaces_look();
        let layer = comp.CreateContainerVisual()?;
        front.root()?.Children()?.InsertAtTop(&layer)?;
        let panel = GlassPanel::new(comp, &layer, prefs::apply(GlassParams::dark((area.w as f32, bar.height() * dpi), 0.0), &look))?;
        let shade = comp.CreateContainerVisual()?;
        let fade = comp.CreateSpriteVisual()?;
        let brush = comp.CreateLinearGradientBrush()?;
        brush.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        for (at, a) in [(0.0, SHADE_INK), (0.35, SHADE_INK / 3), (1.0, 0)] {
            brush.ColorStops()?.Append(&comp.CreateColorGradientStopWithOffsetAndColor(at, Color { A: a, R: 0, G: 0, B: 0 })?)?;
        }
        fade.SetBrush(&brush)?;
        fade.SetSize(Vector2 { X: area.w as f32, Y: SHADE_H * dpi })?;
        shade.Children()?.InsertAtTop(&fade)?;
        let (shut, full) = (comp.CreateContainerVisual()?, comp.CreateContainerVisual()?);
        for v in [&shade, &shut, &full] {
            layer.Children()?.InsertAtTop(v)?;
        }
        let small = bar.shut();
        let style = Style { px: (LABEL_PX * dpi).round() as i32, weight: 400 };
        for (i, name) in names.iter().enumerate() {
            let s = bar.space(i);
            for (b, host) in [(&small, &shut), (&bar, &full)] {
                if let Some(l) = Label::new(comp, gfx, name, &style, look.fg, (s.w + 16.0) * dpi) {
                    l.centered((s.x + s.w / 2.0) * dpi, b.label_y() * dpi)?;
                    l.sprite.SetOpacity(LABEL_INK)?;
                    host.Children()?.InsertAtTop(&l.sprite)?;
                }
            }
        }
        let scaled = |r: Rect| Rect { x: r.x * dpi, y: r.y * dpi, w: r.w * dpi, h: r.h * dpi };
        let ring = scaled(bar.space(here).grown(RING + RING_GAP));
        full.Children()?.InsertAtTop(&outline(comp, ring, RING_RADIUS * dpi, RING * dpi, prefs::accent_c(255))?)?;
        let tone = look.fg;
        let (fill, rim) = (Color { A: 28, R: 255, G: 255, B: 255 }, Color { A: 70, R: 255, G: 255, B: 255 });
        let ink = Color { A: 217, R: tone[0], G: tone[1], B: tone[2] };
        full.Children()?.InsertAtTop(&button(comp, scaled(bar.plus()), fill, rim, ink, CROSS * dpi, CROSS_LINE * dpi, false)?)?;
        let mut minis = Vec::new();
        for desk in 0..names.len() {
            if let Some(live) = Live::desktop(front.id(), area) {
                minis.push(Mini { desk, part: Rect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 }, live });
            }
            for g in guests.iter().filter(|g| g.desk == desk) {
                let Some(seen) = shared(g.frame, area) else { continue };
                let Some(live) = Live::of(front.id(), g.hwnd, Some(seen)) else { continue };
                let (w, h) = (area.w as f32, area.h as f32);
                minis.push(Mini { desk, part: Rect { x: (seen.x - area.x) as f32 / w, y: (seen.y - area.y) as f32 / h, w: seen.w as f32 / w, h: seen.h as f32 / h }, live });
            }
        }
        let bin = Pane::new(comp, w!("AbraMissionBin"), Some(ghost_proc), Feel::Ghost).ok();
        if let Some(b) = &bin {
            let side = BIN * dpi;
            let (disc, ink) = (Color { A: 235, R: 236, G: 236, B: 238 }, Color { A: 215, R: 0, G: 0, B: 0 });
            let face = button(comp, Rect { x: 0.0, y: 0.0, w: side, h: side }, disc, Color { A: 60, R: 0, G: 0, B: 0 }, ink, 9.0 * dpi, 1.6 * dpi, true)?;
            b.root()?.Children()?.InsertAtTop(&face)?;
        }
        let s = Spaces { bar: bar.shut(), layer, names: shut, full, panel, shade, bin, minis, area, dpi, shut_h: small.height(), open_h: bar.height(), grown: 0.0, lifted: 1.0 };
        s.settle()?;
        Ok(s)
    }

    pub fn pose(&mut self, grown: f32, lifted: f32) -> Result<()> {
        if (grown, lifted) == (self.grown, self.lifted) {
            return Ok(());
        }
        (self.grown, self.lifted) = (grown, lifted);
        self.settle()
    }

    fn settle(&self) -> Result<()> {
        let (d, g) = (self.dpi, self.grown);
        let (low, high) = (self.shut_h, self.open_h);
        let h = (low + (high - low) * g) * d;
        let up = -(self.lifted * (h + SHADE_H * d)).round();
        self.layer.SetOffset(Vector3 { X: 0.0, Y: up, Z: 0.0 })?;
        self.panel.set_rect(0.0, 0.0, self.area.w as f32, h.round())?;
        self.shade.SetOffset(Vector3 { X: 0.0, Y: h.round(), Z: 0.0 })?;
        self.names.SetOpacity(1.0 - g)?;
        self.full.SetOpacity(g)?;
        let rise = ((g - 1.0) * RISE * d).round();
        self.full.SetOffset(Vector3 { X: 0.0, Y: rise, Z: 0.0 })?;
        let seen = (g * (1.0 - self.lifted) * 255.0).round() as u8;
        for m in &self.minis {
            let s = self.bar.space(m.desk);
            let (x, y) = ((s.x + m.part.x * s.w) * d, (s.y + m.part.y * s.h) * d + rise + up);
            let (r, b) = (x + m.part.w * s.w * d, y + m.part.h * s.h * d);
            let (l, t) = (x.round() as i32, y.round() as i32);
            m.live.place(Area::new(l, t, (r.round() as i32 - l).max(1), (b.round() as i32 - t).max(1)), seen);
        }
        Ok(())
    }

    pub fn hit(&self, x: f32, y: f32, hover: Option<usize>) -> Option<Spot> {
        self.bar.hit(x / self.dpi, y / self.dpi, hover)
    }

    pub fn wakes(&self, y: f32) -> bool {
        !self.bar.open && y < self.bar.height() * self.dpi
    }

    pub fn point_bin(&self, at: Option<usize>) {
        let Some(b) = &self.bin else { return };
        let Some(i) = at.filter(|_| self.bar.open && self.bar.count > 1) else {
            b.hide();
            return;
        };
        let r = self.bar.bin(i);
        let side = (BIN * self.dpi).ceil() as i32;
        let _ = b.place(Area::new(self.area.x + (r.x * self.dpi).round() as i32, self.area.y + (r.y * self.dpi).round() as i32, side, side));
        b.show(None);
    }
}

fn shared(a: Area, b: Area) -> Option<Area> {
    let (l, t) = (a.x.max(b.x), a.y.max(b.y));
    let (r, m) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    (r > l && m > t).then(|| Area::new(l, t, r - l, m - t))
}
