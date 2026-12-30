//! What lies over a solid: its shape drawn flat.

use typecore_color::ResolvedColor;
use typecore_draw::{
    Affine, DisplayList, DrawError, Fill, Group, Item, Opacity, Paint, Path, Rect, Stroke,
};

use super::planes::SKIRT;
use super::surface::{clipped, smooth_clip};
use crate::error::RenderError;
use crate::fill::Notes;
use crate::fill::gradient::gradient_paint;
use crate::geometry::Drawn;
use crate::shape::face::Face;
use crate::spec::FillSpec;
use crate::spec::line::LineFill;

/// A picture (`p:pic`) over the fill of its shape, in the shape's own box.
#[derive(Clone, Copy)]
pub(crate) struct PictureLook<'a> {
    /// The picture, uncut.
    pub items: &'a [Item],
    /// Whether the shape's outline cuts it.
    pub cut: bool,
}

/// How far a shape drawn flat over its solid reaches, in the space the camera sees it in.
pub(super) struct Reach {
    /// How far past the shape's box its fill is laid out, in px.
    pub by: f64,
    /// What the fill covers; `None` for what the shape's outline bounds.
    pub fill: Option<Path>,
    /// What the line covers; `None` for a line drawn along the shape's outline.
    pub line: Option<Path>,
    /// The box of the solid, which a gradient of its line is laid over; `None` for one laid over
    /// the shape's outline.
    pub solid: Option<Rect>,
}

impl Reach {
    /// No further than the shape itself.
    pub(super) const NONE: Self = Self {
        by: 0.0,
        fill: None,
        line: None,
        solid: None,
    };
}

/// A shape drawn flat.
pub(super) struct Look<'a, 's> {
    pub face: &'a Face<'s>,
    /// What the face draws, in the shape's own box.
    pub drawn: &'a Drawn,
    /// The picture between the fill and the line.
    pub picture: Option<PictureLook<'a>>,
    /// The flip the camera sees the whole of it under.
    pub flip: Affine,
}

impl Look<'_, '_> {
    /// Whether all it shows is one colour within its line and one along it.
    pub(super) fn is_one_coloured(&self) -> bool {
        self.picture.is_none()
            && self.face.background.is_none()
            && matches!(self.face.fill, FillSpec::None | FillSpec::Solid(_))
            && self
                .face
                .outline
                .is_none_or(|line| matches!(line.fill, LineFill::Solid(_)))
    }

    /// Whether what lies behind it may show through its fill, its picture or its line.
    pub(super) fn is_clear(&self) -> bool {
        let clear = |colour: &ResolvedColor| colour.alpha < 1.0;
        let fill = match self.face.fill {
            FillSpec::None => self.face.background.is_some(),
            FillSpec::Solid(colour) => clear(colour),
            FillSpec::Gradient(fill) => fill.stops.iter().any(|stop| clear(&stop.color)),
            FillSpec::Pattern(fill) => clear(&fill.foreground) || clear(&fill.background),
            FillSpec::Picture(_) => true,
        };
        let line = self.face.outline.is_some_and(|line| match &line.fill {
            LineFill::Solid(colour) => clear(colour),
            LineFill::Gradient(fill) => fill.stops.iter().any(|stop| clear(&stop.color)),
            LineFill::Pattern(fill) => clear(&fill.foreground) || clear(&fill.background),
        });
        fill || line || self.picture.is_some()
    }

    /// The shape drawn flat as far as `reach`.
    pub(super) fn drawn(
        &self,
        reach: &Reach,
        list: &mut DisplayList,
        notes: &mut Notes,
    ) -> Result<Vec<Item>, RenderError> {
        // A flip undoes itself.
        let unflipped = |path: &Option<Path>| path.as_ref().map(|path| path.transformed(self.flip));
        let (area, edge) = (unflipped(&reach.fill), unflipped(&reach.line));
        let as_stated = reach.by == 0.0 && area.is_none();
        let gradient = self.line_gradient(reach.solid)?;
        if as_stated && edge.is_none() && self.picture.is_none() && gradient.is_none() {
            return Ok(self.flipped(self.face.items(self.drawn, list, notes)?));
        }
        let mut items = if as_stated {
            let fill = Face {
                outline: None,
                ..self.face.clone()
            };
            fill.items(self.drawn, list, notes)?
        } else {
            let laid_out = (area.as_ref(), reach.by);
            self.face.fill_past(self.drawn, laid_out, list, notes)?
        };
        if let Some(picture) = self.picture {
            let clip = area.or_else(|| picture.cut.then(|| self.face.clip.clone()));
            items.extend(clipped(picture.items.to_vec(), clip.map(smooth_clip)));
        }
        let mut line = match edge {
            Some(edge) => self.face.line_past(self.drawn, &edge)?,
            None => {
                let line = Face {
                    fill: &FillSpec::None,
                    background: None,
                    ..self.face.clone()
                };
                line.items(self.drawn, list, notes)?
            }
        };
        if let Some(gradient) = gradient {
            repaint(&mut line, &gradient);
        }
        items.extend(line);
        Ok(self.flipped(items))
    }

    /// The gradient of the line over a solid of the box `solid`; `None` for a line of another
    /// paint, and for one over no solid.
    fn line_gradient(&self, solid: Option<Rect>) -> Result<Option<Paint>, DrawError> {
        let line = self.face.outline.map(|line| &line.fill);
        match (line, solid) {
            (Some(LineFill::Gradient(gradient)), Some(solid)) => {
                gradient_paint(gradient, self.flip.covering(solid), None)
            }
            _ => Ok(None),
        }
    }

    /// The one colour the shape shows all along its outline: its line's.
    pub(super) fn edge_colour(&self) -> Option<ResolvedColor> {
        match self.face.outline?.fill {
            LineFill::Solid(colour) => Some(colour),
            LineFill::Gradient(_) | LineFill::Pattern(_) => None,
        }
    }

    fn flipped(&self, items: Vec<Item>) -> Vec<Item> {
        if self.flip == Affine::IDENTITY || items.is_empty() {
            return items;
        }
        let mut group = Group::new(items);
        group.transform = self.flip;
        vec![Item::Group(group)]
    }
}

/// Paints the lines among `items` with `gradient` in place of their own; the head of one is of one
/// colour and keeps it.
fn repaint(items: &mut [Item], gradient: &Paint) {
    for item in items {
        match item {
            Item::Path(path) => {
                let stroke = path.stroke.as_mut().map(|stroke| &mut stroke.paint);
                let fill = path.fill.as_mut().map(|fill| &mut fill.paint);
                for paint in stroke.into_iter().chain(fill) {
                    if !matches!(paint, Paint::Solid(_)) {
                        *paint = gradient.clone();
                    }
                }
            }
            Item::Group(group) => repaint(&mut group.items, gradient),
            Item::Glyphs(_) | Item::Picture(_) | Item::Warp(_) => {}
        }
    }
}

/// `items`, glyphs and paths filled with one colour each, drawn past their edges, so that none ends
/// where the solid they lie over does. One with a line of its own ends at that.
pub(super) fn past_edge(items: Vec<Item>) -> Result<Vec<Item>, DrawError> {
    items
        .into_iter()
        .map(|item| match item {
            Item::Group(mut group) => {
                group.items = past_edge(group.items)?;
                Ok(Item::Group(group))
            }
            Item::Glyphs(mut run) => match skirted(run.fill.as_mut(), &mut run.stroke)? {
                Some(opacity) => faded(Item::Glyphs(run), opacity),
                None => Ok(Item::Glyphs(run)),
            },
            Item::Path(mut path) => match skirted(path.fill.as_mut(), &mut path.stroke)? {
                Some(opacity) => faded(Item::Path(path), opacity),
                None => Ok(Item::Path(path)),
            },
            Item::Picture(_) | Item::Warp(_) => Ok(item),
        })
        .collect()
}

/// Gives what is filled with `fill` a line of the same colour where it has no `stroke`, both
/// opaque: how much of the two together shows, `None` where nothing changed.
fn skirted(fill: Option<&mut Fill>, stroke: &mut Option<Stroke>) -> Result<Option<f64>, DrawError> {
    let (Some(fill), None) = (fill, &stroke) else {
        return Ok(None);
    };
    let Paint::Solid(colour) = fill.paint else {
        return Ok(None);
    };
    fill.paint = Paint::Solid(ResolvedColor::opaque(colour.rgb));
    *stroke = Some(Stroke::new(fill.paint.clone(), 2.0 * SKIRT)?);
    Ok(Some(colour.alpha))
}

/// `item` as one layer `opacity` opaque.
fn faded(item: Item, opacity: f64) -> Result<Item, DrawError> {
    if opacity >= 1.0 {
        return Ok(item);
    }
    let mut group = Group::new(vec![item]);
    group.opacity = Opacity::new(opacity)?;
    Ok(Item::Group(group))
}
