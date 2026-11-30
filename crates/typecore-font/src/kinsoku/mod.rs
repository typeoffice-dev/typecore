//! CJK line-breaking restrictions (kinsoku shori / 금칙 처리).
//!
//! Two classes of character constrain where a line may break:
//!
//! - **No-start**: closing brackets and quotes, sentence punctuation,
//!   the middle dot, the ellipsis, the repeat marks, the small kana at
//!   the strict level, and (after a digit) `%‰℃`. None of them may open
//!   a line.
//! - **No-end**: opening brackets and quotes, and (before a digit) a
//!   currency sign or `#`. None of them may close a line.
//!
//! The classes are script-neutral: Hangul, Japanese and both Chinese
//! scripts share the same brackets, quotes and punctuation, so one
//! table serves all four (see "CJK Script Equality" in the project's
//! instructions). Where a rule differs by language it is because
//! PowerPoint was measured setting that language differently.
//!
//! # The two levels
//!
//! `<p:presentation @strictFirstAndLastChars>` picks between two sets of
//! characters that may not open a line. The ECMA-376 attribute is a
//! boolean whose schema default is `true` (`CT_Presentation` in
//! `pml.xsd`); WordprocessingML spells the same choice as
//! `<w:strictFirstAndLastChars>`, which Microsoft documents as "the
//! strict set of Kinsoku rules shall be applied … if this element is
//! omitted, then standard rules shall apply"
//! (<https://learn.microsoft.com/en-us/previous-versions/office/developer/office-2010/cc879937(v=office.14)>).
//!
//! The two sets differ by exactly one group of characters. ECMA-376
//! Part 4's default kinsoku settings give, for Japanese, a standard
//! no-start set of
//! `!%),.:;?]}¢°'"‰′″℃、。々〉》」』】〕゛゜ゝゞ・ヽヾ！％），．：；？］｝｡｣､･ﾞﾟ￠`
//! and a strict no-start set that adds the small kana and the prolonged
//! sound mark: `ぁぃぅぇぉっゃゅょゎ`, `ァィゥェォッャュョヮヵヶ`, `ー`
//! and their halfwidth forms `ｧｨｩｪｫｬｭｮｯｰ`
//! (<https://c-rex.net/samples/ooxml/e1/Part4/OOXML_P4_DOCX_kinsoku_topic_ID0ER3HK.html>).
//! Everything else, the brackets, the quotes, the sentence punctuation,
//! the middle dot and the iteration marks, is in both. The same
//! documented defaults give Korean, Simplified Chinese and Traditional
//! Chinese one set each, with no strict variant, so the level changes
//! nothing for text in those scripts: none of the characters it adds
//! occurs in them. The tables here are the union of the five documented
//! sets, so a character any one of them names is held wherever it
//! occurs: the Chinese sets' vertical and small forms, the Japanese
//! sets' halfwidth forms, the Korean set's primes. One pair of tables
//! therefore serves all four scripts; the only question a rule asks of
//! the run's language is the measured one below, where PowerPoint sets
//! Korean apart from the other three.
//!
//! A Korean run answers from lists of its own
//! ([`EastAsianBreaking::korean_keeps_off_start`] and
//! [`EastAsianBreaking::korean_keeps_off_end`]), because PowerPoint opens a
//! Korean line on the vertical and small forms, on `¢ ‰ ′ ″`, on the dashes
//! and on the iteration marks, which the documented Korean set names or the
//! union adds, and keeps off its starts and ends only the marks those lists
//! hold. It applies them at the break between two words, with or without a
//! digit beside the sign.
//!
//! Two departures from the documented strings for the other three
//! languages, each on purpose. The unit signs `%‰℃°` and the currency signs
//! are held only beside a digit, where the documented sets hold them
//! everywhere, and across a space only in the classes that do not name a
//! number ([`forbids_spaced_break_in_run`]); a Japanese run holds its own
//! list of them beside any character ([`EastAsianBreaking::never_opens_line`]
//! and [`EastAsianBreaking::never_ends_line`]), and a Chinese run does not
//! hold `℃` or `％` after a digit, nor `＄` before one. And the ASCII quotes
//! are left out of the no-start set because they open Latin tokens.
//!
//! [`forbids_break`] is the whole interface: it answers whether a break
//! between two adjacent characters is allowed. It is a pure function of
//! the two code points and the level, so wrapping stays deterministic
//! across runs and platforms.

use crate::text_model::KinsokuSets;

use crate::script_context::ScriptFontContext;

mod east_asian;
mod forbids;
mod predicates;

pub use east_asian::*;
pub use forbids::*;
use predicates::*;

/// Which set of characters may not open a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KinsokuLevel {
    /// `strictFirstAndLastChars="1"`, the schema default: the small kana
    /// and the prolonged sound mark may not open a line either.
    #[default]
    Strict,
    /// `strictFirstAndLastChars="0"`: only the punctuation, brackets,
    /// quotes and iteration marks may not open a line.
    Standard,
}

impl KinsokuLevel {
    /// The level a deck asks for with its `strictFirstAndLastChars`.
    #[must_use]
    pub const fn from_strict(strict: bool) -> Self {
        if strict { Self::Strict } else { Self::Standard }
    }
}

/// The line-breaking rules one render wraps by.
///
/// A deck states its own pair of character sets in `<p:kinsoku>`; one
/// that states none wraps on ECMA-376 Part 4's defaults, which
/// [`KinsokuLevel`] picks between. Both forms are resolved once, where
/// a text body begins laying out, and carried from there, so the
/// per-character test stays a pure function of two code points and a
/// reference to this.
///
/// A stated pair replaces the defaults whole rather than adding to
/// them, for the language it names: `@invalStChars` and `@invalEndChars`
/// are required attributes and the standard reads them as the complete
/// sets, so the conditional classes the default tables carry (`%‰℃`
/// after a digit, a currency sign before one) are not in force beside
/// them either.
///
/// The sets govern the language their `@lang` names. ECMA-376 Part 1
/// §19.2.1.17 reads the attribute as the East Asian language the
/// settings apply to, and PowerPoint's own dialog defines the custom
/// characters under a chosen language, so a deck set up while writing
/// Japanese changes how its Japanese runs break and leaves its Korean
/// and Chinese runs on the default tables. Which language a run is in
/// is read from its `lang` and `altLang` by [`east_asian_language`];
/// the four CJK scripts go through the one comparison in
/// [`Kinsoku::stated_for`]. A `<p:kinsoku>` with no `@lang`, and a run
/// that names no East Asian language, take the stated sets.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Kinsoku {
    level: KinsokuLevel,
    stated: Option<KinsokuSets>,
}

impl Kinsoku {
    /// The default tables at the level the deck's
    /// `strictFirstAndLastChars` asked for.
    #[must_use]
    pub const fn level(level: KinsokuLevel) -> Self {
        Self {
            level,
            stated: None,
        }
    }

    /// The deck's own sets when it states a `<p:kinsoku>`, and the
    /// default tables at `level` when it does not.
    #[must_use]
    pub fn of(level: KinsokuLevel, stated: Option<KinsokuSets>) -> Self {
        Self { level, stated }
    }

    /// The sets the deck stated, or `None` when it stated none.
    #[must_use]
    pub const fn stated(&self) -> Option<&KinsokuSets> {
        self.stated.as_ref()
    }

    /// The sets the deck stated when they govern a run in `language`, an
    /// East Asian language tag as [`east_asian_language`] reads it, or
    /// `None` when the deck stated none or stated them for another
    /// language.
    ///
    /// The stated `@lang` and the run's tag are compared as the CJK
    /// script each names (`ko-KR` and `ko` are one language; `zh-CN` and
    /// `zh-TW` are two), so the four scripts are told apart by one rule.
    /// A stated element with no `@lang` governs every run, and a run
    /// naming no East Asian language takes the deck's sets, since the
    /// deck is the only thing that says how its own text breaks.
    #[must_use]
    pub fn stated_for(&self, language: Option<&str>) -> Option<&KinsokuSets> {
        let sets = self.stated.as_ref()?;
        let Some(stated_lang) = sets.lang.as_deref() else {
            return Some(sets);
        };
        let Some(run_lang) = language else {
            return Some(sets);
        };
        let stated_script = ScriptFontContext::script_code_of_language(stated_lang);
        let run_script = ScriptFontContext::script_code_of_language(run_lang);
        match (stated_script, run_script) {
            (Some(stated), Some(run)) if stated == run => Some(sets),
            // A stated tag that names no CJK script (`en-US`) narrows
            // nothing: the sets stand for the deck.
            (None, _) => Some(sets),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod stated_sets;
