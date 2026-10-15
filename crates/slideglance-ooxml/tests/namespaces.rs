//! The namespace table is the Open XML SDK's, as `namespaces/mod.rs` says it is transcribed.

use std::path::PathBuf;

use slideglance_ooxml::NAMESPACES;

#[test]
fn the_table_is_the_sdk_namespace_list_sorted_by_prefix() {
    let path: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "..",
        "..",
        "testing",
        "schemas",
        "open-xml-sdk",
        "namespaces.json",
    ]
    .iter()
    .collect();
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let entries: Vec<serde_json::Value> =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).expect("a JSON list");
    let mut expected: Vec<(String, String)> = entries
        .iter()
        .map(|e| {
            (
                e["Prefix"].as_str().expect("a prefix").to_owned(),
                e["Uri"].as_str().expect("a URI").to_owned(),
            )
        })
        .filter(|(prefix, _)| !prefix.is_empty())
        .collect();
    expected.sort();
    let table: Vec<(String, String)> = NAMESPACES
        .iter()
        .map(|(p, u)| ((*p).to_owned(), (*u).to_owned()))
        .collect();
    assert_eq!(table, expected);
}
