//! What edit mode draws over a page and asks on every pointer move: each element's frame
//! turned and flipped as it is drawn, the outline a press is tested against, the yellow
//! adjust handles and the connection sites in page coordinates.
//!
//! The answers are recorded while the page is drawn ([`Renderer::records_elements`]),
//! from the values the drawing itself used: the element's authored frame, the map from its
//! parent's space to the page, its geometry with its adjust values, whether it paints a fill
//! and how wide its line is. A press is then tested against the outline ([`hits`]), not the
//! box: the geometry's own paths flattened once into page px, filled by the non-zero rule as
//! the drawing fills them, and its line widened by a tolerance the caller states.
//!
//! Recorded: shapes, connectors, pictures, graphic frames (by their box) and groups (their own
//! frame, for the selection; a press lands on their members), in a part's own shape tree; ink
//! is not recorded. The shapes a chart or a diagram frame draws inside itself are part of the
//! frame and are not recorded. A transform effect, a 3D face turn and a filter are not part of
//! the frame an edit changes and are left out of it.
//!
//! A connector's record names what its two ends are glued to ([`Glue`]), by the drawing ids the
//! records of the shapes carry.
//!
//! Each record also carries what edit mode must not offer: the locks the element's
//! non-visual properties state ([`Locks`]) and whether it holds content kept as written
//! ([`ElementGeometry::preserved`]); a table frame carries its cells as they are drawn
//! ([`CellFrame`]), so a press can pick a cell and its words be edited, or what stands beside
//! those words ([`TableSpot`]). An adjust drag draws
//! the outline its new values give ([`ElementGeometry::outline_with`]).
//!
//! Which element a press selects among overlapping ones (the topmost, a no-fill shape's
//! inside, the text area, how near a line counts) is a reading the editor's design leaves to
//! PowerPoint (`typeslides-editor` interactions.md, 「측정 항목」): [`HitRule`] states each of
//! those choices, and [`pick`] takes the topmost hit under the rule.
//!
//! [`Renderer::records_elements`]: crate::renderer::Renderer::records_elements

use std::collections::BTreeMap;

use typecore_draw::{Affine, Point, Rect};
use typecore_model::element::{Connection, ElementKind, FrameContent, Locks};
use typecore_model::geometry::{AdjustHandle, ConnectionSite, Definition, PathFill, preset};

use super::shape_edit::{CropRect, PictureCrop, WarpFrame};
use crate::geometry::Geometry;
use crate::transform::Frame;
use crate::units::EMU_PER_PX;

mod cells;
mod locks;
mod spots;

pub use cells::{CellFrame, CellRange};
pub(crate) use locks::{Walk, preserved};
pub use spots::{SpotReach, TableLine, TableSpot};

/// How far a flattened outline may stray from the curve it stands for, in page px.
pub(super) const FLATTENING: f64 = 0.05;

/// An element's frame as its `a:xfrm` states it, in px on its parent's space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ElementFrame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Clockwise, in degrees.
    pub rotation: f64,
    pub flip_h: bool,
    pub flip_v: bool,
}

impl ElementFrame {
    /// This frame with the place and the size of `local`, a rectangle of its own box before its
    /// mirrors, px. A frame turns about its own centre, so what `local` keeps of the box's
    /// sides stays where it was on the page.
    #[must_use]
    pub fn reboxed(&self, local: Rect) -> ElementFrame {
        let (cx, cy) = (self.x + self.width / 2.0, self.y + self.height / 2.0);
        let centre = Affine::rotate(self.rotation, cx, cy)
            .then(Affine::translate(self.x, self.y))
            .apply(Point::new(
                local.x + local.width / 2.0,
                local.y + local.height / 2.0,
            ));
        ElementFrame {
            x: centre.x - local.width / 2.0,
            y: centre.y - local.height / 2.0,
            width: local.width,
            height: local.height,
            ..*self
        }
    }
}

impl From<Frame> for ElementFrame {
    fn from(f: Frame) -> Self {
        ElementFrame {
            x: f.x,
            y: f.y,
            width: f.w,
            height: f.h,
            rotation: f.rotation,
            flip_h: f.flip_h,
            flip_v: f.flip_v,
        }
    }
}

impl ElementFrame {
    /// The map from the element's own box to its parent's space, turn and flip included.
    #[must_use]
    pub fn affine(&self) -> Affine {
        self.frame().affine()
    }

    /// The corners of its box in its parent's space, from the top left clockwise as the box
    /// stands unflipped: a flip mirrors the element inside its box and leaves the box where it
    /// is.
    #[must_use]
    pub fn corners(&self) -> [Point; 4] {
        let turned = Frame {
            flip_h: false,
            flip_v: false,
            ..self.frame()
        }
        .affine();
        [
            (0.0, 0.0),
            (self.width, 0.0),
            (self.width, self.height),
            (0.0, self.height),
        ]
        .map(|(x, y)| turned.apply(Point::new(x, y)))
    }

    pub(crate) fn frame(&self) -> Frame {
        Frame {
            x: self.x,
            y: self.y,
            w: self.width,
            h: self.height,
            rotation: self.rotation,
            flip_h: self.flip_h,
            flip_v: self.flip_v,
        }
    }
}

/// What one end of a connector is glued to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glue {
    /// The drawing id of the shape.
    pub shape: i64,
    /// The index of the connection site in the shape's geometry.
    pub site: usize,
}

impl Glue {
    /// What the two ends of a connector stating `connection` are glued to, the start first; none
    /// for an end that is free or names no site.
    #[must_use]
    pub fn of(connection: Option<&Connection<'_>>) -> [Option<Glue>; 2] {
        let Some(c) = connection else {
            return [None, None];
        };
        [c.start, c.end].map(|end| {
            let end = end?;
            Some(Glue {
                shape: end.id?,
                site: usize::try_from(end.idx?).ok()?,
            })
        })
    }
}

/// One path of an element's outline, flattened, in page px.
#[derive(Clone, Debug, PartialEq)]
pub struct OutlinePart {
    pub points: Vec<Point>,
    pub closed: bool,
    /// The path encloses an area (`@fill` other than `none`).
    pub fills: bool,
    /// The path draws the line (`@stroke`).
    pub strokes: bool,
}

/// One connection site of an element, on the part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedSite {
    /// The index `a:stCxn@idx` and `a:endCxn@idx` name.
    pub index: usize,
    pub at: Point,
    /// The direction a connector leaves the site in, clockwise from the part's x axis, in
    /// degrees: the site's own angle turned and mirrored with the element.
    pub angle: f64,
}

/// One adjust handle of an element, on the part.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedHandle {
    pub index: usize,
    pub at: Point,
    /// The handle in the element's own box, in EMU: its axes, ranges and values.
    pub handle: AdjustHandle,
}

/// How the picture a shape is filled with is laid on it, as the crop commands take it (PowerPoint
/// 16.114, measured).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilledPicture {
    /// Stretched over the shape: its inset (`a:fillRect`) counts as its crop.
    Inset,
    /// Cropped in its file (`a:srcRect`) or tiled: a proportion takes it as laid over the whole
    /// shape, and the other crop commands leave it as it is.
    Fixed,
}

/// What edit mode knows of one drawn element.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementGeometry {
    /// The element's key, as its group in the display list carries it.
    pub key: String,
    /// The key of the outermost group it is drawn inside, its own on the part's tree.
    pub top: String,
    /// Whether the part that drew it is the element's own part: true for an element of the
    /// page itself; false for a master's or a layout's shape drawn on it, which the page
    /// does not edit.
    pub own_part: bool,
    pub kind: ElementKind,
    /// Its drawing id, which a connector names the shapes it is glued to by; `None` for an
    /// element that states none.
    pub id: Option<i64>,
    /// What the ends of a connector are glued to, the start first; `None` twice for any other
    /// element.
    pub glue: [Option<Glue>; 2],
    /// What a graphic frame holds; `None` for any other element.
    pub holds: Option<FrameContent>,
    pub frame: ElementFrame,
    /// True when the element states no `a:xfrm` of its own and takes its frame from the
    /// page layout's or the master's placeholder: a move or a resize then writes a frame the
    /// element did not have.
    pub frame_inherited: bool,
    /// The map from the element's parent's space to the page, px.
    pub to_page: Affine,
    /// Its geometry; `None` for one drawn by its box (a graphic frame, ink) or stating none.
    pub definition: Option<Definition>,
    /// The adjust values its `a:avLst` states.
    pub adjust: BTreeMap<String, f64>,
    /// Whether it paints its inside.
    pub fills: bool,
    /// The width of its line on the page, px; zero for no line.
    pub line_width: f64,
    /// The rectangle its words are set in, in its own box, px; `None` for no text.
    pub text: Option<Rect>,
    /// The frame its text's warp is evaluated in; `None` for text with no warp.
    pub warp: Option<WarpFrame>,
    /// How the picture of its own fill is laid; `None` for any element but a shape filled with
    /// one.
    pub picture_fill: Option<FilledPicture>,
    /// The crop of the picture it shows as the crop commands take it: a picture's own as drawn,
    /// or that of the picture a shape is filled with ([`FilledPicture`]). `None` for an element
    /// that shows none.
    pub crop: Option<PictureCrop>,
    /// The locks its non-visual properties state.
    pub locks: Locks,
    /// True when it holds content kept as written (`Preserved`): edit mode only moves,
    /// resizes and deletes it, and draws neither its rotation nor its adjust handles.
    pub preserved: bool,
    /// The cells of a table frame, row by row; empty for any other element.
    pub cells: Vec<CellFrame>,
    outline: Vec<OutlinePart>,
}

impl ElementGeometry {
    /// Whether it shows a picture the commands of a picture work on: a picture, or a shape
    /// filled with one.
    #[must_use]
    pub fn shows_picture(&self) -> bool {
        self.kind == ElementKind::Picture || self.picture_fill.is_some()
    }

    /// Whether the part of its picture it shows is changed in place, by crop mode and by laying
    /// the picture over or inside the frame: not for a shape filled with a picture its fill
    /// crops or tiles.
    #[must_use]
    pub fn crops_in_place(&self) -> bool {
        self.picture_fill != Some(FilledPicture::Fixed)
    }

    /// The map from the element's own box to the page, turn and flip included.
    #[must_use]
    pub fn box_to_page(&self) -> Affine {
        self.to_page.then(self.frame.frame().affine())
    }

    /// The corners of the element's box on the page, from its top left clockwise as the box
    /// stands unflipped: a flip mirrors the element inside its box and leaves the box where
    /// it is.
    #[must_use]
    pub fn corners(&self) -> [Point; 4] {
        self.frame.corners().map(|p| self.to_page.apply(p))
    }

    /// The centre of the element's box on the page, which it turns about.
    #[must_use]
    pub fn centre(&self) -> Point {
        let f = self.frame.frame();
        self.box_to_page().apply(Point::new(f.w / 2.0, f.h / 2.0))
    }

    /// The middle of the edge the box's top is drawn on and the point `distance` px beyond it,
    /// away from the centre: where a rotation handle is drawn. A flip turns the top to the
    /// other side of the box, and the handle goes with it: below the bottom edge for a
    /// vertical flip, on the top edge for a horizontal one. The caller states the distance in
    /// page px, its own screen distance divided by its zoom.
    #[must_use]
    pub fn rotation_handle(&self, distance: f64) -> (Point, Point) {
        let w = self.frame.width;
        let at = self.box_to_page();
        let top = at.apply(Point::new(w / 2.0, 0.0));
        let centre = self.centre();
        let (dx, dy) = (top.x - centre.x, top.y - centre.y);
        let len = libm::hypot(dx, dy);
        // A box with no height has its top on its centre; the handle goes the way the box's
        // upward axis is drawn, which the flip and the turn change.
        let (ux, uy) = if len > 0.0 {
            (dx / len, dy / len)
        } else {
            let up = at.apply(Point::new(w / 2.0, -1.0));
            let (dx, dy) = (up.x - top.x, up.y - top.y);
            let len = libm::hypot(dx, dy);
            if len > 0.0 {
                (dx / len, dy / len)
            } else {
                (0.0, -1.0)
            }
        };
        (
            top,
            Point::new(top.x + ux * distance, top.y + uy * distance),
        )
    }

    /// The page point `p` in the element's own box, px; `None` for a box with no extent.
    #[must_use]
    pub fn to_box(&self, p: Point) -> Option<Point> {
        self.box_to_page().inverse().map(|inv| inv.apply(p))
    }

    /// Every connection site of the element's geometry on the page, in the geometry's order.
    #[must_use]
    pub fn connection_sites(&self) -> Vec<PlacedSite> {
        let at = self.box_to_page();
        self.sites(&self.frame)
            .into_iter()
            .enumerate()
            .map(|(index, site)| {
                let p = Point::new(site.x / EMU_PER_PX, site.y / EMU_PER_PX);
                let (s, c) = libm::sincos((site.angle / 60_000.0).to_radians());
                PlacedSite {
                    index,
                    at: at.apply(p),
                    angle: direction(at, c, s),
                }
            })
            .collect()
    }

    /// Where connection site `index` stands in the element's parent's space with the element in
    /// the frame `frame`, px; `None` for no such site.
    #[must_use]
    pub fn site_in(&self, index: usize, frame: &ElementFrame) -> Option<Point> {
        let site = *self.sites(frame).get(index)?;
        let at = Point::new(site.x / EMU_PER_PX, site.y / EMU_PER_PX);
        Some(frame.affine().apply(at))
    }

    /// The connection sites of the element at the size of `frame`, in its own box in EMU: its
    /// geometry's, and the rectangle's for a shape or a picture that states none, a table, a
    /// chart and a diagram. A group and a connector have none.
    fn sites(&self, frame: &ElementFrame) -> Vec<ConnectionSite> {
        let (w, h) = (frame.width * EMU_PER_PX, frame.height * EMU_PER_PX);
        match (self.kind, &self.definition) {
            (ElementKind::Group | ElementKind::Connector, _) => Vec::new(),
            (_, Some(def)) => def.connection_sites(w, h, &self.adjust),
            (_, None) => {
                preset("rect").map_or_else(Vec::new, |def| def.connection_sites(w, h, &self.adjust))
            }
        }
    }

    /// Every adjust handle of the element's geometry on the page, in the geometry's order.
    #[must_use]
    pub fn adjust_handles(&self) -> Vec<PlacedHandle> {
        let Some(def) = &self.definition else {
            return Vec::new();
        };
        let f = self.frame.frame();
        let at = self.box_to_page();
        def.adjust_handles(f.w * EMU_PER_PX, f.h * EMU_PER_PX, &self.adjust)
            .into_iter()
            .enumerate()
            .map(|(index, handle)| {
                let (x, y) = handle.position();
                PlacedHandle {
                    index,
                    at: at.apply(Point::new(x / EMU_PER_PX, y / EMU_PER_PX)),
                    handle,
                }
            })
            .collect()
    }

    /// The adjust values handle `index` sets when dragged to the page point `p`
    /// ([`Definition::adjust_to`]); `None` for no such handle or a box with no extent.
    #[must_use]
    pub fn adjust_to(&self, index: usize, p: Point) -> Option<BTreeMap<String, f64>> {
        let def = self.definition.as_ref()?;
        let f = self.frame.frame();
        let local = self.to_box(p)?;
        def.adjust_to(
            index,
            f.w * EMU_PER_PX,
            f.h * EMU_PER_PX,
            &self.adjust,
            (local.x * EMU_PER_PX, local.y * EMU_PER_PX),
        )
    }

    /// The outline a press is tested against, flattened in page px; empty for a group.
    #[must_use]
    pub fn outline(&self) -> &[OutlinePart] {
        &self.outline
    }

    /// The outline the element's geometry draws with the adjust values `adjust` in place of
    /// its own, flattened in page px: what an adjust drag previews. An element with no
    /// definition is outlined by its box, and a group by nothing.
    #[must_use]
    pub fn outline_with(&self, adjust: &BTreeMap<String, f64>) -> Vec<OutlinePart> {
        if self.kind == ElementKind::Group {
            return Vec::new();
        }
        let geometry = self
            .definition
            .as_ref()
            .map(|def| Geometry::defined(def.clone(), adjust.clone()));
        let f = self.frame.frame();
        outline(geometry.as_ref(), f.w, f.h, self.box_to_page())
    }

    /// The picture as the page would record it in the frame `frame` and with the crop `src`:
    /// what a drag of its crop previews. `None` for an element drawn with no crop recorded.
    #[must_use]
    pub fn with_crop(&self, frame: ElementFrame, src: CropRect) -> Option<Self> {
        let crop = PictureCrop { src, ..self.crop? };
        let mut e = self.clone();
        e.picture_fill = e.picture_fill.map(|_| FilledPicture::Inset);
        (e.frame, e.crop) = (frame, Some(crop));
        e.outline = e.outline_with(&e.adjust);
        Some(e)
    }

    /// What a test of a point against the element goes through: the points of its outline.
    pub(super) fn points(&self) -> usize {
        1 + self.outline.iter().map(|o| o.points.len()).sum::<usize>()
    }

    /// Which part of the element the page point `p` is on under `rule`, the line first;
    /// `None` where it is on none.
    #[must_use]
    pub fn hit(&self, p: Point, rule: &HitRule) -> Option<HitPart> {
        if self.kind == ElementKind::Group {
            return None;
        }
        let reach = self.line_width / 2.0 + rule.tolerance;
        if self.line_width > 0.0
            && self
                .outline
                .iter()
                .filter(|o| o.strokes)
                .any(|o| distance(o, p) <= reach)
        {
            return Some(HitPart::Line);
        }
        let inside = winding(&self.outline, p) != 0;
        if inside && self.fills {
            return Some(HitPart::Fill);
        }
        if let (Some(text), Some(local)) = (self.text, self.to_box(p))
            && local.x >= text.x
            && local.x <= text.right()
            && local.y >= text.y
            && local.y <= text.bottom()
        {
            return Some(HitPart::Text);
        }
        (inside && rule.unfilled_inside).then_some(HitPart::Inside)
    }
}

/// The direction `(c, s)` in a box mapped by `at`, as an angle in degrees clockwise from the
/// page's x axis.
fn direction(at: Affine, c: f64, s: f64) -> f64 {
    let [a, b, cc, d, ..] = at.matrix();
    let (x, y) = (a * c + cc * s, b * c + d * s);
    let deg = libm::atan2(y, x).to_degrees();
    if deg < 0.0 { deg + 360.0 } else { deg }
}

/// Which part of an element a press landed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitPart {
    /// Within the line's half width and the tolerance of the outline it strokes.
    Line,
    /// Inside the area the element paints.
    Fill,
    /// Inside the rectangle its words are set in.
    Text,
    /// Inside the outline of an element that paints no fill there, counted only when
    /// [`HitRule::unfilled_inside`] says so.
    Inside,
}

/// The choices a hit test makes that PowerPoint's own behaviour settles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitRule {
    /// How far beyond a line's half width a press still lands on it, page px.
    pub tolerance: f64,
    /// Whether a press inside an element that paints no fill there lands on it.
    pub unfilled_inside: bool,
    /// Whether a master's or a layout's shape drawn on the page can be hit.
    pub templates: bool,
}

/// One element a press landed on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit<'e> {
    pub element: &'e ElementGeometry,
    pub part: HitPart,
}

/// Every element the page point `(x, y)` lands on under `rule`, the topmost first: the
/// reverse of drawing order. Linear in the page's elements and the points of their outlines.
#[must_use]
pub fn hits<'e>(elements: &'e [ElementGeometry], x: f64, y: f64, rule: &HitRule) -> Vec<Hit<'e>> {
    let p = Point::new(x, y);
    elements
        .iter()
        .rev()
        .filter(|e| e.own_part || rule.templates)
        .filter_map(|e| e.hit(p, rule).map(|part| Hit { element: e, part }))
        .collect()
}

/// The topmost element the page point `(x, y)` lands on under `rule`.
#[must_use]
pub fn pick<'e>(
    elements: &'e [ElementGeometry],
    x: f64,
    y: f64,
    rule: &HitRule,
) -> Option<Hit<'e>> {
    hits(elements, x, y, rule).into_iter().next()
}

/// The non-zero winding number of the closed outline paths around `p`; an open path encloses
/// its area as though closed, as a fill does.
fn winding(outline: &[OutlinePart], p: Point) -> i32 {
    let mut n = 0;
    for part in outline.iter().filter(|o| o.fills) {
        let pts = &part.points;
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            if a.y <= p.y {
                if b.y > p.y && cross(a, b, p) > 0.0 {
                    n += 1;
                }
            } else if b.y <= p.y && cross(a, b, p) < 0.0 {
                n -= 1;
            }
        }
    }
    n
}

fn cross(a: Point, b: Point, p: Point) -> f64 {
    (b.x - a.x) * (p.y - a.y) - (p.x - a.x) * (b.y - a.y)
}

/// How far `p` is from the polyline.
fn distance(part: &OutlinePart, p: Point) -> f64 {
    let pts = &part.points;
    let segments = if part.closed {
        pts.len()
    } else {
        pts.len().saturating_sub(1)
    };
    if pts.len() == 1 {
        return libm::hypot(p.x - pts[0].x, p.y - pts[0].y);
    }
    (0..segments)
        .map(|i| segment_distance(pts[i], pts[(i + 1) % pts.len()], p))
        .fold(f64::INFINITY, f64::min)
}

fn segment_distance(a: Point, b: Point, p: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    libm::hypot(p.x - (a.x + t * dx), p.y - (a.y + t * dy))
}

/// What one element is recorded from.
pub struct Record<'g> {
    pub key: &'g str,
    pub part_key: &'g str,
    pub own_part: bool,
    pub kind: ElementKind,
    /// The element's drawing id.
    pub id: Option<i64>,
    /// What the ends of a connector are glued to ([`Glue::of`]).
    pub glue: [Option<Glue>; 2],
    /// What a graphic frame holds; `None` for any other element.
    pub holds: Option<FrameContent>,
    pub frame: Frame,
    pub frame_inherited: bool,
    pub to_page: Affine,
    /// The element's geometry; `None` records its box as its outline.
    pub geometry: Option<&'g Geometry>,
    pub fills: bool,
    pub line_width: f64,
    pub text: bool,
    pub locks: Locks,
}

/// The record of an element of a part's own shape tree, keyed `<part>/<index>` and a `.` and
/// an index a group deeper; `None` for one drawn inside a frame (`<part>/<index>/<index>`).
/// `preserved` says whether it holds content kept as written, and `cells` are its table's
/// cells: a table is as wide as its columns and as high as its rows need, whatever size its
/// frame states.
pub(crate) fn record(
    mut r: Record<'_>,
    preserved: bool,
    cells: Vec<CellFrame>,
) -> Option<ElementGeometry> {
    let path = r.key.strip_prefix(r.part_key)?.strip_prefix('/')?;
    if path.contains('/') {
        return None;
    }
    let top = match path.split_once('.') {
        Some((first, _)) => format!("{}/{first}", r.part_key),
        None => r.key.to_owned(),
    };
    // A turned or mirrored frame is placed by the size it states.
    let upright = r.frame.rotation == 0.0 && !r.frame.flip_h && !r.frame.flip_v;
    if let Some((w, h)) = cells::extent(&cells).filter(|_| upright) {
        (r.frame.w, r.frame.h) = (w, h);
    }
    let (w, h) = (r.frame.w, r.frame.h);
    let at = r.to_page.then(r.frame.affine());
    let outline = match r.kind {
        ElementKind::Group => Vec::new(),
        _ => outline(r.geometry, w, h, at),
    };
    let text = r.text.then(|| {
        let (l, t, rr, b) = r
            .geometry
            .map_or((0.0, 0.0, 0.0, 0.0), |g| g.text_insets(w, h));
        Rect::new(l, t, (w - l - rr).max(0.0), (h - t - b).max(0.0))
    });
    let (definition, adjust) = r
        .geometry
        .and_then(Geometry::definition)
        .map_or((None, BTreeMap::new()), |(d, a)| {
            (Some(d.clone()), a.clone())
        });
    Some(ElementGeometry {
        key: r.key.to_owned(),
        top,
        own_part: r.own_part,
        kind: r.kind,
        id: r.id,
        glue: r.glue,
        holds: r.holds,
        frame: r.frame.into(),
        frame_inherited: r.frame_inherited,
        to_page: r.to_page,
        definition,
        adjust,
        fills: r.fills,
        line_width: r.line_width,
        text,
        warp: None,
        picture_fill: None,
        crop: None,
        locks: r.locks,
        preserved,
        cells,
        outline,
    })
}

/// The outline the preset `name` draws with the adjust values `adjust` in the frame `frame` of the
/// page, flattened in page px: what a connector being drawn previews. Nothing for a name that is
/// no preset.
#[must_use]
pub fn preset_outline(
    name: &str,
    adjust: &BTreeMap<String, f64>,
    frame: &ElementFrame,
) -> Vec<OutlinePart> {
    let Some(definition) = preset(name) else {
        return Vec::new();
    };
    let geometry = Geometry::defined(definition, adjust.clone());
    outline(Some(&geometry), frame.width, frame.height, frame.affine())
}

/// The geometry's paths at `w` by `h`, mapped by `at` and flattened; the box for no geometry.
pub(super) fn outline(geometry: Option<&Geometry>, w: f64, h: f64, at: Affine) -> Vec<OutlinePart> {
    let parts = match geometry.map(|g| g.parts(w, h)) {
        Some(Ok(parts)) => parts
            .into_iter()
            .map(|p| (p.path, p.fill != PathFill::None, p.stroke))
            .collect::<Vec<_>>(),
        // A geometry that cannot be drawn is drawn as nothing, and is tested by its box.
        Some(Err(_)) | None => match crate::geometry::rect_path(w, h) {
            Ok(path) => vec![(path, true, true)],
            Err(_) => Vec::new(),
        },
    };
    let mut out = Vec::new();
    for (path, fills, strokes) in parts {
        let Ok(lines) = path.transformed(at).flatten(FLATTENING) else {
            continue;
        };
        out.extend(lines.into_iter().map(|l| OutlinePart {
            points: l.points,
            closed: l.closed,
            fills,
            strokes,
        }));
    }
    out
}
