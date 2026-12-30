//! The charts of `dates.json`, as `make_deck.py` writes them.

use serde_json::Value;

use super::parts::{Axes, Drawn, chart_space, filled, lined, named, numbers, series};
use crate::chart::rig::parts::{states, text};

/// The days of the points by what a slide says of them, counted as a sheet does from 1900.
const DAYS: [(&str, [f64; 4]); 8] = [
    ("in order", [45_292.0, 45_293.0, 45_296.0, 45_300.0]),
    ("out of order", [45_296.0, 45_292.0, 45_300.0, 45_293.0]),
    ("twice", [45_292.0, 45_294.0, 45_294.0, 45_297.0]),
    ("years apart", [45_292.0, 45_658.0, 46_388.0, 46_753.0]),
    (
        "months out of order",
        [45_352.0, 45_292.0, 45_383.0, 45_323.0],
    ),
    ("numbers", [1.0, 2.5, 5.0, 9.0]),
    ("with hours", [45_292.25, 45_292.75, 45_293.5, 45_296.1]),
    ("small", [1.0, 2.5, 5.0, 9.0]),
];
const VALUES: [f64; 4] = [18.0, 24.0, 21.0, 30.0];
const COLOURS: [&str; 3] = ["4472C4", "ED7D31", "70AD47"];
const IDS: &str = r#"<c:axId val="1"/><c:axId val="2"/>"#;
/// The labels of a series, each the name of its category.
const NAMED: &str = r#"<c:dLbls><c:showLegendKey val="0"/><c:showVal val="0"/><c:showCatName val="1"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>"#;
const LEVELS: &str = r#"<c:cat><c:multiLvlStrRef><c:f>A</c:f><c:multiLvlStrCache><c:ptCount val="4"/><c:lvl><c:pt idx="0"><c:v>Q1</c:v></c:pt><c:pt idx="1"><c:v>Q2</c:v></c:pt><c:pt idx="2"><c:v>Q3</c:v></c:pt><c:pt idx="3"><c:v>Q4</c:v></c:pt></c:lvl><c:lvl><c:pt idx="0"><c:v>2024</c:v></c:pt><c:pt idx="2"><c:v>2025</c:v></c:pt></c:lvl></c:multiLvlStrCache></c:multiLvlStrRef></c:cat>"#;
/// The axis of a solid chart into its depth.
const DEPTH: &str = r#"<c:serAx><c:axId val="5"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="b"/><c:crossAx val="1"/><c:crosses val="autoZero"/></c:serAx>"#;

/// The categories of `slide`.
fn across(slide: &Value, states: &[&str]) -> String {
    let has = |state: &str| states.contains(&state);
    if has("levels") {
        return LEVELS.to_owned();
    }
    let days = text(&slide["days"]);
    let days = DAYS.iter().find(|(name, _)| *name == days);
    let days = days.expect("days").1;
    if has("words of numbers") {
        return named(
            &days
                .map(|day| day.to_string())
                .each_ref()
                .map(String::as_str),
        );
    }
    let mut held = days.map(Some);
    if has("gap") {
        held[2] = None;
    }
    // PowerPoint writes the separator of the machine for a `/`, a point on the one the slides were drawn on.
    let code = text(&slide["code"]).replace('/', ".");
    let held = numbers("cat", &held).replace("General", &code);
    if has("point format") {
        return held.replace(r#"<c:pt idx="1">"#, r#"<c:pt idx="1" formatCode="yyyy">"#);
    }
    held
}

/// The series numbered `number` of `slide`, drawn as `kind` over the values of the column `own` of the sheet.
fn drawn(slide: &Value, states: &[&str], (number, own): (usize, usize), kind: &str) -> String {
    let has = |state: &str| states.contains(&state);
    let colour = COLOURS[number];
    let look = match kind {
        "pie" => String::new(),
        "line" if has("solid") => lined(colour, 2.25),
        "line" => {
            lined(colour, 2.25)
                + r#"<c:marker><c:symbol val="circle"/><c:size val="7"/></c:marker>"#
        }
        _ => filled(colour),
    };
    let labels = if has("named") { NAMED } else { "" };
    let values = VALUES.map(|value| Some(value - 6.0 * own as f64));
    let mut values = numbers("val", &values);
    if has("values") {
        values = values.replace("General", "0.00");
    }
    let smooth = if kind == "line" {
        r#"<c:smooth val="0"/>"#
    } else {
        ""
    };
    let name = ["Sales", "Costs"][own];
    let data = across(slide, states) + &values + smooth;
    series(number, name, &(look + labels), &data)
}

/// The axes of `slide`, those of its second pair after them where it has one.
fn axes(slide: &Value, states: &[&str], lying: bool) -> String {
    let has = |state: &str| states.contains(&state);
    let up = if has("values") {
        Drawn::Labels
    } else {
        Drawn::Nothing
    };
    let axes = Axes {
        lying,
        drawn: [Drawn::Labels, up],
        turned: [has("turned"), false],
        between: [None, Some(if has("mid") { "midCat" } else { "between" })],
        ..Axes::to(40.0)
    };
    let mut first = axes.first();
    let side = if lying { 'l' } else { 'b' };
    let place = format!(r#"<c:axPos val="{side}"/>"#);
    let (code, linked) = (slide["axis"][0].as_str(), slide["axis"][1].as_u64());
    if let Some(linked) = linked {
        let code = code.unwrap_or("General");
        let format = format!(r#"<c:numFmt formatCode="{code}" sourceLinked="{linked}"/>"#);
        first = first.replacen(&place, &(place.clone() + &format), 1);
    }
    let own = |code: &str, linked: u8| {
        format!(r#"<c:axPos val="l"/><c:numFmt formatCode="{code}" sourceLinked="{linked}"/>"#)
    };
    if has("stated values") {
        first = first.replace(&own("General", 1), &own("0", 1));
    }
    if has("unlinked values") {
        first = first.replace(&own("General", 1), &own("General", 0));
    }
    if has("off") {
        first = first.replace("</c:catAx>", r#"<c:auto val="0"/></c:catAx>"#);
    }
    if has("days written") {
        let step =
            r#"<c:auto val="1"/><c:majorUnit val="3"/><c:majorTimeUnit val="days"/></c:dateAx>"#;
        first = first
            .replace("<c:catAx>", "<c:dateAx>")
            .replace("</c:catAx>", step);
    }
    if has("second") {
        let hidden = Axes {
            drawn: [Drawn::Nothing; 2],
            ..axes
        };
        first += &hidden.second();
    }
    first
}

/// The chart part of `slide`.
pub(super) fn chart_part(slide: &Value) -> String {
    let states = states(slide);
    let has = |state: &str| states.contains(&state);
    let kind = text(&slide["kind"]);
    let kind = kind.strip_prefix("dated ").expect("a chart over dates");
    let (each, held): (&str, &[usize]) = match kind {
        "stock" => ("line", &[0, 1, 1]),
        "bar" | "columns and line" => ("column", &[0]),
        _ if has("two series") => (kind, &[0, 1]),
        _ => (kind, &[0]),
    };
    let held = held.iter().enumerate();
    let held: String = held
        .map(|(number, own)| drawn(slide, &states, (number, *own), each))
        .collect();
    let grouped = |tag: &str, head: &str, grouping: &str, rest: &str| {
        format!(
            r#"<c:{tag}>{head}<c:grouping val="{grouping}"/><c:varyColors val="0"/>{held}{rest}{IDS}</c:{tag}>"#
        )
    };
    let gap = r#"<c:gapWidth val="50"/>"#;
    let way = if kind == "bar" { "bar" } else { "col" };
    let way = format!(r#"<c:barDir val="{way}"/>"#);
    let mut axes = axes(slide, &states, kind == "bar");
    let plot = match kind {
        "pie" => {
            axes.clear();
            format!(
                r#"<c:pieChart><c:varyColors val="1"/>{held}<c:firstSliceAng val="0"/></c:pieChart>"#
            )
        }
        "area" => grouped("areaChart", "", "standard", ""),
        "stock" => format!("<c:stockChart>{held}<c:hiLowLines/>{IDS}</c:stockChart>"),
        "line" if has("solid") => {
            axes += DEPTH;
            let plot = grouped("line3DChart", "", "standard", "");
            plot.replace(IDS, &(IDS.to_owned() + r#"<c:axId val="5"/>"#))
        }
        "line" => grouped("lineChart", "", "standard", r#"<c:marker val="1"/>"#),
        "column" if has("solid") => {
            let rest = gap.to_owned() + r#"<c:shape val="box"/>"#;
            let plot = grouped("bar3DChart", &way, "clustered", &rest);
            plot.replace(IDS, &(IDS.to_owned() + r#"<c:axId val="0"/>"#))
        }
        "columns and line" => {
            let line = drawn(slide, &states, (1, 0), "line");
            let ids = if has("second") {
                r#"<c:axId val="3"/><c:axId val="4"/>"#
            } else {
                IDS
            };
            grouped("barChart", &way, "clustered", gap)
                + &format!(
                    r#"<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{line}<c:marker val="1"/>{ids}</c:lineChart>"#
                )
        }
        _ => grouped("barChart", &way, "clustered", gap),
    };
    // The names `aaaa` writes for the days of the week are those of the machine, a Korean one here.
    let space = chart_space(slide, &plot, &axes);
    let space = space.replacen("<c:chart>", r#"<c:lang val="ko-KR"/><c:chart>"#, 1);
    space.replace(r#"<c:showKeys val="1"/>"#, r#"<c:showKeys val="0"/>"#)
}
