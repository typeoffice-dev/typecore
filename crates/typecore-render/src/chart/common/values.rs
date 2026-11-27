//! Values as labels draw them, and series stacked, laid out in slots and read through
//! `c:dispBlanksAs`.

use slideglance_units::float::det_powi;
use typecore_model::chart::{ChartData, ChartGrouping, ChartSeries, DisplayBlanksAs};

use crate::chart::numfmt::format_number;

/// A value in the `General` format: the plain number in at most eleven characters, never
/// abbreviated. PowerPoint 16.113 for Mac labelled a value axis with `General` numbers
/// `2000` to `16000` and `200000` to `1600000`. A number of eleven or more integer digits
/// is written in scientific notation (`1.5E+11`), and a fraction keeps as many decimals as
/// the eleven characters leave.
pub(crate) fn general_number(value: f64) -> String {
    if !value.is_finite() {
        return String::new();
    }
    let abs = value.abs();
    if abs == 0.0 {
        return String::from("0");
    }
    if !(1.0e-9..1.0e11).contains(&abs) {
        let exponent = libm::log10(abs).floor() as i32;
        let mantissa = value / det_powi(10.0, exponent);
        let digits = trim_decimals(&format!("{mantissa:.5}"));
        let sign = if exponent < 0 { '-' } else { '+' };
        return format!("{digits}E{sign}{:02}", exponent.abs());
    }
    let integer_digits = if abs >= 1.0 {
        libm::log10(abs).floor() as usize + 1
    } else {
        1
    };
    let decimals = 10usize.saturating_sub(integer_digits);
    trim_decimals(&format!("{value:.decimals$}"))
}

/// `text` without the trailing zeros of its fraction, or its point.
fn trim_decimals(text: &str) -> String {
    if !text.contains('.') {
        return text.to_owned();
    }
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A value drawn through a `c:numFmt` format code when there is one and it is inside the
/// supported subset, and in the `General` format otherwise ([`general_number`]).
pub(crate) fn value_text(value: f64, format_code: Option<&str>) -> String {
    if let Some(code) = format_code
        && let Some(text) = format_number(code, value)
    {
        return text;
    }
    general_number(value)
}

/// The largest value across all series, and 0 at least.
pub(crate) fn get_max_value(series: &[ChartSeries<'_>]) -> f64 {
    series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .fold(0.0_f64, f64::max)
}

/// How the series of a bar, line or area chart stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stacking {
    /// Each series is drawn from the same baseline, which is what a chart that states no
    /// grouping does.
    None,
    /// Each series starts where the one below it ended.
    Stacked,
    /// The same, with each category normalised to the whole.
    Percent,
}

/// `c:grouping` read as a stacking.
pub(crate) fn stacking(chart: &ChartData<'_>) -> Stacking {
    match chart.grouping {
        Some(ChartGrouping::Stacked) => Stacking::Stacked,
        Some(ChartGrouping::PercentStacked) => Stacking::Percent,
        _ => Stacking::None,
    }
}

/// Where each series' segment starts and ends once the series below it have been stacked.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StackLayout {
    /// `bases[series][category]`: the value the segment starts at.
    pub bases: Vec<Vec<f64>>,
    /// `tops[series][category]`: the value it ends at.
    pub tops: Vec<Vec<f64>>,
    /// The highest point any stack reaches.
    pub max: f64,
    /// The lowest point any stack reaches; `0.0` when nothing is negative.
    pub min: f64,
}

/// The series of one chart stacked, category by category.
///
/// Positive values pile upward from zero and negative values downward, which is how a
/// spreadsheet stacks a mixed series. In percent mode each category is divided by the sum
/// of its magnitudes, so the stacks meet at one.
pub(crate) fn stack_layout(
    series: &[ChartSeries<'_>],
    cat_count: usize,
    percent: bool,
) -> StackLayout {
    let mut bases = vec![vec![0.0; cat_count]; series.len()];
    let mut tops = vec![vec![0.0; cat_count]; series.len()];
    let mut max = 0.0_f64;
    let mut min = 0.0_f64;
    for c in 0..cat_count {
        let total: f64 = series
            .iter()
            .filter_map(|s| s.values.get(c))
            .filter(|v| v.is_finite())
            .map(|v| v.abs())
            .sum();
        let mut up = 0.0_f64;
        let mut down = 0.0_f64;
        for (s_idx, s) in series.iter().enumerate() {
            let raw = s.values.get(c).copied().unwrap_or(0.0);
            if !raw.is_finite() {
                bases[s_idx][c] = up;
                tops[s_idx][c] = up;
                continue;
            }
            let value = if percent {
                if total == 0.0 { 0.0 } else { raw / total }
            } else {
                raw
            };
            if value < 0.0 {
                bases[s_idx][c] = down;
                down += value;
                tops[s_idx][c] = down;
            } else {
                bases[s_idx][c] = up;
                up += value;
                tops[s_idx][c] = up;
            }
        }
        max = max.max(up);
        min = min.min(down);
    }
    StackLayout {
        bases,
        tops,
        max,
        min,
    }
}

/// Where the bars of one category sit inside its slot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BarSlots {
    /// The width (or height) of one bar.
    pub size: f64,
    /// From the slot's start to the first bar's start.
    pub offset: f64,
    /// From one series' bar to the next.
    pub step: f64,
}

/// The bars of one category laid out across `slot`.
///
/// `c:gapWidth` is the gap between category clusters and `c:overlap` how far consecutive
/// bars overlap, both as percentages of one bar's width. Unstated, the gap is the schema's
/// 150 and the overlap 0, for a stacked chart as for a clustered one: PowerPoint for Mac
/// 16.113 drew a two-series bar chart stating neither with each bar 1 / 3.5 of its
/// category, and a three-series stacked one with each series one bar to the side of the
/// one below (`c:overlap val="100"` put them in one column).
pub(crate) fn bar_slots(
    slot: f64,
    series_count: usize,
    gap_width: Option<f64>,
    overlap: Option<f64>,
) -> BarSlots {
    let count = series_count.max(1) as f64;
    let gap = gap_width.unwrap_or(150.0).max(0.0);
    let overlap = overlap.unwrap_or(0.0);
    let denominator = (count - (count - 1.0) * overlap / 100.0 + gap / 100.0).max(0.01);
    let size = slot / denominator;
    BarSlots {
        size,
        offset: size * gap / 200.0,
        step: size * (1.0 - overlap / 100.0),
    }
}

/// Each of a series' values read through `c:dispBlanksAs`.
///
/// A blank (a value that is not a finite number) becomes a gap, a zero, or a point on the
/// line joining its neighbours, as the source states; a chart that states nothing keeps
/// every finite value and leaves a blank out, since no point can be drawn at it.
pub(crate) fn resolved_values(values: &[f64], policy: Option<DisplayBlanksAs>) -> Vec<Option<f64>> {
    match policy.unwrap_or(DisplayBlanksAs::Gap) {
        DisplayBlanksAs::Zero => values
            .iter()
            .map(|v| Some(if v.is_finite() { *v } else { 0.0 }))
            .collect(),
        DisplayBlanksAs::Gap => values
            .iter()
            .map(|v| if v.is_finite() { Some(*v) } else { None })
            .collect(),
        DisplayBlanksAs::Span => span_blanks(values),
    }
}

/// The finite values either side of each blank run joined with a straight line, a blank
/// run at either end left as a gap.
fn span_blanks(values: &[f64]) -> Vec<Option<f64>> {
    let mut out: Vec<Option<f64>> = values
        .iter()
        .map(|v| if v.is_finite() { Some(*v) } else { None })
        .collect();
    let mut last_known: Option<usize> = None;
    for i in 0..out.len() {
        if out[i].is_none() {
            continue;
        }
        if let Some(prev) = last_known
            && i > prev + 1
            && let (Some(start), Some(end)) = (out[prev], out[i])
        {
            let steps = (i - prev) as f64;
            for (gap, slot) in out.iter_mut().enumerate().take(i).skip(prev + 1) {
                let t = (gap - prev) as f64 / steps;
                *slot = Some((end - start).mul_add(t, start));
            }
        }
        last_known = Some(i);
    }
    out
}
