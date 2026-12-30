//! A chart in its frame: the chart space's fill and border, the plot area, the plot of the
//! chart's type, the title, the legend, the data table, the axis titles and the
//! display-unit labels, in the order PowerPoint layers them.

use typecore_draw::Item;
use typecore_model::chart::{
    BarDirection, ChartAxis, ChartData, ChartType, ShapeLook, TickLabelPosition, TickMark,
};
use typecore_text::drawn::label::Anchor;

use crate::chart::cartesian::area::area_chart;
use crate::chart::cartesian::bar::bar_chart;
use crate::chart::cartesian::bubble::bubble_chart;
use crate::chart::cartesian::line::line_chart;
use crate::chart::cartesian::scatter::scatter_chart;
use crate::chart::combo::{combo_chart, second_bars_lie};
use crate::chart::common::legend::legend;
use crate::chart::context::Chart;
use crate::chart::layout::titles::title_text_anchor;
use crate::chart::layout::{ChartLayout, chart_layout};
use crate::chart::paint::{Outline, line_or};
use crate::chart::radial::of_pie::of_pie_chart;
use crate::chart::radial::pie::{doughnut_chart, pie_chart};
use crate::chart::radial::radar::radar_chart;
use crate::chart::scale::{Rect, resolve_layout};
use crate::chart::solid;
use crate::chart::table::{data_table, table_room};
use crate::error::RenderError;
use crate::spec::{FillSpec, OutlineSpec};

/// The radius of a chart space's rounded corners: 10 pt, fixed.
///
/// Measured in PowerPoint 16.113 for Mac on `chart-layout.pptx` slide 2 (a 300 x 510 pt
/// frame with a 1 pt outline): `c:roundedCorners` left out and stated `1` both drew the
/// frame with 127000 EMU corner arcs, and stated `0` drew square corners.
const ROUNDED_CORNER: f64 = 40.0 / 3.0;

/// The corner radius of the chart space's frame. `c:roundedCorners` is a `CT_Boolean`, so
/// leaving it out rounds the corners as stating it does.
fn space_corner(chart: &ChartData<'_>) -> f64 {
    if chart.rounded_corners == Some(false) {
        0.0
    } else {
        ROUNDED_CORNER
    }
}

/// `chart` as the plot draws it where a data table holds the category axis's labels and
/// levels, which it does not of a date axis: the axis keeps its line and loses its tick marks, its labels and its
/// outer levels.
fn without_axis_labels<'e>(chart: &ChartData<'e>) -> ChartData<'e> {
    let mut plot = chart.clone();
    plot.data_table = None;
    plot.category_levels = Vec::new();
    for axis in [
        plot.category_axis.as_mut(),
        plot.secondary_category_axis.as_mut(),
    ]
    .into_iter()
    .flatten()
    {
        axis.tick_label_position = Some(TickLabelPosition::None);
        axis.major_tick_mark = Some(TickMark::None);
        axis.minor_tick_mark = Some(TickMark::None);
    }
    plot
}

/// The plot of `chart`'s type in `plot` of a frame `frame` px laid out as `layout`.
fn plot_items(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
    frame: (f64, f64),
    layout: &ChartLayout,
) -> Result<Vec<Item>, RenderError> {
    if chart.is_combo {
        return combo_chart(chart, plot, frame, layout.second_axis);
    }
    let taken = [layout.title, layout.legend.as_ref().map(|laid| laid.area)];
    if chart.three_d {
        match chart.chart_type {
            ChartType::Bar => return solid::bar_chart(chart, plot, frame),
            ChartType::Line => {
                return solid::line_or_area_chart(chart, plot, frame, solid::Kind::Line);
            }
            ChartType::Area => {
                return solid::line_or_area_chart(chart, plot, frame, solid::Kind::Area);
            }
            ChartType::Pie => return solid::pie_chart(chart, plot, frame, taken),
            ChartType::Surface => {}
            _ => chart.env.note(solid::FLAT_3D),
        }
    }
    match chart.chart_type {
        ChartType::Bar => bar_chart(chart, plot, frame),
        ChartType::Line | ChartType::Stock => line_chart(chart, plot, frame),
        ChartType::Pie => pie_chart(chart, plot, frame, taken),
        ChartType::Doughnut => doughnut_chart(chart, plot, frame),
        ChartType::Area => area_chart(chart, plot, frame),
        ChartType::Scatter => scatter_chart(chart, plot, frame),
        ChartType::Bubble => bubble_chart(chart, plot, frame, layout.room),
        ChartType::Radar => radar_chart(chart, plot, frame, layout.web_half),
        ChartType::Surface => solid::surface_chart(chart, plot),
        ChartType::OfPie => of_pie_chart(chart, plot),
    }
}

/// One axis title in its box, turned by what its body states, else by `side_turn`: `0`
/// for an axis along the bottom and `-90` for one up the left, as PowerPoint draws an
/// unstated turn. Its text is centred in the box, whose padding [`title_text_anchor`]
/// reads.
fn axis_title(
    chart: &Chart<'_, '_>,
    axis: &ChartAxis<'_>,
    (w, h): (f64, f64),
    title_box: Rect,
    side_turn: f64,
) -> Result<Vec<Item>, RenderError> {
    let Some(title) = axis.title.as_ref() else {
        return Ok(Vec::new());
    };
    let (turn, text) = chart.axis_title_turned(axis, title, (w, h), side_turn)?;
    let anchor = title_text_anchor(title_box, chart.title_ascent(&text), turn);
    let placed = resolve_layout(axis.title_layout.as_ref(), w, h, anchor);
    let turned = (turn.abs() >= f64::EPSILON).then_some((turn, placed.x, placed.y));
    let mut out = text_box(chart, &axis.title_look, moved(title_box, anchor, placed))?;
    out.extend(chart.text(&text, (placed.x, placed.y), Anchor::Middle, turned)?);
    Ok(out)
}

/// Whether `chart` draws gridlines across its plot, which the border of the plot area stands over.
fn has_gridlines(chart: &Chart<'_, '_>) -> bool {
    let across = matches!(
        chart.chart_type,
        ChartType::Bar
            | ChartType::Line
            | ChartType::Stock
            | ChartType::Area
            | ChartType::Scatter
            | ChartType::Bubble
    );
    let drawn = !chart.series.is_empty() && chart.slots() > 0;
    drawn && (across || chart.is_combo) && !chart.three_d
}

/// Whether `chart` stands on axes: a pie, a ring and a pie of a pie have none.
fn has_axes(chart: &Chart<'_, '_>) -> bool {
    let round = matches!(
        chart.chart_type,
        ChartType::Pie | ChartType::Doughnut | ChartType::OfPie
    );
    !round || chart.is_combo
}

/// `rect` moved as far as a manual layout moved `from` to `to`.
fn moved(rect: Rect, from: Rect, to: Rect) -> Rect {
    Rect::new(
        rect.x + to.x - from.x,
        rect.y + to.y - from.y,
        rect.w,
        rect.h,
    )
}

/// The fill and border a text part's `c:spPr` states, around its box: PowerPoint 16.114 for
/// Mac filled and outlined the boxes of a chart title, an axis title, the legend, the
/// display units label and a trendline label (`testing/powerpoint-probes/not-drawn`,
/// `boxes`). Nothing where the part states neither.
pub(crate) fn text_box(
    chart: &Chart<'_, '_>,
    look: &ShapeLook<'_>,
    rect: Rect,
) -> Result<Vec<Item>, RenderError> {
    if look.fill.is_none() && look.line.is_none() {
        return Ok(Vec::new());
    }
    let (fill, outline) = chart.env.look(look)?;
    Ok(chart
        .env
        .stated_rect(fill.as_ref(), outline.as_ref(), rect, 0.0)?
        .into_iter()
        .collect())
}

/// Everything `chart` draws in its frame `w` by `h` px, in the frame's own coordinates: the fill of the
/// chart space, what the chart holds, cut at the frame, and the border of the chart space over it all.
///
/// PowerPoint 16.114 for Mac painted them in this order, the fill and the border uncut
/// (`testing/powerpoint-probes/chart-styles`, `lined` and `symbols`). A chart space stating no `c:spPr`
/// draws neither: measured in PowerPoint 16.113 for Mac on a chart with no `c:spPr` on its space, with
/// and without `c:style val="2"`, the PDF held no shape at the frame. What the space states wins; where
/// it states nothing the chart style's look draws its frame.
pub(crate) fn chart_items(chart: &Chart<'_, '_>, w: f64, h: f64) -> Result<Vec<Item>, RenderError> {
    let look = chart.env.style.look.as_ref();
    let (stated_fill, stated_border) = chart.env.look(&chart.space)?;
    let fill = stated_fill.or_else(|| look.map(|look| look.space_fill.clone()));
    let border = look.and_then(|look| look.space_outline.as_ref());
    let border = line_or(stated_border.as_ref(), border);
    let space = |fill: Option<&FillSpec>, border: Option<&OutlineSpec>| {
        let frame = Rect::new(0.0, 0.0, w, h);
        chart
            .env
            .rect_item(fill, border, frame, space_corner(chart))
    };
    let mut out = Vec::new();
    if fill.is_some() {
        out.extend(space(fill.as_ref(), None)?);
    }
    if !solid::unseen(chart) {
        let held = chart.along_dates(|chart| held_items(chart, (w, h)))?;
        out.extend(chart.within_frame(held, (w, h))?);
    }
    if border.is_some() {
        out.extend(space(None, border.as_ref())?);
    }
    Ok(out)
}

/// What `chart` draws between the fill and the border of its frame `w` by `h` px.
fn held_items(chart: &Chart<'_, '_>, (w, h): (f64, f64)) -> Result<Vec<Item>, RenderError> {
    let frame = (w, h);
    let mut out = Vec::new();
    let look = chart.env.style.look.as_ref();
    let layout = chart_layout(chart, w, h)?;
    let chart = &chart.with_scales(layout.scales);
    let (left_axis, bottom_axis) = if matches!(chart.bar_direction, Some(BarDirection::Bar)) {
        (chart.category_axis.as_ref(), chart.value_axis.as_ref())
    } else {
        (chart.value_axis.as_ref(), chart.category_axis.as_ref())
    };
    let plot = layout.plot;
    let plot_rect = (plot.x, plot.y, plot.w, plot.h);

    // A plot area that states no fill or border draws neither (measured in PowerPoint for
    // Mac 16.113: a yellow `c:plotArea/c:spPr` filled exactly the gridded rectangle, and
    // leaving it out drew nothing) but where the chart style fills the plot of a chart with axes, in a
    // solid chart its floor and its walls (`testing/powerpoint-probes/chart-styles`, `told-2` to `told-6`).
    let (plot_fill, plot_outline) = chart.env.look(&chart.plot_area)?;
    let styled = look.filter(|_| has_axes(chart) && !chart.three_d);
    let plot_fill = plot_fill.or_else(|| styled.map(|look| look.plot_area_fill.clone()));
    let area = |fill: Option<&FillSpec>, border: Option<&Outline>| {
        chart.env.stated_rect(fill, border, layout.area, 0.0)
    };
    let gridded = plot.w > 0.0 && plot.h > 0.0 && has_gridlines(chart);
    let plot_border = if gridded {
        out.extend(area(plot_fill.as_ref(), None)?);
        area(None, plot_outline.as_ref())?
    } else {
        out.extend(area(plot_fill.as_ref(), plot_outline.as_ref())?);
        None
    };

    // `c:dTable` holds the category labels and the levels of the axis, which the plot then
    // leaves undrawn; a date axis keeps its own over the table.
    let in_table = table_room(chart)?.is_some();
    let holds_labels = in_table && chart.dates.is_none();
    let table_free = holds_labels.then(|| without_axis_labels(chart));
    let table_free_view = table_free.as_ref().map(|data| chart.with_data(data));
    let plot_chart = table_free_view
        .as_ref()
        .unwrap_or(chart)
        .with_names(layout.names.as_ref())
        .with_plot_border(plot_border.as_ref())
        .with_pairs(layout.second_names.as_ref(), layout.outsides);
    if plot.w > 0.0 && plot.h > 0.0 {
        out.extend(plot_items(&plot_chart, plot_rect, frame, &layout)?);
    }

    // Over the plot, where one that takes no room of its own stands
    // (`testing/powerpoint-probes/chart-drawing`).
    if let Some(title) = chart.shown_title() {
        let text = chart.chart_title_text(&title, w)?;
        // Seated in its box as an axis title is, and lower by what East Asian text adds.
        let title_box = layout.title.unwrap_or(Rect::new(0.0, 0.0, w, 0.0));
        let mut anchor = title_text_anchor(title_box, chart.title_ascent(&text), 0.0);
        anchor.y += chart.baseline_extra(&text);
        let placed = resolve_layout(chart.title_layout.as_ref(), w, h, anchor);
        out.extend(text_box(
            chart,
            &chart.title_look,
            moved(title_box, anchor, placed),
        )?);
        out.extend(chart.text(&text, (placed.x, placed.y), Anchor::Middle, None)?);
    }

    if let (Some(stated), Some(laid)) = (&chart.legend, &layout.legend)
        && !chart.series.is_empty()
    {
        out.extend(legend(chart, stated, laid)?);
    }

    if plot.w > 0.0 && plot.h > 0.0 {
        if let (Some(table), true) = (&chart.data_table, in_table) {
            let top = plot.y + plot.h + layout.table_drop;
            out.extend(data_table(chart, table, (plot.x, plot.w), top)?);
        }
        // Each title sits by its own axis: a horizontal bar chart draws its category axis
        // up the left side and its value axis along the bottom.
        if let (Some(axis), Some(title_box)) = (bottom_axis, layout.bottom_title) {
            out.extend(axis_title(chart, axis, frame, title_box, 0.0)?);
        }
        if let (Some(axis), Some(title_box)) = (left_axis, layout.left_title) {
            out.extend(axis_title(chart, axis, frame, title_box, -90.0)?);
        }
        if let (Some(axis), Some(title_box)) = (chart.series_axis.as_ref(), layout.receding_title) {
            out.extend(axis_title(chart, axis, frame, title_box, 0.0)?);
        }
        for (label, line) in &layout.unit_labels {
            out.extend(chart.unit_label_items(label, *line)?);
        }
        let (value, category) = (
            chart.secondary_value_axis.as_ref(),
            chart.secondary_category_axis.as_ref(),
        );
        let (up, across) = if second_bars_lie(chart) {
            (category, value)
        } else {
            (value, category)
        };
        if let (Some(axis), Some(title_box)) = (up, layout.second_title) {
            out.extend(axis_title(chart, axis, frame, title_box, -90.0)?);
        }
        if let (Some(axis), Some(title_box)) = (across, layout.second_title_across) {
            out.extend(axis_title(chart, axis, frame, title_box, 0.0)?);
        }
    }
    Ok(out)
}
