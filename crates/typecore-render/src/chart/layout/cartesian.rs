//! The layout of a chart whose axes run along the sides of its plot.

use typecore_model::chart::{BarDirection, ChartAxis, ChartType, LayoutTarget};

use super::ChartLayout;
use super::axes::labels_drawn;
use super::bands::{
    Bands, foot_band, manual_plot, outer_rooms, places_plot, side_band, stated_box, title_gap,
    within,
};
use super::names::{level_band, set_names};
use super::second::{FirstSide, Second};
use super::sides::{axis_sides, labels_along_side};
use super::turned::{Flat, Turned};
use super::units::Units;
use crate::chart::cartesian::axes::{
    band_at_far_end, category_axis_inside_in, scatter_axes_inside, value_axis_inside,
};
use crate::chart::common::axis::{Names, axis_text};
use crate::chart::common::unit_divisor;
use crate::chart::context::Chart;
use crate::chart::layout_metrics::{AXIS_TITLE_SHARE, INSET, SIDE_LABEL_TOP};
use crate::chart::scale::{Rect, ScaleRoom};
use crate::chart::solid::scale_room as solid_scale_room;
use crate::chart::table::{TABLE_FOOT_MARGIN, TABLE_MARGIN, UNDER_LABELS, table_room};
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
        receding_title: titles.receding,
        second_axis: around.second.place(),
        unit_labels: around.units.placed(chart, frame, plot, &around.bands)?,
        names: around.names,
        table_drop: around.table_drop,
        ..base
    })
}

/// The axis up the left side of a plot and the one along its foot.
struct PlotAxes<'c, 'a> {
    left: Option<&'c ChartAxis<'a>>,
    bottom: Option<&'c ChartAxis<'a>>,
    /// The bars of the chart lie: its category axis runs up the left side and its value axis along the foot.
    bar: bool,
    /// Both are value axes.
    scatter: bool,
    /// Their titles, `(along the axis, across it)`.
    left_title: Option<(f64, f64)>,
    bottom_title: Option<(f64, f64)>,
}

/// What stands around a plot and what it takes of each side.
struct Around<'c> {
    bands: Bands,
    names: Option<Names>,
    units: Units<'c>,
    second: Second,
    /// The rooms of the axes of a 3D chart, on the sides of the page its box turns them to.
    turned: Option<Turned>,
    /// How far under the plot its data table starts.
    table_drop: f64,
}

/// The boxes of the titles of a chart's axes.
struct TitleBoxes {
    left: Option<Rect>,
    bottom: Option<Rect>,
    second: Option<Rect>,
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

    fn left_is_value(&self) -> bool {
        !self.bar || self.scatter
    }

    fn bottom_is_value(&self) -> bool {
        self.bar || self.scatter
    }

    /// The axis up the left side where it draws labels, and the one along the foot.
    fn drawn(&self) -> (Option<&'c ChartAxis<'a>>, Option<&'c ChartAxis<'a>>) {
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
    fn title_bands(&self, (w, h): (f64, f64)) -> (f64, f64) {
        let band = |title: Option<(f64, f64)>, whole: f64| {
            title.map_or(0.0, |(_, across)| across.min(AXIS_TITLE_SHARE * whole))
        };
        (band(self.left_title, w), band(self.bottom_title, h))
    }

    /// The labels of the display units of the value axes that draw their labels.
    fn units(&self, chart: &Chart<'_, '_>) -> Result<Units<'c>, RenderError> {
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

    /// What stands around the plot of `chart` in a frame `frame` px whose title and legend leave `outer`.
    ///
    /// Axis titles take the outermost room, then the labels.
    fn around(
        &self,
        chart: &Chart<'_, '_>,
        frame: (f64, f64),
        outer: Rect,
    ) -> Result<Around<'c>, RenderError> {
        let (drawn_left, drawn_bottom) = self.drawn();
        let (left_inside, bottom_inside) = self.inside(chart)?;
        let mut bands = Bands {
            sides: axis_sides(chart),
            ..Bands::default()
        };
        (bands.left_title, bands.bottom_title) = self.title_bands(frame);
        // The first axis's labels band without the gap a title adds.
        let mut first_band = 0.0;
        let (left_titled, bottom_titled) = bands.titles_beyond();
        if self.left_is_value()
            && let Some(axis) = drawn_left
        {
            let (lw, _) = chart.side_label_extent(axis, true, false)?;
            let text = axis_text(chart, Some(axis))?;
            if !left_inside {
                first_band = side_band(&text, text.value_room_beside(lw).0);
                bands.left_labels = first_band + title_gap(left_titled);
            }
        }
        if self.bottom_is_value()
            && let Some(axis) = drawn_bottom
        {
            let (lw, _) = chart.side_label_extent(axis, true, true)?;
            let text = axis_text(chart, Some(axis))?;
            if !bottom_inside {
                bands.bottom_labels =
                    foot_band(&text, text.value_band_along(lw)) + title_gap(bottom_titled);
            }
            // Its labels stand around their ticks, the first and the last around the plot's sides.
            (bands.ends.left, bands.ends.right) = chart.end_value_reach(axis)?;
        }
        let units = self.units(chart)?;
        units.take(chart, &mut bands);
        // The names of bars stand in the plot's height, which the values' labels under it take
        // their room from first; those of columns in its width, after both value axes.
        let mut names = None;
        if !self.left_is_value()
            && let Some(axis) = drawn_left
        {
            let set = set_names(chart, axis, frame, outer, &bands)?;
            if !left_inside {
                let text = axis_text(chart, Some(axis))?;
                first_band = side_band(&text, set.extent);
                bands.left_labels = first_band + title_gap(left_titled);
            }
            bands.name_ends_up = set.ends;
            names = Some(set);
        }
        // A data table takes the category labels' place under the plot, or stands under those of a date
        // axis, and the plot starts where its key column ends; the outer levels of a multi-level axis add
        // rows under the labels.
        let table = if !self.bar && !self.scatter {
            table_room(chart)?
        } else {
            None
        };
        let under_labels = table.filter(|_| chart.dates.is_some());
        if let Some(m) = &under_labels {
            bands.left_labels = bands.left_labels.max(m.key);
        } else if let Some(m) = &table {
            bands.bottom_labels = m.height() - TABLE_FOOT_MARGIN + title_gap(bottom_titled);
            bands.left_labels = bands.left_labels.max(TABLE_MARGIN + m.key);
        }
        let first = FirstSide {
            band: first_band,
            titled: self.left_title.is_some(),
        };
        let second = Second::of(chart, frame, outer, &bands, first)?;
        bands.second = second.band();
        let tabled = table.is_some() && under_labels.is_none();
        if !self.bottom_is_value() {
            let set =
                self.names_under(chart, (frame, outer), (tabled, bottom_inside), &mut bands)?;
            names = names.or(set);
        }
        self.further_rows(chart, tabled, &mut bands);
        let table_drop = under_labels.map_or(0.0, |m| {
            let drop = bands.bottom_labels - title_gap(bottom_titled) + UNDER_LABELS;
            bands.bottom_labels += UNDER_LABELS + m.height();
            drop
        });
        let turned = if table.is_some() {
            None
        } else {
            let chart = &chart.with_names(names.as_ref());
            self.turned(chart, frame, outer, &mut bands)?
        };
        self.side_ends(chart, turned.is_some(), &mut bands)?;
        Ok(Around {
            bands,
            names,
            units,
            second,
            turned,
            table_drop,
        })
    }

    /// Whether the axis up the left side and the one along the foot stand inside the plot with their labels
    /// beside them there: the frame then holds no band for those, unless the axis states them along a side of
    /// the plot.
    fn inside(&self, chart: &Chart<'_, '_>) -> Result<(bool, bool), RenderError> {
        let (left, bottom) = if self.scatter {
            scatter_axes_inside(chart)?
        } else {
            let category = category_axis_inside_in(chart)?;
            if self.bar {
                (category, false)
            } else {
                (value_axis_inside(chart).is_some(), category)
            }
        };
        Ok((
            left && !labels_along_side(self.left),
            bottom && !labels_along_side(self.bottom),
        ))
    }

    /// The names of the category axis along the foot, which take their rooms in `bands`; `None` where the
    /// rows of a data table hold them (`tabled`) or the axis draws none.
    fn names_under(
        &self,
        chart: &Chart<'_, '_>,
        (frame, outer): ((f64, f64), Rect),
        (tabled, inside): (bool, bool),
        bands: &mut Bands,
    ) -> Result<Option<Names>, RenderError> {
        if let Some(axis) = self.drawn().1 {
            if tabled {
                // The plot still stands clear of half of the names at its ends.
                (bands.ends.left, bands.ends.right) = chart.end_label_halves(axis)?;
                return Ok(None);
            }
            let set = set_names(chart, axis, frame, outer, bands)?;
            let text = axis_text(chart, Some(axis))?;
            if !inside {
                let (_, titled) = bands.titles_beyond();
                bands.bottom_labels = foot_band(&text, set.extent) + title_gap(titled);
            }
            bands.name_ends = set.ends;
            return Ok(Some(set));
        }
        // A chart with no axis element at all draws the axis it implies and leaves it no band.
        if !tabled && self.bottom.is_none() {
            let implied = ChartAxis::default();
            return Ok(Some(set_names(chart, &implied, frame, outer, bands)?));
        }
        Ok(None)
    }

    /// Gives the rows under the names of the category axis their room in `bands`: the category axis of a
    /// second pair and the outer levels of a multi-level axis.
    ///
    /// The category axis of a second pair of axes, drawn, stands under the first one's
    /// labels as an axis of its own with a band of its own (`chart-combo.pptx` slide 3: its
    /// line stood one label band below the first axis's, which took the plot's height from
    /// the frame's foot).
    fn further_rows(&self, chart: &Chart<'_, '_>, tabled: bool, bands: &mut Bands) {
        if tabled {
            return;
        }
        if !self.bar
            && let Some(axis) = chart
                .secondary_category_axis
                .as_ref()
                .filter(|a| labels_drawn(Some(a)))
        {
            bands.bottom_labels += chart.second_axis_step(axis);
        }
        if !self.scatter {
            let (left, bottom) = self.drawn();
            level_band(chart, if self.bar { left } else { bottom }, self.bar, bands);
        }
    }

    /// The rooms of the axes of a 3D chart, which stand on the sides of the page its box turns them to; a
    /// data table keeps its place under a flat plot's foot.
    fn turned(
        &self,
        chart: &Chart<'_, '_>,
        frame: (f64, f64),
        outer: Rect,
        bands: &mut Bands,
    ) -> Result<Option<Turned>, RenderError> {
        let flat = Flat {
            upright: self.left,
            level: self.bottom,
            upright_title: self.left_title,
            level_title: self.bottom_title,
            frame,
            outer,
        };
        Turned::fit(chart, &flat, bands)
    }

    /// Keeps the plot's top and its foot clear of the value labels at the ends of either side
    /// (`right-labels`: 18 and 24 pt labels up the right over 10 pt ones up the left stood the top
    /// at 5 pt plus half of their line, as up the left). The second axis of horizontal bars keeps only
    /// the top clear, and so does the box of a 3D chart (`solid`), whose foot is its floor.
    fn side_ends(
        &self,
        chart: &Chart<'_, '_>,
        solid: bool,
        bands: &mut Bands,
    ) -> Result<(), RenderError> {
        let second = chart.secondary_value_axis.as_ref();
        let axes = [
            self.drawn().0.filter(|_| self.left_is_value()),
            second.filter(|a| labels_drawn(Some(a))),
        ];
        for axis in axes.into_iter().flatten() {
            let text = axis_text(chart, Some(axis))?;
            let [low, high] = chart
                .end_value_labels(axis, false, unit_divisor(Some(axis)))?
                .map(|label| chart.body_width(axis.text_properties, &label));
            bands.ends.top = bands.ends.top.max(text.value_room_beside(high?).1);
            if !self.bar && !solid {
                bands.ends.foot = bands.ends.foot.max(text.value_room_beside(low?).1);
            }
        }
        Ok(())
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
        // Beside the second pair's value axis both titles stand outside both axes' labels.
        let beside_second = chart.secondary_value_axis.is_some() && self.left_title.is_some();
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
        let (first_x, second) = around.second.titles(
            plot,
            beside_second.then_some((sides.vertical_right, bands.left_title)),
        );
        if let Some(turned) = &around.turned {
            let titles = turned.titles(chart, plot)?;
            return Ok(TitleBoxes {
                left: titles.upright,
                bottom: titles.level,
                second,
                receding: titles.receding,
            });
        }
        // A title longer than the plot it stands beside starts at the plot's top, past its foot
        // (`testing/powerpoint-probes/chart-drawing`, `scales`: an 18 pt title 66.8 pt long beside plots 38
        // to 62 pt high). The titles stay in the frame, over the labels of a plot stated too near its edge
        // (`layers`: 18 pt titles beside plots of 0.5 by 0.4 of the frame at its left edge and its foot).
        let left = self.left_title.map(|(tw, th)| {
            let x = first_x.unwrap_or(if sides.vertical_right {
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
            let y = if sides.horizontal_top {
                plot.y - past_bottom - th
            } else {
                plot.y + plot.h + past_bottom
            };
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
            second,
            receding: None,
        })
    }
}
