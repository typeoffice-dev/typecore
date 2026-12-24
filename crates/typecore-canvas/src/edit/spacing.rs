//! The gaps and the padding of a layout while a person drags one: a gap by the band between two
//! items, a padding by the handle on its inner side. One drag changes every gap of its axis, and
//! both axes of a row or a column whose two gaps are one length, as `gap` states them.

use typecore_draw::NodeKey;
use typecore_layout::Axis;

use super::measure::{Measure, same};
use super::{Drag, EditState, Intent};
use crate::hit::Answers;
use crate::place::{EMU_PER_PX, PageLayout};

/// An edge of a layout's frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    Top,
    Right,
    Bottom,
    Left,
}

impl Edge {
    /// The four, in the order a padding states them.
    pub const ALL: [Edge; 4] = [Edge::Top, Edge::Right, Edge::Bottom, Edge::Left];

    /// Its place in [`Edge::ALL`].
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Edge::Top => 0,
            Edge::Right => 1,
            Edge::Bottom => 2,
            Edge::Left => 3,
        }
    }

    /// The axis the padding on this edge lies along.
    #[must_use]
    pub fn axis(self) -> Axis {
        match self {
            Edge::Top | Edge::Bottom => Axis::Column,
            Edge::Left | Edge::Right => Axis::Row,
        }
    }

    /// The edge across from it.
    #[must_use]
    pub fn opposite(self) -> Edge {
        match self {
            Edge::Top => Edge::Bottom,
            Edge::Right => Edge::Left,
            Edge::Bottom => Edge::Top,
            Edge::Left => Edge::Right,
        }
    }

    /// How far a pointer that went `by` went into the frame from this edge.
    fn inward(self, by: (f64, f64)) -> f64 {
        match self {
            Edge::Top => by.1,
            Edge::Right => -by.0,
            Edge::Bottom => -by.1,
            Edge::Left => by.0,
        }
    }
}

/// The gaps a drag of a band would leave a layout.
#[derive(Clone, Debug, PartialEq)]
pub struct NewGap {
    pub layout: NodeKey,
    /// The axis whose gaps change; both where it names none.
    pub axis: Option<Axis>,
    /// The length of each, page px.
    pub gap: f64,
    /// The length they have to be longer than, page px, where the drag asks for that or less.
    pub stopped: Option<f64>,
    /// Whether it is another length than they have.
    pub changes: bool,
}

/// The padding a drag of its handle would leave a layout.
#[derive(Clone, Debug, PartialEq)]
pub struct NewPadding {
    pub layout: NodeKey,
    /// The edge whose padding changes; all four where it names none.
    pub edge: Option<Edge>,
    /// The length of each, page px.
    pub padding: f64,
    /// Whether it is another length than they have.
    pub changes: bool,
}

impl NewGap {
    /// What a release asks for: nothing where the gaps keep their length.
    pub(crate) fn asked(self) -> Option<Intent> {
        self.changes.then_some(Intent::Gap {
            layout: self.layout,
            axis: self.axis,
            gap: self.gap,
        })
    }
}

impl NewPadding {
    /// What a release asks for: nothing where the padding keeps its length.
    pub(crate) fn asked(self) -> Option<Intent> {
        self.changes.then_some(Intent::Padding {
            layout: self.layout,
            edge: self.edge,
            padding: self.padding,
        })
    }
}

/// How far the pointer went from `from` to `at`.
fn went(from: (f64, f64), at: (f64, f64)) -> (f64, f64) {
    (at.0 - from.0, at.1 - from.1)
}

impl EditState {
    /// A press on a band of the gaps along `axis` of the layout `layout`, the one selected: a
    /// drag makes them longer or shorter.
    pub fn press_gap(&mut self, layout: NodeKey, axis: Axis, at: (f64, f64)) {
        self.drag = Some(Drag::Gap {
            layout,
            axis,
            from: at,
        });
    }

    /// A press on the handle of the padding inside `edge` of the layout `layout`, the one
    /// selected: a drag makes it larger or smaller.
    pub fn press_padding(&mut self, layout: NodeKey, edge: Edge, at: (f64, f64)) {
        self.drag = Some(Drag::Padding {
            layout,
            edge,
            from: at,
        });
    }

    /// The gaps a drag of a band along `axis` of the layout `key` from `from` to `at` would leave,
    /// `steps` (⇧) long.
    pub(super) fn new_gap(
        &self,
        slide: &dyn Answers,
        (key, axis): (&NodeKey, Axis),
        from: (f64, f64),
        at: (f64, f64),
        steps: bool,
    ) -> Option<NewGap> {
        let layout = slide.layout()?;
        let was = layout.gap_along(key, axis)?;
        let by = axis.of(went(from, at));
        let to = match by == 0.0 {
            true => was,
            false => self.measured(was + by, steps),
        };
        gap_to(layout, (key, axis), to, self.measure)
    }

    /// The padding a drag of the handle inside `edge` of the layout `key` from `from` to `at`
    /// would leave, on that edge or on `all` four (⌥), `steps` (⇧) long.
    pub(super) fn new_padding(
        &self,
        slide: &dyn Answers,
        (key, edge): (&NodeKey, Edge),
        from: (f64, f64),
        at: (f64, f64),
        (all, steps): (bool, bool),
    ) -> Option<NewPadding> {
        let layout = slide.layout()?;
        let was = layout.padding(key)?[edge.index()];
        let by = edge.inward(went(from, at));
        if by == 0.0 {
            // Still where it was pressed, it changes nothing: not the other three either.
            return Some(NewPadding {
                layout: key.clone(),
                edge: (!all).then_some(edge),
                padding: was,
                changes: false,
            });
        }
        padding_to(layout, key, (edge, all), self.measured(was + by, steps))
    }

    /// The length a drag to `px` page px stops at ([`super::Measure::rounded`]).
    pub(super) fn measured(&self, px: f64, steps: bool) -> f64 {
        self.measure.map_or(px, |m| m.rounded(px, steps))
    }
}

/// The gaps along `axis` of the layout `key` made `gap` page px long, both ways where it keeps
/// one gap. Below nothing the items overlap, each beginning after the one before it: a gap of
/// [`PageLayout::gap_limit`] or less is the shortest `measure` stops at above that instead.
pub(crate) fn gap_to(
    layout: &PageLayout,
    (key, axis): (&NodeKey, Axis),
    gap: f64,
    measure: Option<Measure>,
) -> Option<NewGap> {
    let was = layout.gap_along(key, axis)?;
    let limit = gap_limit(layout, key, axis);
    let stopped = (gap <= limit || same(gap, limit)).then_some(limit);
    let gap = match (stopped, measure) {
        (None, _) => gap,
        (Some(limit), Some(measure)) => measure.above(limit),
        (Some(limit), None) => limit + 1.0 / EMU_PER_PX,
    };
    Some(NewGap {
        layout: key.clone(),
        axis: (!layout.has_one_gap(key)).then_some(axis),
        gap,
        stopped,
        changes: !same(gap, was),
    })
}

/// The length the gap along `axis` of the layout `key` has to be longer than, page px: where it
/// keeps one gap both ways the longer of the two limits. Nothing where no two items stand apart.
pub(crate) fn gap_limit(layout: &PageLayout, key: &NodeKey, axis: Axis) -> f64 {
    let along = layout.gap_limit(key, axis);
    let across = layout
        .gap_limit(key, axis.other())
        .filter(|_| layout.has_one_gap(key));
    along
        .into_iter()
        .chain(across)
        .reduce(f64::max)
        .unwrap_or_default()
}

/// The padding inside `edge` of the layout `key`, or inside `all` four, made `padding` page px
/// wide: no wider than leaves room inside the layout, and never less than nothing.
pub(crate) fn padding_to(
    layout: &PageLayout,
    key: &NodeKey,
    (edge, all): (Edge, bool),
    padding: f64,
) -> Option<NewPadding> {
    let was = layout.padding(key)?;
    let frame = layout.frame(layout.plan(key)?)?;
    let most = match all {
        true => frame.width.min(frame.height) / 2.0,
        false => {
            let length = edge.axis().of((frame.width, frame.height));
            length - was[edge.opposite().index()]
        }
    };
    let padding = padding.min(most).max(0.0);
    Some(NewPadding {
        layout: key.clone(),
        edge: (!all).then_some(edge),
        padding,
        changes: match all {
            true => was.iter().any(|p| !same(*p, padding)),
            false => !same(was[edge.index()], padding),
        },
    })
}
