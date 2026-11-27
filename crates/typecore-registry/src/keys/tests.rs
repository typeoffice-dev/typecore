use super::*;
use crate::node::object;

fn text_body(text: &str) -> Prop {
    object([(
        "p",
        Prop::List(vec![object([(
            "r",
            Prop::List(vec![object([("t", Prop::String(text.into()))])]),
        )])]),
    )])
}

/// A `Shape` as an import prints it.
fn shape(id: f64, name: &str, placeholder: Option<(&str, f64)>, text: &str) -> Node {
    let nv_pr = match placeholder {
        Some((kind, idx)) => object([(
            "ph",
            object([
                ("type", Prop::String(kind.into())),
                ("idx", Prop::Number(idx)),
            ]),
        )]),
        None => Prop::Bool(true),
    };
    let mut node = Node::new("Shape").prop(
        "nvSpPr",
        object([
            (
                "cNvPr",
                object([
                    ("id", Prop::Number(id)),
                    ("name", Prop::String(name.into())),
                ]),
            ),
            ("nvPr", nv_pr),
        ]),
    );
    if !text.is_empty() {
        node = node.prop("txBody", text_body(text));
    }
    node
}

fn picture(id: f64, name: &str) -> Node {
    Node::new("Picture").prop(
        "nvPicPr",
        object([(
            "cNvPr",
            object([
                ("id", Prop::Number(id)),
                ("name", Prop::String(name.into())),
            ]),
        )]),
    )
}

fn keys_of(shapes: &[Child]) -> Vec<String> {
    shapes
        .iter()
        .map(|c| match c {
            Child::Node(n) => n.key.clone().unwrap_or_default(),
            Child::Text(_) => String::new(),
        })
        .collect()
}

fn assign_all(rules: &KeyRules, mut nodes: Vec<Node>) -> (Vec<Node>, BTreeMap<String, String>) {
    let mut children: Vec<Child> = nodes.drain(..).map(Child::from).collect();
    let ids = assign(rules, "Shape", "Group", &mut children);
    let nodes = children
        .into_iter()
        .filter_map(|c| match c {
            Child::Node(n) => Some(n.into_inner()),
            Child::Text(_) => None,
        })
        .collect();
    (nodes, ids)
}

fn keys(nodes: Vec<Node>) -> Vec<String> {
    let (nodes, _) = assign_all(&KeyRules::default(), nodes);
    nodes.iter().map(|n| n.key.clone().unwrap()).collect()
}

#[test]
fn a_glob_matches_the_whole_name() {
    for (pattern, text, matches) in [
        ("Rectangle *", "Rectangle 14", true),
        ("Rectangle *", "Rectangle", false),
        ("Rectangle *", "A Rectangle 14", false),
        ("TextBox ?", "TextBox 5", true),
        ("TextBox ?", "TextBox 15", false),
        ("*", "", true),
        ("*#*", "Tool#12", true),
        ("a*b*c", "aXXbYYc", true),
        ("a*b*c", "aXXbYY", false),
        ("", "", true),
        ("", "x", false),
    ] {
        assert_eq!(glob_matches(pattern, text), matches, "{pattern:?} {text:?}");
    }
}

#[test]
fn a_slug_keeps_the_first_words_in_lower_case_and_drops_punctuation() {
    assert_eq!(
        slug("Q3 2024 Revenue, Growth Plan", 4),
        "q3-2024-revenue-growth"
    );
    assert_eq!(slug("  Hello -- world!  ", 4), "hello-world");
    assert_eq!(
        slug("매출 현황 요약 보고서 최종본", 4),
        "매출-현황-요약-보고서"
    );
    assert_eq!(slug("!!!", 4), "");
    assert_eq!(slug("a (b) c", 2), "a-b");
    assert_eq!(kebab("GraphicFrame"), "graphic-frame");
    assert_eq!(kebab("Shape"), "shape");
}

#[test]
fn only_digits_and_a_vml_id_read_as_a_shape_number() {
    for (value, number, key) in [
        ("2024", true, true),
        ("0", true, true),
        ("", true, false),
        ("_x0000_s1026", true, true),
        ("title", false, false),
        ("shape-2024", false, false),
        ("12a", false, false),
        ("_x0000_", false, false),
        ("_x0000_s", false, false),
    ] {
        assert_eq!(is_shape_number(value), number, "{value:?}");
        assert_eq!(key_is_shape_number(value), key, "{value:?}");
    }
}

#[test]
fn a_placeholder_takes_its_kind_and_a_repeated_kind_its_idx() {
    assert_eq!(
        keys(vec![
            shape(2.0, "Title 1", Some(("title", 0.0)), "Quarterly review"),
            shape(3.0, "Slide Number", Some(("sldNum", 12.0)), "7"),
        ]),
        ["title", "sldNum"]
    );
    // Two body placeholders: the kind alone would name both.
    assert_eq!(
        keys(vec![
            shape(2.0, "", Some(("body", 1.0)), "left"),
            shape(3.0, "", Some(("body", 2.0)), "right"),
            shape(4.0, "", Some(("title", 0.0)), "t"),
        ]),
        ["body-1", "body-2", "title"]
    );
}

#[test]
fn a_placeholder_without_a_type_is_an_object_placeholder() {
    let mut node = shape(2.0, "Content Placeholder 2", None, "");
    node.props.insert(
        "nvSpPr".into(),
        object([
            ("cNvPr", object([("id", Prop::Number(2.0))])),
            (
                "nvPr",
                object([("ph", object([("idx", Prop::Number(1.0))]))]),
            ),
        ]),
    );
    assert_eq!(keys(vec![node]), ["obj"]);
}

#[test]
fn text_comes_before_a_name_and_a_name_before_a_place() {
    assert_eq!(
        keys(vec![
            shape(2.0, "Rectangle 4", None, "Revenue grew 12% year over year"),
            shape(3.0, "Revenue chart frame", None, ""),
            shape(4.0, "", None, ""),
        ]),
        ["revenue-grew-12-year", "revenue-chart-frame", "shape-3"]
    );
}

#[test]
fn a_name_a_generator_gave_yields_to_the_place() {
    let rules = KeyRules {
        generated_names: vec!["Rectangle *".into(), "Picture #*".into()],
        ..KeyRules::default()
    };
    let (nodes, _) = assign_all(
        &rules,
        vec![
            shape(2.0, "Rectangle 4", None, ""),
            picture(3.0, "Picture #7"),
            picture(4.0, "Logo"),
            picture(5.0, "Picture 9"),
        ],
    );
    let keys: Vec<_> = nodes.iter().map(|n| n.key.clone().unwrap()).collect();
    // `Picture 9` matches no pattern, so it is a name; the ordinal counts every picture.
    assert_eq!(keys, ["shape-1", "picture-1", "logo", "picture-9"]);
}

/// A shape as PowerPoint writes it back, with the creation ID an export gave it.
fn returned(id: f64, text: &str, creation: &str) -> Node {
    let mut node = shape(id, "", None, text);
    if let Some(Prop::Object(nv)) = node.props.get_mut("nvSpPr")
        && let Some(Prop::Object(c_nv_pr)) = nv.get_mut("cNvPr")
    {
        c_nv_pr.insert(
            "extLst".into(),
            object([(
                "ext",
                Prop::List(vec![object([
                    (
                        "uri",
                        Prop::String("{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}".into()),
                    ),
                    (
                        "creationId",
                        object([("id", Prop::String(creation.into()))]),
                    ),
                ])]),
            )]),
        );
    }
    node
}

#[test]
fn a_shape_of_a_known_creation_id_takes_its_key_and_no_other_shape_takes_that_key() {
    let rules = KeyRules {
        creation_keys: [("{A}".to_string(), "total".to_string())].into(),
        ..KeyRules::default()
    };
    let (nodes, _) = assign_all(
        &rules,
        vec![
            // Its text slugs to the key the returned shape keeps.
            shape(2.0, "", None, "Total"),
            returned(3.0, "Sum", "{A}"),
            returned(4.0, "Other", "{B}"),
        ],
    );
    let keys: Vec<_> = nodes.iter().map(|n| n.key.clone().unwrap()).collect();
    assert_eq!(keys, ["total-2", "total", "other"]);
}

#[test]
fn a_key_that_reads_as_a_number_takes_its_component_in_front() {
    assert_eq!(
        keys(vec![
            shape(2.0, "", None, "2024"),
            shape(3.0, "1999", None, ""),
        ]),
        ["shape-2024", "shape-1999"]
    );
}

#[test]
fn a_key_a_shape_before_took_gets_a_suffix() {
    assert_eq!(
        keys(vec![
            shape(2.0, "", None, "Total"),
            shape(3.0, "", None, "Total"),
            shape(4.0, "", None, "total"),
            // The text that slugs to the suffixed key takes the next free one.
            shape(5.0, "", None, "Total 2"),
        ]),
        ["total", "total-2", "total-3", "total-2-2"]
    );
}

#[test]
fn groups_and_alternate_content_hold_shapes_that_get_keys_in_document_order() {
    let group = Node::new("Group")
        .prop(
            "nvGrpSpPr",
            object([("cNvPr", object([("id", Prop::Number(10.0))]))]),
        )
        .child(shape(11.0, "", None, "inside"))
        .child(picture(12.0, "inside"));
    let alternate = Node::new(ALTERNATE_CONTENT)
        .child(Node::new("Choice").child(shape(20.0, "", None, "choice")))
        .child(Node::new("Fallback").child(picture(21.0, "")));
    let mut children: Vec<Child> = vec![
        Child::from(shape(2.0, "", None, "first")),
        Child::from(group),
        Child::from(alternate),
        Child::from(Node::new(PRESERVED)),
        Child::from(picture(30.0, "")),
    ];
    let ids = assign(&KeyRules::default(), "Shape", "Group", &mut children);
    let key = |c: &Child| match c {
        Child::Node(n) => n.key.clone(),
        Child::Text(_) => None,
    };
    assert_eq!(key(&children[0]).as_deref(), Some("first"));
    assert_eq!(key(&children[1]).as_deref(), Some("group-1"));
    let Child::Node(group) = &children[1] else {
        unreachable!()
    };
    assert_eq!(keys_of(&group.children), ["inside", "inside-2"]);
    // The wrapper takes no key; the shapes in its branches do.
    let Child::Node(alternate) = &children[2] else {
        unreachable!()
    };
    assert_eq!(alternate.key, None);
    let branches: Vec<Vec<String>> = alternate
        .children
        .iter()
        .map(|b| match b {
            Child::Node(b) => keys_of(&b.children),
            Child::Text(_) => Vec::new(),
        })
        .collect();
    assert_eq!(branches, [vec!["choice"], vec!["picture-2"]]);
    assert_eq!(key(&children[3]), None);
    assert_eq!(key(&children[4]).as_deref(), Some("picture-3"));
    // Each shape number resolves to its shape's key.
    assert_eq!(ids.get("2").map(String::as_str), Some("first"));
    assert_eq!(ids.get("11").map(String::as_str), Some("inside"));
    assert_eq!(ids.get("30").map(String::as_str), Some("picture-3"));
    assert_eq!(ids.len(), 7);
}

#[test]
fn the_first_shape_to_state_a_number_takes_it() {
    let (_, ids) = assign_all(
        &KeyRules::default(),
        vec![
            shape(5.0, "", None, "one"),
            shape(5.0, "", None, "two"),
            shape(6.0, "", None, "three"),
        ],
    );
    assert_eq!(ids.get("5").map(String::as_str), Some("one"));
    assert_eq!(ids.get("6").map(String::as_str), Some("three"));
}

#[test]
fn a_chart_frame_is_named_by_the_frame_it_keeps() {
    let chart = Node::new("Chart").prop(
        "graphicFrame",
        object([(
            "nvGraphicFramePr",
            object([(
                "cNvPr",
                object([
                    ("id", Prop::Number(4.0)),
                    ("name", Prop::String("Revenue Chart".into())),
                ]),
            )]),
        )]),
    );
    let (nodes, ids) = assign_all(&KeyRules::default(), vec![chart]);
    assert_eq!(nodes[0].key.as_deref(), Some("revenue-chart"));
    assert_eq!(ids.get("4").map(String::as_str), Some("revenue-chart"));
}

#[test]
fn a_key_already_given_is_kept_and_taken() {
    let mut given = shape(2.0, "", None, "taken");
    given.key = Some("custom".into());
    let mut other = shape(3.0, "", None, "x");
    other.key = None;
    let (nodes, _) = assign_all(&KeyRules::default(), vec![given, other]);
    assert_eq!(nodes[0].key.as_deref(), Some("custom"));
    assert_eq!(nodes[1].key.as_deref(), Some("x"));
}

#[test]
fn mixed_runs_and_line_breaks_read_in_order() {
    let paragraph = object([(
        "egTextRun",
        Prop::List(vec![
            object([("r", object([("t", Prop::String("Alpha".into()))]))]),
            object([("br", Prop::Bool(true))]),
            object([("fld", object([("t", Prop::String("Beta".into()))]))]),
        ]),
    )]);
    let mut node = shape(2.0, "", None, "");
    node.props.insert(
        "txBody".into(),
        object([("p", Prop::List(vec![paragraph]))]),
    );
    assert_eq!(keys(vec![node]), ["alpha-beta"]);
}
