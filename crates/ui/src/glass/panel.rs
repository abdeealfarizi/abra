use super::effect_graph::backdrop_blur_brush;
use std::cell::Cell;
use windows::Foundation::{PropertyValue, TimeSpan};
use windows::UI::Color;
use windows::UI::Composition::{
    CompositionBrush, CompositionClip, CompositionColorBrush, CompositionDrawingSurface, CompositionObject, CompositionRoundedRectangleGeometry,
    CompositionStretch, ContainerVisual,
    Compositor, ExpressionAnimation, ShapeVisual, SpriteVisual,
};
use windows_core::{Interface, Result, HSTRING};
use windows_numerics::{Vector2, Vector3};

const HAIRLINE: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Full,
    Light,
    Solid,
}

#[derive(Clone, Copy)]
pub struct GlassParams {
    pub size: (f32, f32),
    pub radius: f32,
    pub blur_sigma: f32,
    pub saturation: f32,
    pub tint: Color,
    pub rim: Color,
    pub solid: Color,
}

impl GlassParams {
    pub fn light(size: (f32, f32), radius: f32) -> Self {
        GlassParams {
            size,
            radius,
            blur_sigma: 24.0,
            saturation: 1.7,
            tint: Color { A: 150, R: 246, G: 246, B: 248 },
            rim: Color { A: 26, R: 0, G: 0, B: 0 },
            solid: Color { A: 245, R: 236, G: 236, B: 240 },
        }
    }

    pub fn dark(size: (f32, f32), radius: f32) -> Self {
        GlassParams {
            tint: Color { A: 140, R: 30, G: 30, B: 34 },
            rim: Color { A: 40, R: 255, G: 255, B: 255 },
            solid: Color { A: 245, R: 32, G: 32, B: 36 },
            ..Self::light(size, radius)
        }
    }
}

pub struct GlassPanel {
    comp: Compositor,
    p: Cell<GlassParams>,
    tier: Cell<Tier>,
    blur: SpriteVisual,
    lens: SpriteVisual,
    tint: SpriteVisual,
    tint_brush: CompositionColorBrush,
    border: ShapeVisual,
    border_brush: CompositionColorBrush,
    clip_geo: CompositionRoundedRectangleGeometry,
    border_geo: CompositionRoundedRectangleGeometry,
}

fn inset(r: f32) -> f32 {
    (r - HAIRLINE / 2.0).max(0.0)
}

impl GlassPanel {
    pub fn new(comp: &Compositor, parent: &ContainerVisual, p: GlassParams) -> Result<GlassPanel> {
        let clip_geo = comp.CreateRoundedRectangleGeometry()?;
        clip_geo.SetCornerRadius(Vector2 { X: p.radius, Y: p.radius })?;
        let clip = comp.CreateGeometricClip()?;
        clip.SetGeometry(&clip_geo)?;
        let clip: CompositionClip = clip.cast()?;

        let blur = comp.CreateSpriteVisual()?;
        blur.SetClip(&clip)?;

        let lens = comp.CreateSpriteVisual()?;
        lens.SetOpacity(0.0)?;

        let tint = comp.CreateSpriteVisual()?;
        let tint_brush = comp.CreateColorBrushWithColor(p.tint)?;
        tint.SetBrush(&tint_brush)?;
        tint.SetClip(&clip)?;

        let border_geo = comp.CreateRoundedRectangleGeometry()?;
        border_geo.SetOffset(Vector2 { X: HAIRLINE / 2.0, Y: HAIRLINE / 2.0 })?;
        border_geo.SetCornerRadius(Vector2 { X: inset(p.radius), Y: inset(p.radius) })?;
        let border_shape = comp.CreateSpriteShapeWithGeometry(&border_geo)?;
        let border_brush = comp.CreateColorBrushWithColor(p.rim)?;
        border_shape.SetStrokeBrush(&border_brush)?;
        border_shape.SetStrokeThickness(HAIRLINE)?;
        let border = comp.CreateShapeVisual()?;
        border.Shapes()?.Append(&border_shape)?;

        let kids = parent.Children()?;
        kids.InsertAtTop(&blur)?;
        kids.InsertAtTop(&lens)?;
        kids.InsertAtTop(&tint)?;
        kids.InsertAtTop(&border)?;

        let panel = GlassPanel {
            comp: comp.clone(),
            p: Cell::new(p),
            tier: Cell::new(Tier::Solid),
            blur,
            lens,
            tint,
            tint_brush,
            border,
            border_brush,
            clip_geo,
            border_geo,
        };
        panel.apply_tier(Tier::Full)?;
        panel.set_rect(0.0, 0.0, p.size.0, p.size.1)?;
        Ok(panel)
    }

    pub fn tier(&self) -> Tier {
        self.tier.get()
    }

    pub fn set_tier(&self, tier: Tier) -> Result<()> {
        if tier == self.tier.get() && self.blur.Brush().is_ok() {
            return Ok(());
        }
        self.apply_tier(tier)
    }

    pub fn set_params(&self, p: GlassParams) -> Result<()> {
        let mut cur = self.p.get();
        cur.blur_sigma = p.blur_sigma;
        cur.saturation = p.saturation;
        cur.tint = p.tint;
        cur.rim = p.rim;
        cur.solid = p.solid;
        self.p.set(cur);
        self.tint_brush.SetColor(p.tint)?;
        self.border_brush.SetColor(p.rim)?;
        self.apply_tier(self.tier.get())
    }

    fn apply_tier(&self, tier: Tier) -> Result<()> {
        let p = self.p.get();
        let effect = match tier {
            Tier::Full => Some(backdrop_blur_brush(&self.comp, p.blur_sigma, p.saturation)),
            Tier::Light => Some(backdrop_blur_brush(&self.comp, p.blur_sigma * 0.5, p.saturation)),
            Tier::Solid => None,
        };
        let (brush, tier): (CompositionBrush, Tier) = match effect {
            Some(Ok(b)) => (b.cast()?, tier),
            _ => (self.comp.CreateColorBrushWithColor(p.solid)?.cast()?, Tier::Solid),
        };
        self.blur.SetBrush(&brush)?;
        self.tint.SetOpacity(if tier == Tier::Solid { 0.0 } else { 1.0 })?;
        self.tier.set(tier);
        Ok(())
    }

    pub fn set_lens(&self, image: &CompositionDrawingSurface, x: f32, y: f32, w: f32, h: f32) -> Result<()> {
        let brush = self.comp.CreateSurfaceBrushWithSurface(image)?;
        brush.SetStretch(CompositionStretch::None)?;
        self.lens.SetBrush(&brush)?;
        self.lens.SetSize(Vector2 { X: w, Y: h })?;
        self.lens.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })
    }

    pub fn clear_lens(&self) -> Result<()> {
        self.show_lens(false, 0)?;
        self.lens.SetBrush(None)
    }

    pub fn show_lens(&self, on: bool, ms: u32) -> Result<()> {
        let to = if on { 1.0 } else { 0.0 };
        if ms == 0 {
            self.lens.cast::<CompositionObject>()?.StopAnimation(&HSTRING::from("Opacity"))?;
            return self.lens.SetOpacity(to);
        }
        let fade = self.comp.CreateScalarKeyFrameAnimation()?;
        fade.InsertKeyFrame(1.0, to)?;
        fade.SetDuration(TimeSpan { Duration: ms as i64 * 10_000 })?;
        self.lens.cast::<CompositionObject>()?.StartAnimation(&HSTRING::from("Opacity"), &fade)
    }

    fn layers(&self) -> Result<[CompositionObject; 3]> {
        Ok([self.blur.cast()?, self.tint.cast()?, self.border.cast()?])
    }

    pub fn animate_rect(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, ratio: f32, period_ms: u32) -> Result<()> {
        let comp = &self.comp;
        let go = |obj: &CompositionObject, prop: &str, v: f32| -> Result<()> {
            let a = comp.CreateSpringScalarAnimation()?;
            a.SetDampingRatio(ratio)?;
            a.SetPeriod(TimeSpan { Duration: period_ms as i64 * 10_000 })?;
            a.SetFinalValue(&PropertyValue::CreateSingle(v)?.cast::<windows::Foundation::IReference<f32>>()?)?;
            obj.StartAnimation(&HSTRING::from(prop), &a)
        };
        for o in self.layers()? {
            go(&o, "Size.X", w)?;
            go(&o, "Size.Y", h)?;
            go(&o, "Offset.X", x)?;
            go(&o, "Offset.Y", y)?;
        }
        let g: CompositionObject = self.clip_geo.cast()?;
        go(&g, "Size.X", w)?;
        go(&g, "Size.Y", h)?;
        go(&g, "CornerRadius.X", radius)?;
        go(&g, "CornerRadius.Y", radius)?;
        let b: CompositionObject = self.border_geo.cast()?;
        go(&b, "Size.X", (w - HAIRLINE).max(0.0))?;
        go(&b, "Size.Y", (h - HAIRLINE).max(0.0))?;
        go(&b, "CornerRadius.X", inset(radius))?;
        go(&b, "CornerRadius.Y", inset(radius))?;
        let mut p = self.p.get();
        p.radius = radius;
        self.p.set(p);
        Ok(())
    }

    pub fn bind_x_width(&self, make: &dyn Fn(&str) -> Result<ExpressionAnimation>, x_expr: &str, w_expr: &str) -> Result<()> {
        let (x, w) = (make(x_expr)?, make(w_expr)?);
        let border_w = make(&format!("({w_expr}) - {HAIRLINE}"))?;
        for o in self.layers()? {
            o.StartAnimation(&HSTRING::from("Offset.X"), &x)?;
            o.StartAnimation(&HSTRING::from("Size.X"), &w)?;
        }
        let g: CompositionObject = self.clip_geo.cast()?;
        g.StartAnimation(&HSTRING::from("Size.X"), &w)?;
        let b: CompositionObject = self.border_geo.cast()?;
        b.StartAnimation(&HSTRING::from("Size.X"), &border_w)?;
        Ok(())
    }

    pub fn set_radius(&self, r: f32) -> Result<()> {
        self.clip_geo.SetCornerRadius(Vector2 { X: r, Y: r })?;
        self.border_geo.SetCornerRadius(Vector2 { X: inset(r), Y: inset(r) })?;
        let mut p = self.p.get();
        p.radius = r;
        self.p.set(p);
        Ok(())
    }

    pub fn set_rect(&self, x: f32, y: f32, w: f32, h: f32) -> Result<()> {
        let size = Vector2 { X: w, Y: h };
        let at = Vector3 { X: x, Y: y, Z: 0.0 };
        self.blur.SetSize(size)?;
        self.blur.SetOffset(at)?;
        self.tint.SetSize(size)?;
        self.tint.SetOffset(at)?;
        self.border.SetSize(size)?;
        self.border.SetOffset(at)?;
        self.clip_geo.SetSize(size)?;
        self.border_geo.SetSize(Vector2 { X: (w - HAIRLINE).max(0.0), Y: (h - HAIRLINE).max(0.0) })?;
        Ok(())
    }
}

pub fn add_panel(comp: &Compositor, parent: &ContainerVisual, p: GlassParams) -> Result<()> {
    GlassPanel::new(comp, parent, p)?;
    Ok(())
}
