use super::*;
use core::str::FromStr;

#[test]
fn underline_defaults_to_none_and_none_is_not_drawn() {
    assert_eq!(UnderlineType::default(), UnderlineType::None);
    assert_eq!(RunProperties::default().underline, None);
    assert!(!UnderlineType::None.is_drawn());
}

#[test]
fn every_underline_kind_but_none_is_drawn() {
    assert_eq!(UnderlineType::ALL.len(), 18);
    let drawn = UnderlineType::ALL
        .iter()
        .filter(|kind| kind.is_drawn())
        .count();
    assert_eq!(drawn, 17);
}

#[test]
fn underline_tokens_round_trip() {
    for &kind in UnderlineType::ALL {
        assert_eq!(UnderlineType::from_str(kind.as_str()).unwrap(), kind);
    }
    assert_eq!(
        UnderlineType::from_str("sng").unwrap(),
        UnderlineType::Single
    );
    assert_eq!(
        UnderlineType::from_str("wavyDbl").unwrap(),
        UnderlineType::WavyDouble
    );
    let err = UnderlineType::from_str("thick").unwrap_err();
    assert_eq!(err.kind, "ST_TextUnderlineType");
}

#[test]
fn new_run_and_paragraph_fields_default_to_absent() {
    let run = RunProperties::default();
    assert_eq!(run.math, None);
    assert!(!ParagraphProperties::default().rtl);
}
