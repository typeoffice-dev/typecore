//! The colours a chart's points, slices and lines take, and what a series' own `c:spPr`
//! states of its line, fill and effects.

use std::borrow::Cow;
use std::f64::consts::PI;

use typecore_color::{ResolvedColor, Rgb, styled_chart_color};
use typecore_model::chart::{ChartData, ChartSeries, ChartType};
use typecore_model::resolve::Fill;
use typecore_model::schema::a;

use super::axis::theme_line_pt;
use super::pt_px;
use crate::chart::context::Chart;
use crate::chart::paint::{line_or, plain_line};
use crate::chart::text::LABEL_CHARACTERS;
use crate::error::RenderError;
use crate::spec::OutlineSpec;
use crate::spec::{FillSpec, PictureSpec};
use crate::spec::{line::Cap, line::DashStyle, line::Join, line::LineFill};

impl Chart<'_, '_> {
    /// The colour a series' `a:ln` states in a solid fill; `None` for no line, a line of
    /// no fill or a fill of another kind.
    pub(crate) fn line_color(
        &self,
        series: &ChartSeries<'_>,
    ) -> Result<Option<ResolvedColor>, RenderError> {
        Ok(self
            .env
            .drawn_outline(series.look.line)?
            .and_then(|o| o.solid()))
    }

    /// The pattern a series' `a:ln` fills its line with, where it states `a:pattFill`.
    ///
    /// PowerPoint 16.114 for Mac drew a line series' `a:pattFill` line and a column series'
    /// `a:pattFill` border in the pattern's two colours, tiled as a shape's outline is
    /// (`testing/powerpoint-probes/chart-3d`, `patterns`).
    pub(crate) fn line_pattern(
        &self,
        series: &ChartSeries<'_>,
    ) -> Result<Option<LineFill>, RenderError> {
        Ok(self
            .env
            .drawn_outline(series.look.line)?
            .and_then(|o| o.fill)
            .filter(|f| matches!(f, LineFill::Pattern(_))))
    }

    /// `a:ln @w` of a series, px; `None` where its line states no width.
    pub(crate) fn line_width(&self, series: &ChartSeries<'_>) -> Option<f64> {
        series
            .look
            .line
            .and_then(|ln| ln.w)
            .filter(|w| w.0 >= 0)
            .map(|w| crate::units::px(w.0))
    }

    /// Whether a series' `a:ln` holds `a:noFill`, which hides its line. An `a:ln` stating
    /// no fill at all leaves the line to the chart's automatic colour.
    pub(crate) fn line_hidden(&self, series: &ChartSeries<'_>) -> bool {
        series
            .look
            .line
            .is_some_and(|ln| matches!(ln.choice, Some(a::LinePropertiesChoiceChoice::NoFill(_))))
    }

    /// The dash a series' `a:ln` states; `None` where it states no `a:prstDash`.
    pub(crate) fn line_dash(
        &self,
        series: &ChartSeries<'_>,
    ) -> Result<Option<DashStyle>, RenderError> {
        Ok(self
            .env
            .outline(series.look.line)?
            .filter(|o| o.dash_stated)
            .map(|o| o.dash))
    }

    /// The cap a series' `a:ln` states.
    pub(crate) fn line_cap(&self, series: &ChartSeries<'_>) -> Result<Option<Cap>, RenderError> {
        Ok(self.env.outline(series.look.line)?.and_then(|o| o.cap))
    }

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

    /// The gradient or the pattern point `index` of `series` is filled with, which its own
    /// `c:spPr` states, or its series' where its own states no fill; `None` where the fill that
    /// counts is another one.
    pub(crate) fn shaded_fill(
        &self,
        series: &ChartSeries<'_>,
        index: u32,
    ) -> Result<Option<FillSpec>, RenderError> {
        let own = series.data_points.iter().find(|p| p.idx == index);
        self.shaded(own.and_then(|p| p.look.fill).or(series.look.fill))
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

    /// The picture a series' `c:spPr` fills with, read through the chart part's
    /// relationships; `None` where its bytes are not in the document.
    pub(crate) fn picture_fill(
        &self,
        series: &ChartSeries<'_>,
    ) -> Result<Option<Box<PictureSpec>>, RenderError> {
        match series.look.fill {
            Some(f @ Fill::Picture(_)) => match self.env.fill(Some(f))? {
                Some(FillSpec::Picture(p)) => Ok(Some(p)),
                _ => Ok(None),
            },
            _ => Ok(None),
        }
    }

    /// The colour a series' line is drawn in: the one its `a:ln` states, else the series
    /// colour (a single-series chart whose `c:spPr` held only `a:ln` in 123456 drew the
    /// whole line in 123456 while each marker took its own accent).
    pub(crate) fn series_line_color(
        &self,
        series: &ChartSeries<'_>,
    ) -> Result<ResolvedColor, RenderError> {
        Ok(self.line_color(series)?.unwrap_or(series.color))
    }

    /// Whether a series' line is drawn a segment at a time, each segment in the colour of
    /// the point it ends at: when its points vary ([`varies_by_point`]) and no `a:ln`
    /// states a colour.
    pub(crate) fn line_segments_vary(&self, series: &ChartSeries<'_>) -> Result<bool, RenderError> {
        Ok(self.line_color(series)?.is_none() && varies_by_point(self.data, series))
    }

    /// The border a filled point (a bar, a slice, a bubble) is drawn with: its `c:dPt`'s
    /// own `a:ln`, else the series' `c:spPr/a:ln` in its colour, width, dash and cap.
    /// `None` where neither states a line, or the series' line is `a:noFill`; such a point
    /// has no border (PowerPoint for Mac 16.113 on `chart-look.pptx` slides 21 to 24:
    /// slices in 3 pt black, columns in a 2 pt dash, bubbles in 2 pt black and an unfilled
    /// column in a 1.5 pt red border).
    pub(crate) fn point_border(
        &self,
        series: &ChartSeries<'_>,
        index: u32,
    ) -> Result<Option<OutlineSpec>, RenderError> {
        let own = series.data_point(index);
        if let Some(own) = own.and_then(|p| p.look.line)
            && let Some(outline) = self.env.drawn_outline(Some(own))?
        {
            return Ok(line_or(
                Some(&outline),
                ResolvedColor::opaque(Rgb::new(0, 0, 0)),
                1.0,
            )
            .filter(|_| outline.fill.is_some()));
        }
        if self.line_hidden(series) {
            return Ok(None);
        }
        let pattern = self.line_pattern(series)?;
        let Some(color) = self
            .line_color(series)?
            .or_else(|| pattern.as_ref().map(|_| series.color))
        else {
            return Ok(None);
        };
        // An `a:ln` that states no width is 0.75 pt, the schema's default line.
        let width = self.line_width(series).unwrap_or(1.0);
        let mut line = plain_line(color, if width > 0.0 { width } else { 1.0 });
        if let Some(pattern) = pattern {
            line.fill = pattern;
        }
        line.dash = self.line_dash(series)?.unwrap_or_default();
        line.cap = self.line_cap(series)?;
        Ok(Some(line))
    }

    /// The line of a series drawn `px` wide in `color`: its `a:prstDash` and its `@cap`, and
    /// round joins. A series that states no cap is drawn with round ends, not the schema's
    /// square ones: PowerPoint for Mac 16.113 drew `chart-look.pptx` slide 15's unstated
    /// `sysDot` as round dots, exactly as slide 16's `cap rnd`, and slide 17's `cap flat`
    /// as square-ended ones.
    pub(crate) fn series_stroke(
        &self,
        series: &ChartSeries<'_>,
        color: &ResolvedColor,
        px: f64,
    ) -> Result<OutlineSpec, RenderError> {
        let mut line = plain_line(*color, px);
        if let Some(pattern) = self.line_pattern(series)? {
            line.fill = pattern;
        }
        line.dash = self.line_dash(series)?.unwrap_or_default();
        line.cap = Some(self.line_cap(series)?.unwrap_or(Cap::Round));
        line.join = Some(Join::Round);
        Ok(line)
    }

    /// The width a series' line is drawn at, px: what `a:ln @w` states, else
    /// [`series_line_factor`] times the theme's first line style.
    ///
    /// Measured in PowerPoint for Mac 16.113 on line and scatter series: `w` of 1, 3 and
    /// 6 pt came out 1.33, 4 and 8 px, and a series with no `c:spPr`, or with an `a:ln`
    /// stating no width, came out three times the first line style with no style, five
    /// times under style 9 and seven times under 26.
    pub(crate) fn series_line_px(&self, series: &ChartSeries<'_>) -> f64 {
        self.line_width(series)
            .unwrap_or_else(|| pt_px(theme_line_pt(self) * series_line_factor(self.style)))
    }
}

/// How many times the theme's first line style a built-in chart style draws a series line
/// stating no width: 3 under no style and rows 1 and 2 but 9 to 16, 5 under 9 to 24 and 33
/// to 48, 7 under 25 to 32 (a factor, not a width: under a 2 pt first style, styles 2, 9,
/// 17 and 33 drew 6, 10, 10 and 10 pt).
pub(crate) fn series_line_factor(style: Option<u32>) -> f64 {
    match style {
        Some(9..=24 | 33..=48) => 5.0,
        Some(25..=32) => 7.0,
        _ => 3.0,
    }
}

/// Whether the points of `series` each take their own palette colour.
///
/// PowerPoint varies the points of a chart only when all three hold: `c:varyColors` is on,
/// which it is when the element is left out; the chart has one series; and that series
/// states no fill of its own, since a stated fill paints every point.
pub(crate) fn varies_by_point(chart: &ChartData<'_>, series: &ChartSeries<'_>) -> bool {
    chart.series.len() == 1 && varies_slices(chart, series)
}

/// [`varies_by_point`] for the slices of a pie or a doughnut, which vary whatever the
/// series count: every ring of a doughnut takes the same colour per category.
pub(crate) fn varies_slices(chart: &ChartData<'_>, series: &ChartSeries<'_>) -> bool {
    chart.vary_colors.unwrap_or(true) && !series.color_stated
}

/// A data point's colour: its `c:dPt` override, else its own palette colour where the
/// points vary, else the series colour.
pub(crate) fn point_color(
    chart: &ChartData<'_>,
    series: &ChartSeries<'_>,
    idx: u32,
) -> ResolvedColor {
    if let Some(color) = series.data_point(idx).and_then(|dp| dp.color) {
        return color;
    }
    if varies_by_point(chart, series) {
        return automatic_color(chart, idx as usize, series.values.len());
    }
    series.color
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
        Some(series) => slice_color(chart, series, index),
        None => automatic_color(chart, index, chart.categories.len()),
    }
}

/// The colour of slice `index` of a pie or of the ring `series` of a doughnut: its point's own,
/// else the rotating palette where the slices vary, the same in every ring, else the series
/// colour.
pub(crate) fn slice_color(
    chart: &ChartData<'_>,
    series: &ChartSeries<'_>,
    index: usize,
) -> ResolvedColor {
    if let Some(color) = series.data_point(index as u32).and_then(|p| p.color) {
        return color;
    }
    // A slice takes its own colour under the same rule as a bar: off with
    // `c:varyColors val="0"`, and off when the series states a fill, which PowerPoint
    // paints the whole pie in.
    if !varies_slices(chart, series) {
        return series.color;
    }
    automatic_color(chart, index, series.values.len())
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

/// Whether the legend lists the chart's points rather than its series: exactly when the
/// points take their own colours.
pub(crate) fn legend_lists_points(chart: &ChartData<'_>) -> bool {
    let Some(series) = chart.series.first() else {
        return false;
    };
    if matches!(
        chart.chart_type,
        ChartType::Pie | ChartType::Doughnut | ChartType::OfPie
    ) {
        varies_slices(chart, series)
    } else {
        varies_by_point(chart, series)
    }
}

/// The angle the first pie or doughnut slice starts at, in radians: `c:firstSliceAng`
/// counts degrees clockwise from twelve o'clock.
pub(crate) fn first_slice_angle(chart: &ChartData<'_>) -> f64 {
    let degrees = f64::from(chart.first_slice_angle.unwrap_or(0) % 360);
    -PI / 2.0 + degrees * PI / 180.0
}

/// The name a series carries in a legend, a data label or a data table.
pub(crate) fn series_label(series: &ChartSeries<'_>, index: usize) -> String {
    series
        .name
        .clone()
        .unwrap_or_else(|| format!("Series {}", index + 1))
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
