//! A run's own family is never moved in the `font-family` chain written
//! for it, even where the measurer took some of the run's characters from
//! another file of that family.
//!
//! The family is `testing/fixtures/fonts/SlideglanceTest-Pair{Regular,Bold}`
//! (`make-bold-gap-pair.py`): the regular file carries Latin letters and
//! Hangul `한`, kana `か`, simplified `汉` and traditional `漢`; the bold
//! file carries the Latin letters alone. A bold run of all of them is
//! measured in the bold file for its letters and in the regular file for
//! each CJK character (CJK equality: Hang, Jpan, Hans and Hant each have
//! one), and the measurer names the family itself as the face it fell back
//! to. Naming it again after the run's own entry would move the family
//! behind whatever stood second, so a browser holding another family under
//! that name would draw the letters there.

use std::collections::BTreeMap;
use std::sync::Arc;

use slideglance_font::{
    CjkPlatform, FontChain, FontFace, FontMapping, FontStyle, MeasuredRun, OpentypeTextMeasurer,
    ScriptFontContext, build_font_family_candidates_with,
};

const FAMILY: &str = "Slideglance Test Pair";
const TEXT: &str = "Ab 한 か 汉 漢";

fn face(file: &str) -> FontFace {
    let bytes = std::fs::read(format!(
        "{}/../../testing/fixtures/fonts/{file}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap_or_else(|error| panic!("{file}: {error}"));
    FontFace::from_shared(Arc::new(bytes), 0).expect("the fixture parses")
}

/// The family registered regular and bold, its two files siblings, and a
/// chain ending in a face carrying every CJK character of [`TEXT`], so a
/// character the bold file lacks has somewhere else to go than the
/// family's regular file.
fn measurer() -> OpentypeTextMeasurer {
    let regular = face("SlideglanceTest-PairRegular.otf");
    let bold = face("SlideglanceTest-PairBold.otf");
    let fonts: BTreeMap<String, FontFace> = [
        (FAMILY.to_owned(), regular.clone()),
        (format!("{FAMILY} Bold"), bold.clone()),
    ]
    .into();
    let end = Arc::new(face("SlideglanceTest-FallbackC.otf"));
    OpentypeTextMeasurer::from_fonts(fonts, vec![end], FontMapping::new(), CjkPlatform::Other)
        .with_family_siblings([(FAMILY.to_owned(), vec![Arc::new(regular), Arc::new(bold)])].into())
}

fn chain_for(measurer: &OpentypeTextMeasurer, bold: bool) -> Vec<String> {
    let mapping = FontMapping::new();
    let chain = FontChain {
        measured_in: Some(measurer),
        ..FontChain::new(&mapping, CjkPlatform::Other)
    }
    .with_run(MeasuredRun {
        text: TEXT,
        style: FontStyle {
            bold,
            italic: false,
        },
        font_family: Some(FAMILY),
        font_family_ea: None,
        lang: None,
    });
    build_font_family_candidates_with(&[Some(FAMILY), None], chain, &ScriptFontContext::empty())
        .into_iter()
        .map(|candidate| candidate.name)
        .collect()
}

#[test]
fn the_bold_file_lacks_what_the_regular_file_carries() {
    let regular = face("SlideglanceTest-PairRegular.otf");
    let bold = face("SlideglanceTest-PairBold.otf");
    for ch in ['한', 'か', '汉', '漢'] {
        assert!(
            regular.glyph_index(ch).is_some(),
            "the regular file lacks {ch}"
        );
        assert!(bold.glyph_index(ch).is_none(), "the bold file carries {ch}");
    }
    let measurer = measurer();
    assert_eq!(
        measurer.measured_fallback_families(
            TEXT,
            FontStyle {
                bold: true,
                italic: false
            },
            Some(FAMILY),
            None,
            None
        ),
        [FAMILY],
        "the bold run's CJK characters are measured in the family's regular file"
    );
}

#[test]
fn a_bold_run_keeps_its_own_family_first_and_once() {
    let measurer = measurer();
    let chain = chain_for(&measurer, true);
    assert_eq!(chain.first().map(String::as_str), Some(FAMILY), "{chain:?}");
    assert_eq!(
        chain.iter().filter(|name| *name == FAMILY).count(),
        1,
        "{chain:?}"
    );
    assert_eq!(
        chain,
        chain_for(&measurer, false),
        "the bold run's chain is the regular run's, whose own file carries every character"
    );
}
