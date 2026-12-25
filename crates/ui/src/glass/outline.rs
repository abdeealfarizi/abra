use windows::Graphics::{IGeometrySource2D, IGeometrySource2D_Impl};
use windows::UI::Composition::{CompositionPath, CompositionPathGeometry, Compositor};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED};
use windows::Win32::Graphics::Direct2D::{D2D1CreateFactory, ID2D1Factory, ID2D1Geometry, D2D1_FACTORY_TYPE_MULTI_THREADED};
use windows::Win32::System::WinRT::Graphics::Direct2D::{IGeometrySource2DInterop, IGeometrySource2DInterop_Impl};
use windows_core::{implement, Interface, Ref, Result};
use windows_numerics::Vector2;

#[implement(IGeometrySource2D, IGeometrySource2DInterop)]
struct Source(ID2D1Geometry);

impl IGeometrySource2D_Impl for Source_Impl {}

impl IGeometrySource2DInterop_Impl for Source_Impl {
    fn GetGeometry(&self) -> Result<ID2D1Geometry> {
        Ok(self.0.clone())
    }

    fn TryGetGeometryUsingFactory(&self, _factory: Ref<ID2D1Factory>) -> Result<ID2D1Geometry> {
        Ok(self.0.clone())
    }
}

pub fn path(comp: &Compositor, start: (f32, f32), curves: &[[f32; 6]]) -> Result<CompositionPathGeometry> {
    let point = |x: f32, y: f32| Vector2 { X: x, Y: y };
    let shape = unsafe {
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None)?;
        let shape = factory.CreatePathGeometry()?;
        let pen = shape.Open()?;
        pen.BeginFigure(point(start.0, start.1), D2D1_FIGURE_BEGIN_FILLED);
        for [x1, y1, x2, y2, x3, y3] in curves.iter().copied() {
            pen.AddBezier(&D2D1_BEZIER_SEGMENT { point1: point(x1, y1), point2: point(x2, y2), point3: point(x3, y3) });
        }
        pen.EndFigure(D2D1_FIGURE_END_CLOSED);
        pen.Close()?;
        shape
    };
    let source: IGeometrySource2D = Source(shape.cast()?).into();
    comp.CreatePathGeometryWithPath(&CompositionPath::Create(&source)?)
}
