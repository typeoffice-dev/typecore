//! The handles of the one element selected and what a drag of one leaves: the sides and
//! corners of its turned box, the rotation handle above it, its yellow adjust handles, those of
//! the warp its words are bent by and a connector's two ends.
//!
//! Where each handle stands is read off the element's edit geometry
//! (`typecore_render::boxes::edit::ElementGeometry`): its corners, its rotation handle, its
//! adjust handles and its box's map to the page. A drag adds the pointer's movement to those
//! answers: a side moves in the box's own axes, so a turned box keeps its opposite side where
//! it is; a turn is the angle the pointer swept about the box's centre, in the space the frame
//! is stated in; an adjust handle's values are `ElementGeometry::adjust_to`'s, a warp's
//! `ElementGeometry::warp_adjust_to`'s.
//!
//! An element offers no handle for an operation its locks forbid or its kept content does not
//! take: `noResize` takes its sides and a
//! connector's ends, `noChangeAspect` its middle sides (a corner then keeps the box's
//! proportions), `noRot` its rotation handle and `noAdjustHandles` its adjust handles and its
//! text warp's; an element holding content kept as written (`ElementGeometry::preserved`) is
//! only moved and resized, so it has neither a rotation handle nor adjust handles.

use std::collections::BTreeMap;

use typecore_draw::{Affine, Point, Rect};
use typecore_layout::Axis;
use typecore_model::element::ElementKind;
use typecore_render::boxes::edit::{ElementFrame, ElementGeometry};

/// How far above the top of a selected box its rotation handle stands, in screen points.
pub const ROTATION_REACH: f64 = 20.0;

/// How far outside its box the frame of a group is drawn, in screen points at every zoom, with
/// the group's handles on it (PowerPoint 16.114, at 40 to 200 %).
pub const GROUP_GAP: f64 = 18.0;

/// A side or corner of a selected element's box that a drag resizes it by, named as the box
/// stands unturned and unflipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

impl Side {
    /// Whether the handle stands on a corner of the box.
    #[must_use]
    pub fn is_corner(self) -> bool {
        matches!(
            self,
            Side::TopLeft | Side::TopRight | Side::BottomRight | Side::BottomLeft
        )
    }

    pub const ALL: [Side; 8] = [
        Side::TopLeft,
        Side::Top,
        Side::TopRight,
        Side::Right,
        Side::BottomRight,
        Side::Bottom,
        Side::BottomLeft,
        Side::Left,
    ];

    /// Where the handle stands on `r`.
    #[must_use]
    pub fn point(self, r: Rect) -> (f64, f64) {
        let (cx, cy) = (r.x + r.width / 2.0, r.y + r.height / 2.0);
        match self {
            Side::TopLeft => (r.x, r.y),
            Side::Top => (cx, r.y),
            Side::TopRight => (r.right(), r.y),
            Side::Right => (r.right(), cy),
            Side::BottomRight => (r.right(), r.bottom()),
            Side::Bottom => (cx, r.bottom()),
            Side::BottomLeft => (r.x, r.bottom()),
            Side::Left => (r.x, cy),
        }
    }

    /// The sides of the box this handle moves: the left, the top, the right and the bottom.
    pub(crate) fn moves(self) -> [bool; 4] {
        match self {
            Side::TopLeft => [true, true, false, false],
            Side::Top => [false, true, false, false],
            Side::TopRight => [false, true, true, false],
            Side::Right => [false, false, true, false],
            Side::BottomRight => [false, false, true, true],
            Side::Bottom => [false, false, false, true],
            Side::BottomLeft => [true, false, false, true],
            Side::Left => [true, false, false, false],
        }
    }

    /// Whether a drag of the handle changes the length of the box along `axis`.
    #[must_use]
    pub fn changes(self, axis: Axis) -> bool {
        let [left, top, right, bottom] = self.moves();
        axis.of((left || right, top || bottom))
    }

    /// The axes it changes the length of the box along.
    #[must_use]
    pub fn axes(self) -> Vec<Axis> {
        let both = [Axis::Row, Axis::Column];
        both.into_iter()
            .filter(|axis| self.changes(*axis))
            .collect()
    }

    /// `r` with this handle dragged by `(dx, dy)`; a side that would cross the opposite one
    /// stops on it.
    #[must_use]
    pub fn drag(self, r: Rect, dx: f64, dy: f64) -> Rect {
        let (mut left, mut top, mut right, mut bottom) = (r.x, r.y, r.right(), r.bottom());
        let [moves_left, moves_top, moves_right, moves_bottom] = self.moves();
        if moves_left {
            left = (left + dx).min(right);
        }
        if moves_right {
            right = (right + dx).max(left);
        }
        if moves_top {
            top = (top + dy).min(bottom);
        }
        if moves_bottom {
            bottom = (bottom + dy).max(top);
        }
        Rect::new(left, top, right - left, bottom - top)
    }

    /// `r` with its width multiplied by `x` and its height by `y`, the side or the corner
    /// opposite this handle left where it is.
    #[must_use]
    pub fn stretch(self, r: Rect, x: f64, y: f64) -> Rect {
        let (w, h) = (r.width * x, r.height * y);
        let left = match self {
            Side::TopLeft | Side::Left | Side::BottomLeft => r.right() - w,
            _ => r.x,
        };
        let top = match self {
            Side::TopLeft | Side::Top | Side::TopRight => r.bottom() - h,
            _ => r.y,
        };
        Rect::new(left, top, w, h)
    }
}

/// One end of a connector: where its box starts and where it ends, a flip swapping them on
/// the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Start,
    End,
}

/// A handle of the one element selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    /// A side or corner of its box: a drag resizes it.
    Resize(Side),
    /// The bottom right corner of an item of a grid: a drag draws it over the cells beside it.
    Span,
    /// The handle above its box: a drag turns it.
    Rotate,
    /// Its geometry's adjust handle at this index: a drag sets its adjust values.
    Adjust(usize),
    /// The adjust handle at this index of the warp its words are bent by: a drag sets the
    /// warp's adjust values.
    Warp(usize),
    /// An end of a connector: a drag moves it, onto a connection site or anywhere.
    End(End),
    /// In crop mode, a crop handle on a side or a corner of the picture's frame: a drag moves
    /// the frame's edge over the picture.
    Crop(Side),
    /// In crop mode, a side or a corner of the whole picture, the parts cut off included: a
    /// drag scales the picture under its frame.
    Picture(Side),
}

/// Every handle of `e` on the page, at `scale` screen points a page px. A connector has its
/// two ends and its adjust handles, and no rotation handle: PowerPoint turns a connector without
/// `noRot` through its rotate commands but draws no rotation handle on a selected one, straight,
/// elbow or curved, turned or not; a graphic frame its sides; a group its sides and the
/// rotation handle; a shape or a picture its sides, the rotation handle and its adjust handles.
/// A lock or kept content leaves out the handles of what it forbids.
#[must_use]
pub fn handles(e: &ElementGeometry, scale: f64) -> Vec<(Handle, Point)> {
    let mut out = Vec::new();
    let locks = &e.locks;
    match e.kind {
        ElementKind::Connector if locks.no_resize => {}
        ElementKind::Connector => {
            let at = e.box_to_page();
            out.push((Handle::End(End::Start), at.apply(Point::new(0.0, 0.0))));
            out.push((
                Handle::End(End::End),
                at.apply(Point::new(e.frame.width, e.frame.height)),
            ));
        }
        _ => {
            let local = framed(e, scale);
            let sides = Side::ALL
                .into_iter()
                .filter(|s| !locks.no_resize && (s.is_corner() || !locks.no_change_aspect));
            out.extend(HandledBox::of(e).handles_on(local, sides));
            if matches!(
                e.kind,
                ElementKind::Shape | ElementKind::Picture | ElementKind::Group
            ) && !locks.no_rot
                && !e.preserved
                && scale > 0.0
            {
                let reach = ROTATION_REACH / scale - local.y;
                out.push((Handle::Rotate, e.rotation_handle(reach).1));
            }
        }
    }
    if e.kind != ElementKind::Group && !locks.no_adjust_handles && !e.preserved {
        out.extend(
            e.adjust_handles()
                .into_iter()
                .map(|h| (Handle::Adjust(h.index), h.at)),
        );
        out.extend(
            e.warp_handles()
                .into_iter()
                .map(|h| (Handle::Warp(h.index), h.at)),
        );
    }
    out
}

/// The rectangle the frame of the selected `e` is drawn along, in its own box, at `scale`
/// screen points a page px: the box, and for a group [`GROUP_GAP`] outside it.
fn framed(e: &ElementGeometry, scale: f64) -> Rect {
    let gap = match e.kind == ElementKind::Group && scale > 0.0 {
        true => GROUP_GAP / scale,
        false => 0.0,
    };
    let (w, h) = (e.frame.width, e.frame.height);
    Rect::new(-gap, -gap, w + 2.0 * gap, h + 2.0 * gap)
}

/// The corners of the frame drawn around the selected `e` on the page, from its top left
/// clockwise as the box stands unflipped, at `scale` screen points a page px.
#[must_use]
pub(crate) fn frame_corners(e: &ElementGeometry, scale: f64) -> [Point; 4] {
    let map = box_map(e);
    framed(e, scale).corners().map(|p| map.apply(p))
}

/// The handles of the whole picture of `e` on the page, the parts its crop leaves out included:
/// what crop mode scales it by. None for an element that is no drawn picture.
#[must_use]
pub fn picture_handles(e: &ElementGeometry) -> Vec<(Handle, Point)> {
    let Some(whole) = e.picture_box() else {
        return Vec::new();
    };
    let map = box_map(e);
    Side::ALL
        .into_iter()
        .map(|side| {
            let (x, y) = side.point(whole);
            (Handle::Picture(side), map.apply(Point::new(x, y)))
        })
        .collect()
}

/// The map from `e`'s box, unflipped, to the page: what its corners and its sides stand on,
/// a flip mirroring the element inside the box and leaving the box where it is.
#[must_use]
pub fn box_map(e: &ElementGeometry) -> Affine {
    HandledBox::of(e).map(&e.frame)
}

/// `handle` as it stands on an item of a grid (`spans`), whose bottom right corner covers cells in
/// place of sizing it.
pub(crate) fn on_item(handle: Handle, spans: bool) -> Handle {
    match handle {
        Handle::Resize(Side::BottomRight) if spans => Handle::Span,
        handle => handle,
    }
}

/// A box with a handle on each side and each corner: an element's, or a layout's the page draws
/// nothing for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HandledBox {
    pub(crate) frame: ElementFrame,
    /// From the space the frame is stated in to the page.
    to_page: Affine,
    /// Whether a corner keeps the box's proportions.
    keeps_aspect: bool,
}

impl HandledBox {
    pub(crate) fn of(e: &ElementGeometry) -> Self {
        HandledBox {
            frame: e.frame,
            to_page: e.to_page,
            keeps_aspect: e.locks.no_change_aspect,
        }
    }

    /// A box that stands unturned at `r` on the page.
    pub(crate) fn on_page(r: Rect) -> Self {
        HandledBox {
            frame: ElementFrame {
                x: r.x,
                y: r.y,
                width: r.width,
                height: r.height,
                ..ElementFrame::default()
            },
            to_page: Affine::IDENTITY,
            keeps_aspect: false,
        }
    }

    /// The box in its own space.
    fn whole(&self) -> Rect {
        Rect::new(0.0, 0.0, self.frame.width, self.frame.height)
    }

    /// Whether a drag of `side` keeps the box's proportions.
    pub(crate) fn keeps_aspect(&self, side: Side, sizing: Sizing) -> bool {
        let measured = self.frame.width > 0.0 && self.frame.height > 0.0;
        side.is_corner() && measured && (sizing.keeps_aspect || self.keeps_aspect)
    }

    /// The handles on `sides`, each where it stands on the page.
    pub(crate) fn handles(
        &self,
        sides: impl IntoIterator<Item = Side>,
    ) -> impl Iterator<Item = (Handle, Point)> {
        self.handles_on(self.whole(), sides)
    }

    /// The handles on `sides` of the rectangle `local` of the box's own space.
    fn handles_on(
        &self,
        local: Rect,
        sides: impl IntoIterator<Item = Side>,
    ) -> impl Iterator<Item = (Handle, Point)> {
        let map = self.map(&self.frame);
        sides.into_iter().map(move |side| {
            let (x, y) = side.point(local);
            (Handle::Resize(side), map.apply(Point::new(x, y)))
        })
    }

    /// The map from the box, unflipped, to the page with the box at `frame`: what its corners and
    /// its sides stand on, a flip mirroring an element inside the box and leaving the box where
    /// it is.
    fn map(&self, frame: &ElementFrame) -> Affine {
        let (cx, cy) = (frame.x + frame.width / 2.0, frame.y + frame.height / 2.0);
        self.to_page
            .then(Affine::rotate(frame.rotation, cx, cy))
            .then(Affine::translate(frame.x, frame.y))
    }

    /// The box, in its own space, with `side` dragged to the page point `to`: the edge itself
    /// goes there, wherever on the handle the press was, and for a group, whose handles stand off
    /// its box, too (PowerPoint 16.114). `None` for a box mapped to nothing.
    fn pulled(&self, side: Side, to: Point, sizing: Sizing) -> Option<Rect> {
        let back = self.map(&self.frame).inverse()?;
        let whole = self.whole();
        let (to, (x, y)) = (back.apply(to), side.point(whole));
        let (dx, dy) = (to.x - x, to.y - y);
        Some(match sizing.about_centre {
            true => {
                let r = side.drag(whole, 2.0 * dx, 2.0 * dy);
                centred(whole, r.width, r.height)
            }
            false => side.drag(whole, dx, dy),
        })
    }

    /// The factors `width` and `height` are of the box's own; 1 where it has no measure.
    fn factors(&self, width: f64, height: f64) -> (f64, f64) {
        let ratio = |a: f64, b: f64| if a > 0.0 { b / a } else { 1.0 };
        (
            ratio(self.frame.width, width),
            ratio(self.frame.height, height),
        )
    }

    /// The frame the box takes when its side `side` is dragged to the page point `to`; `None` for
    /// a box mapped to nothing. A corner that keeps the box's proportions scales it by the larger
    /// of its two changes.
    pub(crate) fn resized(&self, side: Side, to: Point, sizing: Sizing) -> Option<ElementFrame> {
        let local = self.pulled(side, to, sizing)?;
        Some(match self.keeps_aspect(side, sizing) {
            true => self.stretched(side, self.factors(local.width, local.height), sizing),
            false => self.frame.reboxed(local),
        })
    }

    /// The frame the box takes with its width multiplied by `x` and its height by `y`, the side
    /// or the corner opposite `side`, or its centre, left where it is; proportions kept take the
    /// larger factor on both sides.
    fn stretched(&self, side: Side, (x, y): (f64, f64), sizing: Sizing) -> ElementFrame {
        let whole = self.whole();
        let (x, y) = match self.keeps_aspect(side, sizing) {
            true => (x.max(y), x.max(y)),
            false => (x, y),
        };
        self.frame.reboxed(match sizing.about_centre {
            true => centred(whole, whole.width * x, whole.height * y),
            false => side.stretch(whole, x, y),
        })
    }

    /// The frame the box takes at the lengths `width` and `height` with the side or the corner
    /// opposite `side` left where it is on the page.
    pub(crate) fn sized(&self, side: Side, width: f64, height: f64) -> ElementFrame {
        let [left, top, ..] = side.moves();
        let x = if left { self.frame.width - width } else { 0.0 };
        let y = if top { self.frame.height - height } else { 0.0 };
        self.frame.reboxed(Rect::new(x, y, width, height))
    }

    /// The corners of the box on the page with the frame `frame`, from its top left clockwise.
    pub(crate) fn corners(&self, frame: &ElementFrame) -> [Point; 4] {
        let map = self.map(frame);
        let local = Rect::new(0.0, 0.0, frame.width, frame.height);
        local.corners().map(|p| map.apply(p))
    }

    /// The map from where the box is drawn to where it would be drawn with the frame `frame`: it
    /// is stretched to the new size and placed by the new frame.
    pub(crate) fn reframed(&self, frame: &ElementFrame) -> Option<Affine> {
        let (x, y) = self.factors(frame.width, frame.height);
        let stretch = Affine::scale(x, y);
        let back = self.map(&self.frame).inverse()?;
        Some(self.map(frame).then(stretch).then(back))
    }
}

/// How the keys held while a handle is dragged change what it does (PowerPoint 16.114).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sizing {
    /// A corner keeps the box's proportions (⇧).
    pub keeps_aspect: bool,
    /// The box grows on both sides of its centre (⌃).
    pub about_centre: bool,
}

/// The box `width` by `height` about the centre of `r`.
fn centred(r: Rect, width: f64, height: f64) -> Rect {
    Rect::new(
        r.x + (r.width - width) / 2.0,
        r.y + (r.height - height) / 2.0,
        width,
        height,
    )
}

/// The factors by which a drag of the side or corner `side` of `e` to the page point `to`
/// multiplies the width and the height of its box, neither kept to the other; 1 where `e` has no
/// measure. `None` for a box mapped to nothing.
#[must_use]
pub fn pulled(e: &ElementGeometry, side: Side, to: Point, sizing: Sizing) -> Option<(f64, f64)> {
    let handled = HandledBox::of(e);
    let local = handled.pulled(side, to, sizing)?;
    Some(handled.factors(local.width, local.height))
}

/// Whether a drag of `side` keeps the proportions of `e`: a corner does under `noChangeAspect`
/// or with ⇧ held, a side never.
#[must_use]
pub fn keeps_aspect(e: &ElementGeometry, side: Side, sizing: Sizing) -> bool {
    HandledBox::of(e).keeps_aspect(side, sizing)
}

/// The frame `e` takes when its side `side` is dragged to the page point `to`; `None` for a box
/// mapped to nothing. A corner that keeps the box's proportions scales it by the larger of its
/// two changes, as PowerPoint does.
#[must_use]
pub fn resized(e: &ElementGeometry, side: Side, to: Point, sizing: Sizing) -> Option<ElementFrame> {
    HandledBox::of(e).resized(side, to, sizing)
}

/// The frame `e` takes when a drag of the handle `side`, its own or that of an element selected
/// with it, multiplies widths by `x` and heights by `y` ([`pulled`]): the side or the corner of
/// `e` opposite `side`, or its centre, is left where it is, and proportions kept take the larger
/// factor on both sides (PowerPoint 16.114).
#[must_use]
pub fn sized(e: &ElementGeometry, side: Side, by: (f64, f64), sizing: Sizing) -> ElementFrame {
    HandledBox::of(e).stretched(side, by, sizing)
}

/// The factors by which `frame` is wider and higher than `e`'s own; 1 where `e` has no measure.
#[must_use]
pub fn factors(e: &ElementGeometry, frame: &ElementFrame) -> (f64, f64) {
    HandledBox::of(e).factors(frame.width, frame.height)
}

/// `dragged`, the box `whole` with its corner `side` dragged, scaled back to `whole`'s
/// proportions by the larger of its two changes, the opposite corner left where it is.
pub(crate) fn kept_aspect(side: Side, whole: Rect, dragged: Rect) -> Rect {
    let k = (dragged.width / whole.width).max(dragged.height / whole.height);
    scaled_about(side, whole, k)
}

/// The box `whole` scaled by `k`, the corner opposite `side` left where it is; below zero it is
/// turned over about that corner.
pub(crate) fn scaled_about(side: Side, whole: Rect, k: f64) -> Rect {
    let (w, h) = (whole.width * k, whole.height * k);
    let [moves_left, moves_top, ..] = side.moves();
    let x = if moves_left {
        whole.right() - w
    } else {
        whole.x
    };
    let y = if moves_top {
        whole.bottom() - h
    } else {
        whole.y
    };
    Rect::new(x, y, w, h)
}

/// The rotation `e` takes when its rotation handle is dragged from the page point `from` to
/// `to`: its own plus the angle the pointer swept about its centre, in its parent's space,
/// clockwise in degrees from 0 up to 360. `snap` keeps it to whole steps of 15 degrees, as ⇧
/// does. `None` for a parent mapped to nothing.
#[must_use]
pub fn rotated(e: &ElementGeometry, from: Point, to: Point, snap: bool) -> Option<f64> {
    let back = e.to_page.inverse()?;
    let f = e.frame;
    let (cx, cy) = (f.x + f.width / 2.0, f.y + f.height / 2.0);
    let angle = |p: Point| {
        let p = back.apply(p);
        libm::atan2(p.y - cy, p.x - cx).to_degrees()
    };
    let mut turned = f.rotation + angle(to) - angle(from);
    if snap {
        turned = (turned / 15.0).round() * 15.0;
    }
    Some(turned.rem_euclid(360.0))
}

/// The map from where `e` is drawn to where it would be drawn with the frame `frame`: its box
/// stretched to the new size and placed by the new frame.
#[must_use]
pub fn reframed(e: &ElementGeometry, frame: &ElementFrame) -> Option<Affine> {
    HandledBox::of(e).reframed(frame)
}

/// Where `e`'s adjust handle `index` stands when dragged to the page point `to`, and the
/// adjust values it sets there (`ElementGeometry::adjust_to`, which holds each value in its
/// range).
#[must_use]
pub fn adjusted(
    e: &ElementGeometry,
    index: usize,
    to: Point,
) -> Option<(Point, BTreeMap<String, f64>)> {
    let values = e.adjust_to(index, to)?;
    let mut moved = e.clone();
    moved.adjust = values.clone();
    let at = moved
        .adjust_handles()
        .into_iter()
        .find(|h| h.index == index)?
        .at;
    Some((at, values))
}

/// Where the handle `index` of `e`'s text warp stands when dragged to the page point `to`, and
/// the adjust values it sets there (`ElementGeometry::warp_adjust_to`, which holds each value in
/// its range).
#[must_use]
pub fn warped(
    e: &ElementGeometry,
    index: usize,
    to: Point,
) -> Option<(Point, BTreeMap<String, f64>)> {
    let values = e.warp_adjust_to(index, to)?;
    let mut moved = e.clone();
    moved.warp.as_mut()?.adjust = values.clone();
    let at = moved
        .warp_handles()
        .into_iter()
        .find(|h| h.index == index)?
        .at;
    Some((at, values))
}

/// Where `e`'s end `end` stands on the page.
#[must_use]
pub fn end_point(e: &ElementGeometry, end: End) -> Point {
    let p = match end {
        End::Start => Point::new(0.0, 0.0),
        End::End => Point::new(e.frame.width, e.frame.height),
    };
    e.box_to_page().apply(p)
}
