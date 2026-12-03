//! How far a vertical line steps past what it holds, in PowerPoint's own
//! faces: an upright punctuation mark's cell in `eaVert`, a stacked
//! (`wordArtVert`) cell and a `kumimoji` row of digits, read from the
//! vertical probe deck's PowerPoint export
//! (`SlideGlance/slideglance:testing/corpus/decks/probes/vertical.pptx`).
//!
//! The faces are PowerPoint for Mac's, which this repository may use but
//! not distribute, so every case reads them from where Office installs
//! them and is ignored with the reason where they are absent, unless
//! `TYPECORE_REQUIRE_FONTS` is set. CJK equality: each rule is checked
//! in a Japanese, a Korean, a Simplified and a Traditional Chinese face.

use libtest_mimic::{Arguments, Failed, Trial};
use std::sync::Arc;

use typecore_font::text_model::RunProperties;
use typecore_font::{
    FontFace, SetFont, TextMeasurer, font_set_measurer, kumimoji_row_of, stacked_cell_of,
    upright_advance,
};

const DFONTS: &str = "/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts";

fn face_path(file: &str) -> String {
    typecore_font::env::DFONTS
        .get()
        .and_then(|v| v.into_string().ok())
        .unwrap_or_else(|| DFONTS.to_string())
        + "/"
        + file
}

fn load(file: &str) -> Result<FontFace, Failed> {
    let path = face_path(file);
    let bytes = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
    FontFace::from_bytes(bytes, 0).map_err(|e| format!("{path}: {e}").into())
}

/// The faces of slide 8, one script or more each, and the cell PowerPoint
/// gives every character of the column in em: Malgun Gothic's ideographs
/// and punctuation step 1.0625 em, the other faces' one em.
const CELLS: [(&str, &str, f64); 5] = [
    ("Yu Gothic", "YuGothR.ttc", 1.0),
    ("Malgun Gothic", "malgun.ttf", 1.0625),
    ("Batang", "batang.ttc", 1.0),
    ("Microsoft YaHei", "msyh.ttc", 1.0),
    ("Microsoft JhengHei", "MSJH.ttf", 1.0),
];

/// Full-width punctuation between ideographs, as slide 8 sets it (less
/// the long vowel mark and the middle dot, which PowerPoint draws in a
/// system face where a Korean face lacks them).
const PUNCTUATION: &str = "日「日」日、日。日（日）日《日》日";

/// Every character of the column steps one cell: a vertical form the
/// face's `vert` feature draws keeps the step of the character it
/// stands for. Malgun Gothic gives its vertical brackets 0.5 em and its
/// vertical full stop 0.195 em of `vmtx`, and PowerPoint steps them
/// 1.0625 em as it does the ideographs beside them.
fn punctuation_steps_one_cell(file: &str, cell_em: f64) -> Result<(), Failed> {
    let face = load(file)?;
    let upem = f64::from(face.units_per_em());
    for ch in PUNCTUATION.chars() {
        let mut buf = [0_u8; 4];
        let step = upright_advance(&face, ch.encode_utf8(&mut buf)) as f64 / upem;
        if (step - cell_em).abs() > 1e-3 {
            return Err(format!("{file}: {ch} steps {step:.4} em, PowerPoint {cell_em} em").into());
        }
    }
    Ok(())
}

/// Stacked cells PowerPoint steps, in em (slides 5, 6, 11 and 12 at 18
/// and 28 pt), for the faces the rule settles to 0.3 %: one or more a
/// script, and Latin faces with and without a line gap.
const STACKED: [(&str, &str, f64); 12] = [
    ("Calibri", "Calibri.ttf", 1.4233),
    ("Arial", "arial.ttf", 1.3033),
    ("Candara", "Candara.ttf", 1.4267),
    ("Consolas", "Consola.ttf", 1.3667),
    ("Yu Gothic", "YuGothR.ttc", 1.7567),
    ("Meiryo", "meiryo.ttc", 1.75),
    ("Malgun Gothic", "malgun.ttf", 1.552),
    ("Batang", "batang.ttc", 1.224),
    ("Microsoft YaHei", "msyh.ttc", 1.5378),
    ("SimSun", "Simsun.ttc", 1.2133),
    ("KaiTi", "Kaiti.ttf", 1.2133),
    ("Microsoft JhengHei", "MSJH.ttf", 1.551),
];

/// A stacked cell is 7/6 of the face's extent, its line gap less a tenth
/// of an em where the gap lies outside its single-line extent: within
/// 0.3 % of what PowerPoint steps, in every script.
fn stacked_cell_matches(file: &str, measured: f64) -> Result<(), Failed> {
    let face = load(file)?;
    let cell = stacked_cell_of(&face).ok_or("the face has an extent")?;
    if (cell.pitch / measured - 1.0).abs() > 0.003 {
        return Err(format!(
            "{file}: cell {:.4} em, PowerPoint {measured} em",
            cell.pitch
        )
        .into());
    }
    Ok(())
}

/// `kumimoji` rows PowerPoint steps, in em (slides 7 and 13 at 16, 24
/// and 36 pt), and how close the rule settles each: one face or more a
/// script.
const KUMIMOJI: [(&str, &str, f64, f64); 7] = [
    ("Arial", "arial.ttf", 1.09, 0.01),
    ("Malgun Gothic", "malgun.ttf", 1.3125, 0.01),
    ("Batang", "batang.ttc", 1.08, 0.01),
    ("Microsoft YaHei", "msyh.ttc", 1.27, 0.01),
    ("Microsoft JhengHei", "MSJH.ttf", 1.30, 0.01),
    ("SimSun", "Simsun.ttc", 1.07, 0.01),
    ("Yu Gothic", "YuGothR.ttc", 1.455, 0.015),
];

/// A `kumimoji` row is the single line's pitch times the part of the
/// face's stacked extent above its single-line descent: within
/// `tolerance` of what PowerPoint steps.
fn kumimoji_row_matches(file: &str, measured: f64, tolerance: f64) -> Result<(), Failed> {
    let face = load(file)?;
    let row = kumimoji_row_of(&face).ok_or("the face has an extent")?;
    if (row / measured - 1.0).abs() > tolerance {
        return Err(format!("{file}: row {row:.4} em, PowerPoint {measured} em").into());
    }
    Ok(())
}

/// A collection handed over under a family label measures in the face
/// that reports that family: `msyh.ttc` labelled `Microsoft YaHei` holds
/// `Microsoft YaHei UI` as its second face, whose extent is 4 % shorter,
/// and the label is the first face's.
fn a_labelled_collection_measures_its_named_face() -> Result<(), Failed> {
    let path = face_path("msyh.ttc");
    let bytes = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
    let named = stacked_cell_of(&load("msyh.ttc")?).ok_or("the face has an extent")?;
    let measurer = font_set_measurer(&[SetFont {
        bytes: Arc::new(bytes),
        family: Some("Microsoft YaHei".to_string()),
    }])
    .map_err(|e| format!("{path}: {e}"))?;
    let measured = measurer.stacked_cell(
        "",
        &RunProperties {
            font_family: Some("Microsoft YaHei".to_owned()),
            font_family_ea: Some("Microsoft YaHei".to_owned()),
            ..RunProperties::default()
        },
    );
    if (measured.pitch - named.pitch).abs() > 1e-9 {
        return Err(format!(
            "the set measures a {:.4} em cell, Microsoft YaHei's is {:.4}",
            measured.pitch, named.pitch
        )
        .into());
    }
    Ok(())
}

fn trial(
    args: &Arguments,
    required: bool,
    name: String,
    file: &'static str,
    check: impl FnOnce() -> Result<(), Failed> + Send + 'static,
) -> Trial {
    let absent = !std::path::Path::new(&face_path(file)).is_file();
    if absent && !args.list {
        println!(
            "{name}: ignored, {} is not on this machine",
            face_path(file)
        );
    }
    Trial::test(name, check).with_ignored_flag(absent && !required)
}

fn slug(family: &str) -> String {
    family.to_lowercase().replace(' ', "_")
}

fn main() {
    let args = Arguments::from_args();
    let required = typecore_font::env::REQUIRE_FONTS.is_set();
    let mut trials = Vec::new();
    for (family, file, cell) in CELLS {
        let name = format!("upright_punctuation_steps_one_cell_in_{}", slug(family));
        trials.push(trial(&args, required, name, file, move || {
            punctuation_steps_one_cell(file, cell)
        }));
    }
    for (family, file, measured) in STACKED {
        let name = format!("stacked_cell_in_{}", slug(family));
        trials.push(trial(&args, required, name, file, move || {
            stacked_cell_matches(file, measured)
        }));
    }
    for (family, file, measured, tolerance) in KUMIMOJI {
        let name = format!("kumimoji_row_in_{}", slug(family));
        trials.push(trial(&args, required, name, file, move || {
            kumimoji_row_matches(file, measured, tolerance)
        }));
    }
    trials.push(trial(
        &args,
        required,
        "a_labelled_collection_measures_its_named_face".to_string(),
        "msyh.ttc",
        a_labelled_collection_measures_its_named_face,
    ));
    libtest_mimic::run(&args, trials).exit();
}
