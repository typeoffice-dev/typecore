use super::*;

fn selection(text: &str) -> VariantSelection {
    VariantSelection::parse(text).unwrap()
}

#[test]
fn a_selection_reads_back_and_refuses_what_names_no_axis() {
    let s = selection("size=a4, language=en");
    assert_eq!(s.size.as_deref(), Some("a4"));
    assert_eq!(s.to_string(), "size=a4,language=en");
    assert!(VariantSelection::parse("colour=red").is_err());
    assert!(VariantSelection::parse("size").is_err());
    assert!(VariantSelection::parse("size=a,size=b").is_err());
    assert!(VariantSelection::parse("").unwrap().is_default());
}

#[test]
fn the_variant_file_schema_refuses_unknown_fields() {
    let schema = variant_schema();
    assert!(schema.contains("\"values\""));
    assert!(schema.contains("\"texts\""));
    assert!(schema.contains("\"additionalProperties\": false"));
    assert!(serde_json::from_str::<VariantFile>(r#"{ "value": {} }"#).is_err());
    let file: VariantFile = serde_json::from_str(
        r#"{ "texts": { "a.tsx#default/Slide[0]/Title[0]@$text": { "source": "제목", "text": "Title" } } }"#,
    )
    .unwrap();
    assert_eq!(file.texts.len(), 1);
}

#[test]
fn every_combination_starts_with_the_defaults() {
    let settings: VariantSettings = serde_json::from_str(
        r#"{ "size": [{ "id": "a4", "label": "A4", "width": "21cm", "height": "29.7cm" }],
             "language": [{ "id": "en", "label": "English", "lang": "en-US" }] }"#,
    )
    .unwrap();
    let all: Vec<String> = settings
        .combinations()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(all, ["", "language=en", "size=a4", "size=a4,language=en"]);
    assert_eq!(settings.size[0].fit, Fit::Contain);
}
