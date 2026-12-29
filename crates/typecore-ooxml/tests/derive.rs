use typecore_ooxml::value::XsdDouble;
use typecore_ooxml::{Element, Unknown, read_fragment, write_fragment};
use typecore_ooxml_derive::Ooxml;

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Run")]
struct Run {
    #[ooxml(attr = "sz")]
    size: Option<i64>,
    #[ooxml(attr = "lang", required)]
    lang: Option<String>,
    #[ooxml(child = "a:latin")]
    latin: Option<Font>,
    #[ooxml(choice)]
    fill: Option<Fill>,
    #[ooxml(child = "a:t", simple, required)]
    text: Option<String>,
    #[ooxml(unknown)]
    unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Font")]
struct Font {
    #[ooxml(attr = "typeface", required)]
    typeface: Option<String>,
    #[ooxml(unknown)]
    unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
enum Fill {
    #[ooxml(child = "a:noFill")]
    None(Box<Font>),
    #[ooxml(child = "a:solidFill")]
    Solid(Box<Font>),
}

const A: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

fn roundtrip(xml: &str) -> (Run, String) {
    let run: Run = read_fragment(xml.as_bytes()).expect("reads");
    let out = write_fragment(&run, "a:r");
    (run, out)
}

#[test]
fn a_run_round_trips_with_its_unknown_content_in_place() {
    let xml = format!(
        r#"<a:r {A} xmlns:x="urn:x" sz="1800" lang="ko-KR" x:k="1"><a:latin typeface="A"/><x:mark/><a:solidFill typeface="B"/><a:t> 안녕 </a:t></a:r>"#
    );
    let (run, out) = roundtrip(&xml);
    assert_eq!(run.size, Some(1800));
    assert!(matches!(run.fill, Some(Fill::Solid(_))));
    let again: Run = read_fragment(out.as_bytes()).expect("rereads");
    assert_eq!(again, run);
    assert!(
        out.find("<x:mark").unwrap() < out.find("<a:solidFill").unwrap(),
        "{out}"
    );
    assert!(out.contains("<a:t> 안녕 </a:t>"), "{out}");
}

#[test]
fn children_read_out_of_schema_order_are_written_back_in_that_order() {
    let xml = format!(r#"<a:r {A} lang="en"><a:t>x</a:t><a:latin typeface="A"/></a:r>"#);
    let (run, out) = roundtrip(&xml);
    assert_eq!(run.unknown.order, vec![2, 0]);
    assert!(
        out.find("<a:t>").unwrap() < out.find("<a:latin").unwrap(),
        "{out}"
    );
}

#[test]
fn an_edit_that_adds_a_child_keeps_the_others_in_their_order() {
    // The recorded order holds for the children still there; the added one goes where
    // the schema puts it among them.
    let xml = format!(r#"<a:r {A} lang="en"><a:t>x</a:t><a:latin typeface="A"/></a:r>"#);
    let (mut run, _) = roundtrip(&xml);
    run.fill = Some(Fill::None(Box::new(Font {
        typeface: Some("C".into()),
        unknown: Unknown::default(),
    })));
    let out = write_fragment(&run, "a:r");
    let (latin, fill, t) = (
        out.find("<a:latin").unwrap(),
        out.find("<a:noFill").unwrap(),
        out.find("<a:t>").unwrap(),
    );
    assert!(fill < t && t < latin, "{out}");
}

#[test]
fn an_edit_that_removes_a_child_keeps_the_alternate_content_of_the_others() {
    // Alternate content stays wrapped around its children when a child before it is
    // taken away.
    let xml = format!(
        r#"<a:r {A} xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" lang="en"><a:latin typeface="A"/><mc:AlternateContent><mc:Choice Requires="a"><a:solidFill typeface="B"/></mc:Choice><mc:Fallback><a:noFill typeface="C"/></mc:Fallback></mc:AlternateContent><a:t>x</a:t></a:r>"#
    );
    let (mut run, out) = roundtrip(&xml);
    assert!(out.contains("<mc:AlternateContent>"), "{out}");
    run.latin = None;
    let out = write_fragment(&run, "a:r");
    assert!(
        out.contains(r#"Requires="a"><a:solidFill typeface="B"/></mc:Choice>"#),
        "{out}"
    );
}

#[test]
fn a_missing_required_value_reads_and_is_reported() {
    let xml = format!(r#"<a:r {A}><a:latin/></a:r>"#);
    let (run, _) = roundtrip(&xml);
    let mut missing = Vec::new();
    run.missing_required(&mut missing);
    missing.sort();
    assert_eq!(
        missing,
        vec!["a:CT_Font@typeface", "a:CT_Run/text", "a:CT_Run@lang"]
    );
}

#[test]
fn the_written_root_declares_only_what_it_uses() {
    let xml = format!(
        r#"<a:r {A} xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" lang="en"><a:t>x</a:t></a:r>"#
    );
    let (_, out) = roundtrip(&xml);
    assert!(out.starts_with(r#"<a:r xmlns:a="#), "{out}");
    assert!(!out.contains("xmlns:p="), "{out}");
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_Text")]
struct MathText {
    #[ooxml(attr = "xml:space")]
    space: Option<String>,
    #[ooxml(text)]
    text: Option<String>,
    #[ooxml(unknown)]
    unknown: Unknown,
}

#[test]
fn an_element_with_attributes_and_text_keeps_both() {
    let xml = r#"<m:t xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" xml:space="preserve"> a &amp; b </m:t>"#;
    let t: MathText = read_fragment(xml.as_bytes()).expect("reads");
    assert_eq!(t.text.as_deref(), Some(" a & b "));
    assert_eq!(t.space.as_deref(), Some("preserve"));
    let out = write_fragment(&t, "m:t");
    assert!(
        out.contains(r#"xml:space="preserve"> a &amp; b </m:t>"#),
        "{out}"
    );
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "p:CT_Slide")]
struct Slide {
    #[ooxml(child = "p:transition")]
    transition: Option<Font>,
    #[ooxml(child = "p:timing")]
    timing: Option<Font>,
    #[ooxml(unknown)]
    unknown: Unknown,
}

const MCX: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main""#;

#[test]
fn an_understood_choice_is_read_into_fields_and_written_back_in_its_wrapper() {
    let xml = format!(
        r#"<p:sld {MCX}><mc:AlternateContent><mc:Choice Requires="p14"><p:transition typeface="vortex"/></mc:Choice><mc:Fallback><p:transition typeface="fade"/></mc:Fallback></mc:AlternateContent><p:timing typeface="t"/></p:sld>"#
    );
    let slide: Slide =
        typecore_ooxml::read_understanding(xml.as_bytes(), &["p", "p14"]).expect("reads");
    assert_eq!(
        slide
            .transition
            .as_ref()
            .and_then(|t| t.typeface.as_deref()),
        Some("vortex")
    );
    assert_eq!(slide.unknown.alternates.len(), 1);
    let out = write_fragment(&slide, "p:sld");
    let reread: Slide =
        typecore_ooxml::read_understanding(out.as_bytes(), &["p", "p14"]).expect("rereads");
    assert_eq!(reread, slide, "{out}");
    assert!(
        out.contains(
            r#"<mc:Choice Requires="p14"><p:transition typeface="vortex"/></mc:Choice><mc:Fallback"#
        ),
        "{out}"
    );
    assert!(out.contains("xmlns:p14="), "{out}");
}

/// A namespace that exists only to be required, declared on the `mc:Choice` itself, as
/// PowerPoint writes the chartex version `cx1`.
const CX1: &str = "http://schemas.microsoft.com/office/drawing/2015/9/8/chartex";

#[test]
fn a_choice_understood_by_a_namespace_the_table_lacks_declares_it_when_written() {
    let xml = format!(
        r#"<p:sld {MCX}><mc:AlternateContent><mc:Choice xmlns:cx1="{CX1}" Requires="cx1"><p:transition typeface="chartex"/></mc:Choice><mc:Fallback/></mc:AlternateContent></p:sld>"#
    );
    let slide: Slide =
        typecore_ooxml::read_understanding_with(xml.as_bytes(), &["p"], &[CX1]).expect("reads");
    assert_eq!(
        slide
            .transition
            .as_ref()
            .and_then(|t| t.typeface.as_deref()),
        Some("chartex")
    );
    let out = write_fragment(&slide, "p:sld");
    assert!(
        out.contains(&format!(
            r#"<mc:Choice xmlns:cx1="{CX1}" Requires="cx1"><p:transition typeface="chartex"/></mc:Choice><mc:Fallback/>"#
        )),
        "{out}"
    );
    let reread: Slide =
        typecore_ooxml::read_understanding_with(out.as_bytes(), &["p"], &[CX1]).expect("rereads");
    assert_eq!(reread, slide, "{out}");
    // Without the namespace understood, the branch is not taken.
    let plain: Slide = typecore_ooxml::read_understanding(xml.as_bytes(), &["p"]).expect("reads");
    assert!(plain.transition.is_none());
}

#[test]
fn a_choice_the_reader_does_not_understand_stays_opaque() {
    let xml = format!(
        r#"<p:sld {MCX}><mc:AlternateContent><mc:Choice Requires="p14"><p:transition typeface="vortex"/></mc:Choice></mc:AlternateContent></p:sld>"#
    );
    let slide: Slide = read_fragment(xml.as_bytes()).expect("reads");
    assert!(slide.transition.is_none());
    assert_eq!(slide.unknown.children.len(), 1);
}

#[test]
fn the_fallback_is_read_into_fields_when_no_choice_is_understood() {
    let xml = format!(
        r#"<p:sld {MCX} xmlns:v="urn:schemas-microsoft-com:vml"><mc:AlternateContent><mc:Choice Requires="v"><p:transition typeface="vml"/></mc:Choice><mc:Fallback><p:transition typeface="plain"/></mc:Fallback></mc:AlternateContent></p:sld>"#
    );
    let slide: Slide =
        typecore_ooxml::read_understanding(xml.as_bytes(), &["p", "p14"]).expect("reads");
    assert_eq!(
        slide
            .transition
            .as_ref()
            .and_then(|t| t.typeface.as_deref()),
        Some("plain")
    );
    let out = write_fragment(&slide, "p:sld");
    assert!(
        out.contains(r#"<mc:Fallback><p:transition typeface="plain"/></mc:Fallback>"#),
        "{out}"
    );
    let reread: Slide =
        typecore_ooxml::read_understanding(out.as_bytes(), &["p", "p14"]).expect("rereads");
    assert_eq!(reread, slide);
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
enum Bins {
    #[ooxml(child = "a:binCount", simple)]
    Count(i64),
    #[ooxml(child = "a:binSize", simple)]
    Size(XsdDouble),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Binning")]
struct Binning {
    #[ooxml(child = "a:axisId", simple)]
    axis_id: Vec<String>,
    #[ooxml(choice)]
    bins: Option<Bins>,
    #[ooxml(unknown)]
    unknown: Unknown,
}

/// A simple element has no attributes to read into its field, so one carrying an
/// attribute (as a generator writing `val` where the schema has text does) is kept
/// whole, in place, and written back unchanged; one without stays typed.
#[test]
fn a_simple_element_with_an_attribute_is_kept_whole_in_place() {
    let xml = format!(
        r#"<a:binning {A}><a:axisId>7</a:axisId><a:axisId val="0"/><a:binCount val="5"/></a:binning>"#
    );
    let b: Binning = read_fragment(xml.as_bytes()).expect("reads");
    assert_eq!(b.axis_id, vec!["7".to_owned()]);
    assert_eq!(b.bins, None);
    assert_eq!(b.unknown.children.len(), 2);
    // The kept elements carry their namespace declarations, so the written text is
    // checked by reading it back: the same field, the same kept elements, in order.
    let out = write_fragment(&b, "a:binning");
    let again: Binning = read_fragment(out.as_bytes()).expect("rereads");
    assert_eq!(again, b, "{out}");
    let typed = out
        .find("<a:axisId>7</a:axisId>")
        .expect("the typed axis id");
    let kept_axis = out.find(r#"val="0""#).expect("the kept axis id");
    let kept_bins = out.find(r#"val="5""#).expect("the kept bin count");
    assert!(typed < kept_axis && kept_axis < kept_bins, "{out}");

    let plain =
        format!(r#"<a:binning {A}><a:axisId>7</a:axisId><a:binCount>5</a:binCount></a:binning>"#);
    let b: Binning = read_fragment(plain.as_bytes()).expect("reads");
    assert_eq!(b.bins, Some(Bins::Count(5)));
    assert!(b.unknown.children.is_empty());
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
enum ValBins {
    #[ooxml(child = "a:binCount", simple, value_attr = "val")]
    Count(i64),
    #[ooxml(child = "a:binSize", simple, value_attr = "val")]
    Size(XsdDouble),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Binning")]
struct ValBinning {
    #[ooxml(child = "a:axisId", simple, value_attr = "val")]
    axis_id: Vec<i64>,
    #[ooxml(choice)]
    bins: Option<ValBins>,
    #[ooxml(unknown)]
    unknown: Unknown,
}

/// A simple element declared with `value_attr` reads its value from that attribute or, as
/// the schema gives it, from its text, and writes it in the attribute; one carrying any
/// other attribute is kept whole, as for any simple element.
#[test]
fn a_simple_element_with_a_value_attribute_reads_either_form_and_writes_the_attribute() {
    let xml = format!(
        r#"<a:binning {A}><a:axisId val="0"/><a:axisId>1</a:axisId><a:axisId val="2" b="x"/><a:binSize>2.5</a:binSize></a:binning>"#
    );
    let b: ValBinning = read_fragment(xml.as_bytes()).expect("reads");
    assert_eq!(b.axis_id, vec![0, 1]);
    assert_eq!(b.bins, Some(ValBins::Size(XsdDouble::from(2.5))));
    assert_eq!(b.unknown.children.len(), 1);
    let out = write_fragment(&b, "a:binning");
    assert!(
        out.contains(r#"<a:axisId val="0"/><a:axisId val="1"/>"#),
        "{out}"
    );
    assert!(out.contains(r#"<a:binSize val="2.5"/>"#), "{out}");
    let again: ValBinning = read_fragment(out.as_bytes()).expect("rereads");
    assert_eq!(again, b, "{out}");

    let count = format!(r#"<a:binning {A}><a:binCount val="5"/></a:binning>"#);
    let b: ValBinning = read_fragment(count.as_bytes()).expect("reads");
    assert_eq!(b.bins, Some(ValBins::Count(5)));
    assert!(b.unknown.children.is_empty());
    let out = write_fragment(&b, "a:binning");
    assert!(out.contains(r#"<a:binCount val="5"/>"#), "{out}");

    let binding = <ValBinning as typecore_ooxml::Bound>::binding();
    assert_eq!(binding.fields[0].value_attr, Some("val"));
    let choice = binding.fields[1].choice.expect("a choice")();
    assert!(choice.variants.iter().all(|v| v.value_attr == Some("val")));
    assert_eq!(
        <Binning as typecore_ooxml::Bound>::binding().fields[0].value_attr,
        None
    );
}

#[test]
fn a_type_answers_the_child_elements_it_declares_by_name() {
    let run = <Run as typecore_ooxml::Bound>::binding();
    let latin = run.child("a:latin", None).expect("a field");
    assert_eq!(latin.field.field, "latin");
    assert_eq!(latin.element.expect("a type")().ct, "a:CT_Font");
    let fill = run.child("a:solidFill", None).expect("a variant");
    assert_eq!(fill.field.field, "fill");
    assert_eq!(fill.element.expect("a type")().ct, "a:CT_Font");
    let text = run.child("a:t", None).expect("a simple element");
    assert!(text.field.required && text.element.is_none());
    assert!(run.child("a:r", None).is_none());
    let bins = <ValBinning as typecore_ooxml::Bound>::binding();
    let count = bins.child("a:binCount", None).expect("a simple variant");
    assert_eq!((count.field.field, count.value_attr), ("bins", Some("val")));
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Latin")]
struct WithLatin {
    #[ooxml(child = "a:latin", required)]
    latin: Option<Box<Font>>,
    #[ooxml(unknown)]
    unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Ea")]
struct WithEa {
    #[ooxml(child = "a:ea", required)]
    ea: Option<Box<Font>>,
    #[ooxml(unknown)]
    unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
enum Shared {
    #[ooxml(child = "a:cache")]
    Latin(Box<WithLatin>),
    #[ooxml(child = "a:cache")]
    Ea(Box<WithEa>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Caches")]
struct Caches {
    #[ooxml(choice)]
    cache: Vec<Shared>,
    #[ooxml(unknown)]
    unknown: Unknown,
}

#[test]
fn an_element_name_two_variants_share_reads_as_the_one_declaring_its_children() {
    let xml = format!(
        r#"<a:caches {A}><a:cache><a:ea typeface="E"/></a:cache><a:cache><a:latin typeface="L"/></a:cache></a:caches>"#
    );
    let caches: Caches = read_fragment(xml.as_bytes()).expect("reads");
    assert!(matches!(caches.cache[0], Shared::Ea(_)), "{caches:?}");
    assert!(matches!(caches.cache[1], Shared::Latin(_)), "{caches:?}");
    assert!(caches.unknown.children.is_empty(), "{caches:?}");
    let out = write_fragment(&caches, "a:caches");
    let again: Caches = read_fragment(out.as_bytes()).expect("rereads");
    assert_eq!(again, caches);
    assert!(
        out.contains(r#"<a:cache><a:ea typeface="E"/></a:cache>"#),
        "{out}"
    );
}
