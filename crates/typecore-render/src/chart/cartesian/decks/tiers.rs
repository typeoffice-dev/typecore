//! The charts of `tiers.json`, whose categories have levels, as `make_deck.py` writes them.

use serde_json::Value;

use super::parts::{chart_space, filled, lined, numbers, series};
use crate::chart::rig::parts::{points, stated, states, text};

const VALUES: [f64; 6] = [19.0, 24.0, 9.0, 18.0, 25.0, 6.0];
const GOODS: [&str; 6] = ["Dresses", "Tops", "Boots", "Flats", "Bags", "Belts"];
/// The names of the categories by what a slide says of them, the first where it says nothing.
const LEAVES: [(&str, [&str; 6]); 4] = [
    ("short", ["Q1", "Q2", "Q3", "Q4", "Q5", "Q6"]),
    (
        "long names",
        [
            "Dresses for the summer season",
            "Tops",
            "Boots and rubber overshoes",
            "Flats",
            "Bags of leather or cloth",
            "Belts",
        ],
    ),
    (
        "one long name",
        [
            "Dresses",
            "Incomprehensibilities of the internationalization",
            "Boots",
            "Flats",
            "Bags",
            "Belts",
        ],
    ),
    (
        "Korean names",
        ["원피스", "윗옷", "장화", "단화", "가방", "허리띠"],
    ),
];
/// The groups of the second level, each from its first category.
type Groups = [(usize, &'static str); 3];
const KINDS: Groups = [(0, "Clothing"), (2, "Shoes"), (4, "Accessories")];
const GROUPS: [(&str, Groups); 4] = [
    (
        "uneven",
        [(0, "Clothing"), (1, "Shoes"), (4, "Accessories")],
    ),
    (
        "words",
        [
            (0, "Clothing for the summer season"),
            (2, "Shoes and other footwear"),
            (4, "Accessories and all the rest"),
        ],
    ),
    (
        "one word",
        [
            (0, "Clothing"),
            (2, "Internationalizations"),
            (4, "Accessories"),
        ],
    ),
    ("Korean groups", [(0, "의류"), (2, "신발"), (4, "장신구")]),
];
/// Those of the third level.
const TOP: [(usize, &str); 2] = [(0, "Women"), (4, "Everyone")];

/// What `states` names of `held`, else `plain`.
fn chosen<T: Copy>(states: &[&str], held: &[(&str, T)], plain: T) -> T {
    let named = held.iter().find(|(name, _)| states.contains(name));
    named.map_or(plain, |(_, chosen)| *chosen)
}

/// The names of the categories of a slide that states `states`, the innermost level first.
fn levels(states: &[&str]) -> String {
    let level = |groups: &[(usize, &str)]| {
        let point =
            |(at, name): &(usize, &str)| format!(r#"<c:pt idx="{at}"><c:v>{name}</c:v></c:pt>"#);
        format!(
            "<c:lvl>{}</c:lvl>",
            groups.iter().map(point).collect::<String>()
        )
    };
    let leaves = points(&chosen(states, &LEAVES, GOODS));
    let (count, leaves) = leaves.split_at(leaves.find("/>").expect("a count") + 2);
    let outer = level(&chosen(states, &GROUPS, KINDS));
    let top = if states.contains(&"three") {
        level(&TOP)
    } else {
        String::new()
    };
    format!(
        "<c:cat><c:multiLvlStrRef><c:f>A</c:f><c:multiLvlStrCache>{count}<c:lvl>{leaves}</c:lvl>{outer}{top}</c:multiLvlStrCache></c:multiLvlStrRef></c:cat>"
    )
}

/// The axes of the chart, whose bars lie or stand.
fn axes(states: &[&str], lying: bool) -> String {
    let has = |state: &str| states.contains(&state);
    let way = |turned: bool| if turned { "maxMin" } else { "minMax" };
    let (foot, side) = if lying { ('l', 'b') } else { ('b', 'l') };
    let (names, values) = (way(has("reversed names")), way(has("reversed values")));
    let title = if has("title") {
        r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1400"/></a:pPr><a:r><a:rPr lang="en-US" sz="1400"/><a:t>Second</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#
    } else {
        ""
    };
    let marks = stated(states, "marks ").unwrap_or("none");
    let labels = ["high", "low"].into_iter().find(|at| has(at));
    let labels = labels.unwrap_or("nextTo");
    let line = lined("7030A0", 1.0);
    let turn = stated(states, "turn ").map_or_else(String::new, |turn| {
        let turn: i32 = turn.parse().expect("a turn");
        let turn = turn * 60_000;
        format!(r#"<c:txPr><a:bodyPr rot="{turn}" vert="horz"/><a:p><a:pPr><a:defRPr/></a:pPr></a:p></c:txPr>"#)
    });
    let crosses = if has("right") { "max" } else { "autoZero" };
    let offset = stated(states, "offset ").unwrap_or("100");
    let skip = if has("skip 2") {
        r#"<c:tickMarkSkip val="2"/>"#
    } else {
        ""
    };
    let flat = u8::from(has("flat"));
    format!(
        r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="{names}"/></c:scaling><c:delete val="0"/><c:axPos val="{foot}"/>{title}<c:majorTickMark val="{marks}"/><c:minorTickMark val="none"/><c:tickLblPos val="{labels}"/>{line}{turn}<c:crossAx val="2"/><c:crosses val="{crosses}"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="{offset}"/>{skip}<c:noMultiLvlLbl val="{flat}"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="{values}"/><c:max val="40"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="{side}"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx>"#
    )
}

/// The chart part of `slide`.
pub(super) fn chart_part(slide: &Value) -> String {
    let states = states(slide);
    let lying = text(&slide["kind"]) == "tiers bars";
    let way = if lying { "bar" } else { "col" };
    let data = levels(&states) + &numbers("val", &VALUES.map(Some));
    let look = filled("4472C4") + r#"<c:invertIfNegative val="0"/>"#;
    let held = series(0, "S1", &look, &data);
    let plot = format!(
        r#"<c:barChart><c:barDir val="{way}"/><c:grouping val="clustered"/><c:varyColors val="0"/>{held}<c:gapWidth val="100"/><c:axId val="1"/><c:axId val="2"/></c:barChart>"#
    );
    chart_space(slide, &plot, &axes(&states, lying))
}
