//! The file a value names where a reference takes it (`ProductComponents::named_file`).

use crate::common;

use typecore_model::relationship::RelKind;
use typecore_registry::{ProductComponents, StatedRelKind, Units};

/// A product whose references may state one kind, with sheets as its build units.
static SHEETS: ProductComponents = ProductComponents {
    stated_rel_kinds: &[StatedRelKind {
        prefix: "sketch:",
        attribute: RelKind::Ink,
        kind: RelKind::InkXml,
    }],
    units: Some(Units {
        root: "a:sheet",
        prefix: "sheet",
        kind: RelKind::Image,
    }),
    ..common::DRAWING
};

#[test]
fn a_value_names_a_file_by_its_path_whatever_it_states_before_it() {
    for (value, before, file) in [
        ("img/logo.png", "", "img/logo.png"),
        ("./shot.png", "", "parts/shot.png"),
        ("../img/logo.png", "", "img/logo.png"),
        ("sketch:./strokes.xml", "sketch:", "parts/strokes.xml"),
        ("inkXml:ink/one.xml", "inkXml:", "ink/one.xml"),
        ("video:media/clip.mp4", "video:", "media/clip.mp4"),
        ("audio:../media/clip.m4a", "audio:", "media/clip.m4a"),
    ] {
        assert_eq!(
            SHEETS.named_file(value, "parts/card.tsx"),
            Some((before, file.to_string())),
            "{value}"
        );
    }
}

#[test]
fn a_value_that_is_no_path_names_no_file() {
    for value in [
        "https://example.com/logo.png",
        "video://example.com/clip",
        "mailto:a@example.com",
        "external:Book1",
        "sheet:results",
        "#anchor",
        "chart:0",
        "../../outside.png",
        "",
    ] {
        assert_eq!(SHEETS.named_file(value, "parts/card.tsx"), None, "{value}");
    }
}
