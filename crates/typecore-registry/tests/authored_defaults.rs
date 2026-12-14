//! What a product states for an authored element that gives no geometry
//! (`ProductWriting::authored_defaults`) is asked only of an element an authored module wrote
//! whose shape properties are not given as a child element: one whose properties are a child
//! element, one a module marked imported wrote and one written with no profile are written with
//! what they state.

use std::collections::BTreeMap;

use typecore_model::facets::{DRAWING_TABLE, FacetTables};
use typecore_model::schema::a;
use typecore_ooxml::ExtensionSet;
use typecore_registry::write::Writer;
use typecore_registry::{
    Child, ElementTypeNames, Node, NonVisualPaths, ProductComponents, ProductWriting, ProfileRules,
    Profiles, Prop, Registry, SchemaOnly, Source, object,
};

const SHAPE: &str = "a:CT_GvmlShape";
const RECT: &str = r#"<a:prstGeom prst="rect">"#;
const AUTHORED: &str = "slides/authored.tsx";
const IMPORTED: &str = "slides/imported.tsx";

/// States a rectangle in the shape properties of a locked canvas shape.
fn rectangle(ct: &str, props: &mut BTreeMap<String, Prop>) {
    if ct == SHAPE {
        props.insert(
            "spPr".to_owned(),
            object([(
                "prstGeom",
                object([
                    ("prst", Prop::String("rect".to_owned())),
                    ("avLst", Prop::Bool(true)),
                ]),
            )]),
        );
    }
}

static EXTENSIONS: ExtensionSet = ExtensionSet { codecs: &[] };
static FACETS: FacetTables = FacetTables::new(&[DRAWING_TABLE]);

/// DrawingML alone, with a rule for an authored shape that gives no geometry.
static DRAWING: ProductComponents = ProductComponents {
    package: "@typecore/drawing",
    library: None,
    aliases: &[],
    bindings: a::bindings,
    extensions: &EXTENSIONS,
    facets: &FACETS,
    child_wraps: &[],
    wrap_props: &[],
    text_slots: &[],
    reserved_names: &[],
    type_aliases: &[],
    element_types: ElementTypeNames {
        element: "DrawingElement",
        elements: "DrawingElements",
        node: "DrawingNode",
        text: "DrawingText",
    },
    codes: &[],
    non_visual: NonVisualPaths { containers: &[] },
    writing: ProductWriting {
        authored_defaults: rectangle,
        ..ProductWriting::NONE
    },
    rel_attributes: &[],
    shape_references: &[],
    package_writer_sets: &[],
    stated_rel_kinds: &[],
    units: None,
    element_path_example: "Shape[0]",
};

fn profiles() -> Profiles {
    let rules = ProfileRules {
        imported: vec![IMPORTED.to_owned()],
        authored: Vec::new(),
    };
    Profiles::new([(AUTHORED, ""), (IMPORTED, "")], &rules)
}

fn at(file: &str) -> Source {
    Source {
        file: file.to_owned(),
        line: 1,
        column: 1,
        end_line: 1,
        end_column: 2,
    }
}

/// The shape written from `children` at `source`, with the deck's profiles or with none.
fn written(children: &[Child], source: Option<&Source>, profiled: bool) -> String {
    let registry = Registry::new(&DRAWING);
    let queries = SchemaOnly(&registry);
    let mut writer = Writer::new(&registry, &queries);
    writer.profiles = profiled.then(profiles);
    let ty = *registry
        .types()
        .find(|t| t.ct == SHAPE)
        .expect("the shape's binding");
    writer.element(&ty, "a:sp", &BTreeMap::new(), children, source, "Shape[0]")
}

/// The shape properties as a child element stating a frame and no geometry.
fn properties(registry: &Registry) -> Child {
    let mut node = Node::new(registry.component_name("a:CT_ShapeProperties"));
    node.props.insert(
        "xfrm".to_owned(),
        object([(
            "off",
            object([("x", Prop::Number(1.0)), ("y", Prop::Number(2.0))]),
        )]),
    );
    Child::from(node)
}

#[test]
fn an_authored_element_that_gives_no_properties_takes_the_products_default() {
    let xml = written(&[], Some(&at(AUTHORED)), true);
    assert!(xml.contains(RECT), "{xml}");
}

#[test]
fn properties_given_as_a_child_element_are_written_as_they_state() {
    let registry = Registry::new(&DRAWING);
    let xml = written(&[properties(&registry)], Some(&at(AUTHORED)), true);
    assert!(xml.contains(r#"<a:off x="1" y="2"/>"#), "{xml}");
    assert!(!xml.contains("prstGeom"), "{xml}");
}

#[test]
fn an_element_of_a_module_marked_imported_is_written_as_it_states() {
    let xml = written(&[], Some(&at(IMPORTED)), true);
    assert!(!xml.contains("prstGeom"), "{xml}");
}

#[test]
fn an_element_written_with_no_profile_is_written_as_it_states() {
    assert!(!written(&[], Some(&at(AUTHORED)), false).contains("prstGeom"));
    assert!(!written(&[], None, true).contains("prstGeom"));
}
