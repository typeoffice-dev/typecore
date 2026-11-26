use super::dictionary;
use super::*;

fn found(text: &str, spelling: &str, mode: TermMatch, case_sensitive: bool) -> Vec<String> {
    find_term(
        text,
        &TermPattern {
            spelling,
            mode,
            case_sensitive,
        },
    )
    .expect("the dictionary is compiled into the tests")
    .into_iter()
    .map(|r| text[r].to_string())
    .collect()
}

fn word(text: &str, spelling: &str) -> Vec<String> {
    found(text, spelling, TermMatch::Word, false)
}

#[test]
fn a_hangul_term_takes_its_particles_and_not_a_longer_word() {
    assert_eq!(word("매출은 늘었다", "매출"), ["매출"]);
    assert_eq!(word("매출에서는 늘었다", "매출"), ["매출"]);
    assert_eq!(word("영업이익과 매출이", "매출"), ["매출"]);
    assert!(word("매출액은 늘었다", "매출").is_empty());
    assert!(word("매출고는 늘었다", "매출").is_empty());
    assert!(word("당기매출은 늘었다", "매출").is_empty());
}

#[test]
fn prefix_and_substring_modes_loosen_the_word_edges() {
    assert_eq!(
        found("매출액은 늘었다", "매출", TermMatch::Prefix, false),
        ["매출"]
    );
    assert!(found("당기매출은", "매출", TermMatch::Prefix, false).is_empty());
    assert_eq!(
        found("당기매출은", "매출", TermMatch::Substring, false),
        ["매출"]
    );
}

#[test]
fn latin_words_end_at_punctuation_and_case_follows_the_term() {
    assert_eq!(word("Revenue, up.", "revenue"), ["Revenue"]);
    assert!(word("Revenues grew", "revenue").is_empty());
    assert!(word("pre-revenue", "revenue").is_empty());
    assert!(found("Slideglance", "SlideGlance", TermMatch::Word, true).is_empty());
    assert_eq!(
        found("SlideGlance", "SlideGlance", TermMatch::Word, true),
        ["SlideGlance"]
    );
    assert_eq!(word("매출Q3는", "Q3"), ["Q3"]);
}

#[test]
fn width_variants_equal_the_characters_they_stand_for() {
    assert_eq!(word("ＡＢＣ를 쓴다", "abc"), ["ＡＢＣ"]);
    assert_eq!(word("ﾃﾞｰﾀﾍﾞｰｽは", "データベース"), ["ﾃﾞｰﾀﾍﾞｰｽ"]);
}

#[test]
fn a_japanese_term_ends_at_a_dictionary_break_or_before_its_particles() {
    assert_eq!(word("売上は増えた", "売上"), ["売上"]);
    assert_eq!(word("売上高は増えた", "売上高"), ["売上高"]);
    assert!(word("売上高は増えた", "上高").is_empty());
}

#[test]
fn a_chinese_term_stands_at_dictionary_breaks_in_both_scripts() {
    // Simplified: the dictionary reads `税收|入口`, so `收入` is not a word there.
    assert_eq!(word("今年收入增长", "收入"), ["收入"]);
    assert_eq!(word("营业收入增长", "收入"), ["收入"]);
    assert!(word("税收入口开放", "收入").is_empty());
    // Traditional.
    assert_eq!(word("今年收入增長", "收入"), ["收入"]);
    assert!(word("稅收入口開放", "收入").is_empty());
    // A term of several dictionary words stands where its edges are breaks.
    assert_eq!(word("数据库设计", "数据库"), ["数据库"]);
}

#[test]
fn the_particle_tables_are_fixed() {
    assert_eq!(HANGUL_PARTICLES.len(), 57);
    assert_eq!(JAPANESE_PARTICLES.len(), 37);
    for forbidden in ["고", "며", "면", "서"] {
        assert!(!HANGUL_PARTICLES.contains(&forbidden), "{forbidden}");
    }
    for table in [HANGUL_PARTICLES, JAPANESE_PARTICLES] {
        let mut sorted = table.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), table.len(), "a particle is listed twice");
    }
}

#[test]
fn spellings_that_differ_by_a_hyphen_a_space_or_width_share_a_key() {
    assert_eq!(spelling_key("e-mail"), spelling_key("Email"));
    assert_eq!(spelling_key("데이터 베이스"), spelling_key("데이터베이스"));
    assert_eq!(spelling_key("ｅ-ｍａｉｌ"), "email");
    assert_ne!(spelling_key("e-mails"), spelling_key("email"));
}

#[test]
fn a_text_gives_each_word_and_each_joined_pair() {
    let text = "send e-mail or email, 데이터 베이스";
    let found: Vec<(String, String)> = spellings(text)
        .into_iter()
        .map(|s| (text[s.range].to_string(), s.key))
        .collect();
    assert!(
        found.contains(&("e-mail".into(), "email".into())),
        "{found:?}"
    );
    assert!(found.contains(&("email".into(), "email".into())));
    assert!(found.contains(&("데이터 베이스".into(), "데이터베이스".into())));
    // A comma divides two words.
    assert!(!found.iter().any(|(s, _)| s.contains("email,")));
}

#[test]
fn a_difference_of_a_capital_at_the_start_is_not_a_split() {
    assert!(!differs_beyond_case("Revenue", "revenue"));
    assert!(!differs_beyond_case("Key Metrics", "key metrics"));
    assert!(differs_beyond_case("SlideGlance", "Slideglance"));
    assert!(differs_beyond_case("e-mail", "email"));
    assert!(differs_beyond_case("REVENUE", "revenue"));
}

/// Hans, Hant and Jpan strings, with the breaks inside each worth comparing.
const CJ_STRINGS: &[&str] = &[
    "今年收入增长",
    "营业收入增长",
    "税收入口开放",
    "数据库设计",
    "国务院总理李克强调研",
    "今年收入增長",
    "營業收入增長",
    "稅收入口開放",
    "資料庫設計",
    "國務院總理李克強調研",
    "売上高は増えた",
    "データベース設計を見直す",
    "東京都知事選挙の結果",
    "私は昨日学校へ行きました",
];

/// The committed blob (`scripts/build-cjk-dictionary.py` rebuilds it).
fn dictionary_blob() -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/cjk-dictionary.blob");
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn the_installed_dictionary_splits_text_as_the_compiled_one_does() {
    install_dictionary(dictionary_blob()).expect("the pinned blob installs");
    for text in CJ_STRINGS {
        let compiled = dictionary::compiled_breaks(text);
        let installed = dictionary::installed_breaks(text).expect("a blob is installed");
        assert_eq!(installed, compiled, "{text}");
        assert!(compiled.len() > 2, "{text} splits into more than one word");
    }
}

#[test]
fn a_blob_that_is_not_the_pinned_one_is_refused() {
    let mut blob = dictionary_blob();
    blob[0] ^= 1;
    assert!(matches!(
        install_dictionary(blob),
        Err(DictionaryError::Hash { .. })
    ));
    assert!(matches!(
        install_dictionary(Vec::new()),
        Err(DictionaryError::Hash { .. })
    ));
}

#[test]
fn the_blob_has_the_pinned_hash() {
    use sha2::{Digest, Sha256};
    let found: String = Sha256::digest(dictionary_blob())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(found, DICTIONARY_SHA256);
}

#[test]
fn a_cj_term_needs_the_dictionary_and_a_substring_or_hangul_term_does_not() {
    let pattern = |spelling, mode| TermPattern {
        spelling,
        mode,
        case_sensitive: false,
    };
    assert!(needs_dictionary(&pattern("収入", TermMatch::Word)));
    assert!(needs_dictionary(&pattern("收入", TermMatch::Prefix)));
    assert!(!needs_dictionary(&pattern("収入", TermMatch::Substring)));
    assert!(!needs_dictionary(&pattern("매출", TermMatch::Word)));
    assert!(!needs_dictionary(&pattern("revenue", TermMatch::Word)));
    // Without a dictionary a term in Han is refused, and any other term is found as ever.
    let text = "今年收入增长 매출은";
    assert_eq!(
        find_term_in(text, &pattern("收入", TermMatch::Word), false),
        Err(DictionaryMissing)
    );
    assert_eq!(
        find_term_in(text, &pattern("收入", TermMatch::Word), true)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        find_term_in(text, &pattern("매출", TermMatch::Word), false)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        find_term_in(text, &pattern("收入", TermMatch::Substring), false)
            .unwrap()
            .len(),
        1
    );
}
