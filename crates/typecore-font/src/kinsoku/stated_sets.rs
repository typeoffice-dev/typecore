use super::*;

/// One sample of each CJK script, so every assertion covers Hangul,
/// Japanese, Simplified Chinese and Traditional Chinese.
const SCRIPTS: [char; 4] = ['가', 'あ', '汉', '漢'];

fn sets(no_start: &str, no_end: &str) -> Kinsoku {
    Kinsoku::of(
        KinsokuLevel::Strict,
        Some(KinsokuSets {
            lang: None,
            no_start_chars: no_start.to_owned(),
            no_end_chars: no_end.to_owned(),
        }),
    )
}

#[test]
fn a_deck_that_states_no_sets_wraps_on_the_default_tables() {
    let defaults = Kinsoku::level(KinsokuLevel::Strict);
    assert!(defaults.stated().is_none());
    for script in SCRIPTS {
        assert!(forbids_break(script, '」', &defaults), "{script}");
        assert!(forbids_break('「', script, &defaults), "{script}");
    }
}

#[test]
fn a_stated_no_start_set_closes_a_line_the_defaults_would_open() {
    // `★` is in no default table, so only the deck's own set can
    // forbid it, and it must do so for every script alike.
    let rules = sets("★", "");
    for script in SCRIPTS {
        assert!(forbids_break(script, '★', &rules), "{script}");
    }
}

#[test]
fn a_stated_no_end_set_forbids_the_character_it_names() {
    let rules = sets("", "☆");
    for script in SCRIPTS {
        assert!(forbids_break('☆', script, &rules), "{script}");
    }
}

#[test]
fn a_stated_set_replaces_the_defaults_rather_than_adding_to_them() {
    // `」` is in every default no-start table. A deck that states a
    // set without it has asked for a line to be allowed to open
    // there, and gets it, in all four scripts.
    let rules = sets("★", "☆");
    for script in SCRIPTS {
        assert!(!forbids_break(script, '」', &rules), "{script}");
        assert!(!forbids_break('「', script, &rules), "{script}");
    }
    // The conditional default classes go with them.
    assert!(!forbids_break('5', '%', &rules));
    assert!(!forbids_break('$', '5', &rules));
}

#[test]
fn a_stated_set_that_names_the_defaults_wraps_as_the_defaults_do() {
    let rules = sets("」）』", "「（『");
    for script in SCRIPTS {
        assert!(forbids_break(script, '」', &rules), "{script}");
        assert!(forbids_break('「', script, &rules), "{script}");
        assert!(!forbids_break(script, script, &rules), "{script}");
    }
}

#[test]
fn a_stated_set_leaves_latin_word_boundaries_alone() {
    let rules = sets("★", "☆");
    assert!(!forbids_break('a', 'b', &rules));
    assert!(!forbids_break(' ', 'w', &rules));
}

/// One language tag per script, in the order of `SCRIPTS`.
const LANGUAGES: [&str; 4] = ["ko-KR", "ja-JP", "zh-CN", "zh-TW"];

fn sets_for(lang: &str) -> Kinsoku {
    Kinsoku::of(
        KinsokuLevel::Strict,
        Some(KinsokuSets {
            lang: Some(lang.to_owned()),
            no_start_chars: "★".to_owned(),
            no_end_chars: String::new(),
        }),
    )
}

#[test]
fn a_stated_set_governs_the_language_it_names_and_no_other() {
    // `★` is in no default table, so a forbidden break here is the
    // deck's own set speaking. For each of the four languages the
    // set stated for it holds in a run of that language and not in
    // a run of any of the other three, which keep the defaults.
    for (i, stated_lang) in LANGUAGES.iter().enumerate() {
        let rules = sets_for(stated_lang);
        for (j, run_lang) in LANGUAGES.iter().enumerate() {
            let held = forbids_break_for(SCRIPTS[j], '★', &rules, Some(run_lang));
            assert_eq!(held, i == j, "stated for {stated_lang}, run in {run_lang}");
        }
    }
}

#[test]
fn a_stated_set_for_a_language_leaves_the_defaults_to_the_others() {
    // The other languages do not lose their default tables to a set
    // stated for one of them: `」` still may not open a line there.
    for stated_lang in LANGUAGES {
        let rules = sets_for(stated_lang);
        for (script, run_lang) in SCRIPTS.iter().zip(LANGUAGES) {
            if run_lang == stated_lang {
                continue;
            }
            assert!(
                forbids_break_for(*script, '」', &rules, Some(run_lang)),
                "stated for {stated_lang}: the defaults left {run_lang}"
            );
        }
    }
}

#[test]
fn a_language_is_read_the_same_whichever_tag_spells_it() {
    // `zh-Hant` and `zh-TW` are one language, `zh-CN` another; `ko`
    // and `ko-KR` are one.
    let traditional = sets_for("zh-TW");
    assert!(forbids_break_for('漢', '★', &traditional, Some("zh-Hant")));
    assert!(!forbids_break_for('汉', '★', &traditional, Some("zh-CN")));
    let korean = sets_for("ko");
    assert!(forbids_break_for('가', '★', &korean, Some("ko-KR")));
}

#[test]
fn a_set_with_no_language_and_a_run_with_none_take_the_deck_s_sets() {
    let unnamed = sets("★", "");
    for (script, run_lang) in SCRIPTS.iter().zip(LANGUAGES) {
        assert!(
            forbids_break_for(*script, '★', &unnamed, Some(run_lang)),
            "{run_lang}"
        );
    }
    let japanese = sets_for("ja-JP");
    for script in SCRIPTS {
        assert!(forbids_break_for(script, '★', &japanese, None), "{script}");
        assert!(forbids_break(script, '★', &japanese), "{script}");
    }
    // A tag naming no CJK script narrows nothing either.
    let latin = sets_for("en-US");
    for (script, run_lang) in SCRIPTS.iter().zip(LANGUAGES) {
        assert!(
            forbids_break_for(*script, '★', &latin, Some(run_lang)),
            "{run_lang}"
        );
    }
}

/// `altLang` first, as the feature deck's `text/vertical` measured in
/// PowerPoint shows: its `ko-KR` runs with `altLang` `ja-JP` break
/// their kana by character.
#[test]
fn the_east_asian_language_of_a_run_comes_from_alt_lang_then_lang() {
    assert_eq!(east_asian_language(Some("ja-JP"), None), Some("ja-JP"));
    assert_eq!(
        east_asian_language(Some("en-US"), Some("ko-KR")),
        Some("ko-KR")
    );
    assert_eq!(
        east_asian_language(Some("zh-TW"), Some("ja-JP")),
        Some("ja-JP")
    );
    assert_eq!(
        east_asian_language(Some("ko-KR"), Some("en-US")),
        Some("ko-KR")
    );
    assert_eq!(east_asian_language(Some("en-US"), Some("fr-FR")), None);
    assert_eq!(east_asian_language(None, None), None);
}
