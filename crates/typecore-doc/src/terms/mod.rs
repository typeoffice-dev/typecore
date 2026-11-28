//! The document glossary (`docs/design/deck-inputs.md`, 「덱 용어집」): the file and its
//! reading ([`read_glossary`]), the check of the language variants' translations against it
//! ([`check_translations`]), and how a term's spellings are looked for.

mod read;
mod translation;

pub use read::read_glossary;
pub use translation::check_translations;

use typecore_registry::glossary::{MatchMode, Term};
use typecore_text::terms::{TermMatch, TermPattern, needs_dictionary};

/// How `spelling`, one spelling of `term`, is looked for: by the term's match mode and case.
pub fn term_pattern<'t>(term: &'t Term, spelling: &'t str) -> TermPattern<'t> {
    TermPattern {
        spelling,
        mode: match term.match_ {
            MatchMode::Word => TermMatch::Word,
            MatchMode::Prefix => TermMatch::Prefix,
            MatchMode::Substring => TermMatch::Substring,
        },
        case_sensitive: term.case_sensitive,
    }
}

/// Whether finding any spelling of `term` reads the word dictionary of Han and kana text:
/// it is a spelling of the term the checks look for in the document or in a translation.
pub fn term_needs_dictionary(term: &Term) -> bool {
    std::iter::once(&term.use_)
        .chain(&term.avoid)
        .chain(term.translations.values())
        .any(|spelling| needs_dictionary(&term_pattern(term, spelling)))
}
