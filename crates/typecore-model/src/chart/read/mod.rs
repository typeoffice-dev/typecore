//! `c:chartSpace` read into [`ChartData`].

mod amount;
mod axis;
mod cache;
mod group;
mod parts;
mod series;
mod tokens;

use std::collections::BTreeMap;
use std::iter;

use typecore_color::{
    ColorRef, ColorResolver, ColorTransform, ResolvedColor, Rgb, styled_chart_color,
};

use crate::chart::axis::{AxisKind, ChartAxis};
use crate::chart::data::{
    AxisGroup, BarDirection, ChartData, ChartSubChart, ChartType, OfPieType, RadarStyle,
    SecondCategories, ShapeLook,
};
use crate::resolve::fonts::{face_name, script_faces};
use crate::resolve::{ColorError, Palette, Theme};
use crate::schema::{a, c};

pub use amount::stated_points;
pub(crate) use amount::stated_runs;
pub(crate) use cache::{held, point_names, under};
pub(crate) use tokens::cell_format;

use axis::{AxisView, axes_of, first_axis};
pub use cache::MAX_BLANKS;
use cache::{categories, plain_text, rich};
use group::{Group, groups};
use parts::{
    band_formats, chart_lines, data_labels, data_table, legend, shape, surface, up_down_bars,
    view_3d,
};
use tokens::{
    bar_direction, display_blanks_as, double, flag, grouping, manual_layout, of_pie_type, percent,
    radar_style, scatter_style, size_represents, split_type,
};

/// `c16r3:dispNaAsBlank` of the chart's data display options, where an extension states it.
fn not_available_as_blank(root: &c::Chart) -> Option<bool> {
    root.ext_lst
        .iter()
        .flat_map(|l| &l.ext)
        .flat_map(|e| &e.content)
        .find_map(|content| match content {
            c::ExtensionContentChoice::DataDisplayOptions16(o) => {
                // The element stated without its value is on.
                o.disp_na_as_blank.as_deref().map(|b| b.val.unwrap_or(true))
            }
            _ => None,
        })
}

const ACCENTS: [&str; 6] = [
    "accent1", "accent2", "accent3", "accent4", "accent5", "accent6",
];

/// The palette a chart part's colours resolve in: the theme and colour map of the slide that
/// shows it (`theme`), the chart space's `c:clrMapOvr` in place of the map where it
/// states one. PowerPoint 16.114 for Mac drew bars filled `accent1` and `accent2` in the
/// theme's `accent3` and `accent4` under an override mapping them so
/// (`testing/powerpoint-probes/not-drawn`, `same-chart-colour-map`).
pub fn palette(theme: &Theme<'_>, space: &c::ChartSpace) -> Result<Palette, ColorError> {
    let palette = theme.palette()?;
    match space.clr_map_ovr.as_deref() {
        Some(map) => palette.with_map(map),
        None => Ok(palette),
    }
}

/// The chart `space` states, read with the chart's [`palette`]; `None` for a chart space
/// with no chart, plot area or sub-chart.
pub fn read<'a>(
    theme: &Theme<'a>,
    space: &'a c::ChartSpace,
) -> Result<Option<ChartData<'a>>, ColorError> {
    let palette = palette(theme, space)?;
    let Some(root) = space.chart.as_deref() else {
        return Ok(None);
    };
    let Some(plot) = root.plot_area.as_deref() else {
        return Ok(None);
    };
    let groups = groups(plot);
    let Some(first) = groups.first() else {
        return Ok(None);
    };
    let kind = first.kind;
    let is_combo = groups.len() > 1;
    let theme_accents = ACCENTS
        .iter()
        .map(|name| scheme_rgb(&palette, name))
        .collect::<Result<Vec<_>, _>>()?;
    let theme_text = scheme_rgb(&palette, "tx1")?;
    let theme_dark = scheme_rgb(&palette, "dk1")?;
    let style = chart_style(space);
    let series_count: usize = groups.iter().map(|g| g.series.len()).sum();
    // The automatic colours are dealt out to as many places as the greatest `c:idx` leaves room for:
    // PowerPoint 16.114 for Mac gave the series 0, 1 and 2 beside one numbered 9 the colours of the first
    // of two rounds (`testing/powerpoint-probes/chart-drawing`, `layers`).
    let places = groups.iter().flat_map(|g| &g.series);
    let places = places.filter_map(|raw| tokens::unsigned(raw.idx)).max();
    let places = places.map_or(0, |last| (last as usize).saturating_add(1));
    let places = places.max(series_count);

    let mut all_series = Vec::with_capacity(series_count);
    let mut counter: u32 = 0;
    for g in &groups {
        for raw in &g.series {
            // `c:idx` chooses the automatic colour, not the series' place in the list.
            let slot = tokens::unsigned(raw.idx).unwrap_or(counter);
            let automatic = ResolvedColor::opaque(styled_chart_color(
                &theme_accents,
                theme_dark,
                style,
                slot as usize,
                places,
            ));
            let mut s = series::series(raw, g, automatic, &palette)?;
            if is_combo {
                s.sub_chart_type = Some(g.kind);
            }
            all_series.push(s);
            counter += 1;
        }
    }
    let mut across = categories(groups.iter().flat_map(|g| g.series.iter().map(|s| s.cat)));
    // The chart has as many categories as its longest series has values, whatever number of names
    // its categories hold: PowerPoint 16.114 for Mac drew seven slots for five names under values
    // whose `c:ptCount` was 7 (`testing/powerpoint-probes/not-drawn`, `same-chart-point-count`),
    // and four for six names over four values (`testing/powerpoint-probes/side-legend`).
    let counted = all_series
        .iter()
        .filter(|s| s.x_values.is_none())
        .map(|s| s.values.len())
        .max()
        .unwrap_or(0);
    if counted > 0 {
        across.hold(counted);
    }

    let axes = Axes::read(plot, &groups);
    for (s, group) in all_series.iter_mut().zip(
        groups
            .iter()
            .zip(&axes.groups)
            .flat_map(|(g, group)| iter::repeat_n(*group, g.series.len())),
    ) {
        if axes.secondary_id.is_some() {
            s.axis_group = Some(group);
        }
    }
    let on_second = groups.iter().zip(&axes.groups);
    let on_second = on_second.filter(|(_, pair)| **pair == AxisGroup::Secondary);
    let mut second = categories(on_second.flat_map(|(g, _)| g.series.iter().map(|s| s.cat)));
    if counted > 0 {
        second.hold(counted);
    }
    let stated = !second.labels.is_empty() && axes.secondary_category.is_some();
    let apart = second.labels != across.labels || second.numbers != across.numbers;
    let second_categories = (stated && apart).then_some(SecondCategories {
        labels: second.labels,
        numbers: second.numbers,
    });
    let sub_charts = if is_combo {
        groups
            .iter()
            .zip(&axes.groups)
            .map(|(g, group)| ChartSubChart {
                chart_type: g.kind,
                axis_group: *group,
                grouping: grouping(g.grouping),
                bar_direction: matches!(g.kind, ChartType::Bar).then(|| {
                    bar_direction(g.bar_dir.and_then(|d| d.val.as_ref()))
                        .unwrap_or(BarDirection::Col)
                }),
                gap_width: percent(g.gap_width.and_then(|v| v.val)),
                overlap: percent(g.overlap.and_then(|v| v.val)),
                drop_lines: g.drop_lines.map(chart_lines),
                hi_low_lines: g.hi_low_lines.map(chart_lines),
                up_down_bars: g.up_down_bars.map(up_down_bars),
                series_lines: g.ser_lines.map(chart_lines),
            })
            .collect()
    } else {
        Vec::new()
    };

    let title = root.title.as_deref();
    let fonts = theme.fonts.and_then(|s| s.minor_font.as_deref());
    Ok(Some(ChartData {
        chart_type: kind,
        title: title.and_then(|t| t.tx.as_deref()).and_then(plain_text),
        title_rich: rich(title.and_then(|t| t.tx.as_deref())),
        title_stated: title.is_some(),
        language: space.lang.as_deref().and_then(|l| l.val.clone()),
        three_d: first.three_d,
        series: all_series,
        categories: across.labels,
        category_numbers: across.numbers,
        second_categories,
        category_levels: across.levels,
        category_level_count: across.count,
        bar_direction: matches!(kind, ChartType::Bar).then(|| {
            bar_direction(first.bar_dir.and_then(|d| d.val.as_ref())).unwrap_or(BarDirection::Col)
        }),
        hole_size: matches!(kind, ChartType::Doughnut)
            .then(|| percent(first.hole_size.and_then(|h| h.val)).unwrap_or(50.0)),
        radar_style: matches!(kind, ChartType::Radar).then(|| {
            radar_style(first.radar_style.and_then(|r| r.val.as_ref()))
                .unwrap_or(RadarStyle::Standard)
        }),
        of_pie_type: matches!(kind, ChartType::OfPie).then(|| {
            of_pie_type(first.of_pie_type.and_then(|o| o.val.as_ref())).unwrap_or(OfPieType::Pie)
        }),
        second_pie_size: matches!(kind, ChartType::OfPie)
            .then(|| percent(first.second_pie_size.and_then(|s| s.val)).unwrap_or(75.0)),
        split_pos: if matches!(kind, ChartType::OfPie) {
            double(first.split_pos)
        } else {
            None
        },
        legend: root.legend.as_deref().map(legend),
        category_axis: axes.category,
        value_axis: axes.value,
        secondary_value_axis: axes.secondary_value,
        secondary_category_axis: axes.secondary_category,
        data_labels: first.d_lbls.map(data_labels),
        is_combo,
        sub_charts,
        grouping: grouping(first.grouping),
        vary_colors: flag(first.vary_colors),
        theme_accents,
        theme_text_color: Some(theme_text),
        theme_dark_color: Some(theme_dark),
        theme_minor_font: fonts
            .and_then(|f| f.latin.as_deref())
            .and_then(|l| face_name(l.typeface.as_deref()))
            .map(str::to_owned),
        theme_minor_font_ea: fonts
            .and_then(|f| f.ea.as_deref())
            .and_then(|e| face_name(e.typeface.as_deref()))
            .filter(|face| !face.is_empty())
            .map(str::to_owned),
        theme_minor_script_fonts: fonts.map(minor_scripts).unwrap_or_default(),
        gap_width: percent(first.gap_width.and_then(|v| v.val)),
        overlap: percent(first.overlap.and_then(|v| v.val)),
        gap_depth: percent(first.gap_depth.and_then(|v| v.val)),
        bar_shape: shape(first.shape),
        wireframe: flag(first.wireframe),
        band_formats: band_formats(first.band_fmts),
        first_slice_angle: first
            .first_slice_ang
            .and_then(|a| a.val)
            .and_then(|v| u32::try_from(v).ok()),
        scatter_style: scatter_style(first.scatter_style.and_then(|s| s.val.as_ref())),
        bubble_scale: percent(first.bubble_scale.and_then(|s| s.val)),
        show_negative_bubbles: flag(first.show_neg_bubbles),
        bubble_size_represents: size_represents(first.size_represents.and_then(|s| s.val.as_ref())),
        split_type: split_type(first.split_type.and_then(|s| s.val.as_ref())),
        custom_split: first
            .cust_split
            .map(|c| {
                c.second_pie_pt
                    .iter()
                    .filter_map(|p| tokens::unsigned(Some(p)))
                    .collect()
            })
            .unwrap_or_default(),
        // A combo's line or stock group states these wherever it stands among the plot's
        // groups (`chart-look.pptx` slide 14).
        drop_lines: groups.iter().find_map(|g| g.drop_lines).map(chart_lines),
        hi_low_lines: groups.iter().find_map(|g| g.hi_low_lines).map(chart_lines),
        series_lines: first.ser_lines.map(chart_lines),
        up_down_bars: groups.iter().find_map(|g| g.up_down_bars).map(up_down_bars),
        style,
        rounded_corners: flag(space.rounded_corners.as_deref()),
        date_1904: flag(space.date1904.as_deref()),
        text_properties: space.tx_pr.as_deref(),
        auto_title_deleted: flag(root.auto_title_deleted.as_deref()),
        display_blanks_as: display_blanks_as(
            root.disp_blanks_as.as_deref().and_then(|d| d.val.as_ref()),
        ),
        not_available_as_blank: not_available_as_blank(root),
        show_data_labels_over_max: flag(root.show_d_lbls_over_max.as_deref()),
        view_3d: root.view3_d.as_deref().map(view_3d),
        floor: root.floor.as_deref().map(surface),
        back_wall: root.back_wall.as_deref().map(surface),
        side_wall: root.side_wall.as_deref().map(surface),
        series_axis: axes.series,
        space: ShapeLook::of(space.sp_pr.as_deref()),
        plot_area: ShapeLook::of(plot.sp_pr.as_deref()),
        plot_area_layout: manual_layout(plot.layout.as_deref()),
        title_layout: manual_layout(title.and_then(|t| t.layout.as_deref())),
        title_text_properties: title.and_then(|t| t.tx_pr.as_deref()),
        title_look: ShapeLook::of(title.and_then(|t| t.sp_pr.as_deref())),
        title_overlay: title.and_then(|t| flag(t.overlay.as_deref())),
        data_table: plot.d_table.as_deref().map(data_table),
    }))
}

/// The built-in style a chart states: `c:style`, or the 2010 `c14:style` PowerPoint
/// writes in its place under `mc:AlternateContent`, whose numbering runs 100 above
/// (`c14:style val="102"` beside a fallback `c:style val="2"`).
fn chart_style(space: &c::ChartSpace) -> Option<u32> {
    let val = match space.choice.as_ref()? {
        c::ChartSpaceChoiceChoice::Style2(s) => s.val?,
        c::ChartSpaceChoiceChoice::Style(s) => s.val?.checked_sub(100)?,
    };
    u32::try_from(val).ok().filter(|v| (1..=48).contains(v))
}

/// The theme colour `name` under `palette`.
pub(crate) fn scheme_rgb(palette: &Palette, name: &str) -> Result<Rgb, ColorError> {
    let scheme = palette.scheme.ok_or(ColorError::NoColorScheme)?;
    let map = palette.map.ok_or(ColorError::NoColorMap)?;
    let reference = ColorRef::Scheme {
        name: name.to_owned(),
        transform: ColorTransform::default(),
    };
    Ok(ColorResolver::new(scheme, map).resolve(&reference).rgb)
}

/// The minor face the theme names for each script.
fn minor_scripts(fonts: &a::FontCollection) -> BTreeMap<String, String> {
    script_faces(fonts)
        .map(|(script, face)| (script.to_owned(), face.to_owned()))
        .collect()
}

/// The chart's axes, sorted into the pairs its sub-charts draw against.
struct Axes<'a> {
    category: Option<ChartAxis<'a>>,
    value: Option<ChartAxis<'a>>,
    secondary_value: Option<ChartAxis<'a>>,
    secondary_category: Option<ChartAxis<'a>>,
    series: Option<ChartAxis<'a>>,
    /// The id of the secondary value axis, where it states one.
    secondary_id: Option<i64>,
    /// The pair each sub-chart draws against.
    groups: Vec<AxisGroup>,
}

impl<'a> Axes<'a> {
    fn read(plot: &'a c::PlotArea, groups: &[Group<'a>]) -> Self {
        let cat = axes_of(plot, AxisKind::Category);
        let val = axes_of(plot, AxisKind::Value);
        let date = axes_of(plot, AxisKind::Date);
        let ser = axes_of(plot, AxisKind::Series);
        // The first pair is the one the plot area writes the first axis of, whichever of its charts it
        // writes first: PowerPoint 16.114 for Mac drew columns written first, on a second pair written
        // after the first of the lines, as those of the second pair
        // (`testing/powerpoint-probes/chart-drawing`, `layers`).
        let written_first = first_axis(plot);
        let first = groups
            .iter()
            .find(|g| written_first.is_some_and(|id| g.ax_ids.contains(&id)))
            .or(groups.first());
        let primary_ids = first.map_or(&[][..], |g| g.ax_ids.as_slice());
        let xy = first.is_some_and(|g| matches!(g.kind, ChartType::Scatter | ChartType::Bubble));
        // Both axes of an x-y chart are value axes: its first is the category (x) axis,
        // and a secondary value axis is the third.
        let category_node = cat
            .iter()
            .map(|v| (v, AxisKind::Category))
            .chain(date.iter().map(|v| (v, AxisKind::Date)));
        let named = |v: &AxisView<'a>| v.id.is_some_and(|id| primary_ids.contains(&id));
        let category_node = category_node
            .clone()
            .find(|(v, _)| named(v))
            .or_else(|| category_node.clone().next());
        let (category, value) = if xy {
            (
                val.first().map(|v| axis::axis(v, AxisKind::Value)),
                val.get(1).map(|v| axis::axis(v, AxisKind::Value)),
            )
        } else {
            let value = val.iter().find(|v| named(v)).or(val.first());
            (
                category_node.map(|(v, kind)| axis::axis(v, kind)),
                value.map(|v| axis::axis(v, AxisKind::Value)),
            )
        };
        // The secondary pair is the one another sub-chart names that the first pair's does not:
        // its second `c:axId` is the value axis, whatever order the axes stand in.
        // Failing that, the axis at the index the chart's kind implies.
        let secondary_id = groups
            .iter()
            .find_map(|g| (g.ax_ids.len() >= 2 && g.ax_ids != primary_ids).then(|| g.ax_ids[1]));
        let secondary_node: Option<&AxisView<'a>> = secondary_id
            .and_then(|id| val.iter().find(|v| v.id == Some(id)))
            .or_else(|| val.get(if xy { 2 } else { 1 }));
        let secondary_value = secondary_node.map(|v| axis::axis(v, AxisKind::Value));
        let mut pairs = vec![AxisGroup::Primary; groups.len()];
        let mut secondary_category = None;
        let secondary_id = secondary_node.and_then(|v| v.id);
        if let Some(sec) = secondary_id {
            for (pair, g) in pairs.iter_mut().zip(groups) {
                if g.ax_ids.contains(&sec) {
                    *pair = AxisGroup::Secondary;
                }
            }
            let first_across = category.as_ref().and_then(|axis| axis.id);
            secondary_category = groups
                .iter()
                .zip(&pairs)
                .filter(|(_, pair)| **pair == AxisGroup::Secondary)
                .flat_map(|(g, _)| g.ax_ids.iter().copied())
                .filter(|id| *id != sec && Some(*id) != first_across)
                .find_map(|id| {
                    cat.iter()
                        .map(|v| (v, AxisKind::Category))
                        .chain(date.iter().map(|v| (v, AxisKind::Date)))
                        // A scatter on the second pair has a value axis for its x.
                        .chain(val.iter().map(|v| (v, AxisKind::Value)))
                        .find(|(v, _)| v.id == Some(id))
                        .map(|(v, kind)| axis::axis(v, kind))
                });
        }
        Axes {
            category,
            value,
            secondary_value,
            secondary_category,
            series: ser.first().map(|v| axis::axis(v, AxisKind::Series)),
            secondary_id,
            groups: pairs,
        }
    }
}

#[cfg(test)]
mod tests {
    use typecore_ooxml::read_fragment;

    use super::Axes;
    use super::group::groups;
    use crate::chart::data::AxisGroup;
    use crate::schema::c;

    const NS: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

    /// A chart of `kind` on the axes `category` and `value`.
    fn chart(kind: &str, category: u32, value: u32) -> String {
        format!(
            r#"<c:{kind}><c:ser><c:idx val="0"/><c:order val="0"/></c:ser><c:axId val="{category}"/><c:axId val="{value}"/></c:{kind}>"#
        )
    }

    /// A pair of axes whose value axis ends at `max`.
    fn pair(category: u32, value: u32, max: u32) -> String {
        format!(
            r#"<c:catAx><c:axId val="{category}"/><c:crossAx val="{value}"/></c:catAx><c:valAx><c:axId val="{value}"/><c:scaling><c:max val="{max}"/></c:scaling><c:crossAx val="{category}"/></c:valAx>"#
        )
    }

    /// The greatest values of the first and of the second value axis of a plot area, the ids of what
    /// each crosses and the pair each of its charts stands on.
    #[allow(clippy::type_complexity)]
    fn read(held: &str) -> ([Option<(f64, i64)>; 2], Vec<AxisGroup>) {
        let xml = format!("<c:plotArea {NS}>{held}</c:plotArea>");
        let plot: c::PlotArea = read_fragment(xml.as_bytes()).expect("a plot area");
        let axes = Axes::read(&plot, &groups(&plot));
        let seen = [&axes.value, &axes.secondary_value]
            .map(|axis| axis.as_ref().and_then(|a| Some((a.max?, a.crossed?))));
        (seen, axes.groups)
    }

    #[test]
    fn the_first_pair_is_the_one_whose_axes_are_written_first() {
        let first = [Some((40.0, 1)), Some((80.0, 3))];
        let (one, two) = (AxisGroup::Primary, AxisGroup::Secondary);
        let axes = pair(1, 2, 40) + &pair(3, 4, 80);
        let [columns, lines] = [chart("barChart", 1, 2), chart("lineChart", 3, 4)];
        assert_eq!(
            read(&(columns.clone() + &lines + &axes)),
            (first, vec![one, two])
        );
        assert_eq!(read(&(lines + &columns + &axes)), (first, vec![two, one]));
    }
}
