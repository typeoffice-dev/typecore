//! Whether a break between two characters is forbidden.

use super::*;

/// Whether a line break between `before` and `after` is forbidden in a
/// run whose East Asian language is `language`, as a line is wrapped
/// between two characters that touch:
/// the deck's stated sets when they govern the run
/// ([`Kinsoku::stated_for`]); nothing where [`EastAsianBreaking`] holds
/// no rule at this break; the default tables otherwise
/// ([`forbids_break_for`]). `in_split_word` says whether the break
/// falls inside a word too wide for its column.
#[must_use]
pub fn forbids_break_in_run(
    before: char,
    after: char,
    rules: &Kinsoku,
    language: Option<&str>,
    in_split_word: bool,
) -> bool {
    if rules.stated_for(language).is_none()
        && !EastAsianBreaking::of_language(language).holds(in_split_word)
    {
        return false;
    }
    forbids_break_for(before, after, rules, language)
}

/// [`forbids_break_in_run`] for a break at a space between `before` and
/// `after`. A Korean run, which breaks between words, holds the rules
/// across the space as it holds them anywhere. The other runs hold only
/// the unconditional classes there: a unit sign after a digit and a
/// currency sign before one bind characters that touch, so a space
/// between the sign and the number frees the break.
///
/// Measured in PowerPoint 16.113 for Mac, 12 pt, columns swept from 0.9
/// to 2.85 in by 0.13 in: `ja-JP`, `zh-CN` and `zh-TW` runs ended a line
/// on the `₩` of `₩ 300`, and the Chinese runs opened a line on the `℃`
/// of `25 ℃` and on the `%` of `60 %`; a `ko-KR` run kept `25 ℃` and
/// `60 %` whole and ended a line on `₩` (which no Korean set names, see
/// [`forbids_break_for`]). CJK equality: the four scripts go through this
/// one rule, and where they differ it is the measured difference between
/// breaking by word and breaking by character.
#[must_use]
pub fn forbids_spaced_break_in_run(
    before: char,
    after: char,
    rules: &Kinsoku,
    language: Option<&str>,
    in_split_word: bool,
) -> bool {
    if EastAsianBreaking::of_language(language) == EastAsianBreaking::Korean {
        return forbids_break_in_run(before, after, rules, language, in_split_word);
    }
    if rules.stated_for(language).is_none()
        && !EastAsianBreaking::of_language(language).holds(in_split_word)
    {
        return false;
    }
    if let Some(sets) = rules.stated_for(language) {
        return sets.no_start_chars.contains(after) || sets.no_end_chars.contains(before);
    }
    forbids_unconditionally(before, after, rules, language)
}

/// Whether a line break between `before` and `after` is forbidden, in a
/// run naming no East Asian language: the deck's stated sets when it has
/// them, else the default tables. See [`forbids_break_for`].
#[must_use]
pub fn forbids_break(before: char, after: char, rules: &Kinsoku) -> bool {
    forbids_break_for(before, after, rules, None)
}

/// Whether a line break between `before` and `after` is forbidden in a
/// run whose East Asian language is `language`.
///
/// `before` is the last character of the line that would end and
/// `after` the first character of the line that would open. The deck's
/// stated sets decide when they govern `language`
/// ([`Kinsoku::stated_for`]), the default tables otherwise. Returns
/// `false` for every pair the rules do not name, so Latin word
/// boundaries are unaffected.
#[must_use]
pub fn forbids_break_for(
    before: char,
    after: char,
    rules: &Kinsoku,
    language: Option<&str>,
) -> bool {
    if let Some(sets) = rules.stated_for(language) {
        return sets.no_start_chars.contains(after) || sets.no_end_chars.contains(before);
    }
    let breaking = EastAsianBreaking::of_language(language);
    if forbids_unconditionally(before, after, rules, language)
        || breaking.never_opens_line(after)
        || breaking.never_ends_line(before)
    {
        return true;
    }
    // A Chinese run opens a line on `℃` after a number: measured in
    // PowerPoint 16.113 for Mac, `zh-CN` and `zh-TW` runs set `２５` /
    // `℃也有` where `ja-JP` and `ko-KR` runs kept `５℃` together.
    let chinese = EastAsianBreaking::of_language(language).is_chinese();
    if is_no_start_after_digit(after) && is_digit(before) && !(chinese && after == '℃') {
        return true;
    }
    if !is_digit(after) {
        return false;
    }
    is_no_end_before_digit(before)
        || (before == '￦' && EastAsianBreaking::of_language(language) == EastAsianBreaking::Korean)
}

/// The default tables' classes that hold whatever the characters are
/// next to: the no-start and no-end sets at the deck's level.
fn forbids_unconditionally(
    before: char,
    after: char,
    rules: &Kinsoku,
    language: Option<&str>,
) -> bool {
    let breaking = EastAsianBreaking::of_language(language);
    let no_start = is_no_start(after)
        || (rules.level == KinsokuLevel::Strict && is_no_start_strict_only(after));
    (no_start && !breaking.opens_line_on(after))
        || (is_no_end(before) && !breaking.ends_line_on(before))
}
