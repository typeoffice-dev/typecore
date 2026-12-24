//! The texts of a content package: what a library or a document calls the components it
//! declares, their designs, roles and settings, each in the languages the package holds
//! (`components/<component>/strings/<language>.ftl`). They are read while the app runs, from
//! Fluent sources it is handed, so a document's own are read as a shipped library's are.

use std::borrow::Cow;
use std::fmt;
use std::sync::OnceLock;

use fluent_bundle::{FluentArgs, FluentError, FluentResource, FluentValue};
use icu_locale::fallback::LocaleFallbacker;
use icu_locale::{DataLocale, Locale};

use crate::{Bundle, FALLBACK, empty_bundle};

/// The variable a text of a list's item names its place in, from one.
const ITEM: &str = "item";

struct Texts {
    /// The BCP 47 tag.
    language: String,
    source: Cow<'static, str>,
    /// Parsed the first time a text is looked up in the language.
    parsed: OnceLock<Option<Bundle>>,
}

impl Texts {
    fn parsed(&self) -> Option<&Bundle> {
        self.parsed
            .get_or_init(|| {
                let mut bundle = empty_bundle(&self.language).ok()?;
                // A source that breaks somewhere still gives the messages it holds whole.
                let resource = match FluentResource::try_new(self.source.to_string()) {
                    Ok(resource) | Err((resource, _)) => resource,
                };
                bundle.add_resource_overriding(resource);
                Some(bundle)
            })
            .as_ref()
    }
}

/// The texts one component of a package has, a Fluent source for each language.
///
/// Bound: one parsed bundle for each of its languages a lookup has reached.
pub struct PackageTexts {
    /// The language the package is written in, which holds every text.
    source: String,
    languages: Vec<Texts>,
}

impl fmt::Debug for PackageTexts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PackageTexts")
            .field("source", &self.source)
            .field(
                "languages",
                &self
                    .languages
                    .iter()
                    .map(|t| t.language.as_str())
                    .collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl PackageTexts {
    /// The texts `languages` gives, each language's BCP 47 tag with its Fluent source, of a
    /// package written in the language `source`. Nothing is parsed until a text is looked up.
    #[must_use]
    pub fn new<L, S>(source: &str, languages: impl IntoIterator<Item = (L, S)>) -> Self
    where
        L: Into<String>,
        S: Into<Cow<'static, str>>,
    {
        PackageTexts {
            source: source.to_owned(),
            languages: languages
                .into_iter()
                .map(|(language, source)| Texts {
                    language: language.into(),
                    source: source.into(),
                    parsed: OnceLock::new(),
                })
                .collect(),
        }
    }

    /// The languages it is looked up in for `language`, a BCP 47 tag, in order: the language,
    /// those above it on its `icu_locale` fallback chain and, `beyond` those, [`FALLBACK`] and
    /// the package's own.
    fn chain(&self, language: &str, beyond: bool) -> Vec<&Texts> {
        let mut out: Vec<&Texts> = Vec::new();
        let mut add = |tag: &str| {
            if let Some(texts) = self
                .languages
                .iter()
                .find(|t| t.language.eq_ignore_ascii_case(tag))
                && !out.iter().any(|t| t.language == texts.language)
            {
                out.push(texts);
            }
        };
        add(language);
        if let Ok(locale) = Locale::try_from_str(language) {
            let fallbacker = LocaleFallbacker::new();
            let mut chain = fallbacker
                .for_config(Default::default())
                .fallback_for(DataLocale::from(&locale));
            while !chain.get().is_unknown() {
                add(&chain.get().to_string());
                chain.step();
            }
        }
        if beyond {
            add(FALLBACK.tag());
            add(&self.source);
        }
        out
    }

    /// The text of the message `id`, or of its attribute `attribute`, as the first of
    /// `languages` that has one gives it, with whether it took every value it asks for.
    fn find(
        &self,
        languages: &[&Texts],
        id: &str,
        attribute: Option<&str>,
        args: Option<&FluentArgs<'_>>,
    ) -> Option<(String, bool)> {
        languages.iter().find_map(|texts| {
            let bundle = texts.parsed()?;
            let message = bundle.get_message(id)?;
            let pattern = match attribute {
                Some(name) => message.get_attribute(name)?.value(),
                None => message.value()?,
            };
            let mut errors: Vec<FluentError> = Vec::new();
            let text = bundle.format_pattern(pattern, args, &mut errors);
            Some((text.into_owned(), errors.is_empty()))
        })
    }

    /// The text of the message `id`, or of its attribute `attribute`, for `language`, a BCP 47
    /// tag; `None` where no language has it.
    #[must_use]
    pub fn text(&self, language: &str, id: &str, attribute: Option<&str>) -> Option<String> {
        self.find(&self.chain(language, true), id, attribute, None)
            .map(|(text, _)| text)
    }

    /// [`text`](Self::text) in `language` or one above it alone: a name a document gives in
    /// some languages, which stands beside the one its author wrote for every other.
    #[must_use]
    pub fn own_text(&self, language: &str, id: &str, attribute: Option<&str>) -> Option<String> {
        self.find(&self.chain(language, false), id, attribute, None)
            .map(|(text, _)| text)
    }

    /// The text of the message `id`, or of its attribute `attribute`, for the item at `item` of
    /// a list, counted from one, where the text is written by item (`{ $item }분기`); `None`
    /// for a text that is one for every item.
    #[must_use]
    pub fn item_text(
        &self,
        language: &str,
        id: &str,
        attribute: Option<&str>,
        item: usize,
    ) -> Option<String> {
        let languages = self.chain(language, true);
        let (_, whole) = self.find(&languages, id, attribute, None)?;
        if whole {
            return None;
        }
        let mut args = FluentArgs::with_capacity(1);
        args.set(ITEM, FluentValue::from(item));
        self.find(&languages, id, attribute, Some(&args))
            .map(|(text, _)| text)
    }
}
