use std::collections::BTreeSet;

use super::*;

const DESIGN: &str = include_str!("../../../../docs/design/agent-authoring.md");

/// The cell's severity: the first of 오류, 경고 and 정보 it names.
fn severity_of(code: &str, cell: &str) -> Severity {
    [
        ("오류", Severity::Error),
        ("경고", Severity::Warning),
        ("정보", Severity::Info),
    ]
    .into_iter()
    .filter_map(|(word, s)| cell.find(word).map(|at| (at, s)))
    .min_by_key(|(at, _)| *at)
    .map(|(_, s)| s)
    .unwrap_or_else(|| panic!("{code}: no severity in {cell:?}"))
}

/// The cells of a section's table rows that start with a code in backticks.
fn rows(heading: &str, next: &str) -> Vec<Vec<&'static str>> {
    let section = DESIGN
        .split(heading)
        .nth(1)
        .and_then(|s| s.split(next).next())
        .unwrap_or_else(|| panic!("the design has {heading}"));
    section
        .lines()
        .filter(|l| l.starts_with("| `"))
        .map(|l| l.trim_matches('|').split(" | ").map(str::trim).collect())
        .collect()
}

/// The family a cell of the family column names, as it travels.
fn family_of(code: &str, cell: &str) -> Family {
    serde_json::from_value(serde_json::Value::String(cell.trim_matches('`').into()))
        .unwrap_or_else(|_| panic!("{code}: no family is named {cell:?}"))
}

/// One code as the design's tables give it: its text, severity, family and
/// `type_expressible`.
type Row = (String, Severity, Family, bool);

/// Every row of the design's 「코드 목록」 table, in order, its `lint-<규칙>` row replaced by
/// the codes of the 「린트 프로파일」 rules that report a `lint-` code, in that table's order,
/// with that table's severity and the `lint-<규칙>` row's family and `type_expressible`.
fn design_rows() -> Vec<Row> {
    let expressible = |code: &str, cell: &str| match cell {
        "예" => true,
        "아니요" => false,
        other => panic!("{code}: type_expressible is {other:?}"),
    };
    let mut out = Vec::new();
    let mut lint = None;
    for cells in rows("### 코드 목록", "\n### ") {
        let code = cells[0].trim_matches('`');
        let flag = expressible(code, cells.last().expect("a row has cells"));
        let family = family_of(code, cells[2]);
        if code == "lint-<규칙>" {
            lint = Some((family, flag));
            continue;
        }
        out.push((code.to_string(), severity_of(code, cells[1]), family, flag));
    }
    let (lint_family, lint_expressible) = lint.expect("the code list has a lint-<규칙> row");
    for cells in rows("## 린트 프로파일", "\n| 프로파일 |") {
        let code = cells[2].trim_matches('`');
        if code.starts_with("lint-") {
            out.push((
                code.to_string(),
                severity_of(code, cells[3]),
                lint_family,
                lint_expressible,
            ));
        }
    }
    out
}

/// Codes the design's table names whose feature is not built yet. A code enters [`Code`] with
/// the work that reports it, together with its entry in the eval mistakes corpus, and leaves
/// this list in the same change.
const NOT_BUILT: &[&str] = &[];

#[test]
fn the_codes_are_the_design_table_in_order_with_its_severity_family_and_type_flag() {
    let ours: Vec<Row> = Code::ALL
        .iter()
        .map(|c| {
            (
                c.as_str().to_string(),
                c.severity(),
                c.family(),
                c.type_expressible(),
            )
        })
        .collect();
    let built: Vec<Row> = design_rows()
        .into_iter()
        .filter(|(code, _, _, _)| !NOT_BUILT.contains(&code.as_str()))
        .collect();
    assert_eq!(ours, built);
}

#[test]
fn every_code_not_built_is_in_the_design_table_and_not_in_the_code_list() {
    let design: Vec<String> = design_rows().into_iter().map(|(c, _, _, _)| c).collect();
    for code in NOT_BUILT {
        assert!(
            design.iter().any(|c| c == code),
            "{code} is not in the design table"
        );
        assert!(
            code.parse::<Code>().is_err(),
            "{code} is built: remove it from NOT_BUILT"
        );
    }
}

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
