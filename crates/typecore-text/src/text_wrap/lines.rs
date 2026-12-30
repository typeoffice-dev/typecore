//! Tokens laid into lines, and the paragraph's end.

use super::*;

/// What lays a paragraph's tokens into lines: the paragraph's runs and every figure of the
/// column and the paragraph the lines are filled by.
pub(super) struct Filler<'a> {
    pub(super) runs: &'a [typecore_font::text_model::TextRun],
    pub(super) available_width: f64,
    pub(super) first_line_width: f64,
    pub(super) kinsoku: &'a Kinsoku,
    pub(super) hanging: bool,
    pub(super) ruler: &'a TabRuler,
    /// Where the first line starts and where every line after it does.
    pub(super) starts: (f64, f64),
    pub(super) default_font_size: f64,
    pub(super) font_scale: f64,
    pub(super) measurer: &'a dyn TextMeasurer,
    pub(super) chain_for_run: &'a dyn Fn(&RunProperties) -> Option<String>,
    pub(super) prefix_width: &'a dyn Fn(&Token, &str) -> f64,
}

/// Where the filling of a paragraph's lines stands between two tokens: everything the lines
/// after it are decided by besides the tokens still to come.
#[derive(Clone, Debug, Default)]
pub(super) struct FillState {
    /// The index of the next token to take.
    pub(super) next: usize,
    /// A token taken back, to be taken again before `next`.
    pub(super) pushed: Option<Token>,
    pub(super) current_line: Vec<Token>,
    pub(super) current_width: f64,
    /// Whether the line being filled was opened by a wrap, rather than by
    /// the paragraph's start or the author's own break. Whitespace at a
    /// wrap belongs to the line it ends, so such a line never opens with
    /// it, whichever branch below decided the break: a mark that hangs
    /// ends its line before the space after it is read.
    pub(super) opened_by_wrap: bool,
}

impl PartialEq for FillState {
    fn eq(&self, other: &Self) -> bool {
        self.next == other.next
            && self.pushed == other.pushed
            && self.current_line == other.current_line
            && self.current_width.to_bits() == other.current_width.to_bits()
            && self.opened_by_wrap == other.opened_by_wrap
    }
}

/// What a watch over the filling answers each time a line has been finished.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Fill {
    Go,
    /// The lines from here on are known: the filling stops.
    Stop,
}

impl Filler<'_> {
    /// `tokens` laid into lines from `state`, after `lines`; `watch` is shown the state each
    /// time the lines have grown, before the next token is taken, and may stop the filling.
    /// The lines and whether the watch stopped it; a filling that ran to its end has its
    /// paragraph's end closed ([`ParagraphEnd`]).
    pub(super) fn fill(
        &self,
        tokens: &[Token],
        mut state: FillState,
        mut lines: Vec<WrappedLine>,
        watch: &mut dyn FnMut(&FillState, usize) -> Fill,
    ) -> (Vec<WrappedLine>, bool) {
        let Self {
            runs,
            available_width,
            first_line_width,
            kinsoku,
            hanging,
            ruler,
            starts: (first_start, rest_start),
            default_font_size,
            font_scale,
            measurer,
            chain_for_run,
            prefix_width,
        } = *self;
        if tokens.is_empty() {
            return (vec![WrappedLine::default()], false);
        }

        let tolerance = FIT_EPSILON_PX;
        // A paragraph whose last token is a forced break ends on an empty
        // line: measured in PowerPoint for Mac 16.113, `<a:r/><a:br/>`,
        // `<a:r>x</a:r><a:br/>` and a lone `<a:br/>` each took two lines
        // between the paragraphs around them, as `x<a:br/>y` does.
        let ends_on_break = tokens.last().is_some_and(|t| t.force_break);
        let mut shown = lines.len();

        loop {
            if lines.len() != shown {
                shown = lines.len();
                if watch(&state, shown) == Fill::Stop {
                    return (lines, true);
                }
            }
            let mut token = match state.pushed.take() {
                Some(token) => token,
                None => match tokens.get(state.next) {
                    Some(token) => {
                        state.next += 1;
                        token.clone()
                    }
                    None => break,
                },
            };
            if state.opened_by_wrap && state.current_line.is_empty() && is_break_space(&token) {
                continue;
            }
            // The first line may start further right than the rest - after a
            // bullet that overran its hanging indent - and has that much less
            // room; every line after it wraps to the full width.
            let (line_width, line_start) = if lines.is_empty() {
                (first_line_width, first_start)
            } else {
                (available_width, rest_start)
            };
            if is_tab(&token) {
                token.width = ruler.provisional_advance(line_start + state.current_width);
            }
            let fits = state.current_width + token.width <= line_width + tolerance;
            // Closing punctuation that does not fit hangs past the column and
            // ends the line, rather than taking the character before it down
            // to the next one; a forced break ends the line where it stands.
            // The mark may end a longer token (`이다.` in a Korean run, `word.`
            // beside a Japanese one): the token hangs when all of it but the
            // mark fits.
            let hangs_here = hanging
                && !fits
                && hangs_at_end(
                    &token,
                    line_width + tolerance - state.current_width,
                    !state.current_line.is_empty(),
                    run_language(runs, token.run_index),
                    prefix_width,
                );
            if token.force_break || hangs_here {
                state.opened_by_wrap = !token.force_break;
                let broken = token.force_break;
                if hangs_here {
                    state.current_line.push(token);
                }
                let segments = finish_line(
                    &mut state.current_line,
                    runs,
                    line_start,
                    ruler,
                    prefix_width,
                );
                lines.push(WrappedLine { segments, broken });
                state.current_line.clear();
                state.current_width = 0.0;
            } else if fits {
                state.current_width += token.width;
                state.current_line.push(token);
            } else if state.current_line.is_empty() {
                // Empty line + 1 token won't fit. A run that measures
                // itself is drawn as one unit, so it takes the line on its
                // own and overhangs the column rather than breaking; every
                // other token force-char-splits, and whitespace is skipped.
                if token.atomic {
                    state.current_width = token.width;
                    state.current_line.push(token);
                    continue;
                }
                if is_space_only(&token.text) {
                    continue;
                }
                // Only the first chunk can land on the first line; the chunks
                // after it are lines of the column's full width.
                let split = split_token_by_chars(
                    &token,
                    runs,
                    (line_width, available_width),
                    kinsoku,
                    hanging,
                    default_font_size,
                    font_scale,
                    measurer,
                    chain_for_run,
                );
                state.opened_by_wrap |= split.len() > 1;
                (state.current_line, state.current_width) =
                    keep_all_but_last(split, &mut lines, runs);
            } else {
                // The token does not fit. Break before it - or at it when it
                // is a space, which `honour_kinsoku` then drops - after
                // moving the break earlier wherever a kinsoku rule forbids
                // it at this position.
                let consume_space = token.breakable;
                let mut next = vec![token];
                honour_kinsoku(&mut state.current_line, &mut next, consume_space);
                state.opened_by_wrap = true;
                let segments = finish_line(
                    &mut state.current_line,
                    runs,
                    line_start,
                    ruler,
                    prefix_width,
                );
                if !segments.is_empty() {
                    lines.push(WrappedLine::of(segments));
                }
                // A word wider than the whole column opens the next line and
                // is broken by character there, as it is when it opens a
                // paragraph: taken back to the queue, it meets an empty line.
                if let [only] = next.as_slice()
                    && !only.atomic
                    && !is_space_only(&only.text)
                    && only.width > available_width + tolerance
                {
                    state.current_line.clear();
                    state.current_width = 0.0;
                    state.pushed = Some(next.remove(0));
                    continue;
                }
                state.current_width = next.iter().map(|t| t.width).sum();
                state.current_line = next;
            }
        }

        let line_start = [rest_start, first_start][usize::from(lines.is_empty())];
        let last = ParagraphEnd {
            ends_on_break,
            line_start,
        };
        (
            last.close(lines, state.current_line, runs, ruler, prefix_width),
            false,
        )
    }
}

/// How the paragraph's last line closes: whether the author's own break
/// ended it, and where a line still being filled starts.
pub(super) struct ParagraphEnd {
    pub(super) ends_on_break: bool,
    pub(super) line_start: f64,
}

impl ParagraphEnd {
    /// `lines` with the line still being filled finished after them, and
    /// the empty line a closing forced break leaves; one empty line where
    /// nothing was set.
    pub(super) fn close(
        &self,
        mut lines: Vec<WrappedLine>,
        mut current_line: Vec<Token>,
        runs: &[typecore_font::text_model::TextRun],
        ruler: &TabRuler,
        prefix_width: &dyn Fn(&Token, &str) -> f64,
    ) -> Vec<WrappedLine> {
        if !current_line.is_empty() {
            let segments = finish_line(
                &mut current_line,
                runs,
                self.line_start,
                ruler,
                prefix_width,
            );
            if !segments.is_empty() {
                lines.push(WrappedLine::of(segments));
            }
        }
        if self.ends_on_break && current_line.is_empty() {
            lines.push(WrappedLine::default());
        }
        if lines.is_empty() {
            vec![WrappedLine::default()]
        } else {
            lines
        }
    }
}

/// Whether `token` is whitespace a wrap breaks at: a space or a tab, not
/// a forced break and not a run that measures itself.
pub(super) fn is_break_space(token: &Token) -> bool {
    !token.atomic && !token.force_break && is_space_only(&token.text)
}
