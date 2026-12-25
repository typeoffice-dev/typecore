use super::*;
use crate::edit::support::apply_to;

const SLIDE: &str = "import { Shape, Slide } from \"@typeslides/components\";\n\nexport default (\n  <Slide>\n    <Shape fill=\"#1F4E79\" name={\"Box\"}>Brand</Shape>\n  </Slide>\n);\n";

fn uses() -> Vec<Use> {
    let fill = SLIDE.find("\"#1F4E79\"").unwrap();
    let name = SLIDE.find("\"Box\"").unwrap();
    let text = SLIDE.find(">Brand<").unwrap() + 1;
    vec![
        Use {
            file: "slides/a.tsx".into(),
            range: fill..fill + 9,
            form: Form::JsxAttribute,
        },
        Use {
            file: "slides/a.tsx".into(),
            range: name..name + 5,
            form: Form::Quoted,
        },
        Use {
            file: "slides/a.tsx".into(),
            range: text..text + 5,
            form: Form::JsxText,
        },
    ]
}

fn text(label: &str) -> VariableMeta {
    VariableMeta {
        label: label.into(),
        kind: VariableKind::Text,
        format: None,
        date: None,
    }
}

#[test]
fn a_new_variable_creates_the_module_with_its_comment_and_the_uses_import_it() {
    let modules = [("slides/a.tsx", SLIDE)];
    let new = NewVariable {
        meta: text("브랜드 색"),
        value: Some("\"#1F4E79\"".into()),
    };
    let patches = use_variable(&modules, VARIABLES, "brand", Some(&new), &uses()).unwrap();
    let module = apply_to(VARIABLES, "", &patches);
    assert_eq!(
        module,
        "/** @variable {\"label\":\"브랜드 색\",\"kind\":\"text\"} */\nexport const brand = \"#1F4E79\";\n"
    );
    let read = variables(VARIABLES, &module).unwrap();
    assert_eq!(read[0].meta.as_ref(), Some(&text("브랜드 색")));
    assert_eq!(read[0].value, Literal::String("#1F4E79".into()));
    assert_eq!(
        apply_to("slides/a.tsx", SLIDE, &patches),
        "import { Shape, Slide } from \"@typeslides/components\";\nimport { brand } from \"../variables\";\n\nexport default (\n  <Slide>\n    <Shape fill={brand} name={brand}>{brand}</Shape>\n  </Slide>\n);\n"
    );
    // A value that is no literal of the kind is refused.
    let computed = NewVariable {
        meta: text("x"),
        value: Some("1 + 1".into()),
    };
    assert!(use_variable(&modules, VARIABLES, "x", Some(&computed), &[]).is_err());
    let number = NewVariable {
        meta: VariableMeta {
            kind: VariableKind::Number,
            ..text("x")
        },
        value: Some("\"1\"".into()),
    };
    assert!(use_variable(&modules, VARIABLES, "x", Some(&number), &[]).is_err());
}

#[test]
fn an_existing_variable_is_pointed_at_and_a_second_is_appended() {
    let vars = "export const brand = \"#1F4E79\";";
    let modules = [("slides/a.tsx", SLIDE), (VARIABLES, vars)];
    let patches = use_variable(&modules, VARIABLES, "brand", None, &uses()[..1]).unwrap();
    assert!(apply_to("slides/a.tsx", SLIDE, &patches).contains("fill={brand}"));
    assert!(use_variable(&modules, VARIABLES, "accent", None, &uses()).is_err());
    let again = NewVariable {
        meta: text("b"),
        value: Some("\"1\"".into()),
    };
    assert!(use_variable(&modules, VARIABLES, "brand", Some(&again), &uses()).is_err());
    let accent = NewVariable {
        meta: text("강조"),
        value: Some("\"#C00000\"".into()),
    };
    let patches = use_variable(&modules, VARIABLES, "accent", Some(&accent), &[]).unwrap();
    assert_eq!(
        apply_to(VARIABLES, vars, &patches),
        "export const brand = \"#1F4E79\";\n/** @variable {\"label\":\"강조\",\"kind\":\"text\"} */\nexport const accent = \"#C00000\";\n"
    );
}

#[test]
fn a_date_variable_writes_its_date_in_its_format_and_rewrites_both() {
    assert_eq!(
        format_date("2026-10-07", "yyyy년 M월 d일").unwrap(),
        "2026년 10월 7일"
    );
    assert_eq!(format_date("2026-03-07", "yy.MM.dd").unwrap(), "26.03.07");
    assert!(format_date("2026-13-01", "yyyy").is_err());
    let day = NewVariable {
        meta: VariableMeta {
            label: "발표일".into(),
            kind: VariableKind::Date,
            format: Some("yyyy년 M월 d일".into()),
            date: Some("2026-10-17".into()),
        },
        value: None,
    };
    let patches = use_variable(&[], VARIABLES, "balpyoil", Some(&day), &[]).unwrap();
    // The module the document lacks is made by a patch that says so, not by a range in a missing file.
    assert!(
        patches.iter().all(|p| p.create && p.range == (0..0)),
        "{patches:?}"
    );
    let created = apply_to(VARIABLES, "", &patches);
    assert_eq!(
        created,
        "/** @variable {\"label\":\"발표일\",\"kind\":\"date\",\"format\":\"yyyy년 M월 d일\",\"date\":\"2026-10-17\"} */\nexport const balpyoil = \"2026년 10월 17일\";\n"
    );
    let moved = apply_to(
        VARIABLES,
        &created,
        &set_variable(
            VARIABLES,
            &created,
            "balpyoil",
            &VariableChange {
                date: Some("2026-11-02".into()),
                format: Some("M/d".into()),
                ..VariableChange::default()
            },
        )
        .unwrap(),
    );
    assert_eq!(
        moved,
        "/** @variable {\"label\":\"발표일\",\"kind\":\"date\",\"format\":\"M/d\",\"date\":\"2026-11-02\"} */\nexport const balpyoil = \"11/2\";\n"
    );
    // A date's value is written from its date, never given.
    let given = VariableChange {
        value: Some("\"x\"".into()),
        ..VariableChange::default()
    };
    assert!(set_variable(VARIABLES, &moved, "balpyoil", &given).is_err());
}

#[test]
fn a_variables_module_holds_only_exported_literal_consts() {
    let good = "/** @variable {\"label\":\"n\",\"kind\":\"number\"} */\nexport const n = -2;\nexport const s = \"a\";\n";
    assert!(variable_problems(VARIABLES, good).is_empty());
    let bad = "import { x } from \"./x\";\nconst local = 1;\nexport const sum = 1 + 1;\nexport let l = \"a\";\n";
    let found = variable_problems(VARIABLES, bad);
    let lines: Vec<u32> = found
        .iter()
        .map(|d| d.source.as_ref().unwrap().line)
        .collect();
    assert_eq!(lines, [1, 2, 3, 4]);
    assert!(found.iter().all(|d| d.code == Code::ValueInvalid));
    // Changing a text variable rewrites its literal; its comment stays when unchanged.
    let changed = set_variable(
        VARIABLES,
        good,
        "n",
        &VariableChange {
            value: Some("3".into()),
            ..VariableChange::default()
        },
    )
    .unwrap();
    assert_eq!(apply_to(VARIABLES, good, &changed), good.replace("-2", "3"));
}

#[test]
fn uses_are_counted_in_the_modules_that_import_the_variables() {
    let vars = "export const brand = \"#1F4E79\";\nexport const unused = 1;\n";
    let a = "import { brand } from \"../variables\";\nconst x = [brand, brand];\n";
    let b = "import { brand as tone } from \"./variables\";\nconst y = tone;\n";
    let c = "const brand = 1;\nconst z = brand;\n";
    let uses = variable_uses(
        &[
            (VARIABLES, vars),
            ("slides/a.tsx", a),
            ("b.ts", b),
            ("c.ts", c),
        ],
        VARIABLES,
    );
    assert_eq!(uses.get("brand"), Some(&3));
    assert_eq!(uses.get("unused"), None);
}

#[test]
fn a_variable_without_a_comment_takes_a_value_of_its_type() {
    let bare = "export const rate = 3;\n";
    let change = |value: Option<&str>, label: Option<&str>| VariableChange {
        value: value.map(Into::into),
        label: label.map(Into::into),
        ..VariableChange::default()
    };
    let changed = set_variable(VARIABLES, bare, "rate", &change(Some("4.5"), None)).unwrap();
    assert_eq!(
        apply_to(VARIABLES, bare, &changed),
        "export const rate = 4.5;\n"
    );
    assert!(set_variable(VARIABLES, bare, "rate", &change(Some("\"a\""), None)).is_err());
    assert!(set_variable(VARIABLES, bare, "rate", &change(None, Some("비율"))).is_err());
}
