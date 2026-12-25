//! Where a dragged element would go in the page's layout, read off the tree the build laid
//! out (`typecore_layout::Laid`): the container under the pointer, the place among its
//! children or the grid cell an element would take there, and the sibling an arrow key swaps
//! a layout item with.
//!
//! Every answer is the layout's ([`Laid::container_at`], [`Laid::insertion`],
//! [`Laid::to_cell`], [`Laid::cell_beside`]); the canvas only turns page px into EMU and
//! back. A [`PageLayout`] belongs to one build of one page: the caller makes it again from
//! the build that redrew the page, as the canvas draws the page again
//! (`CanvasState::invalidate`).

use std::collections::{BTreeMap, BTreeSet};

use typecore_draw::{NodeKey, Point, Rect};
use typecore_layout::{Arrangement, Axis, CellBlock, Frame, Laid, ToCells};
use typecore_registry::layout::PlanKey;
use typecore_units::{DEFAULT_DPI, EMU_PER_INCH};

mod layouts;
mod sizes;
mod tracks;

pub use layouts::{Gap, KeyedLayout, Past, Shortened};
pub use sizes::Rest;
pub use tracks::Track;

/// EMU in a page px.
pub(crate) const EMU_PER_PX: f64 = EMU_PER_INCH as f64 / DEFAULT_DPI as f64;

/// How far outside its container, in screen points, a dragged layout item still goes back
/// into it; past this it is taken out of the layout and placed free (layout-ui.md 「배치에서
/// 빼기」).
pub const LEAVE_REACH: f64 = 12.0;

/// Where a dropped element goes in a layout container.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// Among the container's in-flow children, at `index` with the dragged elements left
    /// out: before `before`, or at the end.
    Among {
        container: PlanKey,
        index: usize,
        before: Option<PlanKey>,
    },
    /// In a grid whose items state their cells, the first of what is dropped starting at the
    /// cell `(column, row)`, counted from zero; `occupant` is the item already there, which it
    /// trades cells with.
    Cell {
        container: PlanKey,
        column: usize,
        row: usize,
        occupant: Option<PlanKey>,
    },
}

impl Place {
    /// The layout the place is in.
    #[must_use]
    pub fn container(&self) -> &PlanKey {
        match self {
            Place::Among { container, .. } | Place::Cell { container, .. } => container,
        }
    }
}

/// What a drag carries, as a layout it is dropped in reads it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Carried<'a> {
    /// The layout nodes it moves.
    pub items: &'a [&'a PlanKey],
    /// How many more things it brings that no layout places: elements that stand free, or one
    /// being inserted.
    pub new: usize,
    /// The page point it began at: an item over several cells of a grid is held at the one there.
    pub pressed: Option<(f64, f64)>,
}

/// What a drop at a point would do, with what edit mode draws for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Drop {
    pub place: Place,
    /// The container's frame as it is seen ([`PageLayout::drop_area`]), in page px.
    pub container: Rect,
    pub mark: Mark,
    /// Whether what is dragged stands there already, so that the drop changes nothing.
    pub stays: bool,
}

impl Drop {
    /// Whether other items hold the cells it would take, so that nothing is dropped.
    #[must_use]
    pub fn is_held(&self) -> bool {
        matches!(&self.mark, Mark::Cells(cells) if cells.held == Held::Taken)
    }
}

/// The mark drawn where a drop would go, in page px.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// The insertion line between two children.
    Line([Point; 2]),
    /// The cells what is dropped would cover.
    Cells(CellMark),
}

/// The cells a drop takes, in page px.
#[derive(Clone, Debug, PartialEq)]
pub struct CellMark {
    /// The cells of each thing dropped.
    pub areas: Vec<Rect>,
    pub held: Held,
}

/// What stands in the cells of a drop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Held {
    /// Nothing: they are open.
    Open,
    /// Another item, which gets the cells `back` in their place, from the cell `cell` (its column
    /// and its row, counted from zero).
    Trades { back: Rect, cell: (usize, usize) },
    /// Other items, so that nothing can be dropped there.
    Taken,
}

/// The laid-out tree of one page, with its nodes matched to the elements the page draws.
#[derive(Clone, Debug)]
pub struct PageLayout {
    /// The page's key.
    pub page: String,
    laid: Laid<PlanKey>,
    /// The layout node each drawn element was laid out as (a leaf, or a `Box` written as a
    /// group), and each layout a person can select.
    plans: BTreeMap<NodeKey, PlanKey>,
    elements: BTreeMap<PlanKey, NodeKey>,
    /// The layouts a person can select ([`PageLayout::with_layouts`]).
    layouts: BTreeMap<NodeKey, KeyedLayout>,
    /// The nodes made one for each item of a list, by a number their list has of its own
    /// ([`PageLayout::with_lists`]).
    lists: BTreeMap<PlanKey, usize>,
    /// The component every item of a layout is a call of ([`PageLayout::with_components`]).
    components: BTreeMap<NodeKey, String>,
    /// The drawn elements whose text the build fits.
    refits: BTreeSet<NodeKey>,
    /// The number of the build it was laid out from, when the caller names it: a drop is
    /// placed only against the layout of the build the page was drawn from.
    build: Option<u64>,
}

impl PageLayout {
    /// The laid-out tree `laid` of the page `page` (its key), with the layout node each drawn
    /// element was laid out as (`plans`) and the drawn elements whose text the build fits
    /// (`refits`): what the product's build placed on the page.
    #[must_use]
    pub fn new(
        page: String,
        laid: Laid<PlanKey>,
        plans: BTreeMap<NodeKey, PlanKey>,
        refits: BTreeSet<NodeKey>,
    ) -> Self {
        let elements = plans.iter().map(|(k, p)| (p.clone(), k.clone())).collect();
        PageLayout {
            page,
            laid,
            plans,
            elements,
            layouts: BTreeMap::new(),
            lists: BTreeMap::new(),
            components: BTreeMap::new(),
            refits,
            build: None,
        }
    }

    /// This layout, with the nodes one piece of source makes several of in the same container
    /// (one for each item of a list), by a number their list has of its own. Nothing is written
    /// between two items of a list, so a drop and an arrow key pass over the places between
    /// them, and an item stays among those of its list.
    #[must_use]
    pub fn with_lists(mut self, lists: BTreeMap<PlanKey, usize>) -> Self {
        self.lists = lists;
        self
    }

    /// This layout, named as laid out from the build numbered `build`.
    #[must_use]
    pub fn with_build(mut self, build: u64) -> Self {
        self.build = Some(build);
        self
    }

    /// The number of the build it was laid out from, when it was named.
    #[must_use]
    pub fn build(&self) -> Option<u64> {
        self.build
    }

    /// The layout node the drawn element or the selectable layout `key` was laid out as.
    #[must_use]
    pub fn plan(&self, key: &NodeKey) -> Option<&PlanKey> {
        self.plans.get(key)
    }

    /// Whether the build fits the text of the drawn element `key` (a `Box` leaf, or a shape
    /// that asks for `autofit`), which a composing overlay then fits again as the build will.
    #[must_use]
    pub fn refits(&self, key: &NodeKey) -> bool {
        self.refits.contains(key)
    }

    /// The drawn element or the selectable layout the layout node `plan` stands for.
    #[must_use]
    pub fn element(&self, plan: &PlanKey) -> Option<&NodeKey> {
        self.elements.get(plan)
    }

    /// The container that places the drawn element `key` in its flow; `None` for an element
    /// placed free (a `frame`, or an inset out of the flow) or one the layout does not hold.
    #[must_use]
    pub fn container_of(&self, key: &NodeKey) -> Option<&PlanKey> {
        let node = self.laid.nodes.get(self.plan(key)?)?;
        let parent = node.parent.as_ref()?;
        let arranges = self
            .laid
            .nodes
            .get(parent)
            .is_some_and(|p| p.arrangement != Arrangement::None);
        (node.in_flow && arranges).then_some(parent)
    }

    /// The frame of the layout node `plan`, in page px.
    #[must_use]
    pub fn frame(&self, plan: &PlanKey) -> Option<Rect> {
        self.laid.frames.get(plan).map(rect)
    }

    /// What a drop of `carried` at the page point `at` would do, its layout nodes left out: in the innermost container under the point that arranges children, the page
    /// root only when it lays out children of its own. `None` where the point is over no
    /// such container.
    #[must_use]
    pub fn drop_at(&self, at: (f64, f64), carried: &Carried<'_>) -> Option<Drop> {
        let dragged = carried.items;
        let (x, y) = emu(at);
        let container = self.laid.container_at(x, y, dragged.first().copied());
        let root = container == &self.laid.root;
        if root && !self.arranges_children(container, dragged) {
            return None;
        }
        // A container spanning the page is under every point across it: there it takes a drop
        // only over the items it lays out.
        if !self.drop_area(container).is_some_and(|r| holds(r, at)) {
            return None;
        }
        self.drop_in(container, at, carried)
    }

    /// The area, in page px, a drop goes into `container` within: its frame, save along an
    /// axis the container spans the whole page on (the page root, a `Box` written with no
    /// position or size, which a column stretches over the page's height), where a person sees
    /// it only as its items: there the area is the bounds of its in-flow children (the frame
    /// while it has none). A layout item dragged past this area by more than [`LEAVE_REACH`]
    /// is taken out of the layout.
    #[must_use]
    pub fn drop_area(&self, container: &PlanKey) -> Option<Rect> {
        self.laid.seen(container).as_ref().map(rect)
    }

    /// What a drop of `carried` at the page point `at` into `container` would do, its layout nodes
    /// left out.
    #[must_use]
    pub fn drop_in(
        &self,
        container: &PlanKey,
        at: (f64, f64),
        carried: &Carried<'_>,
    ) -> Option<Drop> {
        let dragged = carried.items;
        let node = self.laid.nodes.get(container)?;
        let frame = self.drop_area(container)?;
        let (x, y) = emu(at);
        match node.arrangement {
            Arrangement::Grid { placed: true, .. } => {
                let tracks = self.laid.grids.get(container)?;
                let held = carried
                    .pressed
                    .map(emu)
                    .and_then(|(x, y)| tracks.cell_at(x, y));
                // How far into the first item the pointer holds it, in cells.
                let grip = dragged
                    .first()
                    .and_then(|d| self.laid.cells_in(container, d))
                    .zip(held)
                    .filter(|(block, held)| block.holds(*held))
                    .map_or((0, 0), |(block, (column, row))| {
                        (column - block.column, row - block.row)
                    });
                let at = tracks.cell_at(x, y)?;
                let to = self
                    .laid
                    .to_cell(container, dragged, carried.new, at, grip)?;
                self.cell_drop(container, carried, to)
            }
            _ => {
                let insertion =
                    self.laid
                        .insertion_where(container, x, y, dragged, |before, after| {
                            self.opens(container, dragged, before, after)
                        })?;
                let (a, b) = insertion.line;
                Some(Drop {
                    stays: self.stand_at(container, dragged, insertion.index),
                    place: Place::Among {
                        container: insertion.container,
                        index: insertion.index,
                        before: insertion.before,
                    },
                    container: frame,
                    mark: Mark::Line([point(a), point(b)]),
                })
            }
        }
    }

    /// The drop of `carried` in the cells `to` of the grid `container`.
    fn cell_drop(
        &self,
        container: &PlanKey,
        carried: &Carried<'_>,
        to: ToCells<PlanKey>,
    ) -> Option<Drop> {
        let tracks = self.laid.grids.get(container)?;
        let area = |b: &CellBlock| {
            let frame = tracks.area(b.column, b.row, b.columns, b.rows)?;
            Some(rect(&frame))
        };
        let first = to.cells.first()?;
        let mut stand = carried.items.iter().zip(&to.cells);
        Some(Drop {
            stays: !to.taken
                && carried.new == 0
                && stand.all(|(item, b)| self.laid.cells_in(container, item) == Some(*b)),
            container: self.drop_area(container)?,
            place: Place::Cell {
                container: container.clone(),
                column: first.column,
                row: first.row,
                occupant: to.trades.as_ref().map(|(item, _)| item.clone()),
            },
            mark: Mark::Cells(CellMark {
                areas: to.cells.iter().filter_map(area).collect(),
                held: match &to.trades {
                    _ if to.taken => Held::Taken,
                    Some((_, back)) => Held::Trades {
                        back: area(back)?,
                        cell: (back.column, back.row),
                    },
                    None => Held::Open,
                },
            }),
        })
    }

    /// The place an arrow key moves the layout item `key` to: one step along its container's
    /// flow, `forward` with the flow or back against it, given as the place among its
    /// siblings with itself left out; in a grid whose items state their cells the cell beside,
    /// which an item there trades. `None` for an element no flow places, an arrow across the
    /// flow, a step past either end, and one into cells the item cannot have.
    #[must_use]
    pub fn step(&self, key: &NodeKey, axis: Axis, forward: bool) -> Option<Place> {
        let plan = self.plan(key)?;
        let container = self.container_of(key)?;
        let node = self.laid.nodes.get(container)?;
        let (along, reverse) = match node.arrangement {
            Arrangement::Flex { axis, reverse, .. } => (axis, reverse),
            Arrangement::Grid {
                fills,
                placed: false,
            } => (fills, false),
            Arrangement::Block => (Axis::Column, false),
            Arrangement::Grid { placed: true, .. } => {
                let one = if forward { 1 } else { -1 };
                let by = match axis {
                    Axis::Row => (one, 0),
                    Axis::Column => (0, one),
                };
                let to = self.laid.cell_beside(container, plan, by)?;
                let carried = Carried {
                    items: &[plan],
                    ..Carried::default()
                };
                return Some(self.cell_drop(container, &carried, to)?.place);
            }
            Arrangement::None => return None,
        };
        if along != axis {
            return None;
        }
        let siblings = self.flow_of(container);
        let at = siblings.iter().position(|c| *c == plan)?;
        let others: Vec<&PlanKey> = siblings.into_iter().filter(|c| *c != plan).collect();
        let open = |index: &usize| {
            let before = index.checked_sub(1).and_then(|i| others.get(i)).copied();
            self.opens(container, &[plan], before, others.get(*index).copied())
        };
        let index = match forward != reverse {
            true => (at + 1..=others.len()).find(open),
            false => (0..at).rev().find(open),
        }?;
        Some(Place::Among {
            container: container.clone(),
            index,
            before: others.get(index).map(|k| (*k).clone()),
        })
    }

    /// `place`, given by the layout of an earlier build of this page, in this one: its container
    /// and the item beside it are the nodes written with the JSX keys theirs had, or, when every
    /// change since kept each node in its place (`kept`), those at their paths. Its index is the
    /// one given. `None` when either is found no more.
    #[must_use]
    pub fn found(&self, place: &Place, kept: bool) -> Option<Place> {
        let node = |plan: &PlanKey| self.plan_found(plan, kept);
        let beside = |plan: &Option<PlanKey>| match plan {
            Some(plan) => node(plan).map(Some),
            None => Some(None),
        };
        Some(match place {
            Place::Among {
                container,
                index,
                before,
            } => Place::Among {
                container: node(container)?,
                index: *index,
                before: beside(before)?,
            },
            Place::Cell {
                container,
                column,
                row,
                occupant,
            } => Place::Cell {
                container: node(container)?,
                column: *column,
                row: *row,
                occupant: beside(occupant)?,
            },
        })
    }

    /// The node of this layout that `plan`, of an earlier build of the page, is now
    /// ([`Self::found`]).
    fn plan_found(&self, plan: &PlanKey, kept: bool) -> Option<PlanKey> {
        let mut nodes = self.laid.nodes.keys();
        if kept {
            return nodes.find(|now| now.path == plan.path).cloned();
        }
        plan.key.as_ref()?;
        let mut same = nodes.filter(|now| now.key == plan.key);
        let (now, None) = (same.next()?, same.next()) else {
            return None;
        };
        Some(now.clone())
    }

    /// The children of `container` its flow places, in the order they are written.
    fn flow_of(&self, container: &PlanKey) -> Vec<&PlanKey> {
        self.laid.nodes.get(container).map_or(Vec::new(), |n| {
            n.children
                .iter()
                .filter(|c| self.laid.nodes.get(*c).is_some_and(|n| n.in_flow))
                .collect()
        })
    }

    /// Whether the nodes `dragged` can be written in `container` between its children `before`
    /// and `after` (`None` at an end): an item of a list beside another item of the list, and
    /// anything else where the two are not items of one list.
    fn opens(
        &self,
        container: &PlanKey,
        dragged: &[&PlanKey],
        before: Option<&PlanKey>,
        after: Option<&PlanKey>,
    ) -> bool {
        let list = |k: Option<&PlanKey>| k.and_then(|k| self.lists.get(k));
        let (before, after) = (list(before), list(after));
        let inside = before.filter(|_| before == after);
        dragged
            .iter()
            .map(|d| {
                // An item is held by its list where other items of the list stand.
                self.lists.get(*d).filter(|own| {
                    self.flow_of(container)
                        .iter()
                        .any(|c| !dragged.contains(c) && self.lists.get(*c) == Some(*own))
                })
            })
            .chain(dragged.is_empty().then_some(None))
            .all(|own| match own {
                Some(own) => before == Some(own) || after == Some(own),
                None => inside.is_none(),
            })
    }

    /// Whether putting the nodes `dragged` at `index` among the other children of `container`
    /// leaves every child where it stands.
    fn stand_at(&self, container: &PlanKey, dragged: &[&PlanKey], index: usize) -> bool {
        let flow = self.flow_of(container);
        let first = flow.iter().position(|c| dragged.contains(c));
        first == Some(index)
            && flow[index..]
                .iter()
                .take(dragged.len())
                .all(|c| dragged.contains(c))
    }

    /// Whether `container` lays out an in-flow child other than the dragged nodes.
    fn arranges_children(&self, container: &PlanKey, dragged: &[&PlanKey]) -> bool {
        self.laid.nodes.get(container).is_some_and(|n| {
            n.arrangement != Arrangement::None
                && n.children.iter().any(|c| {
                    !dragged.contains(&c) && self.laid.nodes.get(c).is_some_and(|n| n.in_flow)
                })
        })
    }
}

/// `px` page px in whole EMU.
fn whole(px: f64) -> i64 {
    (px * EMU_PER_PX).round() as i64
}

/// The page point `at` in whole EMU.
fn emu(at: (f64, f64)) -> (i64, i64) {
    (whole(at.0), whole(at.1))
}

/// Whether `r` holds the page point `at`, edges included.
pub(crate) fn holds(r: Rect, at: (f64, f64)) -> bool {
    at.0 >= r.x && at.0 <= r.right() && at.1 >= r.y && at.1 <= r.bottom()
}

fn point((x, y): (i64, i64)) -> Point {
    Point::new(x as f64 / EMU_PER_PX, y as f64 / EMU_PER_PX)
}

fn rect(f: &Frame) -> Rect {
    Rect::new(
        f.x as f64 / EMU_PER_PX,
        f.y as f64 / EMU_PER_PX,
        f.cx as f64 / EMU_PER_PX,
        f.cy as f64 / EMU_PER_PX,
    )
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use typecore_layout::{Arrangement, Laid, LaidNode, Limits};
    use typecore_registry::layout::PlanKey;

    use super::{PageLayout, Place};

    fn plan(key: Option<&str>, path: &[usize]) -> PlanKey {
        PlanKey {
            source: None,
            key: key.map(str::to_owned),
            path: path.to_vec(),
        }
    }

    /// A page laid out as a root over `nodes`.
    fn page(nodes: &[PlanKey]) -> PageLayout {
        let node = || LaidNode {
            parent: None,
            children: Vec::new(),
            arrangement: Arrangement::Block,
            in_flow: true,
            positioned_ancestor: None,
            anchor: None,
            authored: (None, None),
            min_content: None,
            limits: (Limits::default(), Limits::default()),
            fitted: (false, false),
            grows: false,
            shrinks: false,
            margins: (0, 0),
            spacing: None,
            cells: None,
        };
        let root = plan(None, &[]);
        let laid = Laid {
            frames: BTreeMap::new(),
            grids: BTreeMap::new(),
            nodes: [root.clone()]
                .iter()
                .chain(nodes)
                .map(|plan| (plan.clone(), node()))
                .collect(),
            root,
        };
        PageLayout::new("s".into(), laid, BTreeMap::new(), BTreeSet::new())
    }

    fn before(container: &PlanKey, item: &PlanKey) -> Place {
        Place::Among {
            container: container.clone(),
            index: 1,
            before: Some(item.clone()),
        }
    }

    #[test]
    fn a_place_is_found_by_the_keys_of_its_container_and_the_item_beside_it() {
        let (row, a, unkeyed) = (
            plan(Some("row"), &[0]),
            plan(Some("a"), &[0, 0]),
            plan(None, &[0, 1]),
        );
        // The row went behind another element, and `a` behind the item without a key.
        let (moved, now, other) = (
            plan(Some("row"), &[1]),
            plan(Some("a"), &[1, 1]),
            plan(None, &[1, 0]),
        );
        let layout = page(&[moved.clone(), now.clone(), other]);
        let found = layout.found(&before(&row, &a), false);
        assert_eq!(found, Some(before(&moved, &now)));
        assert_eq!(layout.found(&before(&row, &unkeyed), false), None);
        let at_end = |container: &PlanKey| Place::Among {
            container: container.clone(),
            index: 2,
            before: None,
        };
        assert_eq!(layout.found(&at_end(&row), false), Some(at_end(&moved)));
        // A key two nodes have names neither.
        let twice = page(&[row.clone(), a.clone(), plan(Some("a"), &[0, 1])]);
        assert_eq!(twice.found(&before(&row, &a), false), None);
    }

    #[test]
    fn a_place_no_change_moved_is_found_at_its_path() {
        let (row, unkeyed) = (plan(None, &[0]), plan(None, &[0, 1]));
        let layout = page(&[row.clone(), plan(None, &[0, 0]), unkeyed.clone()]);
        let cell = |occupant: Option<&PlanKey>| Place::Cell {
            container: row.clone(),
            column: 1,
            row: 0,
            occupant: occupant.cloned(),
        };
        let taken = cell(Some(&unkeyed));
        assert_eq!(layout.found(&taken, true), Some(taken.clone()));
        let gone = cell(Some(&plan(None, &[0, 2])));
        assert_eq!(layout.found(&gone, true), None);
        assert_eq!(layout.found(&cell(None), true), Some(cell(None)));
    }
}
