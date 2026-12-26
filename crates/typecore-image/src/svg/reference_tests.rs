//! A document is counted as it is read: a reference is followed to the element that is drawn for
//! it, and what is read again for an element is counted again.

use typecore_color::Rgb;
use typecore_draw::Paint;

use super::bounds::{Budget, STEPS};
use super::bounds_tests::{HEAD, RECT, drawn, paths, refusal};
use super::tests::{count, read};
use super::*;

const RED: Rgb = Rgb::new(255, 0, 0);
const BLUE: Rgb = Rgb::new(0, 0, 255);
const BLACK: Rgb = Rgb::new(0, 0, 0);

/// The colours the paths of a document are filled with.
fn fills(within: &str) -> Vec<Rgb> {
    let picture = read(&format!("{HEAD}{within}</svg>"));
    let fills = drawn(&picture.list.items);
    let fills = fills
        .iter()
        .map(|path| match path.fill.as_ref().map(|f| &f.paint) {
            Some(Paint::Solid(color)) => color.rgb,
            other => panic!("a colour, got {other:?}"),
        });
    fills.collect()
}

/// Whether `within` is read in `steps`.
fn read_in(steps: u64, within: &str) -> bool {
    match Budget::new(steps).read(&format!("{HEAD}{within}</svg>"), |_| ()) {
        Ok(()) => true,
        Err(why) if why.contains("steps") => false,
        Err(why) => panic!("{why}"),
    }
}

/// A gradient of one stop, which paints its colour.
fn gradient(id: &str, color: &str) -> String {
    format!(r#"<linearGradient id="{id}"><stop stop-color="{color}"/></linearGradient>"#)
}

/// A pattern of `tiles` rectangles.
fn pattern(id: &str, tiles: usize) -> String {
    let tiles = RECT.repeat(tiles);
    format!(r#"<pattern id="{id}" width="1" height="1">{tiles}</pattern>"#)
}

#[test]
fn of_two_elements_of_one_id_a_property_takes_the_last() {
    let filled = r##"<rect width="9" height="9" fill="url(#g)"/>"##;
    let (red, blue) = (gradient("g", "red"), gradient("g", "blue"));
    assert_eq!(fills(&format!("{red}{blue}{filled}")), [BLUE]);
    // One that stands where `usvg` keeps nothing is not among them.
    assert_eq!(
        fills(&format!("{red}<metadata>{blue}</metadata>{filled}")),
        [RED]
    );
    let shapes = |first: usize, last: usize| {
        let (first, last) = (pattern("g", first), pattern("g", last));
        format!("{first}{last}{}", filled.repeat(10_000))
    };
    assert_eq!(paths(&shapes(200, 1)), 10_000);
    assert!(refusal(&shapes(1, 200)).contains("steps"));
}

#[test]
fn of_two_elements_of_one_id_a_use_takes_the_first() {
    let named = |color: &str| format!(r#"<rect id="r" width="9" height="9" fill="{color}"/>"#);
    let used = r##"<use href="#r"/>"##;
    assert_eq!(
        fills(&format!("{}{}{used}", named("red"), named("blue"))),
        [RED, BLUE, RED]
    );
    let uses = |first: usize, last: usize| {
        let group = |shapes: usize| format!(r#"<g id="r">{}</g>"#, RECT.repeat(shapes));
        format!("{}{}{}", group(first), group(last), used.repeat(10_000))
    };
    assert_eq!(paths(&uses(1, 200)), 10_201);
    assert!(refusal(&uses(200, 1)).contains("steps"));
}

#[test]
fn a_run_of_a_text_that_is_used_is_counted_beside_the_element_of_its_id() {
    let clipped = |id: &str| {
        let runs = "<tspan/>".repeat(5_000);
        let shapes = r##"<rect width="9" height="9" clip-path="url(#x)"/>"##.repeat(1_000);
        format!(
            r##"<text id="t"><tspan id="{id}">{runs}</tspan></text><clipPath id="x">{RECT}</clipPath><use href="#t"/><clipPath id="c">{shapes}</clipPath><g clip-path="url(#c)">{RECT}</g>"##
        )
    };
    paths(&clipped("y"));
    assert!(refusal(&clipped("x")).contains("steps"));
}

#[test]
fn a_quoted_reference_is_read_to_its_closing_quote() {
    let filled = r#"<rect width="9" height="9" fill="url('#a)b')"/>"#;
    assert_eq!(
        fills(&format!("{}{filled}", gradient("a)b", "blue"))),
        [BLUE]
    );
    let shapes = filled.repeat(10_000);
    let why = refusal(&format!("{}{shapes}", pattern("a)b", 200)));
    assert!(why.contains("steps"), "{why}");
}

#[test]
fn a_reference_that_is_not_read_leads_nowhere_and_the_shape_is_drawn() {
    for property in [
        r#"fill="url(page.html#g)""#,
        r#"filter="url(page.html#g)""#,
        r#"clip-path="url()""#,
        r##"mask="url(#g" "##,
        r##"style="cursor: url(#g)""##,
    ] {
        let shape = format!(r#"<rect width="9" height="9" {property}/>"#);
        let filled = fills(&format!("{}{shape}", gradient("g", "blue")));
        assert_eq!(filled, [BLACK], "{property}");
    }
}

#[test]
fn the_filters_before_one_that_is_not_read_are_counted() {
    let filter = |primitives: usize| {
        let each = r#"<feOffset dx="1"/>"#.repeat(primitives);
        format!(r#"<filter id="f">{each}</filter>"#)
    };
    let shape = r##"<rect width="9" height="9" filter="url(#f) url('#f')"/>"##;
    assert_eq!(paths(&format!("{}{shape}", filter(100))), 1);
    let why = refusal(&format!("{}{}", filter(100), shape.repeat(10_000)));
    assert!(why.contains("steps"), "{why}");
}

/// A document of the entities `declared` that holds `inside`.
fn typed(declared: &str, inside: &str) -> String {
    format!(
        r#"<!DOCTYPE svg [ {declared} ]><svg xmlns="http://www.w3.org/2000/svg" width="9" height="9">{inside}{RECT}</svg>"#
    )
}

/// A document whose entity `e` stands for `value`, named `times` over.
fn named(value: &str, times: usize) -> String {
    typed(&format!("<!ENTITY e '{value}'>"), &"&e;".repeat(times))
}

fn refused(svg: &str) -> String {
    match read_svg(svg.as_bytes(), 9.0, 9.0, &SvgFonts::new(&[])) {
        Err(ImageError::Malformed(why)) => why,
        other => panic!("refused, got {:?}", other.map(|picture| picture.losses)),
    }
}

#[test]
fn an_entity_of_words_is_read_and_one_of_elements_is_refused() {
    let words = read(&named("words", 10));
    assert_eq!(count(&words, |i| matches!(i, Item::Path(_))), 1);
    let why = refused(&named("<g/>", 1));
    assert!(why.contains("holds elements"), "{why}");
    let why = refused(&named(&"word ".repeat(20_000), 1_000));
    assert!(why.contains("entities of more than"), "{why}");
}

/// The parser gives a text and an attribute an entity declared for the document type alone.
#[test]
fn a_parameter_entity_is_counted_as_any_other() {
    let words = "word ".repeat(20_000);
    let names = "&e;".repeat(1_000);
    for declared in ["% e", "%\n\te", "%e"] {
        let declared = format!("<!ENTITY {declared} '{words}'>");
        for inside in [names.clone(), format!(r#"<g class="{names}"/>"#)] {
            let why = refused(&typed(&declared, &inside));
            assert!(why.contains("entities of more than"), "{why}");
        }
    }
    let drawn = read(&typed("<!ENTITY % e 'words'>", "<desc>&e;</desc>"));
    assert_eq!(count(&drawn, |i| matches!(i, Item::Path(_))), 1);
}

#[test]
fn an_entity_is_looked_for_among_all_declarations() {
    let looked = |declared: String, inside: String| {
        let why = refused(&typed(&declared, &format!("<desc>{inside}</desc>")));
        assert!(why.contains("steps"), "{why}");
    };
    let distinct: String = (0..10_000).map(|i| format!("<!ENTITY e{i} 'x'>")).collect();
    looked(distinct, "&e9999;".repeat(10_000));
    let one_name = "<!ENTITY d 'x'>".repeat(10_000);
    looked(format!("{one_name}<!ENTITY e 'x'>"), "&e;".repeat(10_000));
    // Names that differ in their last letter are compared to their end.
    let long = "n".repeat(4_000);
    let alike = format!("<!ENTITY {long}d 'x'>").repeat(2_000);
    looked(
        format!("{alike}<!ENTITY {long}e 'x'>"),
        format!("&{long}e;").repeat(2_000),
    );
}

#[test]
fn the_parser_makes_no_more_nodes_than_the_bound() {
    // Two nodes for each tag: the element and the text behind it.
    let why = refusal(&"<g/>\n".repeat(1_100_000));
    assert!(why.contains("nodes limit"), "{why}");
}

#[test]
fn a_refused_document_takes_what_was_gone_through() {
    let good = format!("{HEAD}{RECT}</svg>");
    let elements = "<g/>".repeat(100_000);
    let ring = r##"<g id="a"><use href="#b"/></g><g id="b"><use href="#a"/></g>"##;
    let late = [
        format!("{HEAD}{elements}"),
        format!("{HEAD}{elements}{ring}</svg>"),
    ];
    for late in late {
        let budget = Budget::new(STEPS);
        assert!(budget.read(&late, |_| ()).is_err());
        assert!(budget.read(&good, |_| ()).is_ok());
        for _ in 0..100 {
            assert!(budget.read(&late, |_| ()).is_err());
        }
        assert!(budget.read(&good, |_| ()).is_err());
    }
    let budget = Budget::new(STEPS);
    for _ in 0..100 {
        assert!(budget.read("no document", |_| ()).is_err());
    }
    assert!(budget.read(&good, |_| ()).is_ok());
}

#[test]
fn a_reference_taken_over_from_the_element_around_is_counted_for_each() {
    let clipped = |shapes: usize| {
        let clip = RECT.repeat(200);
        let shapes = format!(r#"<g clip-path="inherit">{RECT}</g>"#).repeat(shapes);
        format!(r##"<clipPath id="c">{clip}</clipPath><g clip-path="url(#c)">{shapes}</g>"##)
    };
    paths(&clipped(3));
    assert!(refusal(&clipped(10_000)).contains("steps"));
    let looped = |shapes: usize| {
        let shapes = r#"<rect width="9" height="9" fill="inherit"/>"#.repeat(shapes);
        format!(
            r##"<pattern id="p" width="1" height="1"><g fill="url(#p)">{shapes}</g></pattern>{RECT}"##
        )
    };
    assert_eq!(paths(&looped(3)), 1);
    assert!(refusal(&looped(100)).contains("themselves"));
}

#[test]
fn an_element_that_refers_to_itself_counts_in_each_copy_of_it() {
    let copies = |levels: usize| {
        let mut held =
            r##"<g id="g0"><rect width="9" height="9" fill="url(#p)"/></g>"##.to_string();
        for i in 1..=levels {
            let used = format!(r##"<use href="#g{}"/>"##, i - 1).repeat(2);
            held = format!(r#"<g id="g{i}">{held}{used}</g>"#);
        }
        format!(r#"<pattern id="p" width="1" height="1">{held}</pattern>{RECT}"#)
    };
    assert_eq!(paths(&copies(2)), 1);
    assert!(refusal(&copies(8)).contains("themselves"));
}

#[test]
fn a_paint_inherited_deep_inside_is_as_deep_as_what_it_paints() {
    let chain = |patterns: usize| {
        let (open, close) = ("<g>".repeat(18), "</g>".repeat(18));
        let each: String = (0..patterns)
            .map(|i| {
                let next = i + 1;
                format!(
                    r##"<pattern id="p{i}" width="1" height="1"><g fill="url(#p{next})">{open}{RECT}{close}</g></pattern>"##
                )
            })
            .collect();
        format!(r##"{each}<rect width="9" height="9" fill="url(#p0)"/>"##)
    };
    assert_eq!(paths(&chain(2)), 1);
    assert!(refusal(&chain(5)).contains("deep"));
}

#[test]
fn the_paint_of_a_path_is_counted_for_each_marker_that_takes_it() {
    let marked = |fill: &str| {
        let mark = format!(r#"<path d="M0 0h1v1" fill="{fill}"/>"#).repeat(10);
        let line = "l1 1 1 0".repeat(300);
        let tiles = pattern("p", 200);
        format!(
            r##"{tiles}<marker id="m" markerWidth="9" markerHeight="9">{mark}</marker><path fill="url(#p)" marker-mid="url(#m)" d="M0 0{line}"/>"##
        )
    };
    assert!(paths(&marked("red")) > 1_000);
    assert!(refusal(&marked("context-fill")).contains("steps"));
}

#[test]
fn texts_and_comments_between_elements_are_counted() {
    let comments = |many: usize| "<!---->".repeat(many);
    let selected = |rules: usize, between: usize| {
        let rules = "x + rect { fill: red }".repeat(rules);
        format!("<style>{rules}</style>{}{RECT}", comments(between))
    };
    assert_eq!(fills(&selected(1, 10_000)), [BLACK]);
    assert!(read_in(1 << 20, &selected(400, 1)));
    assert!(!read_in(1 << 20, &selected(400, 10_000)));
    let used = |times: usize, inside: usize| {
        let uses = r##"<use href="#a"/>"##.repeat(times);
        format!(r#"<g id="a">{}{RECT}</g>{uses}"#, comments(inside))
    };
    assert_eq!(paths(&used(3, 10_000)), 4);
    assert!(read_in(1 << 20, &used(50, 1)));
    assert!(!read_in(1 << 20, &used(50, 10_000)));
}

#[test]
fn an_element_a_text_looks_for_through_the_document_is_counted_for_each_look() {
    let looked = |times: usize| {
        let elements = "<g/>".repeat(10_000);
        let looks = r##"<tref href="#z"/>"##.repeat(times);
        format!(r#"{RECT}{elements}<g id="z"/><text>{looks}</text>"#)
    };
    assert_eq!(paths(&looked(3)), 1);
    assert!(refusal(&looked(10_000)).contains("steps"));
}

#[test]
fn an_element_asks_the_properties_of_each_it_stands_in() {
    let inside = |properties: usize| {
        let properties: String = (0..properties).map(|i| format!(" a{i}=\"\"")).collect();
        let (open, close) = (format!("<g{properties}>").repeat(4), "</g>".repeat(4));
        let elements = "<g/>".repeat(100_000);
        format!("{open}{elements}{RECT}{close}")
    };
    assert_eq!(paths(&inside(1)), 1);
    assert!(refusal(&inside(200)).contains("steps"));
}

#[test]
fn a_long_value_is_counted_for_each_selector_that_reads_it() {
    let selected = |rules: usize, words: usize| {
        let rules = "[class~=x] { fill: red }".repeat(rules);
        let class = "a ".repeat(words);
        format!(r#"<style>{rules}</style><rect class="{class}" width="9" height="9"/>"#)
    };
    assert_eq!(fills(&selected(1, 500_000)), [BLACK]);
    assert!(read_in(1 << 20, &selected(400, 1)));
    assert!(!read_in(1 << 20, &selected(400, 20_000)));
}

#[test]
fn a_comment_of_many_equals_signs_is_no_element_of_many_attributes() {
    let equals = "a=b ".repeat(300);
    assert_eq!(paths(&format!("<!-- {equals} -->{RECT}")), 1);
}
