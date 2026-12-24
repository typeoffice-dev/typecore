//! Layout: taffy's flex, grid, block and positioned placement computed into absolute frames, measuring text
//! through `typeslides-text`.
//!
//! A caller hands over a tree of [`LayoutNode`]s, each with a `taffy::Style` as it is
//! (re-exported as [`taffy`], so every crate builds the same version) and a key the
//! caller chooses, usually the node's provenance. taffy computes the boxes; this crate
//! reads them back as absolute [`Frame`]s in whole EMU, keyed the same way. It knows
//! nothing of shapes, text or autofit: a leaf's size is whatever the caller's measure
//! function answers.
//!
//! **Units.** Every length in a style, every constraint a measure function receives and
//! every size it answers is in EMU. taffy computes in `f32`; a slide's width, 12,192,000
//! EMU, is held exactly, and a length under 8,388,608 EMU (8.7 in) to half an EMU. A
//! measured leaf size is raised to the next whole EMU before taffy sees it, so a box is
//! never narrower than its words measured. The frames are rounded once, at the end, to
//! the nearest whole EMU with an exact half going to the even one
//! (`docs/design/model.md`, units); taffy's own rounding, which takes a half away from
//! zero, is turned off.

mod anchor;
mod cells;
pub mod css;
mod edit;
mod fit;
mod sizing;
pub mod smartart;
pub mod snap;
mod spacing;
mod tracks;

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;

pub use cells::{CellBlock, Spanned, ToCells};
pub use edit::{Arrangement, Axis, GridCells, Insertion, LaidNode, Limits, Overflow, Shrunk, TOLD};
pub use fit::Fit;
pub use sizing::{Flow, SaidBy, Sizing, as_long_as_content, stretches};
pub use spacing::{GapBand, Spacing};
pub use taffy;
use taffy::{AvailableSpace, DetailedLayoutInfo, NodeId, Size, Style, TaffyError, TaffyTree};
use tracks::Written;
pub use tracks::{TrackSize, TracksChanged};

/// One node of the tree to lay out.
///
/// `S` is the node's style: a `taffy::Style` for a tree that is laid out, or the form a
/// caller keeps a plan in between layouts, turned into taffy's by [`LayoutNode::map_style`]
/// before [`layout`] is called.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutNode<K, C, S = Style> {
    /// What the node's frame is filed under. Unique in the tree.
    pub key: K,
    pub style: S,
    pub kind: NodeKind<K, C, S>,
    /// For an out-of-flow node (`absolute` or `fixed`), the node its inset is measured from in place
    /// of its containing block: an element placed against another element.
    pub anchor: Option<K>,
}

/// A container of children, or a leaf the caller measures.
#[derive(Debug, Clone, PartialEq)]
pub enum NodeKind<K, C, S = Style> {
    Container(Vec<LayoutNode<K, C, S>>),
    /// A leaf and what the measure function needs to size it.
    Leaf(C),
}

impl<K, C, S> LayoutNode<K, C, S> {
    /// A container laid out by `style`.
    pub fn container(key: K, style: S, children: Vec<LayoutNode<K, C, S>>) -> Self {
        LayoutNode {
            key,
            style,
            kind: NodeKind::Container(children),
            anchor: None,
        }
    }

    /// Its children in the order they are written; none for a leaf.
    #[must_use]
    pub fn children(&self) -> &[LayoutNode<K, C, S>] {
        match &self.kind {
            NodeKind::Container(children) => children,
            NodeKind::Leaf(_) => &[],
        }
    }

    /// A leaf sized by the measure function from `context`.
    pub fn leaf(key: K, style: S, context: C) -> Self {
        LayoutNode {
            key,
            style,
            kind: NodeKind::Leaf(context),
            anchor: None,
        }
    }

    /// The same node placed against `anchor` rather than its parent.
    #[must_use]
    pub fn anchored(mut self, anchor: K) -> Self {
        self.anchor = Some(anchor);
        self
    }

    /// The same tree with each node's style turned into another form by `f`, in pre-order.
    pub fn map_style<T>(&self, f: &mut impl FnMut(&S) -> T) -> LayoutNode<K, C, T>
    where
        K: Clone,
        C: Clone,
    {
        LayoutNode {
            key: self.key.clone(),
            style: f(&self.style),
            kind: match &self.kind {
                NodeKind::Container(children) => {
                    NodeKind::Container(children.iter().map(|c| c.map_style(f)).collect())
                }
                NodeKind::Leaf(context) => NodeKind::Leaf(context.clone()),
            },
            anchor: self.anchor.clone(),
        }
    }
}

/// The room a leaf is being laid out at, in EMU. `None` on an axis is a probe for the
/// natural size.
///
/// A size taffy already knows (a definite or stretched width) is the leaf's size on that
/// axis and is measured at; otherwise a definite available space is the room to fit,
/// and taffy's min-content and max-content queries are no room at all. taffy hands a
/// leaf its content box, so a leaf's padding is never part of the room; a text leaf
/// carries its insets in its own request and takes no padding.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MeasureConstraint {
    pub width: Option<f64>,
    pub height: Option<f64>,
    /// The width taffy has already settled, apart from the room: a leaf that keeps its
    /// own proportions (a picture) answers the other axis from it.
    pub known_width: Option<f64>,
    pub known_height: Option<f64>,
}

impl MeasureConstraint {
    fn of(known: Size<Option<f32>>, available: Size<AvailableSpace>) -> Self {
        let axis = |known: Option<f32>, available: AvailableSpace| {
            known
                .or(match available {
                    AvailableSpace::Definite(v) => Some(v),
                    AvailableSpace::MinContent | AvailableSpace::MaxContent => None,
                })
                .map(|v| f64::from(v).max(0.0))
        };
        let settled = |v: Option<f32>| v.map(|v| f64::from(v).max(0.0));
        MeasureConstraint {
            width: axis(known.width, available.width),
            height: axis(known.height, available.height),
            known_width: settled(known.width),
            known_height: settled(known.height),
        }
    }
}

/// A leaf's measured size, in EMU.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LeafSize {
    pub width: f64,
    pub height: f64,
}

/// A node's box in whole EMU, from the root's origin.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Frame {
    pub x: i64,
    pub y: i64,
    pub cx: i64,
    pub cy: i64,
}

/// A grid container's tracks, each as its start and end in whole EMU from the root's
/// origin, columns left to right and rows top to bottom. The editor reads them to show
/// the cells a child can be moved to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GridTracks {
    pub columns: Vec<(i64, i64)>,
    pub rows: Vec<(i64, i64)>,
    /// The columns and the rows the container states itself (`grid-template-columns`,
    /// `grid-template-rows`), among all of them: its items made the others.
    pub stated: (Range<usize>, Range<usize>),
    /// How long each column and each row is written to be.
    pub sizes: (Vec<TrackSize>, Vec<TrackSize>),
    /// Whether the list of the columns and the one of the rows can be written again from
    /// `sizes` ([`GridTracks::listed`]).
    pub listed: (bool, bool),
}

/// A laid-out tree: every node's frame, every grid container's tracks, and every node's place
/// in the tree, which the answers an editor asks while dragging read ([`Laid::insertion`],
/// [`Laid::container_at`], [`Laid::shrunk`], [`Laid::gaps`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Laid<K> {
    pub frames: BTreeMap<K, Frame>,
    pub grids: BTreeMap<K, GridTracks>,
    pub nodes: BTreeMap<K, LaidNode<K>>,
    /// The root's key.
    pub root: K,
}

/// What stops a tree being laid out.
#[derive(Debug, Clone, PartialEq)]
pub enum LayoutError<K, E> {
    Taffy(TaffyError),
    /// The measure function refused a leaf.
    Measure {
        key: K,
        error: E,
    },
    /// Two nodes are filed under one key.
    DuplicateKey(K),
    /// A node is anchored to a key no node has.
    UnknownAnchor {
        node: K,
        anchor: K,
    },
    /// A node is anchored but is in flow (`static`, `relative` or `sticky`), so nothing
    /// would read the anchor; only `absolute` and `fixed` nodes take one.
    AnchorInFlow(K),
    /// Anchors that lead back to where they started, in the order followed.
    AnchorCycle(Vec<K>),
}

impl<K: fmt::Debug, E: fmt::Display> fmt::Display for LayoutError<K, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LayoutError::Taffy(e) => write!(f, "taffy rejected the tree: {e}"),
            LayoutError::Measure { key, error } => {
                write!(f, "{key:?} could not be measured: {error}")
            }
            LayoutError::DuplicateKey(k) => write!(f, "two nodes are filed under {k:?}"),
            LayoutError::UnknownAnchor { node, anchor } => {
                write!(f, "{node:?} is anchored to {anchor:?}, which no node is")
            }
            LayoutError::AnchorInFlow(k) => {
                write!(f, "{k:?} is anchored but in flow")
            }
            LayoutError::AnchorCycle(keys) => {
                write!(f, "anchors lead back on themselves: {keys:?}")
            }
        }
    }
}

impl<K: fmt::Debug, E: fmt::Debug + fmt::Display> std::error::Error for LayoutError<K, E> {}

impl<K, E> From<TaffyError> for LayoutError<K, E> {
    fn from(e: TaffyError) -> Self {
        LayoutError::Taffy(e)
    }
}

/// A node as the tree was flattened: its key, the node its location is measured from,
/// its anchor and its leaf context.
struct Entry<'a, K, C> {
    key: &'a K,
    style: &'a Style,
    parent: Option<usize>,
    /// The nearest positioned ancestor, or the root: what an `absolute` inset on this node is
    /// measured from. `None` for the root.
    positioned: Option<usize>,
    /// The node taffy measures this node's location from: its parent in flow, and for an
    /// out-of-flow node its containing block, the nearest positioned ancestor (`absolute`)
    /// or the root (`fixed`), as taffy hoists it there.
    origin_from: Option<usize>,
    anchor: Option<&'a K>,
    out_of_flow: bool,
    leaf: Option<&'a C>,
    id: NodeId,
}

/// Lays `root` out in `available` room (EMU; `None` is room to the node's natural size)
/// and answers every node's frame and every grid's tracks, measuring each leaf through
/// `measure`.
pub fn layout<K, C, E>(
    root: &LayoutNode<K, C>,
    available: (Option<f64>, Option<f64>),
    mut measure: impl FnMut(&C, MeasureConstraint) -> Result<LeafSize, E>,
) -> Result<Laid<K>, LayoutError<K, E>>
where
    K: Ord + Clone,
{
    let mut tree: TaffyTree<usize> = TaffyTree::new();
    tree.disable_rounding();
    let mut entries: Vec<Entry<'_, K, C>> = Vec::new();
    let root_id = build(&mut tree, &mut entries, root, None, None)?;

    let mut seen = BTreeMap::new();
    for (i, e) in entries.iter().enumerate() {
        if seen.insert(e.key, i).is_some() {
            return Err(LayoutError::DuplicateKey(e.key.clone()));
        }
    }

    let space = |v: Option<f64>| match v {
        Some(v) => AvailableSpace::Definite(v as f32),
        None => AvailableSpace::MaxContent,
    };
    let mut failure: Option<LayoutError<K, E>> = None;
    tree.compute_layout_with_measure(
        root_id,
        Size {
            width: space(available.0),
            height: space(available.1),
        },
        |inputs, _id, context, style| {
            taffy::compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, available_space| {
                    let Some(leaf) = context.and_then(|i| entries[*i].leaf.map(|c| (*i, c))) else {
                        return Size::ZERO;
                    };
                    let constraint = MeasureConstraint::of(known, available_space);
                    match measure(leaf.1, constraint) {
                        // Raised to whole EMU so taffy never narrows a box below what
                        // its contents measured.
                        Ok(size) => Size {
                            width: size.width.max(0.0).ceil() as f32,
                            height: size.height.max(0.0).ceil() as f32,
                        },
                        Err(error) => {
                            if failure.is_none() {
                                failure = Some(LayoutError::Measure {
                                    key: entries[leaf.0].key.clone(),
                                    error,
                                });
                            }
                            Size::ZERO
                        }
                    }
                },
            )
        },
    )?;
    if let Some(error) = failure {
        return Err(error);
    }

    // Absolute origins in f64, parents first: entries are in pre-order.
    let mut origin = vec![(0.0_f64, 0.0_f64); entries.len()];
    let mut size = vec![(0.0_f64, 0.0_f64); entries.len()];
    for (i, e) in entries.iter().enumerate() {
        let l = tree.layout(e.id)?;
        let (px, py) = e.origin_from.map_or((0.0, 0.0), |p| origin[p]);
        origin[i] = (px + f64::from(l.location.x), py + f64::from(l.location.y));
        size[i] = (f64::from(l.size.width), f64::from(l.size.height));
    }
    anchor::resolve(&entries, &seen, &mut origin)?;

    let round = |v: f64| v.round_ties_even() as i64;
    let mut grids = BTreeMap::new();
    let mut cells = vec![None; entries.len()];
    for (i, e) in entries.iter().enumerate() {
        if let DetailedLayoutInfo::Grid(info) = tree.detailed_layout_info(e.id) {
            let (ox, oy) = origin[i];
            let tracks = |lines: &[taffy::Line<f32>], o: f64| {
                lines
                    .iter()
                    .map(|l| (round(o + f64::from(l.start)), round(o + f64::from(l.end))))
                    .collect()
            };
            let stated = |before: u16, count: u16| {
                let from = usize::from(before);
                from..from + usize::from(count)
            };
            let columns: Vec<(i64, i64)> = tracks(&info.columns.positions, ox);
            let rows: Vec<(i64, i64)> = tracks(&info.rows.positions, oy);
            let stated = (
                stated(
                    info.columns.negative_implicit_tracks,
                    info.columns.explicit_tracks,
                ),
                stated(
                    info.rows.negative_implicit_tracks,
                    info.rows.explicit_tracks,
                ),
            );
            let across = Written::of(e.style, Axis::Row, &stated.0, columns.len());
            let down = Written::of(e.style, Axis::Column, &stated.1, rows.len());
            let tracks = GridTracks {
                columns,
                rows,
                stated,
                sizes: (across.sizes, down.sizes),
                listed: (across.listed, down.listed),
            };
            // taffy answers for the children it placed in the cells, in the order they are
            // written.
            let placed = entries.iter().enumerate().filter(|(_, child)| {
                child.parent == Some(i)
                    && !child.out_of_flow
                    && child.style.display != taffy::Display::None
            });
            for ((child, _), item) in placed.zip(&info.items) {
                cells[child] = Some(GridCells::of(item, &tracks));
            }
            grids.insert(e.key.clone(), tracks);
        }
    }
    let frames = entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let frame = Frame {
                x: round(origin[i].0),
                y: round(origin[i].1),
                cx: round(size[i].0),
                cy: round(size[i].1),
            };
            (e.key.clone(), frame)
        })
        .collect();
    let mut spacing = Vec::with_capacity(entries.len());
    let mut margins = Vec::with_capacity(entries.len());
    for e in &entries {
        let laid = tree.layout(e.id)?;
        spacing.push(match e.leaf {
            Some(_) => None,
            None => Some(Spacing::of(e.style, laid)),
        });
        let m = laid.margin;
        margins.push((
            round(f64::from(m.left + m.right)),
            round(f64::from(m.top + m.bottom)),
        ));
    }
    let nodes = edit::nodes(&entries, &spacing, &margins, &cells, &mut measure)?;
    Ok(Laid {
        frames,
        grids,
        nodes,
        root: root.key.clone(),
    })
}

/// Adds `node` and its descendants to `tree` in pre-order, recording each in `entries`.
fn build<'a, K, C, E>(
    tree: &mut TaffyTree<usize>,
    entries: &mut Vec<Entry<'a, K, C>>,
    node: &'a LayoutNode<K, C>,
    parent: Option<usize>,
    positioned: Option<usize>,
) -> Result<NodeId, LayoutError<K, E>> {
    let index = entries.len();
    let id = tree.new_leaf_with_context(node.style.clone(), index)?;
    let root = parent.map(|_| 0);
    let origin_from = match node.style.position {
        taffy::Position::Absolute => positioned.or(root),
        taffy::Position::Fixed => root,
        taffy::Position::Static | taffy::Position::Relative | taffy::Position::Sticky => parent,
    };
    let positioned_ancestor = parent.map(|_| positioned.unwrap_or(0));
    // The root claims every out-of-flow box; below it, a positioned node claims the
    // absolute ones (taffy's `CoreStyle::is_containing_block`).
    let positioned = if parent.is_none() || node.style.position.is_positioned() {
        Some(index)
    } else {
        positioned
    };
    entries.push(Entry {
        key: &node.key,
        style: &node.style,
        parent,
        positioned: positioned_ancestor,
        origin_from,
        anchor: node.anchor.as_ref(),
        out_of_flow: node.style.position.is_out_of_flow(),
        leaf: match &node.kind {
            NodeKind::Leaf(c) => Some(c),
            NodeKind::Container(_) => None,
        },
        id,
    });
    if let NodeKind::Container(children) = &node.kind {
        for child in children {
            let child_id = build(tree, entries, child, Some(index), positioned)?;
            tree.add_child(id, child_id)?;
        }
    }
    Ok(id)
}
