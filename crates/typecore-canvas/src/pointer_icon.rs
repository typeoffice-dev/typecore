//! The pointer over what a drag makes longer or shorter: a double arrow in the direction the
//! drag goes. A handle of a turned box points the way its side goes on the screen.

use egui::{CursorIcon, Pos2};
use typecore_draw::{NodeKey, Point};
use typecore_layout::Axis;

use crate::canvas::Overlay;
use crate::edit::{Drag, EditState, handled_box};
use crate::group_frame::FrameHold;
use crate::handle::{Handle, HandledBox, Side};
use crate::hit::Answers;
use crate::layout_marks::Marked;
use crate::track_marks::Headed;

/// The tangent of half the angle between two of the four directions a double arrow has.
const BETWEEN: f64 = 0.414_213_562;

/// The pointer while `edit` drags something longer or shorter, or over a handle of `overlay`, a
/// band of its gaps or a handle of its paddings at the screen point `p`; `None` for anything
/// else.
pub(crate) fn of(
    edit: &EditState,
    slide: &dyn Answers,
    overlay: &Overlay,
    p: Option<Pos2>,
) -> Option<CursorIcon> {
    let sized = |key, side| handled_box(slide, key).map(|b| across(&b, side));
    match &edit.drag {
        Some(Drag::Resize { key, side, .. }) => return sized(key, *side),
        Some(Drag::Span { key, .. }) => return sized(key, Side::BottomRight),
        Some(Drag::Gap { axis, .. }) => return Some(along(*axis)),
        Some(Drag::Padding { edge, .. }) => return Some(along(edge.axis())),
        Some(Drag::Border { axis, .. }) => return Some(along(*axis)),
        Some(_) => return None,
        None => {}
    }
    match overlay.pressed_at(p?)? {
        Under::Handle(Handle::Resize(side)) => sized(edit.selected.first()?, side),
        Under::One(key, Handle::Resize(side))
        | Under::Frame(key, FrameHold::Handle(Handle::Resize(side))) => sized(&key, side),
        Under::Handle(Handle::Span) => sized(edit.selected.first()?, Side::BottomRight),
        Under::Mark(Marked::Gap(_, axis)) => Some(along(axis)),
        Under::Mark(Marked::Padding(_, edge)) => Some(along(edge.axis())),
        Under::Mark(Marked::Headed(Headed::Border {
            axis, moves: true, ..
        })) => Some(along(axis)),
        Under::Mark(Marked::Headed(Headed::Add { .. }) | Marked::More(_)) => {
            Some(CursorIcon::PointingHand)
        }
        Under::Handle(_)
        | Under::One(..)
        | Under::Frame(..)
        | Under::Mark(Marked::Tag(_) | Marked::Room(_) | Marked::Headed(_)) => None,
    }
}

/// What a press on the overlay takes before anything of the page under it.
pub(crate) enum Under {
    /// A handle of the one thing selected.
    Handle(Handle),
    /// A handle of one of several elements selected.
    One(NodeKey, Handle),
    /// The frame of the group selected, or of the one whose members are.
    Frame(NodeKey, FrameHold),
    Mark(Marked),
}

/// The double arrow along `axis`.
fn along(axis: Axis) -> CursorIcon {
    match axis {
        Axis::Row => CursorIcon::ResizeHorizontal,
        Axis::Column => CursorIcon::ResizeVertical,
    }
}

/// The double arrow in the direction the handle `side` of `b` goes: of its four, the one nearest
/// to that of the handle on a square that stands as the box does.
fn across(b: &HandledBox, side: Side) -> CursorIcon {
    let [top_left, top_right, _, bottom_left] = b.corners(&b.frame);
    let unit = |to: Point| {
        let (x, y) = (to.x - top_left.x, to.y - top_left.y);
        let long = libm::hypot(x, y);
        (long > 0.0).then(|| (x / long, y / long))
    };
    // The side of a box of no width or no height stands across the other.
    let (across, down) = match (unit(top_right), unit(bottom_left)) {
        (Some(a), Some(d)) => (a, d),
        (Some((x, y)), None) => ((x, y), (-y, x)),
        (None, Some((x, y))) => ((y, -x), (x, y)),
        (None, None) => ((1.0, 0.0), (0.0, 1.0)),
    };
    // Where the handle stands about the middle of that square.
    let (h, v) = match side {
        Side::TopLeft => (-1.0, -1.0),
        Side::Top => (0.0, -1.0),
        Side::TopRight => (1.0, -1.0),
        Side::Right => (1.0, 0.0),
        Side::BottomRight => (1.0, 1.0),
        Side::Bottom => (0.0, 1.0),
        Side::BottomLeft => (-1.0, 1.0),
        Side::Left => (-1.0, 0.0),
    };
    let x: f64 = across.0 * h + down.0 * v;
    let y: f64 = across.1 * h + down.1 * v;
    if y.abs() <= x.abs() * BETWEEN {
        CursorIcon::ResizeHorizontal
    } else if x.abs() <= y.abs() * BETWEEN {
        CursorIcon::ResizeVertical
    } else if (x > 0.0) == (y > 0.0) {
        CursorIcon::ResizeNwSe
    } else {
        CursorIcon::ResizeNeSw
    }
}

#[cfg(test)]
mod tests {
    use typecore_draw::Rect;
    use typecore_render::boxes::edit::ElementFrame;

    use super::*;

    /// The arrows of a wide box go the way its handles do, whatever its proportions, and turn with
    /// it.
    #[test]
    fn an_arrow_goes_the_way_its_handle_does() {
        let mut b = HandledBox::on_page(Rect::new(10.0, 10.0, 200.0, 20.0));
        let icons = |b: &HandledBox| Side::ALL.map(|side| across(b, side));
        let (h, v, nw, ne) = (
            CursorIcon::ResizeHorizontal,
            CursorIcon::ResizeVertical,
            CursorIcon::ResizeNwSe,
            CursorIcon::ResizeNeSw,
        );
        assert_eq!(icons(&b), [nw, v, ne, h, nw, v, ne, h]);
        b.frame.rotation = 90.0;
        assert_eq!(icons(&b), [ne, h, nw, v, ne, h, nw, v]);
        b.frame.rotation = 45.0;
        assert_eq!(icons(&b), [v, ne, h, nw, v, ne, h, nw]);
        // A few degrees leave them as they are.
        b.frame.rotation = 10.0;
        assert_eq!(icons(&b), [nw, v, ne, h, nw, v, ne, h]);
        b.frame = ElementFrame::default();
        assert_eq!(icons(&b), [nw, v, ne, h, nw, v, ne, h]);
    }
}
