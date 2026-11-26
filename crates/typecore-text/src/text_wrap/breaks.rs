//! Where a line may break: characters split for a narrow column, glue, spacing and kinsoku.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn split_token_by_chars(
    token: &Token,
    runs: &[slideglance_font::text_model::TextRun],
    (first_width, rest_width): (f64, f64),
    kinsoku: &Kinsoku,
    hanging: bool,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
    chain_for_run: &dyn Fn(&RunProperties) -> Option<String>,
) -> Vec<Vec<Token>> {
    let run = &runs[token.run_index];
    let font_size = effective_font_size(&run.properties, default_font_size, font_scale);
    let style = FontStyle {
        bold: run.properties.bold.unwrap_or(false),
        italic: run.properties.italic.unwrap_or(false),
    };
    let chain = chain_for_run(&run.properties);
    let chain_ref = chain.as_deref();

    let mut lines: Vec<Vec<Token>> = Vec::new();
    let mut current: Vec<Token> = Vec::new();
    let mut current_width = 0.0_f64;

    for ch in token.text.chars() {
        let s = ch.to_string();
        let char_width =
            measurer.measure_run_width(&s, font_size, style, &run.properties, chain_ref);

        let available_width = if lines.is_empty() {
            first_width
        } else {
            rest_width
        };
        let overflows = current_width + char_width > available_width && !current.is_empty();
        let language = east_asian_language(
            run.properties.lang.as_deref(),
            run.properties.alt_lang.as_deref(),
        );
        // A Korean run splits a word too wide for its column with no rule
        // held, and hangs nothing there either: measured in PowerPoint 16,
        // the mark that meets the column inside such a word opens the next
        // line.
        let korean = EastAsianBreaking::of_language(language) == EastAsianBreaking::Korean;
        if overflows && hanging && !korean && hangs(&s, language) {
            // Closing punctuation hangs past the column and ends the line.
            current.push(Token {
                text: s,
                run_index: token.run_index,
                width: char_width,
                breakable: false,
                force_break: false,
                no_break_before: false,
                atomic: false,
            });
            lines.push(std::mem::take(&mut current));
            current_width = 0.0;
            continue;
        }
        if overflows {
            // A token wider than the whole column still breaks under the
            // kinsoku rules: carry the characters bound to `ch` down with
            // it, keeping at least one character on the finished line.
            // Where no position on the line is allowed, the break stays
            // where the width put it, as `honour_kinsoku` keeps it.
            let mut carried: Vec<Token> = Vec::new();
            let mut opening = ch;
            loop {
                let before = current
                    .last()
                    .and_then(|t| t.text.chars().last())
                    .unwrap_or(opening);
                if !forbids_break_in_run(before, opening, kinsoku, language, true) {
                    break;
                }
                if current.len() <= 1 {
                    current.append(&mut carried);
                    break;
                }
                let moved = current.pop().expect("len > 1 implies a token");
                opening = moved.text.chars().next().unwrap_or(opening);
                carried.insert(0, moved);
            }
            lines.push(std::mem::take(&mut current));
            current = carried;
            current_width = current.iter().map(|t| t.width).sum();
        }

        current.push(Token {
            text: s,
            run_index: token.run_index,
            width: char_width,
            breakable: false,
            force_break: false,
            no_break_before: false,
            atomic: false,
        });
        current_width += char_width;
    }

    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// The segments of one finished line: its tokens merged by run, with the
/// whitespace a break left at the end of the line trimmed off.
///
/// A run that measures itself keeps a segment of its own whatever its
/// text holds. Its `mc:Fallback` may be empty and the equation still
/// draws, so neither the merge nor the trim may drop it, and it is never
/// merged into a neighbour's text.
pub(super) fn line_segments(
    tokens: &[Token],
    runs: &[slideglance_font::text_model::TextRun],
) -> Vec<LineSegment> {
    let mut segments: Vec<LineSegment> = Vec::new();
    // Whether each segment came from a run that measures itself, in the
    // order the segments are in.
    let mut atomic: Vec<bool> = Vec::new();
    let mut last_run_index: Option<usize> = None;

    for token in tokens {
        if token.text.is_empty() && !token.atomic {
            // force-break tokens carry no text - caller should never emit
            // them into segments, but guard anyway.
            continue;
        }
        let tab = is_tab(token);
        let merges = !token.atomic
            && !tab
            && last_run_index == Some(token.run_index)
            && !atomic.last().copied().unwrap_or(false)
            && segments
                .last()
                .is_some_and(|last| last.tab_advance.is_none());
        if merges && let Some(last) = segments.last_mut() {
            last.text.push_str(&token.text);
            continue;
        }
        segments.push(LineSegment {
            text: token.text.clone(),
            properties: runs[token.run_index].properties.clone(),
            source_run: token.run_index,
            tab_advance: tab.then_some(token.width),
        });
        atomic.push(token.atomic);
        last_run_index = Some(token.run_index);
    }

    trim_trailing_spaces(segments, &atomic)
}

pub(super) fn trim_trailing_spaces(
    mut segments: Vec<LineSegment>,
    atomic: &[bool],
) -> Vec<LineSegment> {
    while !segments.is_empty() {
        let idx = segments.len() - 1;
        if atomic.get(idx).copied().unwrap_or(false) {
            // The segment holds no text the trim is about: what it
            // stands for is drawn from its properties.
            break;
        }
        let last = &mut segments[idx];
        // Trim trailing whitespace per `\s+$` semantics - \s includes
        // ASCII space / tab / CR / LF and the wider Unicode whitespace
        // set. For our wrapping pipeline only ASCII space-class
        // characters can appear since we tokenize on those.
        let trimmed = last.text.trim_end();
        if trimmed.is_empty() {
            segments.pop();
            continue;
        }
        if trimmed.len() != last.text.len() {
            last.text.truncate(trimmed.len());
        }
        break;
    }
    segments
}

/// Flags every token a line may not open with: where a kinsoku rule
/// binds it to what precedes it, and where no break opportunity lies
/// before it at all ([`glued_at`]).
///
/// The pair a break would separate is the last character of the text
/// before the break and the first character after it. Whitespace is
/// transparent to the rules: a break at the space in `가 」` would still
/// open a line with `」`, so the space token carries the flag too.
/// A hard break is the author's own, so the rules stop at one. A run
/// that measures itself is not a character either: the text it carries
/// is a fallback nobody draws when the run draws, so no rule reads it.
/// The language the rules are read in is the one of the run that would
/// open the line, since it is the character opening the line that a
/// deck's own set is stated for.
pub(super) fn mark_no_break_before(
    tokens: &mut [Token],
    runs: &[slideglance_font::text_model::TextRun],
    rules: &Kinsoku,
    breaks: WordBreaks,
) {
    for i in 1..tokens.len() {
        if tokens[i].force_break || tokens[i].atomic {
            continue;
        }
        let Some(before) = preceding_char(tokens, i) else {
            continue;
        };
        let Some(after) = following_char(tokens, i) else {
            continue;
        };
        let language = run_language(runs, tokens[i].run_index);
        let spaced = spaced_at(tokens, i);
        let kinsoku = if spaced {
            forbids_spaced_break_in_run(before, after, rules, language, false)
        } else {
            forbids_break_in_run(before, after, rules, language, false)
        };
        tokens[i].no_break_before = kinsoku
            || (!spaced
                && !breaks.inside_latin_words
                && glued_at(tokens, runs, i, breaks.east_asian_words_whole));
    }
}

/// Whether the token at `index` touches the one before it with no break
/// opportunity between them, whatever the kinsoku rules say. Two cases,
/// both read off the two characters that touch:
///
/// - The token opens a hyphen (`-`, `‐`, `‒`, `–`). UAX #14 LB21 allows
///   no break before HY or BA, so `Ⅳ-1` and `가-1` keep the hyphen with
///   the character before it in a run of any language.
/// - The token opens a run and the two characters would be one word had
///   they been in one run ([`split_text_into_fragments_in`]). A run
///   boundary is a change of style, not a break opportunity: a word
///   whose middle is bold wraps as one word, and so does the `처리한다(Ⅴ-2`
///   a builder cuts into a Korean run, a numeral run with no language and
///   a Korean run again. The word is set whole, `Korean` style, when
///   either run sets its words whole.
///
/// A paragraph that breaks inside words (`latinLnBrk`) skips this; the
/// caller asks only where no whitespace lies between the two tokens.
pub(super) fn glued_at(
    tokens: &[Token],
    runs: &[slideglance_font::text_model::TextRun],
    index: usize,
    east_asian_words_whole: bool,
) -> bool {
    let (Some(previous), Some(this)) = (tokens.get(index.wrapping_sub(1)), tokens.get(index))
    else {
        return false;
    };
    if previous.atomic || previous.force_break {
        return false;
    }
    let (Some(before), Some(after)) = (previous.text.chars().last(), this.text.chars().next())
    else {
        return false;
    };
    if matches!(after, '-' | '\u{2010}' | '\u{2012}' | '\u{2013}') {
        return true;
    }
    if previous.run_index == this.run_index {
        return false;
    }
    let words_whole = east_asian_words_whole
        || [previous.run_index, this.run_index].into_iter().any(|run| {
            EastAsianBreaking::of_language(run_language(runs, run)) == EastAsianBreaking::Korean
        });
    split_text_into_fragments_in(&format!("{before}{after}"), words_whole).len() == 1
}

/// Whether whitespace separates the characters either side of the break
/// at `index`: the token before it or the token it opens is a space.
pub(super) fn spaced_at(tokens: &[Token], index: usize) -> bool {
    let is_space = |t: &Token| !t.atomic && !t.text.is_empty() && is_space_only(&t.text);
    tokens.get(index).is_some_and(is_space) || tokens[..index].last().is_some_and(is_space)
}

/// The East Asian language of the run at `index`, as the rules read it.
pub(super) fn run_language(
    runs: &[slideglance_font::text_model::TextRun],
    index: usize,
) -> Option<&str> {
    let properties = &runs.get(index)?.properties;
    east_asian_language(properties.lang.as_deref(), properties.alt_lang.as_deref())
}

/// Last character before the break at `index`, skipping whitespace and
/// stopping at a hard break.
pub(super) fn preceding_char(tokens: &[Token], index: usize) -> Option<char> {
    tokens[..index]
        .iter()
        .rev()
        .take_while(|t| !t.force_break)
        .find(|t| !t.atomic && !t.text.is_empty() && !is_space_only(&t.text))
        .and_then(|t| t.text.chars().last())
}

/// First character after the break at `index`, skipping whitespace and
/// stopping at a hard break.
pub(super) fn following_char(tokens: &[Token], index: usize) -> Option<char> {
    tokens[index..]
        .iter()
        .take_while(|t| !t.force_break)
        .find(|t| !t.atomic && !t.text.is_empty() && !is_space_only(&t.text))
        .and_then(|t| t.text.chars().next())
}

/// Number of tokens on a line that are not pure whitespace. A run that
/// measures itself counts whatever its text holds: what it puts on the
/// line is drawn from its properties.
pub(super) fn content_token_count(line: &[Token]) -> usize {
    line.iter()
        .filter(|t| t.atomic || !is_space_only(&t.text))
        .count()
}

/// Moves the break one position earlier until it stops violating a
/// kinsoku rule.
///
/// `line` holds the tokens that would stay on the finished line and
/// `next` the tokens that would open the following one. A forbidden
/// break pushes the offending token down together with its neighbour,
/// one token at a time. When the finished line would be left with
/// nothing, no break on it satisfies the rules, and the break goes back
/// to where the width put it: every position the loop passed through is
/// forbidden too, and the first one fills the line. Where the search
/// runs out is no better a place: for a spaced middle dot it is the
/// break that opens a line with the dot, which every documented set
/// forbids, where the width's break only ends a line with it, which one
/// set does. A wrapped line never opens with whitespace, so leading
/// space tokens are dropped afterwards, exactly as an unadjusted break
/// at a space token drops it.
///
/// `consume_space` says whether the break may swallow whitespace that
/// ends up opening the next line: a breakable token is the break point
/// itself, so whitespace there belongs to neither line, while an
/// unbreakable one is merely pushed down and keeps what precedes it.
pub(super) fn honour_kinsoku(line: &mut Vec<Token>, next: &mut Vec<Token>, consume_space: bool) {
    let mut moved_count = 0;
    while next.first().is_some_and(|t| t.no_break_before) {
        if content_token_count(line) <= 1 {
            line.extend(next.drain(..moved_count));
            break;
        }
        let moved = line.pop().expect("content_token_count > 1 implies a token");
        next.insert(0, moved);
        moved_count += 1;
    }
    if consume_space {
        while next
            .first()
            .is_some_and(|t| !t.atomic && is_space_only(&t.text))
        {
            next.remove(0);
        }
    }
}

/// The lines a character split made of one token: every chunk but the
/// last is a finished line, pushed to `lines`, and the last is the line
/// still being filled, answered with its width.
pub(super) fn keep_all_but_last(
    split: Vec<Vec<Token>>,
    lines: &mut Vec<WrappedLine>,
    runs: &[slideglance_font::text_model::TextRun],
) -> (Vec<Token>, f64) {
    let last_idx = split.len().saturating_sub(1);
    let mut current = Vec::new();
    for (j, chunk) in split.into_iter().enumerate() {
        if j < last_idx {
            let segments = line_segments(&chunk, runs);
            if !segments.is_empty() {
                lines.push(WrappedLine { segments });
            }
        } else {
            current = chunk;
        }
    }
    let width = current.iter().map(|t| t.width).sum();
    (current, width)
}

// Algorithm needs all of these - splitting the parameters further
// hurts readability without shrinking the function's real state.
