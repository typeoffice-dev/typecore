//! Data labels: the settings in force at a point, the text they compose, and where the
//! label and its leader line stand.

use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::{Affine, Group, Item, PathBuilder};
use typecore_model::chart::{
    ChartData, ChartDataLabel, ChartDataLabels, ChartSeries, ChartType, LabelField, LabelPosition,
    ManualLayout, NumberFormat,
};
use typecore_model::schema::a;
use typecore_text::chart::ChartText;
use typecore_text::drawn::label::Anchor;

use super::colors::text_body_text_with;
use super::label_key::LabelKey;
use super::values::value_text;
use crate::chart::context::Chart;
use crate::chart::label_place::{Host, LabelGeom, place};
use crate::chart::paint::{line_or, segment};
use crate::chart::scale::{AxisScale, Rect, resolve_layout};
use crate::chart::text::{body_turn, measured};
use crate::error::RenderError;

/// Whether a point's label standing `ratio` of the way along its value axis is left out:
/// `c:showDLblsOverMax` off hides a label whose place on its point is past the axis's
/// maximum ([`label_anchor`]).
///
/// PowerPoint 16.114 for Mac drew the labels of columns of 30, 26 and 22 under a maximum of
/// 20 above the plot when the chart stated the flag on or left it out, and left exactly
/// those labels out under `val="0"`, a line's points alike. Of stacked columns under a
/// maximum of 30 labelled in their middles it left out the one segment whose middle stood
/// past 30 and kept two segments that reached past it from below their middles
/// (`testing/powerpoint-probes/chart-3d`, `flags`).
/// `ratio` is the label's place along `scale` as [`AxisScale::ratio`] measures it, so the
/// maximum is the far end of an axis running `minMax` and the near end of one running
/// `maxMin`.
pub(crate) fn hidden_over_max(chart: &ChartData<'_>, scale: &AxisScale, ratio: f64) -> bool {
    /// How far past the axis's end a label stands before it is over the maximum, as a share
    /// of the axis: a label at the maximum is kept.
    const PAST: f64 = 1e-9;
    let past = if scale.reverse {
        ratio < -PAST
    } else {
        ratio > 1.0 + PAST
    };
    chart.show_data_labels_over_max == Some(false) && past
}

/// The value at which a bar's label stands along its axis, the bar running from `base` to
/// `tip`: its middle under `ctr` (a stacked bar's default), its base under `inBase`, its
/// end otherwise.
pub(crate) fn label_anchor(
    position: Option<LabelPosition>,
    stacked: bool,
    base: f64,
    tip: f64,
) -> f64 {
    match position {
        Some(LabelPosition::InBase) => base,
        Some(LabelPosition::Ctr) => f64::midpoint(base, tip),
        None if stacked => f64::midpoint(base, tip),
        _ => tip,
    }
}

/// Chart-level and series-level data label settings merged, or `None` where neither side
/// states any.
pub(crate) fn resolve_series_data_labels<'e>(
    chart: &Chart<'_, 'e>,
    series: &ChartSeries<'e>,
) -> Option<ChartDataLabels<'e>> {
    if chart.data_labels.is_none() && series.data_labels.is_none() {
        return None;
    }
    let chart_lbl = chart.data_labels.clone().unwrap_or_default();
    let series_lbl = series.data_labels.clone().unwrap_or_default();
    // `c:delete val="1"` on the series is how a series turns off the labels the chart level
    // switched on.
    if series_lbl.delete == Some(true) {
        return None;
    }
    // `c:numFmt sourceLinked="1"` says the label follows the source cell, and the cached
    // `c:formatCode` on the series is that cell's own format.
    let stated_format = series_lbl.number_format.or(chart_lbl.number_format);
    let cached = || {
        series.value_format.as_ref().map(|code| NumberFormat {
            format_code: code.clone(),
            source_linked: Some(true),
        })
    };
    let number_format = match stated_format {
        Some(fmt) if fmt.source_linked == Some(true) => cached().or(Some(fmt)),
        Some(fmt) => Some(fmt),
        None => cached(),
    };
    Some(ChartDataLabels {
        show_value: series_lbl.show_value.or(chart_lbl.show_value),
        show_category_name: series_lbl
            .show_category_name
            .or(chart_lbl.show_category_name),
        show_series_name: series_lbl.show_series_name.or(chart_lbl.show_series_name),
        show_percent: series_lbl.show_percent.or(chart_lbl.show_percent),
        show_legend_key: series_lbl.show_legend_key.or(chart_lbl.show_legend_key),
        position: series_lbl.position.or(chart_lbl.position),
        // A pie's or doughnut's labels that state no separator put each part on a line of
        // its own: PowerPoint 16.113 for Mac drew "Alpha" over "24%" for a pie showing both
        // (`chart-text.pptx` slide 12).
        separator: series_lbl.separator.or(chart_lbl.separator).or_else(|| {
            matches!(chart.chart_type, ChartType::Pie | ChartType::Doughnut)
                .then(|| "\n".to_owned())
        }),
        show_bubble_size: series_lbl.show_bubble_size.or(chart_lbl.show_bubble_size),
        show_leader_lines: series_lbl.show_leader_lines.or(chart_lbl.show_leader_lines),
        leader_lines: series_lbl.leader_lines.or(chart_lbl.leader_lines),
        number_format,
        // `c:dLbl` normally sits under the series, and a chart-level one applies to every
        // series that states none of its own.
        per_point: if series_lbl.per_point.is_empty() {
            chart_lbl.per_point
        } else {
            series_lbl.per_point
        },
        // A series' `c:txPr` draws its labels, else the chart level's.
        text_properties: series_lbl.text_properties.or(chart_lbl.text_properties),
        look: typecore_model::chart::ShapeLook {
            fill: series_lbl.look.fill.or(chart_lbl.look.fill),
            line: series_lbl.look.line.or(chart_lbl.look.line),
            effects: None,
        },
        delete: None,
        show_range: series_lbl.show_range.or(chart_lbl.show_range),
        fields: if series_lbl.fields.is_empty() {
            chart_lbl.fields
        } else {
            series_lbl.fields
        },
    })
}

/// What one point's label says and where it sits, after the `c:dLbl` naming the point has
/// overridden the series' settings.
#[derive(Debug, Clone)]
pub(crate) struct PointLabel<'e> {
    pub labels: ChartDataLabels<'e>,
    /// The rich text the document typed in place of the parts the label shows.
    pub body: Option<&'e a::TextBody>,
    /// The cached texts of the cell fields that text may name: the point's own
    /// `c15:dlblFieldTable`, then its series'.
    pub fields: Vec<LabelField>,
    /// The point's text from the series' label range, where the label shows it.
    pub range: Option<String>,
    /// The point's text in the series' label range: `None` where the series states no
    /// range, `Some(None)` where its cache leaves the point out.
    pub cell: Option<Option<String>>,
    /// Where the label was dragged to.
    pub layout: Option<ManualLayout>,
}

/// What a point's label may say: its value, its category, its series' name, its share of a
/// pie, its bubble's size and a scatter or bubble point's x value.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct PointFacts<'a> {
    pub value: f64,
    pub category: Option<&'a str>,
    pub series_name: Option<&'a str>,
    pub percent: Option<f64>,
    pub bubble_size: Option<f64>,
    pub x: Option<f64>,
}

impl PointLabel<'_> {
    /// The label's text: its own rich text with its fields filled from `facts`, else the
    /// parts it shows; `None` when it shows nothing.
    ///
    /// PowerPoint 16.114 for Mac filled the fields of a point's own rich text from the chart
    /// rather than from the text they store (`testing/powerpoint-probes/undrawn-parts`,
    /// `labels-range` and `fields-*`): a field the label's `c15:dlblFieldTable` names with
    /// that table's cached text; `CELLRANGE` with the point's range text, with nothing where
    /// the range's cache leaves the point out and with `[CELLRANGE]` where the series states
    /// no range; `VALUE`, `SERIESNAME` and `CATEGORYNAME` with the value, the series name and
    /// the category, a scatter's or a bubble's category being its x value; `PERCENTAGE` with a
    /// slice's share, `BUBBLESIZE` with a bubble's size and `XVALUE` and `YVALUE` with a
    /// scatter's or a bubble's x and y; and a field the chart has no value for with its type
    /// in brackets (`[PERCENTAGE]` on a column, `[BUBBLESIZE]` on a column or a scatter).
    pub(crate) fn text(&self, facts: &PointFacts<'_>) -> Option<String> {
        let Some(body) = self.body else {
            return compose_point_label(
                Some(&self.labels),
                self.range.as_deref(),
                facts.value,
                facts.category,
                facts.series_name,
                facts.percent,
                facts.bubble_size,
            );
        };
        let format_code = self
            .labels
            .number_format
            .as_ref()
            .map(|f| f.format_code.as_str());
        Some(text_body_text_with(body, |field: &a::TextField| {
            if let Some(found) = self
                .fields
                .iter()
                .find(|f| field.id.as_deref() == Some(f.id.as_str()))
            {
                return Some(found.text.clone());
            }
            let kind = field.type_.as_deref()?;
            let filled = match kind {
                "CELLRANGE" => self
                    .cell
                    .as_ref()
                    .map(|cell| cell.clone().unwrap_or_default()),
                "VALUE" => Some(value_text(facts.value, format_code)),
                "SERIESNAME" => facts.series_name.map(str::to_owned),
                "CATEGORYNAME" => facts
                    .category
                    .map(str::to_owned)
                    .or_else(|| facts.x.map(|x| value_text(x, None))),
                "PERCENTAGE" => facts.percent.map(percent_text),
                "BUBBLESIZE" => facts.bubble_size.map(|b| value_text(b, format_code)),
                "XVALUE" => facts.x.map(|x| value_text(x, None)),
                "YVALUE" => facts.x.map(|_| value_text(facts.value, format_code)),
                _ => return None,
            };
            Some(filled.unwrap_or_else(|| format!("[{kind}]")))
        }))
    }
}

/// The label of point `idx` of `series`, or `None` where it draws none: the series draws
/// none, or the point's own `c:dLbl c:delete val="1"` suppresses it.
///
/// A label following its source's format takes the point's own `@formatCode` where its
/// cache states one: PowerPoint 16.114 for Mac drew a point cached with `0.00%` as
/// `3000.00%` among labels in `General` (`testing/powerpoint-probes/not-drawn`,
/// `same-chart-point-format`).
///
/// A label stating `c15:showDataLabelsRange` shows the point's text from the series'
/// `c15:datalabelsRange` cache, and a point the cache leaves out shows none of it.
/// PowerPoint 16.114 for Mac drew the range text first, before the series name, the
/// category and the value and parted from them by the separator, and drew nothing for the
/// range of a series whose labels do not state the flag (`testing/powerpoint-probes/
/// undrawn-parts`, `labels-range`).
pub(crate) fn resolve_point_label<'e>(
    labels: Option<&ChartDataLabels<'e>>,
    series: &ChartSeries<'_>,
    idx: u32,
) -> Option<PointLabel<'e>> {
    let labels = labels?;
    let over = labels.per_point.iter().find(|l| l.idx == idx);
    let mut merged = match over {
        None => labels.clone(),
        Some(over) if over.labels.delete == Some(true) => return None,
        Some(over) => merge_point_label(labels, over),
    };
    let own = series
        .point_formats
        .get(idx as usize)
        .and_then(Option::as_ref);
    if let (Some(format), Some(code)) = (merged.number_format.as_mut(), own)
        && format.source_linked == Some(true)
    {
        format.format_code.clone_from(code);
    }
    let cell = series
        .label_range
        .as_ref()
        .map(|range| range.get(idx as usize).cloned().flatten());
    let range = cell
        .clone()
        .flatten()
        .filter(|_| merged.show_range == Some(true));
    let fields = over
        .map_or(&[][..], |o| o.labels.fields.as_slice())
        .iter()
        .chain(&labels.fields)
        .cloned()
        .collect();
    Some(PointLabel {
        labels: merged,
        body: over.and_then(|o| o.text),
        fields,
        range,
        cell,
        layout: over.and_then(|o| o.layout),
    })
}

/// The series' settings with this point's `c:dLbl` on top.
fn merge_point_label<'e>(
    base: &ChartDataLabels<'e>,
    over: &ChartDataLabel<'e>,
) -> ChartDataLabels<'e> {
    let o = &over.labels;
    ChartDataLabels {
        show_value: o.show_value.or(base.show_value),
        show_category_name: o.show_category_name.or(base.show_category_name),
        show_series_name: o.show_series_name.or(base.show_series_name),
        show_percent: o.show_percent.or(base.show_percent),
        show_legend_key: o.show_legend_key.or(base.show_legend_key),
        position: o.position.or(base.position),
        separator: o.separator.clone().or_else(|| base.separator.clone()),
        show_bubble_size: o.show_bubble_size.or(base.show_bubble_size),
        show_leader_lines: o.show_leader_lines.or(base.show_leader_lines),
        leader_lines: o.leader_lines.or(base.leader_lines),
        number_format: o
            .number_format
            .clone()
            .or_else(|| base.number_format.clone()),
        text_properties: o.text_properties.or(base.text_properties),
        look: typecore_model::chart::ShapeLook {
            fill: o.look.fill.or(base.look.fill),
            line: o.look.line.or(base.look.line),
            effects: None,
        },
        delete: None,
        show_range: o.show_range.or(base.show_range),
        fields: Vec::new(),
        per_point: Vec::new(),
    }
}

/// A share as a label shows it: a whole percent.
fn percent_text(share: f64) -> String {
    format!("{}%", (share * 100.0).round() as i64)
}

/// A data label's text from the point's range text, the settings in force and its value, category,
/// series name, percent and bubble size; `None` when nothing is shown.
pub(crate) fn compose_point_label(
    labels: Option<&ChartDataLabels<'_>>,
    range: Option<&str>,
    value: f64,
    category: Option<&str>,
    series_name: Option<&str>,
    percent: Option<f64>,
    bubble_size: Option<f64>,
) -> Option<String> {
    let labels = labels?;
    let sep = labels.separator.as_deref().unwrap_or(", ");
    let format_code = labels
        .number_format
        .as_ref()
        .map(|f| f.format_code.as_str());
    let mut parts: Vec<String> = Vec::new();
    if let Some(range) = range.filter(|r| !r.is_empty()) {
        parts.push(range.to_owned());
    }
    if labels.show_series_name.unwrap_or(false)
        && let Some(name) = series_name.filter(|n| !n.is_empty())
    {
        parts.push(name.to_string());
    }
    if labels.show_category_name.unwrap_or(false)
        && let Some(cat) = category.filter(|c| !c.is_empty())
    {
        parts.push(cat.to_string());
    }
    if labels.show_value.unwrap_or(false) {
        parts.push(value_text(value, format_code));
    }
    if labels.show_percent.unwrap_or(false)
        && let Some(pct) = percent
    {
        parts.push(percent_text(pct));
    }
    if labels.show_bubble_size.unwrap_or(false)
        && let Some(size) = bubble_size
    {
        parts.push(value_text(size, format_code));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(sep))
    }
}

/// A leader line's colour and width where `c:leaderLines` states none: black at 0.5 pt, as
/// PowerPoint 16.113 for Mac drew a pie's (`chart-text.pptx` slide 13); the leader line of
/// a label of any other chart grey at 0.75 px.
const LEADER_LINE: Rgb = Rgb::new(0, 0, 0);
const LEADER_LINE_PX: f64 = 0.67;
const OTHER_LEADER_LINE: Rgb = Rgb::new(0xA6, 0xA6, 0xA6);
const OTHER_LEADER_LINE_PX: f64 = 0.75;
/// From the level stroke's end to the label's text, px.
const LEADER_LABEL_GAP: f64 = 2.0;
/// The length of the level stroke, px.
const LEADER_TAIL: f64 = 6.1;
/// How far under the middle of the label's box the level stroke runs, px.
const LEADER_LEVEL_DROP: f64 = 2.8;
/// How far across a ring's width a leader line starts from its inner edge.
const LEADER_RING_SHARE: f64 = 0.3;

/// How close a label's box may stand to the chart frame's edge, px.
const LABEL_FRAME_MARGIN: f64 = 1.5;

/// The share of the chart's width a label's line may take before it wraps, less
/// [`LABEL_WRAP_MARGIN`] px.
const LABEL_WRAP_SHARE: f64 = 0.2;
const LABEL_WRAP_MARGIN: f64 = 5.0;

/// From a label's text box to the box a fill or an outline draws, px: 4 each side, 2.65
/// above and 1.35 below (`chart-text.pptx` slide 14).
const LABEL_BOX_PAD_X: f64 = 4.0;
const LABEL_BOX_PAD_TOP: f64 = 2.65;
const LABEL_BOX_PAD_BOTTOM: f64 = 1.35;

/// `line` broken after the last space that keeps each piece within `limit` px; a word wider
/// than that stays whole on a line of its own.
fn wrap_label_line(line: &str, limit: f64, measure: &dyn Fn(&str) -> f64) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in line.split(' ') {
        let candidate = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if current.is_empty() || measure(&candidate) <= limit {
            current = candidate;
        } else {
            out.push(std::mem::take(&mut current));
            word.clone_into(&mut current);
        }
    }
    out.push(current);
    out
}

/// The leader line from a moved label's default place back to its mark: a slice's
/// two-stroke line, or a straight one for any other mark.
fn leader_line(
    chart: &Chart<'_, '_>,
    label: &PointLabel<'_>,
    host: Host,
    geom: &LabelGeom,
    from_default: (f64, f64),
    to_placed: (f64, f64),
    centre: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let leader = label.labels.leader_lines.as_ref();
    let (colour, width) = if matches!(host, Host::Slice { .. }) {
        (LEADER_LINE, LEADER_LINE_PX)
    } else {
        (OTHER_LEADER_LINE, OTHER_LEADER_LINE_PX)
    };
    let stated = chart.env.drawn_outline(leader.and_then(|l| l.line))?;
    let line = line_or(stated.as_ref(), ResolvedColor::opaque(colour), width);
    let path = if let Host::Slice {
        cx,
        cy,
        inner,
        outer,
        mid,
        ..
    } = host
    {
        // A slice's leader line runs from the slice to the label's near edge in two
        // strokes: out from the slice (from its rim, or from a third of the way across a
        // ring) to a point [`LEADER_TAIL`] short of the label, then level into it
        // (`chart-text.pptx` slide 13).
        let from_r = if inner > 0.0 {
            inner + LEADER_RING_SHARE * (outer - inner)
        } else {
            outer
        };
        let from = (cx + from_r * libm::cos(mid), cy + from_r * libm::sin(mid));
        let right = centre.0 > from.0;
        let edge = if right {
            centre.0 - geom.width / 2.0 - LEADER_LABEL_GAP
        } else {
            centre.0 + geom.width / 2.0 + LEADER_LABEL_GAP
        };
        let elbow = if right {
            edge - LEADER_TAIL
        } else {
            edge + LEADER_TAIL
        };
        let level = centre.1 + LEADER_LEVEL_DROP;
        PathBuilder::new()
            .move_to(from.0, from.1)
            .line_to(elbow, level)
            .line_to(edge, level)
            .finish()?
    } else {
        segment(from_default.0, from_default.1, to_placed.0, to_placed.1)?
    };
    Ok(chart
        .env
        .path_item(path, None, line.as_ref())?
        .into_iter()
        .collect())
}

/// One point's label at `host`, where its `c:dLblPos` puts it ([`place`]), honouring the
/// `c:layout` that moved it and drawing the leader line back to its point when
/// `c:showLeaderLines` is on.
pub(crate) fn point_label(
    chart: &Chart<'_, '_>,
    label: &PointLabel<'_>,
    text: &str,
    (host, key_color): (Host, ResolvedColor),
    chart_size: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let body = label.labels.text_properties;
    let mut look = chart.body_look(body)?;
    look.face = Some(chart.body_face(body));
    let look = measured(&look);
    let measure = |line: &str| chart.measure(&look, line);
    // A label wraps where its line would pass a fifth of the chart's width less 5 px:
    // PowerPoint 16.113 for Mac broke "Sales / Alpha / 30" and "Delta; 36; 29%" in a
    // 400 px frame (80 px) and kept "Sales / Beta /" (74.5 px) whole
    // (`chart-text.pptx` slide 12).
    let limit = LABEL_WRAP_SHARE * chart_size.0 - LABEL_WRAP_MARGIN;
    let lines: Vec<String> = text
        .split('\n')
        .flat_map(|raw| wrap_label_line(raw, limit, &measure))
        .collect();
    let text_width = lines.iter().map(|line| measure(line)).fold(0.0, f64::max);
    let key =
        (label.labels.show_legend_key == Some(true)).then(|| LabelKey::of(look.size_pt, key_color));
    let width = key.map_or(text_width, |k| k.box_width(text_width));
    let turn = body_turn(body);
    let geom = LabelGeom::new(
        width,
        crate::chart::common::pt_px(look.size_pt),
        (look.face.as_deref(), look.ea_face.as_deref()),
        turn,
        chart.measurer(),
    )
    .with_lines(lines.len());
    let at = place(&host, label.labels.position, &geom);
    let placed = resolve_layout(
        label.layout.as_ref(),
        chart_size.0,
        chart_size.1,
        Rect {
            x: at.x,
            y: at.y,
            w: 0.0,
            h: 0.0,
        },
    );
    let moved = (placed.x - at.x).abs() > 0.5 || (placed.y - at.y).abs() > 0.5;
    // A label stays inside the chart's frame: PowerPoint 16.113 for Mac kept the box of a
    // label dragged past the bottom 1.5 px from it (`chart-text.pptx` slide 13).
    let (box_w, box_h) = geom.extent();
    let keep = |centre: f64, half: f64, frame: f64| {
        let (lo, hi) = (LABEL_FRAME_MARGIN + half, frame - LABEL_FRAME_MARGIN - half);
        if lo <= hi {
            centre.clamp(lo, hi)
        } else {
            centre
        }
    };
    let target = (at.centre.0 + placed.x - at.x, at.centre.1 + placed.y - at.y);
    let (dx, dy) = (
        keep(target.0, box_w / 2.0, chart_size.0) - at.centre.0,
        keep(target.1, box_h / 2.0, chart_size.1) - at.centre.1,
    );
    let (px, py) = (at.x + dx, at.y + dy);
    let centre = (at.centre.0 + dx, at.centre.1 + dy);
    let mut out = Vec::new();
    if moved && label.labels.show_leader_lines.unwrap_or(false) {
        out.extend(leader_line(
            chart,
            label,
            host,
            &geom,
            (at.x, at.y),
            (px, py),
            centre,
        )?);
    }
    let turned = geom.turn.abs() > f64::EPSILON;
    if label.labels.look.fill.is_some() || label.labels.look.line.is_some() {
        // The box of a label with a fill or an outline is its text's line box grown 4 px
        // each side and 2.65 over and 1.35 under, turned with the text.
        let rows = lines.len() as f64;
        let rect = Rect {
            x: centre.0 - (geom.width + 2.0 * LABEL_BOX_PAD_X) / 2.0,
            y: centre.1 - geom.pitch() * rows / 2.0 - LABEL_BOX_PAD_TOP,
            w: geom.width + 2.0 * LABEL_BOX_PAD_X,
            h: geom.pitch() * rows + LABEL_BOX_PAD_TOP + LABEL_BOX_PAD_BOTTOM,
        };
        let (fill, outline) = chart.env.look(&label.labels.look)?;
        if let Some(boxed) = chart
            .env
            .stated_rect(fill.as_ref(), outline.as_ref(), rect, 0.0)?
        {
            if turned {
                let mut group = Group::new(vec![boxed]);
                group.transform = Affine::rotate(geom.turn, centre.0, centre.1);
                out.push(Item::Group(group));
            } else {
                out.push(boxed);
            }
        }
    }
    // Lines of a label sit centred on its box: a left or right anchored label's lines
    // centre on the middle of its widest line.
    let mut words = Vec::new();
    let (anchor, x) = if let Some(key) = key {
        let left = LabelKey::box_left(at.anchor, px, geom.width);
        words.extend(key.draw(chart, left, centre.1)?);
        let text_left = key.text_left(left);
        if lines.len() > 1 {
            (Anchor::Middle, text_left + text_width / 2.0)
        } else {
            (Anchor::Start, text_left)
        }
    } else if lines.len() > 1 {
        let mid = match at.anchor {
            Anchor::Start => px + geom.width / 2.0,
            Anchor::End => px - geom.width / 2.0,
            Anchor::Middle => px,
        };
        (Anchor::Middle, mid)
    } else {
        (at.anchor, px)
    };
    let turn = turned.then_some((geom.turn, centre.0, centre.1));
    if let Some((angle, cx, cy)) = turn.filter(|_| !words.is_empty()) {
        let mut group = Group::new(std::mem::take(&mut words));
        group.transform = Affine::rotate(angle, cx, cy);
        out.push(Item::Group(group));
    }
    out.extend(words);
    for (i, line) in lines.iter().enumerate() {
        if line.is_empty() {
            continue;
        }
        let text = ChartText {
            lines: vec![vec![look.run(line.as_str())]],
        };
        out.extend(chart.text(&text, (x, py + i as f64 * geom.pitch()), anchor, turn)?);
    }
    Ok(out)
}
