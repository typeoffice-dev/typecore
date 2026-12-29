//! The room an axis's titles, labels, levels and display-unit label take, measured before
//! the plot is drawn.

use typecore_draw::Item;
use typecore_model::chart::{
    AxisGroup, ChartAxis, ChartSeries, ChartType, LabelPosition, LayoutMode, TickLabelPosition,
};
use typecore_text::chart::TextLook;
use typecore_text::drawn::label::Anchor;

use crate::chart::cartesian::points::points_between_categories;
use crate::chart::cartesian::scatter::scatter_scales;
use crate::chart::combo::pair_scale;
use crate::chart::common::axis::axis_text;
use crate::chart::common::labels::resolve_series_data_labels;
use crate::chart::common::values::{axis_code, value_text};
use crate::chart::common::{pt_px, unit_divisor};
use crate::chart::context::Chart;
use crate::chart::layout_metrics::{TITLE_PAD_X, TITLE_PAD_Y};
use crate::chart::scale::{Rect, axis_is_deleted, tick_label_position};
use crate::chart::text::{UnitLabel, measured};
use crate::error::RenderError;

/// What a horizontal bar chart's level rows take beyond their steps.
pub(crate) const LEVEL_SIDE_GAP: f64 = 2.9;
/// Between the label rows of a multi-level axis beyond a line of text.
const LEVEL_STEP_PADDING: f64 = 9.4595;
/// What a flattened level's line is short of a line of text.
pub(super) const FLATTENED_LINE_TRIM: f64 = 1.0;
/// What a second category axis's distance holds beyond one level step.
const SECOND_AXIS_ROOM: f64 = 1.0;
/// What the outer levels' rows take from the plot, short of their steps: the plot's foot
/// rose 24.736 px for a second level and 50.471 px for a third, where the rows stood
/// 25.7355 px apart.
pub(crate) const LEVEL_ROOM_TRIM: f64 = 1.0;

/// The share of its square a pie or doughnut keeps for its labels' room.
const ROUND_LABEL_SCALE: f64 = 13.0 / 15.0;
/// The share of its width a 3D pie keeps where [`ROUND_LABEL_SCALE`] is the share of its height:
/// 545.28 of 626 pt, and 514.8 of 591 beside a legend (`testing/powerpoint-probes/chart-3d`,
/// `pie-labels`, slides 5 and 18).
pub(super) const SOLID_LABEL_SCALE: f64 = 0.871;

/// Whether a manual layout's mode is `factor`, which is the schema's default.
pub(crate) fn is_factor(mode: Option<LayoutMode>) -> bool {
    mode != Some(LayoutMode::Edge)
}

/// Whether an axis draws tick labels.
pub(crate) fn labels_drawn(axis: Option<&ChartAxis<'_>>) -> bool {
    axis.is_some()
        && !axis_is_deleted(axis)
        && tick_label_position(axis) != Some(TickLabelPosition::None)
}

impl Chart<'_, '_> {
    /// The tick labels an axis draws, estimated before its scale is built: the categories
    /// for a category axis, else the data's extremes.
    pub(crate) fn label_texts(&self, axis: &ChartAxis<'_>, is_value: bool) -> Vec<String> {
        self.label_texts_of(axis, is_value, &|_| true)
    }

    /// [`Chart::label_texts`] over the series `feeds` accepts, which for a value axis are
    /// the series plotted against it.
    pub(crate) fn label_texts_of(
        &self,
        axis: &ChartAxis<'_>,
        is_value: bool,
        feeds: &dyn Fn(&ChartSeries<'_>) -> bool,
    ) -> Vec<String> {
        let format = axis_code(self, Some(axis));
        if !is_value {
            return self.categories.clone();
        }
        let values = || {
            self.series
                .iter()
                .filter(|s| feeds(s))
                .flat_map(|s| s.values.iter().copied())
        };
        let max = axis.max.unwrap_or_else(|| values().fold(0.0, f64::max));
        let min = axis.min.unwrap_or_else(|| values().fold(0.0, f64::min));
        // The top tick sits above the data: one more digit's room is what a rounded-up
        // maximum usually needs.
        let top = if max > 0.0 {
            let step = libm::pow(10f64, libm::log10(max).floor());
            (max / step).ceil() * step
        } else {
            max
        };
        // `c:dispUnits` divides what the labels say.
        let divisor = unit_divisor(Some(axis));
        vec![
            value_text(top / divisor, format),
            value_text(min / divisor, format),
        ]
    }

    /// [`Chart::label_extent`], reading a value axis off
    /// the scale the plot will draw over `length` px rather than estimating it, since a
    /// scale stepping by 0.5 draws labels wider than its rounded top (`chart-layout.pptx`
    /// slide 1: `4.5` beside a top of `5`).
    pub(crate) fn side_label_extent(
        &self,
        axis: &ChartAxis<'_>,
        is_value: bool,
        length: f64,
        horizontal: bool,
    ) -> Result<(f64, f64), RenderError> {
        let texts = if is_value {
            self.value_scale_texts(axis, length, horizontal)?
        } else {
            None
        };
        match texts {
            Some(texts) => self.label_extent_of(axis, &texts),
            None => self.label_extent(axis, is_value),
        }
    }

    /// The labels of `axis`, one of the chart's value axes `length` px long, at its two ends on the page:
    /// at the left and the right of a `horizontal` one, else at the foot and the top.
    pub(crate) fn end_value_labels(
        &self,
        axis: &ChartAxis<'_>,
        length: f64,
        horizontal: bool,
    ) -> Result<[String; 2], RenderError> {
        let mut texts = match self.value_scale_texts(axis, length, horizontal)? {
            Some(texts) => texts,
            // The estimate names the greatest value first.
            None => self.label_texts(axis, true).into_iter().rev().collect(),
        };
        let last = texts.pop().unwrap_or_default();
        let first = texts.into_iter().next().unwrap_or_else(|| last.clone());
        Ok(if axis.reverse_order == Some(true) {
            [last, first]
        } else {
            [first, last]
        })
    }

    /// How far the labels at the two ends of `axis`, a value axis along the plot's foot or top and
    /// `length` px long, reach past the plot's left and its right.
    pub(crate) fn end_value_reach(
        &self,
        axis: &ChartAxis<'_>,
        length: f64,
    ) -> Result<(f64, f64), RenderError> {
        let [first, last] = self.end_value_labels(axis, length, true)?;
        let text = axis_text(self, Some(axis))?;
        let reach = |label: &str| -> Result<(f64, f64), RenderError> {
            Ok(text.value_reach_along(self.body_width(axis.text_properties, label)?))
        };
        Ok((reach(&first)?.0, reach(&last)?.1))
    }

    /// The labels of the scale of `axis`, one of the chart's value axes over a plot of categories or of a
    /// scatter chart, `length` px long.
    pub(crate) fn value_scale_texts(
        &self,
        axis: &ChartAxis<'_>,
        length: f64,
        horizontal: bool,
    ) -> Result<Option<Vec<String>>, RenderError> {
        let is = |held: Option<&ChartAxis<'_>>| held.is_some_and(|held| std::ptr::eq(held, axis));
        let up = is(self.value_axis.as_ref());
        let pair = if up {
            AxisGroup::Primary
        } else if is(self.secondary_value_axis.as_ref()) {
            AxisGroup::Secondary
        } else if self.chart_type == ChartType::Scatter
            && !self.is_combo
            && is(self.category_axis.as_ref())
        {
            AxisGroup::Primary
        } else {
            return Ok(None);
        };
        let scale = match self.chart_type {
            ChartType::Bubble => None,
            ChartType::Scatter if !self.is_combo => {
                let (across, along_up) = scatter_scales(self, length, length)?;
                Some(if up { along_up } else { across }).filter(|scale| !scale.is_degenerate())
            }
            _ => pair_scale(self, pair, length, horizontal)?,
        };
        let Some(scale) = scale else {
            return Ok(None);
        };
        let format = axis_code(self, Some(axis));
        let divisor = unit_divisor(Some(axis));
        Ok(Some(
            scale
                .ticks
                .iter()
                .map(|t| value_text(t / divisor, format))
                .collect(),
        ))
    }

    /// The widest label and the label height of an axis that draws labels.
    pub(crate) fn label_extent(
        &self,
        axis: &ChartAxis<'_>,
        is_value: bool,
    ) -> Result<(f64, f64), RenderError> {
        self.label_extent_of(axis, &self.label_texts(axis, is_value))
    }

    /// The widest of `texts` and the label height, drawn in `axis`'s text.
    pub(crate) fn label_extent_of(
        &self,
        axis: &ChartAxis<'_>,
        texts: &[String],
    ) -> Result<(f64, f64), RenderError> {
        let props = axis.text_properties;
        let mut widest = 0.0_f64;
        for t in texts {
            widest = widest.max(self.body_width(props, t)?);
        }
        Ok((widest, self.body_line_height(props)))
    }

    /// The distance between the label rows of a multi-level category axis: a line of its
    /// label text and 9.46 px (25.7355 px under 10 pt Calibri, `chart-combo.pptx` slides 11
    /// and 12: the rows' lines stood 25.736 and 25.735 px apart, the lowest 6.667 px above
    /// the frame's foot).
    pub(crate) fn level_step(&self, axis: &ChartAxis<'_>) -> f64 {
        self.body_line_height(axis.text_properties) + LEVEL_STEP_PADDING
    }

    /// The distance from a chart's category axis to the second pair's, when that is drawn
    /// too: a level row's step and a pixel more (`chart-combo.pptx` slide 3: 26.736 px).
    pub(crate) fn second_axis_step(&self, axis: &ChartAxis<'_>) -> f64 {
        self.level_step(axis) + SECOND_AXIS_ROOM
    }

    /// How far the first and the last category labels reach past the plot's left and right
    /// edges, as `(left, right)`: half of each where the categories sit on the ticks
    /// ([`points_between_categories`]), since the end labels are centred on the plot's
    /// edges, and nothing otherwise.
    ///
    /// Measured in PowerPoint 16.113 for Mac on column, line and area charts of four
    /// categories in a 864 pt frame: under `midCat` the plot ended half the last label in
    /// from where it ended under `between` (5.2 pt for `C3`, 29.5 pt for `Last label here`,
    /// 1.15 pt for `i`, 9.6 pt for `C3` at 18 pt), and a first label wider than the value
    /// axis's band moved the plot's left edge to half of it in from the inset (30 pt for
    /// `First label here`). A deleted category axis, and a horizontal bar chart's categories
    /// up the side, moved nothing.
    pub(crate) fn end_label_halves(&self, axis: &ChartAxis<'_>) -> Result<(f64, f64), RenderError> {
        if points_between_categories(self)
            || matches!(self.chart_type, ChartType::Scatter | ChartType::Bubble)
        {
            return Ok((0.0, 0.0));
        }
        let props = axis.text_properties;
        let half = |text: Option<&String>| -> Result<f64, RenderError> {
            Ok(match text {
                Some(t) => self.body_width(props, t)? / 2.0,
                None => 0.0,
            })
        };
        let (first, last) = (
            half(self.categories.first())?,
            half(self.categories.last())?,
        );
        // A category axis running `maxMin` puts its first category on the right.
        Ok(if axis.reverse_order == Some(true) {
            (last, first)
        } else {
            (first, last)
        })
    }

    /// The share of its square a pie or doughnut keeps for its labels' room: 13/15 where
    /// they may stand outside the pie (`outEnd`, which is also where `bestFit`, the position
    /// a label that states none takes, puts them) or sit in a ring's width, 1 where they
    /// stand inside a pie. A pie of 260 px stood in the 300 px square a pie with labels at
    /// `ctr` or `inEnd` took (`chart-text.pptx` slides 10, 12 and 13), a doughnut of 83 px
    /// in 98 under the quarterly-results charts, whose labels were values and categories. A
    /// manual plot layout, and a doughnut with a label dragged by hand, keep their square.
    pub(crate) fn round_label_scale(&self) -> f64 {
        let round = matches!(self.chart_type, ChartType::Pie | ChartType::Doughnut);
        if !round || self.is_combo || self.plot_area_layout.is_some() {
            return 1.0;
        }
        let Some(series) = self.series.first() else {
            return 1.0;
        };
        let Some(labels) = resolve_series_data_labels(self, series) else {
            return 1.0;
        };
        let shown = [
            labels.show_value,
            labels.show_category_name,
            labels.show_series_name,
            labels.show_percent,
        ]
        .into_iter()
        .any(|flag| flag == Some(true));
        let outside = labels
            .position
            .is_none_or(|p| matches!(p, LabelPosition::OutEnd | LabelPosition::BestFit));
        let dragged = labels.per_point.iter().any(|l| l.layout.is_some());
        let doughnut = self.chart_type == ChartType::Doughnut;
        if shown && ((doughnut && !dragged) || (!doughnut && outside)) {
            ROUND_LABEL_SCALE
        } else {
            1.0
        }
    }

    /// A unit label's line box as drawn, `(width, height)`: turned, its line runs up the
    /// page.
    pub(crate) fn unit_label_extent(&self, label: &UnitLabel) -> (f64, f64) {
        let along = self.measure(&label.look, &label.text);
        let across = label.size() * self.line_ratio(&label.look);
        if label.turn == 0.0 {
            (along, across)
        } else {
            (across, along)
        }
    }

    /// The share of its size one line of `look` takes, and of that the share above the
    /// baseline: the measurer's line height and ascender ratios.
    fn line_ratio(&self, look: &TextLook) -> f64 {
        let m = measured(look);
        self.measurer()
            .get_line_height_ratio(m.face.as_deref(), m.ea_face.as_deref())
    }

    /// How far below its top a line of `look` stands its baseline, px.
    pub(crate) fn look_ascent(&self, look: &TextLook) -> f64 {
        let m = measured(look);
        pt_px(look.size_pt)
            * self
                .measurer()
                .get_ascender_ratio(m.face.as_deref(), m.ea_face.as_deref())
    }

    /// The text of a unit label in its line box: its baseline an ascent in from the edge its
    /// glyphs' tops face.
    pub(crate) fn unit_label_items(
        &self,
        label: &UnitLabel,
        line: Rect,
    ) -> Result<Vec<Item>, RenderError> {
        let ascent = self.look_ascent(&label.look);
        let (fill, outline) = &label.frame;
        let mut out: Vec<Item> = self
            .env
            .stated_rect(
                fill.as_ref(),
                outline.as_ref(),
                padded(line, label.turn),
                0.0,
            )?
            .into_iter()
            .collect();
        out.extend(self.unit_label_text(label, line, ascent)?);
        Ok(out)
    }

    fn unit_label_text(
        &self,
        label: &UnitLabel,
        line: Rect,
        ascent: f64,
    ) -> Result<Vec<Item>, RenderError> {
        if label.turn == 0.0 {
            return self.label(
                &label.look,
                &label.text,
                (line.x, line.y + ascent),
                Anchor::Start,
                None,
            );
        }
        // Turned upward the text ends at the box's top; turned downward it starts there,
        // its tops facing right.
        let (x, anchor) = if label.turn < 0.0 {
            (line.x + ascent, Anchor::End)
        } else {
            (line.x + line.w - ascent, Anchor::Start)
        };
        self.label(
            &label.look,
            &label.text,
            (x, line.y),
            anchor,
            Some((label.turn, x, line.y)),
        )
    }
}

/// A text part's box around its line `line`, grown by a title's padding: across the line
/// by [`TITLE_PAD_X`] and along it by [`TITLE_PAD_Y`], swapped for a turned line.
pub(crate) fn padded(line: Rect, turn: f64) -> Rect {
    let (px, py) = if turn == 0.0 {
        (TITLE_PAD_X, TITLE_PAD_Y)
    } else {
        (TITLE_PAD_Y, TITLE_PAD_X)
    };
    Rect::new(
        line.x - px,
        line.y - py,
        line.w + 2.0 * px,
        line.h + 2.0 * py,
    )
}
