//! A graphic frame showing a diagram (SmartArt) draws its drawing cache: the `dsp:drawing`
//! part the layout engine or the document's editor wrote, whose shapes are DrawingML shapes in
//! a group in the frame's own EMU space.
//!
//! Each `dsp:sp` becomes the `p:sp` it mirrors and each `dsp:grpSp` the `p:grpSp`, so the
//! page's own shape renderer draws them inside the frame. A `dsp:sp` stating
//! `dsp:txXfrm` lays its text in that rectangle rather than in its geometry's text
//! rectangle, and the two routinely differ in a diagram (a node's label beside its shape):
//! one shape of the product's carries one transform, so such a shape is drawn as two, the
//! shape with its geometry, fill, line and effects and no text, then its text on a
//! rectangle at `dsp:txXfrm` that draws no fill, line or effects and keeps the shape's
//! style for its font and colour (SlideGlance 1's `split_diagram_text`). The text rectangle
//! turns by its shape's turn and that of `dsp:txXfrm` together: the words PowerPoint keeps
//! upright on a turned node state the turn back. Its flips are those of `dsp:txXfrm`.
//!
//! The drawing's own `dsp:spTree` stands at the frame's origin at the frame's size, so its
//! children are drawn in the frame's space directly. The product finds the pictures its shapes
//! are filled with through the drawing part's own relationships.

use std::mem;

use typecore_draw::{Affine, Item};
use typecore_model::element::ElementView;
use typecore_model::schema::a;

use crate::error::RenderError;
use crate::frame_content::frame_group;
use crate::renderer::{Part, Place, Renderer};
use crate::transform::Frame;

/// Why a diagram is not drawn: the document holds no drawing for it, which PowerPoint would
/// lay out from the diagram's data and layout definition.
pub(crate) const NO_DRAWING: &str = "a diagram without its drawing";

/// The relationship id of the data part (`dgm:relIds @r:dm`) of the diagram a graphic frame
/// shows, where it shows one.
pub fn diagram_rel(graphic: Option<&a::GraphicalObject>) -> Option<&str> {
    graphic
        .and_then(|g| g.graphic_data.as_deref())
        .into_iter()
        .flat_map(|d| &d.content)
        .find_map(|c| match c {
            a::GraphicalObjectDataContentChoice::RelIds(ids) => ids.r_dm.as_deref(),
            _ => None,
        })
}

/// A graphic frame showing a diagram, drawn: `None` where the frame shows none, which the
/// caller handles; `Some(None)` where it shows one that draws nothing.
pub fn draw<'a>(
    r: &mut Renderer<'a>,
    part: &Part<'a>,
    place: &Place<'a>,
    frame: &ElementView<'a>,
    key: &str,
) -> Result<Option<Option<Item>>, RenderError> {
    if diagram_rel(frame.graphic).is_none() {
        return Ok(None);
    }
    let Some(xfrm) = part.inheritance().frame(frame)? else {
        return Ok(Some(None));
    };
    // The drawing's text sets its lines by their faces' own lines, as PowerPoint sets a
    // diagram's node text (`testing/powerpoint-probes/smartart-lines`).
    let outer = mem::replace(&mut r.in_diagram, true);
    let drawn = frame_group(
        r,
        part,
        place,
        frame,
        Frame::of(xfrm.value),
        Affine::IDENTITY,
        key,
    );
    r.in_diagram = outer;
    match drawn? {
        Some(drawn) => Ok(Some(drawn)),
        None => {
            r.not_drawn(key, NO_DRAWING)?;
            Ok(Some(None))
        }
    }
}
