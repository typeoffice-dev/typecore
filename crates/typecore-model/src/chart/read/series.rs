//! One series read: its caches, its colour and what it carries.

use typecore_color::ResolvedColor;

use crate::chart::data::{ChartType, ShapeLook};
use crate::chart::series::ChartSeries;
use crate::resolve::{ColorError, Fill, Palette};

use super::cache::{
    axis_num_data, cell_formats, not_available, num_data, numbers, series_name, texts_by_point,
};
use super::group::{Group, Series};
use super::parts::{data_labels, data_points, error_bars, inverted, marker, shape, trendline};
use super::tokens::{flag, picture_options, radar_style, unsigned};

/// The most `c:errBars` a series holds, one for each direction (`dml-chart.xsd`): all of them are
/// drawn at each of its points.
const MOST_ERROR_BARS: usize = 2;

/// `raw` of the sub-chart `group` read, `automatic` the colour its place takes where its
/// `c:spPr` states no solid fill.
pub(super) fn series<'a>(
    raw: &Series<'a>,
    group: &Group<'a>,
    automatic: ResolvedColor,
    palette: &Palette,
) -> Result<ChartSeries<'a>, ColorError> {
    let kind = group.kind;
    let radar = radar_style(group.radar_style.and_then(|r| r.val.as_ref()));
    let fills = !kind.draws_lines(group.three_d, radar);
    let xy = matches!(kind, ChartType::Scatter | ChartType::Bubble);
    let value_source = if xy { raw.y_val } else { raw.val };
    let values = num_data(value_source);
    let sizes = matches!(kind, ChartType::Bubble).then(|| num_data(raw.bubble_size));
    let look = ShapeLook::of(raw.sp_pr);
    // Any stated fill is the series' own, not only a solid one.
    let color_stated = fills && look.states_fill();
    let color = match look.fill {
        Some(Fill::Solid(f)) if fills && f.choice.is_some() => palette.solid(f, None)?,
        // A series filling with `a:noFill` paints its bars, slices, areas and bubbles with
        // nothing and only its border shows (`chart-look.pptx` slides 24 and 25).
        Some(Fill::None) if fills => ResolvedColor::new(automatic.rgb, 0.0),
        _ => automatic,
    };
    let points = numbers(values);
    let label_range = raw
        .label_range
        .map(|r| texts_by_point(r.dlbl_range_cache.as_deref(), points.len()));
    let across = xy.then(|| axis_num_data(raw.x_val));
    let mut lacking = not_available(values);
    if let Some(across) = across {
        lacking.extend(not_available(across));
        lacking.sort_unstable();
        lacking.dedup();
    }
    let blanks = points.iter().enumerate().filter(|(_, v)| v.is_nan());
    Ok(ChartSeries {
        name: raw.tx.and_then(series_name),
        blanks: blanks.map(|(i, _)| i).collect(),
        values: points,
        not_available: lacking,
        x_values: across.map(numbers),
        across: if xy { raw.x_val } else { raw.cat },
        bubble_sizes: sizes.map(numbers),
        color,
        color_stated,
        automatic,
        index: unsigned(raw.idx),
        data_labels: raw.d_lbls.map(data_labels),
        trendlines: raw.trendline.iter().map(trendline).collect(),
        sub_chart_type: None,
        axis_group: None,
        smooth: flag(raw.smooth),
        data_points: data_points(raw.d_pt, fills, palette)?,
        explosion: unsigned(raw.explosion).map(f64::from),
        marker: raw.marker.map(marker),
        error_bars: raw
            .err_bars
            .iter()
            .take(MOST_ERROR_BARS)
            .map(|e| error_bars(e))
            .collect(),
        invert_if_negative: flag(raw.invert_if_negative),
        inverted: inverted(raw.inverted, palette)?,
        bubble_3d: flag(raw.bubble_3d),
        bar_shape: shape(raw.shape),
        picture_options: raw.picture_options.map(picture_options),
        look,
        value_formats: cell_formats(values),
        x_formats: across.map(cell_formats).unwrap_or_default(),
        size_formats: sizes.map(cell_formats).unwrap_or_default(),
        order: unsigned(raw.order),
        label_range,
    })
}
