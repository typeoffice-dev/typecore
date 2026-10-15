//! Glyph runs written as the outlines of their glyphs.
//!
//! A run is one `<path>` holding every glyph's outline, each drawn from the
//! face the run names at its place and turn, filled and stroked as the run
//! is and carrying the run's characters in `aria-label` for a reader that
//! searches or speaks the page. `<text>` is not written: a viewer would
//! draw it in whatever fonts it holds, so the same list would not give the
//! same picture everywhere, and the outlines drawn are exactly the glyphs
//! the renderer placed.

use std::fmt::Write as _;

use slideglance_draw::{Affine, GlyphRun, Point, Rect};
use slideglance_font::{FontFace, OutlineCommand, glyph_outline};

use crate::fmt::Num;

/// A coordinate of an outline, to the hundredth of a pixel: finer than any
/// screen draws, and it keeps a run's path data a size a page carries.
fn coord(v: f64) -> Num {
    Num((v * 100.0).round() / 100.0)
}

/// The outlines of `run`'s glyphs drawn in `face`, in the run's user space.
pub(crate) fn outline(run: &GlyphRun, face: &FontFace) -> Vec<OutlineCommand> {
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

/// `commands` as SVG path data.
pub(crate) fn path_data(out: &mut String, commands: &[OutlineCommand]) {
    for (i, command) in commands.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let _ = match *command {
            OutlineCommand::MoveTo(x, y) => write!(out, "M{} {}", coord(x), coord(y)),
            OutlineCommand::LineTo(x, y) => write!(out, "L{} {}", coord(x), coord(y)),
            OutlineCommand::QuadTo(cx, cy, x, y) => write!(
                out,
                "Q{} {} {} {}",
                coord(cx),
                coord(cy),
                coord(x),
                coord(y)
            ),
            OutlineCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => write!(
                out,
                "C{} {} {} {} {} {}",
                coord(c1x),
                coord(c1y),
                coord(c2x),
                coord(c2y),
                coord(x),
                coord(y)
            ),
            OutlineCommand::Close => write!(out, "Z"),
        };
    }
}

/// A box covering every point of `commands`, control points included;
/// `None` for no points.
pub(crate) fn covering(commands: &[OutlineCommand]) -> Option<Rect> {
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
