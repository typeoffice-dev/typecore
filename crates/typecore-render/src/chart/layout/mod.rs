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

mod around;
pub(crate) mod axes;
mod bands;
mod cartesian;
pub(crate) mod legend;
mod names;
mod radar;
mod second;
pub(crate) mod sides;
pub(crate) mod titles;
mod turned;
mod units;

use typecore_model::chart::{ChartType, LegendPosition};

use self::axes::SOLID_LABEL_SCALE;
use self::cartesian::cartesian_layout;
use self::legend::{LegendLayout, legend_layout};
use self::radar::radar_layout;
pub(crate) use self::second::SecondAxisPlace;
use self::sides::is_round;
use crate::chart::common::axis::Names;
use crate::chart::context::{Chart, Outside};
use crate::chart::layout_metrics::{EDGE, INSET, TOP_RIGHT_GAP, TOP_RIGHT_LIFT};
use crate::chart::scale::{Rect, ScaleRoom, resolve_layout};
use crate::chart::text::UnitLabel;
use crate::error::RenderError;

/// Where the automatic layout puts each part, in px from the frame's top-left.
#[derive(Debug, Clone)]
pub(crate) struct ChartLayout {
    /// The plot area inside its axis labels: the rectangle gridlines span.
    pub plot: Rect,
    /// What the fill and the border of the plot area cover: the plot, or of a chart drawn in a box the
    /// whole room its axes stand in, labels and all (PowerPoint 16.114 for Mac,
    /// `testing/powerpoint-probes/chart-drawing`, `scales`: 3D columns and bars under right-angle axes and
    /// in perspective).
    pub area: Rect,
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
    /// The box of the title of the second pair's axis up the plot, on the side it stands on: its value axis, or
    /// the category axis of bars that lie.
    pub second_title: Option<Rect>,
    /// The box of the title of the second pair's axis across the plot, over it or under it.
    pub second_title_across: Option<Rect>,
    /// The box of the title of a 3D chart's axis into the depth.
    pub receding_title: Option<Rect>,
    /// Which side the second pair's value axis stands on and how far from the plot.
    pub second_axis: SecondAxisPlace,
    /// How far out of the plot the other axes of the first pair and of the second stand.
    pub outsides: [Outside; 2],
    /// The value axes' display-unit labels and their line boxes, turned with the text.
    pub unit_labels: Vec<(UnitLabel, Rect)>,
    /// The names of the category axis; `None` where the chart draws none along its plot.
    pub names: Option<Names>,
    /// Those of the second pair's category axis, where it is drawn.
    pub second_names: Option<Names>,
    /// Half the shorter side of the box the web of a radar chart stands in with its names, px, which its
    /// value axis takes its automatic scale by.
    pub web_half: Option<f64>,
    /// The lengths the value axes along the sides of the plot choose their automatic units by.
    pub scales: ScaleRoom,
    /// How far under the plot its data table starts, px.
    pub table_drop: f64,
}

impl ChartLayout {
    /// The layout of a chart with no axis along the sides of its plot `plot`, which stands in `room`.
    fn bare(plot: Rect, room: Rect, legend: Option<LegendLayout>, title: Option<Rect>) -> Self {
        Self {
            plot,
            area: plot,
            room,
            legend,
            title,
            left_title: None,
            bottom_title: None,
            second_title: None,
            second_title_across: None,
            receding_title: None,
            second_axis: SecondAxisPlace::default(),
            outsides: [Outside::default(); 2],
            unit_labels: Vec::new(),
            names: None,
            second_names: None,
            web_half: None,
            scales: ScaleRoom::UNBOUNDED,
            table_drop: 0.0,
        }
    }
}

/// The chart's automatic layout inside a `w` x `h` frame, with a manual plot area layout
/// applied.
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

    cartesian_layout(chart, (w, h), ChartLayout::bare(room, room, legend, title))
}

#[cfg(test)]
mod tests;
