//! The marks and the names of a 3D chart's axes along the box's edges.
//!
//! Each tick mark and name of a turned box stands at its own point of the edge on the page, so an
//! edge leaning under the view carries its marks along it, as PowerPoint 16.114 drew them
//! (`testing/powerpoint-probes/chart-3d`, `view` slides 7 to 10, 14 and 15, `sides`, `rooms`).

use typecore_color::ResolvedColor;
use typecore_draw::Item;
use typecore_model::chart::{ChartAxis, ChartType, TickLabelPosition, TickMark};

use super::lean::{Lean, Way};
use super::plot::Plot3d;
use super::sides::Edge;
use super::space::Space;
use crate::chart::cartesian::axes::{category_labels_drawn, category_reversed};
use crate::chart::cartesian::axis_lines::{CategoryLine, category_tick_marks};
use crate::chart::cartesian::grid::{CategorySlots, date_marks};
use crate::chart::cartesian::names::set_category_names;
use crate::chart::common::UNSTATED_TICK_MARK;
use crate::chart::common::axis::{
    Stand, axis_line, axis_text, value_axis_labels, value_axis_marks, value_axis_options,
};
use crate::chart::common::numbers::Written;
use crate::chart::common::values::TickNumbers;
use crate::chart::context::Chart;
use crate::chart::paint::segment;
use crate::chart::scale::{AxisScale, axis_is_deleted, draws_nth, tick_label_position};
use crate::error::RenderError;

/// An edge of the box an axis stands at and how it leans on the page.
type Leaning = (Edge, Lean);

/// Where an axis stands on the page: its line and its marks, and its names.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub line: Leaning,
    pub names: Leaning,
}

/// The marks and the names of the axis up the box and of the one across it.
///
/// Where the box's front lies flat on the page the names stand along it as those of a flat chart do
/// along its plot, broken and turned as the layout set them.
pub(super) fn axes(chart: &Chart<'_, '_>, box3d: &Plot3d) -> Result<Vec<Item>, RenderError> {
    let (upright, level) = (box3d.upright(), box3d.level());
    let front = box3d.space.front_is_flat();
    let (value, category) = if box3d.horizontal {
        (level, Some(upright))
    } else {
        (Some(upright), level)
    };
    let mut out = Vec::new();
    if let Some(place) = value {
        out = if front && !box3d.horizontal && box3d.crossings.upright.plain() {
            front_values(chart, box3d, place)?
        } else {
            value_axis(chart, &box3d.space, place, &box3d.scale.scale)?
        };
    }
    if let Some(place) = category {
        let under = [place.line.1.names, place.names.1.names] == [Way::Under; 2];
        out.extend(if front && !box3d.horizontal && under {
            front_names(chart, box3d, place)?
        } else {
            let names = chart.slot_labels();
            let axis = chart.category_axis.as_ref();
            let marks = if let Some((marks, _)) = date_marks(chart, 1.0, box3d.cat_count) {
                at_days(chart, marks, &names)
            } else if box3d.points_on_ticks {
                at_points(&names)
            } else {
                in_slots(axis, &names)
            };
            named_axis(
                chart,
                &box3d.space,
                axis,
                place,
                &marks.along(category_reversed(chart)),
            )?
        });
    }
    Ok(out)
}

/// The labels and the marks of the value axis up a front that lies flat on the page.
fn front_values(
    chart: &Chart<'_, '_>,
    box3d: &Plot3d,
    place: Place,
) -> Result<Vec<Item>, RenderError> {
    let lean = place.line.1;
    let (foot, head) = (lean.from, lean.to);
    let mut options = value_axis_options(chart, 0.0);
    options.plot_w = None;
    options.gridlines = false;
    options.line_x = Some(foot.x);
    options.on_box = true;
    let scale = &box3d.scale.scale;
    let at = (foot.x, head.y, foot.y - head.y);
    let mut out = value_axis_marks(scale, at, options)?;
    out.extend(value_axis_labels(scale, at, options)?);
    Ok(out)
}

/// The names and the marks of the category axis along a front that lies flat on the page, under the
/// planes it and its names stand at.
fn front_names(
    chart: &Chart<'_, '_>,
    box3d: &Plot3d,
    place: Place,
) -> Result<Vec<Item>, RenderError> {
    let (line, names) = (place.line.1, place.names.1);
    let (left, width) = (line.from.x, line.to.x - line.from.x);
    let mut out = category_tick_marks(
        chart,
        (left, line.from.y, width, 0.0),
        box3d.cat_count,
        false,
        CategoryLine {
            at: line.from.y,
            away: 1.0,
        },
    )?;
    let slots = CategorySlots::of(chart, width, box3d.cat_count);
    let turned = category_reversed(chart);
    out.extend(set_category_names(
        chart,
        Stand::Under(names.from.y),
        slots.size,
        |c| {
            let middle = slots.middle(c);
            left + if turned { width - middle } else { middle }
        },
    )?);
    Ok(out)
}

/// The series axis of a chart whose series stand in rows into the depth, the first series' name in
/// front (`bars` slide 4). A surface's series stand at the axis's points, the first at its front end
/// and the last at its back one (`kinds` slides 8 to 13: R1 to R4 at the four ticks from the front to
/// the back). One turned over runs from the back (`axes` slides 7 to 9).
pub(super) fn series_axis(
    chart: &Chart<'_, '_>,
    box3d: &Plot3d,
    names: &[String],
) -> Result<Vec<Item>, RenderError> {
    let Some(place) = box3d.receding() else {
        return Ok(Vec::new());
    };
    let axis = chart.series_axis.as_ref();
    let marks = if chart.chart_type == ChartType::Surface {
        at_points(names)
    } else {
        in_slots(axis, names)
    };
    let marks = marks.along(box3d.layout.series_turned);
    named_axis(chart, &box3d.space, axis, place, &marks)
}

/// A label of an axis along an edge at its share of the way, in the colour its number format states.
#[derive(Clone, Copy)]
struct Label<'n> {
    share: f64,
    text: &'n str,
    color: Option<ResolvedColor>,
}

impl<'n> Label<'n> {
    fn name((share, name): (f64, &'n String)) -> Self {
        Self {
            share,
            text: name,
            color: None,
        }
    }
}

/// The tick marks and the labels of an axis along an edge, each at its share of the way along it.
struct Marks<'n> {
    marks: Vec<f64>,
    labels: Vec<Label<'n>>,
    /// How much of the edge a label has to itself.
    slot: f64,
}

impl Marks<'_> {
    /// These along an axis that runs from the edge's far end where it is `turned` over.
    fn along(mut self, turned: bool) -> Self {
        if turned {
            self.marks
                .iter_mut()
                .for_each(|share| *share = 1.0 - *share);
            self.labels
                .iter_mut()
                .for_each(|label| label.share = 1.0 - label.share);
        }
        self
    }
}

/// `names` in the middles of as many slots along the edge, the marks at the slots' bounds.
fn in_slots<'n>(axis: Option<&ChartAxis<'_>>, names: &'n [String]) -> Marks<'n> {
    let slot = 1.0 / names.len().max(1) as f64;
    let skip = axis.and_then(|a| a.tick_label_skip);
    Marks {
        marks: (0..=names.len()).map(|k| k as f64 * slot).collect(),
        labels: names
            .iter()
            .enumerate()
            .filter(|(k, _)| draws_nth(*k, skip))
            .map(|(k, name)| Label::name(((k as f64 + 0.5) * slot, name)))
            .collect(),
        slot,
    }
}

/// `names` at the edge's points, the first at its start and the last at its end, each at a mark.
fn at_points(names: &[String]) -> Marks<'_> {
    let slot = 1.0 / names.len().saturating_sub(1).max(1) as f64;
    let share = |k: usize| k as f64 * slot;
    Marks {
        marks: (0..names.len()).map(share).collect(),
        labels: names
            .iter()
            .enumerate()
            .map(|(k, name)| Label::name((share(k), name)))
            .collect(),
        slot,
    }
}

/// The labels `names` of the slots of a date axis in their middles along the edge, and `marks` where its steps end.
fn at_days<'n>(chart: &Chart<'_, '_>, marks: Vec<f64>, names: &'n [String]) -> Marks<'n> {
    let slots = CategorySlots::of(chart, 1.0, names.len());
    let apart = marks.windows(2).map(|pair| pair[1] - pair[0]);
    let numbered = names.iter().enumerate();
    Marks {
        slot: apart.fold(1.0, f64::min),
        marks,
        labels: numbered
            .filter(|(_, name)| !name.is_empty())
            .map(|(slot, name)| Label::name((slots.middle(slot), name)))
            .collect(),
    }
}

/// The marks and labels of the value axis along an edge, by `scale`.
fn value_axis(
    chart: &Chart<'_, '_>,
    space: &Space,
    place: Place,
    scale: &AxisScale,
) -> Result<Vec<Item>, RenderError> {
    let axis = chart.value_axis.as_ref();
    if axis_is_deleted(axis) {
        return Ok(Vec::new());
    }
    let numbers = TickNumbers::of(chart, axis);
    let ticks: Vec<(f64, Written)> = scale
        .ticks
        .iter()
        .map(|&tick| (scale.ratio(tick), numbers.label(tick)))
        .filter(|(ratio, _)| (-0.001..=1.001).contains(ratio))
        .collect();
    let labelled = tick_label_position(axis) != Some(TickLabelPosition::None);
    let marks = Marks {
        marks: ticks.iter().map(|(share, _)| *share).collect(),
        labels: ticks
            .iter()
            .filter(|_| labelled)
            .map(|(share, label)| Label {
                share: *share,
                text: &label.text,
                color: label.color,
            })
            .collect(),
        slot: 1.0,
    };
    marks_along(chart, space, axis, place, &marks, TickMark::Out)
}

/// The marks and labels of an axis of names, the categories' or the series'.
fn named_axis(
    chart: &Chart<'_, '_>,
    space: &Space,
    axis: Option<&ChartAxis<'_>>,
    place: Place,
    marks: &Marks<'_>,
) -> Result<Vec<Item>, RenderError> {
    if axis_is_deleted(axis) || marks.marks.is_empty() {
        return Ok(Vec::new());
    }
    let labels = if category_labels_drawn(axis) {
        marks.labels.clone()
    } else {
        Vec::new()
    };
    let marks = Marks {
        marks: marks.marks.clone(),
        labels,
        slot: marks.slot,
    };
    marks_along(chart, space, axis, place, &marks, UNSTATED_TICK_MARK)
}

/// `marks` along the edges an axis and its names stand at.
fn marks_along(
    chart: &Chart<'_, '_>,
    space: &Space,
    axis: Option<&ChartAxis<'_>>,
    place: Place,
    marks: &Marks<'_>,
    unstated: TickMark,
) -> Result<Vec<Item>, RenderError> {
    let stated = chart.env.outline(axis.and_then(|a| a.line))?;
    let line = axis_line(chart, stated.as_ref());
    let kind = axis.map_or(unstated, |a| {
        a.major_tick_mark.unwrap_or(UNSTATED_TICK_MARK)
    });
    let text = axis_text(chart, axis)?;
    let mut out = Vec::new();
    let (edge, lean) = place.line;
    if !matches!(kind, TickMark::None) {
        let (inside, outside) = text.major_marks(kind);
        for share in &marks.marks {
            let (x1, y1, x2, y2) = lean.mark(space.page(edge.at(*share)), inside, outside);
            let path = segment(x1, y1, x2, y2)?;
            out.extend(chart.env.path_item(path, None, line.as_ref())?);
        }
    }
    let (edge, lean) = place.names;
    let slot = marks.slot * (lean.to.x - lean.from.x).abs();
    for Label {
        share,
        text: label,
        color,
    } in &marks.labels
    {
        let text = text.in_color(*color);
        let lines = if matches!(lean.names, Way::Under | Way::Over) {
            text.lines_in(chart, label, slot)
        } else {
            vec![(*label).to_owned()]
        };
        let width = lines
            .iter()
            .map(|line| chart.measure(&text.look, line))
            .fold(0.0, f64::max);
        let ((x, baseline), anchor) =
            lean.name(&text, (width, lines.len()), space.page(edge.at(*share)));
        for (k, line) in lines.iter().enumerate() {
            let at = (x, baseline + k as f64 * text.line());
            out.extend(chart.label(&text.look, line, at, anchor, None)?);
        }
    }
    Ok(out)
}
