//! The display-unit labels of a chart's value axes: the room they take beyond their axes' labels,
//! and where they stand.
//!
//! A label stands beside its axis as a title does, its box a title's ([`Chart::unit_label_box`]) beyond the
//! labels and the gap to them, at the upper end of the axis. PowerPoint 16.114 for Mac,
//! `testing/powerpoint-probes/chart-drawing`, `scales`: 18 pt labels in Malgun Gothic up the side and along
//! the foot; PowerPoint 16.113.4 on `chart-layout.pptx` slide 1: a 10 pt label in Calibri moved the value
//! labels 21.2 pt and an 18 pt one in Arial 29.7. A label moved by its own layout keeps that room.

use typecore_model::chart::ChartAxis;

use super::axes::labels_drawn;
use super::bands::{Bands, foot_band, side_band};
use crate::chart::common::axis::axis_text;
use crate::chart::context::Chart;
use crate::chart::layout_metrics::LABEL_TITLE_GAP;
use crate::chart::radial::radar::widest_value_label;
use crate::chart::scale::{Rect, resolve_layout};
use crate::chart::text::{UnitLabel, unit_label};
use crate::error::RenderError;

/// An axis and its label.
type Labelled<'a> = (UnitLabel, &'a ChartAxis<'a>);

/// The labels of the value axis up the left side and of the one along the bottom.
pub(super) struct Units<'a> {
    left: Option<Labelled<'a>>,
    bottom: Option<Labelled<'a>>,
}

impl<'a> Units<'a> {
    /// The labels `left` and `bottom` state, the value axes that draw their labels.
    pub(super) fn of(
        chart: &Chart<'_, '_>,
        left: Option<&'a ChartAxis<'a>>,
        bottom: Option<&'a ChartAxis<'a>>,
    ) -> Result<Self, RenderError> {
        let labelled = |axis: Option<&'a ChartAxis<'a>>, upright| match axis {
            Some(axis) => Ok(unit_label(chart, axis, upright)?.map(|label| (label, axis))),
            None => Ok::<_, RenderError>(None),
        };
        Ok(Self {
            left: labelled(left, true)?,
            bottom: labelled(bottom, false)?,
        })
    }

    /// What the boxes of the labels take across their axes, the one of the axis up the left side first.
    pub(super) fn extents(&self, chart: &Chart<'_, '_>) -> (f64, f64) {
        let extent = |held: &Option<Labelled<'_>>| {
            held.as_ref()
                .map_or((0.0, 0.0), |(label, _)| chart.unit_label_box(label))
        };
        (extent(&self.left).0, extent(&self.bottom).1)
    }

    /// Gives the labels their rooms in `bands`.
    pub(super) fn take(&self, chart: &Chart<'_, '_>, bands: &mut Bands) {
        let (left, bottom) = self.extents(chart);
        if self.left.is_some() {
            bands.left_labels += left + LABEL_TITLE_GAP;
        }
        if self.bottom.is_some() {
            bands.bottom_labels += bottom + LABEL_TITLE_GAP;
        }
    }

    /// The labels and their boxes beside `plot`, in a frame `w` by `h` px.
    pub(super) fn placed(
        self,
        chart: &Chart<'_, '_>,
        (w, h): (f64, f64),
        plot: Rect,
        bands: &Bands,
    ) -> Result<Vec<(UnitLabel, Rect)>, RenderError> {
        let mut out = Vec::new();
        if let Some((label, axis)) = self.left {
            let widest = chart.side_label_extent(axis, true, false)?.0;
            let past = beyond_labels(chart, axis, widest)?;
            let (across, along) = chart.unit_label_box(&label);
            let x = if bands.sides.labels_right {
                plot.x + plot.w + past
            } else {
                plot.x - past - across
            };
            let auto = Rect::new(x, plot.y, across, along);
            let at = resolve_layout(label.layout.as_ref(), w, h, auto);
            out.push((label, at));
        }
        if let Some((label, axis)) = self.bottom {
            let widest = chart.side_label_extent(axis, true, true)?.0;
            let text = axis_text(chart, Some(axis))?;
            let past = foot_band(&text, text.value_band_along(widest)) + LABEL_TITLE_GAP;
            let (along, across) = chart.unit_label_box(&label);
            let auto = Rect::new(
                plot.x + plot.w - along,
                plot.y + plot.h + past,
                along,
                across,
            );
            let at = resolve_layout(label.layout.as_ref(), w, h, auto);
            out.push((label, at));
        }
        Ok(out)
    }
}

/// How far from the plot the box of the label of `axis`, a value axis up the side whose widest label is
/// `widest` px, starts.
fn beyond_labels(
    chart: &Chart<'_, '_>,
    axis: &ChartAxis<'_>,
    widest: f64,
) -> Result<f64, RenderError> {
    let text = axis_text(chart, Some(axis))?;
    Ok(side_band(&text, text.value_room_beside(widest).0) + LABEL_TITLE_GAP)
}

/// The label of the display unit of a radar chart's value axis.
///
/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `radars`: it stands level beside
/// the top of the web, whatever turn it states, as far before it as it would stand before the axis of a
/// column chart whose labels are as wide, and the web is the largest in the room it leaves on its right.
/// At 10 to 28 pt, named by PowerPoint and typed.
pub(super) struct UnitBesideWeb<'a>(Labelled<'a>);

/// The label of the display unit of `chart`, a radar chart, where its value axis draws labels.
pub(super) fn unit_beside_web<'a>(
    chart: &'a Chart<'_, '_>,
) -> Result<Option<UnitBesideWeb<'a>>, RenderError> {
    let Some(axis) = chart.value_axis.as_ref().filter(|a| labels_drawn(Some(a))) else {
        return Ok(None);
    };
    let label = unit_label(chart, axis, false)?;
    Ok(label.map(|label| UnitBesideWeb((UnitLabel { turn: 0.0, ..label }, axis))))
}

impl UnitBesideWeb<'_> {
    /// The room it takes at the left of the web, px.
    pub(super) fn room(&self, chart: &Chart<'_, '_>) -> f64 {
        chart.unit_label_box(&self.0.0).0 + LABEL_TITLE_GAP
    }

    /// The label and its box in a frame `w` by `h` px beside `plot`, the square of the web, which stands in
    /// a box twice `half` px on its shorter side.
    pub(super) fn placed(
        self,
        chart: &Chart<'_, '_>,
        (w, h): (f64, f64),
        plot: Rect,
        half: f64,
    ) -> Result<(UnitLabel, Rect), RenderError> {
        let (label, axis) = self.0;
        let (across, up) = chart.unit_label_box(&label);
        let past = beyond_labels(chart, axis, widest_value_label(chart, half)?)?;
        let auto = Rect::new(plot.x - past - across, plot.y, across, up);
        let at = resolve_layout(label.layout.as_ref(), w, h, auto);
        Ok((label, at))
    }
}
