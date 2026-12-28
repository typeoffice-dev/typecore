//! What a data model and a layout definition can make a diagram hold and do together: many
//! nodes each taking much of either are refused, though neither is much by itself.

use typecore_model::schema::dgm;
use typecore_ooxml::read_fragment;

use super::model::Model;
use super::tree::build;
use super::{Layout, Note, TextFit, TextNeed, lay_out};

const NS: &str = r#"xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram""#;

/// A data model of `count` points under the doc point.
pub(super) fn fan(count: usize) -> dgm::DataModelRoot {
    let points: String = (0..count)
        .map(|i| format!(r#"<dgm:pt modelId="p{i}"/>"#))
        .collect();
    let links: String = (0..count)
        .map(|i| format!(r#"<dgm:cxn modelId="c{i}" srcId="doc" destId="p{i}" srcOrd="{i}"/>"#))
        .collect();
    let xml = format!(
        r#"<dgm:dataModel {NS}><dgm:ptLst><dgm:pt modelId="doc" type="doc"/>{points}</dgm:ptLst><dgm:cxnLst>{links}</dgm:cxnLst></dgm:dataModel>"#
    );
    read_fragment(xml.as_bytes()).unwrap()
}

/// A definition whose root holds `list` and `each` for every point under the doc point.
pub(super) fn definition(list: &str, each: &str) -> dgm::DiagramDefinition {
    let xml = format!(
        r#"<dgm:layoutDef {NS}><dgm:layoutNode name="root"><dgm:alg type="lin"/>{list}<dgm:forEach axis="ch" ptType="node">{each}</dgm:forEach></dgm:layoutNode></dgm:layoutDef>"#
    );
    read_fragment(xml.as_bytes()).unwrap()
}

pub(super) fn node(name: &str, content: &str) -> String {
    format!(r#"<dgm:layoutNode name="{name}">{content}</dgm:layoutNode>"#)
}

#[test]
fn what_the_nodes_of_a_diagram_take_together_is_bounded() {
    let made = |points: usize, each: &str| {
        let data = fan(points);
        let def = definition("", each);
        build(&Model::new(&data).unwrap(), &def).map(|tree| tree.nodes.len())
    };
    let constraints = r#"<dgm:constr type="w" val="1"/>"#.repeat(1_000);
    let adjusts = r#"<dgm:adj idx="1" val="0.1"/>"#.repeat(1_000);
    let tests = r#"<dgm:if func="pos" op="equ" val="-1"/>"#.repeat(200);
    let short = "<dgm:constr/>".repeat(60);
    let steps = "1 ".repeat(10_000);
    let cases = [
        (
            "points shown",
            node("n", r#"<dgm:presOf axis="root des"/>"#),
        ),
        ("a name", node(&"n".repeat(20_000), "")),
        (
            "constraints",
            node(
                "n",
                &format!("<dgm:constrLst>{constraints}</dgm:constrLst>"),
            ),
        ),
        (
            "what short constraints take in memory",
            node("n", &format!("<dgm:constrLst>{short}</dgm:constrLst>")),
        ),
        (
            "what makes nothing",
            node("n", &"<dgm:extLst/>".repeat(200)),
        ),
        (
            "the steps of a walk",
            node("n", &format!(r#"<dgm:presOf axis="self" st="{steps}"/>"#)),
        ),
        (
            "the steps of a test",
            format!(
                r#"{}<dgm:choose><dgm:if func="cnt" axis="self" cnt="{steps}" op="equ" val="0"/></dgm:choose>"#,
                node("n", "")
            ),
        ),
        (
            "a shape",
            node(
                "n",
                &format!(
                    r#"<dgm:shape type="rect"><dgm:adjLst>{adjusts}</dgm:adjLst></dgm:shape>"#
                ),
            ),
        ),
        (
            "tests",
            format!("{}<dgm:choose>{tests}</dgm:choose>", node("n", "")),
        ),
    ];
    for (what, each) in cases {
        assert_eq!(made(20, &each), Some(21), "{what}");
        assert_eq!(made(5_000, &each), None, "{what}");
    }
}

#[test]
fn constraints_that_reach_every_node_are_worked_out_within_a_bound() {
    let reached = |points: usize, name: &str| {
        let one = format!(r#"<dgm:constr type="w" for="ch" forName="{name}" val="1"/>"#);
        let list = format!("<dgm:constrLst>{}</dgm:constrLst>", one.repeat(100));
        let each = node("n", r#"<dgm:alg type="sp"/><dgm:shape type="rect"/>"#);
        laid(points, &list, &each).is_some()
    };
    assert!(reached(20, "n"));
    assert!(reached(2_000, "n"));
    // A long name costs its length at every node it is compared with.
    assert!(!reached(2_000, &"n".repeat(20_000)));
}

/// The layout of `count` points, each making what `each` writes, under a root holding `list`.
fn laid(count: usize, list: &str, each: &str) -> Option<Layout> {
    let mut fits = |_: &TextFit<'_>| TextNeed::fitting(true);
    lay_out(&fan(count), &definition(list, each), 1e6, 1e6, &mut fits)
}

#[test]
fn the_name_a_text_moves_with_costs_its_length_at_every_node_it_is_compared_with() {
    let moved = |name: &str| {
        let each = format!(
            r#"<dgm:layoutNode name="t" moveWith="{name}"><dgm:alg type="tx"/><dgm:presOf axis="self"/></dgm:layoutNode>"#
        );
        laid(1_000, "", &each).is_some()
    };
    assert!(moved("shown"));
    assert!(!moved(&"n".repeat(20_000)));
}

#[test]
fn a_constraint_of_a_type_the_schema_does_not_list_is_no_value_of_a_node() {
    let list = |count: usize| {
        let types: String = (0..count)
            .map(|i| format!(r#"<dgm:constr type="x{i}" for="ch" val="1"/>"#))
            .collect();
        format!("<dgm:constrLst>{types}</dgm:constrLst>")
    };
    let each = node("n", r#"<dgm:alg type="sp"/><dgm:shape type="rect"/>"#);
    let (none, many) = (laid(50, "", &each), laid(50, &list(1_000), &each));
    assert_eq!(none.unwrap().work, many.unwrap().work);
}

#[test]
fn a_size_held_at_most_at_another_follows_a_bounded_chain() {
    let notes = |count: usize| {
        let sizes: String = (0..count)
            .map(|i| {
                let next = i + 1;
                format!(
                    r#"<dgm:constr type="primFontSz" for="ch" forName="a{i}" val="20"/><dgm:constr type="primFontSz" for="ch" forName="a{i}" refType="primFontSz" refFor="ch" refForName="a{next}" op="lte"/>"#
                )
            })
            .collect();
        let texts: String = (0..=count)
            .map(|i| {
                node(
                    &format!("a{i}"),
                    r#"<dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/>"#,
                )
            })
            .collect();
        let last =
            format!(r#"<dgm:constr type="primFontSz" for="ch" forName="a{count}" val="20"/>"#);
        let list = format!("<dgm:constrLst>{sizes}{last}</dgm:constrLst>{texts}");
        laid(0, &list, "").unwrap().notes
    };
    assert!(notes(50).is_empty());
    assert_eq!(notes(100), [Note::RuleWorkSpent]);
}
