//! A part written element by element (`Writer::piece`): the elements share the relationships of the
//! one part they stand in, and a part written whole begins its own.

use crate::common;

use typecore_model::relationship::RelTarget;
use typecore_registry::write::Writer;
use typecore_registry::{Child, Node, Prop, Registry, SchemaOnly, object};

const BODY: &str = "a:CT_TextBody";

/// A text body of one run that links `address`.
fn linked(registry: &Registry, address: &str) -> Node {
    let mut run = Node::new(registry.component_name("a:CT_RegularTextRun"));
    let link = object([("rId", Prop::String(address.to_owned()))]);
    run.props
        .insert("rPr".to_owned(), object([("hlinkClick", link)]));
    let mut paragraph = Node::new(registry.component_name("a:CT_TextParagraph"));
    paragraph.children = vec![Child::from(run)].into();
    let mut body = Node::new(registry.component_name(BODY));
    body.children = vec![Child::from(paragraph)].into();
    body
}

#[test]
fn the_elements_of_a_part_share_its_relationships_and_a_part_written_whole_begins_its_own() {
    let registry = Registry::new(&common::DRAWING);
    let queries = SchemaOnly(&registry);
    let mut writer = Writer::new(&registry, &queries);
    let [one, two] = ["https://example.com/1", "https://example.com/2"];
    let states = |xml: Option<String>, id: &str| {
        let xml = xml.expect("a body");
        assert!(xml.contains(&format!(r#"r:id="{id}""#)), "{xml}");
    };
    let related = |writer: &Writer<'_>| -> Vec<(String, RelTarget)> {
        let rels = writer.rels.iter();
        rels.map(|r| (r.id.clone(), r.target.clone())).collect()
    };
    let to = |id: &str, address: &str| (id.to_owned(), RelTarget::External(address.to_owned()));

    // The second element's link stands beside the first's, and one address is one relationship.
    for (address, id) in [(one, "rIdA1"), (two, "rIdA2"), (one, "rIdA1")] {
        let body = linked(&registry, address);
        states(writer.piece(BODY, "a:txBody", &body, "comments"), id);
    }
    assert_eq!(related(&writer), [to("rIdA1", one), to("rIdA2", two)]);

    let body = linked(&registry, two);
    states(writer.part(BODY, "a:txBody", &body, "notes"), "rIdA1");
    assert_eq!(related(&writer), [to("rIdA1", two)]);
}
