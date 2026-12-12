//! The languages the builder provides text of its own in, and the resource catalogs that hold
//! that text.
//!
//! The builder writes or draws some text no deck states: a chart's display-unit label, the frame
//! of an unreachable picture, the prompts of a layout its repair makes again, the default name
//! of an element. Each is a resource, a Fluent-syntax file per language under a crate's
//! `strings/<tag>/`, every message keyed by a stable identifier. A crate embeds its files in a
//! [`Catalog`], read once per language. The caller always names the language; nothing here reads
//! the environment.

use std::collections::HashMap;
use std::fmt;
use std::sync::OnceLock;

/// A language the builder holds text of its own in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Language {
    #[default]
    English,
    Korean,
}

impl Language {
    /// Every language, for the checks that each one holds every message.
    pub const ALL: [Language; 2] = [Language::English, Language::Korean];

    /// The language a BCP 47 tag names (`ko`, `ko-KR`, `en-GB`), or `None` for a language the
    /// builder holds no text in.
    pub fn from_tag(tag: &str) -> Option<Self> {
        match tag.split(['-', '_']).next()?.to_ascii_lowercase().as_str() {
            "en" => Some(Self::English),
            "ko" => Some(Self::Korean),
            _ => None,
        }
    }

    /// The language's primary tag.
    pub fn tag(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Korean => "ko",
        }
    }

    fn index(self) -> usize {
        match self {
            Self::English => 0,
            Self::Korean => 1,
        }
    }
}

/// A message of a catalog and the values of its placeables: text a reader makes in the
/// language it shows ([`Said::text`]), so an answer carries no words of one language.
#[derive(Clone)]
pub struct Said {
    catalog: fn() -> &'static Catalog,
    key: &'static str,
    values: Vec<(&'static str, SaidValue)>,
}

/// The value of a placeable of a [`Said`].
#[derive(Clone, Debug, PartialEq)]
pub enum SaidValue {
    /// Text shown as written: a name, a number, source text.
    Text(String),
    /// A message made in the same language.
    Said(Said),
    /// Messages made in the same language, joined by a comma and a space.
    List(Vec<Said>),
}

impl Said {
    /// The message `key` of `catalog`, its placeables given by [`Said::with`] and the like.
    pub fn new(catalog: fn() -> &'static Catalog, key: &'static str) -> Self {
        Said {
            catalog,
            key,
            values: Vec::new(),
        }
    }

    /// The placeable `name` as the text `value`.
    #[must_use]
    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.values.push((name, SaidValue::Text(value.into())));
        self
    }

    /// The placeable `name` as the message `said`.
    #[must_use]
    pub fn with_said(mut self, name: &'static str, said: Said) -> Self {
        self.values.push((name, SaidValue::Said(said)));
        self
    }

    /// The placeable `name` as the messages `list`.
    #[must_use]
    pub fn with_list(mut self, name: &'static str, list: Vec<Said>) -> Self {
        self.values.push((name, SaidValue::List(list)));
        self
    }

    /// The message's key.
    pub fn key(&self) -> &'static str {
        self.key
    }

    /// The values of its placeables, by name.
    pub fn values(&self) -> &[(&'static str, SaidValue)] {
        &self.values
    }

    /// The catalog that holds the message.
    pub fn catalog(&self) -> &'static Catalog {
        (self.catalog)()
    }

    /// The text in `language` ([`Catalog::say`]), each value made in the same language.
    pub fn text(&self, language: Language) -> String {
        let made: Vec<(&str, String)> = self
            .values
            .iter()
            .map(|(name, value)| {
                let text = match value {
                    SaidValue::Text(t) => t.clone(),
                    SaidValue::Said(s) => s.text(language),
                    SaidValue::List(list) => list
                        .iter()
                        .map(|s| s.text(language))
                        .collect::<Vec<_>>()
                        .join(", "),
                };
                (*name, text)
            })
            .collect();
        let values: Vec<(&str, &str)> = made.iter().map(|(n, v)| (*n, v.as_str())).collect();
        self.catalog().say(language, self.key, &values)
    }
}

impl PartialEq for Said {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.values == other.values
    }
}

impl fmt::Debug for Said {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Said")
            .field("key", &self.key)
            .field("values", &self.values)
            .finish()
    }
}

/// The messages of one language: key to text.
type Messages = HashMap<&'static str, &'static str>;

/// The embedded resource files of a crate, by language, parsed on first use.
///
/// A file holds one `key = text` message a line; `#` lines and blank lines are skipped. A text
/// may name a variable as a placeable (`{ $name }`), which [`Catalog::fill`] replaces; no other
/// Fluent construct (attribute, select, term) is used, so the same file also reads as a Fluent
/// resource.
pub struct Catalog {
    sources: [&'static [&'static str]; 2],
    parsed: [OnceLock<Messages>; 2],
}

impl Catalog {
    /// The catalog of the English files `english` and the Korean files `korean`.
    pub const fn new(english: &'static [&'static str], korean: &'static [&'static str]) -> Self {
        Catalog {
            sources: [english, korean],
            parsed: [OnceLock::new(), OnceLock::new()],
        }
    }

    /// The text of the message `key` in `language`, or `None` when the language holds none.
    pub fn text(&self, language: Language, key: &str) -> Option<&'static str> {
        self.messages(language).get(key).copied()
    }

    /// The text of the message `key` in `language` with each placeable `{ $name }` replaced by
    /// the value `values` gives `name`, or `None` when the language holds no such message. A
    /// placeable `values` does not name stays as written.
    pub fn fill(&self, language: Language, key: &str, values: &[(&str, &str)]) -> Option<String> {
        let mut rest = self.text(language, key)?;
        let mut text = String::with_capacity(rest.len());
        while let Some(at) = rest.find("{ $") {
            text.push_str(&rest[..at]);
            let after = &rest[at + 3..];
            let Some(end) = after.find(" }") else {
                text.push_str(&rest[at..]);
                return Some(text);
            };
            let name = &after[..end];
            match values.iter().find(|(n, _)| *n == name) {
                Some((_, value)) => text.push_str(value),
                None => text.push_str(&rest[at..at + 3 + end + 2]),
            }
            rest = &after[end + 2..];
        }
        text.push_str(rest);
        Some(text)
    }

    /// The text of the message `key` in `language` filled from `values` ([`Catalog::fill`]); the
    /// English text when `language` holds none, and `key` itself when neither does, which the
    /// catalogs' coverage tests keep from shipping.
    pub fn say(&self, language: Language, key: &str, values: &[(&str, &str)]) -> String {
        self.fill(language, key, values)
            .or_else(|| self.fill(Language::English, key, values))
            .unwrap_or_else(|| key.to_string())
    }

    /// The embedded files of `language`, as given to [`Catalog::new`]: for a reader that parses
    /// them itself (an application's Fluent bundle).
    pub fn sources(&self, language: Language) -> &'static [&'static str] {
        self.sources[language.index()]
    }

    /// Every message key `language` holds, sorted.
    pub fn keys(&self, language: Language) -> Vec<&'static str> {
        let mut keys: Vec<_> = self.messages(language).keys().copied().collect();
        keys.sort_unstable();
        keys
    }

    /// What keeps the catalog from being whole: a message one language holds and another lacks,
    /// and a message whose placeables differ between the languages. A crate's test asserts its
    /// catalog has none.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let mut keys: Vec<&str> = Language::ALL.iter().flat_map(|&l| self.keys(l)).collect();
        keys.sort_unstable();
        keys.dedup();
        for key in keys {
            let texts: Vec<Option<&str>> =
                Language::ALL.iter().map(|&l| self.text(l, key)).collect();
            for (language, text) in Language::ALL.iter().zip(&texts) {
                if text.is_none() {
                    problems.push(format!("{key}: missing in {}", language.tag()));
                }
            }
            let named: Vec<Vec<&str>> = texts.iter().flatten().map(|t| placeables(t)).collect();
            if named.windows(2).any(|w| w[0] != w[1]) {
                problems.push(format!("{key}: the languages name different values"));
            }
        }
        problems
    }

    fn messages(&self, language: Language) -> &Messages {
        let i = language.index();
        self.parsed[i].get_or_init(|| parse(self.sources[i]))
    }
}

/// The names of the placeables of `text`, sorted.
fn placeables(text: &str) -> Vec<&str> {
    let mut names: Vec<&str> = text
        .split("{ $")
        .skip(1)
        .filter_map(|rest| rest.split_once(" }").map(|(name, _)| name))
        .collect();
    names.sort_unstable();
    names
}

fn parse(sources: &[&'static str]) -> Messages {
    sources
        .iter()
        .flat_map(|source| source.lines())
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(key, text)| (key.trim(), text.trim()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_names_its_language_whatever_the_region() {
        assert_eq!(Language::from_tag("ko"), Some(Language::Korean));
        assert_eq!(Language::from_tag("ko-KR"), Some(Language::Korean));
        assert_eq!(Language::from_tag("en_GB"), Some(Language::English));
        assert_eq!(Language::from_tag("fr"), None);
        assert_eq!(Language::from_tag(""), None);
        for language in Language::ALL {
            assert_eq!(Language::from_tag(language.tag()), Some(language));
        }
    }

    #[test]
    fn a_catalog_reads_each_language_from_its_own_files() {
        static CATALOG: Catalog = Catalog::new(
            &["# a comment\nfirst = One\n\nsecond = a = b"],
            &["first = 하나", "second = 둘"],
        );
        assert_eq!(CATALOG.text(Language::English, "first"), Some("One"));
        assert_eq!(CATALOG.text(Language::English, "second"), Some("a = b"));
        assert_eq!(CATALOG.text(Language::Korean, "second"), Some("둘"));
        assert_eq!(CATALOG.text(Language::Korean, "third"), None);
        assert_eq!(CATALOG.keys(Language::Korean), vec!["first", "second"]);
    }

    #[test]
    fn a_message_fills_its_placeables_from_the_values_given() {
        static CATALOG: Catalog = Catalog::new(
            &["move = move { $what } to { $where }"],
            &["move = { $what }을(를) { $where }(으)로"],
        );
        let values = [("where", "{ $what }"), ("what", "x")];
        assert_eq!(
            CATALOG.fill(Language::English, "move", &values).as_deref(),
            Some("move x to { $what }")
        );
        assert_eq!(
            CATALOG
                .fill(Language::English, "move", &[("what", "x")])
                .as_deref(),
            Some("move x to { $where }")
        );
        assert_eq!(CATALOG.fill(Language::Korean, "stay", &values), None);
    }

    #[test]
    fn a_catalog_tells_a_missing_message_and_different_placeables() {
        static CATALOG: Catalog = Catalog::new(
            &["a = { $x } and { $y }", "b = one", "c = { $x }"],
            &["a = { $y } 그리고 { $x }", "c = { $z }"],
        );
        assert_eq!(
            CATALOG.problems(),
            vec![
                "b: missing in ko".to_string(),
                "c: the languages name different values".to_string()
            ]
        );
    }

    #[test]
    fn said_text_falls_back_to_english_then_to_its_key() {
        static CATALOG: Catalog = Catalog::new(
            &[
                "both = one { $n }",
                "english = only",
                "red = red",
                "blue = blue",
            ],
            &["both = 하나 { $n }", "red = 빨강", "blue = 파랑"],
        );
        fn catalog() -> &'static Catalog {
            &CATALOG
        }
        let said = |key| Said::new(catalog, key).with("n", "1");
        assert_eq!(said("both").text(Language::Korean), "하나 1");
        assert_eq!(said("english").text(Language::Korean), "only");
        assert_eq!(said("neither").text(Language::Korean), "neither");
        assert_eq!(said("both"), said("both"));
        let nested = Said::new(catalog, "both").with_said("n", Said::new(catalog, "red"));
        assert_eq!(nested.text(Language::Korean), "하나 빨강");
        let listed = Said::new(catalog, "both").with_list(
            "n",
            vec![Said::new(catalog, "red"), Said::new(catalog, "blue")],
        );
        assert_eq!(listed.text(Language::English), "one red, blue");
    }
}
