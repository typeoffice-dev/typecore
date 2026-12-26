//! The labels of the slices of a pie, a 3D pie and a doughnut's ring, laid out together.

use typecore_draw::Item;
use typecore_model::chart::ChartSeries;

use crate::chart::common::colors::pie_slice_color;
use crate::chart::common::drawn_label::LaidLabel;
use crate::chart::common::labels::{
    PointFacts, PointLabel, resolve_point_label, resolve_series_data_labels,
};
use crate::chart::context::Chart;
use crate::chart::label_place::{Host, LabelBox, spread};
use crate::chart::scale::Rect;
use crate::error::RenderError;

/// A slice that may have a label.
pub(crate) struct Slice {
    /// Its point's place in the series, and its value.
    pub index: usize,
    pub value: f64,
    pub host: Host,
}

/// The boxes of the chart's title and legend, which a label taken from its slice keeps clear of.
pub(crate) type Taken = [Option<Rect>; 2];

/// The labels of `slices` of `series`, whose values come to `total`, each with its point's place.
///
/// Labels that find no room inside their slices are kept from lying over one another ([`spread`]) where
/// every slice has a label. On 32 pies whose large slice had its label deleted PowerPoint 16.114 for Mac
/// drew 33 pairs over one another, and none where that label was there
/// (`testing/powerpoint-probes/chart-3d`, `outside`, `crowded`).
pub(crate) fn slice_labels<'e>(
    chart: &Chart<'_, 'e>,
    series: &ChartSeries<'e>,
    (slices, total): (Vec<Slice>, f64),
    taken: Taken,
    frame: (f64, f64),
) -> Result<Vec<(usize, Vec<Item>)>, RenderError> {
    let settings = resolve_series_data_labels(chart, series);
    let labels: Vec<Option<(PointLabel<'_>, String)>> = slices
        .iter()
        .map(|slice| {
            let label = resolve_point_label(settings.as_ref(), series, slice.index as u32)?;
            let text = label.text(&PointFacts {
                value: slice.value,
                category: chart.categories.get(slice.index).map(String::as_str),
                series_name: series.name.as_deref(),
                percent: Some(slice.value / total),
                bubble_size: None,
                x: None,
            })?;
            Some((label, text))
        })
        .collect();
    let mut laid = Vec::new();
    for (slice, label) in slices.into_iter().zip(&labels) {
        let Some((label, text)) = label else {
            continue;
        };
        let mark = (slice.host, pie_slice_color(slice.index, chart));
        laid.push((slice.index, LaidLabel::of(chart, label, text, mark, frame)?));
    }
    if laid.len() == labels.len() {
        keep_apart(&mut laid, taken, frame);
    }
    laid.iter()
        .map(|(index, label)| Ok((*index, label.draw(chart)?)))
        .collect()
}

/// Takes labels outside their slices to the end of a leader line where they would lie over others.
fn keep_apart(laid: &mut [(usize, LaidLabel<'_, '_>)], taken: Taken, frame: (f64, f64)) {
    let mut outside = Vec::new();
    let mut free = Vec::new();
    let mut boxes: Vec<LabelBox> = taken
        .into_iter()
        .flatten()
        .map(|rect| LabelBox {
            middle: (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0),
            half: (rect.w / 2.0, rect.h / 2.0),
        })
        .collect();
    for (place, (_, label)) in laid.iter().enumerate() {
        let at = label.slice_box();
        match label.outside() {
            Some(stands) => {
                outside.push(place);
                free.push((stands, at));
            }
            None => boxes.push(at),
        }
    }
    for (place, to) in outside.into_iter().zip(spread(&free, &boxes, frame)) {
        if let Some((middle, line)) = to {
            laid[place].1.take(middle, line);
        }
    }
}

#[cfg(test)]
mod tests;
