//! Crop mode (「자르기」): the picture being cropped, what a drag of one of its handles or of the
//! picture itself leaves, and the edit a release asks for.
//!
//! PowerPoint 16.114 crops so (measured). A crop handle moves a side of the frame, or the two
//! of a corner, and the picture stays where it is drawn: past the picture's edge the frame is
//! empty, and past the frame's opposite side it is turned over. ⇧ on a corner keeps the frame's
//! proportions by the side that changed least. A drag of the picture moves it under the frame,
//! pulled onto the smart guides and the grid as a move is. A corner of the whole picture scales
//! it about the opposite corner in its proportions, a side of it along its own direction alone,
//! and the frame stays. All of it runs along the picture's own axes, turned as it is.
//!
//! What a drag would leave is drawn in place of the build's frame and crop
//! ([`EditState::crop_drawn`]), from its first step until the build of the edit is shown
//! ([`EditState::settle_crop`]). A picture has one edit out at a time, since its owner writes a
//! frame against the one it holds: what later drags leave meanwhile is asked for, as one edit,
//! once the first is answered, with crop mode on another picture by then too.
//!
//! One step of a drag is a few sums and the picture drawn again alone; the document, its build
//! and the other elements are not touched.

use std::slice;

use egui::Modifiers;
use typecore_draw::{NodeKey, Point, Rect};
use typecore_render::boxes::edit::{ElementFrame, ElementGeometry};
use typecore_render::boxes::shape_edit::CropRect;
use typecore_render::element_style::CropShown;

use super::drag::Drag;
use super::grid::snaps_frame;
use super::smart::SmartLine;
use super::{EditState, Intent, Settled, point};
use crate::handle::{Handle, Side, box_map, kept_aspect, scaled_about};
use crate::hit::Answers;

/// The least width and height a drag leaves the frame and the whole picture, in page px.
const LEAST: f64 = 1.0;

/// What a drag in crop mode takes hold of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CropPart {
    /// A crop handle: a side or a corner of the frame, over the picture where it stands.
    Frame(Side),
    /// A side or a corner of the whole picture, under the frame where it stands.
    Picture(Side),
    /// The picture, moved under its frame.
    Place,
}

/// A picture's frame, in its parent's space, and its crop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cropped {
    pub frame: ElementFrame,
    pub src: CropRect,
}

impl Cropped {
    /// The frame and the crop `e` is built with; `None` for no drawn picture.
    fn built(e: &ElementGeometry) -> Option<Self> {
        Some(Cropped {
            frame: e.frame,
            src: e.crop?.src,
        })
    }

    /// The picture `e` as drawn with it; `None` for no drawn picture.
    fn drawn(self, e: &ElementGeometry) -> Option<ElementGeometry> {
        e.with_crop(self.frame, self.src)
    }
}

/// The picture crop mode was started on ([`EditState::start_crop`]), until the mode ends and
/// every edit it asked for is answered.
#[derive(Clone, Debug, PartialEq)]
pub struct Cropping {
    pub key: NodeKey,
    /// What the drag in progress would leave.
    dragged: Option<Cropped>,
    /// What the drags released left, until the build holds it.
    left: Option<Cropped>,
    /// What the edit handed out and not answered asks for.
    asked: Option<Cropped>,
    /// Whether the mode has ended.
    ended: bool,
}

impl Cropping {
    /// Crop mode just started on the picture `key`.
    fn of(key: NodeKey) -> Self {
        Cropping {
            key,
            dragged: None,
            left: None,
            asked: None,
            ended: false,
        }
    }

    /// What is drawn in place of the build's frame and crop.
    fn shown(&self) -> Option<Cropped> {
        self.dragged.or(self.left)
    }
}

impl EditState {
    /// Starts crop mode on the picture selected: its crop handles, the whole picture's handles
    /// and the picture take the next presses, and the parts its outline cuts off are drawn in
    /// grey. A press beside the picture, Escape, another selection or
    /// [`EditState::stop_crop`] ends it. Starts nothing unless one element is selected; that it
    /// is a picture that may be cropped is the owner's to know.
    pub fn start_crop(&mut self) {
        self.stop_draw();
        self.end_points();
        self.picking = None;
        let [key] = self.selected.as_slice() else {
            return;
        };
        let key = key.clone();
        self.takes_keys = true;
        if self.crops() {
            return;
        }
        self.stop_crop();
        // A picture left with a crop not answered yet is taken up from it.
        let kept = self.cropping.iter().position(|c| c.key == key);
        let taken = kept.map(|at| self.cropping.remove(at));
        self.cropping.push(Cropping {
            ended: false,
            ..taken.unwrap_or_else(|| Cropping::of(key))
        });
    }

    /// Ends crop mode, dropping a drag in progress. What the drags released left is still asked
    /// for, and drawn until the build holds it.
    pub fn stop_crop(&mut self) {
        self.drop_crop_drag();
        if let Some(c) = self.cropping.last_mut() {
            c.ended = true;
        }
        self.forget_crops();
    }

    /// Whether crop mode is on: started on the one element selected and not ended.
    #[must_use]
    pub fn crops(&self) -> bool {
        self.cropped_now().is_some()
    }

    /// The frame and the crop the picture `e` is drawn with: what the drags of crop mode left
    /// where the build does not hold it yet, else the build's; `None` for no drawn picture.
    #[must_use]
    pub fn crop_of(&self, e: &ElementGeometry) -> Option<Cropped> {
        let kept = self.cropping.iter().find(|c| c.key.as_str() == e.key);
        kept.and_then(Cropping::shown).or_else(|| Cropped::built(e))
    }

    /// The picture crop mode is on.
    fn cropped_now(&self) -> Option<&Cropping> {
        self.cropping
            .last()
            .filter(|c| !c.ended && matches!(self.selected.as_slice(), [only] if *only == c.key))
    }

    /// Leaves the picture being cropped, `e` in the build, with the frame and the crop `by`
    /// gives it as it is drawn, as a drag released there does; a drag in progress is dropped.
    /// Whether it changed the picture: [`EditState::next_crop`] then asks for the edit. Out of
    /// crop mode, for another element, and where `by` gives nothing, nothing changes.
    pub fn crop_to(
        &mut self,
        e: &ElementGeometry,
        by: impl FnOnce(&ElementGeometry) -> Option<Cropped>,
    ) -> bool {
        self.drop_crop_drag();
        let now = self.cropped_now().filter(|c| c.key.as_str() == e.key);
        let leaves = now.and_then(|_| {
            let shown = self.crop_of(e)?;
            let leaves = by(&shown.drawn(e)?)?;
            (shown != leaves).then_some(leaves)
        });
        let (Some(leaves), Some(c)) = (leaves, self.cropping.last_mut()) else {
            return false;
        };
        c.left = Some(leaves);
        true
    }

    /// Settles the crop of the picture `key` handed out, as its owner answered it: called once
    /// for every [`Intent::Crop`], with [`Settled::Built`] in the frame whose drawing holds the
    /// edit's build (before the canvas is shown, so the picture never shows the crop before
    /// it), or with [`Settled::Refused`] when it refused the edit, which puts the picture back
    /// as it is built.
    pub fn settle_crop(&mut self, key: &NodeKey, settled: Settled) {
        let Some(c) = self.cropping.iter_mut().find(|c| c.key == *key) else {
            return;
        };
        let asked = c.asked.take();
        match settled {
            Settled::Built => {
                if c.left == asked {
                    c.left = None;
                }
            }
            // A drag in progress goes on from the crop refused: it is dropped with it.
            Settled::Refused => {
                c.left = None;
                if self.cropped_now().is_some_and(|c| c.key == *key) {
                    self.drop_crop_drag();
                }
            }
        }
        self.forget_crops();
    }

    /// The edit that asks for what the drags of a picture released left, once no edit of it
    /// handed out waits for its answer. The canvas hands it out in its output too, so an owner
    /// that settles between frames needs no call of this.
    pub fn next_crop(&mut self) -> Option<Intent> {
        let waits = |c: &&mut Cropping| c.asked.is_none() && c.left.is_some();
        let c = self.cropping.iter_mut().find(waits)?;
        let left = c.left?;
        c.asked = Some(left);
        Some(Intent::Crop {
            key: c.key.clone(),
            frame: left.frame,
            src: left.src,
        })
    }

    /// The pictures to draw in a frame and with a crop the build `slide` answers for does not
    /// hold, and the one crop mode is on, which shows the parts cut off.
    pub(crate) fn crop_drawn(&self, slide: &dyn Answers) -> Vec<(NodeKey, CropShown)> {
        let now = self.cropped_now().map(|c| &c.key);
        let shown = |c: &Cropping| {
            let hidden = now == Some(&c.key);
            let e = slide.element(&c.key)?;
            let built = Cropped::built(e)?;
            // A picture not cropped in place stays as it is built until a crop is given to it.
            let kept = hidden && e.crops_in_place();
            let Cropped { frame, src } = c.shown().or_else(|| kept.then_some(built))?;
            let shown = CropShown { frame, src, hidden };
            Some((c.key.clone(), shown))
        };
        self.cropping.iter().filter_map(shown).collect()
    }

    /// The edit geometry of the picture being cropped as it is drawn; `None` out of crop mode.
    pub(crate) fn crop_element(&self, slide: &dyn Answers) -> Option<ElementGeometry> {
        let e = slide.element(&self.cropped_now()?.key)?;
        self.crop_of(e)?.drawn(e)
    }

    /// Ends what was asked of the one element selected once another selection stands: a place
    /// asked for ([`EditState::start_pick`]) and crop mode.
    pub(crate) fn keep_to_selection(&mut self) {
        if !self.picks() {
            self.picking = None;
        }
        if self.cropping.last().is_some_and(|c| !c.ended) && !self.crops() {
            self.stop_crop();
        }
    }

    /// The drag a press at the page point `at`, on `handle`, starts in crop mode; `None` for a
    /// press beside the picture and out of crop mode.
    pub(super) fn crop_press(
        &self,
        slide: &dyn Answers,
        at: (f64, f64),
        handle: Option<Handle>,
    ) -> Option<Drag> {
        let e = self.crop_element(slide)?;
        let part = match handle {
            Some(Handle::Crop(side)) => CropPart::Frame(side),
            Some(Handle::Picture(side)) => CropPart::Picture(side),
            _ if on_picture(&e, point(at)) => CropPart::Place,
            _ => return None,
        };
        Some(Drag::Crop {
            key: self.cropped_now()?.key.clone(),
            part,
            from: at,
            start: Cropped::built(&e)?,
        })
    }

    /// While a drag of crop mode is in progress, shows what it would leave with the pointer at
    /// the page point `at`: ⇧ keeps the frame's proportions while a corner of it is dragged.
    pub fn drag_crop(&mut self, slide: &dyn Answers, at: (f64, f64), modifiers: Modifiers) {
        let Some(Drag::Crop {
            key,
            part,
            from,
            start,
        }) = &self.drag
        else {
            return;
        };
        let leaves = match at == *from {
            true => Some(*start),
            false => slide
                .element(key)
                .and_then(|e| start.drawn(e))
                .and_then(|e| self.cropped(slide, key, &e, *part, (*from, at), modifiers)),
        };
        if let (Some(leaves), Some(c)) = (leaves, self.cropping.last_mut()) {
            c.dragged = Some(leaves);
        }
    }

    /// The drag of crop mode was released at the page point `at`: the edit that asks for what
    /// it left, unless it left the picture as it was or an edit handed out waits for its
    /// answer.
    pub(super) fn release_crop(
        &mut self,
        slide: &dyn Answers,
        at: (f64, f64),
        modifiers: Modifiers,
    ) -> Option<Intent> {
        self.drag_crop(slide, at, modifiers);
        let Some(Drag::Crop { start, .. }) = self.drag.take() else {
            return None;
        };
        let c = self.cropping.last_mut()?;
        let leaves = c.dragged.take()?;
        if leaves != start {
            c.left = Some(leaves);
        }
        self.next_crop()
    }

    /// The smart guides that pull the picture while it is dragged under its frame.
    pub(super) fn crop_lines(&self, slide: &dyn Answers, key: &NodeKey) -> Vec<SmartLine> {
        let whole = self
            .crop_element(slide)
            .and_then(|e| Rect::covering(e.picture_corners()?));
        // The picture landed on its nearest stops already, so nothing pulls it further.
        whole.map_or_else(Vec::new, |whole| {
            self.pulled_box(slide, slice::from_ref(key), whole, (0.0, 0.0))
                .1
        })
    }

    /// Drops a drag of crop mode in progress, with what it would leave.
    pub(super) fn drop_crop_drag(&mut self) {
        if matches!(self.drag, Some(Drag::Crop { .. })) {
            self.drag = None;
        }
        if let Some(c) = self.cropping.last_mut() {
            c.dragged = None;
        }
    }

    /// Forgets each picture whose crop mode has ended once the build holds what it left.
    fn forget_crops(&mut self) {
        self.cropping
            .retain(|c| !c.ended || c.left.is_some() || c.asked.is_some());
    }

    /// What a drag of `part` from the first of the page points `way` to the second leaves of
    /// the picture `e`, keyed `key`, as it stood at the press.
    fn cropped(
        &self,
        slide: &dyn Answers,
        key: &NodeKey,
        e: &ElementGeometry,
        part: CropPart,
        way: ((f64, f64), (f64, f64)),
        modifiers: Modifiers,
    ) -> Option<Cropped> {
        let (from, at) = way;
        match part {
            CropPart::Frame(side) => {
                self.frame_dragged(e, side, (point(from), point(at)), modifiers.shift)
            }
            CropPart::Picture(side) => picture_dragged(e, side, point(from), point(at)),
            CropPart::Place => {
                let corners = e.picture_corners()?;
                let whole = Rect::covering(corners)?;
                let by = (at.0 - from.0, at.1 - from.1);
                let (pulled, _) = self.pulled_box(slide, slice::from_ref(key), whole, by);
                let snapped = self.grid.map_or(by, |g| g.moved(whole, by));
                let (dx, dy) = (pulled.0.unwrap_or(snapped.0), pulled.1.unwrap_or(snapped.1));
                let moved = corners.map(|p| Point::new(p.x + dx, p.y + dy));
                Some(Cropped {
                    frame: e.frame,
                    src: e.crop_for(&e.frame, moved)?,
                })
            }
        }
    }

    /// What a drag of the crop handle `side` of the picture `e` along `way`, from its first
    /// page point to its second, leaves: the sides it moves where the pointer carried them, on
    /// the grid where a resize snaps to it, the picture where it stands. `keep` (⇧) keeps the
    /// frame's proportions while a corner is dragged, by the side that changed least.
    fn frame_dragged(
        &self,
        e: &ElementGeometry,
        side: Side,
        way: (Point, Point),
        keep: bool,
    ) -> Option<Cropped> {
        let back = box_map(e).inverse()?;
        let (a, b) = (back.apply(way.0), back.apply(way.1));
        let f = e.frame;
        let whole = Rect::new(0.0, 0.0, f.width, f.height);
        let mut to = carried(side, whole, b.x - a.x, b.y - a.y);
        if keep && side.is_corner() && whole.has_area() {
            let (across, down) = (to.width / whole.width, to.height / whole.height);
            let least = match (across - 1.0).abs() <= (down - 1.0).abs() {
                true => across,
                false => down,
            };
            to = scaled_about(side, whole, least);
        } else if let Some(g) = self
            .grid
            .filter(|_| snaps_frame(&e.to_page, e.frame.rotation))
        {
            let r = g.resized(side, Rect::new(f.x + to.x, f.y + to.y, to.width, to.height));
            to = Rect::new(r.x - f.x, r.y - f.y, r.width, r.height);
        }
        let frame = f.reboxed(unturned(side, to));
        Some(Cropped {
            frame,
            src: e.crop_for(&frame, e.picture_corners()?)?,
        })
    }
}

/// What a drag of the whole picture's handle `side` from the page point `from` to `at` leaves
/// of the picture `e`: a corner keeps the picture's proportions by the larger of its two
/// changes, a side changes its own direction alone.
fn picture_dragged(e: &ElementGeometry, side: Side, from: Point, at: Point) -> Option<Cropped> {
    let map = box_map(e);
    let back = map.inverse()?;
    let whole = e.picture_box().filter(|r| r.has_area())?;
    let (a, b) = (back.apply(from), back.apply(at));
    let mut to = side.drag(whole, b.x - a.x, b.y - a.y);
    if side.is_corner() {
        to = kept_aspect(side, whole, to);
    }
    let to = unturned(side, to);
    let moved = e.picture_corners()?.map(|p| {
        let p = back.apply(p);
        map.apply(Point::new(
            to.x + (p.x - whole.x) / whole.width * to.width,
            to.y + (p.y - whole.y) / whole.height * to.height,
        ))
    });
    Some(Cropped {
        frame: e.frame,
        src: e.crop_for(&e.frame, moved)?,
    })
}

/// Whether the page point `p` lies in the frame of the picture `e` or on the whole picture.
fn on_picture(e: &ElementGeometry, p: Point) -> bool {
    let Some(p) = box_map(e).inverse().map(|back| back.apply(p)) else {
        return false;
    };
    let holds = |r: Rect| p.x >= r.x && p.x <= r.right() && p.y >= r.y && p.y <= r.bottom();
    holds(Rect::new(0.0, 0.0, e.frame.width, e.frame.height)) || e.picture_box().is_some_and(holds)
}

/// `r` with the sides the handle `side` moves carried by `(dx, dy)`, past the opposite ones
/// where they go: a width or a height below zero is a box turned over.
fn carried(side: Side, r: Rect, dx: f64, dy: f64) -> Rect {
    let [left, top, right, bottom] = side.moves();
    let by = |moves: bool, d: f64| if moves { d } else { 0.0 };
    let (x0, x1) = (r.x + by(left, dx), r.right() + by(right, dx));
    let (y0, y1) = (r.y + by(top, dy), r.bottom() + by(bottom, dy));
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

/// The box `r` a drag of the handle `side` left with its sides in order, each of its lengths at
/// least [`LEAST`], the sides the handle leaves alone where they are.
fn unturned(side: Side, r: Rect) -> Rect {
    let along = |start: f64, length: f64, starts: bool| match length.abs() >= LEAST {
        true => (start.min(start + length), length.abs()),
        false if starts => (start + length - LEAST, LEAST),
        false => (start, LEAST),
    };
    let [left, top, ..] = side.moves();
    let (x, width) = along(r.x, r.width, left);
    let (y, height) = along(r.y, r.height, top);
    Rect::new(x, y, width, height)
}
