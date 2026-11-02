//! A run's quotation marks take the slot its `lang` gives them in every classifier, not
//! only in the split the production measurer takes: the face a quote the run's faces lack
//! is looked for in, and the slot the OpenType measurer shapes it in.
//!
//! PowerPoint 16.114 for Mac drew `‘ ’ ‚ “ ” „` in a run's East Asian face under `ko-KR`,
//! `ja-JP`, `zh-CN` and `zh-TW` and in its Latin face under `en-US`, also with `altLang`
//! `ko-KR` (`testing/powerpoint-probes/vertical-text`, `slots`). CJK equality: the four
//! East Asian languages are read alike.

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;

use slideglance_font::cjk_fallback::GlyphLinkStyle;
use slideglance_font::fallback::FallbackFaces;
use slideglance_font::text_model::RunProperties;
use slideglance_font::{
    BufferFontResolver, CjkPlatform, FontFace, FontMapping, FontResolver, FontStyle,
    OpentypeTextMeasurer, Script, ScriptFontContext, TextMeasurer, split_run_by_script,
};

fn face(file: &str) -> Arc<FontFace> {
    Arc::new(FontFace::from_bytes(common::font(file), 0).expect("the face parses"))
}

/// A resolver whose platform links one face for every East Asian script and none for any
/// other, over faces registered by name and declared.
struct Linked {
    inner: BufferFontResolver,
    east_asian: Arc<FontFace>,
}

impl FontResolver for Linked {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        self.inner.resolve(name)
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        self.inner.declared_faces()
    }

    fn linked_names(&self, _style: GlyphLinkStyle, script: Script) -> Vec<&'static str> {
        if script.is_ea() && script != Script::Pua {
            vec![LINKED]
        } else {
            Vec::new()
        }
    }

    fn resolve_linked(&self, name: &str) -> Option<Arc<FontFace>> {
        (name == LINKED).then(|| Arc::clone(&self.east_asian))
    }
}

const RUN_FACE: &str = "Slideglance Test Pair";

/// The name the platform links the East Asian face under.
const LINKED: &str = "Linked East Asian";

/// The family of the face `ch` is drawn in for a run of `lang` and `alt_lang` whose only
/// face, the test pair's regular file, lacks it, the platform linking Noto Sans CJK KR for
/// the East Asian scripts and the deck declaring DejaVu Sans. Both carry every quotation
/// mark.
fn drawn_in(ch: char, lang: &str, alt_lang: Option<&str>) -> Option<String> {
    let mut inner = BufferFontResolver::new();
    inner.insert_arc(RUN_FACE, face("SlideglanceTest-PairRegular.otf"));
    inner.declare(face("DejaVuSans.ttf"));
    let resolver = Linked {
        inner,
        east_asian: face("NotoSansCJKkr-Regular.otf"),
    };
    let props = RunProperties {
        font_family: Some(RUN_FACE.to_owned()),
        lang: Some(lang.to_owned()),
        alt_lang: alt_lang.map(str::to_owned),
        ..RunProperties::default()
    };
    let text = ch.to_string();
    let script = split_run_by_script(&text, Some(lang))[0].script;
    let faces = FallbackFaces::for_run(
        &resolver,
        &props,
        script,
        &text,
        &ScriptFontContext::empty(),
        None,
    );
    faces
        .face_carrying(&resolver, &text)
        .and_then(|f| f.family_name())
}

#[test]
fn a_quote_the_runs_face_lacks_asks_the_linked_faces_of_the_slot_its_language_gives_it() {
    let pair = face("SlideglanceTest-PairRegular.otf");
    let linked = face("NotoSansCJKkr-Regular.otf").family_name();
    let declared = face("DejaVuSans.ttf").family_name();
    for ch in ['‘', '’', '‚', '“', '”', '„'] {
        assert!(
            pair.glyph_index(ch).is_none(),
            "the run's face carries {ch}"
        );
        for lang in ["ko-KR", "ja-JP", "zh-CN", "zh-TW"] {
            assert_eq!(drawn_in(ch, lang, None), linked, "{ch} in {lang}");
        }
        assert_eq!(drawn_in(ch, "en-US", None), declared, "{ch} in en-US");
        assert_eq!(
            drawn_in(ch, "en-US", Some("ko-KR")),
            declared,
            "{ch} in en-US with altLang ko-KR"
        );
    }
}

/// The OpenType measurer over Liberation Sans in the Latin slot and Noto Sans CJK JP in the
/// East Asian one.
fn measurer() -> OpentypeTextMeasurer {
    let fonts: BTreeMap<String, FontFace> = [
        (
            "Liberation Sans".to_owned(),
            (*face("LiberationSans-Regular.ttf")).clone(),
        ),
        (
            "Noto Sans CJK JP".to_owned(),
            (*face("NotoSansCJKjp-Regular.otf")).clone(),
        ),
    ]
    .into();
    OpentypeTextMeasurer::from_fonts(fonts, Vec::new(), FontMapping::new(), CjkPlatform::Other)
}

#[test]
fn the_opentype_measurer_shapes_a_quote_in_the_slot_its_language_gives_it() {
    let measurer = measurer();
    let width = |ch: char, latin: &str, east_asian: &str, lang: &str| {
        let props = RunProperties {
            font_family: Some(latin.to_owned()),
            font_family_ea: Some(east_asian.to_owned()),
            lang: Some(lang.to_owned()),
            ..RunProperties::default()
        };
        measurer.measure_run_width(&ch.to_string(), 20.0, FontStyle::default(), &props, None)
    };
    for ch in ['‘', '’', '“', '”'] {
        // Each face in both slots, so the slot does not matter.
        let latin = width(ch, "Liberation Sans", "Liberation Sans", "en-US");
        let east_asian = width(ch, "Noto Sans CJK JP", "Noto Sans CJK JP", "en-US");
        assert!(
            (latin - east_asian).abs() > 0.5,
            "the two faces step {ch} alike, so this proves nothing"
        );
        for lang in ["ko-KR", "ja-JP", "zh-CN", "zh-TW"] {
            let got = width(ch, "Liberation Sans", "Noto Sans CJK JP", lang);
            assert!(
                (got - east_asian).abs() < 1e-9,
                "{ch} in {lang}: {got} against {east_asian}"
            );
        }
        let got = width(ch, "Liberation Sans", "Noto Sans CJK JP", "en-US");
        assert!(
            (got - latin).abs() < 1e-9,
            "{ch} in en-US: {got} against {latin}"
        );
    }
}
