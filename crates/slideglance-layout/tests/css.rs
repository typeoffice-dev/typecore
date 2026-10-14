//! Style values in CSS syntax with authored lengths, read by taffy's parser.

use slideglance_layout::css::{in_emu, parse};
use slideglance_layout::taffy::prelude::*;
use slideglance_layout::taffy::{GridTemplateComponent, GridTemplateTracks};

#[test]
fn authored_lengths_become_emu_and_everything_else_stays() {
    assert_eq!(in_emu("2cm"), "720000px");
    assert_eq!(in_emu("-0.5in"), "-457200px");
    assert_eq!(in_emu("96px 12pt 1emu"), "914400px 152400px 1px");
    assert_eq!(
        in_emu("repeat(3, minmax(2cm, 1fr))"),
        "repeat(3, minmax(720000px, 1fr))"
    );
    assert_eq!(
        in_emu("[col2-start] 50% [col2-end]"),
        "[col2-start] 50% [col2-end]"
    );
    assert_eq!(in_emu("span 2 / auto-fill"), "span 2 / auto-fill");
    assert_eq!(in_emu("3em"), "3em");
    assert_eq!(in_emu("0 1cm"), "0px 360000px");
    assert_eq!(in_emu("repeat(0, 1fr)"), "repeat(0, 1fr)");
    assert_eq!(in_emu("10 / 20"), "10 / 20");
}

#[test]
fn a_length_is_read_in_emu() {
    assert_eq!(parse::<Dimension>("2cm").unwrap(), length(720_000.0));
    assert_eq!(parse::<Dimension>("25%").unwrap(), percent(0.25));
    assert_eq!(parse::<Dimension>("auto").unwrap(), auto());
    assert_eq!(parse::<LengthPercentage>("8pt").unwrap(), length(101_600.0));
}

#[test]
fn grid_templates_placements_and_keywords_read_through() {
    let tracks: GridTemplateTracks<String, GridTemplateComponent<String>> =
        parse("[a] 1fr [b] minmax(2cm, 2fr) [c]").unwrap();
    assert_eq!(tracks.tracks.len(), 2);
    assert_eq!(
        tracks.line_names,
        vec![
            vec!["a".to_owned()],
            vec!["b".to_owned()],
            vec!["c".to_owned()]
        ]
    );
    let repeated: GridTemplateTracks<String, GridTemplateComponent<String>> =
        parse("repeat(auto-fill, minmax(3cm, 1fr))").unwrap();
    assert_eq!(repeated.tracks.len(), 1);
    assert!(parse::<GridPlacement<String>>("span 2").is_ok());
    assert_eq!(parse::<FlexWrap>("balance").unwrap(), FlexWrap::Balance);
    assert_eq!(parse::<Display>("grid").unwrap(), Display::Grid);
    assert_eq!(parse::<AlignItems>("center").unwrap(), AlignItems::CENTER);
}

/// A length in a unit no author writes, a bare number where a length goes, and `calc()`
/// are refused, never read as EMU.
#[test]
fn a_unit_nobody_authored_a_bare_length_and_calc_are_refused() {
    assert!(parse::<Dimension>("3em").is_err());
    assert!(parse::<Dimension>("2vw").is_err());
    assert!(parse::<Dimension>("120").is_err());
    let calc = parse::<Dimension>("calc(1cm + 10%)").unwrap_err();
    assert!(calc.reason.contains("calc"), "{calc}");
}
