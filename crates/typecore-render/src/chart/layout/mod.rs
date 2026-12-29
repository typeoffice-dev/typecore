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
mod names;
mod radar;
mod second;
pub(crate) mod sides;
mod turned;
mod units;

use typecore_model::chart::{
    BarDirection, ChartAxis, ChartType, LegendPosition, TickLabelPosition,
};

use self::axes::{SOLID_LABEL_SCALE, labels_drawn};
use self::bands::{Bands, foot_band, manual_plot, places_plot, title_gap};
use self::legend::{LegendLayout, legend_layout};
use self::names::{level_band, set_names};
use self::radar::radar_layout;
pub(crate) use self::second::SecondAxisPlace;
use self::second::{FirstSide, Second};
use self::sides::{axis_sides, is_round};
use self::turned::{Flat, Turned};
use self::units::Units;
use crate::chart::cartesian::axes::{
    category_axis_inside_in, scatter_axes_inside, value_axis_inside,
};
use crate::chart::cartesian::scatter::scatter_scales;
use crate::chart::common::axis::{Names, axis_text};
use crate::chart::common::unit_divisor;
use crate::chart::common::values::value_text;
use crate::chart::context::Chart;
use crate::chart::layout_metrics::{
    AXIS_TITLE_SHARE, EDGE, INSET, SIDE_LABEL_LEFT, SIDE_LABEL_TOP, TOP_RIGHT_GAP, TOP_RIGHT_LIFT,
};
use crate::chart::scale::{Rect, resolve_layout, tick_label_position};
use crate::chart::table::{TABLE_FOOT_MARGIN, TABLE_MARGIN, table_room};
use crate::chart::text::UnitLabel;
use crate::error::RenderError;

/// Where the automatic layout puts each part, in px from the frame's top-left.
#[derive(Debug, Clone)]
pub(crate) struct ChartLayout {
    /// The plot area inside its axis labels: the rectangle gridlines span.
    pub plot: Rect,
    /// What the title and the legend leave the plot and its axes of the frame.
    pub room: Rect,
    /// The legend.
    pub legend: Option<LegendLayout>,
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
    /// The names of the category axis; `None` where the chart draws none along its plot.
    pub names: Option<Names>,
    /// Half the shorter side of the box the web of a radar chart stands in with its names, px, which its
    /// value axis takes its automatic scale by.
    pub web_half: Option<f64>,
}

impl ChartLayout {
    /// The layout of a chart with no axis along the sides of its plot `plot`, which stands in `room`.
    fn bare(plot: Rect, room: Rect, legend: Option<LegendLayout>, title: Option<Rect>) -> Self {
        Self {
            plot,
            room,
            legend,
            title,
            left_title: None,
            bottom_title: None,
            second_title: None,
            receding_title: None,
            second_axis: SecondAxisPlace::default(),
            unit_labels: Vec::new(),
            names: None,
            web_half: None,
        }
    }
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

    // Only `c:overlay val="0"` sets the legend beside the plot. An overlay stated true, or left
    // out (`CT_Boolean` defaults to true), draws it over the plot, which keeps the legend's room
    // (measured in PowerPoint 16.113 for Mac: a bottom, right or top legend with no `c:overlay`
    // left the plot exactly where no legend did).
    let legend = legend_layout(chart, (w, h), top_base)?;
    if let (Some(stated), Some(laid)) = (chart.legend.as_ref(), legend.as_ref())
        && stated.overlay == Some(false)
    {
        let area = laid.area;
        match stated.position {
            LegendPosition::R => right = area.x - INSET,
            LegendPosition::L => left = area.x + area.w + INSET,
            LegendPosition::T => top = area.y + area.h + INSET,
            LegendPosition::B => bottom = area.y - INSET,
            LegendPosition::Tr => {
                right = area.x - INSET;
                top = area.y + TOP_RIGHT_GAP;
                if !laid.beside {
                    top += area.h;
                    bottom -= TOP_RIGHT_LIFT;
                }
            }
        }
    }

    let room = Rect::new(left, top, (right - left).max(0.0), (bottom - top).max(0.0));
    if is_round(chart) {
        let region = resolve_layout(chart.plot_area_layout.as_ref(), w, h, room);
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
        let (x, y) = (
            region.x + (region.w - pw) / 2.0,
            region.y + (region.h - ph) / 2.0,
        );
        let plot = Rect::new(x, y, pw, ph);
        return Ok(ChartLayout::bare(plot, room, legend, title));
    }

    if chart.chart_type == ChartType::Radar && !chart.is_combo {
        return radar_layout(chart, (w, h), ChartLayout::bare(room, room, legend, title));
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
    let drawn_left = left_axis.filter(|a| labels_drawn(Some(a)));
    let drawn_bottom = bottom_axis.filter(|a| labels_drawn(Some(a)));
    if let Some(axis) = drawn_left {
        bands.left_labels_high = tick_label_position(Some(axis)) == Some(TickLabelPosition::High);
    }
    if left_is_value && let Some(axis) = drawn_left {
        let (lw, _) = chart.side_label_extent(axis, true, outer.h, false)?;
        let text = axis_text(chart, Some(axis))?;
        if !y_axis_inside {
            // The labels start [`SIDE_LABEL_LEFT`] in from the frame where the plot would
            // start at the inset, and the plot stands their offset past the widest.
            first_band =
                text.value_room_beside(lw).0 + SIDE_LABEL_LEFT - INSET + text.side_offset();
            bands.left_labels = first_band + title_gap(left_title_size.is_some());
        }
    }
    if bottom_is_value && let Some(axis) = drawn_bottom {
        let (lw, _) = chart.side_label_extent(axis, true, outer.w, true)?;
        let text = axis_text(chart, Some(axis))?;
        let (extent, reach) = text.value_room_along(lw);
        let band = foot_band(&text, extent) + title_gap(bottom_title_size.is_some());
        if labels_over {
            bands.top_labels = band;
        } else if !x_axis_inside {
            bands.bottom_labels = band;
        }
        // A value axis along the bottom centres its last label on the plot's right edge,
        // and the plot gives up what reaches past it.
        bands.right_overhang = reach;
    }
    let units = Units::of(
        chart,
        drawn_left.filter(|_| left_is_value),
        drawn_bottom.filter(|_| bottom_is_value),
    )?;
    units.take(chart, &mut bands);
    // The names of bars stand in the plot's height, which the values' labels under it take
    // their room from first; those of columns in its width, after both value axes.
    let mut names = None;
    if !left_is_value && let Some(axis) = drawn_left {
        let set = set_names(chart, axis, (w, h), outer, &bands)?;
        if !y_axis_inside {
            let text = axis_text(chart, Some(axis))?;
            first_band = set.extent + SIDE_LABEL_LEFT - INSET + text.side_offset();
            bands.left_labels = first_band + title_gap(left_title_size.is_some());
        }
        bands.name_ends_up = set.ends;
        names = Some(set);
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
    }
    let second = Second::of(
        chart,
        (w, h),
        outer,
        &bands,
        FirstSide {
            band: first_band,
            titled: left_title_size.is_some(),
        },
    )?;
    bands.second = second.band();
    if !bottom_is_value && let Some(axis) = drawn_bottom {
        if table.is_some() {
            // The table's rows hold the names; the plot still stands clear of half of the ones
            // at its ends.
            (bands.edge_left, bands.edge_right) = chart.end_label_halves(axis)?;
        } else {
            let set = set_names(chart, axis, (w, h), outer, &bands)?;
            let text = axis_text(chart, Some(axis))?;
            let band = foot_band(&text, set.extent) + title_gap(bottom_title_size.is_some());
            if labels_over {
                bands.top_labels = band;
            } else if !x_axis_inside {
                bands.bottom_labels = band;
            }
            bands.name_ends = set.ends;
            names = Some(set);
        }
    }
    // A chart with no axis element at all draws the axis it implies and leaves it no band.
    if !scatter && table.is_none() && chart.category_axis.is_none() {
        names = Some(set_names(
            chart,
            &ChartAxis::default(),
            (w, h),
            outer,
            &bands,
        )?);
    }
    // The category axis of a second pair of axes, drawn, stands under the first one's
    // labels as an axis of its own with a band of its own (`chart-combo.pptx` slide 3: its
    // line stood one label band below the first axis's, which took the plot's height from
    // the frame's foot).
    if !bar
        && table.is_none()
        && let Some(axis) = chart
            .secondary_category_axis
            .as_ref()
            .filter(|a| labels_drawn(Some(a)))
    {
        bands.bottom_labels += chart.second_axis_step(axis);
    }
    if !scatter && table.is_none() {
        let axis = if bar { drawn_left } else { drawn_bottom };
        level_band(chart, axis, bar, &mut bands);
    }
    // With a scatter chart's Y axis inside the plot nothing stands left of it, and the X
    // axis's first label centres on its left edge. The same holds for a bar chart whose
    // category axis stands inside the plot: the value axis's first label centres on the
    // plot's left edge (`chart-cross.pptx` slide 14: the plot began at the inset plus half
    // of "0").
    if bar
        && !scatter
        && y_axis_inside
        && let Some(axis) = drawn_bottom
    {
        let texts = chart.value_scale_texts(axis, outer.w, true)?;
        if let Some(first) = texts.and_then(|t| t.first().cloned()) {
            bands.edge_left = chart.label_extent_of(axis, &[first])?.0 / 2.0;
        }
    }
    if scatter_inside
        && y_axis_inside
        && let Some(axis) = drawn_bottom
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
    // The plot's top stands clear of the taller of the two sides' value labels
    // (`right-labels`: 18 and 24 pt labels up the right over 10 pt ones up the left stood it
    // at 5 pt plus half of their line, as up the left).
    let side_labels = [
        drawn_left.filter(|_| left_is_value),
        chart
            .secondary_value_axis
            .as_ref()
            .filter(|a| labels_drawn(Some(a))),
    ];
    for axis in side_labels.into_iter().flatten() {
        let (lw, _) = chart.label_extent(axis, true)?;
        let (_, reach) = axis_text(chart, Some(axis))?.value_room_beside(lw);
        bands.top_overhang = bands.top_overhang.max(reach);
        bands.top_label_reach = bands.top_label_reach.max(SIDE_LABEL_TOP + reach);
    }

    let plot = match chart.plot_area_layout.as_ref() {
        Some(layout) if places_plot(layout) => manual_plot(layout, (w, h), outer, &bands),
        _ => bands.inner(outer, true),
    };

    // Beside the second pair's value axis both titles stand outside both axes' labels.
    let beside_second = chart.secondary_value_axis.is_some()
        && left_title_size.is_some()
        && !bands.left_labels_high;
    let (first_x, second_title) = second.titles(
        plot,
        beside_second.then_some((sides.vertical_right, bands.left_title)),
    );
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
    Ok(ChartLayout {
        left_title,
        bottom_title,
        second_title,
        receding_title,
        second_axis: second.place(),
        unit_labels: units.placed(chart, (w, h), outer, plot, &bands)?,
        names,
        ..ChartLayout::bare(plot, room, legend, title)
    })
}

#[cfg(test)]
mod tests;
