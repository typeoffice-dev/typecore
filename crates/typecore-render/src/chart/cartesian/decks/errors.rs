//! The charts of `errors.json`, as `make_deck.py` writes them.

use serde_json::Value;

use super::parts::{
    Axes, Drawn, ErrorBars, NO_MARKER, amount, categories, chart_space, filled, lined, numbers,
    series,
};
use crate::chart::rig::parts::{states, text};

/// The colour of each series, and of its error bars.
const COLOURS: [(&str, &str); 3] = [
    ("4472C4", "0070C0"),
    ("70AD47", "00B0F0"),
    ("ED7D31", "002060"),
];
const PLAIN: [[f64; 4]; 3] = [
    [30.0, 12.0, 28.0, 16.0],
    [20.0, 22.0, 18.0, 24.0],
    [14.0, 26.0, 10.0, 32.0],
];
const SIGNED: [[f64; 4]; 3] = [
    [30.0, -12.0, 28.0, -16.0],
    [-20.0, 22.0, -18.0, 24.0],
    [14.0, -26.0, 10.0, -32.0],
];
/// The points that are left out of the charts of blanks, by series and by place.
const BLANK: [(usize, usize); 3] = [(0, 1), (1, 2), (1, 3)];
const ACROSS: [f64; 4] = [1.0, 1.9, 2.8, 3.7];
const PLUS: [f64; 4] = [2.0, 4.0, 6.0, 8.0];
const MINUS: [f64; 4] = [1.0, 3.0, 0.0, 5.0];
const IDS: &str = r#"<c:axId val="1"/><c:axId val="2"/>"#;

/// The error bars of the series numbered `i` along each of `ways`.
fn errors(states: &[&str], i: usize, ways: &[Option<&'static str>]) -> String {
    let (kind, value) = states[0].split_once(' ').unwrap_or((states[0], ""));
    let side = ["plus", "minus"]
        .into_iter()
        .find(|side| states.contains(side));
    let amounts = if kind == "cust" {
        let count = match value {
            "short" => 2,
            "one" | "literal" => 1,
            _ => 4,
        };
        let sign = if value == "turned" { -1.0 } else { 1.0 };
        let held = |tag: &str, values: [f64; 4]| {
            let numbers = numbers(tag, &values.map(|v| Some(sign * v))[..count]);
            if value.starts_with("literal") {
                literal(&numbers)
            } else {
                numbers
            }
        };
        let plus = held("plus", PLUS);
        if value == "plus alone" {
            plus
        } else {
            plus + &held("minus", MINUS)
        }
    } else if value.is_empty() {
        String::new()
    } else {
        amount(value)
    };
    let bars = |way: &Option<&'static str>| {
        let bars = ErrorBars {
            way: *way,
            side: side.unwrap_or("both"),
            kind,
            ended: false,
            amounts: amounts.clone(),
            look: lined(COLOURS[i].1, 1.5),
        };
        bars.xml()
    };
    ways.iter().map(bars).collect()
}

/// The numbers a reference holds, written as they are.
fn literal(reference: &str) -> String {
    reference
        .replace("<c:numRef><c:f>V</c:f><c:numCache>", "<c:numLit>")
        .replace("</c:numCache></c:numRef>", "</c:numLit>")
}

/// The chart part of `slide`.
pub(super) fn chart_part(slide: &Value) -> String {
    let states = states(slide);
    let kind = text(&slide["kind"]);
    let kind = kind.strip_prefix("errors ").expect("a chart of error bars");
    let has = |state: &str| states.contains(&state);
    let both = kind == "columns and lines";
    let bubbles = kind == "bubble";
    let crossed = bubbles || kind == "scatter";
    let areas = kind.ends_with("areas");
    let bars = kind.ends_with("columns") || kind == "bars";
    let ways: &[Option<&'static str>] = if has("along") {
        &[Some("x")]
    } else if has("up") {
        &[Some("y")]
    } else if has("no way") || bars {
        &[None]
    } else if has("crossed") {
        &[Some("x"), Some("y")]
    } else {
        &[Some("y")]
    };
    let mut drawn = Vec::new();
    for (i, (rgb, _)) in COLOURS.into_iter().enumerate() {
        let bars = bars || (both && i == 0);
        let lines = kind.ends_with("lines") && !bars;
        let look = if lines || kind == "scatter" {
            lined(rgb, 2.25)
        } else {
            filled(rgb)
        };
        let marker = if bars {
            r#"<c:invertIfNegative val="0"/>"#
        } else if lines || kind == "scatter" {
            NO_MARKER
        } else {
            ""
        };
        let held = if has("signed") { SIGNED[i] } else { PLAIN[i] };
        let up: [Option<f64>; 4] = std::array::from_fn(|n| {
            let blank = has("blanks") && BLANK.contains(&(i, n)) || has("one point") && n > 0;
            (!blank).then_some(held[n])
        });
        let data = if crossed {
            let across = ACROSS.map(|x| Some(x + 0.3 * i as f64));
            let last = if bubbles {
                numbers("bubbleSize", &[Some(1.0); 4]) + r#"<c:bubble3D val="0"/>"#
            } else {
                r#"<c:smooth val="0"/>"#.to_owned()
            };
            numbers("xVal", &across) + &numbers("yVal", &up) + &last
        } else {
            let smooth = if lines { r#"<c:smooth val="0"/>"# } else { "" };
            categories() + &numbers("val", &up) + smooth
        };
        let parts = format!("{look}{marker}{}", errors(&states, i, ways));
        drawn.push(series(i, &format!("S{}", i + 1), &parts, &data));
    }
    let (share, stacked) = (kind.starts_with("percent"), kind.starts_with("stacked"));
    let most = if share {
        1.0
    } else if stacked {
        100.0
    } else {
        40.0
    };
    let mut axes = Axes {
        crossed,
        lying: kind == "bars",
        logarithmic: has("logarithmic"),
        ..Axes::to(most)
    };
    if has("axes") {
        axes.drawn = [Drawn::Whole; 2];
    }
    if has("signed") {
        axes.ends = Some((-most, most));
    }
    if axes.logarithmic {
        axes.ends = Some((1.0, 100.0));
    }
    if has("on ticks") {
        axes.between[1] = Some("midCat");
    }
    if has("automatic") {
        axes.ends = None;
        axes.across = None;
        axes.drawn = if crossed {
            [Drawn::Labels; 2]
        } else {
            [Drawn::Nothing, Drawn::Labels]
        };
    }
    let grouping = if share {
        "percentStacked"
    } else if stacked {
        "stacked"
    } else if bars {
        "clustered"
    } else {
        "standard"
    };
    let line_chart = |series: &str| {
        format!(
            r#"<c:lineChart><c:grouping val="{grouping}"/><c:varyColors val="0"/>{series}<c:marker val="1"/>{IDS}</c:lineChart>"#
        )
    };
    let (own, rest) = (drawn[0].clone(), drawn[1..].concat());
    let drawn = own.clone() + &rest;
    let grouped = format!(r#"<c:grouping val="{grouping}"/><c:varyColors val="0"/>{drawn}"#);
    let plot = if both {
        let columns = format!(
            r#"<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{own}<c:gapWidth val="50"/>{IDS}</c:barChart>"#
        );
        columns + &line_chart(&rest)
    } else if bubbles {
        format!(
            r#"<c:bubbleChart><c:varyColors val="0"/>{drawn}<c:bubbleScale val="20"/>{IDS}</c:bubbleChart>"#
        )
    } else if crossed {
        format!(
            r#"<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{drawn}{IDS}</c:scatterChart>"#
        )
    } else if areas {
        let drops = if has("drops") {
            format!("<c:dropLines>{}</c:dropLines>", lined("7030A0", 3.0))
        } else {
            String::new()
        };
        format!("<c:areaChart>{grouped}{drops}{IDS}</c:areaChart>")
    } else if kind.ends_with("lines") {
        line_chart(&drawn)
    } else {
        let way = if kind == "bars" { "bar" } else { "col" };
        let overlap = if grouping == "clustered" { 0 } else { 100 };
        let joined = if has("series lines") {
            format!("<c:serLines>{}</c:serLines>", lined("000000", 3.0))
        } else {
            String::new()
        };
        format!(
            r#"<c:barChart><c:barDir val="{way}"/>{grouped}<c:gapWidth val="50"/><c:overlap val="{overlap}"/>{joined}{IDS}</c:barChart>"#
        )
    };
    chart_space(slide, &plot, &axes.first())
}
