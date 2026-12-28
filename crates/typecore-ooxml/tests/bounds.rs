//! What a part can make a reader do is bounded whatever it holds: how deep its elements stand
//! inside one another, how many namespace declarations stand in scope, and how much is kept
//! beyond its own bytes.

use std::fmt::Write as _;
use std::thread;

use typecore_alloc_count::{Counting, bytes_alive, measuring, peak_bytes, reset_peak};
use typecore_ooxml::{
    MAX_DECLARATIONS, MAX_DEPTH, MAX_NESTED, ReadError, ReadFailure, Unknown, read_fragment,
    read_understanding, write_fragment,
};
use typecore_ooxml_derive::Ooxml;

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// An element that holds others of its own type, as a group of shapes does.
#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_GroupShape")]
struct Group {
    #[ooxml(attr = "id")]
    id: Option<String>,
    #[ooxml(child = "p:grpSp")]
    groups: Vec<Group>,
    #[ooxml(child = "p:sp")]
    shape: Option<Shape>,
    #[ooxml(unknown)]
    unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_Shape")]
struct Shape {
    #[ooxml(child = "p:t", simple)]
    text: Option<String>,
    #[ooxml(unknown)]
    unknown: Unknown,
}

const ROOT: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main""#;

/// The least stack a part is read on.
const SMALLEST: usize = 1 << 20;
/// A stack no part of these tests runs out of, so that what is past a bound is told by the
/// answer of the reading.
const AMPLE: usize = 1 << 29;

fn on_stack<T: Send + 'static>(bytes: usize, f: impl FnOnce() -> T + Send + 'static) -> T {
    thread::Builder::new()
        .stack_size(bytes)
        .spawn(f)
        .expect("a thread")
        .join()
        .expect("the reading ends")
}

/// A `p:grpSp` root around `inside`, itself inside `levels` pairs of `open` and `close`.
fn nested(open: &str, close: &str, levels: usize, inside: &str) -> String {
    format!(
        "<p:grpSp {ROOT}>{}{inside}{}</p:grpSp>",
        open.repeat(levels),
        close.repeat(levels)
    )
}

fn read(xml: &str) -> Result<Group, ReadError> {
    read_understanding(xml.as_bytes(), &["p", "p14"])
}

/// What refuses `xml`, read on a stack it cannot run out of; `None` when it reads.
fn refusal(xml: String) -> Option<ReadError> {
    on_stack(AMPLE, move || read(&xml).err())
}

/// Whether `refused` is a refusal for `failure` whose message holds `words`.
fn says(refused: Option<&ReadError>, failure: ReadFailure, words: &str) -> bool {
    refused.is_some_and(|e| e.failure == failure && e.message.contains(words))
}

/// Reads, copies, compares, writes and drops `xml` on the smallest stack.
fn lives(xml: String) {
    on_stack(SMALLEST, move || {
        let group = read(&xml).expect("reads");
        let copy = group.clone();
        assert!(copy == group);
        let out = write_fragment(&copy, "p:grpSp");
        // Written, a kept element stands after the children its parent has to have.
        let again = read(&out).expect("rereads");
        assert!(write_fragment(&again, "p:grpSp") == out);
    });
}

#[test]
fn elements_of_one_type_nest_to_the_bound_and_no_further() {
    let (open, close) = ("<p:grpSp>", "</p:grpSp>");
    lives(nested(open, close, MAX_NESTED - 1, ""));
    let refused = refusal(nested(open, close, MAX_NESTED, ""));
    assert!(
        says(refused.as_ref(), ReadFailure::TooDeep, "p:CT_GroupShape"),
        "{refused:?}"
    );
    assert!(refusal(nested(open, close, 5_000, "")).is_some());
}

#[test]
fn elements_kept_as_written_count_toward_the_depth() {
    let (open, close) = (r#"<x:a xmlns:x="urn:x">"#, "</x:a>");
    lives(nested(open, close, MAX_DEPTH - 1, ""));
    for levels in [MAX_DEPTH, 20_000] {
        let refused = refusal(nested(open, close, levels, ""));
        assert!(
            says(refused.as_ref(), ReadFailure::TooDeep, "deep"),
            "{levels}: {refused:?}"
        );
    }
    // An empty element is one more.
    assert!(refusal(nested(open, close, MAX_DEPTH - 2, "<p:x/>")).is_none());
    assert!(refusal(nested(open, close, MAX_DEPTH - 1, "<p:x/>")).is_some());
}

const FALLBACK: &str = "<mc:AlternateContent><mc:Fallback><p:grpSp>";
const FALLBACK_END: &str = "</p:grpSp></mc:Fallback></mc:AlternateContent>";

#[test]
fn a_branch_of_alternate_content_stands_as_deep_as_it_is_written() {
    lives(nested(FALLBACK, FALLBACK_END, MAX_NESTED - 1, ""));
    assert!(refusal(nested(FALLBACK, FALLBACK_END, MAX_NESTED, "")).is_some());
    // Alternate content directly inside alternate content, with no element between.
    let (open, close) = (
        "<mc:AlternateContent><mc:Fallback>",
        "</mc:Fallback></mc:AlternateContent>",
    );
    assert!(refusal(nested(open, close, MAX_DEPTH, "<p:sp/>")).is_some());
}

#[test]
fn alternate_content_is_read_where_it_stands() {
    let _counting = measuring();
    let text = "x".repeat(200_000);
    let xml = nested(
        FALLBACK,
        FALLBACK_END,
        40,
        &format!("<p:sp><p:t>{text}</p:t></p:sp>"),
    );
    let before = bytes_alive();
    reset_peak();
    let group = read(&xml).expect("reads");
    let peak = peak_bytes() - before;
    drop(group);
    // The text once in the value, once more where it is taken from the input, and the
    // elements around it: nothing of it for each level.
    assert!(peak < 5 * xml.len(), "{peak} bytes for {}", xml.len());
}

#[test]
fn declarations_in_scope_are_bounded() {
    let declared = |n: usize| {
        (0..n).fold(String::new(), |mut out, i| {
            let _ = write!(out, r#" xmlns:n{i}="urn:n{i}""#);
            out
        })
    };
    // Three are the root's.
    let around = |n: usize| format!("<p:grpSp {ROOT}{}><p:sp/></p:grpSp>", declared(n));
    assert_eq!(refusal(around(MAX_DECLARATIONS - 3)), None);
    let refused = refusal(around(MAX_DECLARATIONS - 2));
    assert!(
        says(refused.as_ref(), ReadFailure::TooLarge, "declarations"),
        "{refused:?}"
    );
    // Declarations out of scope are none of them.
    let apart = format!(
        "<p:grpSp {ROOT}>{}</p:grpSp>",
        format!("<p:grpSp{}/>", declared(100)).repeat(50)
    );
    assert_eq!(refusal(apart), None);
}

#[test]
fn what_is_kept_repeats_no_more_declarations_than_its_bytes_allow() {
    let kept = |name: &str, n: usize| {
        format!(
            r#"<p:grpSp {ROOT} xmlns:x="{name}">{}</p:grpSp>"#,
            "<x:a/>".repeat(n)
        )
    };
    // The names in use are short enough for a part that holds nothing else.
    let real = "http://schemas.microsoft.com/office/drawing/2010/main";
    assert_eq!(refusal(kept(real, 5_000)), None);
    let refused = refusal(kept(&format!("urn:{}", "x".repeat(4_000)), 5_000));
    assert!(
        says(refused.as_ref(), ReadFailure::TooLarge, "repeats"),
        "{refused:?}"
    );
}

#[test]
fn a_fragment_declares_what_it_uses_as_it_stood() {
    let read = |xml: &str| read_fragment::<Group>(xml.as_bytes()).expect("reads");
    let kept = |g: &Group| -> Vec<String> {
        let kept = g.unknown.children.iter();
        kept.map(|(_, o)| o.xml.clone()).collect()
    };
    // The innermost declaration of a prefix is the one in scope, and what an element declared
    // is gone after it, an empty one included.
    let group = read(&format!(
        r#"<p:grpSp {ROOT} xmlns:x="urn:out" xmlns:y="urn:y"><x:a xmlns:x="urn:in" y:v="1"/><x:b/><p:grpSp xmlns:x="urn:mid"><x:c/></p:grpSp><x:d><y:e xmlns:y="urn:own"/></x:d></p:grpSp>"#
    ));
    assert_eq!(
        kept(&group),
        [
            r#"<x:a xmlns:y="urn:y" xmlns:x="urn:in" y:v="1"/>"#,
            r#"<x:b xmlns:x="urn:out"/>"#,
            r#"<x:d xmlns:x="urn:out" xmlns:y="urn:y"><y:e xmlns:y="urn:own"/></x:d>"#,
        ]
    );
    assert_eq!(kept(&group.groups[0]), [r#"<x:c xmlns:x="urn:mid"/>"#]);
    // The default namespace goes with every fragment.
    let group = read(&format!(
        r#"<p:grpSp {ROOT} xmlns="urn:d"><a><b/></a><p:c/><e xmlns=""/></p:grpSp>"#
    ));
    assert_eq!(
        kept(&group),
        [
            r#"<a xmlns="urn:d"><b/></a>"#,
            r#"<p:c xmlns="urn:d" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"/>"#,
            r#"<e xmlns=""/>"#,
        ]
    );
}

#[test]
fn attributes_of_one_undeclared_prefix_declare_it_once() {
    let xml = format!(r#"<p:grpSp {ROOT} xmlns:x="urn:x" x:a="1" x:b="2"/>"#);
    let group = read(&xml).expect("reads");
    let out = write_fragment(&group, "p:grpSp");
    assert_eq!(out.matches("xmlns:x=").count(), 1, "{out}");
    assert!(read(&out).expect("rereads") == group);
}

#[test]
fn every_alternate_content_keeps_its_place_among_many() {
    let one = |i: usize| {
        format!(
            r#"<p:grpSp id="a{i}"/><mc:AlternateContent><mc:Choice Requires="p14"><p:grpSp id="b{i}"/><p:grpSp id="c{i}"/></mc:Choice><mc:Fallback><p:x id="d{i}"/></mc:Fallback></mc:AlternateContent>"#
        )
    };
    let xml = nested("", "", 0, &(0..50).map(one).collect::<String>());
    let group = read(&xml).expect("reads");
    assert_eq!(group.groups.len(), 150);
    assert_eq!(group.unknown.alternates.len(), 50);
    let out = write_fragment(&group, "p:grpSp");
    let from = out.find('>').map(|at| &out[at + 1..]);
    assert_eq!(from, xml.find('>').map(|at| &xml[at + 1..]));
}

#[test]
fn what_is_no_markup_is_malformed_whatever_it_holds() {
    let declared = nested("<p:grpSp>", "</p:grpSp>", 1, "");
    for (xml, words) in [
        (declared.replace("</p:grpSp>", ""), "end of input"),
        (
            declared.replace("<p:grpSp>", "<q:grpSp>"),
            "undeclared prefix",
        ),
        (String::new(), "no root"),
    ] {
        let refused = refusal(xml);
        assert!(
            says(refused.as_ref(), ReadFailure::Malformed, words),
            "{refused:?}"
        );
    }
}
