//! What an editor asks of a laid-out tree while an element is dragged: the container under
//! the pointer, where among its children the element would go, the node an inset is measured
//! from, the grid cell under the pointer, the smallest size an item's contents allow, and the
//! items laid out smaller than their authored size.
//!
//! Every answer reads the one tree [`crate::layout`] laid out, and no answer lays anything
//! out again: an editor asks them on every pointer move, so each costs a walk of one part's
//! nodes at most, never of the deck.

use std::collections::BTreeMap;
use std::ops::Range;

use taffy::style::ExpandedLengthPercentageAuto;
use taffy::{
    BoxSizing, DetailedGridItemsInfo, Direction, Display, FlexDirection, FlexWrap, GridAutoFlow,
    GridPlacement, LengthPercentageAuto, Style,
};

use crate::sizing::as_long_as_content;
use crate::spacing::lines;
use crate::{Entry, Frame, GridTracks, Laid, LayoutError, LeafSize, MeasureConstraint, Spacing};

/// The least length by which an item is told to be smaller than it is written or to reach past
/// its layout, in EMU: half a hundredth of an inch, which reads as a hundredth in either unit a
/// length is written in. What rounding leaves between two frames is far shorter.
pub const TOLD: i64 = 4_572;

/// How a node arranges its children.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrangement {
    /// A flex container: its main axis, whether it runs against reading order (a reversed
    /// direction, or a row in right-to-left text), and whether its items wrap onto more lines.
    Flex {
        axis: Axis,
        reverse: bool,
        wrap: bool,
    },
    /// A grid container: the axis auto-placement fills first (rows for `row`), and whether
    /// any item states its own line, where a drop picks a cell rather than a place in order.
    Grid { fills: Axis, placed: bool },
    /// Block flow, children one under the next.
    Block,
    /// A leaf, or a container laid out as `display: none`.
    None,
}

/// An axis of the slide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Axis {
    /// Across, along x.
    Row,
    /// Down, along y.
    Column,
}

impl Axis {
    /// The axis that crosses this one.
    #[must_use]
    pub fn other(self) -> Self {
        match self {
            Axis::Row => Axis::Column,
            Axis::Column => Axis::Row,
        }
    }

    /// What of `pair`, one value across and one down, is of this axis.
    #[must_use]
    pub fn of<T>(self, pair: (T, T)) -> T {
        match self {
            Axis::Row => pair.0,
            Axis::Column => pair.1,
        }
    }
}

/// A node's place in the laid-out tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaidNode<K> {
    pub parent: Option<K>,
    /// Its children in the order they are written.
    pub children: Vec<K>,
    pub arrangement: Arrangement,
    /// Whether it takes part in its parent's flow (`static` or `relative`), rather than being
    /// placed by an inset (`absolute` or `fixed`).
    pub in_flow: bool,
    /// The nearest positioned ancestor, or the root: what an `absolute` inset on this node is
    /// measured from. `None` for the root.
    pub positioned_ancestor: Option<K>,
    /// The element an out-of-flow node is placed against in place of its containing block.
    pub anchor: Option<K>,
    /// The width and height its style states as lengths, in whole EMU, held to the least and the
    /// most it states; along the flow of a flex container its basis goes before its own length.
    /// `None` for `auto`, a percent or a sizing keyword.
    pub authored: (Option<i64>, Option<i64>),
    /// The least and the most its style states it to be, across and down.
    pub limits: (Limits, Limits),
    /// Whether it is as long as what it holds, across and down: by its style and, in a flow, by
    /// the container it stands in.
    pub fitted: (bool, bool),
    /// Whether, in the flow of a flex container, it takes a share of the room the others leave.
    pub grows: bool,
    /// Whether, in the flow of a flex container, it gives room where the others need more.
    pub shrinks: bool,
    /// The margins at both its ends together, across and down, in whole EMU.
    pub margins: (i64, i64),
    /// For a leaf in a flex or grid container's flow, the size its contents take with no room
    /// to fill (the min-content probe taffy sizes a shrinking item by), padding included, in
    /// whole EMU raised from what was measured: an item is never laid out narrower than this
    /// by shrinking.
    pub min_content: Option<(i64, i64)>,
    /// The gaps and the padding a container was laid out with; `None` for a leaf.
    pub spacing: Option<Spacing>,
    /// The cells an item of a grid was placed in; `None` for any other node.
    pub cells: Option<GridCells>,
}

/// The least and the most a style states a box to be along an axis, in whole EMU; none for a
/// limit it does not state as a length.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Limits {
    pub least: Option<i64>,
    pub most: Option<i64>,
}

/// The cells of a grid an item covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridCells {
    /// Its first column and its first row, counted from zero among all the columns and all the
    /// rows of its [`GridTracks`].
    pub column: usize,
    pub row: usize,
    /// How many columns and rows it covers.
    pub columns: usize,
    pub rows: usize,
    /// The numbers a style names the start of its first column and of its first row by
    /// ([`GridTracks::line`]).
    pub lines: (i64, i64),
}

impl GridCells {
    /// The cells taffy placed an item in, of the grid of `tracks`.
    pub(crate) fn of(item: &DetailedGridItemsInfo, tracks: &GridTracks) -> Self {
        let track = |line: u16| usize::from(line).saturating_sub(1);
        let span = |start: u16, end: u16| usize::from(end.saturating_sub(start)).max(1);
        let (column, row) = (track(item.column_start), track(item.row_start));
        GridCells {
            column,
            row,
            columns: span(item.column_start, item.column_end),
            rows: span(item.row_start, item.row_end),
            lines: (
                tracks.line(Axis::Row, column),
                tracks.line(Axis::Column, row),
            ),
        }
    }
}

/// Where a dragged element would be inserted among a container's children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Insertion<K> {
    pub container: K,
    /// The place among the container's in-flow children, the dragged element left out.
    pub index: usize,
    /// The child it would go before; `None` for the end.
    pub before: Option<K>,
    /// The line to draw at the place, from its first point to its second, in whole EMU.
    pub line: ((i64, i64), (i64, i64)),
}

/// An item laid out smaller than the size its style states, on one axis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shrunk<K> {
    pub key: K,
    pub axis: Axis,
    /// The authored length, in whole EMU.
    pub authored: i64,
    /// The length it was laid out at.
    pub laid: i64,
}

/// How far the items of a layout reach past its room along one axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overflow {
    pub axis: Axis,
    /// How far they reach past its two ends together, in whole EMU.
    pub length: i64,
    /// What lies past the end they reach farther past, as long the other way as the room.
    pub area: Frame,
}

/// Every node's place in the tree, from the flattened entries, the spacing each container was
/// laid out with, the margins of every node and the cells each item of a grid was placed in
/// (`spacing`, `margins` and `cells`, by entry), with the min-content size of every leaf that a
/// flex or grid container lays out in its flow, asked of `measure`: one probe a leaf, which a
/// measure function caching its answers serves from the probe taffy made when it sized the item.
pub(crate) fn nodes<K, C, E>(
    entries: &[Entry<'_, K, C>],
    spacing: &[Option<Spacing>],
    margins: &[(i64, i64)],
    cells: &[Option<GridCells>],
    measure: &mut impl FnMut(&C, MeasureConstraint) -> Result<LeafSize, E>,
) -> Result<BTreeMap<K, LaidNode<K>>, LayoutError<K, E>>
where
    K: Ord + Clone,
{
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); entries.len()];
    for (i, e) in entries.iter().enumerate() {
        if let Some(p) = e.parent {
            children[p].push(i);
        }
    }
    let arrangement: Vec<Arrangement> = entries
        .iter()
        .enumerate()
        .map(|(i, e)| arrangement_of(e, &children[i], entries))
        .collect();
    let mut out = BTreeMap::new();
    for (i, e) in entries.iter().enumerate() {
        let shrinks = e.parent.is_some_and(|p| {
            matches!(
                arrangement[p],
                Arrangement::Flex { .. } | Arrangement::Grid { .. }
            )
        }) && !e.out_of_flow;
        let min_content = match e.leaf {
            Some(leaf) if shrinks => {
                let size = measure(leaf, MeasureConstraint::default()).map_err(|error| {
                    LayoutError::Measure {
                        key: e.key.clone(),
                        error,
                    }
                })?;
                let (px, py) = edges(e.style);
                Some((
                    (size.width.max(0.0).ceil() + px).ceil() as i64,
                    (size.height.max(0.0).ceil() + py).ceil() as i64,
                ))
            }
            _ => None,
        };
        let flow = e.parent.filter(|_| !e.out_of_flow);
        let flow = flow.and_then(|p| match arrangement[p] {
            Arrangement::Flex { axis, .. } => Some(axis),
            _ => None,
        });
        let holder = e.parent.filter(|_| !e.out_of_flow);
        let holder = holder.map(|p| entries[p].style);
        let across = stated(e.style, Axis::Row, flow);
        let down = stated(e.style, Axis::Column, flow);
        out.insert(
            e.key.clone(),
            LaidNode {
                parent: e.parent.map(|p| entries[p].key.clone()),
                children: children[i]
                    .iter()
                    .map(|&c| entries[c].key.clone())
                    .collect(),
                arrangement: if e.leaf.is_some() {
                    Arrangement::None
                } else {
                    arrangement[i]
                },
                in_flow: !e.out_of_flow,
                positioned_ancestor: e.positioned.map(|p| entries[p].key.clone()),
                anchor: e.anchor.cloned(),
                authored: (across.0, down.0),
                limits: (across.1, down.1),
                fitted: (
                    as_long_as_content(e.style, holder, Axis::Row),
                    as_long_as_content(e.style, holder, Axis::Column),
                ),
                grows: flow.is_some() && e.style.flex_grow > 0.0,
                shrinks: flow.is_some() && e.style.flex_shrink > 0.0,
                margins: margins.get(i).copied().unwrap_or_default(),
                min_content,
                spacing: spacing.get(i).copied().flatten(),
                cells: cells.get(i).copied().flatten(),
            },
        );
    }
    Ok(out)
}

/// The length `style` gives its box along `axis` before a container makes room for the others
/// ([`LaidNode::authored`]), and its limits there; `flow` is the axis of the flex container it is
/// an item of.
fn stated(style: &Style, axis: Axis, flow: Option<Axis>) -> (Option<i64>, Limits) {
    let limit = |v: LengthPercentageAuto| match v.expand() {
        ExpandedLengthPercentageAuto::Length(l) => Some(f64::from(l)),
        _ => None,
    };
    let around = match style.box_sizing {
        BoxSizing::BorderBox => (0.0, 0.0),
        BoxSizing::ContentBox => edges(style),
    };
    let (own, least, most, around) = match axis {
        Axis::Row => (
            style.size.width,
            style.min_size.width,
            style.max_size.width,
            around.0,
        ),
        Axis::Column => (
            style.size.height,
            style.min_size.height,
            style.max_size.height,
            around.1,
        ),
    };
    let (least, most) = (limit(least), limit(most));
    let whole = |length: f64| (length + around).round() as i64;
    let basis = Some(style.flex_basis).filter(|basis| flow == Some(axis) && !basis.is_auto());
    let own = basis.unwrap_or(own).into_option().map(|own| {
        // The least goes before the most, as in CSS.
        let own = most.map_or(f64::from(own), |most| f64::from(own).min(most));
        least.map_or(own, |least| own.max(least))
    });
    let limits = Limits {
        least: least.map(whole),
        most: most.map(whole),
    };
    (own.map(whole), limits)
}

/// A style's padding and border lengths across and down; a percent counts as nothing, since
/// a min-content probe has no room for it to be a share of.
fn edges(style: &Style) -> (f64, f64) {
    let len = |v: taffy::LengthPercentage| match v.expand() {
        taffy::style::ExpandedLengthPercentage::Length(l) => f64::from(l),
        _ => 0.0,
    };
    let (p, b) = (style.padding, style.border);
    (
        len(p.left) + len(p.right) + len(b.left) + len(b.right),
        len(p.top) + len(p.bottom) + len(b.top) + len(b.bottom),
    )
}

fn arrangement_of<K, C>(
    e: &Entry<'_, K, C>,
    children: &[usize],
    entries: &[Entry<'_, K, C>],
) -> Arrangement {
    let style = e.style;
    match style.display {
        Display::Flex => {
            let (axis, reversed) = match style.flex_direction {
                FlexDirection::Row => (Axis::Row, false),
                FlexDirection::RowReverse => (Axis::Row, true),
                FlexDirection::Column => (Axis::Column, false),
                FlexDirection::ColumnReverse => (Axis::Column, true),
            };
            let leftward = axis == Axis::Row && style.direction == Direction::Rtl;
            Arrangement::Flex {
                axis,
                reverse: reversed != leftward,
                wrap: !matches!(style.flex_wrap, FlexWrap::NoWrap),
            }
        }
        Display::Grid => Arrangement::Grid {
            fills: match style.grid_auto_flow {
                GridAutoFlow::Row | GridAutoFlow::RowDense => Axis::Row,
                GridAutoFlow::Column | GridAutoFlow::ColumnDense => Axis::Column,
            },
            placed: children.iter().any(|&c| {
                let s = entries[c].style;
                !entries[c].out_of_flow
                    && [&s.grid_row.start, &s.grid_column.start]
                        .into_iter()
                        .any(|p| matches!(p, GridPlacement::Line(_) | GridPlacement::NamedLine(..)))
            }),
        },
        Display::Block | Display::FlowRoot => Arrangement::Block,
        Display::None => Arrangement::None,
    }
}

impl<K: Ord + Clone> Laid<K> {
    /// The innermost container whose frame holds the point `(x, y)` (EMU), the dragged node
    /// `dragged` and everything inside it left out; the root when no container inside it
    /// does. Where two sibling containers hold the point, the one written later, drawn on
    /// top, is taken.
    #[must_use]
    pub fn container_at(&self, x: i64, y: i64, dragged: Option<&K>) -> &K {
        let mut at = &self.root;
        'down: loop {
            let Some(node) = self.nodes.get(at) else {
                return at;
            };
            for child in node.children.iter().rev() {
                if Some(child) == dragged {
                    continue;
                }
                let is_container = self
                    .nodes
                    .get(child)
                    .is_some_and(|n| n.arrangement != Arrangement::None);
                if is_container && self.frames.get(child).is_some_and(|f| holds(f, x, y)) {
                    at = child;
                    continue 'down;
                }
            }
            return at;
        }
    }

    /// Where an element dragged to `(x, y)` (EMU) would go among the in-flow children of
    /// `container`, the dragged element `dragged` left out: before the first child whose
    /// centre lies past the point along the container's flow, in the line of a wrapping
    /// container nearest the point across it. `None` for a container that places its
    /// children by cell (a grid whose items state their lines, where [`GridTracks::cell_at`]
    /// answers), by no flow, or for a key the tree does not hold.
    #[must_use]
    pub fn insertion(
        &self,
        container: &K,
        x: i64,
        y: i64,
        dragged: Option<&K>,
    ) -> Option<Insertion<K>> {
        self.insertion_where(container, x, y, dragged.as_slice(), |_, _| true)
    }

    /// [`Laid::insertion`] with all of `dragged` left out and only at a place `open` takes,
    /// asked with the child before the place and the one after it (`None` at an end of the
    /// flow): where it does not take the place the point names, the nearest one to the point
    /// that it does; `None` when it takes none.
    #[must_use]
    pub fn insertion_where(
        &self,
        container: &K,
        x: i64,
        y: i64,
        dragged: &[&K],
        open: impl Fn(Option<&K>, Option<&K>) -> bool,
    ) -> Option<Insertion<K>> {
        let node = self.nodes.get(container)?;
        let (axis, reverse, wraps) = match node.arrangement {
            Arrangement::Flex {
                axis,
                reverse,
                wrap,
            } => (axis, reverse, wrap),
            Arrangement::Grid {
                fills,
                placed: false,
            } => (fills, false, true),
            Arrangement::Block => (Axis::Column, false, false),
            Arrangement::Grid { placed: true, .. } | Arrangement::None => return None,
        };
        let box_of = *self.frames.get(container)?;
        let siblings: Vec<(&K, Frame)> = node
            .children
            .iter()
            .filter(|c| !dragged.contains(c))
            .filter(|c| self.nodes.get(*c).is_some_and(|n| n.in_flow))
            .filter_map(|c| self.frames.get(c).map(|f| (c, *f)))
            .collect();
        // Along the flow, and across it.
        let (main, cross) = match axis {
            Axis::Row => (x, y),
            Axis::Column => (y, x),
        };
        let span = |f: &Frame| match axis {
            Axis::Row => ((f.x, f.x + f.cx), (f.y, f.y + f.cy)),
            Axis::Column => ((f.y, f.y + f.cy), (f.x, f.x + f.cx)),
        };
        let frames: Vec<Frame> = siblings.iter().map(|(_, f)| *f).collect();
        let flow = lines(&frames, axis, reverse, wraps);
        let line = flow
            .iter()
            .min_by_key(|range| {
                let (lo, hi) = (*range)
                    .clone()
                    .map(|i| span(&siblings[i].1).1)
                    .fold((i64::MAX, i64::MIN), |(lo, hi), (a, b)| {
                        (lo.min(a), hi.max(b))
                    });
                if range.is_empty() {
                    0
                } else if cross < lo {
                    lo - cross
                } else if cross > hi {
                    cross - hi
                } else {
                    0
                }
            })
            .cloned()
            .unwrap_or(0..0);
        let past = |f: &Frame| {
            let (m, _) = span(f);
            let centre = (m.0 + m.1) as f64 / 2.0;
            if reverse {
                centre < main as f64
            } else {
                centre > main as f64
            }
        };
        let index = line
            .clone()
            .find(|&i| past(&siblings[i].1))
            .unwrap_or(line.end);
        let (container_main, container_cross) = span(&box_of);
        // The mark of the place `index` in `line`, along the flow and across it: between the
        // facing edges of the two neighbours in the line, or at the edge of the one there is,
        // across the line's extent.
        let mark = |line: &Range<usize>, index: usize| {
            let (prev, next) = (
                (index > line.start).then(|| span(&siblings[index - 1].1)),
                (index < line.end).then(|| span(&siblings[index].1)),
            );
            let facing = |a: (i64, i64), b: (i64, i64)| {
                if (a.0 + a.1) <= (b.0 + b.1) {
                    (a.1 + b.0) / 2
                } else {
                    (b.1 + a.0) / 2
                }
            };
            let at = match (prev, next) {
                (Some(p), Some(n)) => facing(p.0, n.0),
                (Some(p), None) => {
                    if reverse {
                        p.0.0
                    } else {
                        p.0.1
                    }
                }
                (None, Some(n)) => {
                    if reverse {
                        n.0.1
                    } else {
                        n.0.0
                    }
                }
                (None, None) => {
                    if reverse {
                        container_main.1
                    } else {
                        container_main.0
                    }
                }
            };
            let across = if line.is_empty() {
                container_cross
            } else {
                line.clone()
                    .map(|i| span(&siblings[i].1).1)
                    .fold((i64::MAX, i64::MIN), |(lo, hi), (a, b)| {
                        (lo.min(a), hi.max(b))
                    })
            };
            (at, across)
        };
        let takes = |index: usize| {
            let before = index.checked_sub(1).and_then(|i| siblings.get(i));
            open(
                before.map(|(k, _)| *k),
                siblings.get(index).map(|(k, _)| *k),
            )
        };
        let (line, index) = match takes(index) {
            true => (line, index),
            false => flow
                .iter()
                .flat_map(|line| (line.start..=line.end).map(move |index| (line, index)))
                .filter(|(_, index)| takes(*index))
                .min_by_key(|(line, index)| {
                    let (at, across) = mark(line, *index);
                    let off = (across.0 - cross).max(cross - across.1).max(0);
                    (at - main).abs() + off
                })
                .map(|(line, index)| (line.clone(), index))?,
        };
        let before = siblings.get(index).map(|(k, _)| (*k).clone());
        let (at, across) = mark(&line, index);
        let segment = match axis {
            Axis::Row => ((at, across.0), (at, across.1)),
            Axis::Column => ((across.0, at), (across.1, at)),
        };
        Some(Insertion {
            container: container.clone(),
            index,
            before,
            line: segment,
        })
    }

    /// The node an inset on `key` is measured from: its anchor where it has one, else its
    /// nearest positioned ancestor (the root at the latest), which for an in-flow node is the
    /// node its inset would be measured from once it is made `absolute`. `None` for the root
    /// and a key the tree does not hold.
    #[must_use]
    pub fn inset_origin(&self, key: &K) -> Option<&K> {
        let node = self.nodes.get(key)?;
        node.anchor.as_ref().or(node.positioned_ancestor.as_ref())
    }

    /// Every node laid out smaller than the width or height its style states, in key order,
    /// width first. A node whose size is not a length (`auto`, an equal share, a percent)
    /// states none and is never listed, and neither is one smaller by less than [`TOLD`].
    #[must_use]
    pub fn shrunk(&self) -> Vec<Shrunk<K>> {
        let keys = self.nodes.keys();
        keys.flat_map(|key| {
            [Axis::Row, Axis::Column]
                .into_iter()
                .filter_map(|axis| self.shrunk_along(key, axis))
        })
        .collect()
    }

    /// The items of the flex container `container` its flow laid out shorter along itself than
    /// their styles state, in the order they are written; none for any other container.
    #[must_use]
    pub fn shrunk_in(&self, container: &K) -> Vec<Shrunk<K>> {
        let Some((node, axis)) = self.nodes.get(container).and_then(|n| match n.arrangement {
            Arrangement::Flex { axis, .. } => Some((n, axis)),
            _ => None,
        }) else {
            return Vec::new();
        };
        self.placed_in(node)
            .filter_map(|key| self.shrunk_along(key, axis))
            .collect()
    }

    /// How much shorter along `axis` the node `key` was laid out than its style states.
    fn shrunk_along(&self, key: &K, axis: Axis) -> Option<Shrunk<K>> {
        let (node, frame) = (self.nodes.get(key)?, self.frames.get(key)?);
        let authored = axis.of(node.authored)?;
        let (from, to) = frame.span(axis);
        let laid = to - from;
        (authored - laid >= TOLD).then(|| Shrunk {
            key: key.clone(),
            axis,
            authored,
            laid,
        })
    }

    /// The children of `node` its flow places.
    pub(crate) fn placed_in<'a>(
        &'a self,
        node: &'a LaidNode<K>,
    ) -> impl Iterator<Item = &'a K> + Clone {
        let in_flow = |key: &&K| self.nodes.get(*key).is_some_and(|n| n.in_flow);
        node.children.iter().filter(in_flow)
    }

    /// The frame `container` is seen in: its own, save along an axis it spans the whole root on,
    /// where it is seen only as the items it places and is as long as they reach (as its own
    /// frame while it places none).
    #[must_use]
    pub fn seen(&self, container: &K) -> Option<Frame> {
        let frame = self.frames.get(container)?;
        let root = self.frames.get(&self.root)?;
        let items = self.placed_in(self.nodes.get(container)?);
        let items: Vec<&Frame> = items.filter_map(|key| self.frames.get(key)).collect();
        let along = |axis: Axis| {
            let own = frame.span(axis);
            let spans = || items.iter().map(|item| item.span(axis));
            let from = spans().map(|(from, _)| from).min();
            let to = spans().map(|(_, to)| to).max();
            match from.zip(to) {
                Some(reach) if own == root.span(axis) => reach,
                _ => own,
            }
        };
        let ((left, right), (top, bottom)) = (along(Axis::Row), along(Axis::Column));
        Some(Frame {
            x: left,
            y: top,
            cx: right - left,
            cy: bottom - top,
        })
    }

    /// How far the items `container` places reach past the room inside its padding, across
    /// first; nothing for an axis along which they stay within it, or pass it by less than
    /// [`TOLD`].
    #[must_use]
    pub fn overflow(&self, container: &K) -> Vec<Overflow> {
        let (Some(node), Some(room)) = (self.nodes.get(container), self.content(container)) else {
            return Vec::new();
        };
        let items: Vec<&Frame> = self
            .placed_in(node)
            .filter_map(|key| self.frames.get(key))
            .collect();
        let past = |axis: Axis| {
            let (from, to) = room.span(axis);
            let spans = || items.iter().map(|frame| frame.span(axis));
            let start = spans().map(|(start, _)| start).min()?;
            let end = spans().map(|(_, end)| end).max()?;
            let (before, after) = ((from - start).max(0), (end - to).max(0));
            let (at, reach) = match before > after {
                true => (start, before),
                false => (to, after),
            };
            (before + after >= TOLD).then(|| Overflow {
                axis,
                length: before + after,
                area: match axis {
                    Axis::Row => Frame {
                        x: at,
                        cx: reach,
                        ..room
                    },
                    Axis::Column => Frame {
                        y: at,
                        cy: reach,
                        ..room
                    },
                },
            })
        };
        [Axis::Row, Axis::Column]
            .into_iter()
            .filter_map(past)
            .collect()
    }
}

impl GridTracks {
    /// The cell holding the point `(x, y)` (EMU), as its column and row from zero; a point in
    /// the gap between two tracks belongs to the nearer of them. `None` outside the grid's
    /// tracks.
    #[must_use]
    pub fn cell_at(&self, x: i64, y: i64) -> Option<(usize, usize)> {
        Some((track_at(&self.columns, x)?, track_at(&self.rows, y)?))
    }

    /// The number a style names the start of its `track`th column (`axis` across) or row (down)
    /// by, tracks counted from zero: from 1 at the first track the container states, and for
    /// one its items added before that, where no counted number reaches, the negative number
    /// counted from the end of the stated tracks.
    #[must_use]
    pub fn line(&self, axis: Axis, track: usize) -> i64 {
        let stated = match axis {
            Axis::Row => &self.stated.0,
            Axis::Column => &self.stated.1,
        };
        match track.checked_sub(stated.start) {
            Some(from) => from as i64 + 1,
            None => track as i64 - stated.end as i64 - 1,
        }
    }

    /// The area the `columns` by `rows` cells from `(column, row)` cover, from the first
    /// track's start to the last's end; `None` where it runs past the tracks.
    #[must_use]
    pub fn area(&self, column: usize, row: usize, columns: usize, rows: usize) -> Option<Frame> {
        let across = self
            .columns
            .get(column)
            .zip(self.columns.get(column + columns.max(1) - 1))?;
        let down = self
            .rows
            .get(row)
            .zip(self.rows.get(row + rows.max(1) - 1))?;
        Some(Frame {
            x: across.0.0,
            y: down.0.0,
            cx: across.1.1 - across.0.0,
            cy: down.1.1 - down.0.0,
        })
    }
}

/// The track holding `v`, the nearer neighbour in a gap; `None` past the first or last.
pub(crate) fn track_at(tracks: &[(i64, i64)], v: i64) -> Option<usize> {
    let (first, last) = (tracks.first()?, tracks.last()?);
    if v < first.0 || v > last.1 {
        return None;
    }
    tracks
        .iter()
        .enumerate()
        .min_by_key(|(_, (a, b))| {
            if v < *a {
                a - v
            } else if v > *b {
                v - b
            } else {
                0
            }
        })
        .map(|(i, _)| i)
}

fn holds(f: &Frame, x: i64, y: i64) -> bool {
    x >= f.x && x <= f.x + f.cx && y >= f.y && y <= f.y + f.cy
}
