//! The charts of one series of the deck of `testing/powerpoint-probes/side-legend` as its `one_series.py`
//! writes them, from what `readings.json` says each slide states.

use serde_json::Value;

use crate::chart::rig::parts::{points, solid, text};

mod across;

pub(super) use across::{axis, date_system};

const GREEN: &str = "70AD47";
const AMBER: &str = "FFC000";
const VALUES: [u8; 4] = [18, 24, 21, 30];
const COSTS: [u8; 6] = [12, 9, 15, 11, 13, 8];
const SIZES: [u8; 4] = [1, 2, 1, 2];

const CIRCLE: &str = r#"<c:symbol val="circle"/><c:size val="9"/>"#;
const HIDDEN: &str = "<a:ln><a:noFill/></a:ln>";
const WIDE: &str = r#"<a:ln w="38100"/>"#;
const SYS_DASH: &str = r#"<a:prstDash val="sysDash"/>"#;
const NAME_LABELS: &str = r#"<c:dLbls><c:showLegendKey val="0"/><c:showVal val="0"/><c:showCatName val="1"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>"#;
const ERRORS: &str = r#"<c:errBars><c:errBarType val="both"/><c:errValType val="fixedVal"/><c:noEndCap val="1"/><c:val val="3"/></c:errBars>"#;

/// The element of the chart one `kind` of one series, and what it states before the series.
fn element(kind: &str) -> (&'static str, &'static str) {
    const STANDARD: &str = r#"<c:grouping val="standard"/>"#;
    match kind {
        "line" | "pair of lines" => ("line", STANDARD),
        "scatter" => ("scatter", r#"<c:scatterStyle val="lineMarker"/>"#),
        "radar" => ("radar", r#"<c:radarStyle val="marker"/>"#),
        "filled radar" => ("radar", r#"<c:radarStyle val="filled"/>"#),
        "area" => ("area", STANDARD),
        "column" | "pair of columns" => (
            "bar",
            r#"<c:barDir val="col"/><c:grouping val="clustered"/>"#,
        ),
        "bar" => (
            "bar",
            r#"<c:barDir val="bar"/><c:grouping val="clustered"/>"#,
        ),
        "stacked column" => ("bar", r#"<c:barDir val="col"/><c:grouping val="stacked"/>"#),
        "stacked bar" => ("bar", r#"<c:barDir val="bar"/><c:grouping val="stacked"/>"#),
        "bubble" => ("bubble", ""),
        "solid column" => (
            "bar3D",
            r#"<c:barDir val="col"/><c:grouping val="clustered"/>"#,
        ),
        "solid line" => ("line3D", STANDARD),
        "solid area" => ("area3D", STANDARD),
        "solid pie" => ("pie3D", ""),
        "pie" => ("pie", ""),
        "doughnut" | "pair of rings" => ("doughnut", ""),
        "pie of a pie" => ("ofPie", r#"<c:ofPieType val="pie"/>"#),
        _ => panic!("no chart of one {kind}"),
    }
}

/// A line of `rgb`, `width` EMU wide.
fn line(rgb: &str, width: u32, dash: &str) -> String {
    format!(r#"<a:ln w="{width}">{}{dash}</a:ln>"#, solid(rgb))
}

fn look(drawn: &str) -> String {
    format!("<c:spPr>{drawn}</c:spPr>")
}

fn marker(stated: &str) -> String {
    format!("<c:marker>{stated}</c:marker>")
}

fn words(values: &[&str]) -> String {
    let points = points(values);
    format!("<c:strRef><c:f>N</c:f><c:strCache>{points}</c:strCache></c:strRef>")
}

/// A reference to the cells holding `points`, which are shown in `format`.
fn numbers(format: &str, points: &str) -> String {
    format!(
        "<c:numRef><c:f>V</c:f><c:numCache><c:formatCode>{format}</c:formatCode>{points}</c:numCache></c:numRef>"
    )
}

/// What the series of a chart one `kind` states by `states` of its shape, its marker, its points, its
/// trendline and its error bars.
fn stated(kind: &str, states: &[&str]) -> String {
    let lined = matches!(kind, "line" | "scatter" | "radar" | "pair of lines");
    let shapes = [
        ("fill", solid(GREEN)),
        ("no fill", "<a:noFill/>".to_owned()),
        ("line", line(GREEN, 28_575, "")),
        ("no line", HIDDEN.to_owned()),
        ("width", WIDE.to_owned()),
        ("dashed", line(GREEN, 19_050, SYS_DASH)),
        ("dash", format!("<a:ln>{SYS_DASH}</a:ln>")),
    ];
    let markers = [
        ("marker", CIRCLE.to_owned()),
        ("marker fill", CIRCLE.to_owned() + &look(&solid(GREEN))),
        (
            "marker line",
            CIRCLE.to_owned() + &look(&line(GREEN, 19_050, "")),
        ),
        ("no marker", r#"<c:symbol val="none"/>"#.to_owned()),
    ];
    let star = if lined {
        marker(r#"<c:symbol val="star"/><c:size val="12"/>"#)
    } else {
        String::new()
    };
    let none = String::new;
    let points = [
        (
            "point",
            star + &look(&(solid(AMBER) + &line(AMBER, 38_100, ""))),
        ),
        ("bare point", none()),
        ("fill point", look(&solid(AMBER))),
        ("same point", look(&solid(GREEN))),
        ("wide point", look(WIDE)),
        ("hidden point", look(HIDDEN)),
        (
            "marker point",
            marker(&(CIRCLE.to_owned() + &look(&solid(AMBER)))),
        ),
        (
            "coloured point",
            look(&format!("<a:ln>{}</a:ln>", solid(AMBER))),
        ),
        ("sized point", marker(r#"<c:size val="14"/>"#)),
        ("empty point", look("")),
        ("unfilled point", look("<a:noFill/>")),
        (
            "empty marker point",
            marker(&(CIRCLE.to_owned() + &look(""))),
        ),
        ("far point", look(&solid(AMBER))),
        ("exploded point", r#"<c:explosion val="20"/>"#.to_owned()),
    ];
    let named = |state: &str| states.contains(&state);
    let mut out = String::new();
    let shape: String = shapes
        .into_iter()
        .filter_map(|(state, drawn)| named(state).then_some(drawn))
        .collect();
    if !shape.is_empty() {
        out += &look(&shape);
    }
    for (state, drawn) in markers {
        if named(state) {
            out += &marker(&drawn);
        }
    }
    for (state, drawn) in points {
        if named(state) {
            let place = if state == "far point" { 7 } else { 1 };
            out += &format!(r#"<c:dPt><c:idx val="{place}"/>{drawn}</c:dPt>"#);
        }
    }
    if named("name labels") {
        out += NAME_LABELS;
    }
    if named("trend") {
        out += &format!(
            r#"<c:trendline>{}<c:trendlineType val="linear"/><c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>"#,
            look(&line(GREEN, 19_050, ""))
        );
    }
    if named("errors") {
        out += ERRORS;
    }
    out
}

/// The words `value` lists, none where it is no list.
fn listed(value: &Value) -> Vec<&str> {
    let list = value.as_array().map_or(&[][..], Vec::as_slice);
    list.iter().map(text).collect()
}

/// Whether the one series of `slide` is drawn as slices.
pub(super) fn sliced(slide: &Value) -> bool {
    matches!(
        text(&slide["kind"]),
        "one pie" | "one doughnut" | "one pair of rings" | "one pie of a pie" | "one solid pie"
    )
}

/// The chart of `slide`, without its axes.
pub(super) fn chart(slide: &Value) -> String {
    let kind = text(&slide["kind"]);
    let kind = kind.strip_prefix("one ").expect("a chart of one series");
    let (states, names) = (listed(&slide["states"]), listed(&slide["names"]));
    let named = |state: &str| states.contains(&state);
    let (x, y) = if matches!(kind, "scatter" | "bubble") {
        ("xVal", "yVal")
    } else {
        ("cat", "val")
    };
    let categories = if named("nameless") {
        String::new()
    } else {
        let across = across::names(kind, &states, &names);
        format!("<c:{x}>{across}</c:{x}>")
    };
    let values: Vec<u8> = (0..names.len().max(4)).map(|i| VALUES[i % 4]).collect();
    let mut held = points(&values);
    if named("gap") {
        held = held.replace(r#"<c:pt idx="2"><c:v>21</c:v></c:pt>"#, "");
    }
    let series = |i: u8, name: &str, stated: &str, values: &str, end: &str| {
        let (name, values) = (words(&[name]), numbers("General", values));
        format!(
            r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx>{name}</c:tx>{stated}{categories}<c:{y}>{values}</c:{y}>{end}</c:ser>"#
        )
    };
    let end = match kind {
        "bubble" => {
            let sizes = numbers("General", &points(&SIZES));
            format!("<c:bubbleSize>{sizes}</c:bubbleSize>")
        }
        "line" | "scatter" => r#"<c:smooth val="0"/>"#.to_owned(),
        _ => String::new(),
    };
    let mut drawn = series(0, "Sales", &stated(kind, &states), &held, &end);
    if kind.starts_with("pair") {
        let count = if named("longer second") { 6 } else { 4 };
        drawn += &series(1, "Costs", "", &points(&COSTS[..count]), "");
    }
    if kind == "bubble" {
        drawn += r#"<c:bubbleScale val="50"/>"#;
    }
    let (element, head) = element(kind);
    let vary = u8::from(!named("alone"));
    format!(
        r#"<c:{element}Chart>{head}<c:varyColors val="{vary}"/>{drawn}<c:axId val="1"/><c:axId val="2"/></c:{element}Chart>"#
    )
}
