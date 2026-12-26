//! A display list's glyph runs as outlines, and the box what a list's items
//! draw covers.
//!
//! Every backend draws a glyph run as the outlines of its glyphs from the
//! face the run names, each glyph at its place along the baseline and
//! turned about its origin, so the SVG, the pixels and the PDF draw one
//! outline. The box is what a backend needs where a drawing has to be
//! bounded ahead of being drawn: an SVG `<mask>` region, a PDF link's
//! rectangle.

use std::f64::consts::SQRT_2;
use std::sync::Arc;

use typecore_draw::{Affine, GlyphRun, Item, LineJoin, Point, Rect, Stroke};
use typecore_font::{FontFace, OutlineCommand, glyph_outline};

/// The outlines of `run`'s glyphs drawn in `face`, in the run's user space.
#[must_use]
pub fn run_outline(run: &GlyphRun, face: &FontFace) -> Vec<OutlineCommand> {
    let origin = run.origin();
    let mut out = Vec::new();
    for glyph in run.glyphs() {
        let map = Affine::translate(origin.x + glyph.x, origin.y + glyph.y).then(Affine::rotate(
            glyph.rotate,
            0.0,
            0.0,
        ));
        let at = |x: f64, y: f64| map.apply(Point::new(x, y));
        for command in glyph_outline(face, glyph.id, 0.0, 0.0, run.size()) {
            out.push(match command {
                OutlineCommand::MoveTo(x, y) => {
                    let p = at(x, y);
                    OutlineCommand::MoveTo(p.x, p.y)
                }
                OutlineCommand::LineTo(x, y) => {
                    let p = at(x, y);
                    OutlineCommand::LineTo(p.x, p.y)
                }
                OutlineCommand::QuadTo(cx, cy, x, y) => {
                    let (c, p) = (at(cx, cy), at(x, y));
                    OutlineCommand::QuadTo(c.x, c.y, p.x, p.y)
                }
                OutlineCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                    let (c1, c2, p) = (at(c1x, c1y), at(c2x, c2y), at(x, y));
                    OutlineCommand::CubicTo(c1.x, c1.y, c2.x, c2.y, p.x, p.y)
                }
                OutlineCommand::Close => OutlineCommand::Close,
            });
        }
    }
    out
}

/// A box covering every point of `commands`, control points included;
/// `None` for no points.
#[must_use]
pub fn outline_bounds(commands: &[OutlineCommand]) -> Option<Rect> {
    let points = commands.iter().flat_map(|command| match *command {
        OutlineCommand::MoveTo(x, y) | OutlineCommand::LineTo(x, y) => vec![Point::new(x, y)],
        OutlineCommand::QuadTo(cx, cy, x, y) => vec![Point::new(cx, cy), Point::new(x, y)],
        OutlineCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
            vec![Point::new(c1x, c1y), Point::new(c2x, c2y), Point::new(x, y)]
        }
        OutlineCommand::Close => Vec::new(),
    });
    Rect::covering(points)
}

/// The box a link on `run`'s glyphs covers, in the run's user space: from the first glyph to the end
/// of the last one's advance, as tall as the face's ascent and descent, and never less than the
/// outlines, so a press between two letters or over a low one falls in it. Glyphs turned on a
/// curve or standing upright cover their outlines alone. `None` for a run of no outlines.
#[must_use]
pub fn link_box(run: &GlyphRun, face: &FontFace) -> Option<Rect> {
    let drawn = outline_bounds(&run_outline(run, face))?;
    let (Some(first), Some(last)) = (run.glyphs().first(), run.glyphs().last()) else {
        return Some(drawn);
    };
    if run.glyphs().iter().any(|g| g.rotate != 0.0) {
        return Some(drawn);
    }
    let em = run.size() / f64::from(face.units_per_em().max(1));
    let (up, down) = (
        f64::from(face.ascender()) * em,
        f64::from(face.descender()) * em,
    );
    let origin = run.origin();
    let line = Rect::covering([
        Point::new(origin.x + first.x, origin.y - up),
        Point::new(origin.x + last.x + last.advance, origin.y - down),
    ]);
    Some(line.map_or(drawn, |line| drawn.union(line)))
}

/// A glyph run names a face no face was given for: the index into the
/// list's face table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissingFace(pub usize);

/// A box covering everything `items` draw, in their user space; `None`
/// when they draw nothing. A glyph run's box is its outlines' from
/// `faces` (`faces[i]` for the list's face `i`); a group with a filter
/// covers its filter's region, the only place it draws.
///
/// # Errors
///
/// [`MissingFace`] for a glyph run whose face `faces` does not hold.
pub fn covering(items: &[Item], faces: &[Arc<FontFace>]) -> Result<Option<Rect>, MissingFace> {
    let mut out: Option<Rect> = None;
    for item in items {
        if let Some(rect) = item_covering(item, faces)? {
            out = Some(out.map_or(rect, |o| o.union(rect)));
        }
    }
    Ok(out)
}

/// How far a stroke reaches past its outline: half its width, more at a
/// miter corner (up to half the miter limit times the width) or a square
/// cap (half the width times the square root of two).
fn reach(stroke: Option<&Stroke>) -> f64 {
    stroke.map_or(0.0, |s| {
        let corner = match s.join {
            LineJoin::Miter => s.miter_limit().max(SQRT_2),
            LineJoin::Round | LineJoin::Bevel => SQRT_2,
        };
        s.width() / 2.0 * corner
    })
}

fn grown(r: Rect, by: f64) -> Rect {
    Rect::new(r.x - by, r.y - by, r.width + 2.0 * by, r.height + 2.0 * by)
}

fn item_covering(item: &Item, faces: &[Arc<FontFace>]) -> Result<Option<Rect>, MissingFace> {
    Ok(match item {
        Item::Path(p) => Some(grown(p.path.control_bounds(), reach(p.stroke.as_ref()))),
        Item::Glyphs(run) => {
            let index = run.face().index();
            let face = faces.get(index).ok_or(MissingFace(index))?;
            outline_bounds(&run_outline(run, face)).map(|b| grown(b, reach(run.stroke.as_ref())))
        }
        Item::Picture(picture) => Some(picture.dest()),
        Item::Group(group) => {
            let inner = match &group.filter {
                Some(filter) => Some(filter.region()),
                None => covering(&group.items, faces)?,
            };
            inner.map(|rect| group.transform.covering(rect))
        }
        Item::Warp(warp) => warp.bounds(),
    })
}

#[cfg(test)]
mod tests {
    use typecore_color::{ResolvedColor, Rgb};
    use typecore_draw::{Fill, FillRule, Group, Paint, Path, PathItem};

    use super::*;

    fn black() -> Paint {
        Paint::Solid(ResolvedColor::new(Rgb::new(0, 0, 0), 1.0))
    }

    fn square(x: f64, y: f64, side: f64) -> Path {
        Path::rect(Rect::new(x, y, side, side)).expect("a square")
    }

    #[test]
    fn a_stroke_widens_the_box_by_its_miter_reach() {
        let stroke = Stroke::new(black(), 2.0).expect("a stroke");
        let items = vec![Item::Path(PathItem::stroked(
            square(10.0, 10.0, 10.0),
            stroke,
        ))];
        // Half of 2 px times the default miter limit of 4.
        assert_eq!(
            covering(&items, &[]),
            Ok(Some(Rect::new(6.0, 6.0, 18.0, 18.0)))
        );
    }

    #[test]
    fn a_group_covers_its_items_mapped_through_its_transform() {
        let fill = Fill {
            paint: black(),
            rule: FillRule::NonZero,
        };
        let mut group = Group::new(vec![Item::Path(PathItem::filled(
            square(0.0, 0.0, 10.0),
            fill.clone(),
        ))]);
        group.transform = Affine::translate(5.0, 0.0).then(Affine::scale(2.0, 2.0));
        let items = vec![
            Item::Group(group),
            Item::Path(PathItem::filled(square(-5.0, -5.0, 1.0), fill)),
        ];
        // The group's square lands at 5..25 by 0..20.
        assert_eq!(
            covering(&items, &[]),
            Ok(Some(Rect::new(-5.0, -5.0, 30.0, 25.0)))
        );
    }

    #[test]
    fn nothing_drawn_covers_nothing() {
        assert_eq!(covering(&[], &[]), Ok(None));
    }
}
