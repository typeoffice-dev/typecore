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

use slideglance_font::OutlineCommand;

use crate::fmt::Num;

/// A coordinate of an outline, to the hundredth of a pixel: finer than any
/// screen draws, and it keeps a run's path data a size a page carries.
fn coord(v: f64) -> Num {
    Num((v * 100.0).round() / 100.0)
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
