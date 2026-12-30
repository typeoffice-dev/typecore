//! Tokens laid into lines: where each line of a paragraph ends.
//!
//! A line takes the tokens one after another while they fit. The first that does not ends it:
//!
//! 1. Spaces stand past the line's end ([`hangs_past_line`]), where a line may open with what
//!    follows them.
//! 2. So does a mark that hangs in its run's language ([`EastAsianBreaking::hangs`]), on its own
//!    or at the end of a word that fits without it.
//! 3. Else the line ends at the last place at or before the token where it may
//!    ([`Token::no_break_before`]), and what stood behind that place opens the next one. Where
//!    that place is behind a soft hyphen, its hyphen has to fit.
//! 4. A line with no such place breaks where its width runs out, at the letter: no rule of the
//!    marks is read there and none of them hangs. A word longer than its line is one, for it
//!    starts a line of its own by the rule before this one; so is a tab with the text behind it,
//!    and a row of marks none of which may open a line.
//!
//! The spaces behind the place a line ends at and a line break right behind them are that line's
//! own: the next one opens with neither.
//!
//! Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/line-breaks` and
//! `line-ends`). In 72 pt `日日日日日。」日日` is `日日日日|日。」日日` in Japanese and Chinese, for no
//! line opens with the `」` behind the mark that would hang; `日日日日日。` and a break are one
//! line. In 100 pt `日日「Donaudampfschifffahrtselektrizität」日日` is
//! `日日|「Donaudampf|schifffahrtselekt|rizität」日日`, and spaces longer than the line leave the
//! first line of their paragraph empty.

use super::*;

/// How many letters of a word longer than its line are measured at once: more than most lines
/// hold, so a line reads its own letters and not the whole word.
const LETTERS_AT_ONCE: usize = 64;

/// The width of a part of a token, measured as the token was.
pub(super) type PartWidth<'a> = dyn Fn(&Token, &str) -> f64 + 'a;

/// How far each character of a part of a token moves the pen ([`char_steps`]).
pub(super) type PartSteps<'a> = dyn Fn(&Token, &str) -> Vec<f64> + 'a;

/// What lays a paragraph's tokens into lines: the paragraph's runs and every figure of the
/// column and the paragraph the lines are filled by.
pub(super) struct Filler<'a> {
    pub(super) runs: &'a [TextRun],
    pub(super) available_width: f64,
    pub(super) first_line_width: f64,
    pub(super) hanging: bool,
    pub(super) ruler: &'a TabRuler,
    /// Where the first line starts and where every line after it does.
    pub(super) starts: (f64, f64),
    pub(super) part_width: &'a PartWidth<'a>,
    pub(super) part_steps: &'a PartSteps<'a>,
}

/// Where the filling of a paragraph's lines stands between two lines: everything the lines
/// after it are decided by besides the tokens still to come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct FillState {
    /// The index of the token the next line opens with.
    pub(super) next: usize,
    /// How much of that token, in bytes, stands on the lines before, the last of which broke
    /// inside it.
    pub(super) cut: usize,
    /// How many tokens at the paragraph's start the lines before were decided by, one more than
    /// there are where its end decided them.
    pub(super) read: usize,
}

/// What a watch over the filling answers each time a line has been finished.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Fill {
    Go,
    /// The lines from here on are known: the filling stops.
    Stop,
}

/// What a line holds of a token: the whole of it, or the part before or behind the place a line
/// broke at inside it.
#[derive(Clone, Copy)]
pub(super) struct Piece<'t> {
    pub(super) token: &'t Token,
    pub(super) text: &'t str,
    /// Its width in px, for a tab the advance to its stop.
    pub(super) width: f64,
}

/// A line being filled: a piece for each token from the one it opened with.
struct OpenLine<'t> {
    pieces: Vec<Piece<'t>>,
    /// How far the pieces reach, a tab whose stop takes what follows it counted for nothing until
    /// the next tab ends that text ([`TabRuler::provisional_advance`]).
    width: f64,
    /// Whether the line ends in a hyphen, broken at a soft one.
    hyphenated: bool,
    /// The room it has, px, and where it starts.
    room: f64,
    start: f64,
}

/// Where a line ends.
enum End {
    /// Before the token at an index.
    Before(usize),
    /// Inside the token at an index, behind so many bytes of it.
    Inside(usize, usize),
}

impl<'t> OpenLine<'t> {
    fn push(&mut self, token: &'t Token, text: &'t str, width: f64) {
        self.pieces.push(Piece { token, text, width });
        self.width += width;
    }

    /// How much of its room is left, px.
    fn left(&self) -> f64 {
        self.room + FIT_EPSILON_PX - self.width
    }
}

impl Filler<'_> {
    /// `tokens` laid into lines from `state`, after `lines`; `watch` is shown the state each
    /// time a line has been finished and may stop the filling. The lines and whether the watch
    /// stopped it.
    ///
    /// A paragraph whose last token is a forced break ends on an empty line: measured in
    /// PowerPoint for Mac 16.113, `<a:r/><a:br/>`, `<a:r>x</a:r><a:br/>` and a lone `<a:br/>`
    /// each took two lines between the paragraphs around them, as `x<a:br/>y` does.
    pub(super) fn fill(
        &self,
        tokens: &[Token],
        mut state: FillState,
        mut lines: Vec<WrappedLine>,
        watch: &mut dyn FnMut(FillState, usize) -> Fill,
    ) -> (Vec<WrappedLine>, bool) {
        while state.next < tokens.len() {
            let (line, after) = self.next_line(tokens, state, lines.is_empty());
            state = after;
            lines.push(line);
            if watch(state, lines.len()) == Fill::Stop {
                return (lines, true);
            }
        }
        if lines.is_empty() || tokens.last().is_some_and(|t| t.force_break) {
            lines.push(WrappedLine::default());
        }
        (lines, false)
    }

    /// The line that opens at `state`, the `first` of its paragraph or a later one, and where
    /// the filling stands behind it.
    fn next_line(
        &self,
        tokens: &[Token],
        state: FillState,
        first: bool,
    ) -> (WrappedLine, FillState) {
        // The first line may start further right than the rest, after a bullet that overran its
        // hanging indent, and has that much less room.
        let (room, start) = if first {
            (self.first_line_width, self.starts.0)
        } else {
            (self.available_width, self.starts.1)
        };
        let mut line = OpenLine {
            pieces: Vec::new(),
            width: 0.0,
            hyphenated: false,
            room,
            start,
        };
        let (end, looked_at) = self.filled(tokens, state, &mut line);
        let ((next, broken), cut) = match end {
            End::Before(at) => (behind_the_spaces(tokens, at), 0),
            End::Inside(at, cut) => ((at, false), cut),
        };
        let after = FillState {
            next,
            cut,
            // Whether a break or a space stands at `next` was read, unless a break ended there.
            read: state
                .read
                .max(looked_at + 1)
                .max(next + usize::from(!broken)),
        };
        settle_tabs(
            &mut line.pieces,
            self.runs,
            (start, start + room),
            false,
            self.ruler,
            self.part_width,
        );
        let line = WrappedLine {
            segments: line_segments(&line.pieces, self.runs, line.hyphenated),
            broken,
        };
        (line, after)
    }

    /// Fills `line` from `state` on. Where it ends, and the index of the last token that was
    /// looked at: the one that did not fit, or the one behind it where that one says whether a
    /// mark hangs.
    fn filled<'t>(
        &self,
        tokens: &'t [Token],
        state: FillState,
        line: &mut OpenLine<'t>,
    ) -> (End, usize) {
        let opening = state.next;
        let mut at = opening;
        if state.cut > 0
            && let Some(token) = tokens.get(at)
        {
            // The rest of a word that a line broke inside, which may go on for many lines.
            let rest = &token.text[state.cut..];
            let (fits, width) = self.fitting(token, rest, line.left(), true);
            let would_hang = fits < rest.len()
                && self.hanging
                && hangs(&rest[fits..], run_language(self.runs, token.run_index));
            let hangs = would_hang && may_open(tokens, at + 1);
            if fits < rest.len() && !hangs {
                line.push(token, &rest[..fits], width);
                return (
                    End::Inside(at, state.cut + fits),
                    at + usize::from(would_hang),
                );
            }
            line.push(token, rest, width);
            at += 1;
            if hangs {
                return (End::Before(at), at);
            }
        }
        loop {
            let Some(token) = tokens.get(at).filter(|t| !t.force_break) else {
                return (End::Before(at), at);
            };
            let width = if is_tab(token) {
                let behind = settle_tabs(
                    &mut line.pieces,
                    self.runs,
                    (line.start, line.start + line.room),
                    true,
                    self.ruler,
                    self.part_width,
                );
                line.width = behind - line.start;
                self.ruler.provisional_advance(behind)
            } else {
                token.width
            };
            if width <= line.left() {
                line.push(token, &token.text, width);
                at += 1;
                continue;
            }
            if is_space(token) && !token.no_break_before {
                return (End::Before(at), at);
            }
            let would_hang = self.hanging
                && hangs_at_end(
                    token,
                    line.left(),
                    !line.pieces.is_empty(),
                    run_language(self.runs, token.run_index),
                    self.part_width,
                );
            if would_hang && may_open(tokens, at + 1) {
                line.push(token, &token.text, width);
                return (End::Before(at + 1), at + 1);
            }
            let looked_at = at + usize::from(would_hang);
            if let Some((kept, hyphen)) = self.last_place(&tokens[opening..], line) {
                line.pieces.truncate(kept);
                if let (Some(hyphen), Some(last)) = (hyphen, line.pieces.last_mut()) {
                    last.width += hyphen;
                    line.hyphenated = true;
                }
                return (End::Before(opening + kept), looked_at);
            }
            if is_space(token) {
                return (End::Before(at), looked_at);
            }
            let alone = line.pieces.is_empty();
            if token.atomic || is_tab(token) {
                // An equation is drawn as one unit and a tab goes to its stop: on a line of its
                // own each reaches past the column rather than breaking.
                if !alone {
                    return (End::Before(at), looked_at);
                }
                line.push(token, &token.text, width);
                at += 1;
                continue;
            }
            let (fits, width) = self.fitting(token, &token.text, line.left(), alone);
            if fits == 0 {
                return (End::Before(at), looked_at);
            }
            line.push(token, &token.text[..fits], width);
            if fits < token.text.len() {
                return (End::Inside(at, fits), looked_at);
            }
            at += 1;
        }
    }

    /// The last place on `line` where it may end, before the token that does not fit or before one
    /// of its own, `tokens` being those it holds and that one: how many of its pieces stay, and
    /// the width of the hyphen drawn there behind a soft one, which has to fit too.
    fn last_place(&self, tokens: &[Token], line: &OpenLine<'_>) -> Option<(usize, Option<f64>)> {
        let mut behind = 0.0;
        for kept in (1..=line.pieces.len()).rev() {
            let last = &line.pieces[kept - 1];
            if !tokens[kept].no_break_before && !opens_a_word(&line.pieces[..kept]) {
                let hyphen = (!last.token.atomic && last.text.ends_with(SOFT_HYPHEN))
                    .then(|| (self.part_width)(last.token, &with_a_hyphen(last.text)) - last.width);
                if hyphen.is_none_or(|width| width <= line.left() + behind) {
                    return Some((kept, hyphen));
                }
            }
            behind += last.width;
        }
        None
    }

    /// How much of `rest`, the end of `token` or all of it, `room` holds broken at the letter: its
    /// length in bytes and its width in px, a letter at least where the line holds nothing else
    /// (`alone`). It is measured as the line draws it, its letters kerned with one another.
    fn fitting(&self, token: &Token, rest: &str, room: f64, alone: bool) -> (usize, f64) {
        let part = |bytes: usize| (self.part_width)(token, &rest[..bytes]);
        // Where each letter looked at ends, and how many of them the room holds.
        let mut ends: Vec<usize> = Vec::new();
        let mut letters = rest.grapheme_indices(true).map(|(at, g)| at + g.len());
        let mut held = loop {
            let more = ends.len().max(LETTERS_AT_ONCE);
            let before = ends.len();
            ends.extend(letters.by_ref().take(more));
            let Some(&end) = ends.last() else {
                return (0, 0.0);
            };
            let text = &rest[..end];
            let units: Vec<&str> = text.graphemes(true).collect();
            let steps = unit_steps(
                text,
                &units,
                &|unit| (self.part_width)(token, unit),
                |text| (self.part_steps)(token, text),
            );
            let mut pen = 0.0;
            let held = steps
                .iter()
                .take_while(|(_, step)| {
                    pen += step;
                    pen <= room
                })
                .count();
            if held + 1 < ends.len() || ends.len() < before + more {
                break held;
            }
        };
        // A letter's step holds its kerning with the next one, which may open the next line: the
        // part's own width says whether it fits.
        let width_of = |held: usize| held.checked_sub(1).map_or(0.0, |last| part(ends[last]));
        let mut width = width_of(held);
        while held > 0 && width > room {
            held -= 1;
            width = width_of(held);
        }
        while held < ends.len() {
            let wider = width_of(held + 1);
            if wider > room {
                break;
            }
            held += 1;
            width = wider;
        }
        if held == 0 && alone {
            held = 1;
            width = width_of(held);
        }
        (held.checked_sub(1).map_or(0, |last| ends[last]), width)
    }
}

/// Whether `pieces`, the start of a line, end in a soft hyphen with no letter of its word before it
/// but a space or a tab: such a word stays whole, and the line ends at the space.
///
/// Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/line-breaks`, `line-foots`):
/// `nn`, a space, a soft hyphen and `nnn` in a column that holds `nn -` broke at the space and drew
/// no hyphen; in one that does not hold `nnn` the hyphen stood on a line of its own.
fn opens_a_word(pieces: &[Piece<'_>]) -> bool {
    let is_soft_hyphen = |piece: &&Piece<'_>| piece.text.chars().eq([SOFT_HYPHEN]);
    let word = pieces.iter().rev().take_while(is_soft_hyphen).count();
    word > 0
        && pieces[..pieces.len() - word]
            .last()
            .is_some_and(|piece| is_space(piece.token) || is_tab(piece.token))
}

/// Whether a line may open with the token at `at`, or the paragraph or the line ends there.
fn may_open(tokens: &[Token], at: usize) -> bool {
    tokens.get(at).is_none_or(|token| !token.no_break_before)
}

/// The index of the token the line after one that ends at `at` opens with: past the spaces there
/// and past a line break right behind them, which then is what ends the line.
fn behind_the_spaces(tokens: &[Token], at: usize) -> (usize, bool) {
    let spaces = tokens[at..].iter().take_while(|t| is_space(t)).count();
    let next = at + spaces;
    let broken = tokens.get(next).is_some_and(|t| t.force_break);
    (next + usize::from(broken), broken)
}
