//! Fills, strokes and the gradient and pattern definitions they name.
//!
//! Every gradient and pattern is written in `userSpaceOnUse` units: the
//! display list states paints in the user space of the item they paint,
//! which is the space SVG resolves such a definition in when an element
//! references it.

use std::fmt::Write as _;

use typecore_draw::{
    Affine, EdgeMode, Fill, FillRule, LineCap, LineJoin, Paint, Spread, Stops, Stroke,
};

use crate::error::SvgError;
use crate::fmt::Num;
use crate::writer::Writer;

impl Writer<'_> {
    /// The ` fill="…"` attributes of `fill`, or ` fill="none"`.
    pub(crate) fn fill_attrs(
        &mut self,
        out: &mut String,
        fill: Option<&Fill>,
    ) -> Result<(), SvgError> {
        let Some(fill) = fill else {
            out.push_str(" fill=\"none\"");
            return Ok(());
        };
        let (value, opacity) = self.paint(&fill.paint)?;
        let _ = write!(out, " fill=\"{value}\"");
        if let Some(opacity) = opacity {
            let _ = write!(out, " fill-opacity=\"{}\"", Num(opacity));
        }
        if fill.rule == FillRule::EvenOdd {
            out.push_str(" fill-rule=\"evenodd\"");
        }
        Ok(())
    }

    /// The ` stroke…="…"` attributes of `stroke`; nothing for none, SVG's
    /// default, and for one of no width, which SVG draws as none.
    pub(crate) fn stroke_attrs(
        &mut self,
        out: &mut String,
        stroke: Option<&Stroke>,
    ) -> Result<(), SvgError> {
        let Some(stroke) = stroke.filter(|s| s.width() > 0.0) else {
            return Ok(());
        };
        let (value, opacity) = self.paint(&stroke.paint)?;
        let _ = write!(
            out,
            " stroke=\"{value}\" stroke-width=\"{}\"",
            Num(stroke.width())
        );
        if let Some(opacity) = opacity {
            let _ = write!(out, " stroke-opacity=\"{}\"", Num(opacity));
        }
        match stroke.cap {
            LineCap::Butt => {}
            LineCap::Round => out.push_str(" stroke-linecap=\"round\""),
            LineCap::Square => out.push_str(" stroke-linecap=\"square\""),
        }
        match stroke.join {
            LineJoin::Miter => {}
            LineJoin::Round => out.push_str(" stroke-linejoin=\"round\""),
            LineJoin::Bevel => out.push_str(" stroke-linejoin=\"bevel\""),
        }
        if stroke.join == LineJoin::Miter && stroke.miter_limit() != 4.0 {
            let _ = write!(out, " stroke-miterlimit=\"{}\"", Num(stroke.miter_limit()));
        }
        if let Some(dash) = &stroke.dash {
            out.push_str(" stroke-dasharray=\"");
            for (i, length) in dash.lengths().iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                let _ = write!(out, "{}", Num(*length));
            }
            out.push('"');
            if dash.offset() != 0.0 {
                let _ = write!(out, " stroke-dashoffset=\"{}\"", Num(dash.offset()));
            }
        }
        Ok(())
    }

    /// ` shape-rendering="crispEdges"` for crisp edges.
    pub(crate) fn edge_attr(out: &mut String, edges: EdgeMode) {
        if edges == EdgeMode::Crisp {
            out.push_str(" shape-rendering=\"crispEdges\"");
        }
    }

    /// The value of a `fill` or `stroke` attribute for `paint`, with the
    /// opacity to write beside it (a solid colour's alpha below one).
    fn paint(&mut self, paint: &Paint) -> Result<(String, Option<f64>), SvgError> {
        Ok(match paint {
            Paint::Solid(color) => (
                color.rgb.to_hex_upper(),
                (color.alpha < 1.0).then_some(color.alpha),
            ),
            Paint::Linear(g) => {
                let id = self.mint("g");
                let mut def = String::new();
                let _ = write!(
                    def,
                    "<linearGradient id=\"{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"",
                    Num(g.start.x),
                    Num(g.start.y),
                    Num(g.end.x),
                    Num(g.end.y)
                );
                spread_and_transform(&mut def, g.spread, g.transform, "gradientTransform");
                def.push('>');
                stops(&mut def, &g.stops);
                def.push_str("</linearGradient>");
                self.defs.push_str(&def);
                (format!("url(#{id})"), None)
            }
            Paint::Radial(g) => {
                let id = self.mint("g");
                let mut def = String::new();
                let (c, f) = (g.center(), g.focus());
                let _ = write!(
                    def,
                    "<radialGradient id=\"{id}\" gradientUnits=\"userSpaceOnUse\" cx=\"{}\" cy=\"{}\" r=\"{}\" fx=\"{}\" fy=\"{}\"",
                    Num(c.x),
                    Num(c.y),
                    Num(g.radius()),
                    Num(f.x),
                    Num(f.y)
                );
                if g.focus_radius() != 0.0 {
                    let _ = write!(def, " fr=\"{}\"", Num(g.focus_radius()));
                }
                spread_and_transform(&mut def, g.spread, g.transform, "gradientTransform");
                def.push('>');
                stops(&mut def, &g.stops);
                def.push_str("</radialGradient>");
                self.defs.push_str(&def);
                (format!("url(#{id})"), None)
            }
            Paint::Pattern(p) => {
                let id = self.mint("p");
                let tile = p.tile();
                let mut def = String::new();
                let _ = write!(
                    def,
                    "<pattern id=\"{id}\" patternUnits=\"userSpaceOnUse\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"",
                    Num(tile.x),
                    Num(tile.y),
                    Num(tile.width),
                    Num(tile.height)
                );
                spread_and_transform(&mut def, Spread::Pad, p.transform, "patternTransform");
                def.push('>');
                // The tile's items are written before the pattern itself
                // lands in the definitions, so a paint inside the tile
                // defines itself first.
                self.items(&mut def, &p.items)?;
                def.push_str("</pattern>");
                self.defs.push_str(&def);
                (format!("url(#{id})"), None)
            }
        })
    }
}

/// ` spreadMethod` (when not pad) and the transform attribute named `name`
/// (when not the identity).
fn spread_and_transform(out: &mut String, spread: Spread, transform: Affine, name: &str) {
    match spread {
        Spread::Pad => {}
        Spread::Reflect => out.push_str(" spreadMethod=\"reflect\""),
        Spread::Repeat => out.push_str(" spreadMethod=\"repeat\""),
    }
    if transform != Affine::IDENTITY {
        let _ = write!(out, " {name}=\"{}\"", matrix(transform));
    }
}

/// `matrix(a b c d e f)` for `at`.
pub(crate) fn matrix(at: Affine) -> String {
    let [a, b, c, d, e, f] = at.matrix();
    format!(
        "matrix({} {} {} {} {} {})",
        Num(a),
        Num(b),
        Num(c),
        Num(d),
        Num(e),
        Num(f)
    )
}

fn stops(out: &mut String, stops: &Stops) {
    for stop in stops.as_slice() {
        let _ = write!(
            out,
            "<stop offset=\"{}\" stop-color=\"{}\"",
            Num(stop.offset),
            stop.color.rgb.to_hex_upper()
        );
        if stop.color.alpha < 1.0 {
            let _ = write!(out, " stop-opacity=\"{}\"", Num(stop.color.alpha));
        }
        out.push_str("/>");
    }
}
