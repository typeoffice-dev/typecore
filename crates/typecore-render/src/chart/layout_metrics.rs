//! The distances a chart's automatic layout is built from, each as
//! PowerPoint for Mac drew it in the measurement its doc names. Lengths
//! are px at 96 dpi unless a doc says the figure is a share of a text
//! size. [`super::layout`] reads them; nothing here computes.

/// The gap between the plot area (with its labels and axis titles) and the
/// frame's edge, or the legend, or the chart title: 11 pt, on all four
/// sides. The plot of every chart probed ended exactly 11 pt in from the
/// frame's right edge (856.154 of 888 pt from a left edge at 20.846 pt),
/// and a plot with deleted axes, or a title box beside it, stood 11 pt in
/// from each edge (`testing/powerpoint-probes/chart-plot-area`).
pub(super) const INSET: f64 = 40.0 / 3.0 * 1.1;
/// The gap between the frame's edge and the chart title or the legend: 6 pt.
pub(super) const EDGE: f64 = 8.0;
/// A title box's padding around its text: 3 pt across, 1.5 pt down
/// (`testing/powerpoint-probes/chart-plot-area`: every box stood its text
/// plus 8 px wide and its line plus 4 px high).
pub(super) const TITLE_PAD_X: f64 = 4.0;
pub(super) const TITLE_PAD_Y: f64 = 2.0;
/// Between a legend at the top right corner and the plot under it, 5 pt, and what such a legend
/// lifts the plot's foot by, 6 pt; the plot beside a higher one starts the gap under its top
/// (`testing/powerpoint-probes/side-legend`).
pub(super) const TOP_RIGHT_GAP: f64 = 20.0 / 3.0;
pub(super) const TOP_RIGHT_LIFT: f64 = 8.0;
/// Where tick labels up the left side start, untitled: 6.5 pt in from the
/// frame, the plot standing their offset
/// ([`crate::chart::common::axis::names::side_label_offset`]) past the widest, in
/// every face and size of `testing/powerpoint-probes/chart-plot-area`.
pub(super) const SIDE_LABEL_LEFT: f64 = 26.0 / 3.0;
/// How far above the frame's top the top value label of an axis up the
/// side may stand: 5 pt. The plot's top stands half a label line below
/// that, and at the inset once that is higher: in PowerPoint 16.113.4 for
/// Mac (`testing/powerpoint-probes/chart-plot-area`) the plot's top stood
/// at the greater of 11 pt and 5 pt plus half the labels' single-line
/// extent, at 8 to 24 pt in Calibri, Arial, Times New Roman, Corbel,
/// Consolas, Aptos, Verdana, Cambria and Malgun Gothic, within 0.01 px.
pub(super) const SIDE_LABEL_TOP: f64 = 20.0 / 3.0;
/// The plot's foot over tick labels along the bottom stands their line
/// and two thirds of their ascent above this, 6.5 pt up the frame, and a
/// title beneath them adds [`LABEL_TITLE_GAP`] and its box. Measured in
/// PowerPoint 16.113.4 for Mac (`testing/powerpoint-probes/chart-plot-area`)
/// on column charts' categories and horizontal bar charts' values at 8 to
/// 24 pt in the nine faces [`SIDE_LABEL_TOP`] names, within 0.03 px; the
/// 10 pt Calibri readings the other bands under the plot were taken at
/// (a turned label, a level row, a second axis) stand on it.
pub(super) const BOTTOM_LABEL_FOOT: f64 = 26.0 / 3.0;
pub(super) const BOTTOM_LABEL_ASCENT_SHARE: f64 = 2.0 / 3.0;
pub(super) const LABEL_TITLE_GAP: f64 = 8.0;
/// What the second pair's value axis adds, 8 px (6 pt), when it stands on the side of the first
/// pair's labelled value axis: its line stands the first axis's labels band and this from the
/// plot, and the plot gives up the second axis's labels band and this as well. Measured in
/// PowerPoint 16.114 for Mac (`testing/powerpoint-probes/axis-readings`, `side-step`): the line
/// stood 20.92, 36.44 and 31.05 pt from the plot under first-axis labels of 10 pt two digits,
/// 18 pt two digits and 10 pt four digits, whatever the tick marks and line widths.
pub(super) const SECOND_AXIS_GAP: f64 = 8.0;
/// The most of the frame's side across it an axis title takes from the plot:
/// of the height for the title along the bottom, of the width for the one up
/// the left.
pub(super) const AXIS_TITLE_SHARE: f64 = 0.2;
