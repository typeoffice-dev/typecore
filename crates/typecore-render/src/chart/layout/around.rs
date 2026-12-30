//! What stands around the plot of a chart whose axes run along its sides, and the room each part of it takes.

use typecore_model::chart::{AxisGroup, ChartAxis};

use super::axes::labels_drawn;
use super::bands::{Bands, foot_band, side_band, title_gap};
use super::cartesian::PlotAxes;
use super::names::{level_band, set_names};
use super::second::{FirstSide, Ground, Second};
use super::sides::{axis_sides, labels_along_side};
use super::turned::{Flat, Turned};
use super::units::Units;
use crate::chart::cartesian::axes::{
    category_axis_inside_in, scatter_axes_inside, value_axis_inside,
};
use crate::chart::combo::second_pair;
use crate::chart::common::axis::{Names, axis_text};
use crate::chart::common::unit_divisor;
use crate::chart::context::Chart;
use crate::chart::scale::{Rect, axis_is_deleted};
use crate::chart::table::{TABLE_FOOT_MARGIN, TABLE_MARGIN, UNDER_LABELS, table_room};
use crate::error::RenderError;

/// What stands around a plot and what it takes of each side.
pub(super) struct Around<'c> {
    pub(super) bands: Bands,
    pub(super) names: Option<Names>,
    pub(super) units: Units<'c>,
    pub(super) second: Second,
    /// The rooms of the axes of a 3D chart, on the sides of the page its box turns them to.
    pub(super) turned: Option<Turned>,
    /// How far under the plot its data table starts.
    pub(super) table_drop: f64,
}

impl<'c> PlotAxes<'c, '_> {
    /// What stands around the plot of `chart` in a frame `frame` px whose title and legend leave `outer`.
    ///
    /// Axis titles take the outermost room, then the labels, those of the second pair of axes past those of the
    /// first. The numbers of the axes take their room before the names, which stand in what is left of the plot:
    /// those of bars in its height, those of columns in its width.
    pub(super) fn around(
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
        let [mut up, mut across] = self.first_sides(chart, &bands, (left_inside, bottom_inside))?;
        let own = second_pair(chart)?;
        let own = own
            .as_ref()
            .map(|pair| chart.with_data(pair).of_pair(AxisGroup::Secondary));
        let ground = Ground {
            chart,
            own: own.as_ref(),
            frame,
            outer,
        };
        let mut second = Second::default();
        let (left_titled, bottom_titled) = bands.titles_beyond();
        if self.left_is_value()
            && !left_inside
            && let Some(axis) = drawn_left
        {
            let (lw, _) = chart.side_label_extent(axis, true, false)?;
            let text = axis_text(chart, Some(axis))?;
            up.band = side_band(&text, text.value_room_beside(lw).0);
            bands.left_labels = up.band + title_gap(left_titled);
        }
        if self.bottom_is_value()
            && let Some(axis) = drawn_bottom
        {
            let (lw, _) = chart.side_label_extent(axis, true, true)?;
            let text = axis_text(chart, Some(axis))?;
            if !bottom_inside {
                across.band = foot_band(&text, text.value_band_along(lw));
                bands.bottom_labels = across.band + title_gap(bottom_titled);
            }
            // Its labels stand around their ticks, the first and the last around the plot's sides.
            (bands.ends.left, bands.ends.right) = chart.end_value_reach(axis)?;
        }
        let units = self.units(chart)?;
        units.take(chart, &mut bands);
        ground.end_numbers(&mut bands)?;
        let beside_numbers = self.bottom_is_value() && ground.numbers_across();
        if beside_numbers {
            second.stand_across(&ground, across, &mut bands)?;
        }
        let mut names = None;
        if !self.left_is_value()
            && let Some(axis) = drawn_left
        {
            let set = set_names(chart, axis, frame, outer, &bands)?;
            if !left_inside {
                let text = axis_text(chart, Some(axis))?;
                up.band = side_band(&text, set.extent);
                bands.left_labels = up.band + title_gap(left_titled);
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
        if self.bar {
            up.band += level_band(chart, drawn_left, names.as_ref(), &mut bands)?;
        }
        second.stand_up(&ground, up, &mut bands)?;
        let tabled = table.is_some() && under_labels.is_none();
        if !self.bottom_is_value() {
            let (set, band) =
                self.names_under(chart, (frame, outer), (tabled, bottom_inside), &mut bands)?;
            names = names.or(set);
            across.band = band;
        }
        if !self.bar && !self.scatter && !tabled {
            across.band += level_band(chart, drawn_bottom, names.as_ref(), &mut bands)?;
        }
        if !beside_numbers && !tabled {
            second.stand_across(&ground, across, &mut bands)?;
        }
        let table_drop = under_labels.map_or(0.0, |m| {
            let labels = bands.bottom_labels - title_gap(bottom_titled);
            bands.bottom_labels += UNDER_LABELS + m.height();
            labels + bands.second.labels.foot + UNDER_LABELS
        });
        let turned = if table.is_some() {
            None
        } else {
            let chart = &chart.with_names(names.as_ref());
            self.turned(chart, frame, outer, &mut bands)?
        };
        self.side_ends(&ground, turned.is_some(), &mut bands)?;
        Ok(Around {
            bands,
            names,
            units,
            second,
            turned,
            table_drop,
        })
    }

    /// The first pair's axes on their sides of the plot, the one up it first, before their labels are set; `inside`
    /// says of each that it stands inside the plot with its labels.
    fn first_sides(
        &self,
        chart: &Chart<'_, '_>,
        bands: &Bands,
        inside: (bool, bool),
    ) -> Result<[FirstSide; 2], RenderError> {
        let sides = bands.sides;
        let mark = |axis: Option<&ChartAxis<'_>>, bare: bool| {
            let unlabelled =
                axis.filter(|a| bare && !axis_is_deleted(Some(a)) && !labels_drawn(Some(a)));
            unlabelled.map_or(Ok(0.0), |a| {
                axis_text(chart, Some(a)).map(|text| text.mark_length())
            })
        };
        Ok([
            FirstSide {
                band: 0.0,
                mark: mark(self.left, !self.left_is_value() && !inside.0)?,
                titled: self.left_title.is_some(),
                far: sides.vertical_right,
                labels_far: sides.labels_right,
            },
            FirstSide {
                band: 0.0,
                mark: mark(self.bottom, !self.bottom_is_value() && !inside.1)?,
                titled: self.bottom_title.is_some(),
                far: sides.horizontal_top,
                labels_far: sides.labels_top,
            },
        ])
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

    /// The names of the category axis along the foot, which take their rooms in `bands`, and the band they
    /// take; no names where the rows of a data table hold them (`tabled`) or the axis draws none.
    fn names_under(
        &self,
        chart: &Chart<'_, '_>,
        (frame, outer): ((f64, f64), Rect),
        (tabled, inside): (bool, bool),
        bands: &mut Bands,
    ) -> Result<(Option<Names>, f64), RenderError> {
        if let Some(axis) = self.drawn().1 {
            if tabled {
                // The plot still stands clear of half of the names at its ends.
                (bands.ends.left, bands.ends.right) = chart.end_label_halves(axis)?;
                return Ok((None, 0.0));
            }
            let set = set_names(chart, axis, frame, outer, bands)?;
            let mut band = 0.0;
            if !inside {
                let (_, titled) = bands.titles_beyond();
                band = foot_band(&axis_text(chart, Some(axis))?, set.extent);
                bands.bottom_labels = band + title_gap(titled);
            }
            bands.name_ends = set.ends;
            return Ok((Some(set), band));
        }
        // A chart with no axis element at all draws the axis it implies and leaves it no band.
        if !tabled && self.bottom.is_none() {
            let implied = ChartAxis::default();
            let set = set_names(chart, &implied, frame, outer, bands)?;
            return Ok((Some(set), 0.0));
        }
        Ok((None, 0.0))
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
        ground: &Ground<'_, '_, '_>,
        solid: bool,
        bands: &mut Bands,
    ) -> Result<(), RenderError> {
        let chart = ground.chart;
        let second = chart.secondary_value_axis.as_ref();
        let axes = [
            self.drawn().0.filter(|_| self.left_is_value()),
            second.filter(|a| labels_drawn(Some(a)) && !ground.lies()),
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
}
