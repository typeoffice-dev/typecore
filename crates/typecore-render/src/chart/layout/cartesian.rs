//! The layout of a chart whose axes run along the sides of its plot.

use typecore_model::chart::{BarDirection, ChartAxis, ChartType, LayoutTarget};

use super::ChartLayout;
use super::around::Around;
use super::axes::labels_drawn;
use super::bands::{Bands, manual_plot, outer_rooms, places_plot, stated_box, title_gap, within};
use super::units::Units;
use crate::chart::cartesian::axes::band_at_far_end;
use crate::chart::context::Chart;
use crate::chart::layout_metrics::{AXIS_TITLE_SHARE, INSET, SIDE_LABEL_TOP};
use crate::chart::scale::{Rect, ScaleRoom};
use crate::chart::solid::scale_room as solid_scale_room;
use crate::error::RenderError;

/// The layout of `chart`, whose title and legend `base` holds with the room they leave.
///
/// The automatic scales are chosen by that room before the labels take theirs of it ([`ScaleRoom`]). A plot
/// stated by itself whose labels do not fit in the frame beside it is laid out twice: the plot with its
/// labels is moved into the frame, and the scale across is chosen again by the width the two have there.
pub(super) fn cartesian_layout(
    chart: &Chart<'_, '_>,
    frame: (f64, f64),
    base: ChartLayout,
) -> Result<ChartLayout, RenderError> {
    let outer = base.room;
    let axes = PlotAxes::of(chart, frame)?;
    let mut scales = axes.scale_room(chart, frame, outer)?;
    let mut around = axes.around(&chart.with_scales(scales), frame, outer)?;
    let stated = chart
        .plot_area_layout
        .as_ref()
        .filter(|layout| places_plot(layout));
    let plot = match stated {
        Some(layout) => {
            let (plot, moved) = manual_plot(layout, frame, outer, &around.bands);
            match moved.filter(|_| axes.bottom_is_value()) {
                Some(rect) => {
                    scales.across = rect.w;
                    around = axes.around(&chart.with_scales(scales), frame, outer)?;
                    within(rect, outer_rooms(&around.bands))
                }
                None => plot,
            }
        }
        None => axes.automatic_plot(&chart.with_scales(scales), outer, &mut around.bands)?,
    };
    let chart = &chart.with_scales(scales);
    let titles = axes.titles(chart, frame, (&around, plot), stated.is_some())?;
    Ok(ChartLayout {
        plot,
        area: if chart.three_d && around.turned.is_some() && stated.is_none() {
            outer
        } else {
            plot
        },
        scales,
        left_title: titles.left,
        bottom_title: titles.bottom,
        second_title: titles.second,
        second_title_across: titles.second_across,
        receding_title: titles.receding,
        second_axis: around.second.place(),
        outsides: around.second.outsides(),
        unit_labels: around.units.placed(chart, frame, plot, &around.bands)?,
        names: around.names,
        second_names: around.second.names,
        table_drop: around.table_drop,
        ..base
    })
}

/// The axis up the left side of a plot and the one along its foot.
pub(super) struct PlotAxes<'c, 'a> {
    pub(super) left: Option<&'c ChartAxis<'a>>,
    pub(super) bottom: Option<&'c ChartAxis<'a>>,
    /// The bars of the chart lie: its category axis runs up the left side and its value axis along the foot.
    pub(super) bar: bool,
    /// Both are value axes.
    pub(super) scatter: bool,
    /// Their titles, `(along the axis, across it)`.
    pub(super) left_title: Option<(f64, f64)>,
    pub(super) bottom_title: Option<(f64, f64)>,
}

/// The boxes of the titles of a chart's axes.
struct TitleBoxes {
    left: Option<Rect>,
    bottom: Option<Rect>,
    second: Option<Rect>,
    second_across: Option<Rect>,
    receding: Option<Rect>,
}

impl<'c, 'a> PlotAxes<'c, 'a> {
    fn of(chart: &Chart<'c, 'a>, frame: (f64, f64)) -> Result<Self, RenderError> {
        let bar = matches!(chart.bar_direction, Some(BarDirection::Bar));
        let (category, value) = (
            chart.data.category_axis.as_ref(),
            chart.data.value_axis.as_ref(),
        );
        let (left, bottom) = if bar {
            (category, value)
        } else {
            (value, category)
        };
        let title = |axis: Option<&ChartAxis<'_>>, upright| match axis
            .and_then(|a| a.title.as_ref().map(|t| (a, t)))
        {
            Some((a, t)) => Ok(Some(chart.side_title_extent(a, t, frame, upright)?)),
            None => Ok::<_, RenderError>(None),
        };
        Ok(Self {
            left,
            bottom,
            bar,
            scatter: matches!(chart.chart_type, ChartType::Scatter | ChartType::Bubble),
            left_title: title(left, true)?,
            bottom_title: title(bottom, false)?,
        })
    }

    pub(super) fn left_is_value(&self) -> bool {
        !self.bar || self.scatter
    }

    pub(super) fn bottom_is_value(&self) -> bool {
        self.bar || self.scatter
    }

    /// The axis up the left side where it draws labels, and the one along the foot.
    pub(super) fn drawn(&self) -> (Option<&'c ChartAxis<'a>>, Option<&'c ChartAxis<'a>>) {
        (
            self.left.filter(|a| labels_drawn(Some(a))),
            self.bottom.filter(|a| labels_drawn(Some(a))),
        )
    }

    /// What the titles take across their sides, the one up the left first.
    ///
    /// An axis title takes at most a fifth of the frame's side across it, and a box of one
    /// line taller than that runs past the inset ([`Chart::axis_title_turned`] keeps no more
    /// lines than fit; `testing/powerpoint-probes/chart-plot-area`: 32 pt Latin titles in
    /// Malgun Gothic and Meiryo, boxes of 77.8 and 87.2 px, stood the plot's foot 76.8 px
    /// over the inset in a 384 px high frame, and 48 pt Malgun Gothic and 72 pt Calibri
    /// titles up the left, boxes of 114.7 and 121.2 px, its left edge 96 px past it in a
    /// 480 px wide one).
    pub(super) fn title_bands(&self, (w, h): (f64, f64)) -> (f64, f64) {
        let band = |title: Option<(f64, f64)>, whole: f64| {
            title.map_or(0.0, |(_, across)| across.min(AXIS_TITLE_SHARE * whole))
        };
        (band(self.left_title, w), band(self.bottom_title, h))
    }

    /// The labels of the display units of the value axes that draw their labels.
    pub(super) fn units(&self, chart: &Chart<'_, '_>) -> Result<Units<'c>, RenderError> {
        let (left, bottom) = self.drawn();
        Units::of(
            chart,
            left.filter(|_| self.left_is_value()),
            bottom.filter(|_| self.bottom_is_value()),
        )
    }

    /// The lengths the automatic scales are chosen by in a frame `frame` px whose title and legend leave
    /// `outer`: what the titles of the axes and the labels of their display units leave of it, whatever the
    /// labels, a data table and a second pair of axes take. A stated box gives its own width, and its own
    /// height where it holds the labels.
    ///
    /// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `scales`.
    fn scale_room(
        &self,
        chart: &Chart<'_, '_>,
        frame: (f64, f64),
        outer: Rect,
    ) -> Result<ScaleRoom, RenderError> {
        let titles = self.title_bands(frame);
        let units = self.units(chart)?.extents(chart);
        let mut room = Rect::new(
            outer.x + titles.0 + units.0,
            outer.y,
            (outer.w - titles.0 - units.0).max(0.0),
            (outer.h - titles.1 - units.1).max(0.0),
        );
        if let Some(layout) = chart
            .plot_area_layout
            .as_ref()
            .filter(|layout| places_plot(layout))
        {
            let stated = stated_box(layout, frame, outer, outer);
            room.w = stated.w;
            if layout.target != Some(LayoutTarget::Inner) {
                room.h = stated.h;
            }
        }
        Ok(solid_scale_room(chart, room)?.unwrap_or(ScaleRoom {
            across: room.w,
            up: room.h,
        }))
    }

    /// The plot the automatic layout places in `outer`, what stands around it taking `bands`.
    fn automatic_plot(
        &self,
        chart: &Chart<'_, '_>,
        outer: Rect,
        bands: &mut Bands,
    ) -> Result<Rect, RenderError> {
        if self.scatter && bands.sides.horizontal_top && bands.sides.labels_top {
            let gap = title_gap(bands.titles_beyond().1);
            let foot = if bands.ends.foot > 0.0 {
                outer.h + INSET - SIDE_LABEL_TOP
            } else {
                outer.h
            };
            let band = (bands.bottom_labels - gap).max(0.0);
            bands.bottom_labels = band_at_far_end(chart, (band, foot))? + gap;
        }
        Ok(bands.inner(outer, true))
    }

    /// The boxes of the titles of the axes beside `plot`, which its chart states or not.
    fn titles(
        &self,
        chart: &Chart<'_, '_>,
        (w, h): (f64, f64),
        (around, plot): (&Around<'_>, Rect),
        stated: bool,
    ) -> Result<TitleBoxes, RenderError> {
        let bands = &around.bands;
        let sides = bands.sides;
        let (left_titled, bottom_titled) = bands.titles_beyond();
        let past = |titled: bool, labels: f64| if titled { labels } else { 0.0 };
        let kept = |at: f64, size: f64, whole: f64| {
            if stated {
                at.min(whole - size).max(0.0)
            } else {
                at
            }
        };
        let (past_left, past_bottom) = (
            past(left_titled, bands.left_labels),
            past(bottom_titled, bands.bottom_labels),
        );
        // Beside an axis of the second pair both titles stand outside both axes' labels.
        let beside = around.second.titles(
            plot,
            (
                self.left_title.map(|_| bands.left_title),
                self.bottom_title.map(|_| bands.bottom_title),
            ),
        );
        if let Some(turned) = &around.turned {
            let titles = turned.titles(chart, plot)?;
            return Ok(TitleBoxes {
                left: titles.upright,
                bottom: titles.level,
                second: beside.up,
                second_across: beside.across,
                receding: titles.receding,
            });
        }
        // A title longer than the plot it stands beside starts at the plot's top, past its foot
        // (`testing/powerpoint-probes/chart-drawing`, `scales`: an 18 pt title 66.8 pt long beside plots 38
        // to 62 pt high). The titles stay in the frame, over the labels of a plot stated too near its edge
        // (`layers`: 18 pt titles beside plots of 0.5 by 0.4 of the frame at its left edge and its foot).
        let left = self.left_title.map(|(tw, th)| {
            let x = beside.first_up.unwrap_or(if sides.vertical_right {
                plot.x + plot.w + past_left
            } else {
                plot.x - past_left - bands.left_title
            });
            Rect::new(
                kept(x, bands.left_title, w),
                plot.y + ((plot.h - tw) / 2.0).max(0.0),
                th,
                tw,
            )
        });
        let bottom = self.bottom_title.map(|(tw, th)| {
            let y = beside.first_across.unwrap_or(if sides.horizontal_top {
                plot.y - past_bottom - th
            } else {
                plot.y + plot.h + past_bottom
            });
            Rect::new(
                plot.x + (plot.w - tw) / 2.0,
                kept(y, bands.bottom_title, h),
                tw,
                th,
            )
        });
        Ok(TitleBoxes {
            left,
            bottom,
            second: beside.up,
            second_across: beside.across,
            receding: None,
        })
    }
}
