//! What names the points of a chart of one series across.

use serde_json::Value;

use super::{listed, numbers, words};
use crate::chart::rig::parts::points;

const ACROSS: [f64; 4] = [1.0, 2.5, 3.2, 4.8];
const DAYS: [u32; 4] = [45_292, 45_323, 45_352, 45_383];

/// The groups over the categories `states` names, the nearest first, each the category it begins at and
/// its name.
fn levels(states: &[&str]) -> Option<&'static [&'static [(u8, &'static str)]]> {
    const YEARS: &[(u8, &str)] = &[(0, "2024"), (2, "2025")];
    states.iter().find_map(|state| {
        let levels: &[&[(u8, &str)]] = match *state {
            "levels across" => &[YEARS],
            "three levels across" => &[YEARS, &[(0, "Plan"), (3, "Forecast")]],
            "late level across" => &[&[(2, "2025")]],
            _ => return None,
        };
        Some(levels)
    })
}

/// The cache `states` calls for of `names`, across a chart one `kind`.
pub(super) fn names(kind: &str, states: &[&str], names: &[&str]) -> String {
    let named = |state: &str| states.contains(&state);
    let crossed = matches!(kind, "scatter" | "bubble");
    let mut names = names.to_vec();
    if named("more names") {
        names.extend(["Q5", "Q6"]);
    }
    if named("fewer names") {
        names.truncate(3);
    }
    if let Some(levels) = levels(states) {
        let inner = points(&names).replace(r#"<c:ptCount val="4"/>"#, "");
        let over = |groups: &&[(u8, &str)]| {
            let group =
                |(at, name): &(u8, &str)| format!(r#"<c:pt idx="{at}"><c:v>{name}</c:v></c:pt>"#);
            let groups: String = groups.iter().map(group).collect();
            format!("<c:lvl>{groups}</c:lvl>")
        };
        let over: String = levels.iter().map(over).collect();
        return format!(
            r#"<c:multiLvlStrRef><c:f>N</c:f><c:multiLvlStrCache><c:ptCount val="4"/><c:lvl>{inner}</c:lvl>{over}</c:multiLvlStrCache></c:multiLvlStrRef>"#
        );
    }
    if named("dates across") {
        return numbers(r"d\ mmm\ yyyy", &points(&DAYS));
    }
    if named("decimals across") {
        return numbers("0.00", &points(&ACROSS));
    }
    if crossed && !named("words across") {
        let held = points(&ACROSS);
        let gap = r#"<c:pt idx="2"><c:v>3.2</c:v></c:pt>"#;
        let held = if named("gap across") {
            held.replace(gap, "")
        } else {
            held
        };
        return numbers("General", &held);
    }
    words(&names)
}

/// The `c:date1904` of the chart of `slide`, where it states one.
pub(in super::super) fn date_system(slide: &Value) -> &'static str {
    let states = listed(&slide["states"]);
    if states.contains(&"first dates") {
        r#"<c:date1904 val="0"/>"#
    } else if states.contains(&"second dates") {
        r#"<c:date1904 val="1"/>"#
    } else {
        ""
    }
}

/// The format the axis of the categories of `slide` states.
pub(in super::super) fn axis_format(slide: &Value) -> &'static str {
    if listed(&slide["states"]).contains(&"axis format") {
        r#"<c:numFmt formatCode="0.0" sourceLinked="0"/>"#
    } else {
        ""
    }
}
