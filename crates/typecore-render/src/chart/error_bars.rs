//! The error bars of a series: what each comes to, where it stands and which way it runs.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `layers`, `scatters` and `errors`:
//!
//! - each `c:errBars` of a series is drawn at every point before the next one: the bar towards the lesser
//!   number, the one towards the greater, and the ends across the two in that order;
//! - `c:errDir` names the way they run on the page, `x` across it and `y` up it: along the categories of a
//!   column chart and of a bar chart respectively. Without it they run along the value axis;
//! - the bars of a standard deviation stand round the mean of the numbers the points of the series stand
//!   at, the same bar at every point, and every other bar round the number its point stands at;
//! - a percentage is one of the point's own value and takes its sign, so that the two bars of a negative
//!   value change ends;
//! - a point `c:plus` or `c:minus` states no amount for has no bar on that side, but one amount alone is
//!   every point's;
//! - an axis that chooses its ends by itself runs as far as they need as well;
//! - a logarithmic axis has no place for an end at 0 or under it, and the bar towards it is not drawn.

use typecore_draw::Item;
use typecore_model::chart::{
    ChartErrorBars, ChartSeries, ErrorBarDirection, ErrorBarType, ErrorValueType,
};

use crate::chart::common::axis::{unstated_line_color, unstated_line_px};
use crate::chart::common::pt_px;
use crate::chart::common::within::{error_box, within};
use crate::chart::context::Chart;
use crate::chart::paint::{line_or, segment};
use crate::error::RenderError;
use crate::spec::OutlineSpec;

/// How far the end of an error bar reaches to either side of it, pt, whatever the width of its line.
const END_PT: f64 = 2.25;

/// What a standard deviation is taken times where `c:val` states nothing.
const UNSTATED_DEVIATIONS: f64 = 1.0;

/// The percentage where `c:val` states none.
const UNSTATED_PERCENTAGE: f64 = 0.1;

/// An axis the error bars of a series run along.
pub(crate) struct ErrorAxis<'a> {
    /// Whether it runs across the plot rather than up it.
    pub across: bool,
    /// Whether the bars that state no way run along it.
    pub unstated: bool,
    /// The numbers of the series on it, a blank not a number.
    pub values: &'a [f64],
    /// The number the point of a place and a value stands at: a point of a stacked series stands on the
    /// sum of the series under it and its own.
    pub at: &'a dyn Fn(usize, f64) -> f64,
    /// What 1 of the numbers of the series comes to on the axis at a place: a share of the sum of the
    /// place in a chart of shares, else 1.
    pub unit: &'a dyn Fn(usize) -> f64,
    /// Where a number stands along it, not a number where the axis has no place for it.
    pub place: &'a dyn Fn(f64) -> f64,
}

impl<'a> ErrorAxis<'a> {
    /// The value axis of a chart whose points stand at their own numbers.
    pub(crate) fn of(across: bool, values: &'a [f64], place: &'a dyn Fn(f64) -> f64) -> Self {
        Self {
            unstated: true,
            ..Self::beside(across, values, place)
        }
    }

    /// The axis beside the value axis, along which the points of a series stand at `values`.
    pub(crate) fn beside(across: bool, values: &'a [f64], place: &'a dyn Fn(f64) -> f64) -> Self {
        Self {
            across,
            unstated: false,
            values,
            at: &|_, number| number,
            unit: &|_| 1.0,
            place,
        }
    }

    /// Whether `bars` run along it.
    fn runs(&self, bars: &ChartErrorBars<'_>) -> bool {
        match bars.direction {
            Some(ErrorBarDirection::X) => self.across,
            Some(ErrorBarDirection::Y) => !self.across,
            None => self.unstated,
        }
    }
}

/// The error bars of one point: the number they stand round, and how far they reach from it towards the
/// lesser numbers and towards the greater.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bars {
    round: f64,
    minus: f64,
    plus: f64,
}

impl Bars {
    /// The number each of the two ends at, the one towards the lesser numbers first.
    fn ends(self) -> [f64; 2] {
        [self.round - self.minus, self.round + self.plus]
    }
}

/// How the numbers the points of a series stand at spread.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Spread {
    mean: f64,
    /// Their standard deviation, as a sample's: over one less than there are.
    deviation: f64,
    /// Their standard error: the deviation over the root of how many there are.
    error: f64,
}

impl Spread {
    fn of(numbers: &[f64]) -> Self {
        let count = numbers.len() as f64;
        if numbers.is_empty() {
            return Self::default();
        }
        let mean = numbers.iter().sum::<f64>() / count;
        if numbers.len() < 2 {
            return Self {
                mean,
                ..Self::default()
            };
        }
        let squares: f64 = numbers.iter().map(|v| (v - mean) * (v - mean)).sum();
        let deviation = (squares / (count - 1.0)).sqrt();
        Self {
            mean,
            deviation,
            error: deviation / count.sqrt(),
        }
    }
}

/// What one `c:errBars` comes to over the points of its series.
struct Amounts<'a> {
    bars: &'a ChartErrorBars<'a>,
    axis: &'a ErrorAxis<'a>,
    spread: Spread,
}

impl<'a> Amounts<'a> {
    fn of(bars: &'a ChartErrorBars<'a>, axis: &'a ErrorAxis<'a>) -> Self {
        let standing = axis.values.iter().enumerate();
        let standing: Vec<f64> = standing
            .filter(|(_, value)| value.is_finite())
            .map(|(i, value)| (axis.at)(i, *value))
            .collect();
        Self {
            bars,
            axis,
            spread: Spread::of(&standing),
        }
    }

    /// The bars of point `index`, valued `value`.
    fn at(&self, index: usize, value: f64) -> Bars {
        let (own, unit) = ((self.axis.at)(index, value), (self.axis.unit)(index));
        let even = |round: f64, amount: f64| Bars {
            round,
            minus: amount,
            plus: amount,
        };
        let stated = self.bars.value;
        let bars = match self.bars.value_type {
            Some(ErrorValueType::StandardDeviation) => {
                let times = stated.unwrap_or(UNSTATED_DEVIATIONS);
                even(self.spread.mean, times * self.spread.deviation)
            }
            Some(ErrorValueType::StandardError) => even(own, self.spread.error),
            Some(ErrorValueType::Percentage) => {
                let share = stated.unwrap_or(UNSTATED_PERCENTAGE) / 100.0;
                even(own, value * share * unit)
            }
            Some(ErrorValueType::Custom) => {
                let stated = |amounts: &[f64]| match amounts {
                    [every] => every * unit,
                    each => each.get(index).copied().unwrap_or(0.0) * unit,
                };
                Bars {
                    round: own,
                    minus: stated(&self.bars.minus),
                    plus: stated(&self.bars.plus),
                }
            }
            // `fixedVal` is the schema's default, and so is what an unstated type means.
            Some(ErrorValueType::FixedValue) | None => even(own, stated.unwrap_or(0.0) * unit),
        };
        match self.bars.bar_type {
            Some(ErrorBarType::Plus) => Bars { minus: 0.0, ..bars },
            Some(ErrorBarType::Minus) => Bars { plus: 0.0, ..bars },
            Some(ErrorBarType::Both) | None => bars,
        }
    }
}

/// The least and the greatest place the error bars of `series` along `axis` end at, `None` where none do.
pub(crate) fn reach(series: &ChartSeries<'_>, axis: &ErrorAxis<'_>) -> Option<(f64, f64)> {
    let mut held: Option<(f64, f64)> = None;
    for bars in series.error_bars.iter().filter(|bars| axis.runs(bars)) {
        let amounts = Amounts::of(bars, axis);
        for (i, value) in axis.values.iter().enumerate() {
            if !value.is_finite() {
                continue;
            }
            let ends = amounts.at(i, *value).ends().map(axis.place);
            for end in ends.into_iter().filter(|end| end.is_finite()) {
                let (low, high) = held.unwrap_or((end, end));
                held = Some((low.min(end), high.max(end)));
            }
        }
    }
    held
}

/// The error bars of a series, the one numbered `index`, whose points stand at `places`, px: each
/// `c:errBars` along the one of `axes` it runs along.
pub(crate) fn error_bars(
    chart: &Chart<'_, '_>,
    (index, series): (usize, &ChartSeries<'_>),
    places: &[Option<(f64, f64)>],
    axes: [&ErrorAxis<'_>; 2],
    plot: (f64, f64, f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let mut out = Vec::new();
    for bars in &series.error_bars {
        let Some(axis) = axes.into_iter().find(|axis| axis.runs(bars)) else {
            continue;
        };
        let stated = chart.env.outline(bars.line)?;
        let line = line_or(
            stated.as_ref(),
            unstated_line_color(chart),
            unstated_line_px(chart),
        );
        let amounts = Amounts::of(bars, axis);
        let cut_at = error_box(plot, axis.across);
        let mut own_bars = Vec::new();
        for (i, (place, value)) in places.iter().zip(axis.values).enumerate() {
            let Some((x, y)) = place.filter(|_| value.is_finite()) else {
                continue;
            };
            let own = amounts.at(i, *value);
            let round = (axis.place)(own.round);
            let from = if axis.across { (round, y) } else { (x, round) };
            let ends = own.ends().map(axis.place);
            let ended = !bars.no_end_cap.unwrap_or(false);
            let drawn = error_bar(chart, line.as_ref(), axis.across, from, ends, ended)?;
            own_bars.extend(chart.mark_within((index, Some(i), "e"), drawn, cut_at)?);
        }
        out.extend(within(own_bars, cut_at)?);
    }
    Ok(out)
}

/// The error bars of one point, from the place they stand round to each of `ends`, px along the axis they
/// run along, across the plot or up it, and a line across each end where they have `ended` ones.
fn error_bar(
    chart: &Chart<'_, '_>,
    line: Option<&OutlineSpec>,
    across: bool,
    (x, y): (f64, f64),
    ends: [f64; 2],
    ended: bool,
) -> Result<Vec<Item>, RenderError> {
    let reach = pt_px(END_PT);
    let (mut stems, mut caps) = (Vec::new(), Vec::new());
    for end in ends {
        let from = if across { x } else { y };
        if (end - from).abs() < 1e-9 || !end.is_finite() {
            continue;
        }
        let (stem, cap) = if across {
            (
                segment(x, y, end, y)?,
                segment(end, y - reach, end, y + reach)?,
            )
        } else {
            (
                segment(x, y, x, end)?,
                segment(x - reach, end, x + reach, end)?,
            )
        };
        stems.extend(chart.env.path_item(stem, None, line)?);
        if ended {
            caps.extend(chart.env.path_item(cap, None, line)?);
        }
    }
    stems.extend(caps);
    Ok(stems)
}

#[cfg(test)]
mod tests;
