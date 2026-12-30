//! The charts of `scatters.json`, as `make_deck.py` writes them.

use serde_json::Value;

use super::parts::{
    Axes, Crossing, Drawn, ErrorBars, NO_LINE, TITLE, amount, chart_space, labels, lined, marker,
    numbers, series, trendline,
};
use crate::chart::rig::parts::{states, text};

/// The colour of each series and its numbers up the plot.
const SERIES: [(&str, [f64; 4]); 3] = [
    ("4472C4", [30.0, 12.0, 28.0, 16.0]),
    ("70AD47", [20.0, 22.0, 18.0, 24.0]),
    ("ED7D31", [14.0, 26.0, 10.0, 32.0]),
];

/// The error bars of the second series: those across, then those up, or the other way about.
fn errors(states: &[&str]) -> String {
    let across = ("errors across", "x", amount(0.4));
    let up = ("errors", "y", amount(5));
    let ways = if states.contains(&"up first") {
        [up, across]
    } else {
        [across, up]
    };
    let bars = |(state, way, amounts): (&str, &'static str, String)| {
        if !states.contains(&state) {
            return String::new();
        }
        let bars = ErrorBars {
            way: Some(way),
            side: "both",
            kind: "fixedVal",
            ended: states.contains(&"caps"),
            amounts,
            look: lined("00B0F0", 3.0),
        };
        bars.xml()
    };
    ways.into_iter().map(bars).collect()
}

/// The axes of a chart that states `states`.
fn axes(states: &[&str]) -> Axes {
    let has = |state: &str| states.contains(&state);
    let mut axes = Axes {
        crossed: true,
        ..Axes::to(40.0)
    };
    if has("axes") {
        axes.drawn = [Drawn::Whole; 2];
    }
    if has("past") {
        axes.ends = Some((12.0, 28.0));
        axes.across = Some((1.5, 3.5));
    }
    if has("signed") || has("drawn") {
        axes.ends = None;
        axes.across = None;
        axes.drawn = [Drawn::Labels; 2];
    }
    axes.ticked = has("ticked");
    if has("titled") {
        axes.titles = [TITLE; 2];
    }
    if has("untold") {
        axes.between = [None; 2];
    }
    if has("at numbers") {
        axes.crosses = [Crossing::At(5), Crossing::At(1)];
    }
    for (place, name) in ["across", "up"].into_iter().enumerate() {
        let on_numbers = has("on numbers") || has(&format!("{name} on numbers"));
        if on_numbers {
            axes.between[place] = Some("midCat");
        }
        let has = |how: &str| states.contains(&format!("{name} {how}").as_str());
        for side in ["low", "high"] {
            if has(side) {
                axes.labels[place] = side;
            }
        }
        axes.turned[place] = has("turned");
        if has("far") {
            axes.crosses[place] = Crossing::Far;
        }
    }
    axes
}

/// The chart part of `slide`.
pub(super) fn chart_part(slide: &Value) -> String {
    let (states, kind) = (states(slide), text(&slide["kind"]));
    let mut drawn = String::new();
    for (i, (rgb, up)) in SERIES.into_iter().enumerate() {
        let bare = kind == "bare scatter" || (kind == "one bare scatter" && i == 1);
        let line = if bare {
            NO_LINE.to_owned()
        } else {
            lined(rgb, 6.0)
        };
        let marker = marker(rgb);
        let labels = if states.contains(&"labels") {
            labels(Some("ctr"), false)
        } else {
            String::new()
        };
        let trend = if i == 0 && states.contains(&"trend") {
            trendline(&states)
        } else {
            String::new()
        };
        let errors = if i == 1 {
            errors(&states)
        } else {
            String::new()
        };
        let signed = states.contains(&"signed");
        let (first, less) = if signed { (-1.5, 20.0) } else { (1.0, 0.0) };
        let up = up.map(|value| Some(value - less));
        let at = |n: usize| first + 0.9 * n as f64 + 0.3 * i as f64;
        let across: [Option<f64>; 4] = std::array::from_fn(|n| Some(at(n)));
        let data = numbers("xVal", &across) + &numbers("yVal", &up) + r#"<c:smooth val="0"/>"#;
        let parts = format!("{line}{marker}{labels}{trend}{errors}");
        drawn += &series(i, &format!("S{}", i + 1), &parts, &data);
    }
    let plot = format!(
        r#"<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{drawn}<c:axId val="1"/><c:axId val="2"/></c:scatterChart>"#
    );
    chart_space(slide, &plot, &axes(&states).first())
}
