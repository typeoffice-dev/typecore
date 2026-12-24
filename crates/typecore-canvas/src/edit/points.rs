//! Point editing of the one element selected (PowerPoint's 「점 편집」): its path with a square
//! at every vertex, the handles of the vertex selected, and what a drag of one of them leaves.
//!
//! The path is the drawing's own answer (`ElementGeometry::edit_path`), read again when the
//! drawing states another. A drag draws and builds nothing until it is released; the release
//! hands the element's whole path and the frame bounding it to the document's owner
//! ([`Intent::Points`]). Until the build of that edit is drawn the canvas shows the path as it
//! was left, so the next drag goes on from it. A geometry states no kind of vertex, so the kinds
//! the edits gave are kept here for as long as the drawing shows what was asked for.
//!
//! One edit costs what the element's own points cost: nothing here grows with the page.

use std::collections::VecDeque;

use egui::{Event, Key};
use typecore_draw::{Affine, NodeKey, Point};
use typecore_model::element::ElementKind;
use typecore_model::geometry::{
    Contour, EditError, EditPath, HandleSide, NodeKind, NodeRef, NodeView, Segment, SegmentKind,
    SegmentRef,
};
use typecore_render::boxes::edit::{ElementFrame, ElementGeometry};

use super::{Drag, EditState, Intent, point};
use crate::canvas::HANDLE_REACH;
use crate::hit::{Answers, LINE_REACH};

/// How far, in EMU, a point of the drawing may stand from the point asked for and still be it: a
/// path is written in whole EMU and its frame to a ten thousandth of a centimetre (36 EMU).
const WRITTEN_WITHIN: f64 = 40.0;

/// What a press lands on while points are edited.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointPart {
    /// A vertex.
    Node(NodeRef),
    /// A handle of the vertex selected.
    Handle(NodeRef, HandleSide),
    /// A segment, and how far along it from 0 to 1.
    Segment(SegmentRef, f64),
}

/// An edit of the path a row of the menu a secondary press opens asks for, made on what the press
/// landed on ([`Points::under`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointEdit {
    /// 「점 추가」: a vertex where the segment was pressed.
    Add,
    /// 「점 삭제」: the vertex out, the segments that met at it joined.
    Delete,
    /// 「경로 열기」: the closed path opened at the vertex.
    Open,
    /// 「경로 닫기」: the open path closed.
    Close,
    /// 「부드러운 점」, 「직선 점」, 「꼭지 점」: how the vertex's handles move together.
    Kind(NodeKind),
    /// The segment out.
    DeleteSegment,
    /// The segment straight or curved.
    Segment(SegmentKind),
}

impl PointEdit {
    /// Every edit, in the order the menus of a vertex and of a segment list them.
    pub const ALL: [PointEdit; 10] = [
        PointEdit::Add,
        PointEdit::Delete,
        PointEdit::DeleteSegment,
        PointEdit::Open,
        PointEdit::Close,
        PointEdit::Kind(NodeKind::Smooth),
        PointEdit::Kind(NodeKind::Straight),
        PointEdit::Kind(NodeKind::Corner),
        PointEdit::Segment(SegmentKind::Straight),
        PointEdit::Segment(SegmentKind::Curved),
    ];
}

/// Point editing of one element ([`EditState::points`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Points {
    /// The element whose points are edited: the one selected.
    pub key: NodeKey,
    /// The vertex selected, whose handles are drawn.
    pub node: Option<NodeRef>,
    /// What the last secondary press landed on, which the rows of the menu it opens act on;
    /// `None` for a press on none of the path.
    pub under: Option<PointPart>,
    /// The page point of the last secondary press.
    pressed: Point,
    /// The path shown.
    shown: Option<Stood>,
    /// The path the drawing last gave.
    read: Option<Stood>,
    /// The paths asked for whose build is not drawn yet, oldest first.
    asked: VecDeque<EditPath>,
}

/// A path and where it stands: stated in EMU in the box of `frame`, which `to_page` puts on the
/// page.
#[derive(Clone, Debug, PartialEq)]
struct Stood {
    path: EditPath,
    frame: ElementFrame,
    to_page: Affine,
}

impl Stood {
    /// What the drawing gives of `e`; `None` for an element whose points are not edited.
    fn of(e: &ElementGeometry) -> Option<Self> {
        if !takes_points(e) {
            return None;
        }
        Some(Stood {
            path: e.edit_path()?,
            frame: e.frame,
            to_page: e.emu_to_slide(),
        })
    }
}

/// Whether the points of `e` are edited: a shape or a picture of the page itself drawn with a
/// geometry of its own, not locked against it (`noEditPoints`) and holding no content kept as
/// written. A connector's are not: PowerPoint 16.114 dims 「점 편집」 for one (measured).
#[must_use]
pub fn takes_points(e: &ElementGeometry) -> bool {
    matches!(e.kind, ElementKind::Shape | ElementKind::Picture)
        && e.own_part
        && e.definition.is_some()
        && !e.locks.no_edit_points
        && !e.preserved
}

impl Points {
    /// Point editing of `key`, its path not read yet.
    fn new(key: NodeKey) -> Self {
        Points {
            key,
            node: None,
            under: None,
            pressed: Point::new(0.0, 0.0),
            shown: None,
            read: None,
            asked: VecDeque::new(),
        }
    }

    /// The path shown, in EMU in the element's own box, and the map that puts it on the page.
    #[must_use]
    pub fn path(&self) -> Option<(&EditPath, Affine)> {
        self.shown.as_ref().map(|s| (&s.path, s.to_page))
    }

    /// The vertex selected as it is drawn, with its handles.
    #[must_use]
    pub fn selected(&self) -> Option<NodeView> {
        view(&self.shown.as_ref()?.path, self.node?)
    }

    /// Takes what the drawing gives of the element now. A build of an edit asked for keeps the
    /// kinds of its vertices, and one older than the last asked for leaves the path shown as it
    /// is, which holds the later ones; an element moved with its outline as it was keeps them
    /// too. Anything else (an undo, another hand's edit) is read as it is drawn.
    fn follow(&mut self, now: Stood) {
        if self.read.as_ref() == Some(&now) {
            return;
        }
        let asked = self.asked.iter().position(|p| written_as(&now.path, p));
        match (asked, &mut self.shown) {
            (Some(i), Some(_)) if i + 1 < self.asked.len() => {
                self.asked.drain(..=i);
            }
            (Some(_), Some(shown)) => {
                let kinds = self.asked.pop_back();
                self.asked.clear();
                *shown = now.clone();
                if let Some(asked) = kinds {
                    keep_kinds(&mut shown.path, &asked);
                }
            }
            (None, Some(shown))
                if self.asked.is_empty()
                    && self.read.as_ref().is_some_and(|r| r.path == now.path) =>
            {
                shown.frame = now.frame;
                shown.to_page = now.to_page;
            }
            _ => {
                self.asked.clear();
                if self.node.is_some_and(|n| view(&now.path, n).is_none()) {
                    self.node = None;
                }
                self.under = None;
                self.shown = Some(now.clone());
            }
        }
        self.read = Some(now);
    }

    /// What of the path stands within reach of the page point `p` at `scale` screen points a page
    /// px: the nearest of the vertices and the selected one's handles, a vertex before a handle
    /// drawn on it, and where none is that near the segment under the point.
    #[must_use]
    pub fn part_at(&self, p: Point, scale: f64) -> Option<PointPart> {
        let Stood { path, to_page, .. } = self.shown.as_ref()?;
        if scale <= 0.0 {
            return None;
        }
        // The farther of the two axes, as the square drawn there is pressed.
        let off = |(x, y): (f64, f64)| {
            let q = to_page.apply(Point::new(x, y));
            (q.x - p.x).abs().max((q.y - p.y).abs()) * scale
        };
        let nodes = path.nodes();
        let handles = nodes
            .iter()
            .filter(|v| Some(v.at) == self.node)
            .flat_map(|v| {
                [(HandleSide::Before, v.before), (HandleSide::After, v.after)]
                    .into_iter()
                    .filter_map(|(side, h)| Some((PointPart::Handle(v.at, side), off(h?))))
            });
        nodes
            .iter()
            .map(|v| (PointPart::Node(v.at), off(v.point)))
            .chain(handles)
            .filter(|(_, d)| *d <= f64::from(HANDLE_REACH))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(part, _)| part)
            .or_else(|| {
                let near =
                    path.nearest_segment_on(to_page.matrix(), (p.x, p.y), LINE_REACH / scale)?;
                Some(PointPart::Segment(near.0, near.1))
            })
    }

    /// The path with `part` dragged from the page point `from` to `to`, and the vertex the drag
    /// leaves selected: a vertex or a handle moves as far as the pointer went, and a segment gains
    /// a vertex where it was pressed, which moves as far.
    #[must_use]
    pub fn dragged(&self, part: PointPart, from: Point, to: Point) -> Option<(EditPath, NodeRef)> {
        let Stood { path, to_page, .. } = self.shown.as_ref()?;
        let back = to_page.inverse()?;
        let (a, b) = (back.apply(from), back.apply(to));
        let by = |(x, y): (f64, f64)| (x + b.x - a.x, y + b.y - a.y);
        let mut path = path.clone();
        let node = match part {
            PointPart::Node(node) => {
                let at = view(&path, node)?.point;
                path.move_node(node, by(at)).ok()?;
                node
            }
            PointPart::Handle(node, side) => {
                let at = contour(&path, node)?.drawn_handle(node.node, side)?;
                path.move_handle(node, side, by(at)).ok()?;
                node
            }
            PointPart::Segment(segment, t) => path.pull_segment(segment, t, by((0.0, 0.0))).ok()?,
        };
        Some((path, node))
    }

    /// The path with `edit` made on what the last secondary press landed on, and the vertex it
    /// leaves selected; `None` where the edit has nothing to act on there. As PowerPoint 16.114's
    /// menus do: 「점 추가」 on a vertex adds one after it where the press was and leaves the vertex
    /// selected, and 「경로 열기」 on a segment opens the path at the vertex the segment leaves.
    fn edited(&self, edit: PointEdit) -> Option<(EditPath, Option<NodeRef>)> {
        let mut path = self.shown.as_ref()?.path.clone();
        let under = self.under?;
        let node = match under {
            PointPart::Node(node) | PointPart::Handle(node, _) => Some(node),
            PointPart::Segment(..) => None,
        };
        // A path is the whole contour, so any part of it says which to close.
        let (part, contour) = match under {
            PointPart::Node(n) | PointPart::Handle(n, _) => (n.part, n.contour),
            PointPart::Segment(s, _) => (s.part, s.contour),
        };
        let segment = match under {
            PointPart::Segment(segment, _) => Some(segment),
            _ => None,
        };
        let done = |made: Result<(), EditError>, node| made.ok().map(|()| node);
        let node = match (edit, under) {
            (PointEdit::Add, PointPart::Segment(segment, t)) => {
                Some(path.insert_node(segment, t).ok()?)
            }
            (PointEdit::Add, _) => {
                let added = path.insert_node(path.segment_after(node?)?, 0.0).ok()?;
                path.move_node(added, self.pressed()?).ok()?;
                node
            }
            (PointEdit::Delete, _) => done(path.delete_node(node?), None)?,
            (PointEdit::Open, _) => {
                let left = segment.map(|s| NodeRef {
                    part: s.part,
                    contour: s.contour,
                    node: s.segment,
                });
                done(path.open_at(node.or(left)?), None)?
            }
            (PointEdit::Close, _) => done(path.close(part, contour), None)?,
            (PointEdit::Kind(kind), _) => done(path.set_kind(node?, kind), node)?,
            (PointEdit::DeleteSegment, _) => done(path.delete_segment(segment?), None)?,
            (PointEdit::Segment(kind), _) => done(path.set_segment(segment?, kind), None)?,
        };
        Some((path, node))
    }

    /// Where the last secondary press was, in the path's own space.
    fn pressed(&self) -> Option<(f64, f64)> {
        let p = self.shown.as_ref()?.to_page.inverse()?.apply(self.pressed);
        Some((p.x, p.y))
    }

    /// Takes a secondary press at the page point `at`, `scale` screen points a page px: what of the
    /// path it landed on is what the menu's rows act on, a vertex or its handle selected.
    pub(super) fn press_menu(&mut self, at: Point, scale: f64) {
        self.pressed = at;
        self.under = self.part_at(at, scale);
        if let Some(PointPart::Node(node) | PointPart::Handle(node, _)) = self.under {
            self.node = Some(node);
        }
    }

    /// Whether `edit` can be made on what the last secondary press landed on.
    #[must_use]
    pub fn offers(&self, edit: PointEdit) -> bool {
        self.edited(edit).is_some()
    }

    /// Whether what the last secondary press landed on is what `edit` makes it already: a vertex
    /// of that kind, or a segment straight or curved.
    #[must_use]
    pub fn stands(&self, edit: PointEdit) -> bool {
        let Some(Stood { path, .. }) = &self.shown else {
            return false;
        };
        match (edit, self.under) {
            (PointEdit::Kind(kind), Some(PointPart::Node(node) | PointPart::Handle(node, _))) => {
                view(path, node).is_some_and(|v| v.kind == kind)
            }
            (PointEdit::Segment(kind), Some(PointPart::Segment(segment, _))) => {
                path.segment_kind(segment) == Some(kind)
            }
            _ => false,
        }
    }

    /// Shows `path` with `node` selected and asks the owner for it. `None` for a path drawing
    /// nothing.
    fn ask(&mut self, path: EditPath, node: Option<NodeRef>) -> Option<Intent> {
        let shown = self.shown.as_mut()?;
        let (frame, written) = shown.frame.refitted(&path)?;
        shown.path = path;
        self.node = node;
        self.under = None;
        self.asked.push_back(written.clone());
        Some(Intent::Points {
            key: self.key.clone(),
            frame,
            path: written,
        })
    }
}

impl EditState {
    /// Starts editing the points of the one element selected, leaving the words being edited:
    /// its path is read at the next draw, which ends the mode for an element whose points are
    /// not edited ([`takes_points`]). Whether one element is selected.
    pub fn start_points(&mut self) -> bool {
        let [key] = self.selected.as_slice() else {
            return false;
        };
        let key = key.clone();
        self.stop_draw();
        self.stop_crop();
        self.picking = None;
        self.points = Some(Points::new(key));
        self.drag = None;
        self.takes_keys = true;
        true
    }

    /// Ends point editing, the element left selected; whether it was on.
    pub fn end_points(&mut self) -> bool {
        if matches!(self.drag, Some(Drag::Points { .. })) {
            self.drag = None;
        }
        self.points.take().is_some()
    }

    /// The owner refused the last [`Intent::Points`]: the path is shown as it is drawn.
    pub fn points_refused(&mut self) {
        if let Some(points) = &mut self.points {
            points.asked.clear();
            points.read = None;
        }
    }

    /// Reads the path of the element whose points are edited off the drawing; the mode ends
    /// once the element is not the one selected, or is drawn no more or as one whose points are
    /// not edited.
    pub fn follow_points(&mut self, slide: &dyn Answers) {
        let Some(points) = &mut self.points else {
            return;
        };
        let stood = (self.selected.as_slice() == [points.key.clone()])
            .then(|| slide.element(&points.key).and_then(Stood::of))
            .flatten();
        match stood {
            Some(now) => points.follow(now),
            None => {
                self.end_points();
            }
        }
    }

    /// Whether a press at the page point `at` is the path's whose points are edited.
    pub(crate) fn on_path(&self, at: (f64, f64)) -> bool {
        let part = |points: &Points| points.part_at(point(at), self.scale);
        self.points.as_ref().and_then(part).is_some()
    }

    /// A press while points are edited: a handle, a vertex or a segment under it is what the drag
    /// it starts moves, a vertex pressed the one selected. A press on none of them ends the mode,
    /// and is then a press as any other. Whether it was taken here.
    pub(super) fn points_press(&mut self, at: (f64, f64)) -> bool {
        let scale = self.scale;
        let Some(points) = &mut self.points else {
            return false;
        };
        let Some(part) = points.part_at(point(at), scale) else {
            self.end_points();
            return false;
        };
        if let PointPart::Node(node) | PointPart::Handle(node, _) = part {
            points.node = Some(node);
        }
        self.drag = Some(Drag::Points { part, from: at });
        true
    }

    /// One event while points are edited; whether the element takes it as it does outside the mode.
    /// The arrow keys move the element with its points shown, and Escape ends the mode and clears
    /// the selection (PowerPoint 16.114). No other key and no text reaches the element.
    pub(super) fn points_event(&mut self, event: &Event) -> bool {
        let Event::Key {
            key, pressed: true, ..
        } = event
        else {
            return false;
        };
        match key {
            Key::Escape => self.end_points(),
            Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => true,
            _ => false,
        }
    }

    /// `edit` made on what the last secondary press landed on, as the edit it asks for.
    pub(super) fn point_edit(&mut self, edit: PointEdit) -> Option<Intent> {
        let points = self.points.as_mut()?;
        let (path, node) = points.edited(edit)?;
        points.ask(path, node)
    }

    /// The drag of `part` from `from` released at `at`, as the edit it asks for; none where the
    /// pointer went nowhere.
    pub(super) fn points_released(
        &mut self,
        part: PointPart,
        from: (f64, f64),
        at: (f64, f64),
    ) -> Option<Intent> {
        if at == from {
            return None;
        }
        let points = self.points.as_mut()?;
        let (path, node) = points.dragged(part, point(from), point(at))?;
        points.ask(path, Some(node))
    }
}

/// The contour vertex `n` of `path` is in.
fn contour(path: &EditPath, n: NodeRef) -> Option<&Contour> {
    path.parts.get(n.part)?.contours.get(n.contour)
}

/// Vertex `n` of `path` as it is drawn.
fn view(path: &EditPath, n: NodeRef) -> Option<NodeView> {
    let c = contour(path, n)?;
    Some(NodeView {
        at: n,
        point: c.node(n.node)?,
        kind: *c.kinds.get(n.node)?,
        before: c.drawn_handle(n.node, HandleSide::Before),
        after: c.drawn_handle(n.node, HandleSide::After),
    })
}

/// The points of `segment`, its end last.
fn points_of(segment: &Segment) -> [Option<(f64, f64)>; 3] {
    match *segment {
        Segment::Line { end } => [None, None, Some(end)],
        Segment::Curve {
            control1,
            control2,
            end,
        } => [Some(control1), Some(control2), Some(end)],
    }
}

/// Whether `drawn` is the path `asked` once it was written and read back: the same contours of
/// the same segments, every point within [`WRITTEN_WITHIN`] of the one asked for.
fn written_as(drawn: &EditPath, asked: &EditPath) -> bool {
    let near = |a: (f64, f64), b: (f64, f64)| {
        (a.0 - b.0).abs() <= WRITTEN_WITHIN && (a.1 - b.1).abs() <= WRITTEN_WITHIN
    };
    let segment = |a: &Segment, b: &Segment| {
        points_of(a)
            .into_iter()
            .zip(points_of(b))
            .all(|pair| match pair {
                (Some(a), Some(b)) => near(a, b),
                (None, None) => true,
                _ => false,
            })
    };
    let contour = |a: &Contour, b: &Contour| {
        a.closed == b.closed
            && a.segments.len() == b.segments.len()
            && near(a.start, b.start)
            && a.segments
                .iter()
                .zip(&b.segments)
                .all(|(a, b)| segment(a, b))
    };
    drawn.parts.len() == asked.parts.len()
        && drawn.parts.iter().zip(&asked.parts).all(|(a, b)| {
            a.contours.len() == b.contours.len()
                && a.contours
                    .iter()
                    .zip(&b.contours)
                    .all(|(a, b)| contour(a, b))
        })
}

/// Gives the vertices of `drawn` the kinds of the same path as it was asked for.
fn keep_kinds(drawn: &mut EditPath, asked: &EditPath) {
    let from = asked.parts.iter().flat_map(|p| &p.contours);
    let to = drawn.parts.iter_mut().flat_map(|p| &mut p.contours);
    for (drawn, asked) in to.zip(from) {
        drawn.kinds.clone_from(&asked.kinds);
    }
}

#[cfg(test)]
mod tests;
