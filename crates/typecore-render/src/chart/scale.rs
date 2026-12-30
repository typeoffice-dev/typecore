//! The scale a cartesian plot is laid out on, and the manual layout that
//! places a part of the chart by hand.
//!
//! `<c:scaling>` states a fixed minimum, a fixed maximum, a logarithmic
//! base and a reversed orientation; `<c:majorUnit>` and `<c:minorUnit>`
//! state the tick intervals. An axis stating none of them is laid out on
//! the scale computed from its data, on which [`AxisScale::ratio`] is
//! `(v - min) / (max - min)`.

use typecore_model::chart::{AxisCrosses, ChartAxis, CrossBetween, TickMark};

mod place;
mod room;

use super::common::UNSTATED_TICK_MARK;

pub(crate) use place::{
    Rect, axis_is_deleted, display_unit, draws_nth, on_axis, resolve_layout, tick_label_position,
};
pub(crate) use room::{LABEL_DIGITS, ScaleLabel, ScaleRoom};

/// The interval a value axis is laid out over, with its tick positions.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AxisScale {
    /// The value at the axis's low end.
    pub min: f64,
    /// The value at the axis's high end.
    pub max: f64,
    /// Where a major tick mark and its label sit.
    pub ticks: Vec<f64>,
    /// Where a minor tick mark sits: at every minor unit; empty unless
    /// `<c:minorUnit>` is stated or the axis draws something at them.
    pub minor_marks: Vec<f64>,
    /// Where a minor gridline sits: at the minor units on no major tick.
    pub minor_ticks: Vec<f64>,
    /// `<c:scaling><c:logBase>`; `None` for a linear axis.
    pub log_base: Option<f64>,
    /// `<c:scaling><c:orientation val="maxMin"/>`.
    pub reverse: bool,
}

impl AxisScale {
    /// Whether the axis is laid out in logarithms, which its ends have to have.
    fn logarithmic(&self) -> bool {
        self.log_base.is_some_and(|base| base > 1.0) && self.min > 0.0 && self.max > self.min
    }

    /// Where `value` falls along the axis, as a fraction from its low end
    /// (0) to its high end (1). A reversed axis measures from the other
    /// end; a logarithmic axis measures in logarithms.
    pub(crate) fn ratio(&self, value: f64) -> f64 {
        let raw = if self.logarithmic() {
            if value <= 0.0 {
                0.0
            } else {
                (libm::log(value) - libm::log(self.min))
                    / (libm::log(self.max) - libm::log(self.min))
            }
        } else {
            let span = self.max - self.min;
            if span == 0.0 {
                0.0
            } else {
                (value - self.min) / span
            }
        };
        if self.reverse { 1.0 - raw } else { raw }
    }

    /// [`Self::ratio`] of a value the axis has a place for, else not a number: a logarithmic axis has none
    /// for 0 and what lies under it.
    pub(crate) fn place(&self, value: f64) -> f64 {
        if self.logarithmic() && value <= 0.0 {
            f64::NAN
        } else {
            self.ratio(value)
        }
    }

    /// `true` when the scale covers no interval at all, which is the case
    /// the renderer skips rather than dividing by zero.
    pub(crate) fn is_degenerate(&self) -> bool {
        self.max == self.min
    }
}

/// How an axis that states no bounds or unit of its own picks them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum AutoRange {
    /// PowerPoint's own rule ([`fitted_bounds`] and [`fitted_unit`]).
    Fitted {
        /// The most intervals the axis may be divided into
        /// ([`ScaleLabel::intervals`]).
        budget: u32,
        /// Which margin the data gets on the side toward zero.
        padding: Padding,
    },
}

/// The margin an automatic axis leaves between the data and its end
/// nearer zero, when that end is not zero itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Padding {
    /// A bar, line or area chart: half the data's range. PowerPoint for
    /// Mac 16.113 ran columns over 250..290 from 230, over 280..290 from
    /// 274, over 95..100 from 92 and over 1000..1100 from 940.
    Category,
    /// A scatter chart: the same 5 % it leaves at the far end. The same
    /// data plotted as scatter points ran from 245, 278 and 94.
    Scatter,
    /// A radar chart: half the data's range, and none at the far end. PowerPoint 16.114 for Mac ran
    /// webs over 18..30 from 0 to 30, over 104..110 from 100 to 110 and over -5..30 from -10 to 30
    /// (`testing/powerpoint-probes/chart-drawing`, `radars`).
    Radar,
    /// A bubble chart: this share of what the axis covers from zero, at both ends, for the bubbles that stand
    /// there.
    Bubble(f64),
}

/// The most intervals an automatic axis is ever divided into.
pub(crate) const MAX_INTERVALS: f64 = 10.0;

/// The interval an automatic axis must cover before it is rounded out to
/// its unit: the data, stretched as PowerPoint stretches it.
///
/// Data that stays on one side of zero is drawn from zero unless its
/// near end lies within a sixth of its far end (columns over 240..290
/// started at 0, over 250..290 at 230). The far end gets 5 % of the
/// covered range beyond it (data reaching 290 from zero ran to 350 in
/// fifties, 304.5 rounded up); a near end that is not zero gets the
/// margin [`Padding`] names. Data on both sides of zero gets 5 % at
/// each end (-10..30 ran from -15 to 35).
///
/// A bubble chart keeps its share clear on the side toward zero as well: bubbles over 0.6 to 4 ran from -0.5,
/// over 0.7 to 4 from 0 (`testing/powerpoint-probes/chart-drawing`, `scales`).
pub(crate) fn fitted_bounds(data_min: f64, data_max: f64, padding: Padding) -> (f64, f64) {
    const FAR: f64 = 0.05;
    let (near, far) = match padding {
        Padding::Category => (0.5, FAR),
        Padding::Scatter => (FAR, FAR),
        Padding::Radar => (0.5, 0.0),
        Padding::Bubble(share) => (share, share),
    };
    // What a range that starts at zero leaves there: nothing, but what the bubbles nearest to it reach past.
    let at_zero = |nearest: f64, reach: f64| match padding {
        Padding::Bubble(_) => (nearest - reach).min(0.0),
        Padding::Category | Padding::Scatter | Padding::Radar => 0.0,
    };
    if data_min >= 0.0 && data_max >= 0.0 {
        if data_max <= 0.0 {
            return (0.0, 1.0);
        }
        let range = data_max - data_min;
        if data_min * 6.0 < data_max * 5.0 || range <= 0.0 {
            let reach = far * data_max;
            return (at_zero(data_min, reach), data_max + reach);
        }
        return (data_min - near * range, data_max + far * range);
    }
    if data_min <= 0.0 && data_max <= 0.0 {
        let range = data_max - data_min;
        if data_max * 6.0 > data_min * 5.0 || range <= 0.0 {
            let reach = far * -data_min;
            return (data_min - reach, -at_zero(-data_max, reach));
        }
        return (data_min - far * range, data_max + near * range);
    }
    let range = data_max - data_min;
    (data_min - far * range, data_max + far * range)
}

/// The smallest step of 1, 2 or 5 times a power of ten that goes at most
/// `budget` times into `lo..hi` (PowerPoint never stepped in 2.5: a 12.6
/// span on a six-interval axis went to fives, not to 2.5s). Rounded out to
/// whole steps at both ends an axis can have one more: bubbles over
/// -0.27..4.67 ran from -0.5 to 5 in halves
/// (`testing/powerpoint-probes/chart-drawing`, `scales`).
pub(crate) fn fitted_unit(lo: f64, hi: f64, budget: u32) -> f64 {
    let span = hi - lo;
    if !(span.is_finite() && span > 0.0) {
        return 1.0;
    }
    let budget = f64::from(budget.max(1));
    let mut magnitude = libm::pow(10f64, libm::log10(span / budget).floor() - 1.0);
    loop {
        for factor in [1.0, 2.0, 5.0] {
            let unit = magnitude * factor;
            if span / unit <= budget + 1e-9 {
                return unit;
            }
        }
        magnitude *= 10.0;
    }
}

/// Build the scale a value axis is laid out on, choosing its automatic
/// bounds and unit as `auto` says.
pub(crate) fn build_scale(
    axis: Option<&ChartAxis<'_>>,
    data_min: f64,
    data_max: f64,
    auto: AutoRange,
) -> AxisScale {
    let stated_min = axis.and_then(|a| a.min);
    let stated_max = axis.and_then(|a| a.max);
    let major_unit = axis.and_then(|a| a.major_unit).filter(|u| *u > 0.0);
    let minor_unit = axis.and_then(|a| a.minor_unit).filter(|u| *u > 0.0);
    let log_base = axis.and_then(|a| a.log_base).filter(|b| *b > 1.0);
    let reverse = axis.and_then(|a| a.reverse_order).unwrap_or(false);

    if let Some(base) = log_base {
        return build_log_scale(base, stated_min, stated_max, data_min, data_max, reverse);
    }

    let AutoRange::Fitted { budget, padding } = auto;
    fitted_scale(FittedAxis {
        stated_min,
        stated_max,
        major_unit,
        minor_unit,
        minor_drawn: axis.is_some_and(|a| {
            a.minor_gridlines || a.minor_tick_mark.unwrap_or(UNSTATED_TICK_MARK) != TickMark::None
        }),
        reverse,
        data_min,
        data_max,
        budget,
        padding,
    })
}

/// What [`fitted_scale`] reads: the axis's own statements and the data.
#[derive(Debug, Clone, Copy)]
struct FittedAxis {
    stated_min: Option<f64>,
    stated_max: Option<f64>,
    major_unit: Option<f64>,
    minor_unit: Option<f64>,
    /// Whether the axis draws anything at its minor ticks, which is what
    /// gives an unstated minor unit a value.
    minor_drawn: bool,
    reverse: bool,
    data_min: f64,
    data_max: f64,
    budget: u32,
    padding: Padding,
}

/// A linear scale under [`AutoRange::Fitted`]: a stated bound is kept as
/// stated, an unstated one is [`fitted_bounds`] rounded out to the unit,
/// and an unstated unit is [`fitted_unit`] over what the bounds cover.
fn fitted_scale(a: FittedAxis) -> AxisScale {
    let (auto_lo, auto_hi) = fitted_bounds(a.data_min, a.data_max, a.padding);
    let lo = a.stated_min.unwrap_or(auto_lo);
    let hi = a.stated_max.unwrap_or(auto_hi).max(lo);
    let unit = a
        .major_unit
        .unwrap_or_else(|| fitted_unit(lo, hi, a.budget));
    let min = a
        .stated_min
        .unwrap_or_else(|| cleaned((lo / unit + 1e-9).floor() * unit, unit));
    let max = a.stated_max.unwrap_or_else(|| {
        let top = cleaned((hi / unit - 1e-9).ceil() * unit, unit);
        if top > min { top } else { min + unit }
    });
    let ticks = step_ticks(min, max, unit)
        .into_iter()
        .filter(|t| *t <= max + unit * 1e-9)
        .collect::<Vec<_>>();
    // An unstated minor unit is a fifth of the major one: 100 under a
    // major unit of 500, 0.2 under 1 (PowerPoint for Mac 16.113).
    let minor_unit = a.minor_unit.or_else(|| a.minor_drawn.then_some(unit / 5.0));
    let (minor_marks, minor_ticks) = match minor_unit {
        Some(minor) => {
            let mut marks = step_ticks(min, max, minor);
            marks.retain(|t| *t <= max + minor * 1e-9);
            let mut between = marks.clone();
            between.retain(|t| !ticks.iter().any(|major| (major - t).abs() < minor * 1e-9));
            (marks, between)
        }
        None => (Vec::new(), Vec::new()),
    };
    AxisScale {
        min,
        max,
        ticks,
        minor_marks,
        minor_ticks,
        log_base: None,
        reverse: a.reverse,
    }
}

/// A logarithmic scale, whose ticks sit on the powers of its base.
fn build_log_scale(
    base: f64,
    stated_min: Option<f64>,
    stated_max: Option<f64>,
    data_min: f64,
    data_max: f64,
    reverse: bool,
) -> AxisScale {
    let positive_min = stated_min
        .filter(|v| *v > 0.0)
        .unwrap_or(if data_min > 0.0 { data_min } else { 1.0 });
    let positive_max = stated_max
        .filter(|v| *v > 0.0)
        .unwrap_or(if data_max > positive_min {
            data_max
        } else {
            positive_min * base
        });
    let low_power = (libm::log(positive_min) / libm::log(base)).floor();
    let high_power = (libm::log(positive_max) / libm::log(base)).ceil();
    let min = stated_min
        .filter(|v| *v > 0.0)
        .unwrap_or_else(|| libm::pow(base, low_power));
    let max = stated_max
        .filter(|v| *v > 0.0)
        .unwrap_or_else(|| libm::pow(base, high_power));
    let mut ticks = Vec::new();
    // A logarithmic axis spanning more than this many decades would emit
    // a label per pixel; the cap keeps the label count bounded.
    const MAX_POWERS: i32 = 64;
    let mut power = low_power;
    let mut drawn = 0;
    while power <= high_power && drawn < MAX_POWERS {
        let tick = libm::pow(base, power);
        if tick >= min * (1.0 - 1e-9) && tick <= max * (1.0 + 1e-9) {
            ticks.push(tick);
        }
        power += 1.0;
        drawn += 1;
    }
    if ticks.is_empty() {
        ticks.push(min);
        ticks.push(max);
    }
    AxisScale {
        min,
        max,
        ticks,
        minor_marks: Vec::new(),
        minor_ticks: Vec::new(),
        log_base: Some(base),
        reverse,
    }
}

/// `value`, a multiple of `unit` or some of them past a bound, without what the arithmetic of binary fractions leaves
/// behind it: to the tenth decimal, and to the tenth digit after the first of a unit below one, whose multiples PowerPoint
/// 16.114 for Mac wrote as `1.235E-09`, `2.469E-09` (`testing/powerpoint-probes/number-formats`).
fn cleaned(value: f64, unit: f64) -> f64 {
    let below = (-libm::log10(unit).floor()).clamp(0.0, 290.0);
    let cells = libm::pow(10.0, 10.0 + below);
    let whole = (value * cells).round();
    if whole.is_finite() {
        whole / cells
    } else {
        value
    }
}

/// Tick positions from `lo` to `hi` at a stated interval.
fn step_ticks(lo: f64, hi: f64, unit: f64) -> Vec<f64> {
    // A stated unit far smaller than the interval it covers would emit a
    // tick per pixel; the cap keeps the count bounded without changing
    // where the ticks that are drawn land.
    const MAX_TICKS: usize = 512;
    let mut ticks = Vec::new();
    if unit <= 0.0 || !unit.is_finite() || !lo.is_finite() || !hi.is_finite() {
        return ticks;
    }
    let mut step_index = 0usize;
    loop {
        let value = unit.mul_add(step_index as f64, lo);
        if value > hi + unit * 0.5 || ticks.len() >= MAX_TICKS {
            break;
        }
        ticks.push(cleaned(value, unit));
        step_index += 1;
    }
    if ticks.is_empty() {
        ticks.push(lo);
    }
    ticks
}

/// The value on `scale` where the perpendicular axis `crossing` stands,
/// which is where a bar or an area grows from.
///
/// An axis's `<c:crosses>` and `<c:crossesAt>` name where that axis
/// itself stands along the axis it crosses, so the value here is read
/// from the axis drawn across this one, never from this axis. Measured
/// in PowerPoint for Mac 16.113 on `chart-look.pptx`: a category axis
/// stating `crossesAt 10` grew the columns from 10 (slide 3) and one
/// stating `crosses max` hung them from the top (slide 4), while a value
/// axis stating `crossesAt 2` or `crosses max` left the columns growing
/// from the floor and moved the value axis along the categories (pages
/// 1 and 2). An axis that states neither crosses at zero.
///
/// An axis of a scatter chart that states `c:crossBetween val="between"` stands half a unit under
/// the number it crosses at, as one between the first two categories does before the first; one stating
/// `midCat` or nothing stands at the number (PowerPoint 16.114,
/// `testing/powerpoint-probes/chart-drawing`, `scatters`).
pub(crate) fn baseline_value(scale: &AxisScale, crossing: Option<&ChartAxis<'_>>) -> f64 {
    let before = if stands_between(scale, crossing) {
        0.5
    } else {
        0.0
    };
    let value = match (
        crossing.and_then(|a| a.crosses),
        crossing.and_then(|a| a.crosses_at),
    ) {
        (_, Some(at)) => at - before,
        (Some(AxisCrosses::Max), _) => scale.max,
        (Some(AxisCrosses::Min), _) => scale.min,
        _ => -before,
    };
    // An axis stands inside the one it crosses: zero on a 150 to 220
    // value axis is its floor (`chart-look.pptx` slide 1).
    let (lo, hi) = (scale.min.min(scale.max), scale.max.max(scale.min));
    if lo <= hi {
        value.max(lo).min(hi)
    } else {
        value
    }
}

/// Whether `crossing`, an axis across one of numbers along `scale`, stands between two of them. A value
/// axis alone states that; the crossing on powers of a base is not moved.
pub(crate) fn stands_between(scale: &AxisScale, crossing: Option<&ChartAxis<'_>>) -> bool {
    scale.log_base.is_none()
        && crossing.and_then(|a| a.cross_between) == Some(CrossBetween::Between)
}

/// Where that crossing sits along the axis, clamped into its interval.
pub(crate) fn baseline_ratio(scale: &AxisScale, crossing: Option<&ChartAxis<'_>>) -> f64 {
    scale.ratio(baseline_value(scale, crossing)).clamp(0.0, 1.0)
}

/// How much of an axis from its end another still stands on that end.
const ON_THE_END: f64 = 0.0005;

/// Whether `axis` states that it stands at the far end of the axis it crosses.
pub(crate) fn crosses_at_far_end(axis: Option<&ChartAxis<'_>>) -> bool {
    axis.is_some_and(|a| a.crosses == Some(AxisCrosses::Max) && a.crosses_at.is_none())
}

/// Where `crossing` stands along the axis of `scale`, a share of it from its low end on the page, when
/// that is inside the plot: away from the end its numbers begin at, and not stated at the far one.
pub(crate) fn inside_ratio(scale: &AxisScale, crossing: Option<&ChartAxis<'_>>) -> Option<f64> {
    if crosses_at_far_end(crossing) {
        return None;
    }
    let ratio = baseline_ratio(scale, crossing);
    let from_low = if scale.reverse { 1.0 - ratio } else { ratio };
    (from_low > ON_THE_END).then_some(ratio)
}

#[cfg(test)]
mod tests;
