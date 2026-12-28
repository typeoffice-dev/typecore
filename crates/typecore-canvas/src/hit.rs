//! Which element a press lands on in edit mode, under the rule PowerPoint 16.114 was read to
//! follow (`testing/powerpoint-probes/screen-readings` in typeslides-builder, reading 4):
//!
//! - a shape that paints no fill takes no press in its empty inside, and the press goes to
//!   what is drawn under it ([`HitRule::unfilled_inside`] off);
//! - a shape with words takes a press anywhere in the rectangle its words are set in, which
//!   is the whole box of a text box, fill or no fill (`HitPart::Text`);
//! - a line takes a press within its half width and [`LINE_REACH`] screen points of the path
//!   it strokes: the reading's 3 pt line was hit 8 points out and missed 10 out, and its 1 pt
//!   line hit 6 out and missed 8 out, at 83 screen points an inch;
//! - a master's or a layout's shape drawn on the slide takes no press;
//! - an element locked against selection (`noSelect`), or drawn in a group locked against it,
//!   takes no press, which goes to what is drawn under it.
//!
//! A press on a table frame names the cell it lands in (`ElementGeometry::cell_at`), and one
//! beside the words of its cells what it takes there ([`Answers::table_spot`]).
//!
//! The press is tested against each element's outline as the slide draws it
//! (`typecore_render::boxes::edit::hits`), the topmost first; which of a group's members
//! or the group itself is selected is edit mode's choice (`EditState::press`).

use typecore_draw::{NodeKey, Point};
use typecore_render::boxes::edit::{
    ElementGeometry, HitRule, PlacedSite, SpotReach, TableSpot, hits,
};
use typecore_render::boxes::text::SlideText;
use typecore_render::boxes::{ElementBox, element_at};
use typecore_text::editing::Placed;

use crate::place::PageLayout;

/// How far beyond a line's half width a press still lands on it, in screen points.
pub const LINE_REACH: f64 = 7.0;

/// How far out from a table a press still takes its row or its column, in screen points
/// (PowerPoint 16.114: 11 points out took them, 13.5 did not).
pub const LINES_REACH: f64 = 12.0;

/// How far out from the edges of a table that is selected, or has the caret, a press takes the
/// table itself, in screen points (PowerPoint 16.114, measured).
pub const TABLE_REACH: f64 = 4.0;

/// How far from a line of a table's grid a press still takes the line, in screen points: before
/// a line between two columns and after one between two rows (PowerPoint 16.114, measured).
pub const GRID_LINE_REACH: f64 = 6.0;

/// The hit rule at `scale` screen points a slide px.
#[must_use]
pub fn hit_rule(scale: f64) -> HitRule {
    HitRule {
        tolerance: if scale > 0.0 { LINE_REACH / scale } else { 0.0 },
        unfilled_inside: false,
        templates: false,
    }
}

/// How far the spots of a table reach at `scale` screen points a slide px, `selected` for one
/// selected or with the caret in it; none at no scale.
fn spot_reach(scale: f64, selected: bool) -> Option<SpotReach> {
    (scale > 0.0).then(|| SpotReach {
        frame: if selected { TABLE_REACH / scale } else { 0.0 },
        outside: LINES_REACH / scale,
        line: GRID_LINE_REACH / scale,
    })
}

/// The element a press landed on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// The element the hit rule picked: a shape, a picture, a connector or a frame, never a
    /// group.
    pub key: NodeKey,
    /// The outermost group it is drawn in; its own key on the slide's own tree.
    pub top: NodeKey,
    /// Whether the press is on one of its drawn characters.
    pub glyph: bool,
    /// The row and the grid column of the table cell the press is in; `None` for an element
    /// that is no table.
    pub cell: Option<(usize, usize)>,
}

/// What edit mode reads of the slide it shows: the boxes its elements are drawn in, each
/// element's edit geometry, each shape's words placed on the slide, and what lies under a
/// point.
pub trait Answers {
    /// Every keyed group's box, in drawing order (`typecore_render::boxes::element_boxes`).
    fn boxes(&self) -> &[ElementBox];
    /// What edit mode knows of each element of the page, in drawing order; empty unless the
    /// page was drawn for edit mode.
    fn elements(&self) -> &[ElementGeometry];
    /// The words of the shape `key`, or of its table cell `cell` (row, grid column), placed on
    /// the page, answering the editing operations in page px; `None` for a shape or a cell that
    /// draws no body or a page not drawn for edit mode.
    fn body(&self, key: &NodeKey, cell: Option<(usize, usize)>) -> Option<Placed<'_>>;
    /// Whether the page point `(x, y)` lies on a drawn character of the shape `key`, or of its
    /// table cell `cell`.
    fn on_glyph(&self, key: &NodeKey, cell: Option<(usize, usize)>, x: f64, y: f64) -> bool;
    /// Whether the element `key` draws words of its own (a shape's body or a table's cells).
    fn holds_text(&self, key: &NodeKey) -> bool;
    /// The page's words, to search them and cut them into ranges.
    fn text(&self) -> SlideText<'_>;

    /// The key of the element at the page point `(x, y)` (`typecore_render::boxes::element_at`).
    fn element_at(&self, x: f64, y: f64) -> Option<&NodeKey> {
        element_at(self.boxes(), x, y)
    }

    /// The box of the element `key`.
    fn element_box(&self, key: &NodeKey) -> Option<&ElementBox> {
        self.boxes().iter().find(|b| &b.key == key)
    }

    /// The edit geometry of the element `key`.
    fn element(&self, key: &NodeKey) -> Option<&ElementGeometry> {
        self.elements().iter().find(|e| e.key == key.as_str())
    }

    /// The element the page point `(x, y)` lands on at `scale` screen points a page px.
    fn target(&self, x: f64, y: f64, scale: f64) -> Option<Target> {
        let elements = self.elements();
        let group_locked = |e: &ElementGeometry| {
            e.top != e.key
                && elements
                    .iter()
                    .find(|g| g.key == e.top)
                    .is_some_and(|g| g.locks.no_select)
        };
        let hit = hits(elements, x, y, &hit_rule(scale))
            .into_iter()
            .find(|h| !h.element.locks.no_select && !group_locked(h.element))?;
        let key = NodeKey::new(hit.element.key.as_str()).ok()?;
        let top = NodeKey::new(hit.element.top.as_str()).ok()?;
        let cell = hit
            .element
            .cell_at(Point::new(x, y))
            .map(|c| (c.row, c.column));
        let glyph = self.on_glyph(&key, cell, x, y);
        Some(Target {
            key,
            top,
            glyph,
            cell,
        })
    }

    /// The table whose spot the page point `(x, y)` stands on, and the spot, at `scale` screen
    /// points a page px: what a press beside the words of its cells takes. The table whose cell
    /// the point is in comes before one it is only beside. None where an element drawn over the
    /// table takes the press, and for a table drawn in a group or locked against selection.
    /// `selected` is the table that is selected or has the caret: just outside its edges the press
    /// takes the table itself.
    fn table_spot(
        &self,
        x: f64,
        y: f64,
        scale: f64,
        selected: Option<&NodeKey>,
    ) -> Option<(NodeKey, TableSpot)> {
        let at = Point::new(x, y);
        let (own, other) = (spot_reach(scale, true)?, spot_reach(scale, false)?);
        let spot = |e: &ElementGeometry| {
            let is_own = selected.is_some_and(|s| s.as_str() == e.key);
            e.spot_at(at, if is_own { own } else { other })
        };
        let elements = self.elements();
        let tables = || {
            elements.iter().enumerate().rev().filter(|(_, e)| {
                !e.cells.is_empty() && e.own_part && e.top == e.key && !e.locks.no_select
            })
        };
        let (place, table) = tables()
            .find(|(_, e)| e.cell_at(at).is_some())
            .or_else(|| tables().find(|(_, e)| spot(e).is_some()))?;
        let spot = spot(table)?;
        let rule = hit_rule(scale);
        let covered = elements
            .iter()
            .skip(place + 1)
            .any(|e| e.own_part && e.hit(at, &rule).is_some());
        if covered {
            return None;
        }
        Some((NodeKey::new(table.key.as_str()).ok()?, spot))
    }

    /// The topmost element other than `except` the page point `(x, y)` lands on, with its
    /// connection sites: where a connector's end can attach.
    fn sites_at(
        &self,
        x: f64,
        y: f64,
        scale: f64,
        except: Option<&NodeKey>,
    ) -> Option<(NodeKey, Vec<PlacedSite>)> {
        let hit = hits(self.elements(), x, y, &hit_rule(scale))
            .into_iter()
            .find(|h| except.is_none_or(|key| h.element.key != key.as_str()))?;
        let key = NodeKey::new(hit.element.key.as_str()).ok()?;
        Some((key, hit.element.connection_sites()))
    }

    /// The page's laid-out tree, where drops in a layout are answered; `None` when the caller
    /// gave none, and every drag is then a free move.
    fn layout(&self) -> Option<&PageLayout> {
        None
    }

    /// Whether the page's laid-out tree is of another build than the one drawn: a drop that
    /// would read it waits for the layout of the build drawn.
    fn layout_waits(&self) -> bool {
        false
    }

    /// Whether `key` names a layout the page draws no element for
    /// ([`PageLayout::seen_through`]), by the page's layout of whichever build is given.
    fn seen_through(&self, key: &NodeKey) -> bool {
        self.layout().is_some_and(|l| l.seen_through(key))
    }

    /// Whether `key` names a layout whose frame is a person's to move and to size
    /// ([`PageLayout::frame_is_free`]), by the page's layout of whichever build is given.
    fn frame_is_free(&self, key: &NodeKey) -> bool {
        self.layout().is_some_and(|l| l.frame_is_free(key))
    }

    /// Whether the element `key` is an item of a layout container as a layout of another build
    /// than the one drawn places it: a step along its container's flow waits for the layout of
    /// the build drawn.
    fn item_waits(&self, key: &NodeKey) -> bool {
        let _ = key;
        false
    }
}

/// A drawing with the layout of the build it was drawn from.
/// A page's drawing with the laid-out tree the caller gave, answering drops in a layout
/// when the tree is the page's (`key`).
pub struct Laid<'a> {
    pub drawn: &'a dyn Answers,
    pub key: &'a str,
    pub layout: Option<&'a PageLayout>,
    /// The number of the build the page was drawn from, when the caller names it.
    pub build: Option<u64>,
}

impl Laid<'_> {
    /// The layout given for this page, of whichever build.
    fn of_page(&self) -> Option<&PageLayout> {
        self.layout.filter(|l| l.page == self.key)
    }

    /// Whether the layout given for this page is of another build than the one drawn.
    fn stale(&self) -> bool {
        self.of_page()
            .is_some_and(|l| matches!((l.build(), self.build), (Some(a), Some(b)) if a != b))
    }
}

impl Answers for Laid<'_> {
    fn boxes(&self) -> &[ElementBox] {
        self.drawn.boxes()
    }

    fn elements(&self) -> &[ElementGeometry] {
        self.drawn.elements()
    }

    fn body(&self, key: &NodeKey, cell: Option<(usize, usize)>) -> Option<Placed<'_>> {
        self.drawn.body(key, cell)
    }

    fn on_glyph(&self, key: &NodeKey, cell: Option<(usize, usize)>, x: f64, y: f64) -> bool {
        self.drawn.on_glyph(key, cell, x, y)
    }

    fn holds_text(&self, key: &NodeKey) -> bool {
        self.drawn.holds_text(key)
    }

    fn text(&self) -> SlideText<'_> {
        self.drawn.text()
    }

    fn element(&self, key: &NodeKey) -> Option<&ElementGeometry> {
        self.drawn.element(key)
    }

    fn target(&self, x: f64, y: f64, scale: f64) -> Option<Target> {
        self.drawn.target(x, y, scale)
    }

    fn sites_at(
        &self,
        x: f64,
        y: f64,
        scale: f64,
        except: Option<&NodeKey>,
    ) -> Option<(NodeKey, Vec<PlacedSite>)> {
        self.drawn.sites_at(x, y, scale, except)
    }

    fn layout(&self) -> Option<&PageLayout> {
        // A layout of another build may stand other elements at other places.
        self.of_page().filter(|_| !self.stale())
    }

    fn layout_waits(&self) -> bool {
        self.stale()
    }

    fn seen_through(&self, key: &NodeKey) -> bool {
        self.of_page().is_some_and(|l| l.seen_through(key))
    }

    fn frame_is_free(&self, key: &NodeKey) -> bool {
        self.of_page().is_some_and(|l| l.frame_is_free(key))
    }

    fn item_waits(&self, key: &NodeKey) -> bool {
        self.stale()
            && self
                .of_page()
                .is_some_and(|l| l.container_of(key).is_some())
    }
}
