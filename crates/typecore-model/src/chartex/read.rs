//! `cx:chartSpace` read into [`ChartExData`] (SlideGlance 1's chartex parser over the
//! typed schema).

use std::collections::BTreeMap;

use super::data::{
    AxisScaling, BinRule, Binning, ChartExAxis, ChartExAxisTitle, ChartExData, ChartExDataLabels,
    ChartExLegend, ChartExOffset, ChartExSeries, ChartExTheme, ChartExTitle, ChartExUnitsLabel,
    DoubleOrAuto, ElementVisibility, LabelFormat, LabelVisibility, SeriesLayout,
    SeriesLayoutProperties, SidePosition, TickMarksType,
};
use super::points::series_points;
use crate::chart::{ShapeLook, scheme_rgb};
use crate::resolve::{ColorError, Palette, Theme};
use crate::schema::{a, cx};
use slideglance_ooxml::value::XsdDouble;

const ACCENTS: [&str; 6] = [
    "accent1", "accent2", "accent3", "accent4", "accent5", "accent6",
];

/// The palette an extended chart part's colours resolve in: the theme and colour map of
/// the slide that shows it (`theme`), the chart space's `cx:clrMapOvr` in place of the map
/// where it states one. PowerPoint 16.114 for Mac drew a column series and a waterfall's
/// automatic `accent1`, `accent2` and `accent3` in the theme's `accent3`, `accent4` and
/// `accent5` under an override mapping them so (`testing/powerpoint-probes/chartex-drawing`,
/// `colours`).
pub fn palette(theme: &Theme<'_>, space: &cx::ChartSpace) -> Result<Palette, ColorError> {
    let palette = theme.palette()?;
    match space.clr_map_ovr.as_deref() {
        Some(map) => palette.with_map(map),
        None => Ok(palette),
    }
}

/// The extended chart `space` states, read with the chart's [`palette`]; `None` for a chart
/// space with no `cx:chart`.
pub fn read<'a>(
    theme: &Theme<'a>,
    space: &'a cx::ChartSpace,
) -> Result<Option<ChartExData<'a>>, ColorError> {
    let Some(chart) = space.chart.as_deref() else {
        return Ok(None);
    };
    let palette = palette(theme, space)?;
    let accents = ACCENTS
        .iter()
        .map(|name| scheme_rgb(&palette, name))
        .collect::<Result<Vec<_>, _>>()?;
    let fonts = theme.fonts.and_then(|s| s.minor_font.as_deref());
    let theme = ChartExTheme {
        accents,
        text: scheme_rgb(&palette, "tx1")?,
        background: scheme_rgb(&palette, "bg1")?,
        minor_font: fonts
            .and_then(|f| f.latin.as_deref())
            .and_then(|l| l.typeface.clone())
            .filter(|face| !face.is_empty()),
        minor_font_ea: fonts
            .and_then(|f| f.ea.as_deref())
            .and_then(|e| e.typeface.clone())
            .filter(|face| !face.is_empty()),
    };
    let data = space.chart_data.as_deref().map_or(&[][..], |d| &d.data[..]);
    let overrides = space
        .fmt_ovrs
        .as_deref()
        .map_or(&[][..], |o| &o.fmt_ovr[..]);
    let plot = chart.plot_area.as_deref();
    let region = plot.and_then(|p| p.plot_area_region.as_deref());
    let series = region
        .map_or(&[][..], |r| &r.series[..])
        .iter()
        .enumerate()
        .map(|(i, s)| read_series(s, i, data, overrides))
        .collect();
    let axes = plot
        .map_or(&[][..], |p| &p.axis[..])
        .iter()
        .map(read_axis)
        .collect();
    Ok(Some(ChartExData {
        title: chart.title.as_deref().map(|t| ChartExTitle {
            text: t.tx.as_deref().map(text_of).unwrap_or_default(),
            text_properties: t.tx_pr.as_deref(),
            offset: offset(t.offset.as_deref()),
            position: t.pos.clone(),
            overlay: t.overlay == Some(true),
            align: t.align.clone(),
            look: ShapeLook::of(t.sp_pr.as_deref()),
        }),
        legend: chart.legend.as_deref().map(|l| ChartExLegend {
            text_properties: l.tx_pr.as_deref(),
            offset: offset(l.offset.as_deref()),
            position: l.pos.clone().unwrap_or(SidePosition::R),
            overlay: l.overlay == Some(true),
            align: l.align.clone(),
            look: ShapeLook::of(l.sp_pr.as_deref()),
        }),
        series,
        axes,
        space: ShapeLook::of(space.sp_pr.as_deref()),
        plot_surface: ShapeLook::of(
            region
                .and_then(|r| r.plot_surface.as_deref())
                .and_then(|s| s.sp_pr.as_deref()),
        ),
        text_properties: space.tx_pr.as_deref(),
        theme,
    }))
}

/// The text a `cx:tx` holds: a cell's cached value, or a typed body's runs with its
/// paragraphs joined by a space.
fn text_of(text: &cx::Text) -> String {
    match text.choice.as_ref() {
        Some(cx::TextChoiceChoice::TxData(d)) => d.v.first().cloned().unwrap_or_default(),
        Some(cx::TextChoiceChoice::Rich(body)) => body_text(body),
        None => String::new(),
    }
}

/// The runs' and fields' text of each paragraph of `body`, the paragraphs joined by a
/// space.
fn body_text(body: &a::TextBody) -> String {
    body.p
        .iter()
        .map(|p| {
            p.choice
                .iter()
                .filter_map(|c| match c {
                    a::TextParagraphChoiceChoice::R(r) => r.t.as_deref(),
                    a::TextParagraphChoiceChoice::Fld(f) => f.t.as_deref(),
                    _ => None,
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn offset(o: Option<&cx::Offset>) -> ChartExOffset {
    let finite = |v: Option<XsdDouble>| v.map(f64::from).filter(|v| v.is_finite()).unwrap_or(0.0);
    o.map_or(ChartExOffset::default(), |o| ChartExOffset {
        left: finite(o.left),
        top: finite(o.top),
    })
}

/// A point index, where it is a non-negative number.
fn index(idx: Option<i64>) -> Option<usize> {
    idx.and_then(|i| usize::try_from(i).ok())
}

/// `ST_DoubleOrAutomatic`; text that is neither `auto` nor a number reads as unstated.
fn double_or_auto(value: Option<&str>) -> Option<DoubleOrAuto> {
    let value = value?.trim();
    if value == "auto" {
        return Some(DoubleOrAuto::Auto);
    }
    value.parse::<f64>().ok().map(DoubleOrAuto::Value)
}

/// The series `s`, the `position`th of its region, reading `data`, formatted with the
/// chart space's `overrides` where it states no fill or line of its own.
fn read_series<'a>(
    s: &'a cx::Series,
    position: usize,
    data: &'a [cx::Data],
    overrides: &'a [cx::FormatOverride],
) -> ChartExSeries<'a> {
    let format_index = s.format_idx.and_then(|i| u32::try_from(i).ok());
    let id = s.data_id.as_deref().and_then(|d| d.val);
    let source = id.and_then(|id| data.iter().find(|d| d.id == Some(id)));
    let mut point_looks = BTreeMap::new();
    for point in &s.data_pt {
        if let Some(i) = index(point.idx) {
            point_looks
                .entry(i)
                .or_insert_with(|| point.sp_pr.as_deref().map(ShapeLook::from));
        }
    }
    ChartExSeries {
        layout: s.layout_id.clone().unwrap_or(SeriesLayout::ClusteredColumn),
        hidden: s.hidden == Some(true),
        owner_index: s.owner_idx.and_then(|i| u32::try_from(i).ok()),
        format_index,
        name: s.tx.as_deref().map(text_of).unwrap_or_default(),
        look: formatted(
            ShapeLook::of(s.sp_pr.as_deref()),
            format_index.map_or(i64::try_from(position).ok(), |i| Some(i64::from(i))),
            overrides,
        ),
        point_looks,
        data_labels: s.data_labels.as_deref().map(data_labels),
        layout_properties: s
            .layout_pr
            .as_deref()
            .map(layout_properties)
            .unwrap_or_default(),
        points: series_points(source),
    }
}

/// `own`, each of its fill and line it states none of taken from the `cx:fmtOvr` of index
/// `index`. A series stating no `@formatIdx` takes its position in the region as its
/// index: PowerPoint 16.114 drew the only series of a chart filled as its chart space's
/// `cx:fmtOvr idx="0"` states with and without `formatIdx="0"`, and not with
/// `formatIdx="1"` (`testing/powerpoint-probes/chartex-drawing`, `colours`), and a fill the
/// series states over the override's: a red series stayed red under a blue `cx:fmtOvr`,
/// with `formatIdx="0"` and without (`testing/powerpoint-probes/unprobed-rows`, `chartex`
/// slides 1 and 2).
fn formatted<'a>(
    own: ShapeLook<'a>,
    index: Option<i64>,
    overrides: &'a [cx::FormatOverride],
) -> ShapeLook<'a> {
    let Some(ovr) = index.and_then(|i| overrides.iter().find(|o| o.idx == Some(i))) else {
        return own;
    };
    let ovr = ShapeLook::of(ovr.sp_pr.as_deref());
    ShapeLook {
        fill: own.fill.or(ovr.fill),
        line: own.line.or(ovr.line),
        effects: own.effects.or(ovr.effects),
    }
}

fn visibility(v: Option<&cx::DataLabelVisibilities>) -> Option<LabelVisibility> {
    v.map(|v| LabelVisibility {
        series_name: v.series_name,
        category_name: v.category_name,
        value: v.value,
    })
}

fn data_labels(l: &cx::DataLabels) -> ChartExDataLabels<'_> {
    let mut points = BTreeMap::new();
    for label in &l.data_label {
        if let Some(i) = index(label.idx) {
            points.entry(i).or_insert_with(|| LabelFormat {
                position: label.pos.clone(),
                format_code: label.num_fmt.as_deref().and_then(|f| f.format_code.clone()),
                text_properties: label.tx_pr.as_deref(),
                visibility: visibility(label.visibility.as_deref()),
                separator: label.separator.clone(),
                look: ShapeLook::of(label.sp_pr.as_deref()),
            });
        }
    }
    ChartExDataLabels {
        format: LabelFormat {
            position: l.pos.clone(),
            format_code: l.num_fmt.as_deref().and_then(|f| f.format_code.clone()),
            text_properties: l.tx_pr.as_deref(),
            visibility: visibility(l.visibility.as_deref()),
            separator: l.separator.clone(),
            look: ShapeLook::of(l.sp_pr.as_deref()),
        },
        points,
        hidden: l
            .data_label_hidden
            .iter()
            .filter_map(|h| index(h.idx))
            .collect(),
    }
}

fn layout_properties(p: &cx::SeriesLayoutProperties) -> SeriesLayoutProperties {
    let visibility = p
        .visibility
        .as_deref()
        .map_or_else(ElementVisibility::default, |v| ElementVisibility {
            connector_lines: v.connector_lines,
            mean_line: v.mean_line,
            mean_marker: v.mean_marker,
            nonoutliers: v.nonoutliers,
            outliers: v.outliers,
        });
    let (aggregation, binning) = match p.choice.as_ref() {
        Some(cx::SeriesLayoutPropertiesChoiceChoice::Aggregation(_)) => (true, None),
        Some(cx::SeriesLayoutPropertiesChoiceChoice::Binning(b)) => (false, Some(binning(b))),
        None => (false, None),
    };
    SeriesLayoutProperties {
        parent_label_layout: p.parent_label_layout.as_deref().and_then(|l| l.val.clone()),
        visibility,
        aggregation,
        binning,
        quartile_method: p
            .statistics
            .as_deref()
            .and_then(|s| s.quartile_method.clone()),
        subtotals: p
            .subtotals
            .as_deref()
            .map_or(&[][..], |s| &s.idx[..])
            .iter()
            .filter_map(|i| index(i.val))
            .collect(),
    }
}

fn binning(b: &cx::Binning) -> Binning {
    Binning {
        interval_closed: b.interval_closed.clone(),
        underflow: double_or_auto(b.underflow.as_deref()),
        overflow: double_or_auto(b.overflow.as_deref()),
        bins: b.choice.as_ref().and_then(|choice| match *choice {
            cx::BinningChoiceChoice::BinSize(size) => Some(BinRule::Size(size.into())),
            cx::BinningChoiceChoice::BinCount(count) => {
                u32::try_from(count).ok().map(BinRule::Count)
            }
        }),
    }
}

/// The text an axis title or a units label stating `tx` and `tx_pr` draws: a typed body's
/// runs; else the paragraphs of `cx:txPr`, which PowerPoint 16.114 drew in place of a cell's
/// value (an axis title and a units label whose `cx:txPr` held an empty paragraph drew no
/// text and kept their room, `testing/powerpoint-probes/chartex-drawing`, `titles`); else
/// the cell's value. `None` where it states none of them.
fn axis_text(tx: Option<&cx::Text>, tx_pr: Option<&a::TextBody>) -> Option<String> {
    if let Some(body) = rich_of(tx) {
        return Some(body_text(body));
    }
    if let Some(props) = tx_pr.filter(|b| !b.p.is_empty()) {
        return Some(body_text(props));
    }
    tx.map(text_of)
}

/// The typed body `tx` holds, where it holds one.
fn rich_of(tx: Option<&cx::Text>) -> Option<&a::TextBody> {
    match tx?.choice.as_ref()? {
        cx::TextChoiceChoice::Rich(body) => Some(body),
        cx::TextChoiceChoice::TxData(_) => None,
    }
}

/// Gridlines where stated, with the line their `cx:spPr` states.
fn gridlines(g: Option<&cx::Gridlines>) -> Option<ShapeLook<'_>> {
    g.map(|g| ShapeLook::of(g.sp_pr.as_deref()))
}

/// The tick marks `t` states: `cross`, the schema's default, where it states no `@type`.
fn ticks(t: Option<&cx::TickMarks>) -> Option<TickMarksType> {
    t.map(|t| t.type_.clone().unwrap_or(TickMarksType::Cross))
}

fn read_axis(x: &cx::Axis) -> ChartExAxis<'_> {
    let scaling = match x.choice.as_ref() {
        Some(cx::AxisChoiceChoice::ValScaling(v)) => AxisScaling::Value {
            max: double_or_auto(v.max.as_deref()),
            min: double_or_auto(v.min.as_deref()),
            major_unit: double_or_auto(v.major_unit.as_deref()),
            minor_unit: double_or_auto(v.minor_unit.as_deref()),
        },
        Some(cx::AxisChoiceChoice::CatScaling(c)) => AxisScaling::Category {
            gap_width: double_or_auto(c.gap_width.as_deref()),
        },
        None => AxisScaling::Category { gap_width: None },
    };
    ChartExAxis {
        id: x.id,
        hidden: x.hidden == Some(true),
        scaling,
        unit: x.units.as_deref().and_then(|u| u.unit.clone()),
        units_label: x
            .units
            .as_deref()
            .and_then(|u| u.units_label.as_deref())
            .map(|l| ChartExUnitsLabel {
                text: axis_text(l.tx.as_deref(), l.tx_pr.as_deref()),
                rich: rich_of(l.tx.as_deref()),
                text_properties: l.tx_pr.as_deref(),
                look: ShapeLook::of(l.sp_pr.as_deref()),
            }),
        title: x.title.as_deref().map(|t| ChartExAxisTitle {
            text: axis_text(t.tx.as_deref(), t.tx_pr.as_deref()).unwrap_or_default(),
            rich: rich_of(t.tx.as_deref()),
            text_properties: t.tx_pr.as_deref(),
            look: ShapeLook::of(t.sp_pr.as_deref()),
            offset: offset(t.offset.as_deref()),
        }),
        major_gridlines: gridlines(x.major_gridlines.as_deref()),
        minor_gridlines: gridlines(x.minor_gridlines.as_deref()),
        major_tick_marks: ticks(x.major_tick_marks.as_deref()),
        minor_tick_marks: ticks(x.minor_tick_marks.as_deref()),
        line: ShapeLook::of(x.sp_pr.as_deref()),
        tick_labels: x.tick_labels.is_some(),
        format_code: x.num_fmt.as_deref().and_then(|f| f.format_code.clone()),
        text_properties: x.tx_pr.as_deref(),
    }
}
