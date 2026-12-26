//! Where the axes of a 3D chart cross one another, and where `c:tickLblPos` stands their names.
//!
//! Each axis crosses another where the axis itself states (`c:crosses`, `c:crossesAt`): the values'
//! somewhere along the categories, the categories' and the series' each somewhere along the
//! values. An axis turned over (`c:orientation` `maxMin`) takes what crosses it at its low end to the
//! box's far one (`testing/powerpoint-probes/chart-3d`, `axes` slides 1 to 18, 41 to 45, `crossed`).

use typecore_model::chart::{AxisCrosses, ChartAxis, TickLabelPosition};

use crate::chart::cartesian::axes::{category_reversed, category_share};
use crate::chart::context::Chart;
use crate::chart::scale::{AxisScale, baseline_ratio, tick_label_position};

/// A share of the box this near one of its ends stands at the end.
const AT_END: f64 = 0.0005;

/// Where an axis stands along the one it crosses, as a share of the box: its line with its marks,
/// and its names.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Crossing {
    pub line: f64,
    pub names: f64,
    /// The low end of the one it crosses.
    pub low: f64,
}

impl Crossing {
    /// `axis` crossing another at `line`, whose low end stands at `low` of the box.
    fn of(axis: Option<&ChartAxis<'_>>, line: f64, low: f64) -> Self {
        let line = if line < AT_END {
            0.0
        } else if line > 1.0 - AT_END {
            1.0
        } else {
            line
        };
        let names = match tick_label_position(axis) {
            Some(TickLabelPosition::Low) => low,
            Some(TickLabelPosition::High) => 1.0 - low,
            _ => line,
        };
        Self { line, names, low }
    }

    /// Whether the axis stands with its names at the box's low end, as one that states nothing does.
    pub(super) fn plain(&self) -> bool {
        self.line == 0.0 && self.names == 0.0
    }
}

/// Where the axes of a box stand: the one up it across it, from its left, and the one across it and
/// the one into its depth up it, from its floor.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Crossings {
    pub upright: Crossing,
    pub level: Crossing,
    pub receding: Crossing,
}

impl Crossings {
    /// The crossings of `chart`, its values along `scale`, across the box where they run so
    /// (`horizontal`).
    pub(super) fn of(chart: &Chart<'_, '_>, scale: &AxisScale, horizontal: bool) -> Self {
        let far = |turned: bool| if turned { 1.0 } else { 0.0 };
        let on_values = |axis: Option<&ChartAxis<'_>>| {
            Crossing::of(axis, baseline_ratio(scale, axis), far(scale.reverse))
        };
        let value = chart.value_axis.as_ref();
        let turned = category_reversed(chart);
        let stated = value.and_then(|axis| axis.crosses_at);
        let at = match stated.filter(|at| at.is_finite()) {
            Some(at) => category_share(chart, at),
            None if value.and_then(|axis| axis.crosses) == Some(AxisCrosses::Max) => far(!turned),
            None => far(turned),
        };
        let values = Crossing::of(value, at, far(turned));
        let categories = on_values(chart.category_axis.as_ref());
        if horizontal {
            Self {
                upright: categories,
                level: values,
                receding: Crossing::default(),
            }
        } else {
            Self {
                upright: values,
                level: categories,
                receding: on_values(chart.series_axis.as_ref()),
            }
        }
    }
}
