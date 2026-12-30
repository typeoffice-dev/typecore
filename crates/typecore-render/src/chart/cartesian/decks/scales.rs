//! The charts of `scales.json`, as `make_deck.py` writes them.

use serde_json::Value;

use super::parts::{
    Axes, Drawn, ErrorBars, NO_MARKER, amount, categories, chart_space, filled, named, numbers,
    series,
};
use crate::chart::rig::parts::{numbers as read, states, text};

/// How large each point of a chart is by its greatest.
const SHARES: [f64; 4] = [0.1, 0.4, 0.7, 1.0];
/// The names that take two lines under a narrow column.
const LONG: [&str; 4] = [
    "First quarter",
    "Second quarter",
    "Third quarter",
    "Fourth quarter",
];
const IDS: &str = r#"<c:axId val="1"/><c:axId val="2"/>"#;
/// The place of the labels of an axis, after which their text stands.
const LABELS: &str = r#"<c:tickLblPos val="nextTo"/>"#;
/// What stands beside an axis with a title.
const TITLE: &str = r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1800"/></a:pPr><a:r><a:rPr lang="en-US" sz="1800"/><a:t>Amount</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#;
/// The unit an axis shows its numbers in, and its label.
const THOUSANDS: &str = r#"<c:dispUnits><c:builtInUnit val="thousands"/><c:dispUnitsLbl><c:layout/></c:dispUnitsLbl></c:dispUnits></c:valAx>"#;

/// `axis` with labels of `size` pt in `face`, turned by `turn` degrees where one is stated.
fn lettered(axis: &str, size: f64, face: &str, turn: Option<f64>) -> String {
    let size = size * 100.0;
    let turned = turn.map_or_else(String::new, |turn| {
        format!(r#" rot="{}" vert="horz""#, turn * 60_000.0)
    });
    let body = format!(
        r#"<c:txPr><a:bodyPr{turned}/><a:p><a:pPr><a:defRPr sz="{size}"><a:latin typeface="{face}"/><a:ea typeface="{face}"/></a:defRPr></a:pPr></a:p></c:txPr>"#
    );
    axis.replace(LABELS, &(LABELS.to_owned() + &body))
}

/// The axes of `slide`, which states `states`, the first of them the one across.
fn told(slide: &Value, states: &[&str], axes: Axes) -> String {
    let has = |state: &str| states.contains(&state);
    let axes = axes.first();
    let (across, up) = axes.split_at(axes.rfind("<c:valAx>").expect("a value axis"));
    let own_text = ["sizes", "face", "turns"]
        .iter()
        .any(|part| !slide[part].is_null());
    let size = slide["size"].as_f64().expect("a size");
    let sizes = if slide["sizes"].is_null() {
        [size; 2]
    } else {
        read(&slide["sizes"])
    };
    let face = slide["face"].as_str().unwrap_or("Calibri");
    [(across, "across"), (up, "up")]
        .into_iter()
        .enumerate()
        .map(|(place, (axis, name))| {
            let mut axis = axis.to_owned();
            if has(&format!("{name} unlabelled")) {
                axis = axis.replace(LABELS, r#"<c:tickLblPos val="none"/>"#);
            }
            if own_text {
                axis = lettered(&axis, sizes[place], face, slide["turns"][place].as_f64());
            }
            if has("units") {
                axis = axis.replace("</c:valAx>", THOUSANDS);
            }
            axis
        })
        .collect()
}

/// The numbers `list` holds.
fn listed(list: &Value) -> [Option<f64>; 4] {
    read::<4>(list).map(Some)
}

/// The bubbles of `slide`, which stand where it says along both axes.
fn bubbles(slide: &Value, states: &[&str]) -> String {
    let errors: String = ["x", "y"]
        .into_iter()
        .filter(|_| states.contains(&"errors"))
        .map(|way| {
            let bars = ErrorBars {
                way: Some(way),
                side: "both",
                kind: "fixedVal",
                ended: false,
                amounts: amount(1),
                look: String::new(),
            };
            bars.xml()
        })
        .collect();
    let parts = filled("4472C4") + r#"<c:invertIfNegative val="0"/>"# + &errors;
    let data = numbers("xVal", &listed(&slide["x"]))
        + &numbers("yVal", &listed(&slide["y"]))
        + &numbers("bubbleSize", &listed(&slide["bubbles"]))
        + r#"<c:bubble3D val="0"/>"#;
    let (drawn, scale) = (series(0, "S1", &parts, &data), &slide["bubble_scale"]);
    format!(
        r#"<c:bubbleChart><c:varyColors val="0"/>{drawn}<c:bubbleScale val="{scale}"/><c:showNegBubbles val="0"/>{IDS}</c:bubbleChart>"#
    )
}

/// The columns or the bars of a chart over `values`, solid ones where it states them.
fn bars(lying: bool, states: &[&str], values: &[Option<f64>; 4]) -> String {
    let places = if states.contains(&"two lines") {
        named(&LONG)
    } else {
        categories()
    };
    let parts = filled("4472C4") + r#"<c:invertIfNegative val="0"/>"#;
    let data = places + &numbers("val", values);
    let count = if states.contains(&"table") { 3 } else { 1 };
    let drawn: String = (0..count).map(|i| series(i, "S1", &parts, &data)).collect();
    let way = if lying { "bar" } else { "col" };
    let head = format!(
        r#"<c:barDir val="{way}"/><c:grouping val="clustered"/><c:varyColors val="0"/>{drawn}<c:gapWidth val="50"/>"#
    );
    if states.contains(&"solid") {
        return format!(
            r#"<c:bar3DChart>{head}<c:shape val="box"/>{IDS}<c:axId val="0"/></c:bar3DChart>"#
        );
    }
    format!("<c:barChart>{head}{IDS}</c:barChart>")
}

/// The chart part of `slide`.
pub(super) fn chart_part(slide: &Value) -> String {
    let states = states(slide);
    let kind = text(&slide["kind"]);
    let kind = kind.strip_prefix("scale ").expect("a chart of a scale");
    let lying = kind == "bar";
    let mut axes = Axes {
        crossed: matches!(kind, "scatter" | "bubble"),
        lying,
        ends: None,
        across: None,
        drawn: [Drawn::Labels; 2],
        ..Axes::to(0.0)
    };
    if states.contains(&"titles") {
        axes.titles = [TITLE; 2];
    }
    if kind == "bubble" {
        let first = told(slide, &states, axes);
        return chart_space(slide, &bubbles(slide, &states), &first);
    }
    let asked = slide["asked"].as_f64().expect("a count");
    let values = |times: f64| SHARES.map(|share| Some(times * (asked - 0.5) / 1.05 * share));
    let times = slide["times"].as_f64().unwrap_or(1.0);
    let first = told(slide, &states, axes);
    if kind == "scatter" {
        let up = values(slide["times up"].as_f64().unwrap_or(1.0));
        let data =
            numbers("xVal", &values(times)) + &numbers("yVal", &up) + r#"<c:smooth val="0"/>"#;
        let drawn = series(0, "S1", "", &data);
        let plot = format!(
            r#"<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{drawn}{IDS}</c:scatterChart>"#
        );
        return chart_space(slide, &plot, &first);
    }
    let plot = bars(lying, &states, &values(times));
    let Some(size) = slide["second"].as_f64() else {
        return chart_space(slide, &plot, &first);
    };
    let data = categories() + &numbers("val", &values(times * 10.0)) + r#"<c:smooth val="0"/>"#;
    let line = series(1, "S1", NO_MARKER, &data);
    let line = format!(
        r#"<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{line}<c:marker val="1"/><c:axId val="3"/><c:axId val="4"/></c:lineChart>"#
    );
    let second = Axes {
        drawn: [Drawn::Nothing, Drawn::Labels],
        ..axes
    };
    // The names of the second pair are deleted: the text its labels state is that of its numbers alone.
    let second = lettered(&second.second(), size, "Calibri", None);
    chart_space(slide, &(plot + &line), &(first + &second))
}
