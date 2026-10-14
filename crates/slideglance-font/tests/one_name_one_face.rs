//! A family name means one face, whoever is asking.
//!
//! A render draws glyphs through a [`FontResolver`] and sizes its lines
//! through a [`TextMeasurer`]. Where the two are built from the same
//! font files by different rules, one name can reach different files,
//! and then a line is laid out to one width and drawn at another.
//! Feeding two structures the same file set is not pairing them:
//! pairing means one lookup, not two lookups configured alike.
//!
//! Both sides here are public and both are production. The drawing side
//! is [`BufferFontResolver::register_file`] under
//! [`standard_resolver_chain`]. The measuring side is [`font_set_measurer`], which this crate
//! offers for the case its own module states: a layout engine sizing
//! boxes with a set of font files and a renderer drawing into those
//! boxes with the same files.
//!
//! The rule that has to win is the one [`BareFamilyClaims`] carries. A
//! run that is neither bold nor italic wants the regular file, and the
//! claim hands the bare family name to the face nearest weight 400
//! while refusing it to an italic face. Registering each file under the
//! primary family name of its face 0 instead gives the name to whichever
//! file is read last, which is directory order and nothing else.
//!
//! The assertion is on the advance rather than on where a lookup landed.
//! Two files can agree about their path and disagree about how wide a
//! string is, and only the second is what a line break is computed from.

//! The families asked about are the app set's own that come in four
//! files each, one per weight and slope, so a name is always backed by
//! several files and both rules can be told apart.

use std::sync::Arc;

use slideglance_font::{
    BareFamilyClaims, BufferFontResolver, CjkPlatform, FontFace, FontResolver, FontStyle,
    OpentypeTextMeasurer, SetFont, TextMeasurer, app_font_files, default_font_mapping,
    font_set_measurer, standard_resolver_chain,
};

mod common;

/// Families of the app set backed by several files each.
const NAMES: &[&str] = &[
    "Liberation Sans",
    "Liberation Serif",
    "Liberation Mono",
    "Carlito",
    "Caladea",
];

/// One string per script a face may or may not carry, so a face that
/// answers to the name and cannot draw the text is caught.
const SAMPLES: &[&str] = &["Handgloves", "الأبجدية", "한글", "日本語", "Ελληνικά"];

/// Every file of the app set whose family is `name`, in the lock's order.
fn files_for(name: &str) -> Vec<Arc<Vec<u8>>> {
    let files: Vec<Arc<Vec<u8>>> = app_font_files()
        .expect("the lock reads")
        .into_iter()
        .filter(|file| file.family == name)
        .map(|file| Arc::new(common::font(&file.file)))
        .collect();
    assert!(
        files.len() > 1,
        "{name} is backed by {} file(s)",
        files.len()
    );
    files
}

/// The resolver a renderer draws through.
fn drawing_resolver(files: &[Arc<Vec<u8>>]) -> impl FontResolver {
    let mut buffer = BufferFontResolver::new();
    let mut claims: BareFamilyClaims<Arc<FontFace>> = BareFamilyClaims::new();
    for bytes in files {
        let _ = buffer.register_file(bytes, &mut claims);
    }
    for (alias, face) in claims.into_deferred() {
        buffer.insert_arc(alias, face);
    }
    standard_resolver_chain(buffer, default_font_mapping(), CjkPlatform::Other)
}

/// The measurer this crate offers for the same set of files.
fn measuring_measurer(files: &[Arc<Vec<u8>>]) -> OpentypeTextMeasurer {
    let set: Vec<SetFont> = files
        .iter()
        .map(|bytes| SetFont {
            bytes: Arc::clone(bytes),
            family: None,
        })
        .collect();
    font_set_measurer(&set).expect("the app set's files parse")
}

/// What the drawing side steps across `text` in `face`: its shaped
/// glyphs' advances, each on PowerPoint's 1/8 pt grid, which is what
/// `text_path` lays down, an Arabic word in its joined forms and a
/// character the face lacks at its `.notdef` advance.
fn drawn_width(face: &FontFace, text: &str, size_pt: f64) -> f64 {
    slideglance_font::shaped_advance_px(
        face,
        text,
        slideglance_font::ShapeOptions::default(),
        size_pt,
    )
}

#[test]
fn the_face_that_draws_a_name_is_the_face_that_measures_it() {
    let mut checked = 0_usize;
    let mut disagreed: Vec<String> = Vec::new();

    for name in NAMES {
        let files = files_for(name);
        let resolver = drawing_resolver(&files);
        let measurer = measuring_measurer(&files);
        let face = resolver.resolve(name).expect("the family is supplied");
        for text in SAMPLES {
            let drawn = drawn_width(&face, text, 18.0);
            let measured =
                measurer.measure_text_width(text, 18.0, FontStyle::default(), Some(name), None);
            checked += 1;
            if (drawn - measured).abs() > 0.01 {
                disagreed.push(format!(
                    "{name} over {text:?}: drawn {drawn:.2}px against measured {measured:.2}px, \
                     from {} files",
                    files.len()
                ));
            }
        }
    }

    assert_eq!(checked, NAMES.len() * SAMPLES.len());
    assert!(
        disagreed.is_empty(),
        "the face that draws a name is not the face that measures it:\n  {}",
        disagreed.join("\n  ")
    );
}

/// The rule the guard protects, shown failing.
///
/// Registering each file under the primary family name of its face 0,
/// last write winning, is the rule that loses: it hands the bare name
/// to whichever file is read last. Where several files share one name
/// this picks a different face from the claim rule, and the widths
/// then disagree. Without this the guard above could pass
/// on a set where nothing could ever have gone wrong.
#[test]
fn registering_by_face_zero_picks_a_different_face_and_disagrees() {
    let mut caught: Vec<String> = Vec::new();

    for name in NAMES {
        let files = files_for(name);
        // The losing rule: one key per file, from face 0, last wins.
        let mut by_face_zero = BufferFontResolver::new();
        for bytes in &files {
            let Ok(face) = FontFace::from_shared(Arc::clone(bytes), 0) else {
                continue;
            };
            if let Some(family) = face.family_name() {
                by_face_zero.insert(family, face);
            }
        }
        let measurer = measuring_measurer(&files);
        let face = by_face_zero.resolve(name).expect("the family is supplied");
        for text in SAMPLES {
            let drawn = drawn_width(&face, text, 18.0);
            let measured =
                measurer.measure_text_width(text, 18.0, FontStyle::default(), Some(name), None);
            if (drawn - measured).abs() > 0.01 {
                caught.push(format!(
                    "{name} over {text:?}: drawn {drawn:.2}px against measured {measured:.2}px"
                ));
            }
        }
    }

    assert!(
        !caught.is_empty(),
        "the losing registration rule agreed with the measurer on every family backed by \
         several files, so the guard beside this cannot tell the two rules apart"
    );
    for line in &caught {
        eprintln!("the losing rule disagrees: {line}");
    }
}
