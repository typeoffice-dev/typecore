//! DrawingML alone as a product, for the tests of what a product registers.

use typecore_model::facets::{DRAWING_TABLE, FacetTables};
use typecore_model::schema::a;
use typecore_ooxml::ExtensionSet;
use typecore_registry::{ElementTypeNames, NonVisualPaths, ProductComponents, ProductWriting};

static EXTENSIONS: ExtensionSet = ExtensionSet { codecs: &[] };
static FACETS: FacetTables = FacetTables::new(&[DRAWING_TABLE]);

/// A product of DrawingML with no rules of its own; a test states what it adds over it.
pub const DRAWING: ProductComponents = ProductComponents {
    package: "@typecore/drawing",
    library: None,
    aliases: &[],
    bindings: a::bindings,
    tokens: a::token_bindings,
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
    writing: ProductWriting::NONE,
    rel_attributes: &[],
    shape_references: &[],
    package_writer_sets: &[],
    stated_rel_kinds: &[],
    units: None,
    element_path_example: "Shape[0]",
};
