//! A paragraph's lines laid out again after an edit from the first line the edit can change,
//! up to the line where its breaks meet the lines laid out before.
//!
//! The lines are filled greedily, token by token ([`Filler::fill`]), so the lines after a
//! point are decided by the tokens still to come and by where the filling stands at that point
//! ([`FillState`]). An edit changes the tokens between an unchanged start and an unchanged end
//! of the paragraph:
//!
//! - the lines finished before the filling took its first changed token are the lines laid
//!   out before, and the filling starts again from where it stood when the last of them was
//!   finished;
//! - once the filling has taken every changed token and stands, at the end of a line, where
//!   the earlier filling stood at the end of one of its lines (the same state over the same
//!   tokens still to come), every line after it is the earlier filling's.
//!
//! The lines are the lines a filling of the whole paragraph makes: the tokens are made and
//! marked from the whole paragraph each time (their widths come from the memo's answers), and
//! both points are found by comparing tokens and states to the bit.

use std::cell::Cell;
use std::mem::size_of;
use std::ptr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use slideglance_font::DrawingFonts;
use slideglance_font::text_model::{Paragraph, ParagraphProperties, RunProperties};
use slideglance_units::lru::BytesLru;

use super::{
    Fill, FillState, Filler, FragmentPieces, LineSegment, PieceSetting, TabRuler, TextMeasurer,
    Token, WrapColumn, WrappedLine, filler, paragraph_tokens, prefix_measure,
};

/// How many paragraphs' lines a memo keeps, the least recently laid out let go first.
pub const WRAP_ENTRIES: usize = 64;

/// The bytes of paragraphs' lines a memo keeps.
pub const WRAP_BYTES: usize = 8 << 20;

/// The work of the wraps made through a [`WrapMemo`], counted since it was made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WrapWork {
    /// Paragraphs wrapped.
    pub wraps: u64,
    /// Tokens made: every token of each paragraph wrapped.
    pub tokens: u64,
    /// Lines filled token by token.
    pub lines_laid: u64,
    /// Lines taken from an earlier wrap of the paragraph.
    pub lines_reused: u64,
    /// Wraps that started after the first line, from lines laid out before.
    pub resumed: u64,
    /// Wraps that stopped where their breaks met the lines laid out before.
    pub converged: u64,
}

/// The lines of the paragraphs wrapped through one memo, kept for the next wrap of each.
///
/// Held: at most [`WRAP_ENTRIES`] paragraphs and [`WRAP_BYTES`], the least recently wrapped
/// let go first. A paragraph wrapped again replaces its own entry, so an edit holds one
/// entry per paragraph and column it is laid out in.
#[derive(Default)]
pub struct WrapMemo {
    entries: Mutex<Entries>,
    pieces: Mutex<PieceMemo>,
    wraps: AtomicU64,
    tokens: AtomicU64,
    lines_laid: AtomicU64,
    lines_reused: AtomicU64,
    resumed: AtomicU64,
    converged: AtomicU64,
}

#[derive(Default)]
struct Entries {
    list: Vec<Entry>,
    clock: u64,
    bytes: usize,
}

/// One paragraph as it was last wrapped.
struct Entry {
    key: Key,
    runs: Vec<RunProperties>,
    tokens: Vec<Token>,
    /// Where the filling stood each time a line had been finished: how many lines there
    /// were, and the state.
    marks: Vec<(usize, FillState)>,
    lines: Vec<WrappedLine>,
    used: u64,
    bytes: usize,
}

/// Everything a wrap is decided by besides the paragraph's runs.
#[derive(Clone, PartialEq)]
struct Key {
    context: u32,
    column: WrapColumn,
    sizes: (u64, u64),
    properties: ParagraphProperties,
}

impl WrapMemo {
    /// The work counted so far.
    #[must_use]
    pub fn work(&self) -> WrapWork {
        let read = |c: &AtomicU64| c.load(Ordering::Relaxed);
        WrapWork {
            wraps: read(&self.wraps),
            tokens: read(&self.tokens),
            lines_laid: read(&self.lines_laid),
            lines_reused: read(&self.lines_reused),
            resumed: read(&self.resumed),
            converged: read(&self.converged),
        }
    }

    /// The bytes of lines and of fragments' pieces held.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.lock().bytes
            + self
                .pieces
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .map
                .bytes()
    }

    /// The bytes of paragraphs' lines held, the fragments' pieces left out.
    #[must_use]
    pub fn line_bytes(&self) -> usize {
        self.lock().bytes
    }

    /// How many paragraphs' lines are held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.lock().list.len()
    }

    /// Whether no paragraph's lines are held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Lets go of every paragraph's lines.
    pub fn clear(&self) {
        let mut entries = self.lock();
        entries.list.clear();
        entries.bytes = 0;
        drop(entries);
        self.pieces
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    fn lock(&self) -> MutexGuard<'_, Entries> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `paragraph` wrapped in `column` as [`super::wrap_paragraph_with_first_line`] wraps it
    /// with the runs' own names, from the lines of its last wrap where they still hold.
    pub(super) fn wrap(
        &self,
        paragraph: &Paragraph,
        column: &WrapColumn,
        (default_font_size, font_scale): (f64, f64),
        measurer: &dyn TextMeasurer,
        context: u32,
    ) -> Vec<WrappedLine> {
        let no_chain = |_: &RunProperties| -> Option<String> { None };
        let pieces = Pieces {
            memo: self,
            context,
            last: Cell::new(None),
        };
        let Some(tokens) = paragraph_tokens(
            paragraph,
            column,
            default_font_size,
            font_scale,
            (measurer, &no_chain),
            Some(&pieces),
        ) else {
            return vec![WrappedLine::default()];
        };
        self.wraps.fetch_add(1, Ordering::Relaxed);
        self.tokens
            .fetch_add(tokens.len() as u64, Ordering::Relaxed);
        let key = Key {
            context,
            column: column.clone(),
            sizes: (default_font_size.to_bits(), font_scale.to_bits()),
            properties: paragraph.properties.clone(),
        };
        let runs: Vec<RunProperties> = paragraph
            .runs
            .iter()
            .map(|r| r.properties.clone())
            .collect();
        let prefix_width = prefix_measure(
            paragraph,
            default_font_size,
            font_scale,
            measurer,
            &no_chain,
        );
        let ruler = TabRuler::new(&paragraph.properties);
        let filler = filler(
            paragraph,
            column,
            (default_font_size, font_scale),
            (measurer, &no_chain),
            &ruler,
            &prefix_width,
        );
        // The entry this paragraph was last wrapped as, taken out while the lines are laid.
        let earlier = {
            let mut entries = self.lock();
            best_match(&entries.list, &key, &runs, &tokens).map(|at| {
                let entry = entries.list.swap_remove(at);
                entries.bytes -= entry.bytes;
                entry
            })
        };
        let (lines, marks) = match earlier {
            Some(earlier) => self.relay(&filler, &tokens, &runs, &earlier),
            None => {
                let mut marks = Vec::new();
                let (lines, _) = filler.fill(
                    &tokens,
                    FillState::default(),
                    Vec::new(),
                    &mut |state, count| {
                        marks.push((count, state.clone()));
                        Fill::Go
                    },
                );
                self.lines_laid
                    .fetch_add(lines.len() as u64, Ordering::Relaxed);
                (lines, marks)
            }
        };
        let mut entry = Entry {
            key,
            runs,
            tokens,
            marks,
            lines: lines.clone(),
            used: 0,
            bytes: 0,
        };
        entry.bytes = entry_bytes(&entry);
        let mut entries = self.lock();
        entries.clock += 1;
        entry.used = entries.clock;
        if entry.bytes <= WRAP_BYTES {
            entries.bytes += entry.bytes;
            entries.list.push(entry);
        }
        while entries.list.len() > WRAP_ENTRIES || entries.bytes > WRAP_BYTES {
            let Some(oldest) = entries
                .list
                .iter()
                .enumerate()
                .min_by_key(|(_, e)| e.used)
                .map(|(at, _)| at)
            else {
                break;
            };
            let gone = entries.list.swap_remove(oldest);
            entries.bytes -= gone.bytes;
        }
        lines
    }

    /// The lines of `tokens` laid out from the lines of `earlier`, a wrap of the same
    /// paragraph before an edit, with where the filling stood at the end of each line.
    fn relay(
        &self,
        filler: &Filler<'_>,
        tokens: &[Token],
        runs: &[RunProperties],
        earlier: &Entry,
    ) -> (Vec<WrappedLine>, Vec<(usize, FillState)>) {
        let shift = Shift::between(runs, &earlier.runs);
        let same = Same {
            runs,
            earlier: &earlier.runs,
        };
        let head = same.head(tokens, &earlier.tokens);
        let tail = same.tail(tokens, &earlier.tokens, head, shift);
        let ends_alike = tokens.last().is_some_and(|t| t.force_break)
            == earlier.tokens.last().is_some_and(|t| t.force_break);
        // The last line end the filling reached before it took a changed token.
        let from = earlier
            .marks
            .iter()
            .rposition(|(_, state)| state.next <= head);
        let (mut marks, start_lines, state) = match from {
            Some(at) => {
                let (count, state) = &earlier.marks[at];
                (
                    earlier.marks[..=at].to_vec(),
                    earlier.lines[..*count].to_vec(),
                    state.clone(),
                )
            }
            None => (Vec::new(), Vec::new(), FillState::default()),
        };
        if from.is_some() {
            self.resumed.fetch_add(1, Ordering::Relaxed);
        }
        let start = start_lines.len();
        let (n, m) = (tokens.len(), earlier.tokens.len());
        let mut met: Option<(usize, usize)> = None;
        let (mut lines, stopped) = filler.fill(tokens, state, start_lines, &mut |state, count| {
            marks.push((count, state.clone()));
            if !ends_alike || state.next + tail < n {
                return Fill::Go;
            }
            // The state's place in the earlier tokens: the same count of tokens to come.
            let Some(next) = (state.next + m).checked_sub(n) else {
                return Fill::Go;
            };
            let found = earlier
                .marks
                .iter()
                .position(|(_, held)| held.next == next && same.state(state, held, shift));
            match found {
                Some(at) => {
                    met = Some((at, count));
                    Fill::Stop
                }
                None => Fill::Go,
            }
        });
        self.lines_laid
            .fetch_add((lines.len() - start) as u64, Ordering::Relaxed);
        if let (true, Some((at, count))) = (stopped, met) {
            self.converged.fetch_add(1, Ordering::Relaxed);
            let (held_count, _) = earlier.marks[at];
            let reused = &earlier.lines[held_count..];
            self.lines_reused
                .fetch_add((start + reused.len()) as u64, Ordering::Relaxed);
            lines.extend(reused.iter().map(|line| shift.line(line)));
            for (held, state) in &earlier.marks[at + 1..] {
                marks.push((held - held_count + count, shift.state(state, n, m)));
            }
        } else {
            self.lines_reused.fetch_add(start as u64, Ordering::Relaxed);
        }
        (lines, marks)
    }
}

/// The pieces of the fragments of runs measured through one memo
/// ([`super::tokens::FragmentPieces`]), under the run properties they were measured with.
struct PieceMemo {
    /// The properties the pieces were measured with, each once; past [`PIECE_PROPERTIES`]
    /// of them the memo starts again.
    props: Vec<RunProperties>,
    map: BytesLru<PieceKey, HeldPieces>,
}

/// A fragment's pieces, with what measuring them recorded in the drawing under way, which a
/// drawing reading them records again.
struct HeldPieces {
    pieces: Vec<(String, f64)>,
    fonts: Option<Arc<DrawingFonts>>,
}

/// A fragment's key: the measurer's context, the size, the run's properties (by their place
/// in [`PieceMemo::props`]), whether it is cut by grapheme, and its text.
type PieceKey = (u32, u64, usize, bool, String);

/// How many run properties a [`PieceMemo`] tells apart before it starts again.
const PIECE_PROPERTIES: usize = 256;

/// The bytes of fragments' pieces a memo keeps.
pub const PIECE_BYTES: usize = 4 << 20;

impl Default for PieceMemo {
    fn default() -> Self {
        Self {
            props: Vec::new(),
            map: BytesLru::new(PIECE_BYTES),
        }
    }
}

impl PieceMemo {
    fn clear(&mut self) {
        self.props.clear();
        self.map.clear();
    }

    /// The place of `props` among the properties held, held now if they were not.
    fn place(&mut self, props: &RunProperties) -> usize {
        if let Some(at) = self.props.iter().position(|p| p == props) {
            return at;
        }
        if self.props.len() >= PIECE_PROPERTIES {
            self.clear();
        }
        self.props.push(props.clone());
        self.props.len() - 1
    }
}

/// A [`WrapMemo`]'s pieces as one wrap reads them, under its measurer's context.
struct Pieces<'a> {
    memo: &'a WrapMemo,
    context: u32,
    /// The properties last placed, by address, and their place: a run's fragments ask one
    /// after another.
    last: Cell<Option<(usize, usize)>>,
}

impl FragmentPieces for Pieces<'_> {
    fn pieces(
        &self,
        fragment: &str,
        setting: PieceSetting<'_>,
        measure: &mut dyn FnMut() -> Vec<(String, f64)>,
    ) -> Vec<(String, f64)> {
        let address = ptr::from_ref(setting.props) as usize;
        let mut memo = self
            .memo
            .pieces
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let place = match self.last.get() {
            Some((held, place))
                if held == address && memo.props.get(place) == Some(setting.props) =>
            {
                place
            }
            _ => {
                let place = memo.place(setting.props);
                self.last.set(Some((address, place)));
                place
            }
        };
        let key: PieceKey = (
            self.context,
            setting.font_size.to_bits(),
            place,
            setting.by_grapheme,
            fragment.to_owned(),
        );
        if let Some(known) = memo.map.get(&key) {
            let pieces = known.pieces.clone();
            let fonts = known.fonts.clone();
            drop(memo);
            if let Some(fonts) = fonts {
                fonts.record_again();
            }
            return pieces;
        }
        drop(memo);
        let (measured, fonts) = DrawingFonts::recording(measure);
        // Pieces measured while a face had not arrived are measured again once it has.
        if fonts.waits() {
            return measured;
        }
        let bytes = size_of::<PieceKey>()
            + fragment.len()
            + measured
                .iter()
                .map(|(t, _)| size_of::<(String, f64)>() + t.capacity())
                .sum::<usize>()
            + 64;
        let mut memo = self
            .memo
            .pieces
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // The memo may have started again while the fragment was measured.
        if memo.props.get(place) == Some(setting.props) {
            let held = HeldPieces {
                pieces: measured.clone(),
                fonts: (!fonts.is_empty()).then(|| Arc::new(fonts)),
            };
            memo.map.insert(key, held, bytes);
        }
        measured
    }
}

/// The entry among `list` that `tokens` share the most with at their start and end, of the
/// same key; `None` when none shares a token.
fn best_match(
    list: &[Entry],
    key: &Key,
    runs: &[RunProperties],
    tokens: &[Token],
) -> Option<usize> {
    list.iter()
        .enumerate()
        .filter(|(_, e)| e.key == *key)
        .map(|(at, e)| {
            let same = Same {
                runs,
                earlier: &e.runs,
            };
            let head = same.head(tokens, &e.tokens);
            let tail = same.tail(tokens, &e.tokens, head, Shift::between(runs, &e.runs));
            (at, head + tail)
        })
        .filter(|(_, shared)| *shared > 0)
        .max_by_key(|(_, shared)| *shared)
        .map(|(at, _)| at)
}

/// How the runs after an edit are numbered against the runs before it: an edit that adds or
/// takes away runs moves the runs after it by the difference.
#[derive(Clone, Copy)]
struct Shift {
    runs: isize,
}

impl Shift {
    fn between(runs: &[RunProperties], earlier: &[RunProperties]) -> Self {
        Self {
            runs: runs.len() as isize - earlier.len() as isize,
        }
    }

    /// The run an earlier token's run is now.
    fn run(self, earlier: usize) -> Option<usize> {
        earlier.checked_add_signed(self.runs)
    }

    fn token(self, token: &Token) -> Token {
        let mut moved = token.clone();
        moved.run_index = self.run(token.run_index).unwrap_or(token.run_index);
        moved
    }

    fn line(self, line: &WrappedLine) -> WrappedLine {
        let mut moved = line.clone();
        for segment in &mut moved.segments {
            segment.source_run = self.run(segment.source_run).unwrap_or(segment.source_run);
        }
        moved
    }

    /// An earlier state as it stands over the tokens now, `n` of them where there were `m`.
    fn state(self, state: &FillState, n: usize, m: usize) -> FillState {
        FillState {
            next: state.next + n - m,
            pushed: state.pushed.as_ref().map(|t| self.token(t)),
            current_line: state.current_line.iter().map(|t| self.token(t)).collect(),
            current_width: state.current_width,
            opened_by_wrap: state.opened_by_wrap,
        }
    }
}

/// The runs of a paragraph now and before an edit, which tokens are compared through: two
/// tokens are the same when they are equal and their runs are set alike.
struct Same<'a> {
    runs: &'a [RunProperties],
    earlier: &'a [RunProperties],
}

impl Same<'_> {
    /// Whether `now` is `before` with its run moved by `shift`, set alike.
    fn token(&self, now: &Token, before: &Token, shift: Shift) -> bool {
        shift.run(before.run_index) == Some(now.run_index)
            && now.text == before.text
            && now.width.to_bits() == before.width.to_bits()
            && now.breakable == before.breakable
            && now.force_break == before.force_break
            && now.no_break_before == before.no_break_before
            && now.atomic == before.atomic
            && self.runs.get(now.run_index) == self.earlier.get(before.run_index)
    }

    /// How many tokens at the start the two lists share.
    fn head(&self, now: &[Token], before: &[Token]) -> usize {
        let unmoved = Shift { runs: 0 };
        now.iter()
            .zip(before)
            .take_while(|(a, b)| self.token(a, b, unmoved))
            .count()
    }

    /// How many tokens at the end the two lists share, not counting into the `head` they
    /// share at the start.
    fn tail(&self, now: &[Token], before: &[Token], head: usize, shift: Shift) -> usize {
        let most = now.len().min(before.len()) - head;
        now.iter()
            .rev()
            .zip(before.iter().rev())
            .take(most)
            .take_while(|(a, b)| self.token(a, b, shift))
            .count()
    }

    /// Whether the filling stands now where it stood before, over the same tokens to come.
    fn state(&self, now: &FillState, before: &FillState, shift: Shift) -> bool {
        now.current_width.to_bits() == before.current_width.to_bits()
            && now.opened_by_wrap == before.opened_by_wrap
            && now.current_line.len() == before.current_line.len()
            && now
                .current_line
                .iter()
                .zip(&before.current_line)
                .all(|(a, b)| self.token(a, b, shift))
            && match (&now.pushed, &before.pushed) {
                (None, None) => true,
                (Some(a), Some(b)) => self.token(a, b, shift),
                _ => false,
            }
    }
}

/// The bytes an entry holds, counted roughly: its tokens, its lines and its states.
fn entry_bytes(entry: &Entry) -> usize {
    let token = |t: &Token| size_of::<Token>() + t.text.capacity();
    let tokens: usize = entry.tokens.iter().map(token).sum();
    let lines: usize = entry
        .lines
        .iter()
        .flat_map(|l| &l.segments)
        .map(|s| size_of::<LineSegment>() + s.text.capacity())
        .sum();
    let marks: usize = entry
        .marks
        .iter()
        .map(|(_, s)| size_of::<FillState>() + s.current_line.iter().map(token).sum::<usize>())
        .sum();
    tokens + lines + marks + entry.runs.len() * size_of::<RunProperties>() + size_of::<Entry>()
}
