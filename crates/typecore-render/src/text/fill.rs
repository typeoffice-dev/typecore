//! What a run's glyphs are filled with when the fill is more than a colour:
//! a gradient, a pattern or a picture laid over the line the run is drawn
//! on.
//!
//! Measured in PowerPoint 16.113.4 for Mac (`testing/powerpoint-probes/fills-and-shadows`,
//! Arial Bold 120 pt `H`s):
//!
//! - **A picture is laid over the line's box**, the box a gradient takes
//!   ([`line_box`]): stretched, a picture whose red and green carry its x and
//!   y started at the line's first character, ran as wide as the line's words
//!   and 1.2 of the size tall from the line's top, line by line where the run
//!   wraps and once across two runs sharing a line (`text-picture-*`); tiled,
//!   its tiles started at that box's top left corner on every line, a
//!   centred line's included (`text-picture-centred-tile`). A picture whose
//!   relationship names no file draws no glyphs (`text-picture-dangling`).
//! - **A pattern's cells lie on the slide's grid**, as a shape's do: three
//!   boxes a third of a tile apart drew the same phase on the slide
//!   (`text-pattern-anchor`).
//! - **A colour a pattern does not state is black for the foreground and
//!   white for the background** (`text-pattern-colourless`).
//! - **A group fill draws nothing**, in a group with a solid, gradient or
//!   pattern fill, in one whose fill is stated only by an outer group, and in
//!   no group at all (`text-group-*`).

use slideglance_draw::{Affine, DisplayList, Paint, Rect};
use typecore_text::applied::TextFill;
use typecore_text::drawn::DrawnLine;

use super::gradient::{gradient_over, line_box};
use crate::error::RenderError;
use crate::fill::pattern::pattern_paint;
use crate::fill::picture::picture_paint;
use crate::fill::{Notes, Placement};
use crate::spec::{FillSpec, Paints};
use crate::spec::{fill::PatternSpec, fill::PictureSpec};

/// What a body's runs resolve their pattern and picture fills through.
#[derive(Clone, Copy)]
pub(crate) struct RunFills<'p> {
    /// The palette and the relationships of the part the body is stated in,
    /// which a picture fill's bytes are found through; `None` where the body
    /// states no picture (a chart's labels).
    pub paints: Option<Paints<'p>>,
    /// The map from the body's lines to slide pixels, which a pattern's
    /// cells are laid against; `None` where it is not known, which lays them
    /// from the body's own origin.
    pub to_page: Option<Affine>,
}

impl RunFills<'_> {
    /// Fills resolving nothing but colours and gradients.
    pub(crate) const NONE: RunFills<'static> = RunFills {
        paints: None,
        to_page: None,
    };

    /// The paint of a run filled with `fill` drawn on `line`.
    pub(crate) fn on_line(
        &self,
        fill: &TextFill<'_>,
        line: &DrawnLine,
        list: &mut DisplayList,
        notes: &mut Notes,
    ) -> Result<Option<Paint>, RenderError> {
        self.over(fill, line_box(line), list, notes)
    }

    /// The paint of a run filled with `fill` laid over the box `b`; `None`
    /// for a colour, no fill, a group fill, a gradient with no stops, a
    /// picture whose bytes the part does not hold, or a box with no area.
    pub(crate) fn over(
        &self,
        fill: &TextFill<'_>,
        b: Rect,
        list: &mut DisplayList,
        notes: &mut Notes,
    ) -> Result<Option<Paint>, RenderError> {
        match fill {
            TextFill::Gradient { .. } => Ok(gradient_over(fill, b)?),
            TextFill::Pattern {
                foreground,
                background,
                fill,
            } => {
                let spec = PatternSpec::of(*foreground, *background, fill);
                Ok(Some(pattern_paint(&spec, self.to_page)?))
            }
            TextFill::Picture(blip) => {
                let Some(paints) = &self.paints else {
                    return Ok(None);
                };
                match paints.picture(blip)? {
                    FillSpec::Picture(picture) if b.has_area() => {
                        picture_over(&picture, b, list, notes)
                    }
                    FillSpec::Unsupported(what) => {
                        notes.push(what);
                        Ok(None)
                    }
                    _ => Ok(None),
                }
            }
            TextFill::None | TextFill::Solid(_) | TextFill::Group => Ok(None),
        }
    }
}

/// `picture` stretched or tiled over the box `b`, as a shape's fill is over
/// a shape's box at the origin, moved to where `b` stands.
fn picture_over(
    picture: &PictureSpec,
    b: Rect,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Option<Paint>, RenderError> {
    let placement = Placement {
        size: Some((b.width, b.height)),
        rotation: 0.0,
        to_page: None,
    };
    let at_origin = Rect::new(0.0, 0.0, b.width, b.height);
    let paint = picture_paint(picture, at_origin, placement, list, notes)?;
    Ok(paint.map(|paint| match paint {
        Paint::Pattern(mut pattern) => {
            pattern.transform = Affine::translate(b.x, b.y).then(pattern.transform);
            Paint::Pattern(pattern)
        }
        other => other,
    }))
}
