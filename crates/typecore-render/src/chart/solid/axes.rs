//! A 3D chart's axes along the box's edges: each tick mark and label stands at its own point of
//! the edge on the page, so an edge leaning under a turned view carries its marks along it, as
//! PowerPoint 16.114 drew them (`testing/powerpoint-probes/chart-3d`, `view` slides 7 to 10,
//! 14 and 15, `bars` slides 4 and 5).

use slideglance_draw::Item;
use typecore_model::chart::{ChartAxis, TickLabelPosition, TickMark};
use typecore_text::drawn::label::Anchor;

use super::space::{P3, Space};
use crate::chart::cartesian::axes::category_labels_drawn;
use crate::chart::common::axis::{axis_line, axis_text};
use crate::chart::common::values::value_text;
use crate::chart::common::{UNSTATED_TICK_MARK, tick_lengths, unit_divisor};
use crate::chart::context::Chart;
use crate::chart::paint::segment;
use crate::chart::scale::{AxisScale, axis_is_deleted, draws_nth, tick_label_position};
use crate::error::RenderError;

/// How an axis's edge runs on the page, which decides where its marks and labels stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Run {
    /// Up the box's front: level marks, labels to the left, ending at the mark.
    Upright,
    /// Along the box's front foot: upright marks, labels under them, centred.
    Level,
    /// Along the floor's near side into the depth: level marks, labels to the right.
    Receding,
}

/// An axis along the box's edge from `from` to `to`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Edge {
    pub from: P3,
    pub to: P3,
    pub run: Run,
}

impl Edge {
    fn at(&self, share: f64) -> P3 {
        let lerp = |a: f64, b: f64| a + (b - a) * share;
        [
            lerp(self.from[0], self.to[0]),
            lerp(self.from[1], self.to[1]),
            lerp(self.from[2], self.to[2]),
        ]
    }
}

/// The marks and labels of the value axis `axis` along `edge`, by `scale`.
pub(super) fn value_axis(
    chart: &Chart<'_, '_>,
    space: &Space,
    axis: Option<&ChartAxis<'_>>,
    edge: Edge,
    scale: &AxisScale,
) -> Result<Vec<Item>, RenderError> {
    if axis_is_deleted(axis) {
        return Ok(Vec::new());
    }
    let format = axis
        .and_then(|a| a.number_format.as_ref())
        .map(|f| f.format_code.as_str());
    let divisor = unit_divisor(axis);
    let marks: Vec<(f64, Option<String>)> = scale
        .ticks
        .iter()
        .map(|&tick| (scale.ratio(tick), Some(value_text(tick / divisor, format))))
        .filter(|(ratio, _)| (-0.001..=1.001).contains(ratio))
        .collect();
    let labels = tick_label_position(axis) != Some(TickLabelPosition::None);
    marks_along(chart, space, axis, edge, &marks, &[], labels, TickMark::Out)
}

/// The marks of the category axis `axis` along `edge` at the bounds of `names.len()` slots and
/// its labels, `names`, in the middles of the slots.
pub(super) fn category_axis(
    chart: &Chart<'_, '_>,
    space: &Space,
    axis: Option<&ChartAxis<'_>>,
    edge: Edge,
    names: &[String],
) -> Result<Vec<Item>, RenderError> {
    if axis_is_deleted(axis) || names.is_empty() {
        return Ok(Vec::new());
    }
    let n = names.len() as f64;
    let bounds: Vec<(f64, Option<String>)> =
        (0..=names.len()).map(|k| (k as f64 / n, None)).collect();
    let skip = axis.and_then(|a| a.tick_label_skip);
    let middles: Vec<(f64, String)> = names
        .iter()
        .enumerate()
        .filter(|(k, _)| draws_nth(*k, skip))
        .map(|(k, name)| ((k as f64 + 0.5) / n, name.clone()))
        .collect();
    marks_along(
        chart,
        space,
        axis,
        edge,
        &bounds,
        &middles,
        category_labels_drawn(axis),
        UNSTATED_TICK_MARK,
    )
}

/// The marks of an axis along `edge` whose `names` stand at its points, the first at the
/// edge's start and the last at its end, each name at its mark: a surface's series axis
/// (`kinds` slides 8 to 13: R1 to R4 at the four ticks from the front to the back).
pub(super) fn point_axis(
    chart: &Chart<'_, '_>,
    space: &Space,
    axis: Option<&ChartAxis<'_>>,
    edge: Edge,
    names: &[String],
) -> Result<Vec<Item>, RenderError> {
    if axis_is_deleted(axis) || names.is_empty() {
        return Ok(Vec::new());
    }
    let span = names.len().saturating_sub(1).max(1) as f64;
    let marks: Vec<(f64, Option<String>)> = names
        .iter()
        .enumerate()
        .map(|(k, name)| (k as f64 / span, Some(name.clone())))
        .collect();
    marks_along(
        chart,
        space,
        axis,
        edge,
        &marks,
        &[],
        category_labels_drawn(axis),
        UNSTATED_TICK_MARK,
    )
}

/// The tick marks at `marks` (shares of the edge, each with the label standing at it) and the
/// labels at `middles`, along `edge`.
#[allow(clippy::too_many_arguments)]
fn marks_along(
    chart: &Chart<'_, '_>,
    space: &Space,
    axis: Option<&ChartAxis<'_>>,
    edge: Edge,
    marks: &[(f64, Option<String>)],
    middles: &[(f64, String)],
    labels: bool,
    unstated: TickMark,
) -> Result<Vec<Item>, RenderError> {
    let stated = chart.env.outline(axis.and_then(|a| a.line))?;
    let line = axis_line(chart, stated.as_ref());
    let mark = axis.map_or(unstated, |a| {
        a.major_tick_mark.unwrap_or(UNSTATED_TICK_MARK)
    });
    let (in_len, out_len) = tick_lengths(mark);
    let text = axis_text(chart, axis)?;
    let mut out = Vec::new();
    for (share, _) in marks {
        if matches!(mark, TickMark::None) {
            break;
        }
        let p = space.page(edge.at(*share));
        let (x1, y1, x2, y2) = match edge.run {
            Run::Upright => (p.x - out_len, p.y, p.x + in_len, p.y),
            Run::Receding => (p.x - in_len, p.y, p.x + out_len, p.y),
            Run::Level => (p.x, p.y - in_len, p.x, p.y + out_len),
        };
        out.extend(
            chart
                .env
                .path_item(segment(x1, y1, x2, y2)?, None, line.as_ref())?,
        );
    }
    if !labels {
        return Ok(out);
    }
    let reach = if matches!(mark, TickMark::None) {
        0.0
    } else {
        out_len
    };
    let placed = marks
        .iter()
        .filter_map(|(share, label)| label.as_ref().map(|l| (*share, l.as_str())))
        .chain(
            middles
                .iter()
                .map(|(share, label)| (*share, label.as_str())),
        );
    for (share, label) in placed {
        let p = space.page(edge.at(share));
        let (at, anchor) = match edge.run {
            Run::Upright => (
                (p.x - reach - text.side_offset(), text.beside(p.y)),
                Anchor::End,
            ),
            Run::Receding => (
                (p.x + reach + text.side_offset(), text.beside(p.y)),
                Anchor::Start,
            ),
            Run::Level => ((p.x, text.below(p.y + reach)), Anchor::Middle),
        };
        out.extend(chart.label(&text.look, label, at, anchor, None)?);
    }
    Ok(out)
}
