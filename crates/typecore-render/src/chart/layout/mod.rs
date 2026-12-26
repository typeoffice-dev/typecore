//! Where a chart's automatic layout puts the plot area, the legend, the chart title and the
//! axis titles inside the chart frame.
//!
//! Every figure here was measured in PowerPoint 16.113 for Mac: 174 charts (column, bar,
//! line, area, pie and scatter; 960 x 540, 480 x 288, 640 x 480 and 320 x 320 px frames;
//! legend absent or at each of the five positions; chart title and axis titles present or
//! absent; axes shown or deleted; plot areas with and without a manual layout) were saved as
//! PDF and the plot area, legend and title boxes read back from their fills. The distances
//! did not scale with the frame, so they are fixed lengths; the room titles and tick labels
//! take follows their size and their face's vertical metrics, measured on the charts of
//! `testing/powerpoint-probes/chart-plot-area` in Latin and East Asian faces.

pub(crate) mod axes;
mod bands;
pub(crate) mod legend;
pub(crate) mod sides;
mod turned;

use typecore_model::chart::{
    AxisGroup, BarDirection, ChartType, LegendPosition, TickLabelPosition,
};

use self::axes::{
    LEVEL_ROOM_TRIM, LEVEL_SIDE_GAP, SOLID_LABEL_SCALE, labels_drawn, unit_label_placed,
};
use self::bands::{Bands, SecondBand, legend_box, manual_plot, title_gap};
use self::legend::legend_metrics;
use self::sides::{axis_sides, is_round, second_axis_sides};
use self::turned::{Flat, Turned};
use crate::chart::cartesian::axes::{
    category_axis_inside_in, fitted_labels, scatter_axes_inside, value_axis_inside,
};
use crate::chart::cartesian::scatter::scatter_scales;
use crate::chart::common::axis::{TURNED_LABEL_BAND_EXTRA, axis_text};
use crate::chart::common::unit_divisor;
use crate::chart::common::values::value_text;
use crate::chart::context::Chart;
use crate::chart::layout_metrics::{
    AXIS_TITLE_SHARE, BOTTOM_LABEL_ASCENT_SHARE, BOTTOM_LABEL_FOOT, EDGE, INSET, LABEL_TITLE_GAP,
    LEGEND_GAP, LEGEND_GAP_RIGHT, SECOND_AXIS_GAP, SIDE_LABEL_LEFT, SIDE_LABEL_TOP, TOP_RIGHT_GAP,
    TOP_RIGHT_LIFT, UNIT_LABEL_BELOW_GAP, UNIT_LABEL_BELOW_ROOM, UNIT_LABEL_END, UNIT_LABEL_GAP,
    UNIT_LABEL_ROOM, UNIT_LABEL_TOP,
};
use crate::chart::levels::{MAX_LEVELS, level_rows};
use crate::chart::scale::{Rect, resolve_layout, tick_label_position};
use crate::chart::table::{TABLE_FOOT_MARGIN, TABLE_MARGIN, table_room};
use crate::chart::text::{UnitLabel, unit_label};
use crate::error::RenderError;

/// Where the second pair's value axis stands, px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SecondAxisPlace {
    /// The line stands on the plot's right edge.
    pub right: bool,
    /// How far the line stands out from the plot's edge: the first pair's labels band and
    /// [`SECOND_AXIS_GAP`] where that axis stands on the same side with labels, else nothing.
    pub step: f64,
    /// The labels stand on the plot's right.
    pub labels_right: bool,
    /// How far out from the plot's edge the line the labels stand beside would stand.
    pub label_step: f64,
    /// How far across the plot, 0 to 1 from its left edge, the line stands when the axis
    /// crosses a category inside the plot.
    pub inside: Option<f64>,
}

impl Default for SecondAxisPlace {
    fn default() -> Self {
        Self {
            right: true,
            step: 0.0,
            labels_right: true,
            label_step: 0.0,
            inside: None,
        }
    }
}

/// What stands on one side of the plot beyond the first axis's own band.
struct SideStack {
    /// The first axis's labels band there, without its title's gap.
    first_labels: f64,
    /// The second axis's labels band there.
    labels: f64,
    /// Labels stand there, so a gap stands between each title and them.
    labelled: bool,
    /// All the room the second axis takes there.
    room: f64,
}

/// Where the automatic layout puts each part, in px from the frame's top-left.
#[derive(Debug, Clone)]
pub(crate) struct ChartLayout {
    /// The plot area inside its axis labels: the rectangle gridlines span.
    pub plot: Rect,
    /// The legend's box, before a manual layout moves it.
    pub legend: Option<Rect>,
    /// The chart title's box.
    pub title: Option<Rect>,
    /// The box of the title of the axis up the left side.
    pub left_title: Option<Rect>,
    /// The box of the title of the axis along the bottom.
    pub bottom_title: Option<Rect>,
    /// The box of the title of the second pair's value axis, on the side it stands on.
    pub second_title: Option<Rect>,
    /// The box of the title of a 3D chart's axis into the depth.
    pub receding_title: Option<Rect>,
    /// Which side the second pair's value axis stands on and how far from the plot.
    pub second_axis: SecondAxisPlace,
    /// The value axes' display-unit labels and their line boxes, turned with the text.
    pub unit_labels: Vec<(UnitLabel, Rect)>,
}

/// The chart's automatic layout inside a `w` x `h` frame, with a manual plot area layout
/// applied.
#[allow(clippy::too_many_lines)]
pub(crate) fn chart_layout(
    chart: &Chart<'_, '_>,
    w: f64,
    h: f64,
) -> Result<ChartLayout, RenderError> {
    let mut top_base = 0.0;
    let title = match chart.shown_title() {
        Some(t) => {
            let typed = chart.chart_title_text(&t, w)?;
            // A title of East Asian characters stands lower in its box and takes that much
            // more room.
            let (tw, th) = chart.title_box(&typed);
            let th = th + chart.baseline_extra(&typed);
            // A title stated over the plot takes no room: PowerPoint 16.113 for Mac placed
            // the plot and the legend of a column chart and a pie whose title stated
            // `c:overlay val="1"` exactly where it placed them with no title.
            if chart.title_overlay != Some(true) {
                top_base = EDGE + th;
            }
            Some(Rect::new((w - tw) / 2.0, EDGE, tw, th))
        }
        None => None,
    };
    let mut left = INSET;
    let mut right = w - INSET;
    let mut top = top_base + INSET;
    let mut bottom = h - INSET;

    let mut legend_placed = None;
    if let (Some(legend), Some((_, lw, lh))) = (chart.legend.as_ref(), legend_metrics(chart)?) {
        let placed = legend_box(legend.position, w, h, top_base, lw, lh);
        // Only `c:overlay val="0"` sets the legend beside the plot. An overlay stated true,
        // or left out (`CT_Boolean` defaults to true), draws it over the plot, which keeps
        // the legend's room (measured in PowerPoint 16.113 for Mac: a bottom, right or top
        // legend with no `c:overlay` left the plot exactly where no legend did).
        if legend.overlay == Some(false) {
            match legend.position {
                LegendPosition::R => right = placed.x - LEGEND_GAP_RIGHT,
                LegendPosition::L => left = placed.x + placed.w + INSET,
                LegendPosition::T => top = placed.y + placed.h + LEGEND_GAP,
                LegendPosition::B => bottom = placed.y - LEGEND_GAP,
                LegendPosition::Tr => {
                    right = placed.x - INSET;
                    top = placed.y + placed.h + TOP_RIGHT_GAP;
                    bottom -= TOP_RIGHT_LIFT;
                }
            }
        }
        legend_placed = Some(placed);
    }

    if is_round(chart) {
        let region = resolve_layout(
            chart.plot_area_layout.as_ref(),
            w,
            h,
            Rect::new(left, top, (right - left).max(0.0), (bottom - top).max(0.0)),
        );
        let kept = chart.round_label_scale();
        // A 3D pie is a tilted disc fitted into the whole region (`chart-3d`, `kinds` page
        // 4: PowerPoint 16.114 drew it 516 pt wide in a 611 by 297 pt plot), less the labels'
        // room up and across.
        let (pw, ph) = if chart.three_d {
            let across = if kept < 1.0 { SOLID_LABEL_SCALE } else { 1.0 };
            (region.w * across, region.h * kept)
        } else {
            let side = region.w.min(region.h) * kept;
            (side, side)
        };
        return Ok(ChartLayout {
            plot: Rect::new(
                region.x + (region.w - pw) / 2.0,
                region.y + (region.h - ph) / 2.0,
                pw,
                ph,
            ),
            legend: legend_placed,
            title,
            left_title: None,
            bottom_title: None,
            second_title: None,
            receding_title: None,
            second_axis: SecondAxisPlace::default(),
            unit_labels: Vec::new(),
        });
    }

    // A horizontal bar chart runs its category axis up the left side and its value axis
    // along the bottom.
    let bar = matches!(chart.bar_direction, Some(BarDirection::Bar));
    let (left_axis, bottom_axis) = if bar {
        (chart.category_axis.as_ref(), chart.value_axis.as_ref())
    } else {
        (chart.value_axis.as_ref(), chart.category_axis.as_ref())
    };
    let scatter = matches!(chart.chart_type, ChartType::Scatter | ChartType::Bubble);
    let left_is_value = !bar || scatter;
    let bottom_is_value = bar || scatter;

    // Axis titles take the outermost room, then the labels.
    let left_title_size = match left_axis.and_then(|a| a.title.as_ref().map(|t| (a, t))) {
        Some((a, t)) => Some(chart.side_title_extent(a, t, (w, h), true)?),
        None => None,
    };
    let bottom_title_size = match bottom_axis.and_then(|a| a.title.as_ref().map(|t| (a, t))) {
        Some((a, t)) => Some(chart.side_title_extent(a, t, (w, h), false)?),
        None => None,
    };
    let outer = Rect::new(left, top, right - left, bottom - top);
    let sides = axis_sides(chart);
    // A scatter axis stating `crossesAt` above its crossing axis's low end keeps its labels
    // inside the plot, so the frame holds no band for them; nor does a category axis
    // standing inside its plot.
    let scatter_inside = matches!(chart.chart_type, ChartType::Scatter);
    let (mut y_axis_inside, mut x_axis_inside) = if scatter_inside {
        scatter_axes_inside(chart, outer.w, outer.h)?
    } else {
        (false, false)
    };
    // Its labels stay under the plot (`low`) or go over it (`high`) when the axis states
    // so, which keeps the band they need.
    let mut labels_over = false;
    if !scatter && category_axis_inside_in(chart, outer.w, outer.h)? {
        let position = tick_label_position(chart.category_axis.as_ref());
        if bar {
            y_axis_inside = !matches!(
                position,
                Some(TickLabelPosition::Low | TickLabelPosition::High)
            );
        } else {
            x_axis_inside = position != Some(TickLabelPosition::Low);
            labels_over = position == Some(TickLabelPosition::High);
        }
    }
    // A value axis standing inside the plot keeps its labels beside it there, so the frame
    // holds no band for them.
    if !scatter
        && !bar
        && value_axis_inside(chart).is_some()
        && tick_label_position(chart.value_axis.as_ref()) != Some(TickLabelPosition::Low)
        && tick_label_position(chart.value_axis.as_ref()) != Some(TickLabelPosition::High)
    {
        y_axis_inside = true;
    }
    let mut bands = Bands {
        sides,
        ..Bands::default()
    };
    // An axis title takes at most a fifth of the frame's side across it, and a box of one
    // line taller than that runs past the inset ([`Chart::axis_title_turned`] keeps no more
    // lines than fit; `testing/powerpoint-probes/chart-plot-area`: 32 pt Latin titles in
    // Malgun Gothic and Meiryo, boxes of 77.8 and 87.2 px, stood the plot's foot 76.8 px
    // over the inset in a 384 px high frame, and 48 pt Malgun Gothic and 72 pt Calibri
    // titles up the left, boxes of 114.7 and 121.2 px, its left edge 96 px past it in a
    // 480 px wide one).
    if let Some((_, th)) = left_title_size {
        bands.left_title = th.min(AXIS_TITLE_SHARE * w);
    }
    if let Some((_, th)) = bottom_title_size {
        bands.bottom_title = th.min(AXIS_TITLE_SHARE * h);
    }
    // The first axis's labels band without the gap a title adds.
    let mut first_band = 0.0;
    if let Some(axis) = left_axis.filter(|a| labels_drawn(Some(a))) {
        bands.left_labels_high = tick_label_position(Some(axis)) == Some(TickLabelPosition::High);
        let (lw, _) = chart.side_label_extent(axis, left_is_value, outer.h, false)?;
        if !y_axis_inside {
            // The labels start [`SIDE_LABEL_LEFT`] in from the frame where the plot would
            // start at the inset, and the plot stands their offset past the widest.
            first_band = lw + SIDE_LABEL_LEFT - INSET + axis_text(chart, Some(axis))?.side_offset();
            bands.left_labels = first_band + title_gap(left_title_size.is_some());
        }
    }
    if let Some(axis) = bottom_axis.filter(|a| labels_drawn(Some(a))) {
        let (lw, mut lh) = chart.side_label_extent(axis, bottom_is_value, outer.w, true)?;
        // Category labels turned about their anchors hang lower than level ones: their
        // turned box is as high as its widest label is long.
        let slot = (outer.w - bands.left_title - bands.left_labels).max(0.0)
            / chart.categories.len().max(1) as f64;
        let text = if bottom_is_value {
            axis_text(chart, Some(axis))?
        } else {
            fitted_labels(chart, axis_text(chart, Some(axis))?, slot)
        };
        let turned = !bottom_is_value && text.turn.abs() > f64::EPSILON;
        if turned {
            lh = text
                .extent_of(chart, chart.categories.iter().map(String::as_str))
                .1;
        }
        // Category and value labels alike ([`BOTTOM_LABEL_FOOT`]).
        let below = BOTTOM_LABEL_ASCENT_SHARE
            * chart.body_metrics(axis.text_properties).ascent
            * chart.body_size_px(axis.text_properties);
        let band = lh + below + BOTTOM_LABEL_FOOT - INSET
            + if turned { TURNED_LABEL_BAND_EXTRA } else { 0.0 }
            + title_gap(bottom_title_size.is_some())
            + text.offset;
        if labels_over {
            bands.top_labels = band;
        } else if !x_axis_inside {
            bands.bottom_labels = band;
        }
        // A value axis along the bottom centres its last label on the plot's right edge,
        // and the plot gives up half of it.
        if bottom_is_value {
            bands.right_overhang = lw / 2.0;
        }
    }
    // The category axis of a second pair of axes, drawn, stands under the first one's
    // labels as an axis of its own with a band of its own (`chart-combo.pptx` slide 3: its
    // line stood one label band below the first axis's, which took the plot's height from
    // the frame's foot).
    if !bar
        && let Some(axis) = chart
            .secondary_category_axis
            .as_ref()
            .filter(|a| labels_drawn(Some(a)))
    {
        bands.bottom_labels += chart.second_axis_step(axis);
    }
    // A display-unit label takes room beyond its axis's labels.
    let left_unit = match left_axis.filter(|a| left_is_value && labels_drawn(Some(a))) {
        Some(a) => unit_label(chart, a, true)?,
        None => None,
    };
    if let Some(label) = &left_unit {
        bands.left_labels += chart.unit_label_extent(label).0 + UNIT_LABEL_ROOM;
    }
    let bottom_unit = match bottom_axis.filter(|a| bottom_is_value && labels_drawn(Some(a))) {
        Some(a) => unit_label(chart, a, false)?,
        None => None,
    };
    if let Some(label) = &bottom_unit {
        bands.bottom_labels += chart.unit_label_extent(label).1 + UNIT_LABEL_BELOW_ROOM;
    }
    // A data table takes the category labels' place under the plot, and the plot starts
    // where its key column ends; the outer levels of a multi-level axis add rows under the
    // labels.
    let table = if !bar && !scatter {
        table_room(chart)?
    } else {
        None
    };
    if let Some(m) = &table {
        bands.bottom_labels =
            m.height() - TABLE_FOOT_MARGIN + title_gap(bottom_title_size.is_some());
        bands.left_labels = bands.left_labels.max(TABLE_MARGIN + m.key);
    } else if bar && !scatter && level_rows(chart) > 0 {
        // The outer levels of a horizontal bar chart's categories stand in rows left of the
        // leaf labels (`chart-combo.pptx` slide 14: the axis stood 29.5 px further in for
        // one outer level of 26 px).
        if let Some(axis) = left_axis.filter(|a| labels_drawn(Some(a))) {
            bands.left_labels += level_rows(chart) as f64 * chart.level_step(axis) + LEVEL_SIDE_GAP;
        }
    } else if !bar
        && !scatter
        && !chart.category_levels.is_empty()
        && let Some(axis) = bottom_axis.filter(|a| labels_drawn(Some(a)))
    {
        let rows = level_rows(chart);
        if rows > 0 {
            bands.bottom_labels += rows as f64 * chart.level_step(axis) - LEVEL_ROOM_TRIM;
        } else {
            let outer = chart.category_levels.len().min(MAX_LEVELS);
            bands.bottom_labels += outer as f64 * chart.flattened_level_line(axis);
        }
    }
    if !bottom_is_value && let Some(axis) = bottom_axis.filter(|a| labels_drawn(Some(a))) {
        (bands.edge_left, bands.edge_right) = chart.end_label_halves(axis)?;
    }
    // With a scatter chart's Y axis inside the plot nothing stands left of it, and the X
    // axis's first label centres on its left edge. The same holds for a bar chart whose
    // category axis stands inside the plot: the value axis's first label centres on the
    // plot's left edge (`chart-cross.pptx` slide 14: the plot began at the inset plus half
    // of "0").
    if bar
        && !scatter
        && y_axis_inside
        && let Some(axis) = bottom_axis.filter(|a| labels_drawn(Some(a)))
    {
        let texts = chart.value_scale_texts(axis, outer.w, true)?;
        if let Some(first) = texts.and_then(|t| t.first().cloned()) {
            bands.edge_left = chart.label_extent_of(axis, &[first])?.0 / 2.0;
        }
    }
    if scatter_inside
        && y_axis_inside
        && let Some(axis) = bottom_axis.filter(|a| labels_drawn(Some(a)))
    {
        let (x_scale, _) = scatter_scales(chart, outer.w, outer.h)?;
        let format = axis.number_format.as_ref().map(|f| f.format_code.as_str());
        let divisor = unit_divisor(Some(axis));
        if let Some(first) = x_scale.ticks.first() {
            let text = value_text(first / divisor, format);
            bands.edge_left = chart.label_extent_of(axis, &[text])?.0 / 2.0;
        }
    }
    // A 3D chart's axes stand on the sides of the page its box turns them to; a data table keeps
    // its place under a flat plot's foot.
    let turned = if table.is_none() {
        let flat = Flat {
            upright: left_axis,
            level: bottom_axis,
            upright_title: left_title_size,
            level_title: bottom_title_size,
            frame: (w, h),
            outer,
        };
        Turned::fit(chart, &flat, &mut bands)?
    } else {
        None
    };
    // The second pair's value axis lays its labels and its title out as the axis up the left
    // does, on the side it stands on ([`second_axis_right`]): the title's box stands against
    // the frame's inset, capped at a fifth of the width, and the labels' band between it and
    // the plot is the left one's. PowerPoint 16.114 for Mac
    // (`testing/powerpoint-probes/chart-plot-area`, `right-title` and `right-title-narrow`)
    // ended the plot 27.89 px before a 10 pt Calibri label band under titles of 10 to 32 pt,
    // as it started it after the same band up the left, against the title's box where the
    // axis drew no labels, and kept three 32 pt lines of a title of four, one of two in a
    // 480 px frame; a 72 pt line's box (121.2 px) stood its band at 96 px and ran past the
    // frame.
    //
    // Beside the first pair's value axis, on the same side, the second pair's stands between
    // that axis's labels and its own, and the two titles stand outside both, the second
    // outermost (`axis-readings`, `side-room` and `side-step`): the plot gave up the first
    // axis's band, the second one's and [`SECOND_AXIS_GAP`], and a title and its gap for
    // each axis titled.
    let second_axis = chart.secondary_value_axis.as_ref();
    let second_title_size = match second_axis.and_then(|a| a.title.as_ref().map(|t| (a, t))) {
        Some((a, t)) => Some(chart.side_title_extent(a, t, (w, h), true)?),
        None => None,
    };
    let mut second_labels = 0.0;
    if let Some(axis) = second_axis.filter(|a| labels_drawn(Some(a))) {
        let texts =
            chart.label_texts_of(axis, true, &|s| s.axis_group == Some(AxisGroup::Secondary));
        let (lw, _) = chart.label_extent_of(axis, &texts)?;
        second_labels = lw + SIDE_LABEL_LEFT - INSET + axis_text(chart, Some(axis))?.side_offset();
    }
    let second_sides = second_axis_sides(chart);
    let title_right = if second_sides.inside.is_some() {
        second_sides.labels_right
    } else {
        second_sides.line_right
    };
    let second_title_band = second_title_size.map_or(0.0, |(_, th)| th.min(AXIS_TITLE_SHARE * w));
    // What stands on one side of the plot, outward from it: the first axis's labels, the
    // second axis's labels (8 px further out where the first axis's stand there too), a gap
    // between each title and the labels inside it, and the titles, the first axis's nearer.
    // An axis crossing a category near the plot's low edge has its labels run past the edge:
    // the plot gives up what they overhang, a labels band and 1.5 pt less the line's distance
    // from the edge (`side-at`, `side-at2`: a crossing at 1.01 of five categories stood the
    // plot 19.7 pt in, 1.5 and further none).
    let first_beside_labels = second_axis.is_some()
        && sides.vertical_right == second_sides.labels_right
        && !bands.left_labels_high
        && first_band > 0.0;
    let overhang = match second_sides.inside {
        Some(across) if second_labels > 0.0 => {
            let reach = second_labels
                + if first_beside_labels {
                    SECOND_AXIS_GAP
                } else {
                    0.0
                };
            let along = if second_sides.labels_right {
                1.0 - across
            } else {
                across
            };
            let base_w = bands.inner(outer, true).w;
            ((reach - along * base_w) / (1.0 - along).max(f64::EPSILON)).max(0.0)
        }
        _ => 0.0,
    };
    let side_stack = |right: bool| {
        let first_here =
            second_axis.is_some() && sides.vertical_right == right && !bands.left_labels_high;
        let first_labels = if first_here { first_band } else { 0.0 };
        let labels_here = second_labels > 0.0
            && second_sides.labels_right == right
            && (second_sides.inside.is_none() || overhang > 0.0);
        let title_here = second_title_size.is_some() && title_right == right;
        let stacked = first_labels > 0.0 && labels_here;
        let labels = if !labels_here {
            0.0
        } else if second_sides.inside.is_some() {
            overhang
        } else {
            second_labels + if stacked { SECOND_AXIS_GAP } else { 0.0 }
        };
        let first_titled = first_here && left_title_size.is_some();
        let titles = usize::from(title_here) + usize::from(first_titled);
        // The first axis's band holds its own title's gap.
        let held = usize::from(first_labels > 0.0 && first_titled);
        let labelled = labels_here || first_labels > 0.0;
        let gaps = if labelled {
            titles.saturating_sub(held)
        } else {
            0
        };
        SideStack {
            first_labels,
            labels,
            labelled,
            room: labels
                + if title_here { second_title_band } else { 0.0 }
                + gaps as f64 * LABEL_TITLE_GAP,
        }
    };
    let (left_stack, right_stack) = (side_stack(false), side_stack(true));
    bands.second = SecondBand {
        left: left_stack.room,
        right: right_stack.room,
    };
    // The second axis's line stands the first axis's band out from the plot where its own
    // labels stand there beside it; labels across the plot stand where a line that far out
    // would have them.
    let first_step = |stack: &SideStack| {
        if stack.first_labels > 0.0 {
            first_band + SECOND_AXIS_GAP
        } else {
            0.0
        }
    };
    let own_stack = if second_sides.line_right {
        &right_stack
    } else {
        &left_stack
    };
    let label_stack = if second_sides.labels_right {
        &right_stack
    } else {
        &left_stack
    };
    let second_step = if second_sides.inside.is_none()
        && !second_sides.flush
        && second_sides.labels_right == second_sides.line_right
    {
        first_step(own_stack)
    } else {
        0.0
    };
    let label_step = if second_sides.inside.is_some() || second_sides.flush {
        0.0
    } else {
        first_step(label_stack)
    };
    // The plot's top stands clear of the taller of the two sides' value labels
    // (`right-labels`: 18 and 24 pt labels up the right over 10 pt ones up the left stood it
    // at 5 pt plus half of their line, as up the left).
    let side_labels = [
        left_axis.filter(|a| left_is_value && labels_drawn(Some(a))),
        second_axis.filter(|a| labels_drawn(Some(a))),
    ];
    for axis in side_labels.into_iter().flatten() {
        let (_, lh) = chart.label_extent(axis, true)?;
        bands.top_overhang = bands.top_overhang.max(lh / 2.0);
        bands.top_label_reach = bands.top_label_reach.max(SIDE_LABEL_TOP + lh / 2.0);
    }

    // The gap an outer layout keeps beside a labelled side with no title, which an inner
    // layout's labels keep from the frame too.
    let left_band = if bands.left_labels > 0.0 && bands.left_title == 0.0 {
        bands.left_labels + LABEL_TITLE_GAP
    } else {
        bands.left_labels + bands.left_title
    };
    let bottom_band = if bands.bottom_labels > 0.0 && bands.bottom_title == 0.0 {
        bands.bottom_labels + LABEL_TITLE_GAP
    } else {
        bands.bottom_labels + bands.bottom_title
    };
    let plot = match chart.plot_area_layout.as_ref() {
        Some(layout) if layout.x.is_some() || layout.width.is_some() => {
            manual_plot(layout, (w, h), outer, &bands, (left_band, bottom_band))
        }
        _ => bands.inner(outer, true),
    };

    // A title stands beyond its axis's labels, on whichever side the axis stands
    // ([`axis_sides`]); a title up the left taller than its band stands at the band's
    // outer edge and runs into the plot (`left-cap-narrow`: a 114.7 px box from 14.67 px,
    // the plot from 110.67 px). Where the second pair's value axis stands on the same side,
    // both titles stand outside both labels bands, the first axis's nearer the plot.
    let mut cursors = [
        plot.x - left_stack.first_labels - left_stack.labels,
        plot.x + plot.w + right_stack.first_labels + right_stack.labels,
    ];
    // The box of a title `band` across on a side, past the titles already placed there.
    let mut stand = |right: bool, band: f64| {
        let stack = if right { &right_stack } else { &left_stack };
        let gap = if stack.labelled { LABEL_TITLE_GAP } else { 0.0 };
        let cursor = &mut cursors[usize::from(right)];
        if right {
            *cursor += gap;
            let at = *cursor;
            *cursor += band;
            at
        } else {
            *cursor -= gap + band;
            *cursor
        }
    };
    let first_x = (second_axis.is_some() && left_title_size.is_some() && !bands.left_labels_high)
        .then(|| stand(sides.vertical_right, bands.left_title));
    let left_title = left_title_size.map(|(tw, th)| {
        Rect::new(
            first_x.unwrap_or(if sides.vertical_right {
                plot.x + plot.w + bands.left_labels
            } else {
                plot.x - bands.left_labels - bands.left_title
            }),
            plot.y + (plot.h - tw) / 2.0,
            th,
            tw,
        )
    });
    let bottom_title = bottom_title_size.map(|(tw, th)| {
        Rect::new(
            plot.x + (plot.w - tw) / 2.0,
            if sides.horizontal_top {
                plot.y - bands.bottom_labels - th
            } else {
                plot.y + plot.h + bands.bottom_labels
            },
            tw,
            th,
        )
    });
    let (left_title, bottom_title, receding_title) = match &turned {
        Some(turned) => {
            let titles = turned.titles(chart, plot)?;
            (titles.upright, titles.level, titles.receding)
        }
        None => (left_title, bottom_title, None),
    };
    // The second title's box stands past the labels' band, where a box taller than the band
    // runs past the frame (`right-title-narrow`: a 121.2 px box from 369.33 px in a 480 px
    // frame).
    let second_title = second_title_size.map(|(tw, th)| {
        let x = stand(title_right, second_title_band);
        Rect::new(x, plot.y + (plot.h - tw) / 2.0, th, tw)
    });
    let second_place = SecondAxisPlace {
        right: second_sides.line_right,
        step: second_step,
        labels_right: second_sides.labels_right,
        label_step,
        inside: second_sides.inside,
    };
    let mut unit_labels = Vec::new();
    if let (Some(label), Some(axis)) = (left_unit, left_axis) {
        let (lw, _) = chart.side_label_extent(axis, true, outer.h, false)?;
        let offset = axis_text(chart, Some(axis))?.side_offset();
        let (across, along) = chart.unit_label_extent(&label);
        let far = bands.sides.vertical_right || bands.left_labels_high;
        let auto = Rect::new(
            if far {
                plot.x + plot.w + offset + lw + UNIT_LABEL_GAP
            } else {
                plot.x - offset - lw - UNIT_LABEL_GAP - across
            },
            plot.y + UNIT_LABEL_TOP,
            across,
            along,
        );
        let placed = unit_label_placed(&label, w, h, auto);
        unit_labels.push((label, placed));
    }
    if let (Some(label), Some(axis)) = (bottom_unit, bottom_axis) {
        let text = axis_text(chart, Some(axis))?;
        let descent =
            chart.body_line_height(axis.text_properties) - chart.body_ascent(axis.text_properties);
        let (across, along) = chart.unit_label_extent(&label);
        let auto = Rect::new(
            plot.x + plot.w - UNIT_LABEL_END - across,
            text.below(plot.y + plot.h) + descent + UNIT_LABEL_BELOW_GAP,
            across,
            along,
        );
        let placed = unit_label_placed(&label, w, h, auto);
        unit_labels.push((label, placed));
    }
    Ok(ChartLayout {
        plot,
        legend: legend_placed,
        title,
        left_title,
        bottom_title,
        second_title,
        receding_title,
        second_axis: second_place,
        unit_labels,
    })
}

#[cfg(test)]
mod tests;
