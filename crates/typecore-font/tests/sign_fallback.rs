//! Which face draws an arrow, a block or a geometric shape a run's own face lacks.

use crate::common;

use typecore_font::fallback::{FallbackFaces, MATH_FACE};
use typecore_font::text_model::RunProperties;
use typecore_font::{BufferFontResolver, FontFace, ScriptFontContext, classify_script};

const SANS: &str = "LiberationSans-Regular.ttf";
const SERIF: &str = "LiberationSerif-Regular.ttf";
const MATH: &str = "STIXTwoMath-Regular.ttf";
const EAST_ASIAN: &str = "NotoSansCJKkr-Regular.otf";

fn face(file: &str) -> FontFace {
    FontFace::from_bytes(common::font(file), 0).expect("the face parses")
}

/// The family of the face that draws `ch` in a run set in the face of `file`, its East Asian
/// face Noto Sans CJK KR where `ea`, with the faces that stand in for Arial, Times New Roman
/// and Cambria Math loaded under their names.
fn drawn_in(ch: char, file: &str, ea: bool) -> Option<String> {
    let mut resolver = BufferFontResolver::new();
    for (name, file) in [
        ("Own", file),
        ("Arial", SANS),
        ("Times New Roman", SERIF),
        (MATH_FACE, MATH),
        ("Noto Sans CJK KR", EAST_ASIAN),
    ] {
        resolver.insert(name, face(file));
    }
    let props = RunProperties {
        font_family: Some("Own".to_owned()),
        font_family_ea: ea.then(|| "Noto Sans CJK KR".to_owned()),
        lang: Some("en-US".to_owned()),
        ..RunProperties::default()
    };
    let text = ch.to_string();
    let faces = FallbackFaces::for_run(
        &resolver,
        &props,
        classify_script(u32::from(ch)),
        &text,
        &ScriptFontContext::empty(),
        None,
    );
    faces
        .face_carrying(&resolver, &text)
        .and_then(|f| f.family_name())
}

/// PowerPoint 16.114 for Mac drew the signs a Calibri run lacks in Arial and those a Cambria run
/// lacks in Times New Roman, the double arrows and `△` in Cambria Math, and in the East Asian
/// face first the signs that belong to its slot (`testing/powerpoint-probes/ppt-findings`,
/// `glyph-signs-*`).
#[test]
fn a_sign_the_runs_face_lacks_comes_from_the_face_of_its_letterform() {
    let named = |file| face(file).family_name();
    let (sans, serif) = ("Carlito-Regular.ttf", "Caladea-Regular.ttf");
    for ch in ['■', '▬', '▲', '►', '▼', '◄', '◘', '═', '█', '░'] {
        assert_eq!(
            drawn_in(ch, sans, false),
            named(SANS),
            "{ch} without serifs"
        );
        assert_eq!(drawn_in(ch, serif, false), named(SERIF), "{ch} with serifs");
    }
    for ch in ['●', '□', '↨'] {
        assert_eq!(
            drawn_in(ch, sans, false),
            named(sans),
            "{ch} is the run's own"
        );
    }
    for ch in ['⇐', '⇔', '↵', '⌘', '△', '▭'] {
        assert_eq!(
            drawn_in(ch, sans, false),
            named(MATH),
            "{ch} without serifs"
        );
        assert_eq!(drawn_in(ch, serif, false), named(MATH), "{ch} with serifs");
    }
    assert_eq!(
        drawn_in('■', sans, true),
        named(EAST_ASIAN),
        "■ in the East Asian slot"
    );
    assert_eq!(
        drawn_in('⇐', sans, true),
        named(MATH),
        "⇐ beside an East Asian face"
    );
}
