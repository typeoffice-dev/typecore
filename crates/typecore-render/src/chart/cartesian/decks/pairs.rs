//! The charts of `pairs.json`, whose second pair of axes is drawn, as `make_deck.py` writes them.

use serde_json::Value;

use super::parts::{NO_MARKER, categories, chart_space, filled, lined, named, numbers, series};
use crate::chart::rig::parts::{stated, states, text};

const LONG: [&str; 4] = ["January 2024", "February 2024", "March 2024", "April 2024"];
/// The values of the series of the first pair and of the second one.
const VALUES: [[f64; 4]; 2] = [[18.0, 24.0, 21.0, 30.0], [30.0, 60.0, 45.0, 70.0]];
/// Where the points of a scatter chart stand across, on one side of the axis they cross or on both.
const ACROSS: [f64; 4] = [1.0, 2.0, 3.0, 4.0];
const SIGNED: [f64; 4] = [-2.0, 1.0, 3.0, 5.0];
const DAYS: [f64; 4] = [45_292.0, 45_293.0, 45_294.0, 45_296.0];
const COLOURS: [&str; 2] = ["4472C4", "ED7D31"];
/// The lines of the second pair: of the axis across and of the one of the values.
const LINES: [&str; 2] = ["7030A0", "00B050"];
const GENERAL: &str = r#"<c:numFmt formatCode="General" sourceLinked="1"/>"#;
const DAILY: &str = r#"<c:numFmt formatCode="d\ mmm" sourceLinked="0"/>"#;
const BETWEEN: &str = r#"<c:crossBetween val="between"/>"#;
const MID: &str = r#"<c:crossBetween val="midCat"/>"#;

/// What one axis states: its element, its number and that of the axis it crosses, the side it is written for,
/// and the rest in the order of the schema.
struct Axis<'a> {
    tag: &'a str,
    ids: [usize; 2],
    place: char,
    turned: bool,
    ends: Option<(f64, f64)>,
    deleted: bool,
    /// Its gridlines, its title and its number format.
    parts: String,
    marks: &'a str,
    labels: &'a str,
    line: Option<&'a str>,
    crosses: String,
    last: &'a str,
}

impl Axis<'_> {
    /// An axis of `pair` stating nothing but its place in the chart: the one across, or the one of the values.
    fn of(pair: usize, values: bool, place: char) -> Self {
        let (across, up) = (2 * pair + 1, 2 * pair + 2);
        Self {
            tag: if values { "valAx" } else { "catAx" },
            ids: if values { [up, across] } else { [across, up] },
            place,
            turned: false,
            ends: None,
            deleted: false,
            parts: String::new(),
            marks: "none",
            labels: "nextTo",
            line: None,
            crosses: crossing("autoZero"),
            last: "",
        }
    }

    fn xml(&self) -> String {
        let Self {
            tag,
            ids: [own, other],
            place,
            parts,
            marks,
            labels,
            crosses,
            last,
            ..
        } = self;
        let way = if self.turned { "maxMin" } else { "minMax" };
        let ends = self.ends.map_or_else(String::new, |(least, most)| {
            format!(r#"<c:max val="{most}"/><c:min val="{least}"/>"#)
        });
        let deleted = u8::from(self.deleted);
        let line = self.line.map_or_else(String::new, |rgb| lined(rgb, 1.0));
        format!(
            r#"<c:{tag}><c:axId val="{own}"/><c:scaling><c:orientation val="{way}"/>{ends}</c:scaling><c:delete val="{deleted}"/><c:axPos val="{place}"/>{parts}<c:majorTickMark val="{marks}"/><c:minorTickMark val="none"/><c:tickLblPos val="{labels}"/>{line}<c:crossAx val="{other}"/>{crosses}{last}</c:{tag}>"#
        )
    }
}

fn crossing(way: &str) -> String {
    format!(r#"<c:crosses val="{way}"/>"#)
}

/// Where the axis `axis` of the second pair crosses the other one: what `states` says after its name, else
/// `unstated`.
fn stated_crossing(states: &[&str], axis: &str, unstated: &str) -> String {
    let name = format!("{axis} ");
    let mut ways = states.iter().filter_map(|state| state.strip_prefix(&name));
    let stated = ways.find_map(|way| {
        let at = way.strip_prefix("at ");
        let at = at.map(|at| format!(r#"<c:crossesAt val="{at}"/>"#));
        at.or_else(|| match way {
            "max" | "min" => Some(crossing(way)),
            "zero" => Some(crossing("autoZero")),
            _ => None,
        })
    });
    stated.unwrap_or_else(|| crossing(unstated))
}

/// The title of an axis, 14 pt.
fn titled(title: &str) -> String {
    format!(
        r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1400"/></a:pPr><a:r><a:rPr lang="en-US" sz="1400"/><a:t>{title}</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#
    )
}

/// The plot of the series of `pair`, drawn as `kind` over `across`, its names or its places.
fn plot(kind: &str, pair: usize, across: &str) -> String {
    let colour = COLOURS[pair];
    let line = matches!(kind, "lines" | "scatter");
    let look = if line {
        lined(colour, 2.25) + NO_MARKER
    } else {
        filled(colour)
    };
    let up = if kind == "scatter" { "yVal" } else { "val" };
    let straight = if line { r#"<c:smooth val="0"/>"# } else { "" };
    let data = across.to_owned() + &numbers(up, &VALUES[pair].map(Some)) + straight;
    let held = series(pair, ["S1", "S2"][pair], &look, &data);
    let ids = [1, 2].map(|id| format!(r#"<c:axId val="{}"/>"#, id + 2 * pair));
    let ids = ids.concat();
    let grouped = |tag: &str, head: &str, grouping: &str, rest: &str| {
        format!(
            r#"<c:{tag}>{head}<c:grouping val="{grouping}"/><c:varyColors val="0"/>{held}{rest}{ids}</c:{tag}>"#
        )
    };
    match kind {
        "columns" | "bars" => {
            let way = if kind == "bars" { "bar" } else { "col" };
            let way = format!(r#"<c:barDir val="{way}"/>"#);
            let gap = format!(r#"<c:gapWidth val="{}"/>"#, [50, 300][pair]);
            grouped("barChart", &way, "clustered", &gap)
        }
        "areas" => grouped("areaChart", "", "standard", ""),
        "scatter" => format!(
            r#"<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{held}{ids}</c:scatterChart>"#
        ),
        _ => grouped("lineChart", "", "standard", r#"<c:marker val="1"/>"#),
    }
}

/// The axes of the first pair, on whose chart, drawn as `under`, the other one stands.
fn first_axes(states: &[&str], under: &str) -> String {
    let has = |state: &str| states.contains(&state);
    let [foot, side] = if under == "bars" {
        ['l', 'b']
    } else {
        ['b', 'l']
    };
    let numbered = under == "scatter";
    let mut across = Axis::of(0, false, foot);
    if numbered {
        across.tag = "valAx";
        across.ends = Some((0.0, 5.0));
        across.parts = GENERAL.to_owned();
        across.last = MID;
    } else {
        across.deleted = has("first deleted");
        across.labels = if has("first none") { "none" } else { "nextTo" };
        across.marks = if has("marks out") { "out" } else { "none" };
        if has("first title") {
            across.parts = titled("First");
        }
        if has("first max") {
            across.crosses = crossing("max");
        }
    }
    let up = Axis {
        ends: Some((0.0, 40.0)),
        parts: GENERAL.to_owned(),
        last: if numbered || under == "areas" {
            MID
        } else {
            BETWEEN
        },
        ..Axis::of(0, true, side)
    };
    across.xml() + &up.xml()
}

/// The axes of the second pair, over which a chart stands drawn as `kind`.
fn second_axes(states: &[&str], kind: &str) -> String {
    let has = |state: &str| states.contains(&state);
    let [foot, far, over] = if kind == "bars" {
        ['l', 't', 'r']
    } else {
        ['b', 'r', 't']
    };
    let up = Axis {
        turned: has("y reversed"),
        ends: Some((0.0, 80.0)),
        deleted: has("y deleted"),
        parts: GENERAL.to_owned(),
        line: Some(LINES[1]),
        crosses: stated_crossing(states, "y", "max"),
        last: if matches!(kind, "areas" | "scatter") {
            MID
        } else {
            BETWEEN
        },
        ..Axis::of(1, true, far)
    };
    let grid = if has("x grid") {
        format!(
            "<c:majorGridlines>{}</c:majorGridlines>",
            lined("C00000", 0.75)
        )
    } else {
        String::new()
    };
    let title = if has("x title") {
        titled("Second")
    } else {
        String::new()
    };
    let numbered = kind == "scatter";
    let (tag, code) = match kind {
        "scatter" => ("valAx", GENERAL),
        "dates" => ("dateAx", DAILY),
        _ => ("catAx", ""),
    };
    let ends = if has("signed") {
        (-4.0, 6.0)
    } else {
        (0.0, 5.0)
    };
    let labels = ["low", "high", "none"];
    let labels = labels.into_iter().find(|at| has(&format!("x {at}")));
    let across = Axis {
        tag,
        turned: has("x reversed"),
        ends: numbered.then_some(ends),
        parts: grid + &title + code,
        marks: if has("marks out") { "out" } else { "none" },
        labels: labels.unwrap_or("nextTo"),
        line: Some(LINES[0]),
        crosses: stated_crossing(states, "x", "autoZero"),
        last: match kind {
            "scatter" => MID,
            "dates" => r#"<c:auto val="1"/><c:baseTimeUnit val="days"/>"#,
            _ => "",
        },
        ..Axis::of(1, false, if has("x max") { over } else { foot })
    };
    up.xml() + &across.xml()
}

/// The chart part of `slide`.
pub(super) fn chart_part(slide: &Value) -> String {
    let states = states(slide);
    let kind = text(&slide["kind"])
        .strip_prefix("pair ")
        .expect("a chart over two pairs");
    let beside = if kind == "bars" { "bars" } else { "columns" };
    let under = stated(&states, "on ").unwrap_or(beside);
    let names = if states.contains(&"long") {
        named(&LONG)
    } else {
        categories()
    };
    let places = |tag: &str, places: [f64; 4]| numbers(tag, &places.map(Some));
    let first = if under == "scatter" {
        places("xVal", ACROSS)
    } else {
        names.clone()
    };
    let (drawn, second) = match kind {
        "scatter" if states.contains(&"signed") => (kind, places("xVal", SIGNED)),
        "scatter" => (kind, places("xVal", ACROSS)),
        "dates" => ("lines", places("cat", DAYS).replace("General", r"d\ mmm")),
        _ => (kind, names),
    };
    let plots = plot(under, 0, &first) + &plot(drawn, 1, &second);
    let axes = first_axes(&states, under) + &second_axes(&states, kind);
    chart_space(slide, &plots, &axes)
}
