//! The language of the text the renderer provides itself, as opposed to text a document states.
//!
//! A chart's display-unit label names its unit in the language of the application that
//! shows the chart, as PowerPoint writes it in its interface language. The caller passes
//! that language in its render options (`ui_language`); nothing here reads the
//! environment, and one language always draws the same pixels.
//!
//! The texts are resources, Fluent-syntax files per language under `strings/<tag>/`, each
//! message keyed by a stable identifier (`chart-unit-<token>` and `chart-trendline-<token>`, the
//! token being the schema's own enumeration value; `picture-*` for the frame of an unreachable
//! picture link). The files are embedded and read once per language.

use typecore_model::language::{Catalog, Language};

/// A language the renderer's own text is provided in: the builder's [`Language`].
pub type UiLanguage = Language;

static CATALOG: Catalog = Catalog::new(
    &[
        include_str!("../strings/en/chart.ftl"),
        include_str!("../strings/en/picture.ftl"),
    ],
    &[
        include_str!("../strings/ko/chart.ftl"),
        include_str!("../strings/ko/picture.ftl"),
    ],
);

/// The text of the message `key` in `language`, or `None` when it holds none.
pub fn text(language: UiLanguage, key: &str) -> Option<&'static str> {
    CATALOG.text(language, key)
}

/// The text of the message `key` in `language` with the `values` it names.
pub(crate) fn filled(language: UiLanguage, key: &str, values: &[(&str, &str)]) -> String {
    CATALOG.say(language, key, values)
}

/// The name of the display unit with schema token `token` (`ST_BuiltInUnit`, `ST_AxisUnit`) in
/// `language`, or `None` when the language holds none.
pub fn unit_name(language: UiLanguage, token: &str) -> Option<&'static str> {
    text(language, &format!("chart-unit-{token}"))
}

#[cfg(test)]
mod tests {
    use typecore_model::schema::{c, cx};

    use super::*;

    #[test]
    fn every_language_holds_the_same_messages() {
        let english = CATALOG.keys(UiLanguage::English);
        assert!(!english.is_empty());
        for language in UiLanguage::ALL {
            assert_eq!(CATALOG.keys(language), english, "{}", language.tag());
        }
        assert_eq!(CATALOG.problems(), Vec::<String>::new());
    }

    /// Every kind of trendline the schema names (`ST_TrendlineType`) has a name in every language.
    #[test]
    fn every_trendline_type_of_the_schema_has_a_name_in_every_language() {
        for language in UiLanguage::ALL {
            for token in c::TrendlineType2::BINDING.tokens {
                let name = text(language, &format!("chart-trendline-{token}"));
                assert!(
                    name.is_some_and(|name| name.contains("{ $series }")),
                    "{} names no trendline {token}",
                    language.tag()
                );
            }
        }
    }

    /// The unit names are resources keyed `chart-unit-<token>` for the schema's own display-unit
    /// tokens (`ST_BuiltInUnit` and `ST_AxisUnit`): every token has a name in English and in
    /// Korean, and no other `chart-unit-` key exists.
    #[test]
    fn every_display_unit_token_of_the_schema_has_a_name_in_every_language() {
        let mut tokens: Vec<&str> = Vec::new();
        tokens.extend(c::BuiltInUnit2::BINDING.tokens);
        tokens.extend(cx::AxisUnit::BINDING.tokens);
        tokens.sort_unstable();
        tokens.dedup();
        assert!(tokens.contains(&"thousands") && tokens.contains(&"percentage"));
        for language in UiLanguage::ALL {
            for token in &tokens {
                let name = unit_name(language, token);
                assert!(
                    name.is_some_and(|name| !name.is_empty()),
                    "{} names no unit {token}",
                    language.tag()
                );
            }
            let keyed: Vec<&str> = CATALOG
                .keys(language)
                .into_iter()
                .filter_map(|key| key.strip_prefix("chart-unit-"))
                .collect();
            let mut wanted = tokens.clone();
            wanted.sort_unstable();
            let mut keyed = keyed;
            keyed.sort_unstable();
            assert_eq!(keyed, wanted, "{}", language.tag());
        }
    }
}
