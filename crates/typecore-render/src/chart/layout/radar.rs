//! Where the web of a radar chart stands in the room its title and legend leave, and the lines the
//! names of its categories are set in.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `radars`: the web is the
//! largest about the middle of its room that keeps clear of the room's edges what its names and labels
//! take.

use typecore_model::chart::LayoutTarget;

use super::ChartLayout;
use super::axes::labels_drawn;
use super::bands::{places_plot, stated_box};
use super::units::unit_beside_web;
use crate::chart::common::axis::{AxisText, END_MARGIN, Names, RoundNames, axis_text};
use crate::chart::context::Chart;
use crate::chart::layout_metrics::INSET;
use crate::chart::radial::radar::places;
use crate::chart::scale::Rect;
use crate::error::RenderError;

/// How much of the width of its room a line of a name takes at most.
const LINE_SHARE: f64 = 0.25;

/// How much of what the web would reach without its names they take of it at most.
const MOST_OF_REACH: f64 = 0.5;

/// How far a web without any room reaches: PowerPoint drew one a dot of its print wide, 0.24 pt.
const LEAST_REACH: f64 = 0.16;

/// The layout `bare` of a radar chart in a frame `frame` px, its web, its names and the label of its
/// display unit placed in the room its title and legend leave.
///
/// The web stands in the room and the margin of names round it, or in the box a manual layout states for
/// the plot with its labels ([`Round::in_room`]), or it is the box a manual layout states for the plot
/// itself ([`Round::in_box`]). The label of the display unit takes the left of the room.
pub(super) fn radar_layout(
    chart: &Chart<'_, '_>,
    frame: (f64, f64),
    bare: ChartLayout,
) -> Result<ChartLayout, RenderError> {
    let unit = unit_beside_web(chart)?;
    let taken = unit.as_ref().map_or(0.0, |unit| unit.room(chart));
    let region = bare.room;
    let region = Rect::new(
        region.x + taken,
        region.y,
        (region.w - taken).max(0.0),
        region.h,
    );
    let whole = grown(region, (END_MARGIN, END_MARGIN));
    let round = Round::of(chart)?;
    let stated = chart
        .plot_area_layout
        .as_ref()
        .filter(|layout| places_plot(layout));
    let placed = match stated {
        None => round.in_room(whole, END_MARGIN),
        Some(layout) if layout.target == Some(LayoutTarget::Inner) => {
            let automatic = round.in_room(whole, END_MARGIN).plot;
            round.in_box(stated_box(layout, frame, region, automatic), frame)
        }
        Some(layout) => round.in_room(stated_box(layout, frame, region, whole), 0.0),
    };
    let unit = match unit {
        Some(unit) => Some(unit.placed(chart, frame, placed.plot, placed.half)?),
        None => None,
    };
    Ok(ChartLayout {
        plot: placed.plot,
        area: placed.plot,
        names: placed.names,
        web_half: Some(placed.half),
        unit_labels: unit.into_iter().collect(),
        ..bare
    })
}

/// Where the web of a radar chart stands.
struct Placed {
    /// The square it fills.
    plot: Rect,
    /// The names of the categories round it.
    names: Option<Names>,
    /// Half the shorter side of the box it stands in with the names, px.
    half: f64,
}

/// What stands round the web of a radar chart: the names of its categories, where it draws them, and the
/// labels of its value axis.
struct Round<'c, 'd, 'e> {
    names: Option<RoundNames<'c, 'd, 'e>>,
    labels: AxisText,
    labelled: bool,
}

impl<'c, 'd, 'e> Round<'c, 'd, 'e> {
    fn of(chart: &'c Chart<'d, 'e>) -> Result<Self, RenderError> {
        let axis = chart.category_axis.as_ref();
        let names = if labels_drawn(axis) {
            RoundNames::of(chart, axis, places(chart))?
        } else {
            None
        };
        Ok(Self {
            names,
            labels: axis_text(chart, chart.value_axis.as_ref())?,
            labelled: labels_drawn(chart.value_axis.as_ref()),
        })
    }

    /// The web in the middle of `room`, `margin` px of which are the names' alone.
    ///
    /// The labels of the value axis take half a line over the web and under it; without labels and names
    /// a tick mark's length stays free there. The names take what [`RoundNames::over`] says, and where
    /// they are drawn wider than the room beside such a web, it is as much smaller. A web they leave
    /// nothing is a dot where the names on its left end.
    fn in_room(&self, room: Rect, margin: f64) -> Placed {
        let half = (room.w / 2.0, room.h / 2.0);
        let across = half.0 - margin;
        let labels = self.labels.line() / 2.0;
        let (names, radius, beside) = match &self.names {
            Some(names) => {
                let kept = if self.labelled { labels } else { 0.0 };
                let up = half.1 - kept.max(margin);
                let width = 2.0 * across;
                let radius = up.min(half.1 - names.over(width, MOST_OF_REACH * up));
                let drawn = names.drawn(LINE_SHARE * width, radius);
                let beside = names.beside(&drawn);
                (Some(drawn), radius.min(half.0 - beside), beside)
            }
            None => {
                let kept = if self.labelled {
                    labels
                } else {
                    self.labels.mark_length()
                };
                (None, half.1 - kept.max(margin), 0.0)
            }
        };
        let web = middle_square(room, 2.0 * radius.min(across).max(LEAST_REACH));
        Placed {
            plot: Rect::new(web.x.max(room.x + beside), web.y, web.w, web.h),
            names,
            half: half.0.min(half.1),
        }
    }

    /// The web in `stated`, the box a manual layout states for the plot itself, in a frame `frame` px.
    ///
    /// The box grown by the names round it stands for the box of the plot with its labels. The web fills
    /// the stated one while that box stays in the frame; else that box is moved into the frame and the
    /// web laid out anew in it.
    fn in_box(&self, stated: Rect, frame: (f64, f64)) -> Placed {
        let side = stated.w.min(stated.h);
        let kept = |names| Placed {
            plot: middle_square(stated, side),
            names,
            half: side / 2.0,
        };
        let Some(names) = &self.names else {
            return kept(None);
        };
        let over = names.over(stated.w, MOST_OF_REACH * (side + self.labels.line()) / 2.0);
        let long = stated.x - INSET - names.clear_beside();
        let drawn = names.drawn(long, stated.h / 2.0 + over);
        let beside = names.beside(&drawn);
        let across = moved_in((stated.x, stated.w), beside, frame.0);
        let up = moved_in((stated.y, stated.h), over, frame.1);
        if across.is_none() && up.is_none() {
            return kept(Some(drawn));
        }
        let grown = grown(stated, (beside, over));
        let (x, w) = across.unwrap_or((grown.x, grown.w));
        let (y, h) = up.unwrap_or((grown.y, grown.h));
        self.in_room(Rect::new(x, y, w, h), 0.0)
    }
}

/// Where a box from `start`, `length` long, and `by` px more at both its ends stands in a frame `whole`
/// px long, its start and its length, where it is moved: as far as it reaches past one end of the frame,
/// and cut at the other. One reaching past both ends stays where the box itself stands inside.
fn moved_in((start, length): (f64, f64), by: f64, whole: f64) -> Option<(f64, f64)> {
    let (first, last) = (start - by, start + length + by);
    match (first < 0.0, last > whole) {
        (false, false) => None,
        (true, true) => {
            let inside = start > 0.0 && start + length < whole;
            (!inside).then_some((0.0, whole))
        }
        (true, false) => Some((0.0, (last - first).min(whole))),
        (false, true) => {
            let first = (first + whole - last).max(0.0);
            Some((first, whole - first))
        }
    }
}

/// `rect` with `by` px more on each side, across and up.
fn grown(rect: Rect, by: (f64, f64)) -> Rect {
    Rect::new(
        rect.x - by.0,
        rect.y - by.1,
        rect.w + 2.0 * by.0,
        rect.h + 2.0 * by.1,
    )
}

/// The square with sides `side` px long in the middle of `rect`.
fn middle_square(rect: Rect, side: f64) -> Rect {
    Rect::new(
        rect.x + (rect.w - side) / 2.0,
        rect.y + (rect.h - side) / 2.0,
        side,
        side,
    )
}
