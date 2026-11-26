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

/// The messages of one language: key to text.
type Messages = HashMap<&'static str, &'static str>;

/// The embedded resource files of a crate, by language, parsed on first use.
///
/// A file holds one `key = text` message a line; `#` lines and blank lines are skipped, and no
/// other Fluent construct (attribute, variable, select) is used.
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

    /// Every message key `language` holds, sorted.
    pub fn keys(&self, language: Language) -> Vec<&'static str> {
        let mut keys: Vec<_> = self.messages(language).keys().copied().collect();
        keys.sort_unstable();
        keys
    }

    fn messages(&self, language: Language) -> &Messages {
        let i = language.index();
        self.parsed[i].get_or_init(|| parse(self.sources[i]))
    }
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
}
