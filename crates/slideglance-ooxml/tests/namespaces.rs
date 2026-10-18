//! The namespace table is the Open XML SDK's with the supplementary descriptions' namespaces, as
//! `namespaces/mod.rs` says it is transcribed.

use std::path::PathBuf;

use slideglance_ooxml::NAMESPACES;

fn schemas() -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "..", "..", "testing", "schemas"]
        .iter()
        .collect()
}

fn read_json(path: &PathBuf) -> serde_json::Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn the_table_is_the_sdk_namespace_list_and_the_supplements_sorted_by_prefix() {
    let sdk = read_json(&schemas().join("open-xml-sdk").join("namespaces.json"));
    let mut expected: Vec<(String, String)> = sdk
        .as_array()
        .expect("a JSON list")
        .iter()
        .map(|e| {
            (
                e["Prefix"].as_str().expect("a prefix").to_owned(),
                e["Uri"].as_str().expect("a URI").to_owned(),
            )
        })
        .filter(|(prefix, _)| !prefix.is_empty())
        .collect();
    let mut supplements: Vec<PathBuf> = std::fs::read_dir(schemas().join("ms-pptx"))
        .expect("the supplementary descriptions")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    supplements.sort();
    assert!(!supplements.is_empty());
    for path in &supplements {
        let doc = read_json(path);
        expected.push((
            doc["Prefix"].as_str().expect("a prefix").to_owned(),
            doc["TargetNamespace"]
                .as_str()
                .expect("a namespace")
                .to_owned(),
        ));
    }
    // A supplement for a namespace the SDK lists adds placements only, not another entry.
    expected.sort();
    expected.dedup();
    let table: Vec<(String, String)> = NAMESPACES
        .iter()
        .map(|(p, u)| ((*p).to_owned(), (*u).to_owned()))
        .collect();
    assert_eq!(table, expected);
}
