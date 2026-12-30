//! The data labels of a box and whisker chart.
//!
//! PowerPoint 16.114 labels each box with its statistics (the whiskers' ends, the quartiles,
//! the median and the mean) and each outlier, 7.92 pt in the label grey whatever the
//! position, in the box `cx:spPr` states (`chartex-drawing`, `labels` slides 22 to 27).
//! A label stands against the mark of its statistic with its edge on the mark's edge: an
//! unstated position, `r`, puts its left on the mark's right and centres it on the mark;
//! `l` puts its right on the mark's left and centres it; `t` centres it above the mark
//! with its bottom on the mark's top, `b` below with its top on the mark's bottom, and
//! `ctr` centres it on the mark. An outlier has no label at `ctr`.

use typecore_draw::Item;
use typecore_model::chartex::{ChartExSeries, DataLabelPosition};

use super::axes::UnitScale;
use super::columns::{label_code, shown_labels};
use super::look::{LABEL_PT, Look, PX_PER_PT, line_height};
use crate::error::RenderError;

/// The mean's X is drawn 4 px either side of its point, and a label stands 3.2 pt from
/// the point beside it and 3.0 pt above or below it (`chartex-drawing`, `labels` slides 22
/// to 27).
pub(super) const MEAN_HALF: f64 = 4.0;
pub(super) const MEAN_REACH: (f64, f64) = (3.2 * PX_PER_PT, MEAN_HALF);

/// What a mark is, which decides whether its label is drawn at every position.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MarkKind {
    /// A whisker's end, a quartile, the median or the mean.
    Statistic,
    /// A point's dot: an outlier, or an inner point where the series shows them.
    Dot,
}

/// A mark a label stands against: the value it shows, the mark's centre and the distance
/// from the centre to the mark's edge across and up, px.
#[derive(Clone, Copy)]
pub(super) struct Mark {
    pub value: f64,
    pub at: (f64, f64),
    pub reach: (f64, f64),
    pub kind: MarkKind,
}

impl Mark {
    /// A line across the box at `value`: a whisker's cap, a quartile or the median, as wide
    /// as `width`.
    pub fn line(value: f64, at: (f64, f64), width: f64) -> Self {
        Self {
            value,
            at,
            reach: (width / 2.0, 0.0),
            kind: MarkKind::Statistic,
        }
    }
}

impl Look<'_, '_, '_> {
    /// The labels of `series` against `marks`, in the series' own look, nothing where it
    /// shows no values.
    pub(super) fn box_labels(
        &self,
        series: &ChartExSeries<'_>,
        marks: &[Mark],
        scale: UnitScale,
    ) -> Result<Vec<Item>, RenderError> {
        let Some(labels) = shown_labels(series) else {
            return Ok(Vec::new());
        };
        let look = self.text_look(labels.format.text_properties, LABEL_PT, self.label_color())?;
        let height = line_height(look.size_pt * PX_PER_PT);
        let centred = matches!(labels.format.position, Some(DataLabelPosition::Ctr));
        let mut out = Vec::new();
        for mark in marks {
            if centred && mark.kind == MarkKind::Dot {
                continue;
            }
            if self.env.words_spent() {
                break;
            }
            let code = label_code(labels, None, series.points.format_code.as_deref());
            let text = scale.text(&self.env.numbers, mark.value, code);
            if text.is_empty() {
                continue;
            }
            let width = self.width(&look, &text);
            let (x, y) = mark.at;
            let (reach_x, reach_y) = mark.reach;
            let middle = y - height / 2.0;
            let (left, top) = match labels.format.position {
                Some(DataLabelPosition::T) => (x - width / 2.0, y - reach_y - height),
                Some(DataLabelPosition::B) => (x - width / 2.0, y + reach_y),
                Some(DataLabelPosition::L) => (x - reach_x - width, middle),
                Some(DataLabelPosition::Ctr) => (x - width / 2.0, middle),
                _ => (x + reach_x, middle),
            };
            out.extend(self.data_label(
                &labels.format.look,
                &look,
                &text,
                (left, top, width, height),
            )?);
        }
        Ok(out)
    }
}
