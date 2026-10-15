//! Fills and strokes of a `usvg` path as display list paints.
//!
//! A fill's or a stroke's opacity is folded into a colour's alpha or a
//! gradient's stops; a pattern has no alpha of its own, so its opacity is
//! returned beside it for a group round the item.

use slideglance_draw::{
    Dash, Fill, GradientStop, LineCap, LineJoin, LinearGradient, Opacity, Paint, Pattern, Point,
    RadialGradient, Spread, Stops, Stroke,
};

use super::node::{Reader, affine, color, rect, rule};
use crate::ImageError;

impl Reader<'_> {
    /// `fill` as a display list fill, with the opacity a group round it
    /// must apply; `None` for a fill that paints nothing.
    pub(super) fn fill(
        &mut self,
        fill: &usvg::Fill,
    ) -> Result<Option<(Fill, Option<Opacity>)>, ImageError> {
        let opacity = fill.opacity().get();
        Ok(self.paint(fill.paint(), opacity)?.map(|(paint, faded)| {
            (
                Fill {
                    paint,
                    rule: rule(fill.rule()),
                },
                faded,
            )
        }))
    }

    /// `stroke` `width` px wide as a display list stroke, with the opacity a
    /// group round it must apply; `None` for a stroke that paints nothing.
    pub(super) fn stroke(
        &mut self,
        stroke: &usvg::Stroke,
        width: f64,
    ) -> Result<Option<(Stroke, Option<Opacity>)>, ImageError> {
        let Some((paint, faded)) = self.paint(stroke.paint(), stroke.opacity().get())? else {
            return Ok(None);
        };
        let mut out = Stroke::new(paint, width)?;
        out.cap = match stroke.linecap() {
            usvg::LineCap::Butt => LineCap::Butt,
            usvg::LineCap::Round => LineCap::Round,
            usvg::LineCap::Square => LineCap::Square,
        };
        out.join = match stroke.linejoin() {
            usvg::LineJoin::Miter | usvg::LineJoin::MiterClip => LineJoin::Miter,
            usvg::LineJoin::Round => LineJoin::Round,
            usvg::LineJoin::Bevel => LineJoin::Bevel,
        };
        out = out.with_miter_limit(f64::from(stroke.miterlimit().get()).max(1.0))?;
        // `usvg` repeats an odd list once and drops one adding up to zero.
        if let Some(lengths) = stroke.dasharray() {
            let lengths = lengths.iter().map(|&l| f64::from(l)).collect();
            out.dash = Dash::new(lengths, f64::from(stroke.dashoffset())).ok();
        }
        Ok(Some((out, faded)))
    }

    /// `paint` at `opacity`; `None` when it paints nothing.
    fn paint(
        &mut self,
        paint: &usvg::Paint,
        opacity: f32,
    ) -> Result<Option<(Paint, Option<Opacity>)>, ImageError> {
        if opacity <= 0.0 {
            return Ok(None);
        }
        Ok(Some(match paint {
            usvg::Paint::Color(c) => (Paint::Solid(color(*c, opacity)), None),
            usvg::Paint::LinearGradient(g) => {
                let stops = stops(g.stops(), opacity)?;
                let gradient = LinearGradient {
                    start: Point::new(f64::from(g.x1()), f64::from(g.y1())),
                    end: Point::new(f64::from(g.x2()), f64::from(g.y2())),
                    stops,
                    spread: spread(g.spread_method()),
                    transform: affine(g.transform()),
                };
                (Paint::Linear(Box::new(gradient)), None)
            }
            usvg::Paint::RadialGradient(g) => {
                let stops = stops(g.stops(), opacity)?;
                let radius = f64::from(g.r().get());
                if radius <= 0.0 {
                    // A radial gradient of no radius paints its last stop.
                    let last = stops.as_slice().last().map(|s| s.color);
                    return Ok(last.map(|c| (Paint::Solid(c), None)));
                }
                let mut gradient = RadialGradient::new(
                    Point::new(f64::from(g.cx()), f64::from(g.cy())),
                    radius,
                    Point::new(f64::from(g.fx()), f64::from(g.fy())),
                    f64::from(g.fr().get()),
                    stops,
                )?;
                gradient.spread = spread(g.spread_method());
                gradient.transform = affine(g.transform());
                (Paint::Radial(Box::new(gradient)), None)
            }
            usvg::Paint::Pattern(p) => {
                let content = self.group(p.root())?;
                let items = if content.items.is_empty() {
                    Vec::new()
                } else {
                    vec![slideglance_draw::Item::Group(content)]
                };
                let pattern = Pattern::new(rect(p.rect()), affine(p.transform()), items)?;
                let faded = (opacity < 1.0)
                    .then(|| Opacity::new(f64::from(opacity)))
                    .transpose()?;
                (Paint::Pattern(Box::new(pattern)), faded)
            }
        }))
    }
}

fn spread(method: usvg::SpreadMethod) -> Spread {
    match method {
        usvg::SpreadMethod::Pad => Spread::Pad,
        usvg::SpreadMethod::Reflect => Spread::Reflect,
        usvg::SpreadMethod::Repeat => Spread::Repeat,
    }
}

/// A gradient's stops, each stop's opacity times `opacity`.
fn stops(stops: &[usvg::Stop], opacity: f32) -> Result<Stops, ImageError> {
    Ok(Stops::new(
        stops
            .iter()
            .map(|s| GradientStop {
                offset: f64::from(s.offset().get()),
                color: color(s.color(), s.opacity().get() * opacity),
            })
            .collect(),
    )?)
}
