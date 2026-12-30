//! What names the points of a chart of one series across, and the axis it stands on.

use serde_json::Value;

use super::{listed, numbers, words};
use crate::chart::rig::parts::{points, text};

const ACROSS: [f64; 4] = [1.0, 2.5, 3.2, 4.8];
const DATE: &str = r"d\ mmm\ yyyy";

/// The numbers `states` names the categories by.
fn counted(states: &[&str]) -> Option<&'static [u32]> {
    states.iter().find_map(|state| {
        let numbers: &[u32] = match *state {
            "dates across" => &[45_292, 45_323, 45_352, 45_383],
            "mid months across" => &[45_306, 45_337, 45_366, 45_397],
            "days across" => &[45_292, 45_293, 45_294, 45_295, 45_296, 45_297],
            "gapped days across" => &[45_292, 45_293, 45_296, 45_300],
            "numbers across" => &[1, 2, 5, 9],
            _ => return None,
        };
        Some(numbers)
    })
}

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
    let gap = |held: String, third: &str| {
        let third = format!(r#"<c:pt idx="2"><c:v>{third}</c:v></c:pt>"#);
        if named("gap across") {
            held.replace(&third, "")
        } else {
            held
        }
    };
    if let Some(days) = counted(states) {
        let days = &days[..days.len().min(names.len().max(4))];
        let format = if named("numbers across") {
            "General"
        } else if named("time code") {
            "h:mm"
        } else {
            DATE
        };
        return numbers(format, &gap(points(days), &days[2].to_string()));
    }
    if named("decimals across") {
        return numbers("0.00", &points(&ACROSS));
    }
    if crossed && !named("words across") {
        return numbers("General", &gap(points(&ACROSS), "3.2"));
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

/// The axis across the chart of `slide`, the one with the id 1.
pub(in super::super) fn axis(slide: &Value) -> String {
    let states = listed(&slide["states"]);
    let named = |state: &str| states.contains(&state);
    let dated = named("date axis");
    let hidden = u8::from(!(dated || named("axis labels")));
    if matches!(text(&slide["kind"]), "one scatter" | "one bubble") {
        let (least, most) = if hidden == 0 {
            (45_292, 45_383)
        } else {
            (0, 5)
        };
        let unit = most - least;
        return format!(
            r#"<c:valAx><c:axId val="1"/><c:scaling><c:max val="{most}"/><c:min val="{least}"/></c:scaling><c:delete val="{hidden}"/><c:axPos val="b"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:crossAx val="2"/><c:crossBetween val="between"/><c:majorUnit val="{unit}"/></c:valAx>"#
        );
    }
    let format = if named("axis dates") {
        format!(r#"<c:numFmt formatCode="{DATE}" sourceLinked="0"/>"#)
    } else if named("axis format") {
        r#"<c:numFmt formatCode="0.0" sourceLinked="0"/>"#.to_owned()
    } else {
        r#"<c:numFmt formatCode="General" sourceLinked="1"/>"#.to_owned()
    };
    let chosen = if named("auto off") {
        r#"<c:auto val="0"/>"#
    } else if named("no auto") {
        ""
    } else {
        r#"<c:auto val="1"/>"#
    };
    let (kind, end) = match (dated, named("months")) {
        (false, _) => ("catAx", ""),
        (true, false) => ("dateAx", r#"<c:baseTimeUnit val="days"/>"#),
        (true, true) => ("dateAx", r#"<c:baseTimeUnit val="months"/>"#),
    };
    format!(
        r#"<c:{kind}><c:axId val="1"/><c:scaling/><c:delete val="{hidden}"/><c:axPos val="b"/>{format}<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/>{chosen}{end}</c:{kind}>"#
    )
}
