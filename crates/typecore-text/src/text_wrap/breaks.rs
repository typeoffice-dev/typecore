//! Where a line may break: East Asian line-breaking rules, words cut into runs, tabs, hyphens and no-break spaces.

use super::*;

/// Flags every token a line may not open with ([`binds_to_the_text_before`]).
pub(super) fn mark_no_break_before(
    tokens: &mut [Token],
    runs: &[TextRun],
    rules: &Kinsoku,
    breaks: WordBreaks,
) {
    for index in 1..tokens.len() {
        tokens[index].no_break_before =
            binds_to_the_text_before(tokens, index, runs, rules, breaks);
    }
}

/// Whether a line may not open with the token at `index`: where a kinsoku
/// rule binds it to what precedes it, and where no break opportunity lies
/// before it at all.
///
/// - A line opens with a tab wherever one stands, and what follows a tab
///   stays with it, whatever it is but a space or another tab. No rule of
///   the marks is read across one.
/// - A line opens with anything behind a hyphen ([`breaks_after`]), a mark
///   no line opens with among them.
/// - A no-break space (U+00A0) holds to the space before it.
/// - The pair a break would separate is the last character of the text
///   before the break and the first character after it. Whitespace is
///   transparent to the rules: a break at the space in `가 」` would still
///   open a line with `」`, so the space token carries the flag too.
/// - Two runs with one word between them hold together ([`glued_at`]).
///
/// A hard break is the author's own, so the rules stop at one. A run that
/// measures itself is not a character either: the text it carries is a
/// fallback nobody draws when the run draws, so no rule reads it. The
/// language the rules are read in is the one of the run that would open the
/// line, since it is the character opening the line that a deck's own set is
/// stated for.
///
/// Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/line-breaks`
/// and `line-ends`): `nn nnn-|」日日` in every language, `nn|nnn <NBSP>n|n` in a
/// column that holds `nn nnn` and the space, `one|<tab>two` where `two` passes the
/// end of the line behind its stop.
fn binds_to_the_text_before(
    tokens: &[Token],
    index: usize,
    runs: &[TextRun],
    rules: &Kinsoku,
    breaks: WordBreaks,
) -> bool {
    let (previous, this) = (&tokens[index - 1], &tokens[index]);
    if this.force_break || is_tab(this) {
        return false;
    }
    if is_tab(previous) {
        return !is_space(this);
    }
    if this.atomic || (!is_space(this) && ends_in_a_hyphen(previous)) {
        return false;
    }
    let Some(after) = following_char(tokens, index) else {
        return false;
    };
    let spaced = is_space(this) || is_space(previous);
    if spaced && after == '\u{a0}' {
        return true;
    }
    let Some(before) = preceding_char(tokens, index) else {
        return false;
    };
    let language = run_language(runs, this.run_index);
    if spaced {
        return forbids_spaced_break_in_run(before, after, rules, language, false);
    }
    forbids_break_in_run(before, after, rules, language, false)
        || (!breaks.inside_latin_words
            && glued_at(tokens, runs, index, breaks.east_asian_words_whole))
}

/// Whether `token` ends in a sign a line may break after ([`breaks_after`]).
fn ends_in_a_hyphen(token: &Token) -> bool {
    !token.atomic && token.text.ends_with(breaks_after)
}

/// Whether the token at `index` opens a run and the two characters that touch
/// there would be one word had they been in one run
/// ([`split_text_into_fragments_in`]). A run boundary is a change of style, not
/// a break opportunity: a word whose middle is bold wraps as one word, and so
/// does the `처리한다(Ⅴ` a builder cuts into a Korean run and a numeral run with
/// no language. The word is set whole, `Korean` style, when either run sets its
/// words whole.
///
/// A paragraph that breaks inside words (`latinLnBrk`) skips this; the
/// caller asks only where no whitespace lies between the two tokens.
fn glued_at(
    tokens: &[Token],
    runs: &[TextRun],
    index: usize,
    east_asian_words_whole: bool,
) -> bool {
    let (Some(previous), Some(this)) = (tokens.get(index.wrapping_sub(1)), tokens.get(index))
    else {
        return false;
    };
    if previous.atomic || previous.force_break || previous.run_index == this.run_index {
        return false;
    }
    let (Some(before), Some(after)) = (previous.text.chars().last(), this.text.chars().next())
    else {
        return false;
    };
    let words_whole = east_asian_words_whole
        || [previous.run_index, this.run_index].into_iter().any(|run| {
            EastAsianBreaking::of_language(run_language(runs, run)) == EastAsianBreaking::Korean
        });
    split_text_into_fragments_in(&format!("{before}{after}"), words_whole).len() == 1
}

/// The East Asian language of the run at `index`, as the rules read it.
pub(super) fn run_language(runs: &[TextRun], index: usize) -> Option<&str> {
    let properties = &runs.get(index)?.properties;
    east_asian_language(properties.lang.as_deref(), properties.alt_lang.as_deref())
}

/// Whether the rules read past `token` to the characters on its other side:
/// a space, a run that measures itself or a token with no text.
fn is_transparent(token: &Token) -> bool {
    token.atomic || token.text.is_empty() || is_space(token)
}

/// Last character before the break at `index`, skipping whitespace and
/// stopping at a hard break and at a tab.
fn preceding_char(tokens: &[Token], index: usize) -> Option<char> {
    tokens[..index]
        .iter()
        .rev()
        .take_while(|t| !t.force_break && !is_tab(t))
        .find(|t| !is_transparent(t))
        .and_then(|t| t.text.chars().last())
}

/// First character after the break at `index`, skipping whitespace and
/// stopping at a hard break and at a tab.
fn following_char(tokens: &[Token], index: usize) -> Option<char> {
    tokens[index..]
        .iter()
        .take_while(|t| !t.force_break && !is_tab(t))
        .find(|t| !is_transparent(t))
        .and_then(|t| t.text.chars().next())
}

/// The segments of one finished line: its pieces merged by run, without the
/// spaces that hang past its end ([`hangs_past_line`]). `hyphenated` says that
/// the line broke at a soft hyphen, which it then ends in a hyphen for.
///
/// A run that measures itself keeps a segment of its own whatever its
/// text holds. Its `mc:Fallback` may be empty and the equation still
/// draws, so neither the merge nor the trim may drop it, and it is never
/// merged into a neighbour's text. A tab keeps one too, and its room at the
/// end of the line with it.
pub(super) fn line_segments(
    pieces: &[Piece<'_>],
    runs: &[TextRun],
    hyphenated: bool,
) -> Vec<LineSegment> {
    let kept = pieces
        .iter()
        .rposition(|piece| !is_space(piece.token))
        .map_or(0, |last| last + 1);
    let mut segments: Vec<LineSegment> = Vec::new();
    // The run the last segment may take more text of.
    let mut open: Option<usize> = None;
    for &Piece { token, text, width } in &pieces[..kept] {
        let tab = is_tab(token);
        let merges = !token.atomic && !tab;
        if merges
            && open == Some(token.run_index)
            && let Some(last) = segments.last_mut()
        {
            last.text.push_str(text);
            continue;
        }
        segments.push(LineSegment {
            text: text.to_owned(),
            properties: runs[token.run_index].properties.clone(),
            source_run: token.run_index,
            tab_advance: tab.then_some(width),
        });
        open = merges.then_some(token.run_index);
    }
    if hyphenated && let Some(last) = segments.last_mut() {
        last.text = with_a_hyphen(&last.text);
    }
    segments
}

/// `text`, which ends in a soft hyphen, as a line that breaks there shows it.
pub(super) fn with_a_hyphen(text: &str) -> String {
    let mut shown = text.strip_suffix(SOFT_HYPHEN).unwrap_or(text).to_owned();
    shown.push('-');
    shown
}

/// Whether a line shows the character `shown` for `written`, the paragraph's
/// own: the same, or the hyphen of a soft hyphen the line breaks at.
pub(crate) fn shows(shown: char, written: char) -> bool {
    shown == written || (shown == '-' && written == SOFT_HYPHEN)
}
