//! What the chart's parts share: tick marks and their lengths, units, axis text, values,
//! colours, the legend and data labels (SlideGlance 1's chart `common.rs`).

pub(crate) mod axis;
pub(crate) mod blanks;
pub(crate) mod breaks;
pub(crate) mod colors;
pub(crate) mod drawn_label;
pub(crate) mod effects;
pub(crate) mod label_key;
pub(crate) mod labels;
pub(crate) mod legend;
pub(crate) mod line;
pub(crate) mod smooth;
pub(crate) mod stroke;
pub(crate) mod values;
pub(crate) mod within;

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

/// Points to pixels at the renderer's 96 dpi.
pub(crate) fn pt_px(pt: f64) -> f64 {
    pt * 96.0 / 72.0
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
