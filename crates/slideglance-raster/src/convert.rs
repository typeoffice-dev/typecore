//! The display list's geometry and styles as the engine states them.

use slideglance_color::ResolvedColor;
use slideglance_draw::{
    Affine, FillRule, GradientStop, LineCap, LineJoin, Path, Rect, Spread, Stroke,
};
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo;
use vello_cpu::peniko::{ColorStop, Extend, Fill};

/// The display list's map as `kurbo`'s.
pub(crate) fn affine(at: Affine) -> kurbo::Affine {
    kurbo::Affine::new(at.matrix())
}

pub(crate) fn path(path: &Path) -> kurbo::BezPath {
    path.to_kurbo()
}

pub(crate) fn rect(r: Rect) -> kurbo::Rect {
    kurbo::Rect::new(r.x, r.y, r.right(), r.bottom())
}

pub(crate) fn rect_path(r: Rect) -> kurbo::BezPath {
    kurbo::Shape::to_path(&rect(r), 0.1)
}

pub(crate) fn fill_rule(rule: FillRule) -> Fill {
    match rule {
        FillRule::NonZero => Fill::NonZero,
        FillRule::EvenOdd => Fill::EvenOdd,
    }
}

pub(crate) fn extend(spread: Spread) -> Extend {
    match spread {
        Spread::Pad => Extend::Pad,
        Spread::Reflect => Extend::Reflect,
        Spread::Repeat => Extend::Repeat,
    }
}

/// A colour of 8-bit sRGB channels and an alpha from 0 to 1, the alpha
/// kept unquantised until the engine composites.
pub(crate) fn color(c: ResolvedColor) -> AlphaColor<Srgb> {
    let channel = |v: u8| f32::from(v) / 255.0;
    AlphaColor::new([
        channel(c.rgb.r),
        channel(c.rgb.g),
        channel(c.rgb.b),
        c.alpha.clamp(0.0, 1.0) as f32,
    ])
}

pub(crate) fn stops(stops: &[GradientStop]) -> Vec<ColorStop> {
    stops
        .iter()
        .map(|s| ColorStop::from((s.offset as f32, color(s.color))))
        .collect()
}

/// `stroke`'s geometry: width, caps, joins, miter limit and dashes. An
/// odd dash list is repeated once, as SVG states.
pub(crate) fn stroke(stroke: &Stroke) -> kurbo::Stroke {
    let cap = match stroke.cap {
        LineCap::Butt => kurbo::Cap::Butt,
        LineCap::Round => kurbo::Cap::Round,
        LineCap::Square => kurbo::Cap::Square,
    };
    let join = match stroke.join {
        LineJoin::Miter => kurbo::Join::Miter,
        LineJoin::Round => kurbo::Join::Round,
        LineJoin::Bevel => kurbo::Join::Bevel,
    };
    let mut out = kurbo::Stroke::new(stroke.width())
        .with_caps(cap)
        .with_join(join)
        .with_miter_limit(stroke.miter_limit());
    if let Some(dash) = &stroke.dash {
        let mut lengths = dash.lengths().to_vec();
        if lengths.len() % 2 == 1 {
            lengths.extend_from_within(..);
        }
        out = out.with_dashes(dash.offset(), lengths);
    }
    out
}
