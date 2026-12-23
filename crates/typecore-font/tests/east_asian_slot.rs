//! Which slot draws a mark and whether an upright body stands it, against every reading
//! of `testing/powerpoint-probes/vertical-text` (`sweep` and `slots`): PowerPoint 16.114 for
//! Mac drawing every mark Arial Unicode MS and Noto Sans CJK JP both carry under `en-US`,
//! `ko-KR`, `ja-JP`, `zh-CN` and `zh-TW` (CJK equality: the four East Asian languages are
//! read alike), every mark Times New Roman and Noto Sans CJK JP both carry, and a sample of
//! marks between ideographs and between Latin letters, lying and standing, with `altLang`
//! beside `lang`.

use crate::common;

use std::path::PathBuf;

use serde_json::Value;
use typecore_font::text_model::RunProperties;
use typecore_font::{
    BufferFontResolver, CjkPlatform, FontFace, FontMapping, FontStyle, PairedTextMeasurer,
    ScriptFontContext, TextMeasurer, split_run_by_script, stands_upright,
};

fn readings() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/vertical-text/readings.json");
    let text = std::fs::read_to_string(&path).expect("the readings are committed");
    serde_json::from_str(&text).expect("the readings parse")
}

/// The mark of `key` (`U+XXXX`).
fn mark(key: &str) -> char {
    let code = u32::from_str_radix(key.trim_start_matches("U+"), 16).expect("a code point");
    char::from_u32(code).expect("a scalar value")
}

/// Whether a run of `lang` draws `ch` between `before` and
/// `after` in its East Asian slot, by the split the measurer and the drawer take.
fn in_east_asian_slot(ch: char, before: char, after: char, lang: &str) -> bool {
    let text: String = [before, ch, after].into_iter().collect();
    let mut at = 0;
    for part in split_run_by_script(&text, Some(lang)) {
        let count = part.text.chars().count();
        if (at..at + count).contains(&1) {
            return part.script.is_ea();
        }
        at += count;
    }
    unreachable!("the split covers the text")
}

/// The slot and, standing, the orientation of every mark of a table read in the East
/// Asian face (`E`) or the Latin face (`L`); a mark another face drew (`o`) says nothing
/// of the slot and is left out. Returns the marks compared.
fn compare(table: &Value, before: char, after: char, failures: &mut Vec<String>) -> usize {
    let lang = table["lang"].as_str().expect("a language");
    let vert = table["vert"].as_str().expect("a direction");
    let label = format!("{lang} {vert}");
    let mut compared = 0;
    for (key, reading) in table["marks"].as_object().expect("marks") {
        let Some(reading) = reading.as_str() else {
            continue;
        };
        let ch = mark(key);
        let slot = match reading.chars().next() {
            Some('E') => true,
            Some('L') => false,
            _ => continue,
        };
        compared += 1;
        if in_east_asian_slot(ch, before, after, lang) != slot {
            failures.push(format!("{label}: {key} {ch} drawn in the {reading} slot"));
        }
        if vert == "eaVert" {
            let upright = reading.chars().nth(1) == Some('u');
            if stands_upright(ch) != upright {
                failures.push(format!("{label}: {key} {ch} read {reading}"));
            }
        }
    }
    compared
}

/// Every mark of the sweep, each between ideographs, takes the slot and the orientation
/// PowerPoint gave it, under each language.
#[test]
fn every_swept_mark_takes_the_slot_and_the_orientation_powerpoint_gave_it() {
    let readings = readings();
    let mut failures = Vec::new();
    let mut compared = 0;
    for table in readings["sweep"].as_object().expect("sweep").values() {
        compared += compare(table, '日', '日', &mut failures);
    }
    assert!(compared > 15_000, "{compared} marks compared");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The marks of the slots deck take PowerPoint's slot between Latin letters as between
/// ideographs, and `altLang` naming an East Asian language beside `lang="en-US"` keeps the
/// quotation marks Latin.
#[test]
fn a_marks_slot_follows_lang_whatever_its_neighbours_and_alt_lang() {
    let readings = readings();
    let mut failures = Vec::new();
    let mut compared = 0;
    for table in readings["slots"].as_object().expect("slots").values() {
        // The Malgun Gothic tables read the slot where that face carries the mark; the
        // others name Noto Sans CJK JP.
        let context = table["context"].as_str().expect("a context");
        let neighbour = context.chars().next().expect("a neighbour");
        compared += compare(table, neighbour, neighbour, &mut failures);
    }
    assert!(compared > 3_500, "{compared} marks compared");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn east_asian_slot_readings() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/east-asian-slot/readings.json");
    let text = std::fs::read_to_string(&path).expect("the readings are committed");
    serde_json::from_str(&text).expect("the readings parse")
}

/// Every code point of U+24EB-24FF, U+2E80-2FFF and U+FE45-FE48 Noto Sans CJK KR and JP
/// both carry, between ideographs, takes the slot PowerPoint 16.114 for Mac gave it with
/// Noto Sans CJK KR or Yu Gothic in the Latin slot and Noto Sans CJK JP in the East Asian
/// one, under `en-US`, `ko-KR` and `ja-JP` (`testing/powerpoint-probes/east-asian-slot`,
/// `residue`): the East Asian slot for each, and the Latin slot for the controls `←` and
/// `¶`.
#[test]
fn the_unread_east_asian_blocks_take_the_slot_powerpoint_gave_their_marks() {
    let readings = east_asian_slot_readings();
    let mut failures = Vec::new();
    let mut compared = 0;
    for (label, table) in readings["residue"].as_object().expect("residue") {
        let lang = table["lang"].as_str().expect("a language");
        assert!(
            table["unread"].as_array().is_some_and(Vec::is_empty),
            "{label}: lines left unread"
        );
        for (key, reading) in table["marks"].as_object().expect("marks") {
            let slot = match reading.as_str() {
                Some("E") => true,
                Some("L") => false,
                other => panic!("{label}: {key} read {other:?}"),
            };
            compared += 1;
            if in_east_asian_slot(mark(key), '日', '日', lang) != slot {
                failures.push(format!("{label}: {key} drawn in the {reading} slot"));
            }
        }
    }
    assert!(compared > 1_400, "{compared} marks compared");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The quotation marks take the slot of the language the run's chain gives it, whichever
/// stage states it, and the Latin slot where no stage states one, on a machine whose system
/// and Office language is Korean: PowerPoint 16.114 for Mac drew `‘ ’ ‚ “ ” „` in the East
/// Asian face for a run stating no language under a list style or a paragraph `defRPr`
/// naming an East Asian one, in the Latin face over masters stating `en-US` or nothing, and
/// `altLang` alone moved none (`testing/powerpoint-probes/east-asian-slot`, `langs` and
/// `nolang`). The language each case's chain gives is written out here; the chain itself is
/// the model's (`a_paragraphs_default_run_properties_stand_between_the_run_and_the_list_style`).
#[test]
fn a_quote_takes_the_slot_of_the_language_its_chain_gives_the_run() {
    let readings = east_asian_slot_readings();
    let mut failures = Vec::new();
    let mut compared = 0;
    for (deck, master) in [("langs", Some("en-US")), ("nolang", None)] {
        for (label, case) in readings[deck].as_object().expect("cases") {
            let lang = case["lang"]
                .as_str()
                .or_else(|| case["paragraph_lang"].as_str())
                .or_else(|| case["list_lang"].as_str())
                .or(master);
            for (key, reading) in case["marks"].as_object().expect("marks") {
                let slot = reading.as_str() == Some("E");
                compared += 1;
                let text: String = ['日', mark(key), '日'].into_iter().collect();
                let got = split_run_by_script(&text, lang)
                    .iter()
                    .find(|part| part.text.contains(mark(key)))
                    .is_some_and(|part| part.script.is_ea());
                if got != slot {
                    failures.push(format!("{deck} {label}: {key} drawn in the {reading} slot"));
                }
            }
        }
    }
    assert!(compared > 120, "{compared} marks compared");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The measurer draws a quotation mark in the face of the slot PowerPoint gave it: a run
/// naming DejaVu Sans in the Latin slot and Noto Sans CJK KR in the East Asian one draws `“`
/// and `±` in Noto under each East Asian language, and under `en-US` `±` in Noto and `“`
/// in DejaVu Sans, both faces carrying both.
#[test]
fn the_measurer_draws_a_mark_in_its_slots_face() {
    let latin = FontFace::from_bytes(common::font("DejaVuSans.ttf"), 0).expect("DejaVu Sans");
    let ea = FontFace::from_bytes(common::font("NotoSansCJKkr-Regular.otf"), 0).expect("Noto");
    let mut resolver = BufferFontResolver::new();
    resolver.insert("DejaVu Sans", latin.clone());
    resolver.insert("Noto Sans CJK KR", ea.clone());
    let scripts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let paired = PairedTextMeasurer::new(&resolver, &scripts, &mapping, CjkPlatform::Other);
    for lang in ["ko-KR", "ja-JP", "zh-CN", "zh-TW", "en-US"] {
        let props = RunProperties {
            font_family: Some("DejaVu Sans".to_owned()),
            font_family_ea: Some("Noto Sans CJK KR".to_owned()),
            lang: Some(lang.to_owned()),
            ..RunProperties::default()
        };
        let glyphs = paired.measure_run_glyphs("a“a±a", 18.0, FontStyle::default(), &props, None);
        let drawn_in = |at: usize| {
            glyphs.glyphs[at]
                .as_ref()
                .expect("a glyph")
                .face
                .family_name()
        };
        let quote = if lang == "en-US" { &latin } else { &ea };
        assert_eq!(drawn_in(1), quote.family_name(), "“ in {lang}");
        assert_eq!(drawn_in(3), ea.family_name(), "± in {lang}");
        assert_eq!(drawn_in(0), latin.family_name(), "a in {lang}");
    }
}
