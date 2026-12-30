//! `cx:chartSpace` read into [`ChartExData`] (SlideGlance 1's chartex parser over the
//! typed schema).

use std::collections::BTreeMap;

use super::data::{
    AxisScaling, BinRule, Binning, ChartExAxis, ChartExAxisTitle, ChartExData, ChartExDataLabels,
    ChartExLegend, ChartExOffset, ChartExSeries, ChartExTheme, ChartExTitle, ChartExUnitsLabel,
    DoubleOrAuto, ElementVisibility, LabelFormat, LabelVisibility, SeriesLayout,
    SeriesLayoutProperties, SidePosition, TickMarksType,
};
use super::points::{Data, stated_entries};
use crate::chart::{ShapeLook, cell_format, held, scheme_rgb, stated_runs};
use crate::resolve::fonts::face_name;
use crate::resolve::{ColorError, Palette, Theme};
use crate::schema::{a, cx};
use typecore_ooxml::value::XsdDouble;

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
            .and_then(|l| face_name(l.typeface.as_deref()))
            .filter(|face| !face.is_empty())
            .map(str::to_owned),
        minor_font_ea: fonts
            .and_then(|f| f.ea.as_deref())
            .and_then(|e| face_name(e.typeface.as_deref()))
            .filter(|face| !face.is_empty())
            .map(str::to_owned),
    };
    let mut data = Data::of(data_of(space));
    let mut overrides = BTreeMap::new();
    for ovr in space.fmt_ovrs.as_deref().map_or(&[][..], |o| &o.fmt_ovr) {
        if let Some(index) = ovr.idx {
            overrides.entry(index).or_insert(ovr);
        }
    }
    let plot = chart.plot_area.as_deref();
    let region = plot.and_then(|p| p.plot_area_region.as_deref());
    let series = region
        .map_or(&[][..], |r| &r.series[..])
        .iter()
        .enumerate()
        .map(|(i, s)| read_series(s, i, &mut data, &overrides))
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

fn data_of(space: &cx::ChartSpace) -> &[cx::Data] {
    space.chart_data.as_deref().map_or(&[][..], |d| &d.data)
}

/// What reading the chart of `space` and drawing it grows with, in points: the entries and the
/// points of its data, its series and what they state of single points, and the runs of its
/// titles and its units labels.
pub fn stated_points(space: &cx::ChartSpace) -> u64 {
    let Some(chart) = space.chart.as_deref() else {
        return 0;
    };
    let plot = chart.plot_area.as_deref();
    let runs = |tx: Option<&cx::Text>| rich_of(tx).map_or(0, stated_runs);
    let series = plot.and_then(|p| p.plot_area_region.as_deref());
    let series = series.map_or(&[][..], |r| &r.series).iter().map(|s| {
        let labels = s.data_labels.as_deref();
        let labels = labels.map_or(0, |l| l.data_label.len() + l.data_label_hidden.len());
        let layout = s.layout_pr.as_deref();
        let subtotals = layout.and_then(|l| l.subtotals.as_deref());
        1 + s.data_pt.len() + labels + subtotals.map_or(0, |s| s.idx.len())
    });
    let text = |tx: Option<&cx::Text>, properties: Option<&a::TextBody>| {
        runs(tx) + properties.map_or(0, stated_runs)
    };
    let axes = plot.map_or(&[][..], |p| &p.axis).iter().map(|axis| {
        let title = axis.title.as_deref();
        let units = axis.units.as_deref().and_then(|u| u.units_label.as_deref());
        1 + title.map_or(0, |t| text(t.tx.as_deref(), t.tx_pr.as_deref()))
            + units.map_or(0, |l| text(l.tx.as_deref(), l.tx_pr.as_deref()))
    });
    let title = runs(chart.title.as_deref().and_then(|t| t.tx.as_deref()));
    let formats = space.fmt_ovrs.as_deref().map_or(0, |o| o.fmt_ovr.len());
    let rest = title + formats + series.sum::<usize>() + axes.sum::<usize>();
    (rest as u64).saturating_add(stated_entries(data_of(space)) as u64)
}

/// The text a `cx:tx` holds: a cell's cached value, or a typed body's runs with its
/// paragraphs joined by a space.
fn text_of(text: &cx::Text) -> String {
    match text.choice.as_ref() {
        Some(cx::TextChoiceChoice::TxData(d)) => {
            held(d.v.first().map(String::as_str)).unwrap_or_default()
        }
        Some(cx::TextChoiceChoice::Rich(body)) => typed(body),
        None => String::new(),
    }
}

/// [`body_text`] up to the characters of a name.
fn typed(body: &a::TextBody) -> String {
    held(Some(&body_text(body))).unwrap_or_default()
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
    data: &mut Data<'a>,
    overrides: &BTreeMap<i64, &'a cx::FormatOverride>,
) -> ChartExSeries<'a> {
    let format_index = s.format_idx.and_then(|i| u32::try_from(i).ok());
    let id = s.data_id.as_deref().and_then(|d| d.val);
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
        name: held(s.tx.as_deref().map(text_of).as_deref()).unwrap_or_default(),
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
        points: data.points(id),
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
    overrides: &BTreeMap<i64, &'a cx::FormatOverride>,
) -> ShapeLook<'a> {
    let Some(ovr) = index.and_then(|i| overrides.get(&i)) else {
        return own;
    };
    let ovr = ShapeLook::of(ovr.sp_pr.as_deref());
    ShapeLook {
        fill: own.fill.or(ovr.fill),
        line: own.line.or(ovr.line),
        effects: own.effects.or(ovr.effects),
        scene: own.scene.or(ovr.scene),
        solid: own.solid.or(ovr.solid),
    }
}

fn visibility(v: Option<&cx::DataLabelVisibilities>) -> Option<LabelVisibility> {
    v.map(|v| LabelVisibility {
        series_name: v.series_name,
        category_name: v.category_name,
        value: v.value,
    })
}

fn format_of(format: Option<&cx::NumberFormat>) -> Option<String> {
    cell_format(format?.format_code.as_deref())
}

fn data_labels(l: &cx::DataLabels) -> ChartExDataLabels<'_> {
    let mut points = BTreeMap::new();
    for label in &l.data_label {
        if let Some(i) = index(label.idx) {
            points.entry(i).or_insert_with(|| LabelFormat {
                position: label.pos.clone(),
                format_code: format_of(label.num_fmt.as_deref()),
                text_properties: label.tx_pr.as_deref(),
                visibility: visibility(label.visibility.as_deref()),
                separator: held(label.separator.as_deref()),
                look: ShapeLook::of(label.sp_pr.as_deref()),
            });
        }
    }
    ChartExDataLabels {
        format: LabelFormat {
            position: l.pos.clone(),
            format_code: format_of(l.num_fmt.as_deref()),
            text_properties: l.tx_pr.as_deref(),
            visibility: visibility(l.visibility.as_deref()),
            separator: held(l.separator.as_deref()),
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
        return Some(typed(body));
    }
    if let Some(props) = tx_pr.filter(|b| !b.p.is_empty()) {
        return Some(typed(props));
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
        format_code: format_of(x.num_fmt.as_deref()),
        text_properties: x.tx_pr.as_deref(),
    }
}

#[cfg(test)]
mod tests {
    use typecore_ooxml::read_fragment;

    use super::{axis_text, read_axis, stated_points};
    use crate::schema::cx;

    const NS: &str = r#"xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

    /// A typed body holding `text`.
    fn typed(text: &str) -> String {
        format!(
            "<cx:tx><cx:rich><a:bodyPr/><a:p><a:r><a:t>{text}</a:t></a:r></a:p></cx:rich></cx:tx>"
        )
    }

    /// Many frames may show one part, each reading its texts, whatever they are cut to.
    #[test]
    fn the_texts_of_every_axis_count_with_a_chart() {
        let axis = |inner: &str| {
            let xml = format!(
                r#"<cx:chartSpace {NS}><cx:chart><cx:plotArea><cx:plotAreaRegion/><cx:axis id="0"><cx:valScaling/>{inner}</cx:axis></cx:plotArea></cx:chart></cx:chartSpace>"#
            );
            let space: cx::ChartSpace = read_fragment(xml.as_bytes()).expect("a chart space");
            stated_points(&space)
        };
        let long = typed(&"a".repeat(1_000));
        assert_eq!(axis(""), 1);
        // The axis, a paragraph, a run and its characters.
        assert_eq!(axis(&format!("<cx:title>{long}</cx:title>")), 1 + 1_002);
        let units = format!(
            r#"<cx:units unit="hundreds"><cx:unitsLabel>{long}</cx:unitsLabel></cx:units>"#
        );
        assert_eq!(axis(&units), 1 + 1_002);
    }

    #[test]
    fn a_typed_title_is_read_to_the_characters_of_a_name() {
        let xml = format!(
            r#"<cx:axis {NS} id="0"><cx:valScaling/><cx:title>{}</cx:title></cx:axis>"#,
            typed(&"가".repeat(5_000))
        );
        let axis: cx::Axis = read_fragment(xml.as_bytes()).expect("an axis");
        let title = read_axis(&axis).title.expect("a title");
        assert_eq!(title.text, "가".repeat(1 << 10));
        assert_eq!(axis_text(None, None), None);
    }
}
