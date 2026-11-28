//! The deck glossary, `<deck>/.slideglance/glossary.json`: the spellings a deck uses for its
//! terms (`docs/design/deck-inputs.md`, 「덱 용어집」). Its JSON schema,
//! `catalog/glossary.schema.json`, is generated from these types.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The glossary: its terms, in the order the file lists them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GlossaryFile {
    /// The terms.
    pub terms: Vec<Term>,
}

/// How a term's spelling is found in a text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum MatchMode {
    /// Whole words; a Korean or Japanese word may carry a particle after the term.
    #[default]
    Word,
    /// A word that starts with the spelling.
    Prefix,
    /// The spelling anywhere in the text.
    Substring,
}

/// One term: the spelling to use and the spellings that mean the same and are not used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Term {
    /// The spelling to use.
    #[serde(rename = "use")]
    pub use_: String,
    /// Spellings with the same meaning that the deck does not use.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub avoid: Vec<String>,
    /// What the term means in the deck.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Whether the case of Latin letters tells spellings apart.
    #[serde(default, skip_serializing_if = "is_false")]
    pub case_sensitive: bool,
    /// How the spellings are found in a text.
    #[serde(default, rename = "match", skip_serializing_if = "is_default_mode")]
    pub match_: MatchMode,
    /// The spelling in other languages, by language tag (`en`, `ja`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub translations: BTreeMap<String, String>,
    /// Whether the spelling stays as it is in every language variant.
    #[serde(default, skip_serializing_if = "is_false")]
    pub keep: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_default_mode(mode: &MatchMode) -> bool {
    *mode == MatchMode::Word
}

/// `catalog/glossary.schema.json`.
pub fn glossary_schema() -> String {
    let schema = schemars::schema_for!(GlossaryFile);
    format!("{:#}\n", schema.as_value())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_term_reads_back_with_its_defaults() {
        let file: GlossaryFile = serde_json::from_str(
            r#"{ "terms": [
                { "use": "매출", "avoid": ["수익"], "translations": { "en": "revenue" } },
                { "use": "SlideGlance", "caseSensitive": true, "keep": true, "match": "substring" }
            ] }"#,
        )
        .expect("reads");
        assert_eq!(file.terms[0].match_, MatchMode::Word);
        assert!(!file.terms[0].case_sensitive);
        assert_eq!(file.terms[0].translations["en"], "revenue");
        assert!(file.terms[1].keep && file.terms[1].case_sensitive);
        assert_eq!(file.terms[1].match_, MatchMode::Substring);
    }

    #[test]
    fn a_misspelt_field_and_a_wrong_value_are_refused() {
        assert!(
            serde_json::from_str::<GlossaryFile>(r#"{ "terms": [ { "uses": "a" } ] }"#).is_err()
        );
        assert!(
            serde_json::from_str::<GlossaryFile>(
                r#"{ "terms": [ { "use": "a", "match": "all" } ] }"#
            )
            .is_err()
        );
        assert!(serde_json::from_str::<GlossaryFile>(r#"{ "words": [] }"#).is_err());
    }

    #[test]
    fn the_schema_names_every_field_and_mode() {
        let schema = glossary_schema();
        for name in [
            "use",
            "avoid",
            "note",
            "caseSensitive",
            "match",
            "translations",
            "keep",
        ] {
            assert!(schema.contains(&format!("\"{name}\"")), "{name}");
        }
        for mode in ["word", "prefix", "substring"] {
            assert!(schema.contains(&format!("\"{mode}\"")), "{mode}");
        }
        assert!(schema.contains("\"additionalProperties\": false"));
    }
}
