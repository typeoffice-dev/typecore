//! The layouts of a page a person can select, read off the page's laid-out tree: which keys
//! name one, the layouts around an element, the one at a place where no element is, the frame
//! and the gaps one selected is drawn with, and what one has no room for.
//!
//! A layout written as a group is an element of the page's picture. Any other is seen through:
//! the page draws nothing for it, so it takes a key of its own from the product and a press on
//! it lands on the element under the pointer.

use std::collections::{BTreeMap, BTreeSet};

use typecore_draw::{NodeKey, Rect};
use typecore_layout::{Arrangement, Axis, Shrunk, Spacing};
use typecore_registry::box_edit::BoxForm;
use typecore_registry::layout::PlanKey;

use super::{EMU_PER_PX, PageLayout, holds, rect};

/// A layout of the page a person can select.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyedLayout {
    /// The layout node it is.
    pub plan: PlanKey,
    pub form: BoxForm,
    /// Whether it is written as a group, which the page draws an element for.
    pub group: bool,
    /// Whether its frame is given to it: the page's own layout, and one that stands in the place
    /// of a placeholder.
    pub given: bool,
}

/// The gap between two neighbouring items, lines or tracks of a layout, in page px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    /// The axis the two stand apart along.
    pub axis: Axis,
    /// The band between them, or the part both cover where they overlap.
    pub area: Rect,
    pub overlaps: bool,
}

/// How far the items of a layout reach past its room along an axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Past {
    pub axis: Axis,
    /// How far past both of its ends together, page px.
    pub length: f64,
    /// What they cover past the end they reach farther past, page px.
    pub area: Rect,
}

/// An item its layout laid out shorter along its flow than it is written.
#[derive(Clone, Debug, PartialEq)]
pub struct Shortened {
    pub key: NodeKey,
    /// The length it is written at and the one it was laid out at, page px.
    pub written: f64,
    pub laid: f64,
    /// Its frame on the page, page px.
    pub frame: Rect,
}

impl Gap {
    /// How long it is along its axis, below 0 where the two overlap.
    #[must_use]
    pub fn length(&self) -> f64 {
        let length = self.axis.of((self.area.width, self.area.height));
        if self.overlaps { -length } else { length }
    }

    /// The gap made `by` page px longer, the end of the first of the two left where it is.
    #[must_use]
    pub fn longer(&self, by: f64) -> Self {
        let r = self.area;
        let start = self.axis.of((r.x, r.y));
        // Where the two overlap the first ends at the end of what both cover.
        let from = start - self.length().min(0.0);
        let length = self.length() + by;
        let (start, long) = (from + length.min(0.0), length.abs());
        Gap {
            axis: self.axis,
            area: match self.axis {
                Axis::Row => Rect::new(start, r.y, long, r.height),
                Axis::Column => Rect::new(r.x, start, r.width, long),
            },
            overlaps: length < 0.0,
        }
    }
}

impl PageLayout {
    /// This layout, with the layouts of the page a person can select, by key.
    #[must_use]
    pub fn with_layouts(mut self, layouts: BTreeMap<NodeKey, KeyedLayout>) -> Self {
        for (key, layout) in &layouts {
            self.plans.insert(key.clone(), layout.plan.clone());
            self.elements.insert(layout.plan.clone(), key.clone());
        }
        self.layouts = layouts;
        self
    }

    /// This layout, with the component every item of a layout is a call of, by the layout's key: one
    /// written in the source once for each item, so another is written after the last. One for a
    /// layout a person cannot select ([`PageLayout::with_layouts`]) is left out.
    #[must_use]
    pub fn with_components(mut self, mut components: BTreeMap<NodeKey, String>) -> Self {
        components.retain(|key, _| self.layouts.contains_key(key));
        self.components = components;
        self
    }

    /// The component every item of the layout `key` is a call of.
    #[must_use]
    pub fn component_of_items(&self, key: &NodeKey) -> Option<&str> {
        self.components.get(key).map(String::as_str)
    }

    /// The layouts whose items are all calls of one component.
    pub fn of_one_component(&self) -> impl Iterator<Item = &NodeKey> {
        self.components.keys()
    }

    /// The last item the flow of the layout `key` places, page px, and the axis another would
    /// follow it along: across in a grid.
    #[must_use]
    pub fn last_item(&self, key: &NodeKey) -> Option<(Axis, Rect)> {
        let plan = self.plan(key)?;
        let axis = match self.laid.nodes.get(plan)?.arrangement {
            Arrangement::Flex { axis, .. } => axis,
            Arrangement::Grid { .. } => Axis::Row,
            Arrangement::Block | Arrangement::None => return None,
        };
        Some((axis, self.frame(self.flow_of(plan).last()?)?))
    }

    /// The layouts of the page a person can select, by key.
    pub fn layouts(&self) -> impl ExactSizeIterator<Item = (&NodeKey, &KeyedLayout)> {
        self.layouts.iter()
    }

    /// The layout whose `Box` starts at `at`, a line and a column, of the module `file`; `None`
    /// where none a person can select is written.
    #[must_use]
    pub fn layout_written_at(&self, file: &str, at: (u32, u32)) -> Option<&NodeKey> {
        self.layouts
            .iter()
            .find(|(_, layout)| {
                let source = layout.plan.source.as_ref();
                source.is_some_and(|s| s.file == file && (s.line, s.column) == at)
            })
            .map(|(key, _)| key)
    }

    /// The items of the layout `container` its flow laid out shorter, along the flow, than they
    /// are written. An item that states no length (an equal share, one as long as its content)
    /// is never listed.
    #[must_use]
    pub fn shrunk_in(&self, container: &PlanKey) -> Vec<Shrunk<PlanKey>> {
        self.laid.shrunk_in(container)
    }

    /// The items of the layout `key` a person can select that it laid out shorter along its flow
    /// than they are written ([`PageLayout::shrunk_in`]), in their order.
    #[must_use]
    pub fn shortened(&self, key: &NodeKey) -> Vec<Shortened> {
        let shrunk = self.plan(key).map(|plan| self.shrunk_in(plan));
        let shrunk = shrunk.unwrap_or_default().into_iter();
        shrunk
            .filter_map(|item| {
                Some(Shortened {
                    key: self.element(&item.key)?.clone(),
                    written: item.authored as f64 / EMU_PER_PX,
                    laid: item.laid as f64 / EMU_PER_PX,
                    frame: self.frame(&item.key)?,
                })
            })
            .collect()
    }

    /// How far the items of the layout `key` reach past the room inside its padding, across
    /// first; nothing for an axis along which they stay within it. What they cover is no wider
    /// the other way than the layout is drawn ([`PageLayout::shown_frame`]).
    #[must_use]
    pub fn past(&self, key: &NodeKey) -> Vec<Past> {
        let (Some(plan), Some(shown)) = (self.plan(key), self.shown_frame(key)) else {
            return Vec::new();
        };
        let within = |at: &mut f64, length: &mut f64, from: f64, size: f64| {
            let end = (*at + *length).min(from + size);
            *at = at.max(from);
            *length = (end - *at).max(0.0);
        };
        let past = self.laid.overflow(plan).into_iter().map(|over| {
            let mut area = rect(&over.area);
            match over.axis {
                Axis::Row => within(&mut area.y, &mut area.height, shown.y, shown.height),
                Axis::Column => within(&mut area.x, &mut area.width, shown.x, shown.width),
            }
            Past {
                axis: over.axis,
                length: over.length as f64 / EMU_PER_PX,
                area,
            }
        });
        past.collect()
    }

    /// The layout `key` names; `None` for the key of any other element.
    #[must_use]
    pub fn layout(&self, key: &NodeKey) -> Option<&KeyedLayout> {
        self.layouts.get(key)
    }

    /// Whether `key` names a layout the page draws no element for.
    #[must_use]
    pub fn seen_through(&self, key: &NodeKey) -> bool {
        self.layout(key).is_some_and(|l| !l.group)
    }

    /// The element or the layout at `path` of the page's layout tree; `None` where the page
    /// draws nothing a person can select.
    #[must_use]
    pub fn at_path(&self, path: &[usize]) -> Option<&NodeKey> {
        self.elements
            .iter()
            .find(|(plan, _)| plan.path == path)
            .map(|(_, key)| key)
    }

    /// The path the node at `path` has once the nodes `gone` stand elsewhere: what is written after
    /// them moves up, and a layout left holding nothing goes with them, apart from this one.
    #[must_use]
    pub fn path_without(&self, gone: &[&PlanKey], path: &[usize]) -> Vec<usize> {
        let holder = |key: &PlanKey| self.laid.nodes.get(key).and_then(|n| n.parent.as_ref());
        let mut gone: BTreeSet<&PlanKey> = gone.iter().copied().collect();
        let mut left: Vec<&PlanKey> = gone.iter().filter_map(|key| holder(key)).collect();
        while let Some(key) = left.pop() {
            let empty = self
                .laid
                .nodes
                .get(key)
                .is_some_and(|n| n.children.iter().all(|child| gone.contains(child)));
            // The page's own layout is written on the page and stays.
            if let Some(above) = holder(key).filter(|_| empty && key.path != path)
                && gone.insert(key)
            {
                left.push(above);
            }
        }
        let before = |depth: usize| {
            let (above, index) = (&path[..depth], path[depth]);
            gone.iter()
                .filter(|g| {
                    let own = g.path.split_last();
                    own.is_some_and(|(at, holds)| holds == above && *at < index)
                })
                .count()
        };
        (0..path.len()).map(|d| path[d] - before(d)).collect()
    }

    /// The element or the layout that is the item `index` of the layout at `path` of the page's
    /// layout tree, counted over the children its flow places; `None` where the page draws
    /// nothing a person can select.
    #[must_use]
    pub fn item_at(&self, path: &[usize], index: usize) -> Option<&NodeKey> {
        let container = self.laid.nodes.keys().find(|plan| plan.path == path)?;
        self.elements.get(*self.flow_of(container).get(index)?)
    }

    /// What the layout `key` holds, in its order: an element or a layout each. What the page
    /// draws nothing for and nobody can select is left out.
    #[must_use]
    pub fn children(&self, key: &NodeKey) -> Vec<&NodeKey> {
        let node = self.plan(key).and_then(|plan| self.laid.nodes.get(plan));
        node.into_iter()
            .flat_map(|node| &node.children)
            .filter_map(|child| self.elements.get(child))
            .collect()
    }

    /// Whether the layout `key` holds items that each state their cell.
    #[must_use]
    pub fn by_cell(&self, key: &NodeKey) -> bool {
        self.plan(key)
            .and_then(|plan| self.laid.nodes.get(plan))
            .is_some_and(|n| matches!(n.arrangement, Arrangement::Grid { placed: true, .. }))
    }

    /// The layouts that hold the element or the layout `key`, the innermost first. `top` is
    /// the group a member of a group is drawn in: a member the layout does not hold itself is
    /// held by what holds its group. A layout a person cannot select is passed over, and so is
    /// the page's own layout for what is placed free on the page.
    #[must_use]
    pub fn around(&self, key: &NodeKey, top: Option<&NodeKey>) -> Vec<&NodeKey> {
        let mut out = Vec::new();
        let mut plan = match (self.plan(key), top.and_then(|t| self.plan(t))) {
            (Some(plan), _) => plan,
            (None, Some(plan)) => {
                out.extend(
                    self.elements
                        .get(plan)
                        .filter(|k| self.layouts.contains_key(*k)),
                );
                plan
            }
            (None, None) => return out,
        };
        while let Some(node) = self.laid.nodes.get(plan)
            && let Some(parent) = &node.parent
            && (node.in_flow || *parent != self.laid.root)
        {
            out.extend(
                self.elements
                    .get(parent)
                    .filter(|k| self.layouts.contains_key(*k)),
            );
            plan = parent;
        }
        out
    }

    /// The innermost layout that holds every one of `keys`, each with the group it is drawn in;
    /// `None` when no layout does.
    #[must_use]
    pub fn around_all<'k>(
        &self,
        keys: impl IntoIterator<Item = (&'k NodeKey, Option<&'k NodeKey>)>,
    ) -> Option<&NodeKey> {
        let mut keys = keys.into_iter();
        let (key, top) = keys.next()?;
        let mut shared = self.around(key, top);
        for (key, top) in keys {
            let around = self.around(key, top);
            shared.retain(|k| around.contains(k));
        }
        shared.first().copied()
    }

    /// The layout a person sees at the page point `at`, where no element is: the topmost, and
    /// so the innermost, of those whose frame as it is drawn ([`PageLayout::shown_frame`])
    /// holds the point.
    #[must_use]
    pub fn layout_at(&self, at: (f64, f64)) -> Option<&NodeKey> {
        self.layouts
            .iter()
            .filter(|(key, _)| self.shown_frame(key).is_some_and(|r| holds(r, at)))
            // What is written later is drawn on top, and what a layout holds over the layout.
            .max_by(|(_, a), (_, b)| a.plan.path.cmp(&b.plan.path))
            .map(|(key, _)| key)
    }

    /// The frame the layout `key` is drawn with, in page px: its own, save along an axis it
    /// spans the whole page on, where it is seen only as its items ([`PageLayout::drop_area`]).
    #[must_use]
    pub fn shown_frame(&self, key: &NodeKey) -> Option<Rect> {
        self.drop_area(self.plan(key)?)
    }

    /// The gaps and the padding the layout `key` was laid out with, in whole EMU.
    #[must_use]
    pub fn spacing(&self, key: &NodeKey) -> Option<Spacing> {
        self.laid.nodes.get(self.plan(key)?)?.spacing
    }

    /// The gap between items of the layout `key` along its flow, in page px; `None` for a grid
    /// and for a layout with no gaps.
    #[must_use]
    pub fn flow_gap(&self, key: &NodeKey) -> Option<f64> {
        let node = self.laid.nodes.get(self.plan(key)?)?;
        match node.arrangement {
            Arrangement::Flex { axis, .. } => Some(node.spacing?.along(axis) as f64 / EMU_PER_PX),
            Arrangement::Grid { .. } | Arrangement::Block | Arrangement::None => None,
        }
    }

    /// Every gap of the layout `key`: between its neighbouring items and lines, or between the
    /// neighbouring columns and rows of a grid, each as far across as the layout is seen
    /// ([`PageLayout::shown_frame`]).
    #[must_use]
    pub fn gaps(&self, key: &NodeKey) -> Vec<Gap> {
        let Some(plan) = self.plan(key) else {
            return Vec::new();
        };
        self.laid
            .gaps(plan)
            .into_iter()
            .map(|band| Gap {
                axis: band.axis,
                area: across(rect(&band.area), band.axis, self.drop_area(plan)),
                overlaps: band.overlaps,
            })
            .collect()
    }
}

/// The band `area` of a gap along `axis`, cut across it to what is `seen` of its layout.
fn across(area: Rect, axis: Axis, seen: Option<Rect>) -> Rect {
    let Some(seen) = seen else {
        return area;
    };
    let cut = |from: f64, to: f64, first: f64, last: f64| {
        let (a, b) = (from.max(first), to.min(last));
        if a < b { (a, b - a) } else { (from, to - from) }
    };
    match axis {
        Axis::Row => {
            let (y, height) = cut(area.y, area.bottom(), seen.y, seen.bottom());
            Rect { y, height, ..area }
        }
        Axis::Column => {
            let (x, width) = cut(area.x, area.right(), seen.x, seen.right());
            Rect { x, width, ..area }
        }
    }
}
