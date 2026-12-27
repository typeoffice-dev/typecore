//! The frame of a group: drawn around the group selected, and around the group whose members are
//! selected, there with its line half as strong as theirs and the group's own handles beside
//! theirs. A press on its line or on those handles selects the group and drags it (PowerPoint
//! 16.114).
//!
//! The group is the outermost one a member is drawn in; a group inside it has no frame. The
//! members' own handles take a press before the frame, and the frame before what is drawn under
//! it.

use egui::{Pos2, Rect, Shape, Stroke};
use typecore_draw::{NodeKey, Point};
use typecore_model::element::ElementKind;

use crate::canvas::{HANDLE_REACH, HANDLE_SIZE};
use crate::edit::EditState;
use crate::handle::{Handle, frame_corners, handles};
use crate::hit::{Answers, LINE_REACH};
use crate::style::OverlayStyle;
use crate::transform::PageTransform;

/// How strong the frame's line is drawn beside a selected element's.
const LINE_STRENGTH: f32 = 0.5;

/// The frame of a group on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupFrame {
    pub key: NodeKey,
    pub outline: [Pos2; 4],
    /// Its handles beside its members' own, each with the square it is drawn in; none for the
    /// group selected itself, whose handles are the selection's ([`crate::Overlay::handles`]).
    pub handles: Vec<(Handle, Rect)>,
    /// Whether the group itself is selected rather than members of it.
    pub selected: bool,
}

/// What a press on the frame holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameHold {
    /// Its line: a drag moves the group.
    Line,
    Handle(Handle),
}

impl GroupFrame {
    /// The frame `edit` shows on `slide`, placed by `t`; `None` unless one group is selected
    /// alone or every element selected is a member of one group.
    pub(crate) fn of(edit: &EditState, slide: &dyn Answers, t: &PageTransform) -> Option<Self> {
        let alone = match edit.selected.as_slice() {
            [key] => slide
                .element(key)
                .filter(|e| e.kind == ElementKind::Group)
                .map(|_| key.clone()),
            _ => None,
        };
        let selected = alone.is_some();
        let key = alone.or_else(|| edit.members_group(slide))?;
        let group = slide.element(&key)?;
        let scale = f64::from(t.scale);
        let square = |(h, p): (Handle, Point)| {
            (
                h,
                Rect::from_center_size(t.to_screen(p.x, p.y), HANDLE_SIZE),
            )
        };
        Some(Self {
            outline: frame_corners(group, scale).map(|p| t.to_screen(p.x, p.y)),
            handles: match selected {
                true => Vec::new(),
                false => handles(group, scale).into_iter().map(square).collect(),
            },
            key,
            selected,
        })
    }

    /// What a press at the screen point `p` holds of the frame: a handle within
    /// [`HANDLE_REACH`], or its line within [`LINE_REACH`].
    #[must_use]
    pub fn hold_at(&self, p: Pos2) -> Option<FrameHold> {
        let handle = self
            .handles
            .iter()
            .find(|(_, r)| r.expand(HANDLE_REACH - r.width() / 2.0).contains(p))
            .map(|(h, _)| FrameHold::Handle(*h));
        handle.or_else(|| {
            let [a, b, c, d] = self.outline;
            [(a, b), (b, c), (c, d), (d, a)]
                .into_iter()
                .any(|(from, to)| f64::from(apart(p, from, to)) <= LINE_REACH)
                .then_some(FrameHold::Line)
        })
    }

    /// The frame's line in `style`; `None` for the group selected, whose line is the selection's.
    pub(crate) fn line(&self, style: &OverlayStyle) -> Option<Shape> {
        let stroke = Stroke::new(style.stroke, style.accent.gamma_multiply(LINE_STRENGTH));
        (!self.selected).then(|| Shape::closed_line(self.outline.to_vec(), stroke))
    }
}

/// How far `p` lies from the segment `from` to `to`.
fn apart(p: Pos2, from: Pos2, to: Pos2) -> f32 {
    let along = to - from;
    let length = along.length_sq();
    let at = match length > 0.0 {
        true => ((p - from).dot(along) / length).clamp(0.0, 1.0),
        false => 0.0,
    };
    p.distance(from + along * at)
}
