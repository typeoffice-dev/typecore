//! Where the labels of a 3D chart's points stand.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-3d`, `labels`: 37 charts of columns,
//! bars, lines and areas, under right-angle axes and turned about both of them, in perspective,
//! stacked, in rows, with negative values, values past the axis's maximum and other shapes than
//! boxes. A label lies flat on the page as one of a flat chart does, over the series and the axes,
//! and stands against a point of the box where that lands on the page:
//!
//! * of a bar, against the upright rectangle two opposite corners of its front span: the end of its
//!   value on its first side and its foot on its second, whatever shape the bar has and wherever
//!   the box is seen from. The labels stand within 0.1 pt of that, in perspective too;
//! * of a line's point, against the point in the middle of the ribbon's depth;
//! * of an area's, against the middle of its height there, in the middle of the slab's depth.
//!
//! `c:showDLblsOverMax` changes nothing: labels of columns of 30, 26 and 22 under a maximum of 20
//! were drawn at the axis's end with the flag off as with it on (slides 14 and 15).

use typecore_draw::Item;
use typecore_model::chart::{ChartDataLabels, ChartSeries};

use super::plot::Plot3d;
use crate::chart::cartesian::category_label;
use crate::chart::common::labels::resolve_series_data_labels;
use crate::chart::context::Chart;
use crate::chart::label_place::Host;
use crate::error::RenderError;

/// The labels of one series' points.
pub(super) struct SeriesLabels<'s, 'e> {
    series: &'s ChartSeries<'e>,
    settings: Option<ChartDataLabels<'e>>,
    /// The width and height of the chart.
    frame: (f64, f64),
}

impl<'s, 'e> SeriesLabels<'s, 'e> {
    pub(super) fn of(
        chart: &Chart<'_, 'e>,
        series: &'s ChartSeries<'e>,
        frame: (f64, f64),
    ) -> Self {
        Self {
            series,
            settings: resolve_series_data_labels(chart, series),
            frame,
        }
    }

    /// The label of the point of category `index`, valued `value`, against `host`.
    pub(super) fn point(
        &self,
        chart: &Chart<'_, 'e>,
        (index, value): (usize, f64),
        host: Host,
    ) -> Result<Vec<Item>, RenderError> {
        category_label(
            chart,
            self.settings.as_ref(),
            self.series,
            index,
            value,
            host,
            self.frame,
        )
    }
}

impl Plot3d {
    /// What the label of a bar stands against that runs from `base` to `tip` along the values,
    /// between `sides` along the categories, its front at `front`.
    pub(super) fn bar_host(
        &self,
        (base, tip): (f64, f64),
        sides: (f64, f64),
        front: f64,
        stacked: bool,
    ) -> Host {
        let at = |along: f64, side: f64| {
            self.space.page(if self.horizontal {
                [along, side, front]
            } else {
                [side, along, front]
            })
        };
        let (end, foot) = (at(tip, sides.0), at(base, sides.1));
        if self.horizontal {
            Host::Bar {
                y: f64::midpoint(end.y, foot.y),
                tip: end.x,
                base: foot.x,
                stacked,
            }
        } else {
            Host::Column {
                x: f64::midpoint(end.x, foot.x),
                tip: end.y,
                base: foot.y,
                stacked,
            }
        }
    }

    /// What the label of a line's point stands against, `across` and `up` the front of the box in a
    /// row between `depths`.
    pub(super) fn point_host(&self, across: f64, up: f64, depths: (f64, f64)) -> Host {
        let at = self
            .space
            .page([across, up, f64::midpoint(depths.0, depths.1)]);
        Host::Point {
            x: at.x,
            y: at.y,
            radius: 0.0,
        }
    }

    /// What the label of an area's point stands against, `across` the front of the box, from `foot`
    /// to `top` up it in a row between `depths`.
    pub(super) fn band_host(
        &self,
        across: f64,
        (foot, top): (f64, f64),
        depths: (f64, f64),
    ) -> Host {
        let depth = f64::midpoint(depths.0, depths.1);
        let (foot, top) = (
            self.space.page([across, foot, depth]),
            self.space.page([across, top, depth]),
        );
        Host::Band {
            x: f64::midpoint(foot.x, top.x),
            top: top.y,
            bottom: foot.y,
        }
    }
}

#[cfg(test)]
mod tests;
