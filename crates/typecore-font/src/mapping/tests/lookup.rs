//! Tests of user overrides, case-insensitive lookup, full-width normalization and the default table.

use std::ptr;

use super::*;

// -- create_font_mapping --------------------------------------------------

#[test]
fn create_font_mapping_with_no_user_returns_default_copy() {
    let m = create_font_mapping::<Vec<(String, String)>>(None);
    assert_eq!(m.get("Calibri").map(String::as_str), Some("Carlito"));
    assert_eq!(m.get("Arial").map(String::as_str), Some("Liberation Sans"));
}

#[test]
fn create_font_mapping_user_overrides_default() {
    let user = vec![("Calibri".to_string(), "Custom Font".to_string())];
    let m = create_font_mapping(Some(user));
    assert_eq!(m.get("Calibri").map(String::as_str), Some("Custom Font"));
    assert_eq!(m.get("Arial").map(String::as_str), Some("Liberation Sans"));
}

#[test]
fn create_font_mapping_user_can_add_new_entries() {
    let user = vec![("My Custom Font".to_string(), "Noto Sans".to_string())];
    let m = create_font_mapping(Some(user));
    assert_eq!(
        m.get("My Custom Font").map(String::as_str),
        Some("Noto Sans")
    );
    assert_eq!(m.get("Calibri").map(String::as_str), Some("Carlito"));
}

// -- get_mapped_font lookup semantics -------------------------------------

#[test]
fn get_mapped_font_exact_match() {
    let m: FontMapping = [
        ("Calibri".to_string(), "Carlito".to_string()),
        ("MS Gothic".to_string(), "Noto Sans JP".to_string()),
    ]
    .into_iter()
    .collect();
    assert_eq!(get_mapped_font("Calibri", &m), Some("Carlito".to_string()));
}

#[test]
fn get_mapped_font_case_insensitive() {
    let m: FontMapping = [("Calibri".to_string(), "Carlito".to_string())]
        .into_iter()
        .collect();
    assert_eq!(get_mapped_font("calibri", &m), Some("Carlito".to_string()));
    assert_eq!(get_mapped_font("CALIBRI", &m), Some("Carlito".to_string()));
}

#[test]
fn get_mapped_font_unknown_returns_none() {
    let m: FontMapping = [("Calibri".to_string(), "Carlito".to_string())]
        .into_iter()
        .collect();
    assert_eq!(get_mapped_font("Unknown Font", &m), None);
}

#[test]
fn get_mapped_font_empty_returns_none() {
    let m = default_font_mapping();
    assert_eq!(get_mapped_font("", &m), None);
}

#[test]
fn get_mapped_font_full_width_normalization() {
    let m = default_font_mapping();
    // ＭＳ Ｐゴシック (full-width 'P') → MS Pゴシック.
    assert_eq!(
        get_mapped_font("ＭＳ Ｐゴシック", &m),
        Some("Noto Sans JP".to_string())
    );
    // ＭＳ Ｐ明朝 (full-width 'P') → MS P明朝 → Noto Serif JP
    // (the JP-specific standalone, not the pan-CJK file).
    assert_eq!(
        get_mapped_font("ＭＳ Ｐ明朝", &m),
        Some("Noto Serif JP".to_string())
    );
    // Ideographic space U+3000 → ASCII space.
    assert_eq!(
        get_mapped_font("ＭＳ\u{3000}Ｐゴシック", &m),
        Some("Noto Sans JP".to_string())
    );
}

#[test]
fn normalize_full_width_basic() {
    assert_eq!(normalize_full_width("ＡＢＣ"), "ABC");
    assert_eq!(normalize_full_width("Ｐ"), "P");
    assert_eq!(normalize_full_width("\u{3000}"), " ");
    assert_eq!(normalize_full_width("メイリオ"), "メイリオ");
    assert_eq!(normalize_full_width("ABC"), "ABC");
}

// -- Single source of truth ----------------------------------------------

#[test]
fn default_table_has_no_duplicate_keys() {
    // BTreeMap dedups silently - verify the const's list itself
    // has no duplicate keys, which would indicate an editing
    // mistake (later entry silently overrides earlier).
    let mut seen = std::collections::HashSet::new();
    for (k, _) in DEFAULT_FONT_MAPPING {
        assert!(seen.insert(*k), "duplicate key in const: {k}");
    }
}

#[test]
fn default_table_runtime_matches_const_size() {
    // Sanity: BTreeMap has the same number of entries as the const
    // (since we just verified no dup keys, runtime size must match).
    assert_eq!(default_font_mapping().len(), DEFAULT_FONT_MAPPING.len());
}

#[test]
fn the_shared_table_is_the_default_one_made_once() {
    assert_eq!(*shared_font_mapping(), default_font_mapping());
    assert!(ptr::eq(shared_font_mapping(), shared_font_mapping()));
}
