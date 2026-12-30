//! The value and category axes an extended chart's columns stand against: the plot laid
//! out inside its axis titles, units label and tick labels, the automatic value axis,
//! gridlines, axis lines and tick marks.
//!
//! The rules cited as `chartex-drawing` were read from PowerPoint 16.114 for Mac's PDF of
//! `testing/powerpoint-probes/chartex-drawing` (a column chart 888 by 468 pt).

use typecore_draw::Item;
use typecore_model::chartex::{
    AxisScaling, AxisUnit, ChartExAxis, ChartExData, ChartExOffset, DoubleOrAuto,
};
use typecore_text::drawn::label::Anchor;

use super::look::{
    Area, BoxedText, LEGEND_PT, Look, PX_PER_PT, ascent, centred_baseline, line_height,
};
use crate::chart::common::numbers::Numbers;
use crate::chart::scale::{MAX_INTERVALS, Padding, fitted_bounds, fitted_unit};
use crate::error::RenderError;
use crate::ui_language::unit_name;

/// The gap between the plot and its tick labels: value labels end 8.7 px left of the plot,
/// category labels start 8.4 px under it (`sales-dashboard#1`, waterfall and histogram).
pub(super) const VALUE_LABEL_GAP: f64 = 8.7;
const CATEGORY_LABEL_GAP: f64 = 8.4;

/// The most ticks one axis labels.
pub(super) const MAX_TICKS: usize = 1000;

/// What an axis title or a units label leaves between itself and what is laid out inside
/// it: an axis title of `s` pt takes `1.221 s + 6.44` pt off the plot's side, at 8.88, 12
/// and 24 pt on both axes (`chartex-drawing`, `titles`).
const TITLE_GAP: f64 = 6.44 * PX_PER_PT;

/// The minor ticks a major unit holds where the axis states no `minorUnit`: five
/// (`chartex-drawing`, `axes`: a unit of 5 drew minor marks 1 apart).
const MINOR_PER_MAJOR: f64 = 5.0;

/// What a value axis's `cx:units @unit` does to its labels and to the series' data labels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct UnitScale {
    /// The number the values are divided by.
    pub divisor: f64,
    /// The values are shown multiplied by 100 and, under the `General` format, ending in `%`.
    pub percent: bool,
}

impl UnitScale {
    const NONE: Self = Self {
        divisor: 1.0,
        percent: false,
    };

    /// `value` as an axis or a data label shows it under the format `code`. PowerPoint 16.114
    /// for Mac showed a percentage axis's 0.05 as `5%`, and as `5.0` under `0.0`
    /// (`testing/powerpoint-probes/chartex-drawing`, `units-percentage`).
    pub fn text(self, numbers: &Numbers, value: f64, code: Option<&str>) -> String {
        if !self.percent {
            return numbers.text(value / self.divisor, code);
        }
        let text = numbers.text(value * 100.0, code);
        if numbers.is_general(code) {
            format!("{text}%")
        } else {
            text
        }
    }
}

/// What a value axis's `cx:units @unit` does to its labels and the series' data labels, and
/// the schema token (`ST_AxisUnit`) whose name its units label shows where it states no
/// text. PowerPoint writes the name in its interface language (16.114 in Korean wrote 천,
/// 백만, x 10000), so the name is looked up in the language the caller draws in
/// ([`crate::UiLanguage`]).
pub(super) fn unit_scale(unit: Option<&AxisUnit>) -> (UnitScale, Option<&'static str>) {
    let divided = |divisor, token| {
        (
            UnitScale {
                divisor,
                percent: false,
            },
            Some(token),
        )
    };
    match unit {
        Some(AxisUnit::Hundreds) => divided(1.0e2, "hundreds"),
        Some(AxisUnit::Thousands) => divided(1.0e3, "thousands"),
        Some(AxisUnit::TenThousands) => divided(1.0e4, "tenThousands"),
        Some(AxisUnit::HundredThousands) => divided(1.0e5, "hundredThousands"),
        Some(AxisUnit::Millions) => divided(1.0e6, "millions"),
        Some(AxisUnit::TenMillions) => divided(1.0e7, "tenMillions"),
        Some(AxisUnit::HundredMillions) => divided(1.0e8, "hundredMillions"),
        Some(AxisUnit::Billions) => divided(1.0e9, "billions"),
        Some(AxisUnit::Trillions) => divided(1.0e12, "trillions"),
        Some(AxisUnit::Percentage) => (
            UnitScale {
                divisor: 1.0,
                percent: true,
            },
            Some("percentage"),
        ),
        Some(AxisUnit::Unknown(_)) | None => (UnitScale::NONE, None),
    }
}

/// The value axis a chart's series are drawn against and the category axis beside it.
#[derive(Clone, Copy, Default)]
pub(super) struct Axes<'d, 'a> {
    pub category: Option<&'d ChartExAxis<'a>>,
    pub value: Option<&'d ChartExAxis<'a>>,
    /// A Pareto chart's percentage axis.
    pub percent: Option<&'d ChartExAxis<'a>>,
    /// The number format of the cells whose values stand against the value axis, by which it writes its labels where
    /// it states none; `None` where it counts.
    pub cells: Option<&'d str>,
}

impl<'d, 'a> Axes<'d, 'a> {
    /// The chart's first category axis, its first value axis, and the percentage axis: a
    /// value axis in percentage units, or a second value axis.
    pub fn of(chart: &'d ChartExData<'a>) -> Self {
        let mut out = Self::default();
        // A percentage axis is a Pareto chart's second axis; standing alone it is the
        // value axis (`chartex-drawing`, `units-percentage`).
        let mut percentage = None;
        for axis in &chart.axes {
            match axis.scaling {
                AxisScaling::Category { .. } => {
                    out.category = out.category.or(Some(axis));
                }
                AxisScaling::Value { .. } => {
                    if axis.unit == Some(AxisUnit::Percentage) {
                        percentage = percentage.or(Some(axis));
                    } else if out.value.is_some() {
                        out.percent = out.percent.or(Some(axis));
                    } else {
                        out.value = Some(axis);
                    }
                }
            }
        }
        if out.value.is_none() {
            out.value = percentage;
        } else {
            out.percent = percentage.or(out.percent);
        }
        out
    }
}

fn shows_labels(axis: Option<&ChartExAxis<'_>>) -> bool {
    axis.is_some_and(ChartExAxis::shows_labels)
}

/// The gap between bars as a ratio of a bar's width that `axis` states, else `default`.
pub(super) fn gap_width(axis: Option<&ChartExAxis<'_>>, default: f64) -> f64 {
    match axis.map(|a| a.scaling) {
        Some(AxisScaling::Category {
            gap_width: Some(DoubleOrAuto::Value(v)),
        }) if v.is_finite() && v >= 0.0 => v,
        _ => default,
    }
}

/// A plot laid out against a value axis.
pub(super) struct Plot {
    pub rect: Area,
    pub lo: f64,
    pub hi: f64,
    /// The value axis's labelled values.
    pub values: Vec<f64>,
    /// The value axis's minor values: the minor unit's steps from `lo` to `hi`.
    pub minor: Vec<f64>,
    /// The categories the plot's width is shared among.
    pub bands: usize,
    /// What the value axis's labels and the data labels are scaled by.
    pub scale: UnitScale,
}

impl Plot {
    /// The y of `value`.
    pub fn y(&self, value: f64) -> f64 {
        let span = self.hi - self.lo;
        if span <= 0.0 {
            return self.rect.bottom();
        }
        self.rect.bottom() - (value - self.lo) / span * self.rect.h
    }
}

/// The most intervals an automatic axis of `length` px up a plot is divided into, when its labels are
/// `label_px` high: about one label line for each.
///
/// PowerPoint 16.113 for Mac divided a 10 pt axis of 144 px into 7 intervals, one of 163 px into 9 and none
/// into more than 10.
pub(super) fn most_intervals(length: f64, label_px: f64) -> u32 {
    let size = label_px.max(1.0);
    let count = (length - 1.31 * size) / (1.21 * size);
    if !count.is_finite() {
        return 1;
    }
    count.floor().clamp(1.0, MAX_INTERVALS) as u32
}

/// An automatic value axis over `data_min..data_max` drawn `length` px long with labels
/// `label_px` high: its bounds and step, by the rule PowerPoint's classic charts follow
/// (a waterfall reaching 333 ran to 350 in fifties, a histogram reaching 14 to 16 in twos,
/// `sales-dashboard#1`); a stated bound or unit stands.
pub(super) fn value_ticks(
    (data_min, data_max): (f64, f64),
    length: f64,
    label_px: f64,
    (stated_min, stated_max, stated_unit): (Option<f64>, Option<f64>, Option<f64>),
) -> (f64, f64, f64) {
    let (auto_lo, auto_hi) = fitted_bounds(data_min, data_max, Padding::Category);
    let lo0 = stated_min.unwrap_or(auto_lo);
    let hi0 = stated_max.unwrap_or(auto_hi).max(lo0);
    let unit = stated_unit
        .filter(|u| *u > 0.0)
        .unwrap_or_else(|| fitted_unit(lo0, hi0, most_intervals(length, label_px)));
    let lo = stated_min.unwrap_or_else(|| (lo0 / unit + 1e-9).floor() * unit);
    let mut hi = stated_max.unwrap_or_else(|| (hi0 / unit - 1e-9).ceil() * unit);
    if hi <= lo {
        hi = lo + unit;
    }
    (lo, hi, unit)
}

/// The tick values of `lo..=hi` in steps of `unit`, at most [`MAX_TICKS`] intervals.
pub(super) fn ticks(lo: f64, hi: f64, unit: f64) -> Vec<f64> {
    if !(unit > 0.0 && hi >= lo) {
        return vec![lo];
    }
    let count = (((hi - lo) / unit) + 1e-9).floor().min(MAX_TICKS as f64) as usize;
    (0..=count)
        .map(|i| {
            let v = lo + unit * i as f64;
            (v / unit).round() * unit
        })
        .collect()
}

impl Look<'_, '_, '_> {
    /// Lays out a column plot in `area`: the axis titles at the bottom and the left edge,
    /// the units label beside the value labels, category labels under the plot, value labels
    /// to its left (and percentage labels to its right for a Pareto chart), the plot
    /// surface and gridlines behind it. Returns the plot; [`Look::axis_lines`] draws the
    /// axis lines and tick marks over the series afterwards.
    #[allow(clippy::too_many_lines)]
    pub fn column_plot(
        &self,
        axes: &Axes<'_, '_>,
        area: &Area,
        categories: &[String],
        (data_min, data_max): (f64, f64),
        out: &mut Vec<Item>,
    ) -> Result<Plot, RenderError> {
        let value_look = self.label_look(axes.value.and_then(|a| a.text_properties))?;
        let cat_look = self.label_look(axes.category.and_then(|a| a.text_properties))?;
        let value_size = value_look.size_pt * PX_PER_PT;
        let cat_size = cat_look.size_pt * PX_PER_PT;
        let mut rect = *area;
        let cat_title = self.axis_title(axes.category)?;
        let value_title = self.axis_title(axes.value)?;
        if let Some(title) = &cat_title {
            rect.cut_bottom(line_height(title.look.size_pt * PX_PER_PT) + TITLE_GAP);
        }
        if let Some(title) = &value_title {
            rect.cut_left(line_height(title.look.size_pt * PX_PER_PT) + TITLE_GAP);
        }
        let (scale, unit_token) = unit_scale(axes.value.and_then(|a| a.unit.as_ref()));
        let unit_name = unit_token.and_then(|token| unit_name(self.env.ui_language, token));
        let units = match axes.value.and_then(|a| a.units_label.as_ref()) {
            Some(label) => {
                let text = label
                    .text
                    .clone()
                    .unwrap_or_else(|| unit_name.unwrap_or_default().to_owned());
                let look = match label.rich {
                    Some(body) => self.rich_look(body)?,
                    None => self.text_look(label.text_properties, LEGEND_PT, self.label_color())?,
                };
                Some(BoxedText {
                    look,
                    text,
                    frame: label.look,
                    offset: ChartExOffset::default(),
                })
            }
            None => None,
        };
        if let Some(BoxedText { look, .. }) = &units {
            // A units label stands against the value labels; after an axis title it keeps
            // the title's gap as well (`chartex-drawing`, `units` and `titles`).
            let gap = if value_title.is_some() {
                TITLE_GAP
            } else {
                0.0
            };
            rect.cut_left(line_height(look.size_pt * PX_PER_PT) + gap);
        }
        let label_left = rect.x;
        let show_values = shows_labels(axes.value);
        if show_values {
            // The top tick label is centred on the plot's top edge.
            rect.cut_top(line_height(value_size) / 2.0);
        }
        if shows_labels(axes.category) {
            rect.cut_bottom(line_height(cat_size) + CATEGORY_LABEL_GAP);
        } else if show_values {
            rect.cut_bottom(line_height(value_size) / 2.0);
        }
        let (stated, stated_minor) = match axes.value.map(|a| a.scaling) {
            Some(AxisScaling::Value {
                min,
                max,
                major_unit,
                minor_unit,
            }) => (
                (
                    min.and_then(DoubleOrAuto::value),
                    max.and_then(DoubleOrAuto::value),
                    major_unit.and_then(DoubleOrAuto::value),
                ),
                minor_unit.and_then(DoubleOrAuto::value),
            ),
            _ => ((None, None, None), None),
        };
        let (lo, hi, unit) = value_ticks((data_min, data_max), rect.h, value_size, stated);
        let values = ticks(lo, hi, unit);
        let minor_unit = stated_minor
            .filter(|u| *u > 0.0)
            .unwrap_or(unit / MINOR_PER_MAJOR);
        let minor = ticks(lo, hi, minor_unit);
        let stated = axes.value.and_then(|a| a.format_code.as_deref());
        let numbers = &self.env.numbers;
        let texts: Vec<String> = values
            .iter()
            .map(|v| scale.text(numbers, *v, stated.or(axes.cells)))
            .collect();
        if show_values {
            let widest = texts
                .iter()
                .map(|t| self.width(&value_look, t))
                .fold(0.0, f64::max);
            rect.cut_left(widest + VALUE_LABEL_GAP);
        }
        let percent_texts: Vec<String> = (0..=10).map(|i| format!("{}%", i * 10)).collect();
        let percent_look = self.label_look(axes.percent.and_then(|a| a.text_properties))?;
        let percent_size = percent_look.size_pt * PX_PER_PT;
        if shows_labels(axes.percent) {
            let widest = percent_texts
                .iter()
                .map(|t| self.width(&percent_look, t))
                .fold(0.0, f64::max);
            rect.cut_right(widest + VALUE_LABEL_GAP);
        }
        let plot = Plot {
            rect,
            lo,
            hi,
            values,
            minor,
            bands: categories.len(),
            scale,
        };
        out.extend(self.surface(&rect)?);
        out.extend(self.gridlines(&plot, axes)?);
        if show_values {
            for (v, text) in plot.values.iter().zip(&texts) {
                let baseline = centred_baseline(plot.y(*v), value_size);
                out.extend(self.text(
                    &value_look,
                    text,
                    (rect.x - VALUE_LABEL_GAP, baseline),
                    Anchor::End,
                )?);
            }
        }
        if shows_labels(axes.percent) {
            let steps = percent_texts.len().saturating_sub(1).max(1) as f64;
            for (i, text) in percent_texts.iter().enumerate() {
                let y = rect.bottom() - rect.h * i as f64 / steps;
                out.extend(self.text(
                    &percent_look,
                    text,
                    (
                        rect.right() + VALUE_LABEL_GAP,
                        centred_baseline(y, percent_size),
                    ),
                    Anchor::Start,
                )?);
            }
        }
        if shows_labels(axes.category) && !categories.is_empty() {
            let band = rect.w / categories.len() as f64;
            let baseline = rect.bottom() + CATEGORY_LABEL_GAP + ascent(cat_size);
            for (i, text) in categories.iter().enumerate() {
                let x = rect.x + band * (i as f64 + 0.5);
                out.extend(self.text(&cat_look, text, (x, baseline), Anchor::Middle)?);
            }
        }
        if let Some(title) = &cat_title {
            // The title's box stands on the chart's inner bottom edge, centred under the
            // plot (`chartex-drawing`, `titles`).
            let top = area.bottom() - line_height(title.look.size_pt * PX_PER_PT);
            out.extend(self.boxed_text(title, (rect.x + rect.w / 2.0, top), false)?);
        }
        if let Some(title) = &value_title {
            // The title reads upwards with its box against the chart's inner left edge,
            // centred beside the plot.
            out.extend(self.boxed_text(title, (area.x, rect.y + rect.h / 2.0), true)?);
        }
        if let Some(label) = &units {
            // The units label reads upwards against the value labels with its end at the
            // plot's top (`chartex-drawing`, `units`).
            let size = label.look.size_pt * PX_PER_PT;
            let x = label_left - line_height(size);
            let width = self.width(&label.look, &label.text);
            out.extend(self.text_box(&label.frame, (x, rect.y, line_height(size), width))?);
            out.extend(self.turned_text(
                &label.look,
                &label.text,
                (x + ascent(size), rect.y + width),
            )?);
        }
        Ok(plot)
    }
}
