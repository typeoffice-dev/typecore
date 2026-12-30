//! Paths: fills and strokes, written in the item's own coordinates under
//! a `cm` of its accumulated transform. A solid paint is a colour; a
//! gradient is a shading painted into the path's clip; a pattern is a
//! tiling pattern; a stroke in either is the stroke's outline filled.
//!
//! A crisp edge (`EdgeMode::Crisp`) is a rasterizer's matter: a page is
//! vectors, and the reader rasterizes them at its own resolution.

use pdf_writer::types::{BlendMode, ColorSpaceOperand, LineCapStyle, LineJoinStyle};
use pdf_writer::{Content, Name};
use typecore_draw::{
    Affine, DisplayList, FillRule, LineCap, LineJoin, Paint, Path, PathEl, PathItem, Point, Rect,
    Stroke,
};

use crate::draw::Walk;
use crate::error::PageError;
use crate::page::{Canvas, SoftMask, pdf_matrix, push_transform};
use crate::shading::{self, GradientPaint};
use crate::tiling::write_pattern;

/// How finely a gradient or pattern stroke's outline follows its curves,
/// in px of the slide: well under what a page shows at any zoom a reader
/// offers, as the PNG's stroker draws it.
const STROKE_TOLERANCE: f64 = 0.01;

/// Write the path's elements as PDF path construction operators, each
/// point carried through `at` when one is given. A quadratic element
/// becomes the cubic with the same shape.
pub(crate) fn emit_path(path: &Path, at: Option<Affine>, content: &mut Content) {
    let map = |p: Point| at.map_or(p, |t| t.apply(p));
    let mut last = Point::default();
    let mut start = Point::default();
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => {
                let q = map(p);
                content.move_to(q.x as f32, q.y as f32);
                last = p;
                start = p;
            }
            PathEl::LineTo(p) => {
                let q = map(p);
                content.line_to(q.x as f32, q.y as f32);
                last = p;
            }
            PathEl::QuadTo(c, p) => {
                let c1 = Point::new(
                    last.x + 2.0 / 3.0 * (c.x - last.x),
                    last.y + 2.0 / 3.0 * (c.y - last.y),
                );
                let c2 = Point::new(p.x + 2.0 / 3.0 * (c.x - p.x), p.y + 2.0 / 3.0 * (c.y - p.y));
                let (c1, c2, q) = (map(c1), map(c2), map(p));
                content.cubic_to(
                    c1.x as f32,
                    c1.y as f32,
                    c2.x as f32,
                    c2.y as f32,
                    q.x as f32,
                    q.y as f32,
                );
                last = p;
            }
            PathEl::CubicTo(c1, c2, p) => {
                let (c1, c2, q) = (map(c1), map(c2), map(p));
                content.cubic_to(
                    c1.x as f32,
                    c1.y as f32,
                    c2.x as f32,
                    c2.y as f32,
                    q.x as f32,
                    q.y as f32,
                );
                last = p;
            }
            PathEl::Close => {
                content.close_path();
                // An element after a close continues from the subpath's start.
                last = start;
            }
        }
    }
}

/// Write a rectangle as a closed subpath, its corners carried through `at`
/// when one is given.
pub(crate) fn emit_rect(rect: Rect, at: Option<Affine>, content: &mut Content) {
    let map = |p: Point| at.map_or(p, |t| t.apply(p));
    let corners = rect.corners().map(map);
    content.move_to(corners[0].x as f32, corners[0].y as f32);
    for corner in &corners[1..] {
        content.line_to(corner.x as f32, corner.y as f32);
    }
    content.close_path();
}

fn rgb(color: typecore_color::ResolvedColor) -> (f32, f32, f32) {
    (
        f32::from(color.rgb.r) / 255.0,
        f32::from(color.rgb.g) / 255.0,
        f32::from(color.rgb.b) / 255.0,
    )
}

fn set_stroke(content: &mut Content, stroke: &Stroke, (r, g, b): (f32, f32, f32)) {
    content.set_stroke_rgb(r, g, b);
    content.set_line_width(stroke.width() as f32);
    content.set_line_cap(match stroke.cap {
        LineCap::Butt => LineCapStyle::ButtCap,
        LineCap::Round => LineCapStyle::RoundCap,
        LineCap::Square => LineCapStyle::ProjectingSquareCap,
    });
    content.set_line_join(match stroke.join {
        LineJoin::Miter => LineJoinStyle::MiterJoin,
        LineJoin::Round => LineJoinStyle::RoundJoin,
        LineJoin::Bevel => LineJoinStyle::BevelJoin,
    });
    content.set_miter_limit(stroke.miter_limit() as f32);
    if let Some(dash) = &stroke.dash {
        // An odd list repeats once, as SVG states and PDF does not.
        let mut lengths: Vec<f32> = dash.lengths().iter().map(|&l| l as f32).collect();
        if lengths.len() % 2 == 1 {
            lengths.extend_from_within(..);
        }
        content.set_dash_pattern(lengths, dash.offset() as f32);
    }
}

fn fill_op(content: &mut Content, rule: FillRule) {
    match rule {
        FillRule::NonZero => content.fill_nonzero(),
        FillRule::EvenOdd => content.fill_even_odd(),
    };
}

fn clip_op(content: &mut Content, rule: FillRule) {
    match rule {
        FillRule::NonZero => content.clip_nonzero(),
        FillRule::EvenOdd => content.clip_even_odd(),
    };
    content.end_path();
}

/// One area to fill: the outline, its rule, and its box in the current
/// space, which a spread gradient is tiled across and a translucent
/// gradient's mask covers.
#[derive(Debug, Clone, Copy)]
struct Area<'a> {
    path: &'a Path,
    rule: FillRule,
    bbox: Rect,
}

/// Fill `area` with `paint`; `at` is the current space's.
fn fill_area(
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
    scope: &DisplayList,
    area: Area<'_>,
    paint: &Paint,
    at: Affine,
) -> Result<(), PageError> {
    let Area { path, rule, bbox } = area;
    match paint {
        Paint::Solid(color) => fill_solid(canvas, walk, path, rule, *color),
        Paint::Linear(_) | Paint::Radial(_) => match shading::write(walk.writer, paint, bbox) {
            GradientPaint::Solid(color) => fill_solid(canvas, walk, path, rule, color),
            GradientPaint::Nothing => {}
            GradientPaint::Shading(shadings) => {
                let mask = shadings.alpha.map(|alpha_shading| SoftMask {
                    form: shading::alpha_mask_form(
                        walk.writer,
                        shadings,
                        alpha_shading,
                        bbox,
                        canvas.base,
                    ),
                    luminosity: true,
                });
                let gs = mask.map(|mask| {
                    canvas.ext_g_state(walk.writer, 1.0, 1.0, BlendMode::Normal, Some(mask))
                });
                let name = canvas.shading(shadings.color);
                let content = &mut canvas.content;
                content.save_state();
                emit_path(path, None, content);
                clip_op(content, rule);
                if let Some(gs) = gs {
                    content.set_parameters(Name(gs.as_bytes()));
                }
                if shadings.transform != Affine::IDENTITY {
                    content.transform(pdf_matrix(shadings.transform));
                }
                content.shading(Name(name.as_bytes()));
                content.restore_state();
            }
        },
        Paint::Pattern(pattern) => {
            let id = write_pattern(pattern, scope, at, canvas.base, walk)?;
            let name = canvas.pattern(id);
            let content = &mut canvas.content;
            content.save_state();
            content.set_fill_color_space(ColorSpaceOperand::Pattern);
            content.set_fill_pattern([], Name(name.as_bytes()));
            emit_path(path, None, content);
            fill_op(content, rule);
            content.restore_state();
        }
    }
    Ok(())
}

fn fill_solid(
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
    path: &Path,
    rule: FillRule,
    color: typecore_color::ResolvedColor,
) {
    let alpha = color.alpha as f32;
    let gs = (alpha < 1.0)
        .then(|| canvas.ext_g_state(walk.writer, alpha, alpha, BlendMode::Normal, None));
    let content = &mut canvas.content;
    content.save_state();
    if let Some(gs) = gs {
        content.set_parameters(Name(gs.as_bytes()));
    }
    let (r, g, b) = rgb(color);
    content.set_fill_rgb(r, g, b);
    emit_path(path, None, content);
    fill_op(content, rule);
    content.restore_state();
}

fn stroke_solid(
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
    path: &Path,
    stroke: &Stroke,
    color: typecore_color::ResolvedColor,
) {
    let alpha = color.alpha as f32;
    let gs = (alpha < 1.0)
        .then(|| canvas.ext_g_state(walk.writer, alpha, alpha, BlendMode::Normal, None));
    let content = &mut canvas.content;
    content.save_state();
    if let Some(gs) = gs {
        content.set_parameters(Name(gs.as_bytes()));
    }
    set_stroke(content, stroke, rgb(color));
    emit_path(path, None, content);
    content.stroke();
    content.restore_state();
}

/// Draw one path item with its fill and stroke, under `at`.
pub(crate) fn render_path(
    item: &PathItem,
    scope: &DisplayList,
    at: Affine,
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
) -> Result<(), PageError> {
    let path = &item.path;
    // A line of no width is the thinnest line of a picture and nothing on a
    // page (`typecore_draw::Stroke`), where PDF's own width 0 is a hairline.
    let stroke = item.stroke.as_ref().filter(|s| s.width() > 0.0);
    push_transform(&mut canvas.content, at);

    // Two solid paints in the usual order are one path object filled and
    // stroked at once.
    if let (Some(fill), Some(stroke)) = (&item.fill, stroke)
        && let (Paint::Solid(fc), Paint::Solid(sc)) = (&fill.paint, &stroke.paint)
        && !item.stroke_first
    {
        let (fa, sa) = (fc.alpha as f32, sc.alpha as f32);
        let gs = (fa < 1.0 || sa < 1.0)
            .then(|| canvas.ext_g_state(walk.writer, fa, sa, BlendMode::Normal, None));
        let content = &mut canvas.content;
        if let Some(gs) = gs {
            content.set_parameters(Name(gs.as_bytes()));
        }
        let (r, g, b) = rgb(*fc);
        content.set_fill_rgb(r, g, b);
        set_stroke(content, stroke, rgb(*sc));
        emit_path(path, None, content);
        match fill.rule {
            FillRule::NonZero => content.fill_nonzero_and_stroke(),
            FillRule::EvenOdd => content.fill_even_odd_and_stroke(),
        };
        content.restore_state();
        return Ok(());
    }

    let draw_fill = |canvas: &mut Canvas, walk: &mut Walk<'_, '_>| -> Result<(), PageError> {
        if let Some(fill) = &item.fill {
            let area = Area {
                path,
                rule: fill.rule,
                bbox: path.control_bounds(),
            };
            fill_area(canvas, walk, scope, area, &fill.paint, at)?;
        }
        Ok(())
    };
    let draw_stroke = |canvas: &mut Canvas, walk: &mut Walk<'_, '_>| -> Result<(), PageError> {
        let Some(stroke) = stroke else {
            return Ok(());
        };
        match &stroke.paint {
            Paint::Solid(color) => stroke_solid(canvas, walk, path, stroke, *color),
            other => {
                // A path the stroker refuses (none it is handed here: the
                // list's paths are checked when made) draws no stroke.
                if let Ok(outline) = path.stroke_outline(stroke, STROKE_TOLERANCE) {
                    let area = Area {
                        path: &outline,
                        rule: FillRule::NonZero,
                        bbox: outline.control_bounds(),
                    };
                    fill_area(canvas, walk, scope, area, other, at)?;
                }
            }
        }
        Ok(())
    };
    let drawn = if item.stroke_first {
        draw_stroke(canvas, walk).and_then(|()| draw_fill(canvas, walk))
    } else {
        draw_fill(canvas, walk).and_then(|()| draw_stroke(canvas, walk))
    };
    canvas.content.restore_state();
    drawn
}

#[cfg(test)]
mod tests {
    use typecore_draw::PathBuilder;

    use super::*;

    #[test]
    fn matrix_maps_as_the_display_list_does() {
        let at = Affine::new([2.0, 0.5, -0.25, 3.0, 10.0, 20.0]);
        let p = at.apply(Point::new(1.0, 1.0));
        assert_eq!((p.x, p.y), (11.75, 23.5));
        // The same numbers, in PDF's `[a b c d e f]` order.
        assert_eq!(pdf_matrix(at), [2.0, 0.5, -0.25, 3.0, 10.0, 20.0]);
    }

    fn ops(content: Content) -> String {
        String::from_utf8(content.finish().into_vec()).expect("ascii")
    }

    #[test]
    fn quadratic_becomes_the_same_cubic() {
        let mut b = PathBuilder::new();
        b.move_to(0.0, 0.0)
            .quad_to(Point::new(3.0, 6.0), Point::new(6.0, 0.0));
        let path = b.finish().expect("a path");
        let mut content = Content::new();
        emit_path(&path, None, &mut content);
        assert_eq!(ops(content), "0 0 m\n2 4 4 4 6 0 c");
    }

    #[test]
    fn a_transform_moves_every_point() {
        let mut b = PathBuilder::new();
        b.move_to(1.0, 2.0).line_to(3.0, 4.0).close();
        let path = b.finish().expect("a path");
        let mut content = Content::new();
        emit_path(&path, Some(Affine::translate(10.0, 20.0)), &mut content);
        assert_eq!(ops(content), "11 22 m\n13 24 l\nh");
    }

    #[test]
    fn a_rect_is_four_corners() {
        let mut content = Content::new();
        emit_rect(Rect::new(1.0, 2.0, 3.0, 4.0), None, &mut content);
        assert_eq!(ops(content), "1 2 m\n4 2 l\n4 6 l\n1 6 l\nh");
    }
}
