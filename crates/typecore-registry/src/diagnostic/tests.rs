use std::collections::BTreeSet;

use super::*;

#[test]
fn a_code_travels_as_its_kebab_text_and_reads_back() {
    for code in Code::ALL {
        assert_eq!(code.as_str().parse::<Code>(), Ok(*code));
        assert_eq!(
            serde_json::to_value(code).unwrap(),
            serde_json::Value::String(code.as_str().into())
        );
    }
    assert!("childNotAllowed".parse::<Code>().is_err());
}

#[test]
fn a_record_serializes_every_field() {
    let d = Diagnostic::new(Code::PropUnknown, "Shape has no prop \"colour\"")
        .prop("colour")
        .expected(["color"]);
    let v = serde_json::to_value(&d).unwrap();
    for field in [
        "code",
        "family",
        "severity",
        "source",
        "call_stack",
        "element",
        "prop",
        "message",
        "expected",
        "expected_range",
        "actual",
        "measured",
        "overflow",
        "fixes",
    ] {
        assert!(v.get(field).is_some(), "{field}: {v}");
    }
    assert_eq!(v["code"], "prop-unknown");
    assert_eq!(v["family"], "source");
    assert_eq!(v["severity"], "Error");
}

#[test]
fn nearest_names_take_misspellings_only() {
    let names = ["Shape", "Slide", "Section", "Picture"];
    assert_eq!(nearest("Shap", names, 3), vec!["Shape"]);
    assert_eq!(nearest("slide", names, 3), vec!["Slide"]);
    assert!(nearest("Zebra", names, 3).is_empty());
}

#[test]
fn wrapping_needs_the_end_of_the_element() {
    let mut source = Source {
        file: "deck.tsx".into(),
        line: 3,
        column: 5,
        end_line: 3,
        end_column: 5,
    };
    assert_eq!(wrap_edits(&source, "P"), None);
    source.end_column = 20;
    let edits = wrap_edits(&source, "P").unwrap();
    assert_eq!(edits[0].text, "<P>");
    assert_eq!((edits[0].line, edits[0].column), (3, 5));
    assert_eq!(edits[1].text, "</P>");
    assert_eq!((edits[1].end_line, edits[1].end_column), (3, 20));
}

/// An element path travels as its text, a key quoted and an index bare, and a node no
/// evaluation placed sends none.
#[test]
fn the_element_path_travels_as_its_text() {
    let mut root = Node::new("Presentation").child(
        Node::new("Section")
            .child("a text child is not counted")
            .child(Node::new("Slide").keyed("intro"))
            .child(Node::new("Slide")),
    );
    root.assign_paths();
    let crate::node::Child::Node(section) = &root.children[0] else {
        panic!("the section");
    };
    let crate::node::Child::Node(second) = &section.children[2] else {
        panic!("the second slide");
    };
    let placed = Diagnostic::new(Code::LayoutUnknown, "m").at(second);
    let json = serde_json::to_value(&placed).expect("serializes");
    assert_eq!(
        json["element"]["path"],
        serde_json::json!("Presentation[0]/Section[0]/Slide[1]")
    );
    let crate::node::Child::Node(first) = &section.children[1] else {
        panic!("the first slide");
    };
    let keyed = Diagnostic::new(Code::LayoutUnknown, "m").at(first);
    assert_eq!(
        serde_json::to_value(&keyed).expect("serializes")["element"]["path"],
        serde_json::json!("Presentation[0]/Section[0]/Slide[\"intro\"]")
    );
    let unplaced = Diagnostic::new(Code::LayoutUnknown, "m").at(&Node::new("Slide"));
    let json = serde_json::to_value(&unplaced).expect("serializes");
    assert!(json["element"].get("path").is_none(), "{json}");
}

#[test]
fn the_shared_and_the_presentation_codes_part_every_code_without_overlap() {
    let shared: BTreeSet<&str> = CORE_CODES.iter().map(|s| s.code.as_str()).collect();
    let slides: BTreeSet<&str> = PRESENTATION_CODES.iter().map(|s| s.code.as_str()).collect();
    assert!(
        shared.is_disjoint(&slides),
        "{:?}",
        shared.intersection(&slides)
    );
    let all: BTreeSet<&str> = Code::ALL.iter().map(|c| c.as_str()).collect();
    assert_eq!(shared.union(&slides).copied().collect::<BTreeSet<_>>(), all);
    assert_eq!(shared.len() + slides.len(), Code::ALL.len());
    assert_eq!(format!("{:?}", Code::KeyDuplicate), "KeyDuplicate");
}
