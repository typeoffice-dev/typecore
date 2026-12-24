//! What a drag takes into a layout from elsewhere and out of the layout it stands in, for the
//! words the owner of the canvas says of it.
//!
//! One frame of a drag: one look at each element carried and one walk over the items of the
//! layout it goes into.

use typecore_draw::{NodeKey, Rect};
use typecore_registry::layout::PlanKey;

use super::{Drag, Dragged, EditState};
use crate::hit::Answers;
use crate::place::{Carried, Drop, Rest};

/// What a drop brings into a layout that stands elsewhere before it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Joining {
    /// The size it keeps there, in page px: of one element that stands free. An item of another
    /// layout takes the item props that one gave it along.
    pub keeps: Option<(f64, f64)>,
    /// Whether one of the elements is turned: the layout places its box as it is unturned.
    pub turned: bool,
    /// Whether one of them stands where a placeholder of its page's layout does.
    pub by_placeholder: bool,
    /// What becomes of the items the layout has; none where they make no room for more.
    pub rest: Option<Rest>,
}

/// The items a drop takes out of the layout they stand in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leaving {
    /// The box around where they stand, in page px.
    pub from: Rect,
    /// How many of them there are.
    pub count: usize,
    /// How many items the layout has without them.
    pub left: usize,
}

/// The layouts what is dragged goes into and out of.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Crossing {
    pub(crate) joins: Option<Joining>,
    pub(crate) leaves: Option<Leaving>,
    /// Whether it is kept free over a layout that would take it (⌘).
    pub(crate) over: bool,
}

/// The size of the element or the layout `key` on the page, unturned, in page px.
fn size_of(slide: &dyn Answers, key: &NodeKey) -> Option<(f64, f64)> {
    match slide.element(key) {
        Some(e) => {
            let [a, b, c, d, _, _] = e.to_page.matrix();
            let (across, down) = (libm::hypot(a, b), libm::hypot(c, d));
            Some((e.frame.width * across, e.frame.height * down))
        }
        None => slide
            .layout()?
            .shown_frame(key)
            .map(|r| (r.width, r.height)),
    }
}

/// What a drop at `drop` of the elements `keys` brings into its layout; none where they are its
/// items already.
fn joining(slide: &dyn Answers, keys: &[NodeKey], drop: &Drop) -> Option<Joining> {
    let layout = slide.layout()?;
    let into = drop.place.container();
    let joins: Vec<&NodeKey> = keys
        .iter()
        .filter(|key| layout.container_of(key) != Some(into))
        .collect();
    if joins.is_empty() && !keys.is_empty() {
        return None;
    }
    let sizes: Vec<(f64, f64)> = joins.iter().filter_map(|key| size_of(slide, key)).collect();
    let elements = || joins.iter().filter_map(|key| slide.element(key));
    let free = |key: &NodeKey| layout.container_of(key).is_none();
    Some(Joining {
        keeps: match (joins.as_slice(), sizes.as_slice()) {
            ([key], [size]) if free(key) => Some(*size),
            _ => None,
        },
        turned: elements().any(|e| e.frame.rotation.rem_euclid(360.0) != 0.0),
        by_placeholder: elements().any(|e| e.frame_inherited),
        rest: layout.rest_joined(into, &sizes),
    })
}

/// The items among `keys` that stand in a layout other than `into`, by the first of them.
fn leaving(slide: &dyn Answers, keys: &[NodeKey], into: Option<&PlanKey>) -> Option<Leaving> {
    let layout = slide.layout()?;
    let holder = |key: &NodeKey| layout.container_of(key).filter(|c| Some(*c) != into);
    let from = keys.iter().find_map(holder)?;
    let leave = keys.iter().filter(|key| holder(key) == Some(from));
    let (mut around, mut count) = (None::<Rect>, 0);
    for key in leave {
        count += 1;
        let corners = slide.element(key).map(|e| e.corners());
        let stands = corners
            .and_then(Rect::covering)
            .or_else(|| layout.shown_frame(key));
        around = match (around, stands) {
            (Some(a), Some(b)) => Some(a.union(b)),
            (a, b) => a.or(b),
        };
    }
    Some(Leaving {
        from: around?,
        count,
        left: layout.items(from).saturating_sub(count),
    })
}

impl EditState {
    /// The layouts the drag in progress would take what it moves or inserts into and out of,
    /// which would leave `dragged` at the slide point `at`.
    pub(crate) fn crossing(
        &self,
        slide: &dyn Answers,
        at: (f64, f64),
        dragged: Option<&Dragged>,
        free: bool,
    ) -> Crossing {
        let keys: &[NodeKey] = match &self.drag {
            Some(Drag::Move { keys, .. }) => keys,
            Some(Drag::Insert) => &[],
            _ => return Crossing::default(),
        };
        match dragged {
            Some(Dragged::Place { drop, .. }) => Crossing {
                joins: joining(slide, keys, drop),
                leaves: leaving(slide, keys, Some(drop.place.container())),
                over: false,
            },
            // A layout the page draws no element for stays among the items of its own.
            Some(Dragged::Maps(_)) if !keys.iter().any(|key| slide.seen_through(key)) => Crossing {
                joins: None,
                leaves: leaving(slide, keys, None),
                over: free && over_layout(slide, keys, at),
            },
            _ => Crossing::default(),
        }
    }
}

/// Whether a layout would take the elements `keys` at the slide point `at`.
fn over_layout(slide: &dyn Answers, keys: &[NodeKey], at: (f64, f64)) -> bool {
    let Some(layout) = slide.layout() else {
        return false;
    };
    let items: Vec<&PlanKey> = keys.iter().filter_map(|key| layout.plan(key)).collect();
    let carried = Carried {
        items: &items,
        new: keys.len() - items.len(),
        pressed: None,
    };
    layout.drop_at(at, &carried).is_some()
}
