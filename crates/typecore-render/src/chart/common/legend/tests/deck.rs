//! The chart parts of the deck of `testing/powerpoint-probes/side-legend` as its `make_deck.py` writes
//! them, from what `readings.json` says each slide states, as far as the legend and the plot go by them.

use std::fmt::Display;
use std::ops::Range;

use serde_json::{Value, json};

use super::one_series;

/// The text `value` holds.
pub(super) fn text(value: &Value) -> &str {
    value.as_str().expect("a text")
}

/// The numbers `value` lists.
pub(super) fn numbers<const N: usize>(value: &Value) -> [f64; N] {
    let list = value.as_array().expect("a list");
    std::array::from_fn(|i| list[i].as_f64().expect("a number"))
}

/// A fill of `rgb`.
pub(super) fn solid(rgb: &str) -> String {
    format!(r#"<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>"#)
}

/// A line of `rgb`: `a:ln` as `stroke` (a width, pt, and a dash) states it, one of no fill for none.
fn stroke(rgb: &str, stroke: &Value) -> String {
    let Some(stated) = stroke.as_array() else {
        return "<a:ln><a:noFill/></a:ln>".to_owned();
    };
    if stated[0].as_str() == Some("part") {
        let part = match text(&stated[1]) {
            "width" => r#" w="38100">"#,
            "colour" => r#"><a:solidFill><a:srgbClr val="70AD47"/></a:solidFill>"#,
            _ => r#"><a:prstDash val="sysDash"/>"#,
        };
        return format!("<a:ln{part}</a:ln>");
    }
    let Some(width) = stated[0].as_f64() else {
        return String::new();
    };
    let dash = match stated[1].as_str() {
        None => String::new(),
        Some("custom") => r#"<a:custDash><a:ds d="300000" sp="100000"/></a:custDash>"#.to_owned(),
        Some(dash) => format!(r#"<a:prstDash val="{dash}"/>"#),
    };
    format!(
        r#"<a:ln w="{}"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>{dash}</a:ln>"#,
        width * 12_700.0
    )
}

/// The points `values` of a `c:strCache` or a `c:numCache`.
pub(super) fn points<T: Display>(values: &[T]) -> String {
    let point = |(i, value): (usize, &T)| format!(r#"<c:pt idx="{i}"><c:v>{value}</c:v></c:pt>"#);
    let count = values.len();
    format!(r#"<c:ptCount val="{count}"/>"#)
        + &values.iter().enumerate().map(point).collect::<String>()
}

/// How a chart of the deck draws its series.
#[derive(Clone, Copy)]
enum Look<'v> {
    /// Filled shapes, with the border the slide states if any.
    Shapes,
    /// The lines `make_deck.py` draws where it is told of none: 2.25 pt wide and solid.
    Lines,
    /// Lines of these strokes, one after another.
    Stated(&'v Value),
    /// Lines with a marker of 12 pt whose outline states a part of itself.
    Marked(&'v Value),
}

/// The marker of a series in `rgb`: a circle of `size` whose outline is `outline`, or none.
fn marker(rgb: &str, size: Option<f64>, outline: &str) -> String {
    let symbol = size.map_or_else(
        || r#"<c:symbol val="none"/>"#.to_owned(),
        |size| {
            format!(
                r#"<c:symbol val="circle"/><c:size val="{size}"/><c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>{outline}</c:spPr>"#
            )
        },
    );
    format!("<c:marker>{symbol}</c:marker>")
}

/// The series of `slide` numbered `which` as `make_deck.py` wrote them, drawn as `look`, the first with
/// `trend`.
fn series(slide: &Value, which: Range<usize>, look: Look<'_>, trend: &str) -> String {
    const VALUES: [[u8; 4]; 3] = [[18, 24, 21, 30], [12, 9, 15, 11], [6, 8, 5, 9]];
    let default = json!([2.25, null]);
    let one = |i: usize| {
        let rgb = text(&slide["colours"][i]);
        let mark = slide["mark"].as_f64();
        let (look, marker) = match look {
            Look::Shapes => {
                let border = if text(&slide["kind"]).starts_with("bordered") {
                    stroke("000000", &slide["strokes"][0])
                } else {
                    String::new()
                };
                (solid(rgb) + &border, String::new())
            }
            Look::Lines => (stroke(rgb, &default), marker(rgb, mark, "")),
            Look::Stated(strokes) => {
                let strokes = strokes.as_array().expect("strokes");
                let line = stroke(rgb, &strokes[i % strokes.len()]);
                (line, marker(rgb, mark, ""))
            }
            Look::Marked(part) => {
                let outline = stroke(rgb, part);
                (stroke(rgb, &default), marker(rgb, Some(12.0), &outline))
            }
        };
        let trend = if i == 0 { trend } else { "" };
        let name = if text(&slide["kind"]).starts_with("nameless") {
            String::new()
        } else {
            let name = points(&[text(&slide["names"][i])]);
            format!("<c:tx><c:strRef><c:f>N</c:f><c:strCache>{name}</c:strCache></c:strRef></c:tx>")
        };
        let straight = if marker.is_empty() || text(&slide["kind"]) == "radar" {
            ""
        } else {
            r#"<c:smooth val="0"/>"#
        };
        format!(
            r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/>{name}<c:spPr>{look}</c:spPr>{marker}{trend}<c:cat><c:strRef><c:f>C</c:f><c:strCache>{}</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:f>V</c:f><c:numCache><c:formatCode>General</c:formatCode>{}</c:numCache></c:numRef></c:val>{straight}</c:ser>"#,
            points(&["Q1", "Q2", "Q3", "Q4"]),
            points(&VALUES[i % 3]),
        )
    };
    which.map(one).collect()
}

/// The charts of the plot area of `slide`, without their axes.
fn charts(slide: &Value) -> String {
    let names = slide["names"].as_array().expect("names").len();
    let vary = |on: u8| format!(r#"<c:varyColors val="{on}"/>"#);
    let of = |kind: &str, head: &str, drawn: String| {
        let vary = if kind == "stock" {
            String::new()
        } else {
            vary(0)
        };
        format!(
            r#"<c:{kind}Chart>{head}{vary}{drawn}<c:axId val="1"/><c:axId val="2"/></c:{kind}Chart>"#
        )
    };
    let columns = r#"<c:barDir val="col"/><c:grouping val="clustered"/>"#;
    let standard = r#"<c:grouping val="standard"/>"#;
    let all = |look| series(slide, 0..names, look, "");
    let stated = if slide["strokes"].is_null() {
        Look::Lines
    } else {
        Look::Stated(&slide["strokes"])
    };
    let hidden = json!([null]);
    let trend = |stated: &Value| {
        let line = stroke("70AD47", stated);
        let curve = slide["curve"].as_str().unwrap_or("linear");
        let period = slide["period"]
            .as_u64()
            .map_or_else(String::new, |of| format!(r#"<c:period val="{of}"/>"#));
        format!(
            r#"<c:trendline><c:spPr>{line}</c:spPr><c:trendlineType val="{curve}"/>{period}<c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>"#
        )
    };
    let plain = json!([1.5, null]);
    let first = slide["strokes"].get(0).unwrap_or(&plain);
    match text(&slide["kind"]) {
        "one column and one line" => {
            let mut marked = slide.clone();
            marked["mark"] = json!(9);
            let line = of("line", standard, series(&marked, 1..2, Look::Lines, ""));
            let both = of("bar", columns, series(slide, 0..1, Look::Shapes, "")) + &line;
            both.replace(&vary(0), &vary(1))
        }
        one if one.starts_with("one ") => one_series::chart(slide),
        "lines" => of("line", standard, all(stated)),
        "marker lines" => of("line", standard, all(Look::Marked(first))),
        "stock" => of("stock", "", all(stated)),
        "high-low lines" => of("stock", "", all(Look::Stated(&hidden))),
        "radar" => of("radar", r#"<c:radarStyle val="marker"/>"#, all(stated)),
        "filled radar" => of(
            "radar",
            r#"<c:radarStyle val="filled"/>"#,
            all(Look::Shapes),
        ),
        "scatter" => of(
            "scatter",
            r#"<c:scatterStyle val="lineMarker"/>"#,
            all(stated),
        ),
        "bubble" => of("bubble", "", all(Look::Shapes)),
        "area" => of("area", standard, all(Look::Shapes)),
        "solid columns" => of("bar3D", columns, all(Look::Shapes)),
        "solid lines" => of("line3D", standard, all(Look::Lines)),
        "solid area" => of("area3D", standard, all(Look::Shapes)),
        "columns and a line" => {
            of("bar", columns, series(slide, 0..2, Look::Shapes, ""))
                + &of("line", standard, series(slide, 2..3, stated, ""))
        }
        "columns and a trend" | "nameless columns and a trend" => {
            let trend = trend(first);
            of("bar", columns, series(slide, 0..2, Look::Shapes, &trend))
        }
        "lines and a trend" => {
            let trend = trend(first);
            of("line", standard, series(slide, 0..2, Look::Lines, &trend))
        }
        "doughnut" | "bordered doughnut" => doughnut(slide, names),
        _ => of("bar", columns, all(Look::Shapes)),
    }
}

/// A doughnut whose points are the names of `slide`.
fn doughnut(slide: &Value, count: usize) -> String {
    let names: Vec<&str> = (0..count).map(|i| text(&slide["names"][i])).collect();
    let values: Vec<u8> = [18, 24, 21].into_iter().cycle().take(count).collect();
    let look = if text(&slide["kind"]).starts_with("bordered") {
        format!(
            "<c:spPr>{}</c:spPr>",
            stroke("000000", &slide["strokes"][0])
        )
    } else {
        String::new()
    };
    format!(
        r#"<c:doughnutChart><c:varyColors val="1"/><c:ser><c:idx val="0"/><c:order val="0"/>{look}<c:cat><c:strRef><c:f>C</c:f><c:strCache>{}</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:f>V</c:f><c:numCache><c:formatCode>General</c:formatCode>{}</c:numCache></c:numRef></c:val></c:ser><c:holeSize val="50"/></c:doughnutChart>"#,
        points(&names),
        points(&values),
    )
}

/// The chart part of `slide` as `make_deck.py` wrote it, as far as its legend and its plot go by it, in
/// the language of the PowerPoint that drew the deck, which names its trendlines and its nameless series.
pub(super) fn chart_part(slide: &Value) -> String {
    let title = slide["title"].as_str().map_or_else(
        || r#"<c:autoTitleDeleted val="1"/>"#.to_owned(),
        |title| {
            format!(
                r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1800"/></a:pPr><a:r><a:rPr lang="en-US" sz="1800"/><a:t>{title}</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#
            )
        },
    );
    let axis = |kind: &str, id: u8, side: &str, most: u8, format: &str| {
        let other = 3 - id;
        let scaling = if kind == "catAx" {
            "<c:scaling/>".to_owned()
        } else {
            format!(r#"<c:scaling><c:max val="{most}"/><c:min val="0"/></c:scaling>"#)
        };
        format!(
            r#"<c:{kind}><c:axId val="{id}"/>{scaling}<c:delete val="1"/><c:axPos val="{side}"/>{format}<c:crossAx val="{other}"/><c:crossBetween val="between"/></c:{kind}>"#
        )
    };
    let across = match text(&slide["kind"]) {
        "scatter" | "bubble" | "one scatter" | "one bubble" => axis("valAx", 1, "b", 5, ""),
        _ => axis("catAx", 1, "b", 5, one_series::axis_format(slide)),
    };
    let states = slide["states"].as_array();
    let left_out = if states.is_some_and(|states| states.iter().any(|s| text(s) == "left out")) {
        r#"<c:legendEntry><c:idx val="1"/><c:delete val="1"/></c:legendEntry>"#
    } else {
        ""
    };
    let layout = slide["box"].as_array().map_or_else(String::new, |shares| {
        let sides: String = shares
            .iter()
            .zip(["x", "y", "w", "h"])
            .map(|(share, side)| format!(r#"<c:{side} val="{share}"/>"#))
            .collect();
        format!(
            r#"<c:layout><c:manualLayout><c:xMode val="edge"/><c:yMode val="edge"/>{sides}</c:manualLayout></c:layout>"#
        )
    });
    let ea = slide["ea"]
        .as_str()
        .map_or_else(String::new, |face| format!(r#"<a:ea typeface="{face}"/>"#));
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">{system}<c:lang val="ko-KR"/><c:chart>{title}<c:plotArea><c:layout/>{charts}{across}{up}</c:plotArea><c:legend><c:legendPos val="{side}"/>{left_out}{layout}<c:overlay val="0"/><c:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr sz="{size}"><a:latin typeface="{face}"/>{ea}</a:defRPr></a:pPr></a:p></c:txPr></c:legend><c:dispBlanksAs val="gap"/></c:chart></c:chartSpace>"#,
        charts = charts(slide),
        system = one_series::date_system(slide),
        up = axis("valAx", 2, "l", 40, ""),
        side = text(&slide["pos"]),
        size = slide["size"].as_f64().expect("a size") * 100.0,
        face = text(&slide["face"]),
    )
}
