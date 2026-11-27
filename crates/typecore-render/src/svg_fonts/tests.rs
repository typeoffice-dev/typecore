//! An SVG picture's text families resolved as PowerPoint resolves them.

use super::{
    CURSIVE_FAMILY, DEFAULT_FAMILY, FANTASY_FAMILY, MONOSPACE_FAMILY, SERIF_FAMILY, chosen,
    families, with_families,
};

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn the_first_available_family_is_chosen_and_arial_otherwise() {
    let have = |name: &str| matches!(name, "Calibri" | "Arial" | "Times New Roman");
    assert_eq!(chosen(&names(&["NoSuchFace", "Calibri"]), have), "Calibri");
    assert_eq!(chosen(&names(&["NoSuchFace"]), have), DEFAULT_FAMILY);
    assert_eq!(chosen(&[], have), DEFAULT_FAMILY);
    assert_eq!(chosen(&names(&["sans-serif"]), have), DEFAULT_FAMILY);
    assert_eq!(chosen(&names(&["serif"]), have), SERIF_FAMILY);
    assert_eq!(chosen(&names(&["system-ui", "Calibri"]), have), "Calibri");
    assert_eq!(chosen(&names(&["system-ui"]), have), DEFAULT_FAMILY);
}

#[test]
fn each_generic_family_stands_for_the_face_powerpoint_draws_it_in() {
    let have = |name: &str| {
        matches!(
            name,
            "Calibri" | "Arial" | "Courier New" | "Comic Sans MS" | "Gabriola"
        )
    };
    assert_eq!(
        chosen(&names(&["monospace", "Calibri"]), have),
        MONOSPACE_FAMILY
    );
    assert_eq!(
        chosen(&names(&["NoSuchFace", "monospace"]), have),
        MONOSPACE_FAMILY
    );
    assert_eq!(chosen(&names(&["cursive"]), have), CURSIVE_FAMILY);
    assert_eq!(chosen(&names(&["FANTASY"]), have), FANTASY_FAMILY);
    // A generic family whose face the document cannot resolve is passed over like any other
    // family: the renderer's rule, since PowerPoint here has every one of these faces.
    assert_eq!(
        chosen(&names(&["fantasy", "Calibri"]), |n| n == "Calibri"),
        "Calibri"
    );
}

#[test]
fn a_family_list_is_split_and_unquoted() {
    assert_eq!(
        families(r#" 'Times New Roman' , "Noto  Sans",serif"#),
        names(&["Times New Roman", "Noto Sans", "serif"])
    );
}

/// `svg` rewritten with every family list answered by its first family upper-cased.
fn rewritten(svg: &str) -> String {
    let out = with_families(svg.as_bytes(), |families| {
        Some(
            families
                .first()
                .map_or("Default".into(), |f| f.to_uppercase().replace(' ', "-")),
        )
    });
    String::from_utf8(out.into_owned()).expect("UTF-8")
}

#[test]
fn every_kind_of_family_value_is_rewritten() {
    let svg = concat!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">"#,
        r#"<style>.a { fill: red; font-family: 'Noto Sans', serif !important; }</style>"#,
        r#"<text font-family="Calibri">x</text>"#,
        r#"<text style="font-size:4px;font-family:&quot;Arial&quot;;fill:blue">y</text>"#,
        r#"<g data-font-family="Calibri"/></svg>"#
    );
    let out = rewritten(svg);
    assert!(out.contains("font-family: NOTO-SANS !important;"), "{out}");
    assert!(out.contains(r#"font-family="CALIBRI""#), "{out}");
    assert!(out.contains("font-family:ARIAL;fill:blue"), "{out}");
    // Neither another attribute nor another property ending in the name.
    assert!(out.contains(r#"data-font-family="Calibri""#), "{out}");
    // The root states none, and the document holds text: the default goes on the root.
    assert!(
        out.starts_with(r#"<svg font-family="Default" xmlns"#),
        "{out}"
    );
}

#[test]
fn a_document_without_text_or_with_a_root_family_gains_no_default() {
    let none = r#"<svg xmlns="http://www.w3.org/2000/svg"><rect width="1" height="1"/></svg>"#;
    assert_eq!(rewritten(none), none);
    let rooted =
        r#"<svg xmlns="http://www.w3.org/2000/svg" font-family="Calibri"><text>x</text></svg>"#;
    assert_eq!(
        rewritten(rooted),
        r#"<svg xmlns="http://www.w3.org/2000/svg" font-family="CALIBRI"><text>x</text></svg>"#
    );
}
