//! Where a drawn page's elements and words are: the answers an editor
//! selects, hit tests and patches by, read off the drawing rather than laid
//! out a second way (SlideGlance 1's `slide/boxes.rs`, `slide/element_at.rs`
//! and `slide/nodes.rs`).
//!
//! Every element is drawn as one group keyed by its provenance
//! ([`NodeKey`]), a group's children each under a key of their own, so the
//! display list itself is the tree of nodes: [`element_boxes`] walks it,
//! composing each group's transform as a backend composes it, and answers
//! one box per keyed group, the box what the group draws covers on the
//! page. [`element_at`] answers which of those a point falls in, and
//! [`node`] hands back one node's group and where it stands, which a raster
//! cache redraws one node by. The words are in [`text`]: where each
//! character of a shape or a table cell stands, searched and cut into
//! ranges there.
//!
//! The box is the drawn one: a shape that paints no fill and no line covers
//! its words and nothing else, so a press on the blank part of such a text
//! frame lands on whatever lies under it. A filtered group covers its
//! filter's region and a clipped group no more than its clip.

pub mod edit;
pub mod links;
pub mod path_edit;
pub mod search;
pub mod shape_edit;
pub mod text;

use std::sync::Arc;

use typecore_draw::{Affine, DisplayList, Group, Item, NodeKey, Rect};
use typecore_font::FontFace;
use typecore_text::outline::{MissingFace, covering};

/// One keyed group of a drawing and the box it covers on the page.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementBox {
    /// The element's key, as its group carries it.
    pub key: NodeKey,
    /// The key of the outermost keyed group it is drawn inside, which is
    /// its own for an element drawn on the page itself: the node a patch
    /// redraws when the element changes.
    pub top: NodeKey,
    /// What the group draws, covered, in page px from the top left; `None`
    /// for a group that draws nothing.
    pub rect: Option<Rect>,
}

/// Every keyed group of `list`, in drawing order, with the box it covers,
/// its glyph runs outlined from `faces` (`faces[i]` for the list's face
/// `i`).
///
/// # Errors
///
/// [`MissingFace`] for a glyph run whose face `faces` does not hold.
pub fn element_boxes(
    list: &DisplayList,
    faces: &[Arc<FontFace>],
) -> Result<Vec<ElementBox>, MissingFace> {
    let mut out = Vec::new();
    for (at, group, top) in keyed_groups(list) {
        let Some(key) = group.key.clone() else {
            continue;
        };
        let inner = match &group.filter {
            Some(filter) => Some(filter.region()),
            None => covering(&group.items, faces)?,
        };
        let inner = match (&group.clip, inner) {
            (Some(clip), Some(rect)) => intersection(rect, clip.path.control_bounds()),
            (_, inner) => inner,
        };
        out.push(ElementBox {
            key,
            top,
            rect: inner.map(|rect| at.then(group.transform).covering(rect)),
        });
    }
    Ok(out)
}

/// The key of the element whose box holds the point `(x, y)` (page px)
/// with the smallest area; `None` where no box holds it.
///
/// A box holds a point on its edges as well as inside them. Where two boxes
/// of one area hold the point, the one drawn first wins, so the answer does
/// not depend on the order a caller walked them. The smallest rather than
/// the topmost: a press means the element most tightly around the point,
/// and a large element behind it would otherwise take every such press.
#[must_use]
pub fn element_at(boxes: &[ElementBox], x: f64, y: f64) -> Option<&NodeKey> {
    let mut best: Option<(&NodeKey, f64)> = None;
    for b in boxes {
        let Some(r) = b.rect else {
            continue;
        };
        if x < r.x || x > r.right() || y < r.y || y > r.bottom() {
            continue;
        }
        let area = r.width * r.height;
        if best.is_none_or(|(_, held)| area < held) {
            best = Some((&b.key, area));
        }
    }
    best.map(|(key, _)| key)
}

/// The group `list` draws under `key` and the map from the space it is
/// placed in to the page (its own transform not included); `None` for a
/// key the list does not carry.
#[must_use]
pub fn node<'l>(list: &'l DisplayList, key: &NodeKey) -> Option<(Affine, &'l Group)> {
    keyed_groups(list)
        .into_iter()
        .find(|(_, group, _)| group.key.as_ref() == Some(key))
        .map(|(at, group, _)| (at, group))
}

/// Every keyed group of `list` in drawing order, with the map from the
/// space it is placed in to the page and the key of the outermost keyed
/// group around it (its own at the top).
pub(crate) fn keyed_groups(list: &DisplayList) -> Vec<(Affine, &Group, NodeKey)> {
    let mut out = Vec::new();
    walk(&list.items, Affine::IDENTITY, None, &mut out);
    out
}

fn walk<'l>(
    items: &'l [Item],
    at: Affine,
    top: Option<&NodeKey>,
    out: &mut Vec<(Affine, &'l Group, NodeKey)>,
) {
    for item in items {
        let Item::Group(group) = item else {
            continue;
        };
        let top = match (top, &group.key) {
            (Some(top), _) => Some(top.clone()),
            (None, key) => key.clone(),
        };
        if let (Some(_), Some(outer)) = (&group.key, &top) {
            out.push((at, group, outer.clone()));
        }
        walk(&group.items, at.then(group.transform), top.as_ref(), out);
    }
}

/// The overlap of two boxes; `None` where they do not overlap.
fn intersection(a: Rect, b: Rect) -> Option<Rect> {
    let (left, top) = (a.x.max(b.x), a.y.max(b.y));
    let (right, bottom) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    (right >= left && bottom >= top).then(|| Rect::new(left, top, right - left, bottom - top))
}
