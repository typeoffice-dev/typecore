use super::*;

#[test]
fn the_prefix_table_is_sorted_so_lookup_finds_every_prefix() {
    assert!(NAMESPACES.windows(2).all(|w| w[0].0 < w[1].0));
    for (p, u) in NAMESPACES {
        assert_eq!(uri_of(p), Some(*u));
    }
    assert_eq!(
        uri_of("a"),
        Some("http://schemas.openxmlformats.org/drawingml/2006/main")
    );
    assert_eq!(uri_of("nope"), None);
}

#[test]
fn an_opaque_fragment_carries_the_declarations_in_scope() {
    let xml = br#"<a:root xmlns:a="urn:a" xmlns:b="urn:b"><b:x v="1"/></a:root>"#;
    let mut r = Reader::new(xml);
    let _root = r.root().unwrap();
    let Item::Start(s) = r.next_item().unwrap() else {
        panic!("expected a child")
    };
    let o = r.capture(&s).unwrap();
    assert!(o.xml.starts_with("<b:x"));
    assert!(o.xml.contains(r#"xmlns:b="urn:b""#));
}

#[test]
fn an_opaque_fragment_declares_only_the_prefixes_it_uses() {
    let xml = br#"<a:root xmlns:a="urn:a" xmlns:b="urn:b" xmlns:c="urn:c" xmlns:mc="urn:mc" xmlns:d="urn:d"><b:x mc:Ignorable="d" v="c:qname"/></a:root>"#;
    let mut r = Reader::new(xml);
    let _root = r.root().unwrap();
    let Item::Start(s) = r.next_item().unwrap() else {
        panic!("expected a child")
    };
    let o = r.capture(&s).unwrap();
    for used in ["b", "c", "mc", "d"] {
        assert!(
            o.xml.contains(&format!("xmlns:{used}=")),
            "{used} in {}",
            o.xml
        );
    }
    assert!(!o.xml.contains("xmlns:a="), "{}", o.xml);
}

#[test]
fn the_root_declares_only_the_namespaces_written() {
    let mut w = Writer::default();
    w.open("p:txBody");
    w.close_start();
    let mut c = w.child();
    c.simple("a:t", "x");
    w.join(c);
    w.end("p:txBody");
    let out = w.finish();
    assert!(out.contains("xmlns:a="));
    assert!(out.contains("xmlns:p="));
    assert!(!out.contains("xmlns:c="));
}

#[test]
fn a_recorded_order_is_restored_only_when_it_names_the_children_present() {
    let items = |n: &[&str]| -> Vec<Vec<Writer>> {
        n.iter()
            .map(|s| {
                let mut w = Writer::default();
                w.out.push_str(s);
                vec![w]
            })
            .collect()
    };
    let mut w = Writer::default();
    assemble(&mut w, items(&["A", "B"]), &[1, 0], &[], &[]);
    assert_eq!(w.out, "BA");
    let mut w = Writer::default();
    assemble(&mut w, items(&["A", "B"]), &[1, 1], &[], &[]);
    assert_eq!(w.out, "AB");
}

#[test]
fn text_with_references_reads_whole_and_attribute_space_stays_as_written() {
    let xml = b"<r a=\"x\ty\nz &amp; &#x41;\">1 &lt; 2 &amp;&#65;&apos;</r>";
    let mut r = Reader::new(xml);
    let root = r.root().unwrap();
    assert_eq!(root.attrs[0].value, "x\ty\nz & A");
    assert_eq!(r.text(&root).unwrap(), "1 < 2 &A'");
    let mut r = Reader::new(b"<r>&bogus;</r>");
    let root = r.root().unwrap();
    assert!(r.text(&root).is_err());
}

#[test]
fn a_prefix_only_an_ignorable_list_names_stays_declared() {
    // Office for Mac declares `mv` on its parts' roots and lists it as ignorable, though no
    // element uses it; the namespace table does not know the prefix.
    let xml = format!(
        r#"<p:sld xmlns:p="{}" xmlns:mc="{MC}" xmlns:mv="urn:schemas-microsoft-com:mac:vml" mc:Ignorable="mv" mc:PreserveAttributes="mv:*"/>"#,
        uri_of("p").unwrap()
    );
    let mut r = Reader::new(xml.as_bytes());
    let root = r.root().unwrap();
    let mut w = Writer::default();
    w.open("p:sld");
    for a in &root.attrs {
        w.unknown_attr(a);
    }
    w.close_empty();
    let out = w.finish();
    assert!(
        out.contains(r#"xmlns:mv="urn:schemas-microsoft-com:mac:vml""#),
        "{out}"
    );
    assert_eq!(out.matches("xmlns:mv=").count(), 1, "{out}");
    assert!(out.contains(r#"mc:Ignorable="mv""#), "{out}");
    // A prefix the table binds to the namespace in scope needs no declaration of its own.
    let xml = format!(
        r#"<p:sld xmlns:p="{}" xmlns:mc="{MC}" xmlns:p14="{}" mc:Ignorable="p14"/>"#,
        uri_of("p").unwrap(),
        uri_of("p14").unwrap()
    );
    let mut r = Reader::new(xml.as_bytes());
    let root = r.root().unwrap();
    assert!(
        root.attrs.iter().all(|a| a.uri != XMLNS),
        "{:?}",
        root.attrs
    );
}
