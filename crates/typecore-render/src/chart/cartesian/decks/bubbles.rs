//! The charts of `bubbles.json`, as `make_deck.py` writes them.

use serde_json::Value;

use super::parts::{
    Axes, Drawn, ErrorBars, amount, chart_space, labels, lined, numbers, series, trendline,
};
use crate::chart::rig::parts::{solid, stated, states, stroke};

/// The colour and the name of each series.
const SERIES: [(&str, &str); 2] = [("4472C4", "Sales"), ("ED7D31", "Costs")];
const UP: [f64; 4] = [18.0, 24.0, 14.0, 22.0];
/// What stands beside an axis with a title.
const TITLE: &str = r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:rPr lang="en-US" sz="1800"/><a:t>Axis</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#;

/// The line round the bubbles of a chart in `states`.
fn border(states: &[&str]) -> String {
    if states.contains(&"no border") {
        return "<a:ln><a:noFill/></a:ln>".to_owned();
    }
    let plain = states.contains(&"border").then_some(1.5);
    let width = stated(states, "border ").map(|width| width.parse().expect("a width"));
    width
        .or(plain)
        .map_or_else(String::new, |width| stroke("000000", width))
}

/// The error bars of the first series of a chart in `states`.
fn errors(states: &[&str]) -> String {
    let bars = |(state, way, amounts): (&str, &'static str, String)| {
        let bars = ErrorBars {
            way: Some(way),
            side: "both",
            kind: "fixedVal",
            ended: states.contains(&"caps"),
            amounts,
            look: lined("00B0F0", 3.0),
        };
        states.contains(&state).then(|| bars.xml())
    };
    [
        ("errors across", "x", amount(0.4)),
        ("errors", "y", amount(5)),
    ]
    .into_iter()
    .filter_map(bars)
    .collect()
}

/// The series numbered `i` of a chart in `states`, its bubbles of `sizes`.
fn bubbles(states: &[&str], i: usize, sizes: &[Option<f64>]) -> String {
    let (rgb, name) = SERIES[i];
    let numbered = 0..sizes.len();
    let across: Vec<Option<f64>> = numbered
        .clone()
        .map(|n| Some(1.0 + 0.9 * n as f64 + 0.3 * i as f64))
        .collect();
    let up: Vec<Option<f64>> = numbered.map(|n| Some(UP[n] - 4.0 * i as f64)).collect();
    let look = format!("<c:spPr>{}{}</c:spPr>", solid(rgb), border(states));
    let labels = if states.contains(&"labels") {
        labels(Some(stated(states, "at ").unwrap_or("ctr")), false)
    } else {
        String::new()
    };
    let first = |part: String| if i == 0 { part } else { String::new() };
    let trend = if states.contains(&"trend") {
        first(trendline(states))
    } else {
        String::new()
    };
    let size = if states.contains(&"no size") {
        String::new()
    } else {
        numbers("bubbleSize", sizes)
    };
    let parts = format!(
        r#"{look}<c:invertIfNegative val="0"/>{labels}{trend}{}"#,
        first(errors(states))
    );
    let data = numbers("xVal", &across) + &numbers("yVal", &up) + &size;
    series(i, name, &parts, &(data + r#"<c:bubble3D val="0"/>"#))
}

/// The chart part of `slide`.
pub(super) fn chart_part(slide: &Value) -> String {
    let states = states(slide);
    let has = |state: &str| states.contains(&state);
    let rows = slide["sizes"].as_array().expect("series");
    let drawn: String = rows
        .iter()
        .enumerate()
        .map(|(i, sizes)| {
            let sizes = sizes.as_array().expect("sizes");
            let sizes: Vec<Option<f64>> = sizes.iter().map(Value::as_f64).collect();
            bubbles(&states, i, &sizes)
        })
        .collect();
    let scale = slide["bubble_scale"]
        .as_f64()
        .map_or_else(String::new, |scale| {
            format!(r#"<c:bubbleScale val="{scale}"/>"#)
        });
    let negative = u8::from(!has("no negatives"));
    let means = if has("width") {
        r#"<c:sizeRepresents val="w"/>"#
    } else {
        ""
    };
    let mut axes = Axes {
        crossed: true,
        ..Axes::to(40.0)
    };
    if has("shown") {
        axes.drawn = [Drawn::Labels; 2];
    }
    if has("axes") {
        axes.drawn = [Drawn::Whole; 2];
    }
    if has("axis titles") {
        axes.titles = [TITLE; 2];
    }
    let plot = format!(
        r#"<c:bubbleChart><c:varyColors val="0"/>{drawn}{scale}<c:showNegBubbles val="{negative}"/>{means}<c:axId val="1"/><c:axId val="2"/></c:bubbleChart>"#
    );
    chart_space(slide, &plot, &axes.first())
}
