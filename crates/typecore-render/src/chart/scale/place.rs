//! A rectangle of the chart, the manual layout that moves a part of the chart, and what
//! an axis states of its labels.

use typecore_model::chart::{
    BuiltInUnit, ChartAxis, DisplayUnits, LayoutMode, ManualLayout, TickLabelPosition,
};

/// A rectangle in the chart's own pixel space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rect {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
}

impl Rect {
    /// The rectangle at `(x, y)`, `w` by `h`.
    pub(crate) const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    /// The smallest rectangle round this one and `other`.
    pub(crate) fn round_both(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        let right = (self.x + self.w).max(other.x + other.w);
        let foot = (self.y + self.h).max(other.y + other.h);
        Self::new(x, y, right - x, foot - y)
    }
}

/// Place a part of the chart where `<c:manualLayout>` says, given where
/// the automatic layout would have put it.
///
/// Each stated value is a fraction of the chart's frame. `edge` measures
/// from the frame's own edge; `factor`, which is the schema's default,
/// measures as an offset from the automatic position. A `w` or `h` in
/// `edge` mode is where the right or bottom edge sits, not a size
/// (measured in PowerPoint 16.113 for Mac: an inner plot area stating
/// x 0.1, y 0.2, w 0.6 and h 0.5 of a 960 x 540 px frame filled
/// 96, 108 to 576, 270).
pub(crate) fn resolve_layout(
    layout: Option<&ManualLayout>,
    chart_w: f64,
    chart_h: f64,
    auto: Rect,
) -> Rect {
    let Some(layout) = layout else {
        return auto;
    };
    let mut placed = auto;
    if let Some(x) = layout.x.filter(|v| v.is_finite()) {
        placed.x = match layout.x_mode {
            Some(LayoutMode::Edge) => chart_w * x,
            _ => auto.x + chart_w * x,
        };
    }
    if let Some(y) = layout.y.filter(|v| v.is_finite()) {
        placed.y = match layout.y_mode {
            Some(LayoutMode::Edge) => chart_h * y,
            _ => auto.y + chart_h * y,
        };
    }
    // A size in `factor` mode, the default, is that fraction of the
    // frame, not an offset from the automatic size: PowerPoint 16.113 for
    // Mac drew a legend of `w=0.25 h=0.3` 240 x 162 px in a 960 x 540 px
    // frame, and one of `w=0.2 h=0.2` 192 x 108 px.
    if let Some(w) = layout.width.filter(|v| v.is_finite()) {
        placed.w = match layout.width_mode {
            Some(LayoutMode::Edge) => chart_w * w - placed.x,
            _ => chart_w * w,
        };
    }
    if let Some(h) = layout.height.filter(|v| v.is_finite()) {
        placed.h = match layout.height_mode {
            Some(LayoutMode::Edge) => chart_h * h - placed.y,
            _ => chart_h * h,
        };
    }
    placed.w = placed.w.max(0.0);
    placed.h = placed.h.max(0.0);
    placed
}

/// The divisor `<c:dispUnits>` states, and the schema token (`ST_BuiltInUnit`) of the unit
/// whose name goes on the label beside the axis; a custom divisor and no unit name none.
pub(crate) fn display_unit(units: &DisplayUnits<'_>) -> (f64, Option<&'static str>) {
    if let Some(custom) = units.custom.filter(|v| *v > 0.0) {
        return (custom, None);
    }
    match units.built_in {
        Some(BuiltInUnit::Hundreds) => (1.0e2, Some("hundreds")),
        Some(BuiltInUnit::Thousands) => (1.0e3, Some("thousands")),
        Some(BuiltInUnit::TenThousands) => (1.0e4, Some("tenThousands")),
        Some(BuiltInUnit::HundredThousands) => (1.0e5, Some("hundredThousands")),
        Some(BuiltInUnit::Millions) => (1.0e6, Some("millions")),
        Some(BuiltInUnit::TenMillions) => (1.0e7, Some("tenMillions")),
        Some(BuiltInUnit::HundredMillions) => (1.0e8, Some("hundredMillions")),
        Some(BuiltInUnit::Billions) => (1.0e9, Some("billions")),
        Some(BuiltInUnit::Trillions) => (1.0e12, Some("trillions")),
        None => (1.0, None),
    }
}

/// Whether the axis draws its own line, tick marks and labels at all.
///
/// An axis element that states no `<c:delete>` is deleted: PowerPoint
/// draws such an axis's gridlines and title and none of its line, tick
/// marks or labels (measured in PowerPoint for Mac 16.113 on a stacked
/// column chart whose two axes left `c:delete` out; stating
/// `<c:delete val="0"/>` brought the labels back and stating
/// `<c:tickLblPos>` did not). A chart with no axis element at all draws
/// the axis it implies.
pub(crate) fn axis_is_deleted(axis: Option<&ChartAxis<'_>>) -> bool {
    axis.is_some_and(|a| a.delete.unwrap_or(true))
}

/// `value` where `axis` has a place for it, else not a number ([`super::AxisScale::place`]), for an axis whose
/// scale is not known yet.
pub(crate) fn on_axis(axis: Option<&ChartAxis<'_>>, value: f64) -> f64 {
    let base = axis.and_then(|axis| axis.log_base);
    if base.is_some_and(|base| base > 1.0) && value <= 0.0 {
        f64::NAN
    } else {
        value
    }
}

/// Where the axis's labels sit; `None` means the source stated nothing,
/// and the labels keep their place beside the axis.
pub(crate) fn tick_label_position(axis: Option<&ChartAxis<'_>>) -> Option<TickLabelPosition> {
    axis.and_then(|a| a.tick_label_position)
}

/// Whether the label for tick number `index` is drawn, given
/// `<c:tickLblSkip>`.
pub(crate) fn draws_nth(index: usize, skip: Option<u32>) -> bool {
    match skip {
        Some(n) if n > 1 => index.is_multiple_of(n as usize),
        _ => true,
    }
}
