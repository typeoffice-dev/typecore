//! The display-unit labels of a chart's value axes: the room they take beyond their axes' labels,
//! and where they stand.

use typecore_model::chart::ChartAxis;

use super::axes::{is_factor, labels_drawn};
use super::bands::Bands;
use crate::chart::common::axis::axis_text;
use crate::chart::common::breaks::NameLine;
use crate::chart::common::line::{TextLine, face_lines};
use crate::chart::common::pt_px;
use crate::chart::context::Chart;
use crate::chart::layout_metrics::{
    TITLE_PAD_X, TITLE_PAD_Y, UNIT_LABEL_BELOW_GAP, UNIT_LABEL_BELOW_ROOM, UNIT_LABEL_END,
    UNIT_LABEL_GAP, UNIT_LABEL_ROOM, UNIT_LABEL_TOP,
};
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

    /// Gives the labels their rooms in `bands`.
    pub(super) fn take(&self, chart: &Chart<'_, '_>, bands: &mut Bands) {
        if let Some((label, _)) = &self.left {
            bands.left_labels += chart.unit_label_extent(label).0 + UNIT_LABEL_ROOM;
        }
        if let Some((label, _)) = &self.bottom {
            bands.bottom_labels += chart.unit_label_extent(label).1 + UNIT_LABEL_BELOW_ROOM;
        }
    }

    /// The labels and their boxes beside `plot`, in a frame `w` by `h` px.
    pub(super) fn placed(
        self,
        chart: &Chart<'_, '_>,
        (w, h): (f64, f64),
        outer: Rect,
        plot: Rect,
        bands: &Bands,
    ) -> Result<Vec<(UnitLabel, Rect)>, RenderError> {
        let mut out = Vec::new();
        if let Some((label, axis)) = self.left {
            let (lw, _) = chart.side_label_extent(axis, true, outer.h, false)?;
            let offset = axis_text(chart, Some(axis))?.side_offset();
            let (across, along) = chart.unit_label_extent(&label);
            let far = bands.sides.vertical_right || bands.left_labels_high;
            let auto = Rect::new(
                if far {
                    plot.x + plot.w + offset + lw + UNIT_LABEL_GAP
                } else {
                    plot.x - offset - lw - UNIT_LABEL_GAP - across
                },
                plot.y + UNIT_LABEL_TOP,
                across,
                along,
            );
            let at = moved(&label, w, h, auto);
            out.push((label, at));
        }
        if let Some((label, axis)) = self.bottom {
            let text = axis_text(chart, Some(axis))?;
            let descent = chart.body_line_height(axis.text_properties)
                - chart.body_ascent(axis.text_properties);
            let (across, along) = chart.unit_label_extent(&label);
            let auto = Rect::new(
                plot.x + plot.w - UNIT_LABEL_END - across,
                text.below(plot.y + plot.h) + descent + UNIT_LABEL_BELOW_GAP,
                across,
                along,
            );
            let at = moved(&label, w, h, auto);
            out.push((label, at));
        }
        Ok(out)
    }
}

/// The label of the display unit of a radar chart's value axis.
///
/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `radars`: it stands level beside
/// the top of the web, whatever turn it states, as far before it as it would stand before the axis of a
/// column chart whose labels are as wide, and the web is the largest in the room it leaves on its right.
/// At 10 to 28 pt, named by PowerPoint and typed.
pub(super) struct UnitBesideWeb<'a>(Labelled<'a>);

/// What the label of a radar chart's display unit takes of the room beyond its width, how far it ends
/// before the labels of an axis beside the web, and how far under the top of the web its line starts, pt.
const BESIDE_WEB_ROOM_PT: f64 = 12.0;
const BESIDE_WEB_GAP_PT: f64 = 4.5;
const BESIDE_WEB_TOP_PT: f64 = 1.5;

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
        chart.unit_label_extent(&self.0.0).0 + pt_px(BESIDE_WEB_ROOM_PT)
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
        let (across, along) = chart.unit_label_extent(&label);
        let offset = axis_text(chart, Some(axis))?.side_offset();
        let beside = offset + widest_value_label(chart, half)? + pt_px(BESIDE_WEB_GAP_PT);
        let line = TextLine {
            size: label.size(),
            metrics: chart.look_metrics(&label.look),
        };
        let words = [NameLine::from(label.text.clone())];
        let under = face_lines(chart, (&label.look, line.metrics), &words)
            .and_then(|faces| line.on_whole_points(&faces).first().copied())
            .unwrap_or_else(|| line.ascent());
        let auto = Rect::new(
            plot.x - beside - across,
            plot.y + pt_px(BESIDE_WEB_TOP_PT) + under - chart.look_ascent(&label.look),
            across,
            along,
        );
        let at = moved(&label, w, h, auto);
        Ok((label, at))
    }
}

/// Where a unit label's box stands once its own `c:layout` moves it: an `edge` position is
/// the box's corner, and the text keeps a title's padding inside it (measured on
/// `chart-layout.pptx` slide 1, a label at `x` 0.3, `y` 0.05 whose text began 3 pt right of
/// 0.3 of the frame).
fn moved(label: &UnitLabel, w: f64, h: f64, auto: Rect) -> Rect {
    let Some(layout) = label.layout.as_ref() else {
        return auto;
    };
    let mut placed = resolve_layout(Some(layout), w, h, auto);
    if layout.x.is_some() && !is_factor(layout.x_mode) {
        placed.x += TITLE_PAD_X;
    }
    if layout.y.is_some() && !is_factor(layout.y_mode) {
        placed.y += TITLE_PAD_Y;
    }
    placed
}
