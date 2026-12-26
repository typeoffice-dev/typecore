//! What the chart's parts share: tick marks and their lengths, units, axis text, values,
//! colours, the legend and data labels (SlideGlance 1's chart `common.rs`).

pub(crate) mod axis;
pub(crate) mod bars;
pub(crate) mod colors;
pub(crate) mod drawn_label;
pub(crate) mod label_key;
pub(crate) mod labels;
pub(crate) mod legend;
pub(crate) mod smooth;
pub(crate) mod values;

use typecore_model::chart::{ChartAxis, TickMark};

pub(crate) use values::value_text;

use crate::chart::scale::display_unit;

/// What `c:dispUnits` divides `axis`'s labels by: 1 where it states none, or states a
/// divisor that is not positive.
pub(crate) fn unit_divisor(axis: Option<&ChartAxis<'_>>) -> f64 {
    axis.and_then(|a| a.display_units.as_ref())
        .map(|u| display_unit(u).0)
        .filter(|d| *d > 0.0)
        .unwrap_or(1.0)
}

/// The tick mark an axis that states no `c:majorTickMark` or `c:minorTickMark` draws:
/// `cross`, the schema's default. PowerPoint for Mac 16.113 drew both marks across the
/// axis line on value axes that stated neither, the minor ones a fifth of a unit apart.
pub(crate) const UNSTATED_TICK_MARK: TickMark = TickMark::Cross;

/// How far, in points, a major tick mark runs on each side it is drawn on. PowerPoint
/// 16.113 for Mac drew `out` marks 3.17 pt long and `cross` marks 6.35 pt across, on
/// category and value axes, under no `c:style` and style 26 and under first line styles of
/// 0.75 and 2 pt.
pub(crate) const MAJOR_TICK_PT: f64 = 3.17;

/// How far, in points, a minor tick mark runs on each side it is drawn on: a `cross` minor
/// mark came out 4.76 pt across in the same measurement, three quarters of a major one.
pub(crate) const MINOR_TICK_PT: f64 = 2.38;

/// Points to pixels at the renderer's 96 dpi.
pub(crate) fn pt_px(pt: f64) -> f64 {
    pt * 96.0 / 72.0
}

/// How long, px, a major tick mark runs inside and outside the axis.
pub(crate) fn tick_lengths(mark: TickMark) -> (f64, f64) {
    tick_extent(mark, pt_px(MAJOR_TICK_PT))
}

/// How long, px, a minor tick mark runs inside and outside the axis.
pub(crate) fn minor_tick_lengths(mark: TickMark) -> (f64, f64) {
    tick_extent(mark, pt_px(MINOR_TICK_PT))
}

/// How long, px, a tick mark `length` px long on each side it is drawn on runs inside and outside
/// the axis.
pub(crate) fn tick_extent(mark: TickMark, length: f64) -> (f64, f64) {
    let inside = if matches!(mark, TickMark::In | TickMark::Cross) {
        length
    } else {
        0.0
    };
    let outside = if matches!(mark, TickMark::Out | TickMark::Cross) {
        length
    } else {
        0.0
    };
    (inside, outside)
}
