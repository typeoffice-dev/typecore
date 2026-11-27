//! The order PowerPoint draws a chart's parts in, read from the PDF paths of
//! `testing/powerpoint-probes/chart-plot-area`'s `combo-order`, `label-order`, `second-cat`,
//! `scatter-stock` and `line-labels` documents: each page's chart is written again as
//! `make_decks.py` wrote it, drawn, and its paths, named by their colours, compared in order
//! with the paths of the PDF.

use serde_json::Value;

use crate::chart::rig::{Rig, paths};

pub(super) const READINGS: &str =
    include_str!("../../../../../testing/powerpoint-probes/chart-plot-area/readings.json");

/// The probe frame, px.
pub(super) const W: f64 = 864.0;
pub(super) const H: f64 = 384.0;

const NS: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
const CATEGORIES: &str = r#"<c:cat><c:strRef><c:f>Sheet1!$A$2:$A$5</c:f><c:strCache><c:ptCount val="4"/><c:pt idx="0"><c:v>Q1</c:v></c:pt><c:pt idx="1"><c:v>Q2</c:v></c:pt><c:pt idx="2"><c:v>Q3</c:v></c:pt><c:pt idx="3"><c:v>Q4</c:v></c:pt></c:strCache></c:strRef></c:cat>"#;
const TICKS: &str =
    r#"<c:majorTickMark val="cross"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>"#;
const GRID: &str = r#"<c:majorGridlines><c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>"#;
const LABELS: &str = r#"<c:dLbls><c:spPr><a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill><a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></c:spPr><c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>"#;

/// The names the probe's colours stand for: the axis lines, the second pair's value axis
/// line and category axis line, the gridlines, the columns, the areas, the line, the data
/// labels (yellow, and gold and pink for a second and third series'), and the markers.
const NAMES: [(&str, [u8; 3]); 11] = [
    ("axis", [0xFF, 0x00, 0x00]),
    ("second-axis", [0xFF, 0x80, 0x00]),
    ("second-cat", [0x80, 0x80, 0x00]),
    ("grid", [0x00, 0x00, 0xFF]),
    ("green", [0x00, 0xB0, 0x50]),
    ("violet", [0x70, 0x30, 0xA0]),
    ("cyan", [0x00, 0xB0, 0xF0]),
    ("label", [0xFF, 0xFF, 0x00]),
    ("gold", [0xFF, 0xC0, 0x00]),
    ("pink", [0xFF, 0x66, 0xCC]),
    ("marker", [0xC0, 0x00, 0x00]),
];

fn name_of(rgb: [u8; 3]) -> Option<&'static str> {
    NAMES.iter().find(|(_, c)| *c == rgb).map(|(n, _)| *n)
}

/// `names` with each run of one name kept once.
fn runs(names: impl IntoIterator<Item = &'static str>) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for n in names {
        if out.last() != Some(&n) {
            out.push(n);
        }
    }
    out
}

/// The named paths of one reading in the PDF's order; the page's white fills and the
/// labels' black borders name nothing.
fn read_order(slide: &Value) -> Vec<&'static str> {
    let mut drawn: Vec<(i64, [u8; 3])> = slide["raw"]["paths"]
        .as_array()
        .expect("paths")
        .iter()
        .filter_map(|p| {
            let colour = if p["fill"].is_null() {
                &p["stroke"]
            } else {
                &p["fill"]
            };
            let c = colour.as_array()?;
            let rgb = [0, 1, 2].map(|i| (c[i].as_f64().expect("a channel") * 255.0).round() as u8);
            Some((p["seq"].as_i64().expect("a place in the stream"), rgb))
        })
        .collect();
    drawn.sort_by_key(|(seq, _)| *seq);
    runs(drawn.into_iter().filter_map(|(_, rgb)| name_of(rgb)))
}

/// The named paths the renderer draws for `xml`, in order.
fn drawn_order(xml: &str) -> Vec<&'static str> {
    let space = Rig::chart_space(xml);
    let rig = Rig::default();
    let data = rig.read(&space);
    runs(paths(&rig.draw(&data, W, H)).iter().filter_map(|d| {
        let colour = d.fill.or_else(|| d.stroke.map(|(c, _)| c))?;
        name_of([colour.rgb.r, colour.rgb.g, colour.rgb.b])
    }))
}

fn ser(i: usize, look: &str, extra: &str, values: [u32; 4], tail: &str) -> String {
    let col = ["B", "C"][i];
    let pts: String = values
        .iter()
        .enumerate()
        .map(|(j, v)| format!(r#"<c:pt idx="{j}"><c:v>{v}</c:v></c:pt>"#))
        .collect();
    format!(
        r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:strRef><c:f>Sheet1!${col}$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>S{n}</c:v></c:pt></c:strCache></c:strRef></c:tx>{look}{extra}{CATEGORIES}<c:val><c:numRef><c:f>Sheet1!${col}$2:${col}$5</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="4"/>{pts}</c:numCache></c:numRef></c:val>{tail}</c:ser>"#,
        n = i + 1
    )
}

fn axis_line(rgb: &str) -> String {
    format!(
        r#"<c:spPr><a:ln w="50800"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></a:ln></c:spPr>"#
    )
}

fn filled(rgb: &str) -> String {
    format!(
        r#"<c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr>"#
    )
}

fn stroked(rgb: &str, w: u32) -> String {
    format!(
        r#"<c:spPr><a:ln w="{w}" cap="flat"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></a:ln></c:spPr><c:marker><c:symbol val="none"/></c:marker>"#
    )
}

/// The first pair of axes, its value axis crossing `between`.
fn first_pair(between: &str) -> String {
    format!(
        r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/>{TICKS}{line}<c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="l"/>{GRID}<c:numFmt formatCode="General" sourceLinked="1"/>{TICKS}{line}<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="{between}"/><c:majorUnit val="10"/></c:valAx>"#,
        line = axis_line("FF0000")
    )
}

fn space(plots: &str, axes: &str) -> String {
    format!(
        r#"<c:chartSpace {NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>{plots}{axes}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>"#
    )
}

fn ids(axes: (u32, u32)) -> String {
    format!(r#"<c:axId val="{}"/><c:axId val="{}"/>"#, axes.0, axes.1)
}

/// `make_decks.py`'s `combo_chart` for `spec`.
fn combo_chart(spec: &Value) -> String {
    let kinds = spec["kinds"].as_array().expect("kinds");
    let secondary = spec["secondary"].as_bool().expect("a pair");
    let group = |i: usize, kind: &str, axes: (u32, u32)| match kind {
        "col" => format!(
            r#"<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{}<c:gapWidth val="150"/>{}</c:barChart>"#,
            ser(
                i,
                &filled("00B050"),
                r#"<c:invertIfNegative val="0"/>"#,
                [18, 24, 21, 30],
                ""
            ),
            ids(axes)
        ),
        "line" => format!(
            r#"<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{}<c:marker val="1"/>{}</c:lineChart>"#,
            ser(
                i,
                &stroked("00B0F0", 76200),
                "",
                [0, 0, 30, 0],
                r#"<c:smooth val="0"/>"#
            ),
            ids(axes)
        ),
        _ => format!(
            r#"<c:areaChart><c:grouping val="standard"/><c:varyColors val="0"/>{}{}</c:areaChart>"#,
            ser(i, &filled("7030A0"), "", [12, 20, 26, 16], ""),
            ids(axes)
        ),
    };
    let kind = |i: usize| kinds[i].as_str().expect("a kind");
    let plots =
        group(0, kind(0), (1, 2)) + &group(1, kind(1), if secondary { (3, 4) } else { (1, 2) });
    let mut axes = first_pair("between");
    if let Some(side) = spec["second_cat"].as_str() {
        axes.push_str(&format!(
            r#"<c:catAx><c:axId val="3"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="{side}"/>{TICKS}{}<c:crossAx val="4"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="4"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="r"/><c:numFmt formatCode="General" sourceLinked="1"/>{TICKS}{}<c:crossAx val="3"/><c:crosses val="max"/><c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx>"#,
            axis_line("808000"),
            axis_line("FF8000")
        ));
    } else if secondary {
        axes.push_str(&format!(
            r#"<c:catAx><c:axId val="3"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="b"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="4"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="4"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="r"/><c:numFmt formatCode="General" sourceLinked="1"/>{TICKS}{}<c:crossAx val="3"/><c:crosses val="max"/><c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx>"#,
            axis_line("FF8000")
        ));
    }
    space(&plots, &axes)
}

/// `make_decks.py`'s `labelled_chart` for `spec`.
fn labelled_chart(spec: &Value) -> String {
    let kind = spec["kind"].as_str().expect("a kind");
    let line = kind == "line";
    let count = if matches!(kind, "area" | "line" | "area-midcat") {
        1
    } else {
        2
    };
    let values = [[2, 3, 2, 3], [3, 2, 3, 2]];
    let colours = ["00B050", "00B0F0"];
    let sers: String = (0..count)
        .map(|i| {
            if line {
                ser(
                    i,
                    &stroked(colours[i], 28575),
                    LABELS,
                    values[i],
                    r#"<c:smooth val="0"/>"#,
                )
            } else {
                let inv = if kind == "col" {
                    r#"<c:invertIfNegative val="0"/>"#
                } else {
                    ""
                };
                ser(
                    i,
                    &filled(colours[i]),
                    &format!("{inv}{LABELS}"),
                    values[i],
                    "",
                )
            }
        })
        .collect();
    let axes = ids((1, 2));
    let plot = match kind {
        "col" => format!(
            r#"<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{sers}<c:gapWidth val="150"/>{axes}</c:barChart>"#
        ),
        "line" => format!(
            r#"<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{sers}<c:marker val="1"/>{axes}</c:lineChart>"#
        ),
        _ => {
            let grouping = if kind == "stacked-area" {
                "stacked"
            } else {
                "standard"
            };
            format!(
                r#"<c:areaChart><c:grouping val="{grouping}"/><c:varyColors val="0"/>{sers}{axes}</c:areaChart>"#
            )
        }
    };
    let between = if kind == "area-midcat" {
        "midCat"
    } else {
        "between"
    };
    space(&plot, &first_pair(between))
}

/// A series of `make_decks.py`'s `furniture_chart`: `look` and `body` inside the series'
/// name.
fn named_ser(i: usize, look: &str, body: &str) -> String {
    let col = ["B", "C", "D", "E"][i];
    format!(
        r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:strRef><c:f>Sheet1!${col}$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>S{n}</c:v></c:pt></c:strCache></c:strRef></c:tx>{look}{body}</c:ser>"#,
        n = i + 1
    )
}

fn num_cache(tag: &str, values: &[u32]) -> String {
    let pts: String = values
        .iter()
        .enumerate()
        .map(|(j, v)| format!(r#"<c:pt idx="{j}"><c:v>{v}</c:v></c:pt>"#))
        .collect();
    format!(
        r#"<c:{tag}><c:numRef><c:f>V</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{}"/>{pts}</c:numCache></c:numRef></c:{tag}>"#,
        values.len()
    )
}

/// A value axis of `make_decks.py`'s `furniture_chart`: its maximum and unit `scale`, and
/// what it crosses at and between.
fn value_axis(
    (id, cross): (u32, u32),
    pos: &str,
    line: &str,
    scale: (u32, u32),
    gridlines: bool,
    (crosses, between): (&str, &str),
) -> String {
    format!(
        r#"<c:valAx><c:axId val="{id}"/><c:scaling><c:orientation val="minMax"/><c:max val="{}"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="{pos}"/>{grid}<c:numFmt formatCode="General" sourceLinked="1"/>{TICKS}{line}<c:crossAx val="{cross}"/><c:crosses val="{crosses}"/><c:crossBetween val="{between}"/><c:majorUnit val="{}"/></c:valAx>"#,
        scale.0,
        scale.1,
        grid = if gridlines { GRID } else { "" },
        line = axis_line(line)
    )
}

/// `make_decks.py`'s `furniture_chart` for `spec`.
fn furniture_chart(spec: &Value) -> String {
    let kind = spec["kind"].as_str().expect("a kind");
    let scatter = |axes: (u32, u32)| {
        let body = format!(
            "{LABELS}{}{}",
            num_cache("xVal", &[1, 2, 3, 4]),
            num_cache("yVal", &[0, 0, 30, 0])
        );
        format!(
            r#"<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{}{}</c:scatterChart>"#,
            named_ser(
                0,
                &stroked("00B0F0", 76200),
                &format!(r#"{body}<c:smooth val="0"/>"#)
            ),
            ids(axes)
        )
    };
    let column = |i: usize, axes: (u32, u32)| {
        format!(
            r#"<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{}<c:gapWidth val="150"/>{}</c:barChart>"#,
            named_ser(
                i,
                &format!(r#"{}<c:invertIfNegative val="0"/>"#, filled("00B050")),
                &format!("{CATEGORIES}{}", num_cache("val", &[18, 24, 21, 30]))
            ),
            ids(axes)
        )
    };
    let area = |i: usize, axes: (u32, u32)| {
        format!(
            r#"<c:areaChart><c:grouping val="standard"/><c:varyColors val="0"/>{}{}</c:areaChart>"#,
            named_ser(
                i,
                &filled("7030A0"),
                &format!("{CATEGORIES}{}", num_cache("val", &[12, 20, 26, 16]))
            ),
            ids(axes)
        )
    };
    let stock = |first: usize, axes: (u32, u32)| {
        let look = r#"<c:spPr><a:ln w="19050"><a:noFill/></a:ln></c:spPr><c:marker><c:symbol val="none"/></c:marker>"#;
        let sers: String = [[30, 32, 28, 35], [10, 12, 8, 15], [20, 25, 18, 30]]
            .iter()
            .enumerate()
            .map(|(k, v)| {
                named_ser(
                    first + k,
                    look,
                    &format!(r#"{CATEGORIES}{}<c:smooth val="0"/>"#, num_cache("val", v)),
                )
            })
            .collect();
        format!(
            r#"<c:stockChart>{sers}<c:hiLowLines><c:spPr><a:ln w="38100"><a:solidFill><a:srgbClr val="00B0F0"/></a:solidFill></a:ln></c:spPr></c:hiLowLines>{}</c:stockChart>"#,
            ids(axes)
        )
    };
    let cat_axis = |id: u32, cross: u32, deleted: bool| {
        let drawn = if deleted {
            r#"<c:delete val="1"/><c:axPos val="b"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>"#.to_owned()
        } else {
            format!(
                r#"<c:delete val="0"/><c:axPos val="b"/>{TICKS}{}"#,
                axis_line("FF0000")
            )
        };
        format!(
            r#"<c:catAx><c:axId val="{id}"/><c:scaling><c:orientation val="minMax"/></c:scaling>{drawn}<c:crossAx val="{cross}"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>"#
        )
    };
    let second = cat_axis(3, 4, true)
        + &value_axis((4, 3), "r", "FF8000", (40, 10), false, ("max", "between"));
    let scatter_axes = value_axis((1, 2), "b", "FF0000", (5, 1), false, ("autoZero", "midCat"))
        + &value_axis(
            (2, 1),
            "l",
            "FF0000",
            (40, 10),
            true,
            ("autoZero", "midCat"),
        );
    let first_cat = cat_axis(1, 2, false)
        + &value_axis(
            (2, 1),
            "l",
            "FF0000",
            (40, 10),
            true,
            ("autoZero", "between"),
        );
    let (plots, axes) = match kind {
        "scatter+col" => (scatter((1, 2)) + &column(1, (3, 4)), scatter_axes + &second),
        "scatter+area" => (scatter((1, 2)) + &area(1, (3, 4)), scatter_axes + &second),
        "scatter" => (scatter((1, 2)), scatter_axes),
        "stock+col" => (stock(0, (1, 2)) + &column(3, (3, 4)), first_cat + &second),
        "col+stock" => (column(0, (1, 2)) + &stock(1, (3, 4)), first_cat + &second),
        _ => (stock(0, (1, 2)), first_cat),
    };
    space(&plots, &axes)
}

/// `make_decks.py`'s `line_labels_chart` for `spec`.
pub(super) fn line_labels_chart(spec: &Value) -> String {
    let n = spec["series"].as_u64().expect("a series count") as usize;
    let markers = spec["markers"].as_bool().expect("markers or none");
    let scatter = spec["scatter"].as_bool() == Some(true);
    let style = spec["style"].as_str().unwrap_or("lineMarker");
    let series = [
        ("00B0F0", "FFFF00", [5, 30, 10, 35]),
        ("00B050", "FFC000", [30, 8, 32, 12]),
        ("7030A0", "FF66CC", [18, 18, 18, 18]),
    ];
    let sers: String = series[..n]
        .iter()
        .enumerate()
        .map(|(i, (rgb, label, values))| {
            let marker = match spec["marker"].as_str() {
                Some("unstated") => "",
                Some("none") => r#"<c:marker><c:symbol val="none"/></c:marker>"#,
                _ if markers => {
                    r#"<c:marker><c:symbol val="square"/><c:size val="9"/><c:spPr><a:solidFill><a:srgbClr val="C00000"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr></c:marker>"#
                }
                _ => r#"<c:marker><c:symbol val="none"/></c:marker>"#,
            };
            let line = if spec["bare"].as_bool() == Some(true) {
                String::new()
            } else {
                let width = spec["lw"].as_u64().unwrap_or(76200);
                format!(
                    r#"<c:spPr><a:ln w="{width}" cap="flat"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></a:ln></c:spPr>"#
                )
            };
            let look = format!("{line}{marker}");
            let position = spec["pos"].as_str().unwrap_or("ctr");
            let dlbls = format!(
                r#"<c:dLbls><c:spPr><a:solidFill><a:srgbClr val="{label}"/></a:solidFill><a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></c:spPr><c:dLblPos val="{position}"/><c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>"#
            );
            let data = if scatter {
                num_cache("xVal", &[1, 2, 3, 4]) + &num_cache("yVal", values)
            } else {
                format!("{CATEGORIES}{}", num_cache("val", values))
            };
            let smooth = u8::from(matches!(style, "smooth" | "smoothMarker"));
            named_ser(
                i,
                &look,
                &format!(r#"{dlbls}{data}<c:smooth val="{smooth}"/>"#),
            )
        })
        .collect();
    let between = if scatter { "midCat" } else { "between" };
    let y_axis = value_axis((2, 1), "l", "FF0000", (40, 10), true, ("autoZero", between));
    if scatter {
        let plot = format!(
            r#"<c:scatterChart><c:scatterStyle val="{style}"/><c:varyColors val="0"/>{sers}{}</c:scatterChart>"#,
            ids((1, 2))
        );
        let x_axis = value_axis((1, 2), "b", "FF0000", (5, 1), false, ("autoZero", "midCat"));
        space(&plot, &(x_axis + &y_axis))
    } else {
        let plot = format!(
            r#"<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{sers}<c:marker val="1"/>{}</c:lineChart>"#,
            ids((1, 2))
        );
        space(&plot, &first_pair("between"))
    }
}

fn compare(deck: &str, part: fn(&Value) -> String) -> usize {
    let readings: Value = serde_json::from_str(READINGS).expect("the readings");
    let slides = readings[deck].as_array().expect("the deck's slides");
    let mut misses = Vec::new();
    for (i, slide) in slides.iter().enumerate() {
        let want = read_order(slide);
        let got = drawn_order(&part(&slide["spec"]));
        if got != want {
            misses.push(format!(
                "{deck} slide {}: {got:?}, PowerPoint {want:?}",
                i + 1
            ));
        }
    }
    assert!(misses.is_empty(), "{}", misses.join("\n"));
    slides.len()
}

/// A combination chart draws the gridlines, the areas and the columns, the second pair's
/// value axis line, the first pair's axis lines and tick marks, then the line.
#[test]
fn a_combination_chart_draws_its_axis_lines_between_its_columns_and_its_line() {
    assert_eq!(compare("combo-order", combo_chart), 5);
}

/// The data labels of an area, a stacked area, a column and a line chart draw over the
/// axis lines.
#[test]
fn data_labels_draw_over_the_axis_lines() {
    assert_eq!(compare("label-order", labelled_chart), 5);
}

/// The second pair's category axis line, drawn, comes after the second value axis line and
/// before the first pair's axis lines, along the bottom or stating the top.
#[test]
fn a_second_category_axis_line_draws_between_the_two_pairs_axis_lines() {
    assert_eq!(compare("second-cat", combo_chart), 3);
}

/// A scatter or stock chart as the first pair's only chart in a combination draws its axis
/// lines after the second pair's columns or area and under its own series, and alone draws
/// them between its gridlines and its series.
#[test]
fn a_scatter_or_stock_chart_draws_its_axis_lines_under_its_series() {
    assert_eq!(compare("scatter-stock", furniture_chart), 6);
}

/// Several line or scatter series each draw their line and markers in turn, and every
/// series' data labels come after the last series.
#[test]
fn every_series_labels_draw_after_the_last_series() {
    assert_eq!(compare("line-labels", line_labels_chart), 4);
}
