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
/// Between a top legend and the plot below it, and between the foot of
/// the plot's labels and a bottom legend: 11.085 pt.
pub(super) const LEGEND_GAP: f64 = 14.781;
/// Between a right legend and the plot's right edge: 11.39 pt.
pub(super) const LEGEND_GAP_RIGHT: f64 = 15.19;
/// Between a top-right legend and the plot below it: 5 pt; such a legend
/// also lifts the plot's bottom edge by 6 pt.
pub(super) const TOP_RIGHT_GAP: f64 = 6.7;
pub(super) const TOP_RIGHT_LIFT: f64 = 8.1;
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
/// A legend entry's key and the room before its text: 12.8 pt, and 13 pt
/// more for a line series' longer key (15.6 pt more in a row).
pub(super) const LEGEND_KEY: f64 = 17.1;
pub(super) const LEGEND_LINE_KEY_COLUMN: f64 = 17.4;
pub(super) const LEGEND_LINE_KEY_ROW: f64 = 20.8;
/// A legend's padding after its longest text.
pub(super) const LEGEND_PAD_RIGHT: f64 = 5.0;
/// A legend row is its text's line plus 7.86 px tall: 24.1 px at 10 pt,
/// 27.5 at 12 and 33.6 at 16 in PowerPoint 16.113 for Mac
/// (`chart-text.pptx` slide 15).
pub(super) const LEGEND_ROW_PAD: f64 = 7.86;
/// The line height over the size that row stands on: Calibri's
/// `usWinAscent` plus `usWinDescent` over its em.
pub(super) const LEGEND_ROW_LINE: f64 = 1.2207;
/// A row legend given a box by its manual layout: each entry is as wide as
/// the widest, plus 15.5 pt, and its text sits 16.3 pt into its cell.
pub(super) const LEGEND_ROW_EXTRA: f64 = 20.6;
pub(super) const LEGEND_ROW_TEXT: f64 = 21.7;
/// The top of a legend's first text below the legend's top.
pub(crate) const LEGEND_TEXT_TOP: f64 = 3.5;

/// A display-unit label beside a side axis: the room it adds to the
/// label band beyond its own extent (9.3 pt), the gap between it and the
/// tick labels (2.7 pt), and how far below the plot's top its upper end
/// stands (3.1 pt). Measured in PowerPoint 16.113.4 for Mac on
/// `chart-layout.pptx` slide 1: a `custUnit` label at 10 pt Calibri bold
/// moved the value labels 21.2 pt right for its 12.2 pt line and an
/// 18 pt Arial one 29.7 pt for its 20.1 pt line, each label's line
/// starting 13.1 pt in from the frame, 2.5 to 2.9 pt before the labels,
/// its upper end 14.1 pt down the frame where the plot's top stood at
/// 11 pt. A label moved by its own layout kept that room.
pub(super) const UNIT_LABEL_ROOM: f64 = 12.4;
pub(super) const UNIT_LABEL_GAP: f64 = 3.6;
pub(super) const UNIT_LABEL_TOP: f64 = 4.1;
/// A display-unit label under an axis along the bottom: the room it adds
/// to the label band beyond its own line (12.8 pt), the gap between the
/// tick labels' line and its own (4.67 pt), and how far its right end
/// stops short of the plot's right edge (3 pt). Measured on the same
/// page's bar chart, whose value labels stood 12.8 pt higher than its
/// 13.3 pt label line alone accounts for.
pub(super) const UNIT_LABEL_BELOW_ROOM: f64 = 17.1;
pub(super) const UNIT_LABEL_BELOW_GAP: f64 = 6.2;
pub(super) const UNIT_LABEL_END: f64 = 4.0;
