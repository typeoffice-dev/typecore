//! The room the axes of a 3D chart take around its box and where their titles stand, by the side
//! of the page each axis's names stand on.
//!
//! Measured in PowerPoint 16.114 (`testing/powerpoint-probes/chart-3d`, `rooms`): the pictures of
//! 100 charts seen from every quarter, of columns, bars, lines, areas and surfaces, with names of
//! 10 and 18 pt in Calibri and Arial, `c:lblOffset` 0 to 1000, each kind of tick mark and axis
//! titles.

use std::slice;

use typecore_model::chart::{BarDirection, ChartAxis, ChartType};

use super::axes::labels_drawn;
use super::bands::{Bands, title_gap};
use super::sides::AxisSides;
use crate::chart::cartesian::points::points_between_categories;
use crate::chart::common::axis::{AxisText, axis_text};
use crate::chart::context::Chart;
use crate::chart::layout_metrics::{
    AXIS_TITLE_SHARE, BOTTOM_LABEL_ASCENT_SHARE, BOTTOM_LABEL_FOOT, INSET, SIDE_LABEL_LEFT,
    SIDE_LABEL_TOP,
};
use crate::chart::scale::Rect;
use crate::chart::solid::{Lean, Leans, Way, leans};
use crate::error::RenderError;

/// What an axis takes of the frame on the side its names stand on.
#[derive(Debug, Clone, Copy)]
struct Room {
    way: Way,
    /// Its names and the gap its title adds, from the inset inward.
    labels: f64,
    /// Its title's box, `(width, height)` as it stands on the page.
    title: Option<(f64, f64)>,
    /// What the title takes across its side.
    title_band: f64,
    /// How far up from the frame's foot names beside the axis reach, where its lower end stands
    /// at the plot's foot.
    reach: f64,
}

impl Room {
    fn total(&self) -> f64 {
        self.labels + self.title_band
    }

    /// The title's box beside or under the axis as it `lean`s, its middle at the axis's: under it
    /// the names away from its lowest point, beside it its far edge `room` from its outermost
    /// point.
    ///
    /// `rooms` slides 41 to 48 and 75 to 77: every title stood so within 0.5 pt. The title of the
    /// axis up the box stood at the far edge of the whole room its side gives up, which is the
    /// floor's axes' where their names are wider (slides 42, 43 and 46), and over its own names on
    /// the right, which take no room there.
    fn title_box(&self, lean: &Lean, room: f64) -> Option<Rect> {
        let (w, h) = self.title?;
        let middle = (
            f64::midpoint(lean.from.x, lean.to.x),
            f64::midpoint(lean.from.y, lean.to.y),
        );
        let (x, y) = match self.way {
            Way::Under => (middle.0 - w / 2.0, lean.from.y.max(lean.to.y) + self.labels),
            Way::Over => (
                middle.0 - w / 2.0,
                lean.from.y.min(lean.to.y) - self.labels - h,
            ),
            Way::Left => (lean.from.x.min(lean.to.x) - room, middle.1 - h / 2.0),
            Way::Right => (
                lean.from.x.max(lean.to.x) + room - self.title_band,
                middle.1 - h / 2.0,
            ),
        };
        Some(Rect::new(x, y, w, h))
    }
}

/// What the flat layout found for the axis up the plot and the one along its foot.
pub(super) struct Flat<'c, 'a> {
    pub upright: Option<&'c ChartAxis<'a>>,
    pub level: Option<&'c ChartAxis<'a>>,
    /// Each one's title, `(along its axis, across it)`.
    pub upright_title: Option<(f64, f64)>,
    pub level_title: Option<(f64, f64)>,
    pub frame: (f64, f64),
    /// The room the chart's title and its legend leave.
    pub outer: Rect,
}

/// The titles' boxes of a 3D chart.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Titles {
    pub upright: Option<Rect>,
    pub level: Option<Rect>,
    pub receding: Option<Rect>,
}

/// The rooms of a 3D chart's axes.
pub(super) struct Turned {
    upright: Room,
    level: Room,
    receding: Option<Room>,
    /// The names along the floor stand under a front that is square to the page, as those of a
    /// flat chart do.
    flat_front: bool,
}

/// Whether `chart` is drawn in a box with axes along its edges.
fn boxed(chart: &Chart<'_, '_>) -> bool {
    match chart.chart_type {
        ChartType::Surface => true,
        ChartType::Bar | ChartType::Line | ChartType::Area => chart.three_d && !chart.is_combo,
        _ => false,
    }
}

impl Turned {
    /// The rooms of `chart`'s axes, and `bands`, which the flat layout filled, refitted to them;
    /// `None` for a chart drawn on a flat plot.
    pub(super) fn fit(
        chart: &Chart<'_, '_>,
        flat: &Flat<'_, '_>,
        bands: &mut Bands,
    ) -> Result<Option<Self>, RenderError> {
        if !boxed(chart) {
            return Ok(None);
        }
        let Some(leans) = leans(chart, flat.outer)? else {
            return Ok(None);
        };
        let level = level_room(chart, &leans, flat, bands)?;
        let upright = upright_room(chart, &leans, flat, &level, bands)?;
        let receding = match (&leans.receding, chart.series_axis.as_ref()) {
            (Some(lean), Some(axis)) => Some(receding_room(
                chart,
                axis,
                (lean, leans.receding_inside),
                flat,
            )?),
            _ => None,
        };
        let turned = Self {
            upright,
            level,
            receding,
            flat_front: leans.flat_front,
        };
        turned.take(chart, flat, bands)?;
        Ok(Some(turned))
    }

    /// The most the axes whose names stand on `side` take of it: each stands in its own depth of
    /// the box, so the rooms of two on one side do not add up (`rooms` slides 42 and 46).
    fn side(&self, side: Way) -> f64 {
        [Some(self.upright), Some(self.level), self.receding]
            .into_iter()
            .flatten()
            .filter(|room| room.way == side)
            .map(|room| room.total())
            .fold(0.0, f64::max)
    }

    /// Gives the axes their rooms in `bands`.
    fn take(
        &self,
        chart: &Chart<'_, '_>,
        flat: &Flat<'_, '_>,
        bands: &mut Bands,
    ) -> Result<(), RenderError> {
        let (left, right, under) = (
            self.side(Way::Left),
            self.side(Way::Right),
            self.side(Way::Under),
        );
        let reach = [Some(self.level), self.receding]
            .into_iter()
            .flatten()
            .map(|room| room.reach)
            .fold(0.0, f64::max);
        bands.sides = AxisSides::default();
        bands.top_labels = self.side(Way::Over);
        bands.left_title = if self.upright.way == Way::Left && self.upright.total() >= left {
            self.upright.title_band
        } else {
            0.0
        };
        bands.left_labels = left - bands.left_title;
        bands.bottom_title = if self.level.way == Way::Under && self.level.total() >= under {
            self.level.title_band
        } else {
            0.0
        };
        bands.bottom_labels = under.max(reach) - bands.bottom_title;
        // Half of the names at the ends of an axis whose points stand on its ticks, the first's
        // on the left and the last's on the right whichever way the box is turned (`rooms` slide
        // 48: bars seen from behind, their values running from right to left, keep half of the
        // least value on the left).
        let mut last = 0.0_f64;
        if chart.bar_direction == Some(BarDirection::Bar) {
            if let Some(axis) = flat.level.filter(|a| labels_drawn(Some(a))) {
                let texts = chart
                    .value_scale_texts(axis, true)?
                    .unwrap_or_else(|| chart.label_texts(axis, true));
                let half = |text: Option<&String>| match text {
                    Some(t) => Ok(chart.label_extent_of(axis, slice::from_ref(t))?.0 / 2.0),
                    None => Ok::<f64, RenderError>(0.0),
                };
                bands.ends.left = half(texts.first())?;
                last = half(texts.last())?;
            }
        } else if let Some(axis) = flat.level.filter(|a| labels_drawn(Some(a)))
            && self.level.way == Way::Under
            && !points_between_categories(chart)
        {
            (bands.ends.left, last) = chart.end_label_halves(axis)?;
        }
        if chart.chart_type == ChartType::Surface
            && let Some(axis) = chart.series_axis.as_ref().filter(|a| labels_drawn(Some(a)))
            && self.receding.is_some_and(|room| room.way == Way::Under)
            && let Some(name) = chart.series.last().and_then(|s| s.name.clone())
        {
            let half = chart.label_extent_of(axis, &[name])?.0 / 2.0;
            last = last.max(half + SIDE_LABEL_LEFT - INSET);
        }
        bands.right_labels = right.max(last);
        bands.ends.right = 0.0;
        bands.name_ends_up = (0.0, 0.0);
        if !self.flat_front {
            bands.name_ends = (0.0, 0.0);
        }
        Ok(())
    }

    /// The boxes of the axes' titles around the box as it stands in `plot`.
    pub(super) fn titles(&self, chart: &Chart<'_, '_>, plot: Rect) -> Result<Titles, RenderError> {
        let Some(leans) = leans(chart, plot)? else {
            return Ok(Titles::default());
        };
        Ok(Titles {
            upright: self
                .upright
                .title_box(&leans.upright, self.side(self.upright.way)),
            level: self.level.title_box(&leans.level, self.level.total()),
            receding: match (&self.receding, &leans.receding) {
                (Some(room), Some(lean)) => room.title_box(lean, room.total()),
                _ => None,
            },
        })
    }
}

/// The room of the axis up the box: the band the flat layout gave it, on the side its names stand
/// on (`axes` slides 1, 2, 13, 14 and 21 to 24), and none but its title's box where they stand over
/// the box beside an axis seen from behind (`rooms` slides 14 to 16, 40, 44, `axes` slide 3).
///
/// An axis looked at along its length from straight above stands over the axis along the floor
/// and takes the width of its widest name from the foot, under that axis's own band (`rooms`
/// slides 70, 72 and 73).
fn upright_room(
    chart: &Chart<'_, '_>,
    leans: &Leans,
    flat: &Flat<'_, '_>,
    level: &Room,
    bands: &Bands,
) -> Result<Room, RenderError> {
    let room = Room {
        way: leans.upright.names,
        labels: 0.0,
        title: flat.upright_title.map(|(along, across)| (across, along)),
        title_band: bands.left_title,
        reach: 0.0,
    };
    let drawn = flat.upright.filter(|a| labels_drawn(Some(a)));
    if leans.upright.marks == Way::Under
        && let Some(axis) = drawn
    {
        let texts = chart
            .value_scale_texts(axis, false)?
            .unwrap_or_else(|| chart.label_texts(axis, true));
        return Ok(Room {
            way: Way::Under,
            labels: level.total() + chart.label_extent_of(axis, &texts)?.0,
            title_band: 0.0,
            ..room
        });
    }
    let labels = if leans.upright_over_box {
        0.0
    } else {
        bands.left_labels
    };
    Ok(Room { labels, ..room })
}

/// The room of the axis along the floor.
fn level_room(
    chart: &Chart<'_, '_>,
    leans: &Leans,
    flat: &Flat<'_, '_>,
    bands: &Bands,
) -> Result<Room, RenderError> {
    let way = leans.level.names;
    let mut room = Room {
        way,
        labels: 0.0,
        title: flat.level_title,
        title_band: match (way, flat.level_title) {
            (Way::Under | Way::Over, _) => bands.bottom_title,
            (_, Some((width, _))) => width,
            (_, None) => 0.0,
        },
        reach: 0.0,
    };
    let Some(axis) = flat
        .level
        .filter(|a| labels_drawn(Some(a)) && !leans.level_inside)
    else {
        return Ok(room);
    };
    let values = chart.bar_direction == Some(BarDirection::Bar);
    let flat_names = bands.bottom_labels;
    let level_names = matches!(way, Way::Under | Way::Over);
    if level_names && leans.flat_front && !values && flat_names > 0.0 {
        room.labels = flat_names;
        return Ok(room);
    }
    let (widest, line) = chart.side_label_extent(axis, values, true)?;
    let text = axis_text(chart, Some(axis))?;
    let lines = if values || !level_names {
        1
    } else {
        let names = chart.slot_labels();
        let slots = if points_between_categories(chart) {
            names.len()
        } else {
            names.len().saturating_sub(1)
        };
        // The labels of a date axis stand as many slots apart as its steps span.
        let labelled = names.iter().filter(|name| !name.is_empty()).count();
        let step = match chart.dates {
            Some(_) => names.len() as f64 / labelled.max(1) as f64,
            None => 1.0,
        };
        let slot = step * (leans.level.to.x - leans.level.from.x).abs() / slots.max(1) as f64;
        most_lines(chart, &text, &names, slot)
    };
    let gap = title_gap(flat.level_title.is_some());
    (room.labels, room.reach) = names_room(&leans.level, &text, widest, (line, lines), 0.0, gap);
    Ok(room)
}

/// The room of the axis into the depth, its names the series'.
fn receding_room(
    chart: &Chart<'_, '_>,
    axis: &ChartAxis<'_>,
    (lean, inside): (&Lean, bool),
    flat: &Flat<'_, '_>,
) -> Result<Room, RenderError> {
    let title = match &axis.title {
        Some(title) => Some(chart.side_title_extent(axis, title, flat.frame, false)?),
        None => None,
    };
    let way = lean.names;
    let level_names = matches!(way, Way::Under | Way::Over);
    let mut room = Room {
        way,
        labels: 0.0,
        title,
        title_band: title.map_or(0.0, |(width, height)| {
            if level_names {
                height.min(AXIS_TITLE_SHARE * flat.frame.1)
            } else {
                width
            }
        }),
        reach: 0.0,
    };
    if !labels_drawn(Some(axis)) {
        return Ok(room);
    }
    let names: Vec<String> = chart.series.iter().filter_map(|s| s.name.clone()).collect();
    let (widest, line) = chart.label_extent_of(axis, &names)?;
    let text = axis_text(chart, Some(axis))?;
    let slots = if chart.chart_type == ChartType::Surface {
        chart.series.len().saturating_sub(1)
    } else {
        chart.series.len()
    };
    let slot = (lean.to.x - lean.from.x).abs() / slots.max(1) as f64;
    let lines = if level_names {
        most_lines(chart, &text, &names, slot)
    } else {
        1
    };
    let gap = title_gap(title.is_some());
    // The series' names start at the frame's own margin, as those of an axis up the side do.
    let margin = SIDE_LABEL_LEFT - INSET;
    let (labels, reach) = names_room(lean, &text, widest, (line, lines), margin, gap);
    // Names inside the box take no room beside it, and the plot keeps what they would take or reach
    // under it all the same (`axes` slides 42 and 43, `crossed` slide 7).
    (room.labels, room.reach) = match inside {
        true if level_names => (0.0, labels),
        true => (0.0, reach),
        false => (labels, reach),
    };
    Ok(room)
}

/// The most lines a name of `names` takes in a slot `slot` px wide on the page.
fn most_lines(chart: &Chart<'_, '_>, text: &AxisText, names: &[String], slot: f64) -> usize {
    names
        .iter()
        .map(|name| text.lines_in(chart, name, slot).len())
        .max()
        .unwrap_or(1)
}

/// The room names in `text` take along an axis as it `lean`s, the widest `widest` px, of `lines`
/// lines `line` px high, with the gap `gap` before a title, and how far up from the frame's foot
/// names beside the axis reach.
///
/// Under the axis they take what a flat chart's take, whatever the lean lowers them by, and over it
/// the same (`axes` slides 4, 5, 11, 12, 22 and 23). Beside it they take their width and what a level
/// edge square to them would hold them off by, however the axis leans, from `margin` inside the
/// inset; and the lowest beside the floor reaches as far under the plot's foot as the highest beside
/// an axis up the box does over its top (`rooms` slides 13 to 29).
fn names_room(
    lean: &Lean,
    text: &AxisText,
    widest: f64,
    (line, lines): (f64, usize),
    margin: f64,
    gap: f64,
) -> (f64, f64) {
    if matches!(lean.names, Way::Under | Way::Over) {
        let below = BOTTOM_LABEL_ASCENT_SHARE * text.metrics.ascent * text.size;
        let room = lines as f64 * line + below + BOTTOM_LABEL_FOOT - INSET + text.offset + gap;
        (room, 0.0)
    } else {
        let reach = if lean.top {
            0.0
        } else {
            (SIDE_LABEL_TOP + line / 2.0 - INSET).max(0.0)
        };
        (widest + text.clear_of_line() + margin + gap, reach)
    }
}
