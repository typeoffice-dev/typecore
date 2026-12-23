//! A bold run on a variable face is drawn and measured in the same
//! instance, and the renderer is told the face is bold.
//!
//! A variable face carries a `wght` axis and a static `OS/2` weight of
//! its default instance. Pinning the axis to 700 gives a bold instance;
//! reading `OS/2` afterwards still says the default. So a measurer that
//! pinned the axis and a drawer that read the static weight disagreed
//! twice: the line was sized in the bold instance and drawn in the
//! regular one, and the renderer stroked the regular one to embolden it.
//! Both halves take the face from one walk that pins the axis, and the
//! renderer's rule reads the weight the face draws at.
//!
//! The face is the app set's Noto Sans Hebrew, whose default instance is
//! Thin (weight 100), so the plain run checks the pin as well.

use crate::common;

use ttf_parser::Tag;
use typecore_font::text_model::RunProperties;
use typecore_font::{
    BufferFontResolver, CjkPlatform, FontFace, FontMapping, ScriptFontContext,
    build_font_family_candidates, resolve_run_face,
};

#[test]
fn a_bold_run_on_a_variable_face_is_drawn_in_the_pinned_instance() {
    let wght = Tag::from_bytes(b"wght");
    let family = "Noto Sans Hebrew";
    let face = FontFace::from_bytes(common::font("NotoSansHebrew-Variable.ttf"), 0)
        .expect("the app set's variable face parses");
    assert!(face.is_variable() && face.has_axis(wght) && face.weight() < 700);
    let mut resolver = BufferFontResolver::new();
    resolver.insert("Var Sans", face);
    let props = RunProperties {
        font_family: Some("Var Sans".to_owned()),
        bold: Some(true),
        ..RunProperties::default()
    };
    let candidates = build_font_family_candidates(
        &[Some("Var Sans"), None, None],
        &FontMapping::new(),
        CjkPlatform::Other,
        &ScriptFontContext::empty(),
    );
    let (drawn, _) = resolve_run_face(
        &resolver,
        &props,
        Some("Var Sans"),
        None,
        None,
        &candidates,
        "Handgloves",
    );
    let drawn = drawn.expect("the family is supplied");
    assert_eq!(
        drawn.variation(wght),
        Some(700.0),
        "the bold run on {family} was not pinned to weight 700"
    );
    assert!(
        drawn.effective_weight() >= 700,
        "the renderer would stroke a face that already draws bold: effective weight {}",
        drawn.effective_weight()
    );
    assert!(
        drawn.weight() < 700,
        "the static weight still says the default instance ({}), which is what the \
         renderer used to read",
        drawn.weight()
    );
    // And a run asking for nothing draws at 400, whatever instance the
    // face's designer put first: Noto Sans Hebrew's default is Thin.
    let plain = RunProperties {
        font_family: Some("Var Sans".to_owned()),
        ..RunProperties::default()
    };
    let (regular, _) = resolve_run_face(
        &resolver,
        &plain,
        Some("Var Sans"),
        None,
        None,
        &candidates,
        "Handgloves",
    );
    assert_eq!(
        regular.expect("the family is supplied").effective_weight(),
        400,
        "a plain run on {family} draws at the face's default instance rather than Regular"
    );
}
