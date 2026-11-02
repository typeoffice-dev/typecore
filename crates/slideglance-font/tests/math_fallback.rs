//! Which face draws a math symbol a run's own face lacks.

mod common;

use std::sync::Arc;

use slideglance_font::fallback::{FallbackFaces, MATH_FACE};
use slideglance_font::text_model::RunProperties;
use slideglance_font::{BufferFontResolver, FontFace, ScriptFontContext, classify_script};

fn face(file: &str) -> FontFace {
    FontFace::from_bytes(common::font(file), 0).expect("the face parses")
}

/// The family of the face that draws `ch` in a Liberation Sans run in `lang`, its East
/// Asian face Noto Sans CJK KR where `ea` and none stated otherwise, with STIX Two Math
/// answering for Cambria Math.
fn drawn_in(ch: char, lang: &str, ea: bool) -> Option<String> {
    let mut resolver = BufferFontResolver::new();
    resolver.insert("Liberation Sans", face("LiberationSans-Regular.ttf"));
    resolver.insert("Noto Sans CJK KR", face("NotoSansCJKkr-Regular.otf"));
    resolver.insert(MATH_FACE, face("STIXTwoMath-Regular.ttf"));
    let props = RunProperties {
        font_family: Some("Liberation Sans".to_owned()),
        font_family_ea: ea.then(|| "Noto Sans CJK KR".to_owned()),
        lang: Some(lang.to_owned()),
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
    let carrier: Option<Arc<FontFace>> = faces.face_carrying(&resolver, &text);
    carrier.and_then(|f| f.family_name())
}

/// PowerPoint 16.113.4 for Mac drew `①`, `∀` and `℃` an Arial run stating no East Asian
/// face lacks in Cambria Math in English, `∀` and `℃` in Cambria Math in Korean too, and
/// `①` in Korean in the run's East Asian face (`testing/powerpoint-probes/ppt-findings`,
/// `glyph-en-arial`, `glyph-ko-malgun`). `①` is drawn in the East Asian slot whatever the
/// language, so a run stating an East Asian face draws it there in English too, as
/// PowerPoint 16.114 drew it in Noto Sans CJK JP (`testing/powerpoint-probes/vertical-text`,
/// `sweep`). A character outside those blocks keeps the usual order.
#[test]
fn a_math_symbol_the_runs_face_lacks_comes_from_the_math_face_first() {
    let math = face("STIXTwoMath-Regular.ttf").family_name();
    let east_asian = face("NotoSansCJKkr-Regular.otf").family_name();
    for ch in ['①', '∀', '℃'] {
        assert_eq!(drawn_in(ch, "en-US", false), math, "{ch} in English");
    }
    for ch in ['∀', '℃'] {
        assert_eq!(drawn_in(ch, "ko-KR", true), math, "{ch} in Korean");
        assert_eq!(drawn_in(ch, "en-US", true), math, "{ch} in English");
    }
    assert_eq!(drawn_in('①', "ko-KR", true), east_asian, "① in Korean");
    assert_eq!(drawn_in('①', "en-US", true), east_asian, "① in English");
    assert_eq!(drawn_in('※', "en-US", true), east_asian, "※ in English");
}
