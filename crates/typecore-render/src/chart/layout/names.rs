//! The names of a flat chart's category axis, set in the room the rest of the chart leaves them.

use std::borrow::Cow;

use typecore_model::chart::{BarDirection, ChartAxis, LayoutTarget};

use super::axes::{FLATTENED_LINE_TRIM, LEVEL_ROOM_TRIM, LEVEL_SIDE_GAP};
use super::bands::{Bands, SideRoom, manual_box, outer_rooms, places_plot};
use crate::chart::cartesian::points::points_between_categories;
use crate::chart::common::axis::{END_MARGIN, NameRoom, Names, axis_text};
use crate::chart::context::Chart;
use crate::chart::dates::{date_steps, dated_chart};
use crate::chart::levels::{MAX_LEVELS, draws_level_rows, flattened, level_rows};
use crate::chart::scale::Rect;
use crate::error::RenderError;

/// The names of `axis`, the category axis of `chart`, whose title and legend leave `outer` of a
/// frame `frame` px and whose other parts take `bands` of it.
///
/// The slots are those of the plot as it would stand with no name reaching past it. A manual
/// layout stating the plot itself fixes them; one stating the plot with its labels is the room in
/// place of what the title and the legend leave (`testing/powerpoint-probes/axis-readings`,
/// `region` slides 12 to 17).
pub(super) fn set_names(
    chart: &Chart<'_, '_>,
    axis: &ChartAxis<'_>,
    frame: (f64, f64),
    outer: Rect,
    bands: &Bands,
) -> Result<Names, RenderError> {
    let dates = date_steps(chart).filter(|dates| chart.takes_slots(dates.slots));
    let count = dates
        .as_ref()
        .map_or_else(|| chart.slots(), |dates| dates.slots + chart.empty.both());
    let text = axis_text(chart, Some(axis))?;
    let bars = chart.bar_direction == Some(BarDirection::Bar);
    let on_ticks = !points_between_categories(chart);
    let room = SetRoom::of(chart, frame, outer, bands);
    let (along, taken) = if bars {
        (room.size.1, room.vertical)
    } else {
        (room.size.0, room.horizontal)
    };
    let across = if bars {
        room.size.0 / 2.0 - text.side_cut()
    } else {
        room.size.1 / 2.0
    };
    let room = NameRoom {
        along,
        taken,
        across,
        slots: if on_ticks {
            count.saturating_sub(1).max(1)
        } else {
            count
        },
        on_ticks,
        reversed: axis.reverse_order == Some(true),
        fixed: room.fixed,
        leans: chart.category_levels.is_empty(),
    };
    let Some(dates) = dates else {
        let names = named(chart, &chart.categories, count);
        return Ok(if bars {
            Names::beside(chart, &text, &names, &room, axis.tick_label_skip)
        } else {
            Names::along(chart, &text, &names, &room, axis.tick_label_skip)
        });
    };
    let (date_step, turn) = Names::date_step(chart, &text, &dates, &room, bars);
    let dated = dated_chart(chart, date_step);
    let labels = dated
        .as_ref()
        .map_or(&chart.categories, |dated| &dated.chart.categories);
    let names = named(chart, labels, count);
    let set = if bars {
        // The labels are already the ones the axis's steps reach.
        Names::beside(chart, &text, &names, &room, Some(1))
    } else {
        Names::dated(chart, &text, &names, &room, turn)
    };
    Ok(Names { date_step, ..set })
}

/// `names`, one for each of the `count` slots of the category axis, empty where the slot is and past the last
/// category that has one, those of a flattened axis with their groups' names.
fn named<'n>(chart: &Chart<'_, '_>, names: &'n [String], count: usize) -> Cow<'n, [String]> {
    let flat = !chart.category_levels.is_empty() && !draws_level_rows(chart);
    if names.len() == count && !flat {
        return Cow::Borrowed(names);
    }
    let mut all = names.to_vec();
    let before = chart.empty.before;
    all.resize(count - before, String::new());
    if flat {
        flattened(chart, &mut all);
    }
    all.splice(0..0, std::iter::repeat_n(String::new(), before));
    Cow::Owned(all)
}

/// The room a chart's axes stand in and what its parts take of each side.
struct SetRoom {
    size: (f64, f64),
    /// What is taken at the left and the right.
    horizontal: (f64, f64),
    /// What is taken at the foot and the top.
    vertical: (f64, f64),
    /// The room is the plot itself.
    fixed: bool,
}

impl SetRoom {
    fn of(chart: &Chart<'_, '_>, frame: (f64, f64), outer: Rect, bands: &Bands) -> Self {
        let whole = (outer.w + 2.0 * END_MARGIN, outer.h + 2.0 * END_MARGIN);
        let Some(layout) = chart.plot_area_layout.as_ref().filter(|l| places_plot(l)) else {
            let plot = bands.inner(outer, true);
            let right = outer.x + outer.w - plot.x - plot.w;
            let foot = outer.y + outer.h - plot.y - plot.h;
            return Self {
                size: whole,
                horizontal: (END_MARGIN + plot.x - outer.x, END_MARGIN + right),
                vertical: (END_MARGIN + foot, END_MARGIN + plot.y - outer.y),
                fixed: false,
            };
        };
        let placed = manual_box(layout, frame, outer, bands);
        if layout.target == Some(LayoutTarget::Inner) {
            // The plot keeps its size; how far its names reach away from it is bounded by the
            // chart.
            let bars = chart.bar_direction == Some(BarDirection::Bar);
            return Self {
                size: if bars {
                    (whole.0, placed.h)
                } else {
                    (placed.w, whole.1)
                },
                horizontal: (0.0, 0.0),
                vertical: (0.0, 0.0),
                fixed: true,
            };
        }
        let SideRoom {
            left,
            right,
            top,
            foot,
        } = outer_rooms(bands);
        Self {
            size: (placed.w, placed.h),
            horizontal: (left, right),
            vertical: (foot, top),
            fixed: false,
        }
    }
}

/// Gives the outer levels of `axis`, the category axis of `chart`, their room in `bands`.
///
/// Those of a horizontal `bar` chart stand in rows left of the leaf labels (`chart-combo.pptx`
/// slide 14: the axis stood 29.5 px further in for one outer level of 26 px), the others in rows
/// under them.
pub(super) fn level_band(
    chart: &Chart<'_, '_>,
    axis: Option<&ChartAxis<'_>>,
    bar: bool,
    bands: &mut Bands,
) {
    let Some(axis) = axis.filter(|_| !chart.category_levels.is_empty()) else {
        return;
    };
    let rows = level_rows(chart);
    let taken = rows as f64 * chart.level_step(axis);
    if bar {
        if rows > 0 {
            bands.left_labels += taken + LEVEL_SIDE_GAP;
        }
    } else if rows > 0 {
        bands.bottom_labels += taken - LEVEL_ROOM_TRIM;
    } else {
        let outer = chart.category_levels.len().min(MAX_LEVELS);
        bands.bottom_labels -= outer as f64 * FLATTENED_LINE_TRIM;
    }
}
