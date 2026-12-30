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
//! - An `a:sp3d` takes the place of the style's bevel, also one that states none, and is drawn under a
//!   scene alone: the style's, or an `a:scene3d` beside it.

use std::borrow::Cow;

use typecore_color::{ResolvedColor, Rgb};
use typecore_model::chart::{ChartSeries, ChartType, ShapeLook};
use typecore_model::resolve::Fill;
use typecore_model::schema::a;

use super::common::axis::unstated_line_color;
use super::common::colors::{automatic_color, places_vary, point_color, varies_by_point};
use super::common::pt_px;
use super::context::Chart;
use super::paint::plain_line;
use super::style::{ShapeStyle, shape_style, top_bevel};
use crate::effects::spec::EffectsSpec;
use crate::error::RenderError;
use crate::spec::fill::Stop;
use crate::spec::line::Compound;
use crate::spec::{FillSpec, GradientSpec, OutlineSpec, PatternSpec};
use crate::three_d::spec::BevelSpec;

mod drawn;

pub(crate) use self::drawn::{Cast, Figure, Shape};

/// The width of a border that states none and has none from the chart's style, pt.
const UNSTATED_BORDER_PT: f64 = 0.75;

/// What a shape is drawn in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dress {
    pub fill: FillSpec,
    pub border: Option<OutlineSpec>,
    pub effects: Option<EffectsSpec>,
    /// The top bevel of a shape under a scene, one of no width where it has none; `None` for a shape
    /// under no scene, whose face takes no light.
    pub bevel: Option<BevelSpec>,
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
            whole: chart.dress(series, &series.look, series.color, series.automatic)?,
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

    /// What the shape of point `index` is drawn in.
    pub(crate) fn point(&self, index: u32) -> Result<Cow<'_, Dress>, RenderError> {
        let own = self.series.data_point(index);
        let color = point_color(self.chart, self.series, index);
        let stated = own.and_then(|point| point.look);
        if stated.is_none() && color == self.series.color {
            return Ok(Cow::Borrowed(&self.whole));
        }
        let look = stated.unwrap_or(self.series.look);
        let automatic = if places_vary(self.chart) {
            automatic_color(self.chart, index as usize, self.series.values.len())
        } else {
            self.series.automatic
        };
        let dress = self.chart.dress(self.series, &look, color, automatic)?;
        Ok(Cow::Owned(dress))
    }

    /// What the bar of point `index`, one below nought, is drawn in where `c:invertIfNegative` turns it: a
    /// gradient run from its last colour to its first, a pattern in its two colours changed about and a
    /// picture as it is, whether the shape states them or the style; any other fill white, or in the
    /// colour that takes the place of a stated solid one ([`ChartSeries::inverted`]). A white bar without
    /// a border is ruled in the text colour, 0.75 pt wide. A bar without a fill is left as it is, and so
    /// are the effects and the bevel of every bar.
    ///
    /// PowerPoint 16.114 for Mac (`testing/powerpoint-probes/chart-styles`, `parts-2`, `further`, `raised`
    /// and `unfilled`).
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
                    let line = unstated_line_color(self.chart);
                    dress
                        .border
                        .get_or_insert_with(|| plain_line(line, pt_px(UNSTATED_BORDER_PT)));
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
        series: &ChartSeries<'_>,
        look: &ShapeLook<'_>,
        color: ResolvedColor,
        automatic: ResolvedColor,
    ) -> Result<Dress, RenderError> {
        let style = if self.styles_shapes_of(series) {
            shape_style(self.data, automatic, &self.env.paints(), &self.env.schemes)?
        } else {
            ShapeStyle::default()
        };
        let own = match look.fill {
            Some(Fill::None) => Some(FillSpec::None),
            Some(Fill::Solid(_)) => Some(FillSpec::Solid(color)),
            fill => self.shaded(fill)?,
        };
        Ok(Dress {
            fill: own.or(style.fill).unwrap_or(FillSpec::Solid(color)),
            border: self.border(look.line, style.border)?,
            effects: match look.effects {
                Some(own) => self.env.effects(Some(own))?,
                None => style.effects,
            },
            bevel: match look.solid {
                Some(own) => (look.scene.is_some() || style.scene).then(|| top_bevel(own)),
                None => style.bevel,
            },
        })
    }

    /// `fill` where it stands for more than one colour: a gradient, a pattern, or a picture whose bytes
    /// the document holds.
    pub(crate) fn shaded(&self, fill: Option<Fill<'_>>) -> Result<Option<FillSpec>, RenderError> {
        let shades = fill.filter(|fill| {
            matches!(
                fill,
                Fill::Gradient(_) | Fill::Pattern(_) | Fill::Picture(_)
            )
        });
        let read = self.env.fill(shades)?;
        Ok(read.filter(|spec| !matches!(spec, FillSpec::None)))
    }

    /// The border `line` states, what it leaves out as `style` draws it.
    fn border(
        &self,
        line: Option<&a::LineProperties>,
        style: Option<OutlineSpec>,
    ) -> Result<Option<OutlineSpec>, RenderError> {
        let Some(stated) = self.env.outline(line)? else {
            return Ok(style);
        };
        if stated.no_fill {
            return Ok(None);
        }
        let mut border = match (stated.fill, style) {
            (Some(fill), Some(style)) => OutlineSpec { fill, ..style },
            (Some(fill), None) => OutlineSpec {
                fill,
                ..plain_line(
                    ResolvedColor::opaque(Rgb::new(0, 0, 0)),
                    pt_px(UNSTATED_BORDER_PT),
                )
            },
            (None, Some(style)) => style,
            (None, None) => return Ok(None),
        };
        if stated.width_stated {
            border.width = stated.width;
        }
        if stated.dash_stated || stated.custom_dash.is_some() {
            border.dash = stated.dash;
            border.custom_dash = stated.custom_dash;
        }
        border.cap = stated.cap.or(border.cap);
        if stated.join.is_some() {
            border.join = stated.join;
            border.miter_limit = stated.miter_limit;
        }
        if stated.compound != Compound::Single {
            border.compound = stated.compound;
        }
        border.inset |= stated.inset;
        Ok(Some(border))
    }

    /// Whether the chart's style draws the shapes of `series` in more than their colour.
    fn styles_shapes_of(&self, series: &ChartSeries<'_>) -> bool {
        let kind = series.sub_chart_type.unwrap_or(self.chart_type);
        kind == ChartType::Bar && !self.three_d && !self.env.monochrome
    }
}

#[cfg(test)]
mod decks;
#[cfg(test)]
mod tests;
