//! A value outside the enumeration of its attribute is refused where an authored module wrote it,
//! with what the enumeration takes in its place; a module marked imported keeps the value another
//! producer wrote.

use crate::common;

use std::collections::BTreeMap;

use typecore_registry::write::Writer;
use typecore_registry::{
    Code, Diagnostic, ProfileRules, Profiles, Prop, Registry, SchemaOnly, Source, object,
};

const SCENE: &str = "a:CT_Scene3D";
const AUTHORED: &str = "slides/authored.tsx";
const IMPORTED: &str = "slides/imported.tsx";

fn at(file: &str) -> Source {
    Source {
        file: file.to_owned(),
        line: 1,
        column: 1,
        end_line: 1,
        end_column: 2,
    }
}

fn text(text: &str) -> Prop {
    Prop::String(text.to_owned())
}

/// A scene of the camera `camera` whose light falls from `direction`, as the module `file` writes
/// it, and what the writer refuses of it.
fn scene(camera: &str, direction: Prop, file: &str) -> (String, Vec<Diagnostic>) {
    let registry = Registry::new(&common::DRAWING);
    let queries = SchemaOnly(&registry);
    let mut writer = Writer::new(&registry, &queries);
    let rules = ProfileRules {
        imported: vec![IMPORTED.to_owned()],
        authored: Vec::new(),
    };
    writer.profiles = Some(Profiles::new([(AUTHORED, ""), (IMPORTED, "")], &rules));
    let ty = registry.type_of(SCENE).expect("the scene's binding");
    let light = object([("rig", text("threePt")), ("dir", direction)]);
    let props = BTreeMap::from([
        ("camera".to_owned(), object([("prst", text(camera))])),
        ("lightRig".to_owned(), light),
    ]);
    let source = at(file);
    let xml = writer.element(&ty, "a:scene3d", &props, &[], Some(&source), "Scene[0]");
    (xml, writer.findings)
}

/// The one finding of `found`: a value of `prop` the enumeration lacks.
fn refused<'d>(found: &'d [Diagnostic], prop: &str, actual: &str) -> &'d Diagnostic {
    let [refused] = found else {
        panic!("one finding: {found:#?}");
    };
    assert_eq!(refused.code, Code::EnumInvalid, "{refused:#?}");
    assert_eq!(refused.prop.as_deref(), Some(prop));
    assert_eq!(refused.actual.as_deref(), Some(actual));
    assert_eq!(refused.source, Some(at(AUTHORED)));
    refused
}

#[test]
fn a_value_the_enumeration_lists_is_written() {
    let (xml, found) = scene("isometricTopUp", text("tl"), AUTHORED);
    assert!(xml.contains(r#"prst="isometricTopUp""#), "{xml}");
    assert!(xml.contains(r#"dir="tl""#), "{xml}");
    assert_eq!(found, []);
}

#[test]
fn an_authored_value_the_enumeration_lacks_is_refused_with_the_values_of_a_short_one() {
    for (direction, actual) in [
        (text("topLeft"), "topLeft"),
        (text("0deg"), "0deg"),
        (Prop::Number(0.0), "0"),
    ] {
        let (_, found) = scene("orthographicFront", direction, AUTHORED);
        let refused = refused(&found, "dir", actual);
        assert_eq!(
            refused.expected,
            ["tl", "t", "tr", "l", "r", "bl", "b", "br"]
        );
    }
}

#[test]
fn an_authored_value_the_enumeration_lacks_is_refused_with_the_nearest_of_a_long_one() {
    let (_, found) = scene("perspectiveFrnt", text("t"), AUTHORED);
    let refused = refused(&found, "prst", "perspectiveFrnt");
    assert_eq!(
        refused.expected.first().map(String::as_str),
        Some("perspectiveFront")
    );
    assert!(refused.expected.len() <= 5, "{refused:#?}");
}

#[test]
fn an_imported_value_the_enumeration_lacks_is_kept() {
    let (xml, found) = scene("orthographicFront", text("topLeft"), IMPORTED);
    assert!(xml.contains(r#"dir="topLeft""#), "{xml}");
    assert_eq!(found, []);
}
