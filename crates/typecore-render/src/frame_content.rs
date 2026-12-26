//! What a product holds of a graphic frame's content for the shared drawers: the shapes it
//! draws in the frame's place (a diagram's drawing, a chart's user shapes, a canvas) and the
//! picture the document stores in place of content no drawer draws.

use crate::error::RenderError;
use crate::transform::Frame;
use typecore_draw::{Affine, Group, Item, NodeKey};
use typecore_model::element::ElementView;

use crate::renderer::{Part, Place, Renderer};

/// A product's content of graphic frames, which a drawer draws through.
pub trait FrameContent<'a> {
    /// The shapes the product holds for `frame`, drawn with `to_page` mapping their space to
    /// the page and keyed under `key`; `None` for a frame it holds no shapes for.
    fn shapes(
        &self,
        r: &mut Renderer<'a>,
        part: &Part<'a>,
        place: &Place<'a>,
        frame: &ElementView<'a>,
        to_page: Affine,
        key: &str,
    ) -> Result<Option<Vec<Item>>, RenderError>;

    /// The view of the picture the document stores in place of `frame`'s content.
    fn fallback(&self, frame: &ElementView<'a>) -> Option<ElementView<'a>>;
}

/// The shapes the product holds for the graphic frame `view`, drawn in `frame`, its box, as
/// one group keyed `key`, their space stretched by `stretch` inside the frame (the identity
/// for shapes laid in the frame's own space). `None` when the product holds no shapes for
/// the frame; `Some(None)` when they draw nothing.
pub fn frame_group<'a>(
    r: &mut Renderer<'a>,
    part: &Part<'a>,
    place: &Place<'a>,
    view: &ElementView<'a>,
    frame: Frame,
    stretch: Affine,
    key: &str,
) -> Result<Option<Option<Item>>, RenderError> {
    let Some(content) = r.frame_content else {
        return Ok(None);
    };
    let transform = frame.affine().then(stretch);
    let Some(items) = content.shapes(
        r,
        part,
        place,
        view,
        place.to_page.then(transform),
        &format!("{key}/"),
    )?
    else {
        return Ok(None);
    };
    if items.is_empty() {
        return Ok(Some(None));
    }
    let mut group = Group::new(items);
    group.transform = transform;
    group.key = Some(NodeKey::new(key)?);
    r.link_group(&mut group, &view.non_visual, part);
    Ok(Some(Some(Item::Group(group))))
}

/// The picture the product's content stores in place of `frame`'s content.
pub(crate) fn fallback<'a>(r: &Renderer<'a>, frame: &ElementView<'a>) -> Option<ElementView<'a>> {
    r.frame_content.and_then(|content| content.fallback(frame))
}
