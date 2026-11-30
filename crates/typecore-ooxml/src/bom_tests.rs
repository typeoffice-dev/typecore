use super::*;

#[test]
fn a_fragment_captured_after_a_byte_order_mark_starts_at_its_own_tag() {
    let xml = "\u{feff}<a:root xmlns:a=\"urn:a\"><a:x v=\"1\"/></a:root>";
    let mut r = Reader::new(xml.as_bytes());
    let _root = r.root().unwrap();
    let Item::Start(s) = r.next_item().unwrap() else {
        panic!("expected a child")
    };
    let o = r.capture(&s).unwrap();
    assert!(o.xml.starts_with("<a:x"), "{}", o.xml);
}
