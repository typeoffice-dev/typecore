//! The names of a flat chart's category axis, set in the room the rest of the chart leaves them.

use std::borrow::Cow;

use typecore_model::chart::{BarDirection, ChartAxis, LayoutTarget};

use super::bands::{Bands, SideRoom, manual_box, outer_rooms, places_plot};
use crate::chart::cartesian::points::points_between_categories;
use crate::chart::common::axis::{END_MARGIN, NameRoom, Names, axis_text};
use crate::chart::context::Chart;
use crate::chart::levels::{LEVEL_GAP, draws_level_rows, flattened, level_groups_of};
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
    let count = chart.slots();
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
        named: 1.0,
        on_ticks,
        reversed: axis.reverse_order == Some(true),
        fixed: room.fixed,
        leans: chart.category_levels.is_empty(),
    };
    let Some(dates) = chart.dates else {
        let names = named(chart);
        let set = if bars {
            Names::beside(chart, &text, &names, &room, axis.tick_label_skip)
        } else {
            Names::along(chart, &text, &names, &room, axis.tick_label_skip)
        };
        return Ok(set.with_levels(chart, &text, &level_groups_of(chart), (&room, bars)));
    };
    let taken = Names::date_step(chart, &text, dates, &room, bars);
    // The labels are already the ones the axis's steps reach.
    let names = dates.labels(&chart.env.numbers, Some(taken.step), chart.empty);
    let set = if bars {
        Names::beside(chart, &text, &names, &room, Some(1))
    } else {
        Names::dated(chart, &text, &names, &room, &taken)
    };
    Ok(Names {
        date_step: Some(taken.step),
        ..set
    })
}

/// The names an axis of categories writes in its slots, those of a flattened one with their groups' names.
fn named<'n>(chart: &'n Chart<'_, '_>) -> Cow<'n, [String]> {
    let names = chart.slot_labels();
    if chart.category_levels.is_empty() || draws_level_rows(chart) {
        return names;
    }
    let mut names = names.into_owned();
    flattened(chart, &mut names[chart.empty.before..]);
    Cow::Owned(names)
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

/// Gives the levels of `axis`, the category axis of `chart` whose names are set as `names`, their room in `bands`: how
/// much more the labels of the axis take than those of one level.
///
/// Every level takes [`LEVEL_GAP`], what its names reach away from the axis and what they keep clear of it, and the
/// last ends 5 pt in from the frame, 1.5 pt nearer to it than the names of an axis of one level
/// (PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `tiers`: a flattened axis as well).
pub(super) fn level_band(
    chart: &Chart<'_, '_>,
    axis: Option<&ChartAxis<'_>>,
    names: Option<&Names>,
    bands: &mut Bands,
) -> Result<f64, RenderError> {
    let axis = axis.filter(|_| !chart.category_levels.is_empty());
    let (Some(axis), Some(names)) = (axis, names) else {
        return Ok(0.0);
    };
    let bars = chart.bar_direction == Some(BarDirection::Bar);
    let clear = axis_text(chart, Some(axis))?.clear_of_axis(bars);
    let outer = names.levels.iter();
    let outer: f64 = outer.map(|level| LEVEL_GAP + level.extent + clear).sum();
    let more = outer - LEVEL_GAP;
    *(if bars {
        &mut bands.left_labels
    } else {
        &mut bands.bottom_labels
    }) += more;
    Ok(more)
}
