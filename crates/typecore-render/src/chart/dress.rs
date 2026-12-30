//! What the shapes of a chart's series are drawn in: the parts their `c:spPr` states, and in the place
//! of each part it leaves out what the chart's style gives a shape ([`crate::chart::style`]).
//!
//! Read from the pages PowerPoint 16.114 for Mac saved as PDF of bars, slices and areas that state one
//! part under a style of each row (`testing/powerpoint-probes/chart-styles`):
//!
//! - A fill, a border and effects stand each by themselves. A shape with a fill of its own keeps the
//!   style's border, effects and bevel, all in its automatic colour, and one with a line of its own the
//!   style's fill; `a:noFill` in the line leaves it without a border, an empty `a:effectLst` without the
//!   style's shadow, and an empty `c:spPr` changes nothing.
//! - A line stands by its parts too: one that states a width or a dash alone is the style's in that width
//!   or dash. Where the style gives no border, a line without a fill draws none, and one with a fill and
//!   no width is 0.75 pt wide.
//! - A point with a `c:spPr` of its own takes what it leaves out from the style, not from its series.
//! - An `a:sp3d` takes the place of what the style raises, also one that raises nothing, and is drawn only
//!   under a scene: the style's, or an `a:scene3d` beside it.

use std::borrow::Cow;

use typecore_color::{ResolvedColor, Rgb};
use typecore_model::chart::{ChartSeries, ShapeLook};
use typecore_model::resolve::Fill;

use super::common::colors::{automatic_color, places_vary, point_color, varies_by_point};
use super::common::pt_px;
use super::context::Chart;
use super::paint::{UNSTATED_LINE_PT, line_or, plain_line};
use super::style::{ShapeStyle, Shaped, scene_alone, shape_style};
use crate::effects::spec::EffectsSpec;
use crate::error::RenderError;
use crate::spec::fill::Stop;
use crate::spec::line::LineFill;
use crate::spec::{FillSpec, GradientSpec, OutlineSpec, PatternSpec};
use crate::three_d::spec::{ThreeD, scene_spec, shape_spec};

mod drawn;
mod raised;

pub(crate) use self::drawn::{Cast, Dressed, Figure, Shape};

/// What a shape is drawn in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dress {
    pub fill: FillSpec,
    pub border: Option<OutlineSpec>,
    pub effects: Option<EffectsSpec>,
    /// The scene the shape is lit in and what it raises there; `None` for a shape under no scene, which is
    /// drawn flat.
    pub relief: Option<ThreeD>,
}

impl Dress {
    /// Whether the shapes drawn in it are painted one after the other, each with its border over it.
    /// PowerPoint 16.114 painted columns filled in one colour or in a pattern at once and ruled all of them
    /// after that, and those filled with a gradient or a picture one by one
    /// (`testing/powerpoint-probes/chart-styles`, `further`).
    pub(crate) fn in_turn(&self) -> bool {
        matches!(self.fill, FillSpec::Gradient(_) | FillSpec::Picture(_))
    }

    /// Whether a part of it runs on over the box of all shapes that are drawn in it as one: a gradient in
    /// their border where they are ruled at once, or the scene that turns them.
    pub(crate) fn runs_on(&self) -> bool {
        let border = self.border.as_ref().filter(|_| !self.in_turn());
        self.relief.is_some()
            || border.is_some_and(|border| matches!(border.fill, LineFill::Gradient(_)))
    }
}

/// What the shapes of one series are drawn in: one dress for the series, and one of its own for each
/// point that differs from it.
pub(crate) struct Dresses<'a, 'd, 'e> {
    chart: &'a Chart<'d, 'e>,
    series: &'a ChartSeries<'e>,
    /// Whether each point takes a colour of its own.
    varies: bool,
    whole: Dress,
}

impl<'a, 'd, 'e> Dresses<'a, 'd, 'e> {
    /// The dresses of `series` of `chart`.
    pub(crate) fn of(
        chart: &'a Chart<'d, 'e>,
        series: &'a ChartSeries<'e>,
    ) -> Result<Self, RenderError> {
        Ok(Self {
            chart,
            series,
            varies: varies_by_point(chart, series),
            whole: chart.dress(&series.look, series.color, series.automatic)?,
        })
    }

    /// What a shape that stands for the whole series is drawn in: its area, its key.
    pub(crate) fn whole(&self) -> &Dress {
        &self.whole
    }

    /// Whether the shape of point `index` is drawn as one with those of the other points of the series:
    /// the points do not vary, and this one states no `c:spPr` of its own.
    pub(crate) fn shares(&self, index: u32) -> bool {
        let own = self.series.data_point(index);
        !self.varies && own.is_none_or(|point| point.look.is_none())
    }

    /// What the shape of point `index` is drawn in. Its automatic colour is that of its place where the
    /// places vary, whatever fill the series states: PowerPoint 16.114 ruled the slices of a pie of style 34
    /// each in its own, filled in one colour or not at all (`testing/powerpoint-probes/chart-styles`,
    /// `parts-1` and `unfilled`).
    pub(crate) fn point(&self, index: u32) -> Result<Cow<'_, Dress>, RenderError> {
        let own = self.series.data_point(index);
        let color = point_color(self.chart, self.series, index);
        let automatic = if places_vary(self.chart) {
            automatic_color(self.chart, index as usize, self.series.values.len())
        } else {
            self.series.automatic
        };
        let stated = own.and_then(|point| point.look);
        if stated.is_none() && color == self.series.color && automatic == self.series.automatic {
            return Ok(Cow::Borrowed(&self.whole));
        }
        let look = stated.unwrap_or(self.series.look);
        Ok(Cow::Owned(self.chart.dress(&look, color, automatic)?))
    }

    /// What the bar of point `index`, one below nought, is drawn in where `c:invertIfNegative` turns it: a
    /// gradient run from its last colour to its first, a pattern in its two colours changed about and a
    /// picture as it is, whether the shape states them or the style; any other fill white, or in the
    /// colour that takes the place of a stated solid one ([`ChartSeries::inverted`]). A white bar without
    /// a border is ruled in the theme's dark colour, whichever the text takes, 0.75 pt wide. A bar without
    /// a fill is left as it is, and so are the effects and the bevel of every bar.
    ///
    /// PowerPoint 16.114 for Mac (`testing/powerpoint-probes/chart-styles`, `parts-2`, `further`, `raised`,
    /// `unfilled` and `turned-dark`).
    pub(crate) fn turned(&self, index: u32) -> Result<Dress, RenderError> {
        let own = self.series.data_point(index);
        let own = own.and_then(|point| Some((point.look?, point.inverted)));
        let (look, inverted) = own.unwrap_or((self.series.look, self.series.inverted));
        let mut dress = self.point(index)?.into_owned();
        match &mut dress.fill {
            FillSpec::Gradient(gradient) => turn(gradient),
            FillSpec::Pattern(PatternSpec {
                foreground,
                background,
                ..
            }) => std::mem::swap(foreground, background),
            FillSpec::None | FillSpec::Picture(_) => {}
            FillSpec::Solid(_) => {
                let stated = matches!(look.fill, Some(Fill::Solid(_)));
                if let Some(color) = inverted.filter(|_| stated) {
                    dress.fill = FillSpec::Solid(color);
                } else {
                    dress.fill = FillSpec::Solid(ResolvedColor::opaque(Rgb::new(0xFF, 0xFF, 0xFF)));
                    let dark = self.chart.theme_dark_color.unwrap_or(Rgb::new(0, 0, 0));
                    let line = plain_line(ResolvedColor::opaque(dark), pt_px(UNSTATED_LINE_PT));
                    dress.border.get_or_insert(line);
                }
            }
        }
        Ok(dress)
    }
}

/// Turns the colours of `gradient` round.
fn turn(gradient: &mut GradientSpec) {
    let turned = gradient.stops.iter().rev().map(|stop| Stop {
        position: 1.0 - stop.position,
        ..*stop
    });
    gradient.stops = turned.collect();
}

impl Chart<'_, '_> {
    /// What a shape of `series` that states `look` is drawn in, `color` the one it is filled with and
    /// `automatic` the one it would take of itself.
    fn dress(
        &self,
        look: &ShapeLook<'_>,
        color: ResolvedColor,
        automatic: ResolvedColor,
    ) -> Result<Dress, RenderError> {
        let own = match look.fill {
            Some(Fill::Solid(_)) => Some(FillSpec::Solid(color)),
            fill => self.stated_fill(fill)?,
        };
        let mut style = self.style_of(Shaped::Series, automatic)?;
        style.fill.get_or_insert(FillSpec::Solid(color));
        self.over_style(look, own, style)
    }

    /// What a shape that states `look` is drawn in: the fill `own`, and what the chart's style draws, `style`,
    /// in the place of each part it leaves out.
    pub(crate) fn over_style(
        &self,
        look: &ShapeLook<'_>,
        own: Option<FillSpec>,
        style: ShapeStyle,
    ) -> Result<Dress, RenderError> {
        Ok(Dress {
            fill: own.or(style.fill).unwrap_or(FillSpec::None),
            border: line_or(self.env.outline(look.line)?.as_ref(), style.border.as_ref()),
            effects: match look.effects {
                Some(own) => self.env.effects(Some(own))?,
                None => style.effects,
            },
            relief: match look.solid {
                Some(own) => {
                    let scene = look.scene.map(scene_spec);
                    let scene = scene.or(style.relief.map(|relief| relief.scene));
                    let shape = shape_spec(&self.env.paints(), own, None)?;
                    scene.map(|scene| ThreeD {
                        scene,
                        shape,
                        ..ThreeD::default()
                    })
                }
                None => match (look.scene, style.relief) {
                    (Some(scene), Some(relief)) => Some(ThreeD {
                        scene: scene_spec(scene),
                        ..relief
                    }),
                    (Some(scene), None) => scene_alone(scene),
                    (None, relief) => relief,
                },
            },
        })
    }

    /// What the chart's style draws of a shape whose automatic colour is `color`. A chart in black and white
    /// alone has nothing of its style's but the borders of its markers and of its up and down bars.
    pub(crate) fn style_of(
        &self,
        shaped: Shaped,
        color: ResolvedColor,
    ) -> Result<ShapeStyle, RenderError> {
        if self.three_d && shaped == Shaped::Series {
            return Ok(ShapeStyle::default());
        }
        let style = shape_style(
            self.data,
            shaped,
            color,
            &self.env.paints(),
            &self.env.schemes,
        )?;
        if !self.env.monochrome {
            return Ok(style);
        }
        Ok(ShapeStyle {
            border: style.border.filter(|_| shaped != Shaped::Series),
            ..ShapeStyle::default()
        })
    }

    /// The fill a shape states; `None` for one that states none, or a picture whose bytes the document does
    /// not hold.
    pub(crate) fn stated_fill(
        &self,
        fill: Option<Fill<'_>>,
    ) -> Result<Option<FillSpec>, RenderError> {
        let read = self.env.fill(fill)?;
        let empty = matches!(fill, Some(Fill::None));
        Ok(read.filter(|spec| empty || !matches!(spec, FillSpec::None)))
    }
}

#[cfg(test)]
mod decks;
#[cfg(test)]
mod tests;
