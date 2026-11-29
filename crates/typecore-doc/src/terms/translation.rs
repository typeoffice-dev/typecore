//! `term-translation`: a translation of a language variant (`docs/design/deck-inputs.md`,
//! 「문서 변형」, 「덱 용어집」) that leaves out the spelling the glossary gives a term the
//! source text writes, or changes a spelling the glossary keeps.
//!
//! The check reads the language options through the variant settings and each translation
//! through its provenance key (`crate::variants::language_texts`): the source text it compares
//! is the paragraph's text as the source writes it now, and the language is the one the option
//! states. A file, an entry or a key that does not read is for the variant check to report.

use serde_json::Value;
use typecore_registry::glossary::{GlossaryFile, Term};
use typecore_registry::{Code, Diagnostic, Source};
use typecore_text::terms::{DictionaryState, dictionary_state, find_term};

use super::{term_needs_dictionary, term_pattern};
use crate::Files;
use crate::variants::{ProductVariants, language_texts};
use typecore_registry::variants::PageSetting;

/// The spelling a term has in the language `lang`: its entry for the whole tag, else for the
/// tag's language (`en` for `en-US`).
fn translation_into<'t>(term: &'t Term, lang: &str) -> Option<&'t String> {
    term.translations.get(lang).or_else(|| {
        let language = lang.split('-').next().unwrap_or(lang);
        term.translations.get(language)
    })
}

/// The line and column, from 1, where the entry `key` of the file `text` stands: its key.
fn key_position(text: &str, key: &str) -> (u32, u32) {
    let quoted = serde_json::to_string(key).unwrap_or_default();
    let Some(offset) = text.find(&quoted) else {
        return (1, 1);
    };
    let before = &text[..offset];
    let line = before.matches('\n').count() + 1;
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let column: usize = before[line_start..]
        .chars()
        .map(char::len_utf16)
        .sum::<usize>()
        + 1;
    (
        u32::try_from(line).unwrap_or(1),
        u32::try_from(column).unwrap_or(1),
    )
}

/// The `term-translation` diagnostics of the document's language variants, read by the
/// configuration's `variants`, against `glossary`, at the entry of the variant file that holds
/// the translation.
pub fn check_translations<S: PageSetting>(
    files: &Files,
    glossary: &GlossaryFile,
    product: &ProductVariants<S>,
    variants: Option<&Value>,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for language in language_texts(files, product, variants) {
        let (path, lang) = (&language.path, &language.lang);
        for (key, source, translated) in &language.entries {
            for term in &glossary.terms {
                // The findings of a term in Han or kana wait for the word dictionary.
                if dictionary_state() == DictionaryState::Missing && term_needs_dictionary(term) {
                    continue;
                }
                if find_term(source, &term_pattern(term, &term.use_))
                    .unwrap_or_default()
                    .is_empty()
                {
                    continue;
                }
                let wanted = if term.keep {
                    Some(&term.use_)
                } else {
                    translation_into(term, lang)
                };
                let Some(wanted) = wanted else {
                    continue;
                };
                if !find_term(translated, &term_pattern(term, wanted))
                    .unwrap_or_default()
                    .is_empty()
                {
                    continue;
                }
                let (line, column) = key_position(&language.text, key);
                let message = if term.keep {
                    format!(
                        "{path}: the translation of {key:?} changes {:?}, which the glossary keeps",
                        term.use_
                    )
                } else {
                    format!(
                        "{path}: the translation of {key:?} lacks {wanted:?}, the glossary's \
                         spelling of {:?} in {lang}",
                        term.use_
                    )
                };
                out.push(
                    Diagnostic::new(Code::TermTranslation, message)
                        .actual(translated.as_str())
                        .expected([wanted.clone()])
                        .at(Some(Source {
                            file: path.clone(),
                            line,
                            column,
                            end_line: line,
                            end_column: column,
                        })),
                );
            }
        }
    }
    out
}
