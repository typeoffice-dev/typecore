//! A shape's face: its geometry's paths filled and stroked, a crisp
//! rectangle's fill and outline apart, an inset line clipped to the
//! geometry, a picture's line clipped to outside it, and a stretched picture
//! fill drawn as the picture clipped to the geometry (SlideGlance 1's
//! `shape.rs`).

use typecore_draw::{
    Clip, Coverage, DisplayList, DrawError, EdgeMode, Fill, FillRule, Group, Growth, Item, Mask,
    Paint, Path, PathEl, PathItem, Picture, Rect, Snap, Stroke,
};
use typecore_model::resolve::DrawingDefaults;

use crate::error::RenderError;
use crate::fill::{Notes, Placement, outline, paint, picture};
use crate::fill::{compound::head_axes, compound::stroke_mask};
use crate::fill::{marker::head_paint, marker::placed_head};
use crate::geometry::Drawn;
use crate::spec::{FillSpec, OutlineSpec, PictureSpec};
use crate::transform::upright_picture;

/// What a face is drawn with.
pub struct Face<'s> {
    pub fill: &'s FillSpec,
    /// The paint a shape showing the background through itself takes in
    /// place of its fill; it wins over `fill`.
    pub background: Option<&'s Paint>,
    pub outline: Option<&'s OutlineSpec>,
    pub placement: Placement,
    /// The inverse of the enclosing groups' scale, for a line's width.
    pub stroke_scale: f64,
    /// True for a plain rectangle that lands axis-aligned on the page:
    /// its fill is drawn with crisp edges.
    pub crisp: bool,
    /// How the outline's edges are drawn: [`EdgeMode::Crisp`] for a shape's
    /// outline that lands axis-aligned on the page, not inset,
    /// [`EdgeMode::Anchored`] for such a connector's line and
    /// [`EdgeMode::Outside`] for such a picture's line on its rectangle, each
    /// whole device pixels wide (`testing/powerpoint-probes/axis-edges`).
    pub outline_edges: EdgeMode,
    /// Where the line lies against its path.
    pub align: Align,
    /// What a line takes where nothing states it.
    pub drawing_defaults: DrawingDefaults,
    /// The area the geometry encloses, for an inset line's clip, a picture's
    /// line's and a picture fill's.
    pub clip: Path,
    /// Each stroked path laid out a unit wider and taller, for a crisp line
    /// whose geometry does not stretch with its box ([`growths`]); empty
    /// for none.
    pub growth: &'s [Option<Box<Growth>>],
    /// True for a shape's or a picture's line, which PowerPoint 16.114
    /// covers by eight samples a pixel in its pictures unless it draws the
    /// line as a filled outline (`testing/powerpoint-probes/axis-edges`,
    /// `coverage`).
    pub sampled_line: bool,
}

/// Where a face's line lies against the path it strokes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// About the path.
    Centre,
    /// Inside the geometry: SVG has no inset stroke, so the line is drawn
    /// twice as wide and cut to the geometry, the outer half falling to the
    /// clip.
    Inside,
    /// Outside the geometry, as a picture's line lies: drawn twice as wide
    /// and cut to outside the geometry.
    Outside,
}

impl Align {
    /// [`Align::Inside`] for an inset line, [`Align::Centre`] otherwise.
    pub fn of(outline: Option<&OutlineSpec>) -> Self {
        if outline.is_some_and(|o| o.inset) {
            Self::Inside
        } else {
            Self::Centre
        }
    }
}

fn fill_of(paint: Paint) -> Fill {
    Fill {
        paint,
        rule: FillRule::NonZero,
    }
}

/// True for a picture fill drawn as the picture clipped to the geometry: a
/// plain stretch with no tile and no crop. A tile, a crop or a stretch with
/// insets is a pattern fill.
pub(crate) fn is_clipped_picture(fill: &FillSpec) -> Option<&PictureSpec> {
    match fill {
        FillSpec::Picture(p)
            if p.tile.is_none()
                && p.src_rect.is_none()
                && p.stretch.as_ref().is_none_or(|s| s.is_zero()) =>
        {
            Some(p)
        }
        _ => None,
    }
}

impl Face<'_> {
    /// The stroke of `path`, `drawn_scale` times as wide as stated.
    fn stroke(&self, path: &Path, drawn_scale: f64) -> Result<Option<Stroke>, DrawError> {
        match self.outline {
            Some(o) => outline::stroke(
                o,
                path,
                self.stroke_scale,
                drawn_scale,
                self.placement.to_page,
                &self.drawing_defaults,
            ),
            None => Ok(None),
        }
    }

    /// The fill paint of `path`.
    fn paint(
        &self,
        path: &Path,
        list: &mut DisplayList,
        notes: &mut Notes,
    ) -> Result<Option<Paint>, RenderError> {
        if let Some(bg) = self.background {
            return Ok(Some(bg.clone()));
        }
        paint(self.fill, path, self.placement, list, notes)
    }

    /// The face's items, bottom first.
    pub fn items(
        &self,
        drawn: &Drawn,
        list: &mut DisplayList,
        notes: &mut Notes,
    ) -> Result<Vec<Item>, RenderError> {
        let inset = self.align == Align::Inside;
        let outside = self.align == Align::Outside;
        let drawn_scale = if inset || outside { 2.0 } else { 1.0 };
        let mut items = Vec::new();
        let picture = if self.background.is_none() {
            is_clipped_picture(self.fill)
        } else {
            None
        };
        let strokes = strokes_of(drawn);
        let heads = self.heads(&strokes)?;
        if let Some(pic) = picture {
            items.push(self.clipped_picture(pic, list, notes)?);
            // The outline goes over the picture without painting its fill.
            for (index, (path, path_heads)) in strokes.iter().zip(heads).enumerate() {
                if let Some(stroke) = self.stroke(path, drawn_scale)? {
                    let stroke = self.sampled(stroke);
                    let snap = self.snap(path, &stroke);
                    items.push(Item::Path(self.line(index, (*path).clone(), stroke)));
                    items.extend(moved_with(path_heads, snap));
                }
            }
        } else {
            match drawn {
                Drawn::Single(path) => {
                    let paint = self.paint(path, list, notes)?;
                    let stroke = self.stroke(path, drawn_scale)?;
                    let mask = match stroke {
                        Some(_) if !inset => self.compound_mask(&strokes)?,
                        _ => None,
                    };
                    let stroke = match mask {
                        None => stroke.map(|s| self.sampled(s)),
                        Some(_) => stroke.map(outline::by_area),
                    };
                    let snap = stroke.as_ref().and_then(|stroke| self.snap(path, stroke));
                    let crisp_fill = |paint: Paint| {
                        let mut fill = PathItem::filled(path.clone(), fill_of(paint));
                        if self.crisp {
                            fill.edges = EdgeMode::Crisp;
                        }
                        Item::Path(fill)
                    };
                    match (paint, stroke) {
                        // A stroke split into compound lines or stopped
                        // under its arrowheads carries its mask, which goes
                        // where the line goes; the fill and the heads are
                        // drawn without it.
                        (paint, Some(stroke)) if mask.is_some() => {
                            items.extend(paint.map(crisp_fill));
                            let line = self.line(0, path.clone(), stroke);
                            let mut group = Group::new(vec![Item::Path(line)]);
                            group.mask = mask.map(Box::new);
                            group.snap = snap.clone();
                            items.push(Item::Group(group));
                        }
                        // A crisp fill and a crisp outline are two elements:
                        // a crisp fill paints the pixels whose centres it
                        // encloses, a crisp outline whole pixels at least
                        // one wide.
                        (paint, Some(stroke))
                            if self.crisp || self.outline_edges != EdgeMode::Smooth =>
                        {
                            items.extend(paint.map(crisp_fill));
                            items.push(Item::Path(self.line(0, path.clone(), stroke)));
                        }
                        (None, None) => {}
                        (paint, stroke) => {
                            items.push(Item::Path(PathItem {
                                path: path.clone(),
                                fill: paint.map(fill_of),
                                stroke,
                                stroke_first: false,
                                edges: if self.crisp {
                                    EdgeMode::Crisp
                                } else {
                                    EdgeMode::Smooth
                                },
                                frame: None,
                                growth: None,
                            }));
                        }
                    }
                    if self.outline.is_some() {
                        items.extend(moved_with(heads.into_iter().flatten().collect(), snap));
                    }
                }
                Drawn::Layers { fills, .. } => {
                    // Every fill first, each with its shaded mode's overlay,
                    // then every outline with its heads.
                    for (path, overlay) in fills {
                        if let Some(paint) = self.paint(path, list, notes)? {
                            items.push(Item::Path(PathItem::filled(path.clone(), fill_of(paint))));
                        }
                        if let Some(color) = overlay {
                            items.push(Item::Path(PathItem::filled(
                                path.clone(),
                                fill_of(Paint::Solid(*color)),
                            )));
                        }
                    }
                    let mask = if self.outline.is_none() || inset {
                        None
                    } else {
                        self.compound_mask(&strokes)?
                    };
                    let mut lines = Vec::new();
                    let mut snaps = Vec::new();
                    for (index, path) in strokes.iter().enumerate() {
                        let stroke = self.stroke(path, drawn_scale)?;
                        let stroke = match mask {
                            None => stroke.map(|s| self.sampled(s)),
                            Some(_) => stroke.map(outline::by_area),
                        };
                        snaps.push(stroke.as_ref().and_then(|stroke| self.snap(path, stroke)));
                        if let Some(stroke) = stroke {
                            lines.push(Item::Path(self.line(index, (*path).clone(), stroke)));
                        }
                    }
                    match mask.filter(|_| !lines.is_empty()) {
                        Some(mask) => {
                            let mut group = Group::new(lines);
                            group.mask = Some(Box::new(mask));
                            // The layers share the face's box, which a crisp
                            // line is fitted to; a connector has one path.
                            group.snap = snaps.iter().flatten().next().cloned();
                            items.push(Item::Group(group));
                        }
                        None => items.extend(lines),
                    }
                    for (path_heads, snap) in heads.into_iter().zip(snaps) {
                        items.extend(moved_with(path_heads, snap));
                    }
                }
            }
        }
        if inset && !items.is_empty() {
            let mut group = Group::new(items);
            group.clip = Some(self.clip_of());
            return Ok(vec![Item::Group(group)]);
        }
        if outside && !items.is_empty() {
            let mut group = Group::new(items);
            group.clip = Some(self.outside_clip()?);
            return Ok(vec![Item::Group(group)]);
        }
        Ok(items)
    }

    /// `path`, the `index`-th path the face strokes, stroked as the face's
    /// line: its edges drawn by `outline_edges` against the face's box.
    fn line(&self, index: usize, path: Path, stroke: Stroke) -> PathItem {
        let mut line = PathItem::stroked(path, stroke);
        line.edges = self.outline_edges;
        line.frame = self.frame();
        if self.outline_edges == EdgeMode::Crisp {
            line.growth = self.growth.get(index).cloned().flatten();
        }
        line
    }

    /// The line along `path` drawn with `stroke`, as the items moved with
    /// it on a target's pixels take it; `None` for a smooth line.
    fn snap(&self, path: &Path, stroke: &Stroke) -> Option<Box<Snap>> {
        (self.outline_edges != EdgeMode::Smooth).then(|| {
            Box::new(Snap {
                edges: self.outline_edges,
                path: path.clone(),
                width: stroke.width(),
                frame: self.frame(),
            })
        })
    }

    /// `stroke` counted by eight samples where the face's line takes them
    /// ([`Face::sampled_line`]); a line split or stopped by a mask is counted
    /// by its area instead ([`outline::by_area`]).
    fn sampled(&self, mut stroke: Stroke) -> Stroke {
        if self.sampled_line {
            stroke.coverage = Coverage::Eighths;
        }
        stroke
    }

    /// The face's box, which a crisp or inset line is fitted to.
    fn frame(&self) -> Option<Rect> {
        self.placement.size.map(|(w, h)| Rect::new(0.0, 0.0, w, h))
    }

    /// The width a line's arrowheads and compound gaps are sized by: the
    /// stated width, as the enclosing groups' scale leaves it.
    fn head_width(&self) -> f64 {
        self.outline.map_or(0.0, |o| o.width * self.stroke_scale)
    }

    /// The arrowheads of each stroked path, in the order of `strokes`.
    fn heads(&self, strokes: &[&Path]) -> Result<Vec<Vec<Item>>, DrawError> {
        let Some(outline) = self.outline else {
            return Ok(vec![Vec::new(); strokes.len()]);
        };
        let width = self.head_width();
        let paint = head_paint(outline);
        let axes = head_axes(outline, strokes, width);
        strokes
            .iter()
            .map(|path| {
                let mut out = Vec::new();
                for (end, at_start, axis) in [
                    (outline.head, true, axes[0]),
                    (outline.tail, false, axes[1]),
                ] {
                    if let Some(end) = end {
                        out.extend(placed_head(end, &paint, width, path, at_start, axis)?);
                    }
                }
                Ok(out)
            })
            .collect()
    }

    /// The mask splitting the line into its compound strokes and stopping it
    /// under its heads; `None` where it needs none.
    fn compound_mask(&self, strokes: &[&Path]) -> Result<Option<Mask>, DrawError> {
        let Some(outline) = self.outline else {
            return Ok(None);
        };
        let (w, h) = self.placement.size.unwrap_or((0.0, 0.0));
        stroke_mask(
            outline,
            strokes,
            self.head_width(),
            w,
            h,
            &self.drawing_defaults,
        )
    }

    /// The area outside the geometry, as far as a line twice as wide as
    /// stated reaches: a rectangle round it with the geometry cut out of it.
    fn outside_clip(&self) -> Result<Clip, DrawError> {
        let (w, h) = self.placement.size.unwrap_or((0.0, 0.0));
        let reach = 2.0 * self.head_width() + 1.0;
        let around = Path::rect(Rect::new(-reach, -reach, w + 2.0 * reach, h + 2.0 * reach))?;
        let mut els = around.elements().to_vec();
        els.extend_from_slice(self.clip.elements());
        Ok(Clip {
            path: Path::new(els)?,
            rule: FillRule::EvenOdd,
            edges: EdgeMode::Smooth,
        })
    }

    fn clip_of(&self) -> Clip {
        Clip {
            path: self.clip.clone(),
            rule: FillRule::NonZero,
            edges: EdgeMode::Smooth,
        }
    }

    /// A stretched picture fill drawn as the picture over the shape's box,
    /// cut to the geometry. A pattern of the picture would paint a 1 px
    /// anti-aliased hairline along the geometry's straight edges (visible at
    /// the corners of leaf-shaped pictures with transparent corners), and a
    /// picture has no path edge to anti-alias. `rotWithShape="0"` in a turned
    /// frame lays the picture upright over the box covering the turned frame,
    /// inside the clip, so the clip cuts it to the geometry in the shape's
    /// own frame.
    fn clipped_picture(
        &self,
        pic: &PictureSpec,
        list: &mut DisplayList,
        notes: &mut Notes,
    ) -> Result<Item, RenderError> {
        let (w, h) = self.placement.size.unwrap_or((0.0, 0.0));
        let mut group = Group::new(Vec::new());
        group.clip = Some(self.clip_of());
        let Some(image) = list.add_image(pic.data.image.clone()) else {
            return Ok(Item::Group(group));
        };
        let Ok(drawn) = Picture::new(image, Rect::new(0.0, 0.0, w, h), None) else {
            return Ok(Item::Group(group));
        };
        let pixel = picture::source_pixel(&drawn, &pic.data.image);
        let drawn = picture::dressed(drawn, pic.effects.as_deref(), pic.alpha, pixel, list, notes)?;
        let rotation = self.placement.rotation;
        if !pic.rotate_with_shape && rotation != 0.0 {
            let mut turned = Group::new(drawn);
            turned.transform = upright_picture(rotation, w, h);
            group.items.push(Item::Group(turned));
        } else {
            group.items.extend(drawn);
        }
        Ok(Item::Group(group))
    }
}

/// `items` (a line's arrowheads) in a group moved with the line `snap`
/// names, or as they are when it names none.
fn moved_with(items: Vec<Item>, snap: Option<Box<Snap>>) -> Vec<Item> {
    match snap {
        Some(snap) if !items.is_empty() => {
            let mut group = Group::new(items);
            group.snap = Some(snap);
            vec![Item::Group(group)]
        }
        _ => items,
    }
}

/// Each path `drawn` strokes with the same geometry laid out one unit
/// `wider` and one unit `taller` beside it, in a box `w` by `h`: `None`
/// where the three are not laid out element for element alike, or where
/// the geometry stretches with its box, which fitting the box gives.
pub(crate) fn growths(
    drawn: &Drawn,
    wider: &Drawn,
    taller: &Drawn,
    (w, h): (f64, f64),
) -> Vec<Option<Box<Growth>>> {
    let (ws, ts) = (strokes_of(wider), strokes_of(taller));
    strokes_of(drawn)
        .into_iter()
        .enumerate()
        .map(|(i, path)| {
            let (wide, tall) = (ws.get(i)?, ts.get(i)?);
            // Each element's kind and points.
            let points = |p: &Path| -> Vec<(u8, Vec<_>)> {
                p.elements()
                    .iter()
                    .map(|el| match *el {
                        PathEl::MoveTo(a) => (0, vec![a]),
                        PathEl::LineTo(a) => (1, vec![a]),
                        PathEl::QuadTo(c, a) => (2, vec![c, a]),
                        PathEl::CubicTo(c1, c2, a) => (3, vec![c1, c2, a]),
                        PathEl::Close => (4, Vec::new()),
                    })
                    .collect()
            };
            let (p, a, b) = (points(path), points(wide), points(tall));
            if p.len() != a.len() || p.len() != b.len() || w <= 0.0 || h <= 0.0 {
                return None;
            }
            let mut stretches = true;
            for ((pe, ae), be) in p.iter().zip(&a).zip(&b) {
                if pe.0 != ae.0 || pe.0 != be.0 {
                    return None;
                }
                for ((q, qa), qb) in pe.1.iter().zip(&ae.1).zip(&be.1) {
                    // Stretched with the box, a point moves in proportion
                    // to its place along each axis.
                    let off_w = (qa.x - q.x * (w + 1.0) / w).abs() + (qa.y - q.y).abs();
                    let off_h = (qb.x - q.x).abs() + (qb.y - q.y * (h + 1.0) / h).abs();
                    if off_w > STRETCHED || off_h > STRETCHED {
                        stretches = false;
                    }
                }
            }
            (!stretches).then(|| {
                Box::new(Growth {
                    wider: (*wide).clone(),
                    taller: (*tall).clone(),
                })
            })
        })
        .collect()
}

/// How far, in px, a point may lie from where stretching its box puts it
/// and still count as stretched.
const STRETCHED: f64 = 1e-9;

/// The paths a drawing strokes.
fn strokes_of(drawn: &Drawn) -> Vec<&Path> {
    match drawn {
        Drawn::Single(path) => vec![path],
        Drawn::Layers { strokes, .. } => strokes.iter().collect(),
    }
}
