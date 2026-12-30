//! The parts a chart's plot and series carry: labels, legend, markers, points, error
//! bars, trendlines, lines and surfaces.

use std::sync::Arc;

use typecore_color::{ResolvedColor, Rgb};

use crate::chart::data::{
    ChartBandFormat, ChartDataTable, ChartLines, ChartSurface, ChartUpDownBars, ChartView3d,
    ShapeLook,
};
use crate::chart::labels::{
    ChartDataLabel, ChartDataLabels, ChartLegend, ChartLegendEntry, LabelField,
};
use crate::chart::series::{
    ChartDataPoint, ChartErrorBars, ChartMarker, ChartTrendline, ChartTrendlineLabel,
};
use crate::resolve::{ColorError, Fill, Palette};
use crate::schema::{c, c14, c15};

use super::cache::{held, num_data, numbers, rich};
use super::tokens::{
    bar_shape, double, error_bar_type, error_direction, error_value_type, flag, label_position,
    legend_position, manual_layout, marker_symbol, number_format, picture_options, trendline_type,
    unsigned,
};
use crate::chart::labels::LegendPosition;

/// Whether a part of the labels a `c:dLbls` describes is shown, which `stated` says.
///
/// A part a `c:dLbls` leaves out is shown, whatever the chart level states: PowerPoint
/// 16.113.4 for Mac drew the series name, the category, the value, the percent and the key of
/// every label of a `c:dLbls` stating only `c:showVal`, only `c:showCatName`, or nothing at
/// all, and of a series' `c:dLbls` stating only `c:showVal` under a chart level stating every
/// part off (`testing/powerpoint-probes/vrt-variants`, `label-parts`). A `c:dLbls` that
/// deletes the labels shows nothing, so its parts stay as stated.
///
/// The `c:dLbl` of a point is the same: PowerPoint 16.114 for Mac drew the series name, the category and the value in
/// the label of a point stating only `c:showVal` (`testing/powerpoint-probes/number-formats`).
fn part(stated: Option<&c::Boolean>, delete: Option<bool>) -> Option<bool> {
    let shown = (delete != Some(true)).then_some(true);
    flag(stated).or(shown)
}

/// What a `c:dLbls` states.
///
/// `c:showLeaderLines` is the pies'. A chart of another kind states its leader lines in the extension of
/// 2012, which is read first: PowerPoint 16.114 drew one to each moved label of columns whose
/// `c15:showLeaderLines` is on (`testing/powerpoint-probes/chart-styles`, `bare-widths`).
pub(super) fn data_labels(d: &c::DLbls) -> ChartDataLabels<'_> {
    let delete = flag(d.delete.as_deref());
    let shown = |stated| part(stated, delete);
    ChartDataLabels {
        show_value: shown(d.show_val.as_deref()),
        show_category_name: shown(d.show_cat_name.as_deref()),
        show_series_name: shown(d.show_ser_name.as_deref()),
        show_percent: shown(d.show_percent.as_deref()),
        show_legend_key: shown(d.show_legend_key.as_deref()),
        position: label_position(d.d_lbl_pos.as_deref().and_then(|p| p.val.as_ref())),
        separator: held(d.separator.as_deref()),
        show_bubble_size: shown(d.show_bubble_size.as_deref()),
        show_leader_lines: flag(
            extended(d, |e| e.show_leader_lines.as_deref()).or(d.show_leader_lines.as_deref()),
        ),
        leader_lines: extended(d, |e| e.leader_lines.as_deref())
            .or(d.leader_lines.as_deref())
            .map(chart_lines),
        number_format: d.num_fmt.as_deref().map(number_format),
        text_properties: d.tx_pr.as_deref(),
        look: ShapeLook::of(d.sp_pr.as_deref()),
        delete,
        show_range: flag(
            d.ext_lst
                .iter()
                .flat_map(|l| &l.ext)
                .find_map(|e| e.show_data_labels_range.as_deref()),
        ),
        fields: d
            .ext_lst
            .iter()
            .flat_map(|l| &l.ext)
            .find_map(|e| e.dlbl_field_table.as_deref())
            .map(label_fields)
            .unwrap_or_default(),
        per_point: {
            let mut points: Vec<_> = d.d_lbl.iter().filter_map(data_label).collect();
            points.sort_by_key(|label| label.idx);
            points.into()
        },
    }
}

/// What the first extension of a `c:dLbls` that states `part` states of it.
fn extended<'d, T: ?Sized>(
    d: &'d c::DLbls,
    part: impl Fn(&'d c::DLblsExtension) -> Option<&'d T>,
) -> Option<&'d T> {
    d.ext_lst.iter().flat_map(|l| &l.ext).find_map(part)
}

/// The most entries of a `c15:dlblFieldTable` that are read, one for each cell the text of one
/// label names: each field of a label's text looks through them.
const MOST_FIELDS: usize = 256;

/// The entries of a `c15:dlblFieldTable` that name their field and cache a text.
fn label_fields(table: &c15::DataLabelFieldTable) -> Arc<[LabelField]> {
    table
        .dlbl_ft_entry
        .iter()
        .filter_map(|e| {
            let cached = e.dlbl_field_table_cache.as_deref()?;
            let first = cached.pt.iter().find(|p| p.idx == Some(0))?;
            Some(LabelField {
                id: e.txfld_guid.clone()?,
                text: held(first.v.as_deref())?,
            })
        })
        .take(MOST_FIELDS)
        .collect()
}

/// One `c:dLbl`, skipped when it states no `c:idx`, the one thing naming its point.
fn data_label(d: &c::DLbl) -> Option<ChartDataLabel<'_>> {
    let idx = unsigned(d.idx.as_deref())?;
    let delete = flag(d.delete.as_deref());
    let shown = |stated| part(stated, delete);
    Some(ChartDataLabel {
        idx,
        text: rich(d.tx.as_deref()),
        layout: manual_layout(d.layout.as_deref()),
        labels: ChartDataLabels {
            show_value: shown(d.show_val.as_deref()),
            show_category_name: shown(d.show_cat_name.as_deref()),
            show_series_name: shown(d.show_ser_name.as_deref()),
            show_percent: shown(d.show_percent.as_deref()),
            show_legend_key: shown(d.show_legend_key.as_deref()),
            position: label_position(d.d_lbl_pos.as_deref().and_then(|p| p.val.as_ref())),
            separator: held(d.separator.as_deref()),
            show_bubble_size: shown(d.show_bubble_size.as_deref()),
            show_leader_lines: None,
            leader_lines: None,
            number_format: d.num_fmt.as_deref().map(number_format),
            text_properties: d.tx_pr.as_deref(),
            look: ShapeLook::of(d.sp_pr.as_deref()),
            delete,
            show_range: flag(
                d.ext_lst
                    .iter()
                    .flat_map(|l| &l.ext)
                    .find_map(|e| e.show_data_labels_range.as_deref()),
            ),
            fields: d
                .ext_lst
                .iter()
                .flat_map(|l| &l.ext)
                .find_map(|e| e.dlbl_field_table.as_deref())
                .map(label_fields)
                .unwrap_or_default(),
            per_point: Arc::default(),
        },
    })
}

pub(super) fn legend(l: &c::Legend) -> ChartLegend<'_> {
    ChartLegend {
        position: legend_position(l.legend_pos.as_deref().and_then(|p| p.val.as_ref()))
            .unwrap_or(LegendPosition::B),
        overlay: flag(l.overlay.as_deref()),
        layout: manual_layout(l.layout.as_deref()),
        text_properties: l.tx_pr.as_deref(),
        look: ShapeLook::of(l.sp_pr.as_deref()),
        entries: l
            .legend_entry
            .iter()
            .filter_map(|e| {
                Some(ChartLegendEntry {
                    idx: unsigned(e.idx.as_deref())?,
                    delete: flag(e.delete.as_deref()),
                    text_properties: e.tx_pr.as_deref(),
                })
            })
            .collect(),
    }
}

pub(super) fn marker(m: &c::Marker) -> ChartMarker<'_> {
    ChartMarker {
        symbol: marker_symbol(m.symbol.as_deref().and_then(|s| s.val.as_ref())),
        size: m
            .size
            .as_deref()
            .and_then(|s| s.val)
            .and_then(|v| u32::try_from(v).ok()),
        look: m.sp_pr.as_deref().map(ShapeLook::from),
    }
}

/// Each `c:dPt` stating its `c:idx`, in order of their points, its solid fill's colour resolved
/// where the series `fills` anything. PowerPoint 16.114 for Mac drew no column for a point of no fill
/// in a series filled in a colour (`testing/powerpoint-probes/side-legend`).
pub(super) fn data_points<'a>(
    points: &'a [c::DPt],
    fills: bool,
    palette: &Palette,
) -> Result<Vec<ChartDataPoint<'a>>, ColorError> {
    let mut out = Vec::with_capacity(points.len());
    for p in points {
        let Some(idx) = unsigned(p.idx.as_deref()) else {
            continue;
        };
        let look = p.sp_pr.as_deref().map(ShapeLook::from);
        let color = match look.and_then(|look| look.fill) {
            Some(Fill::Solid(f)) if fills && f.choice.is_some() => Some(palette.solid(f, None)?),
            Some(Fill::None) if fills => Some(ResolvedColor::new(Rgb::new(0, 0, 0), 0.0)),
            _ => None,
        };
        out.push(ChartDataPoint {
            idx,
            color,
            formatted: p.sp_pr.is_some() || p.marker.is_some(),
            explosion: unsigned(p.explosion.as_deref()).map(f64::from),
            invert_if_negative: flag(p.invert_if_negative.as_deref()),
            inverted: inverted(point_inverted(p), palette)?,
            bubble_3d: flag(p.bubble3_d.as_deref()),
            marker: p.marker.as_deref().map(marker),
            bar_shape: None,
            picture_options: p.picture_options.as_deref().map(picture_options),
            look,
        });
    }
    out.sort_by_key(|point| point.idx);
    Ok(out)
}

/// The `c14:invertSolidFillFmt` the extensions of a point state.
fn point_inverted(point: &c::DPt) -> Option<&c14::InvertSolidFillFmt> {
    let list = point.ext_lst.as_deref()?;
    let mut content = list.ext.iter().flat_map(|ext| &ext.content);
    content.find_map(|content| match content {
        c::ExtensionContentChoice::InvertSolidFillFmt(format) => Some(&**format),
        _ => None,
    })
}

/// The colour of the solid fill `format` states.
pub(super) fn inverted(
    format: Option<&c14::InvertSolidFillFmt>,
    palette: &Palette,
) -> Result<Option<ResolvedColor>, ColorError> {
    let look = ShapeLook::of(format.and_then(|format| format.sp_pr.as_deref()));
    match look.fill {
        Some(Fill::Solid(fill)) if fill.choice.is_some() => palette.solid(fill, None).map(Some),
        _ => Ok(None),
    }
}

/// The error amounts a series states by point; a blank is none.
fn amounts(source: Option<&c::NumDataSource>) -> Vec<f64> {
    numbers(num_data(source))
        .into_iter()
        .map(|v| if v.is_nan() { 0.0 } else { v })
        .collect()
}

pub(super) fn error_bars(e: &c::ErrBars) -> ChartErrorBars<'_> {
    ChartErrorBars {
        direction: error_direction(e.err_dir.as_deref().and_then(|d| d.val.as_ref())),
        bar_type: error_bar_type(e.err_bar_type.as_deref().and_then(|t| t.val.as_ref())),
        value_type: error_value_type(e.err_val_type.as_deref().and_then(|t| t.val.as_ref())),
        no_end_cap: flag(e.no_end_cap.as_deref()),
        value: double(e.val.as_deref()),
        plus: amounts(e.plus.as_deref()),
        minus: amounts(e.minus.as_deref()),
        line: e.sp_pr.as_deref().and_then(|sp| sp.ln.as_deref()),
    }
}

pub(super) fn trendline(t: &c::Trendline) -> ChartTrendline<'_> {
    ChartTrendline {
        trendline_type: trendline_type(t.trendline_type.as_deref().and_then(|v| v.val.as_ref()))
            .unwrap_or_default(),
        period: t
            .period
            .as_deref()
            .and_then(|p| p.val)
            .and_then(|v| u32::try_from(v).ok()),
        name: held(t.name.as_deref()),
        order: t
            .order
            .as_deref()
            .and_then(|o| o.val)
            .and_then(|v| u32::try_from(v).ok()),
        forward: double(t.forward.as_deref()),
        backward: double(t.backward.as_deref()),
        intercept: double(t.intercept.as_deref()),
        display_r_squared: flag(t.disp_r_sqr.as_deref()),
        display_equation: flag(t.disp_eq.as_deref()),
        label: t.trendline_lbl.as_deref().map(|l| ChartTrendlineLabel {
            layout: manual_layout(l.layout.as_deref()),
            text: rich(l.tx.as_deref()),
            number_format: l.num_fmt.as_deref().map(number_format),
            text_properties: l.tx_pr.as_deref(),
            look: ShapeLook::of(l.sp_pr.as_deref()),
        }),
        line: t.sp_pr.as_deref().and_then(|sp| sp.ln.as_deref()),
    }
}

pub(super) fn chart_lines(l: &c::ChartLines) -> ChartLines<'_> {
    ChartLines {
        line: l.sp_pr.as_deref().and_then(|sp| sp.ln.as_deref()),
    }
}

pub(super) fn surface(s: &c::Surface) -> ChartSurface<'_> {
    ChartSurface {
        thickness: s
            .thickness
            .as_deref()
            .and_then(|t| t.val)
            .and_then(|t| u32::try_from(t.0).ok()),
        look: ShapeLook::of(s.sp_pr.as_deref()),
        picture_options: s.picture_options.as_deref().map(picture_options),
    }
}

fn up_down_bar(b: &c::UpDownBar) -> ChartSurface<'_> {
    ChartSurface {
        thickness: None,
        look: ShapeLook::of(b.sp_pr.as_deref()),
        picture_options: None,
    }
}

pub(super) fn up_down_bars(u: &c::UpDownBars) -> ChartUpDownBars<'_> {
    let bar = up_down_bar;
    ChartUpDownBars {
        gap_width: super::tokens::percent(u.gap_width.as_deref().and_then(|g| g.val)),
        up_bars: u.up_bars.as_deref().map(bar),
        down_bars: u.down_bars.as_deref().map(bar),
    }
}

pub(super) fn data_table(t: &c::DTable) -> ChartDataTable<'_> {
    ChartDataTable {
        show_horizontal_border: flag(t.show_horz_border.as_deref()),
        show_vertical_border: flag(t.show_vert_border.as_deref()),
        show_outline: flag(t.show_outline.as_deref()),
        show_legend_keys: flag(t.show_keys.as_deref()),
        line: t.sp_pr.as_deref().and_then(|sp| sp.ln.as_deref()),
        text_properties: t.tx_pr.as_deref(),
    }
}

/// A series' `c:shape`.
pub(super) fn shape(s: Option<&c::Shape>) -> Option<crate::chart::data::BarShape> {
    bar_shape(s.and_then(|s| s.val.as_ref()))
}

/// Each `c:bandFmt` stating its `c:idx`.
pub(super) fn band_formats(b: Option<&c::BandFmts>) -> Vec<ChartBandFormat<'_>> {
    b.map_or(&[][..], |b| &b.band_fmt[..])
        .iter()
        .filter_map(|band| {
            Some(ChartBandFormat {
                idx: unsigned(band.idx.as_deref())?,
                look: ShapeLook::of(band.sp_pr.as_deref()),
            })
        })
        .collect()
}

pub(super) fn view_3d(v: &c::View3D) -> ChartView3d {
    let whole =
        |p: Option<typecore_ooxml::value::WholePercent>| p.and_then(|p| u32::try_from(p.0).ok());
    ChartView3d {
        rotation_x: v
            .rot_x
            .as_deref()
            .and_then(|r| r.val)
            .and_then(|r| i32::try_from(r).ok()),
        rotation_y: v
            .rot_y
            .as_deref()
            .and_then(|r| r.val)
            .and_then(|r| u32::try_from(r).ok()),
        depth_percent: whole(v.depth_percent.as_deref().and_then(|d| d.val)),
        right_angle_axes: flag(v.r_ang_ax.as_deref()),
        perspective: v
            .perspective
            .as_deref()
            .and_then(|p| p.val)
            .and_then(|p| u32::try_from(p).ok()),
        height_percent: whole(v.h_percent.as_deref().and_then(|h| h.val)),
    }
}

#[cfg(test)]
mod tests {
    use typecore_ooxml::read_fragment;

    use super::data_labels;
    use crate::schema::c;

    const NS: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:c15="http://schemas.microsoft.com/office/drawing/2012/chart""#;

    /// Whether labels stating `own` and, in the extension of 2012, `extended` show leader lines, and
    /// whether they state the look of those.
    fn led(own: &str, extended: &str) -> (Option<bool>, bool) {
        let labels = format!(
            r#"<c:dLbls {NS}><c:showVal val="1"/>{own}<c:extLst><c:ext uri="{{CE6537A1-D6FC-4f65-9D91-7224C49458BB}}">{extended}</c:ext></c:extLst></c:dLbls>"#
        );
        let labels: c::DLbls = read_fragment(labels.as_bytes()).expect("the labels");
        let read = data_labels(&labels);
        (read.show_leader_lines, read.leader_lines.is_some())
    }

    #[test]
    fn the_extension_of_2012_states_the_leader_lines_of_any_chart() {
        let lines = r#"<c15:leaderLines><c:spPr><a:ln w="12700"/></c:spPr></c15:leaderLines>"#;
        let on = r#"<c15:showLeaderLines val="1"/>"#;
        assert_eq!(led("", ""), (None, false));
        assert_eq!(led("", on), (Some(true), false));
        assert_eq!(led("", &format!("{on}{lines}")), (Some(true), true));
        let own = r#"<c:showLeaderLines val="0"/>"#;
        assert_eq!(led(own, on), (Some(true), false));
        assert_eq!(led(own, ""), (Some(false), false));
        let own = r#"<c:showLeaderLines val="1"/><c:leaderLines/>"#;
        assert_eq!(led(own, ""), (Some(true), true));
    }
}
