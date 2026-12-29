//! The colours a chart's points, slices and lines take, and what a series' own `c:spPr`
//! states of its fill.

use std::borrow::Cow;
use std::f64::consts::PI;

use typecore_color::{ResolvedColor, Rgb, styled_chart_color};
use typecore_model::chart::{ChartData, ChartSeries, ChartType, RadarStyle, ShapeLook};
use typecore_model::resolve::Fill;
use typecore_model::schema::a;

use crate::chart::context::Chart;
use crate::chart::text::LABEL_CHARACTERS;
use crate::error::RenderError;
use crate::spec::{FillSpec, PictureSpec};
use crate::ui_language::filled;

impl Chart<'_, '_> {
    /// `fill` where it is a gradient or a pattern, which stand for more than one colour.
    fn shaded(&self, fill: Option<Fill<'_>>) -> Result<Option<FillSpec>, RenderError> {
        self.env
            .fill(fill.filter(|f| matches!(f, Fill::Gradient(_) | Fill::Pattern(_))))
    }

    /// What `series` fills one shape for all its points with (an area, a legend's key): its
    /// gradient or its pattern, else `color`.
    pub(crate) fn series_fill(
        &self,
        series: &ChartSeries<'_>,
        color: ResolvedColor,
    ) -> Result<FillSpec, RenderError> {
        Ok(self
            .shaded(series.look.fill)?
            .unwrap_or(FillSpec::Solid(color)))
    }

    /// The gradient or the pattern point `index` of `series` is filled with
    /// ([`ChartSeries::point_look`]); `None` where it is filled in one colour.
    pub(crate) fn shaded_fill(
        &self,
        series: &ChartSeries<'_>,
        index: u32,
    ) -> Result<Option<FillSpec>, RenderError> {
        self.shaded(series.point_look(index).fill)
    }

    /// What point `index` of `series` is filled with: its gradient or its pattern
    /// ([`Self::shaded_fill`]), else `color`.
    pub(crate) fn point_fill(
        &self,
        series: &ChartSeries<'_>,
        index: u32,
        color: ResolvedColor,
    ) -> Result<FillSpec, RenderError> {
        Ok(self
            .shaded_fill(series, index)?
            .unwrap_or(FillSpec::Solid(color)))
    }

    /// The picture the `c:spPr` of a series or of a point fills with, read through the chart
    /// part's relationships; `None` where its bytes are not in the document.
    pub(crate) fn picture_fill(
        &self,
        look: &ShapeLook<'_>,
    ) -> Result<Option<Box<PictureSpec>>, RenderError> {
        match look.fill {
            Some(f @ Fill::Picture(_)) => match self.env.fill(Some(f))? {
                Some(FillSpec::Picture(p)) => Ok(Some(p)),
                _ => Ok(None),
            },
            _ => Ok(None),
        }
    }
}

/// Whether the points of `series` each take their own palette colour: those of a chart whose places
/// vary ([`places_vary`]), unless the series states a fill, which paints every point but one with a
/// `c:spPr` of its own ([`point_color`]).
pub(crate) fn varies_by_point(chart: &ChartData<'_>, series: &ChartSeries<'_>) -> bool {
    places_vary(chart) && !series.color_stated
}

/// Whether the automatic colour of a point of `chart` is that of its place.
///
/// PowerPoint varies the points of a chart where `c:varyColors` is on, which it is when the element
/// is left out, and the chart has one series; the slices of a doughnut whatever number it has, every
/// ring in the same colour per category. A stock chart has no `c:varyColors`.
pub(crate) fn places_vary(chart: &ChartData<'_>) -> bool {
    let apart = match chart.chart_type {
        ChartType::Pie | ChartType::Doughnut | ChartType::OfPie => true,
        ChartType::Stock => false,
        _ => chart.series.len() == 1,
    };
    apart && chart.vary_colors.unwrap_or(true)
}

/// The colour of point `index` of `series`: the one its own `c:spPr` fills it in, the series' where it
/// has none and the series states one, else the automatic one, that of its place where the places
/// vary and of its series where they do not.
///
/// PowerPoint 16.114 for Mac filled a column and a slice whose `c:spPr` stated a line alone, or
/// nothing at all, in a series filled in another colour in the second accent, the one of its place,
/// where `c:varyColors` was on, and in the first, its series', where it was off
/// (`testing/powerpoint-probes/side-legend`).
pub(crate) fn point_color(
    chart: &ChartData<'_>,
    series: &ChartSeries<'_>,
    index: u32,
) -> ResolvedColor {
    let own = series.data_point(index);
    if let Some(color) = own.and_then(|point| point.color) {
        return color;
    }
    let apart = own.is_some_and(|point| point.look.is_some());
    if series.color_stated && !apart {
        series.color
    } else if places_vary(chart) {
        automatic_color(chart, index as usize, series.values.len())
    } else if apart {
        series.automatic
    } else {
        series.color
    }
}

/// The explosion of one slice: its point's own, else the series'.
pub(crate) fn point_explosion(series: &ChartSeries<'_>, idx: u32) -> f64 {
    series
        .data_point(idx)
        .and_then(|dp| dp.explosion)
        .or(series.explosion)
        .unwrap_or(0.0)
}

/// The colour of slice `index` of the pie or of-pie chart `chart`, which draws its first series.
pub(crate) fn pie_slice_color(index: usize, chart: &ChartData<'_>) -> ResolvedColor {
    match chart.series.first() {
        Some(series) => point_color(chart, series, index as u32),
        None => automatic_color(chart, index, chart.categories.len()),
    }
}

/// The automatic colour of entry `index` out of `count` under the chart's style, from the
/// accents and the text colour of the theme the chart was read under. `count` is the
/// number of points that vary, which decides how far each entry is shaded or tinted.
pub(crate) fn automatic_color(chart: &ChartData<'_>, index: usize, count: usize) -> ResolvedColor {
    ResolvedColor::opaque(styled_chart_color(
        &chart.theme_accents,
        chart.theme_text_color.unwrap_or(Rgb::new(0, 0, 0)),
        chart.style,
        index,
        count,
    ))
}

/// Whether the legend lists the points of the chart rather than its series.
///
/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/side-legend`, whatever fill, line and marker
/// the series states:
///
/// - always for a pie, also one of a pie or in depth, and never for an area or a filled radar;
/// - for a doughnut of several rings where `c:varyColors` is on, and never for another chart of
///   several series, a combined one among them;
/// - for a chart of one series where a `c:dPt` of it has a `c:spPr` or a `c:marker`, whatever they
///   state and whichever point it names, else where `c:varyColors` is on and the series has no
///   trendline: with one, the legend lists the series and the trendline while the points still vary.
pub(crate) fn legend_lists_points(chart: &ChartData<'_>) -> bool {
    let varies = chart.vary_colors.unwrap_or(true);
    let [first, others @ ..] = &chart.series[..] else {
        return false;
    };
    match chart.chart_type {
        _ if chart.is_combo => false,
        ChartType::Pie | ChartType::OfPie => true,
        ChartType::Doughnut if !others.is_empty() => varies,
        ChartType::Area | ChartType::Surface | ChartType::Stock => false,
        ChartType::Radar if chart.radar_style == Some(RadarStyle::Filled) => false,
        ChartType::Bar
        | ChartType::Line
        | ChartType::Doughnut
        | ChartType::Scatter
        | ChartType::Bubble
        | ChartType::Radar => {
            let formatted = first.data_points.iter().any(|point| point.formatted);
            others.is_empty() && (formatted || varies && first.trendlines.is_empty())
        }
    }
}

/// The angle the first pie or doughnut slice starts at, in radians: `c:firstSliceAng`
/// counts degrees clockwise from twelve o'clock.
pub(crate) fn first_slice_angle(chart: &ChartData<'_>) -> f64 {
    let degrees = f64::from(chart.first_slice_angle.unwrap_or(0) % 360);
    -PI / 2.0 + degrees * PI / 180.0
}

/// The name a series carries in a legend or a data table: its own, or the one PowerPoint gives a
/// series that states none, in the chart's own language ([`Chart::own_language`]).
pub(crate) fn series_label(
    chart: &Chart<'_, '_>,
    series: &ChartSeries<'_>,
    index: usize,
) -> String {
    series.name.clone().unwrap_or_else(|| {
        let number = (index + 1).to_string();
        filled(chart.own_language(), "chart-series", &[("number", &number)])
    })
}

/// A `c:rich` body flattened to the text it holds, its paragraphs joined with a space.
pub(crate) fn text_body_text(body: &a::TextBody) -> String {
    text_body_text_with(body, |_| None)
}

/// [`text_body_text`] with each field's text given by `fill` where it gives one, else the
/// text the field stores; up to [`LABEL_CHARACTERS`], a run and a field each counted as one.
pub(crate) fn text_body_text_with(
    body: &a::TextBody,
    fill: impl Fn(&a::TextField) -> Option<String>,
) -> String {
    let mut text = String::new();
    let mut left = LABEL_CHARACTERS;
    for p in &body.p {
        let mut begun = false;
        for choice in &p.choice {
            let part = match choice {
                a::TextParagraphChoiceChoice::R(r) => r.t.as_deref().map(Cow::Borrowed),
                a::TextParagraphChoiceChoice::Fld(f) => fill(f)
                    .map(Cow::Owned)
                    .or_else(|| f.t.as_deref().map(Cow::Borrowed)),
                _ => None,
            };
            if left == 0 {
                return text;
            }
            left -= 1;
            let Some(part) = part.filter(|part| !part.is_empty()) else {
                continue;
            };
            if !begun && !text.is_empty() {
                text.push(' ');
            }
            begun = true;
            let end = part.char_indices().nth(left).map(|(end, _)| end);
            text.push_str(&part[..end.unwrap_or(part.len())]);
            left = match end {
                Some(_) => 0,
                None => left - part.chars().count(),
            };
        }
    }
    text
}
