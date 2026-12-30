//! What a shape of a series draws in its dress, in the parts PowerPoint 16.114 for Mac draws the
//! shapes of a plot in: the outer shadows of the shapes of every series, then of each shape in its turn
//! its glow, its body with every other effect, and its border
//! (`testing/powerpoint-probes/chart-styles`, `lit`).

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Affine, Clip, EdgeMode, FillRule, Group, Item, Path, PathBuilder};

use super::Dress;
use crate::chart::common::effects::{
    body_effects, glow_effects, moved, preset_effects, shadow_effects,
};
use crate::chart::common::pt_px;
use crate::chart::context::Chart;
use crate::chart::paint::{circle, rect_path};
use crate::chart::scale::Rect;
use crate::effects::spec::EffectsSpec;
use crate::error::RenderError;
use crate::fill::tight_bounds;
use crate::spec::line::{Compound, LineFill};
use crate::spec::{FillSpec, OutlineSpec};

/// How far past the edge of a bubble the outer edge of its border stands, pt: PowerPoint 16.114 for Mac,
/// `testing/powerpoint-probes/chart-drawing`, `bubbles`, borders 0.25 to 12 pt wide round bubbles 37 to 75 pt
/// across.
const BORDER_OVER_PT: f64 = 0.24;

/// The outline of a shape.
#[derive(Clone, Debug)]
pub(crate) enum Figure {
    /// A rectangle, which a bar is.
    Rect(Rect),
    /// A bubble, whose border lies inside its edge but for [`BORDER_OVER_PT`].
    Bubble { center: (f64, f64), radius: f64 },
    /// Any other outline, one of lines that close nothing too.
    Path(Path),
}

impl Figure {
    pub(super) fn path(&self) -> Result<Path, RenderError> {
        match self {
            Self::Rect(rect) => rect_path(*rect),
            Self::Bubble {
                center: (x, y),
                radius,
            } => circle(*x, *y, *radius),
            Self::Path(path) => Ok(path.clone()),
        }
    }

    pub(super) fn bounds(&self) -> Rect {
        match self {
            Self::Rect(rect) => *rect,
            Self::Bubble {
                center: (x, y),
                radius,
            } => Rect::new(x - radius, y - radius, 2.0 * radius, 2.0 * radius),
            Self::Path(path) => {
                let bounds = tight_bounds(path);
                Rect::new(bounds.x, bounds.y, bounds.width, bounds.height)
            }
        }
    }

    /// The figure moved by `dx` and `dy`.
    pub(super) fn moved(&self, dx: f64, dy: f64) -> Self {
        match self {
            Self::Rect(rect) => Self::Rect(Rect::new(rect.x + dx, rect.y + dy, rect.w, rect.h)),
            Self::Bubble { center, radius } => Self::Bubble {
                center: (center.0 + dx, center.1 + dy),
                radius: *radius,
            },
            Self::Path(path) => Self::Path(path.transformed(Affine::translate(dx, dy))),
        }
    }

    /// The path the border `line` runs along where it is not the edge of the figure itself, and the line there.
    fn inner_line(&self, line: &OutlineSpec) -> Result<Option<(Path, OutlineSpec)>, RenderError> {
        let Self::Bubble { center, radius } = self else {
            return Ok(None);
        };
        let edge = radius + pt_px(BORDER_OVER_PT);
        let width = line.width.min(edge);
        let path = circle(center.0, center.1, edge - width / 2.0)?;
        Ok(Some((
            path,
            OutlineSpec {
                width,
                ..line.clone()
            },
        )))
    }

    /// The edge the border `line` runs about, or lies inside, as the line that comes with it says.
    pub(super) fn edge(&self, line: &OutlineSpec) -> Result<(Path, OutlineSpec), RenderError> {
        let Self::Bubble { center, radius } = self else {
            return Ok((self.path()?, line.clone()));
        };
        let edge = radius + pt_px(BORDER_OVER_PT);
        let line = OutlineSpec {
            width: line.width.min(edge),
            inset: true,
            ..line.clone()
        };
        Ok((circle(center.0, center.1, edge)?, line))
    }

    /// How far the border `line` reaches past the box of the figure, px.
    fn reach(&self, line: &OutlineSpec) -> f64 {
        match self {
            Self::Rect(_) | Self::Path(_) => line.width / 2.0,
            Self::Bubble { .. } => pt_px(BORDER_OVER_PT),
        }
    }
}

/// A shape to draw.
#[derive(Clone, Debug)]
pub(crate) struct Shape {
    pub figure: Figure,
    /// What is drawn in the place of its fill: the copies of a stacked picture.
    pub copies: Option<Vec<Item>>,
    /// The box of the shapes it is drawn as one with, which a gradient in their border runs over and their
    /// scene turns about the middle of; `None` for a shape by itself.
    pub among: Option<Rect>,
}

impl From<Figure> for Shape {
    fn from(figure: Figure) -> Self {
        Self {
            figure,
            copies: None,
            among: None,
        }
    }
}

/// What a shape draws of itself.
#[derive(Clone, Debug, Default)]
pub(crate) struct Dressed {
    /// The shape, and its border where a bevel or an effect runs over both.
    pub body: Vec<Item>,
    /// The border, for the caller to draw over the bodies of the shapes in the same dress.
    pub border: Vec<Item>,
}

/// A shape drawn by itself, and what it casts.
#[derive(Clone, Debug, Default)]
pub(crate) struct Cast {
    /// Its shadow, for the caller to draw under the shapes of every series.
    pub shadow: Vec<Item>,
    /// Its glow, its fill and its border over it.
    pub shape: Vec<Item>,
}

/// `fill` as a shadow shows it: black, as opaque as the fill is where it is so evenly.
fn silhouette(fill: &FillSpec) -> FillSpec {
    let alpha = match fill {
        FillSpec::None => return FillSpec::None,
        FillSpec::Solid(color) => color.alpha,
        FillSpec::Gradient(gradient) => match gradient.stops.as_slice() {
            [first, rest @ ..] if rest.iter().all(|s| s.color.alpha == first.color.alpha) => {
                first.color.alpha
            }
            _ => return fill.clone(),
        },
        FillSpec::Pattern(pattern) if pattern.foreground.alpha == pattern.background.alpha => {
            pattern.foreground.alpha
        }
        FillSpec::Pattern(_) | FillSpec::Picture(_) => return fill.clone(),
    };
    FillSpec::Solid(ResolvedColor::new(Rgb::new(0, 0, 0), alpha))
}

/// A path round `figure` that leaves it out, filled by the even-odd rule.
fn all_but(figure: &Path) -> Result<Clip, RenderError> {
    const FAR: f64 = 100_000.0;
    let mut round = PathBuilder::new();
    round
        .move_to(-FAR, -FAR)
        .line_to(FAR, -FAR)
        .line_to(FAR, FAR)
        .line_to(-FAR, FAR)
        .close();
    let mut elements = round.finish()?.elements().to_vec();
    elements.extend_from_slice(figure.elements());
    Ok(Clip {
        path: Path::new(elements)?,
        rule: FillRule::EvenOdd,
        edges: EdgeMode::Smooth,
    })
}

/// `line` as a shadow shows it: black, as opaque as it is, or itself where it is not of one colour.
fn silhouette_line(line: &OutlineSpec) -> OutlineSpec {
    let fill = match &line.fill {
        LineFill::Solid(color) => {
            LineFill::Solid(ResolvedColor::new(Rgb::new(0, 0, 0), color.alpha))
        }
        fill => fill.clone(),
    };
    OutlineSpec {
        fill,
        ..line.clone()
    }
}

impl Chart<'_, '_> {
    /// `shape` in `dress`, its border apart where nothing runs over both, without what it casts
    /// ([`Self::shadow`], [`Self::glow`]).
    ///
    /// Its soft edge and its inner shadow run over the shape with its border, and so does its bevel, from
    /// the outer edge of the border inward: PowerPoint 16.114 for Mac drew bars under a style's bevel so
    /// that stated a line 2 pt wide (`testing/powerpoint-probes/chart-styles`, `moulded`).
    pub(crate) fn dressed(&self, dress: &Dress, shape: Shape) -> Result<Dressed, RenderError> {
        if let Some(body) = self.moulded(dress, &shape)? {
            return Ok(Dressed {
                body,
                border: Vec::new(),
            });
        }
        let at = (0.0, 0.0);
        let body = match shape.copies {
            Some(copies) => copies,
            None => self.body(dress, at, &shape.figure)?,
        };
        Ok(Dressed {
            body,
            border: self.border_of(dress, at, &shape.figure, shape.among)?,
        })
    }

    /// A shape of outline `figure` in `dress` that is drawn by itself: a slice, a bubble, an area. Its glow
    /// lies right under it and over the shapes drawn before it, its shadow under all of them.
    ///
    /// PowerPoint 16.114 for Mac (`testing/powerpoint-probes/chart-styles`, `beside`): of four slices the
    /// shadows, then the glow, the fill and the border of each in turn.
    pub(crate) fn cast(&self, dress: &Dress, figure: Figure) -> Result<Cast, RenderError> {
        let shadow = self.shadow(dress, &figure)?;
        let mut shape = self.glow(dress, &figure)?;
        shape.extend(self.alone(dress, figure)?);
        Ok(Cast { shadow, shape })
    }

    /// A shape of outline `figure` in `dress` with its border over it, without what it casts.
    pub(crate) fn alone(&self, dress: &Dress, figure: Figure) -> Result<Vec<Item>, RenderError> {
        let shape = Shape::from(figure);
        match self.moulded(dress, &shape)? {
            Some(body) => Ok(body),
            None => self.face(dress, (0.0, 0.0), &shape.figure, None, None),
        }
    }

    /// The fill of `figure`, which its caller moves to `at` in the chart.
    pub(super) fn body(
        &self,
        dress: &Dress,
        at: (f64, f64),
        figure: &Figure,
    ) -> Result<Vec<Item>, RenderError> {
        let fill = Some(&dress.fill);
        let body = self.env.path_item_at(at, figure.path()?, fill, None)?;
        Ok(body.into_iter().collect())
    }

    /// The border of `figure`, which its caller moves to `at` in the chart, a gradient in it laid over `over`.
    /// The gradient in the border of a bubble runs as one about its edge would, though the border lies inside:
    /// PowerPoint 16.114 ran that of one 18.1 pt across, 4 pt wide, over 22.1 pt
    /// (`testing/powerpoint-probes/chart-styles`, `ruled`).
    pub(super) fn border_of(
        &self,
        dress: &Dress,
        at: (f64, f64),
        figure: &Figure,
        over: Option<Rect>,
    ) -> Result<Vec<Item>, RenderError> {
        let Some(line) = &dress.border else {
            return Ok(Vec::new());
        };
        let border = match figure.inner_line(line)? {
            Some((path, line)) => {
                let over = over.unwrap_or_else(|| figure.bounds());
                self.env.border_item(at, path, &line, Some(over))?
            }
            None => self.env.border_item(at, figure.path()?, line, over)?,
        };
        Ok(border.into_iter().collect())
    }

    /// The fill of `figure`, which its caller moves to `at` in the chart, or the `copies` in its place, and
    /// its border over it, a gradient in that laid over `over`.
    pub(super) fn face(
        &self,
        dress: &Dress,
        at: (f64, f64),
        figure: &Figure,
        copies: Option<Vec<Item>>,
        over: Option<Rect>,
    ) -> Result<Vec<Item>, RenderError> {
        let line = dress.border.as_ref();
        let split = matches!(figure, Figure::Bubble { .. })
            || line.is_some_and(|line| line.compound != Compound::Single);
        if copies.is_none() && over.is_none() && (line.is_none() || !split) {
            let fill = Some(&dress.fill);
            let item = self.env.path_item_at(at, figure.path()?, fill, line)?;
            return Ok(item.into_iter().collect());
        }
        let mut face = match copies {
            Some(copies) => copies,
            None => self.body(dress, at, figure)?,
        };
        face.extend(self.border_of(dress, at, figure, over)?);
        Ok(face)
    }

    /// `shape` with its border under the effects of `dress` that run over both, and in the light and the
    /// relief of its scene; `None` where it gives it none. The border of a shape without a fill is not
    /// raised, and its preset shadow lies round it as its outer shadow does.
    fn moulded(&self, dress: &Dress, shape: &Shape) -> Result<Option<Vec<Item>>, RenderError> {
        let filled = !matches!(dress.fill, FillSpec::None);
        let inner = dress.effects.as_ref();
        let inner = inner.and_then(|effects| body_effects(effects, filled));
        let bounds = shape.figure.bounds();
        let relief = dress.relief.as_ref().filter(|_| filled);
        let preset = dress.effects.as_ref().filter(|_| !filled);
        let mut drawn = match preset.and_then(preset_effects) {
            Some(preset) => self.round_figure(&preset, dress, &shape.figure)?,
            None => Vec::new(),
        };
        if inner.is_none() && relief.is_none() && drawn.is_empty() {
            return Ok(None);
        }
        let border = dress.border.as_ref();
        let out = border.map_or(0.0, |line| shape.figure.reach(line));
        let Rect { x, y, w, h } = bounds;
        let (left, top) = (x - out, y - out);
        let (w, h) = (w + 2.0 * out, h + 2.0 * out);
        let mut face = match relief {
            Some(relief) => {
                let raised = self.raised(relief, dress, shape)?;
                if inner.is_none() {
                    drawn.extend(raised);
                    return Ok(Some(drawn));
                }
                vec![moved(raised, -left, -top)]
            }
            None => {
                let figure = shape.figure.moved(-left, -top);
                let copies = shape.copies.clone();
                let copies = copies.map(|copies| vec![moved(copies, -left, -top)]);
                let over = shape
                    .among
                    .map(|over| Rect::new(over.x - left, over.y - top, over.w, over.h));
                self.face(dress, (left, top), &figure, copies, over)?
            }
        };
        if let Some(inner) = &inner {
            face = self.env.effected(inner, face, w, h)?;
        }
        drawn.push(moved(face, left, top));
        Ok(Some(drawn))
    }

    /// The shadow of `figure` in `dress`, for the caller to draw under the shapes of every series: that of
    /// the figure with its border, as opaque as it is. A figure without a fill casts the shadow of a filled
    /// one, which shows round it and not within it: PowerPoint 16.114 for Mac drew it so under columns,
    /// slices and markers with a border and without (`testing/powerpoint-probes/chart-styles`, `unfilled`).
    ///
    /// A shadow that scales or skews is a copy of the figure drawn under its own filter and transform, as
    /// a shape's is: PowerPoint 16.113.2 drew a column series' shadow of `@sy` 50% and `@kx` -20 degrees
    /// aligned `bl` as each bar's silhouette flattened to half its height and leaning right from the
    /// bar's foot.
    pub(crate) fn shadow(&self, dress: &Dress, figure: &Figure) -> Result<Vec<Item>, RenderError> {
        self.cast_by(shadow_effects, dress, figure)
    }

    /// The preset shadow of `figure` in `dress`, as [`Self::shadow`] casts its outer one, for a caller that
    /// draws it under more shapes than its own.
    pub(crate) fn preset_shadow(
        &self,
        dress: &Dress,
        figure: &Figure,
    ) -> Result<Vec<Item>, RenderError> {
        self.cast_by(preset_effects, dress, figure)
    }

    /// The shadow that `part` takes of the effects of `dress`, cast by `figure`.
    fn cast_by(
        &self,
        part: impl Fn(&EffectsSpec) -> Option<EffectsSpec>,
        dress: &Dress,
        figure: &Figure,
    ) -> Result<Vec<Item>, RenderError> {
        let Some(effects) = dress.effects.as_ref().and_then(part) else {
            return Ok(Vec::new());
        };
        match dress.fill {
            FillSpec::None => self.round_figure(&effects, dress, figure),
            _ => {
                let body = silhouette(&dress.fill);
                self.under_figure(dress, body, false, figure, |shown, w, h| {
                    self.env.shadowed(&effects, shown, w, h)
                })
            }
        }
    }

    /// What `effects`, a shadow, draw round `figure` that has no fill: the shadow of a filled one but for
    /// what lies within the figure.
    fn round_figure(
        &self,
        effects: &EffectsSpec,
        dress: &Dress,
        figure: &Figure,
    ) -> Result<Vec<Item>, RenderError> {
        let filled = FillSpec::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0)));
        self.under_figure(dress, filled, true, figure, |shown, w, h| {
            self.env.shadowed(effects, shown, w, h)
        })
    }

    /// The glow of `figure` in `dress`, for the caller to draw under it: that of its border alone where it
    /// has no fill.
    pub(crate) fn glow(&self, dress: &Dress, figure: &Figure) -> Result<Vec<Item>, RenderError> {
        match dress.effects.as_ref().and_then(glow_effects) {
            Some(effects) => {
                let body = silhouette(&dress.fill);
                self.under_figure(dress, body, false, figure, |shown, w, h| {
                    self.env.under(&effects, shown, w, h)
                })
            }
            None => Ok(Vec::new()),
        }
    }

    /// What `cast` draws under `figure` filled with `body` in the border of `dress`, given that and the size
    /// of its box, with `round` nothing within the figure itself.
    fn under_figure(
        &self,
        dress: &Dress,
        body: FillSpec,
        round: bool,
        figure: &Figure,
        cast: impl Fn(&[Item], f64, f64) -> Result<Vec<Item>, RenderError>,
    ) -> Result<Vec<Item>, RenderError> {
        let Rect { x, y, w, h } = figure.bounds();
        let figure = figure.moved(-x, -y);
        let shown = Dress {
            fill: body,
            border: dress.border.as_ref().map(silhouette_line),
            effects: None,
            relief: None,
        };
        let shown = self.face(&shown, (x, y), &figure, None, None)?;
        if shown.is_empty() {
            return Ok(Vec::new());
        }
        let mut drawn = cast(&shown, w, h)?;
        if drawn.is_empty() {
            return Ok(Vec::new());
        }
        if round {
            let mut cut = Group::new(drawn);
            cut.clip = Some(all_but(&figure.path()?)?);
            drawn = vec![Item::Group(cut)];
        }
        Ok(vec![moved(drawn, x, y)])
    }
}

#[cfg(test)]
mod tests;
