//! XML read back into nodes: elements as deep as a part may hold them on the smallest stack,
//! alternate content without a copy of what is in it for each branch around it, kept elements
//! before the element that follows them, and a bounded list of what could not be read.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::thread;

use typecore_alloc_count::{Counting, bytes_alive, peak_bytes, reset_peak};
use typecore_ooxml::{MAX_DEPTH, MAX_NESTED};
use typecore_registry::Registry;
use typecore_registry::node::{Child, Node, Prop};

use crate::common::DRAWING;

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The stack of the wasm build, the smallest a deck is read on.
const SMALLEST: usize = 1 << 20;

const GROUP: &str = "a:CT_GvmlGroupShape";

/// A group with what a group states first and `content` after it.
fn group(content: &str) -> String {
    format!(
        r#"<a:grpSp><a:nvGrpSpPr><a:cNvPr id="1" name="G"/><a:cNvGrpSpPr/></a:nvGrpSpPr><a:grpSpPr/>{content}</a:grpSp>"#
    )
}

/// `levels` groups inside one another, `open` before each of the inner ones and `close` after.
fn nested(levels: usize, open: &str, close: &str) -> String {
    (1..levels).fold(group(""), |inside, _| {
        group(&format!("{open}{inside}{close}"))
    })
}

fn read(xml: &str) -> Result<(Node, Vec<String>), String> {
    Registry::new(&DRAWING).node_from_xml(GROUP, xml, &BTreeMap::new())
}

/// How many props in `node`, at any depth, hold the name each group has.
fn named(node: &Node) -> usize {
    let mut count = 0;
    let mut nodes = vec![node];
    let mut props: Vec<&Prop> = Vec::new();
    while let Some(node) = nodes.pop() {
        props.extend(node.props.values());
        nodes.extend(node.children.iter().filter_map(|c| match c {
            Child::Node(n) => Some(&**n),
            _ => None,
        }));
        while let Some(prop) = props.pop() {
            match prop {
                Prop::Object(inner) => props.extend(inner.values()),
                Prop::List(inner) => props.extend(inner),
                Prop::String(name) if name == "G" => count += 1,
                _ => {}
            }
        }
    }
    count
}

#[test]
fn groups_nested_to_the_bound_read_back_on_the_smallest_stack() {
    for (open, close) in [
        ("", ""),
        (
            "<mc:AlternateContent><mc:Fallback>",
            "</mc:Fallback></mc:AlternateContent>",
        ),
    ] {
        let xml = nested(MAX_NESTED, open, close);
        let (node, problems) = thread::Builder::new()
            .stack_size(SMALLEST)
            .spawn(move || read(&xml))
            .expect("a thread")
            .join()
            .expect("read without a panic")
            .expect("reads");
        assert_eq!(problems, Vec::<String>::new());
        assert_eq!(named(&node), MAX_NESTED);
    }
}

#[test]
fn a_fragment_deeper_than_a_part_may_be_is_refused() {
    let deep = |levels: usize| {
        let (open, close) = ("<a:x>".repeat(levels - 1), "</a:x>".repeat(levels - 1));
        format!("<a:grpSp>{open}{close}</a:grpSp>")
    };
    assert!(read(&deep(MAX_DEPTH)).is_ok());
    let refused = read(&deep(MAX_DEPTH + 1)).expect_err("too deep");
    assert!(refused.contains("deep"), "{refused}");
}

#[test]
fn alternate_content_inside_alternate_content_is_not_copied_at_each_level() {
    let peak = |levels: usize| {
        let filled = group(&"<a:grpSp/>".repeat(2_000));
        let xml = (1..levels).fold(filled, |inside, _| {
            group(&format!(
                "<mc:AlternateContent><mc:Fallback>{inside}</mc:Fallback></mc:AlternateContent>"
            ))
        });
        let base = bytes_alive();
        reset_peak();
        read(&xml).expect("reads");
        peak_bytes().saturating_sub(base)
    };
    let (one, many) = (peak(2), peak(40));
    assert!(many < one * 2, "{one} bytes one level deep, {many} at 39");
}

#[test]
fn a_kept_element_stands_before_the_next_element_that_is_read() {
    let content = "<a:x1/><a:x2/><a:sp/><a:x3/><a:grpSp/><a:grpSp/><a:x4/><a:x5/>";
    let xml = format!("<a:grpSp>{content}</a:grpSp>");
    let read = Registry::new(&DRAWING)
        .node_from_xml_preserving(GROUP, &xml, &BTreeMap::new(), 1)
        .expect("reads");
    let kept: Vec<Option<&Prop>> = read
        .node
        .children
        .iter()
        .filter_map(|c| match c {
            Child::Node(n) if n.props.contains_key("src") => Some(n.props.get("before")),
            _ => None,
        })
        .collect();
    let (shape, group) = (Prop::String("a:sp".into()), Prop::String("a:grpSp".into()));
    assert_eq!(kept, [Some(&shape), Some(&shape), Some(&group), None, None]);
    assert_eq!(read.preserved.len(), 5);
}

#[test]
fn what_could_not_be_read_is_listed_up_to_a_bound() {
    let mut attributes = String::new();
    for i in 0..5_000 {
        write!(attributes, r#" x{i}="1""#).expect("a string");
    }
    let (_, problems) = read(&format!("<a:grpSp{attributes}/>")).expect("reads");
    assert_eq!(problems.len(), 1_001);
    assert_eq!(problems[0], "a:grpSp/@x0");
    assert_eq!(problems[1_000], "4000 more");
}
