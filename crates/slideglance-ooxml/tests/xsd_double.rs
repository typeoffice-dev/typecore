use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use slideglance_ooxml::value::XsdDouble;
use slideglance_ooxml::{Unknown, Value, read_fragment, write_fragment};
use slideglance_ooxml_derive::Ooxml;

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_NumericRule")]
struct Rule {
    #[ooxml(attr = "val")]
    val: Option<XsdDouble>,
    #[ooxml(attr = "fact")]
    fact: Option<XsdDouble>,
    #[ooxml(unknown)]
    unknown: Unknown,
}

const DGM: &str = r#"xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram""#;

fn hash_of(value: XsdDouble) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// A `NaN` with a payload and the sign bit set: another bit pattern of the same value.
fn other_nan() -> f64 {
    f64::from_bits(f64::NAN.to_bits() ^ 0x8000_0000_0000_0001)
}

#[test]
fn a_nan_equals_every_nan_and_nothing_else() {
    assert!(other_nan().is_nan() && other_nan().to_bits() != f64::NAN.to_bits());
    assert_eq!(XsdDouble(f64::NAN), XsdDouble(f64::NAN));
    assert_eq!(XsdDouble(f64::NAN), XsdDouble(other_nan()));
    assert_ne!(XsdDouble(f64::NAN), XsdDouble(0.0));
    assert_ne!(XsdDouble(f64::NAN), XsdDouble(f64::INFINITY));
}

#[test]
fn values_are_equal_when_they_are_written_the_same() {
    assert_eq!(XsdDouble(1.5), XsdDouble(1.5));
    assert_ne!(XsdDouble(1.5), XsdDouble(2.5));
    assert_eq!(XsdDouble(f64::INFINITY), XsdDouble(f64::INFINITY));
    assert_ne!(XsdDouble(f64::INFINITY), XsdDouble(f64::NEG_INFINITY));
    // `0` and `-0` write as different texts, so an edit from one to the other is a change.
    assert_ne!(XsdDouble(0.0), XsdDouble(-0.0));
    assert_ne!(XsdDouble(0.0).format(), XsdDouble(-0.0).format());
}

#[test]
fn equal_values_hash_alike() {
    assert_eq!(
        hash_of(XsdDouble(f64::NAN)),
        hash_of(XsdDouble(other_nan()))
    );
    assert_eq!(hash_of(XsdDouble(1.5)), hash_of(XsdDouble(1.5)));
}

#[test]
fn the_lexical_form_is_the_floats() {
    for text in [
        "NaN", "nan", "inf", "-inf", "INF", "-0", "0", "1.5", "-2e-7", " 3 ",
    ] {
        let value = XsdDouble::parse(text).expect("parses");
        let float = f64::parse(text).expect("parses");
        assert_eq!(value.0.to_bits(), float.to_bits(), "{text}");
        assert_eq!(value.format(), float.format(), "{text}");
    }
    assert!(XsdDouble::parse("one").is_err());
}

#[test]
fn an_element_holding_nan_equals_itself_and_writes_it_back() {
    let xml = format!(r#"<dgm:rule {DGM} val="5" fact="NaN"/>"#);
    let rule: Rule = read_fragment(xml.as_bytes()).expect("reads");
    assert_eq!(rule.fact, Some(XsdDouble(f64::NAN)));
    assert_eq!(rule, rule.clone());
    let written = write_fragment(&rule, "dgm:rule");
    assert!(
        written.contains(r#"val="5""#) && written.contains(r#"fact="NaN""#),
        "{written}"
    );
    let again: Rule = read_fragment(written.as_bytes()).expect("rereads");
    assert_eq!(again, rule);

    let other: Rule =
        read_fragment(format!(r#"<dgm:rule {DGM} val="6" fact="NaN"/>"#).as_bytes()).unwrap();
    assert_ne!(other, rule);
}

#[test]
fn a_value_prints_as_the_float_it_holds() {
    for x in [f64::NAN, f64::INFINITY, -0.0, 1.5, 1e300, -2e-7] {
        assert_eq!(format!("{:?}", XsdDouble(x)), format!("{x:?}"));
        assert_eq!(
            format!("{:#?}", Some(XsdDouble(x))),
            format!("{:#?}", Some(x))
        );
    }
}

/// The infinities are written in the `xsd:double` lexical space, `INF` and `-INF`, which is
/// not how Rust's `Display` spells them (`inf`), and read back as the same values.
#[test]
fn infinities_are_written_as_the_schema_spells_them() {
    assert_eq!(XsdDouble(f64::INFINITY).format(), "INF");
    assert_eq!(XsdDouble(f64::NEG_INFINITY).format(), "-INF");
    assert_eq!(f64::INFINITY.format(), "INF");
    assert_eq!(f64::NEG_INFINITY.format(), "-INF");
    for x in [f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(XsdDouble::parse(&XsdDouble(x).format()), Ok(XsdDouble(x)));
    }
    // Every finite value keeps its shortest decimal form.
    for (x, text) in [
        (1.5, "1.5"),
        (-2e-7, "-0.0000002"),
        (0.0, "0"),
        (-0.0, "-0"),
    ] {
        assert_eq!(XsdDouble(x).format(), text);
    }
}

#[test]
fn an_element_holding_an_infinity_writes_it_back_as_read() {
    let xml = format!(r#"<dgm:rule {DGM} val="-INF" fact="INF"/>"#);
    let rule: Rule = read_fragment(xml.as_bytes()).expect("reads");
    assert_eq!(rule.val, Some(XsdDouble(f64::NEG_INFINITY)));
    assert_eq!(rule.fact, Some(XsdDouble(f64::INFINITY)));
    let written = write_fragment(&rule, "dgm:rule");
    assert!(
        written.contains(r#"val="-INF""#) && written.contains(r#"fact="INF""#),
        "{written}"
    );
}
