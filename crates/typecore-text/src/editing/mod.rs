//! The text editing operations: where a caret stands, which place a point
//! picks, where the arrow keys move it, what a selection, a word and an
//! input method's composition cover, answered from one laid-out body so a
//! canvas draws them and computes none.
//!
//! An [`EditBody`] is built from the [`DrawnBody`] the renderer draws and
//! the body it was drawn from, so every answer is read off the drawing:
//! a drawn character's box ([`char_boxes`]), and where the lines that draw
//! nothing stand ([`DrawnBody::blank_lines`]). A white space character a
//! line ends in is not drawn and takes its measured advance past the line's
//! words ([`crate::drawn::DrawnLine::trailing`]), as PowerPoint gives it, so a caret
//! after a space a line wraps at stands past it. Any other character the
//! drawing does not show (a line break, a character cut by the frame)
//! takes no room: it stands where the character before it ends, on that
//! character's line, and a character after a line break starts the next
//! line. Answers are in the frame's px, the space
//! [`char_boxes`] answers in; [`EditBody::placed`] maps them onto a slide.
//!
//! Each operation reads the one body it is asked about and nothing else:
//! a place, a caret or a move costs at most a walk over one paragraph and
//! the body's lines, a selection a walk over its characters.
//!
//! Words are PowerPoint's (`testing/powerpoint-probes/word-boundaries`):
//! no dictionary; a run in Japanese or Chinese makes every character a
//! word; otherwise East Asian letters, Latin letters with digits, and
//! punctuation each run together, and the white space after a word is
//! part of it.

mod keys;
mod moves;
mod placed;
mod ranges;
mod types;
pub mod words;

#[cfg(test)]
mod tests;

use typecore_draw::{Affine, Point, Rect};
use typecore_font::base_is_rtl;
use typecore_font::text_model::{
    BodyProperties, BulletType, ParagraphProperties, TextBody, TextVerticalType,
};
use typecore_units::Emu;

use crate::autofit::EMU_PER_PX;
use crate::drawn::DrawnBody;
use crate::drawn::char_boxes::{CharBox, char_boxes};
use crate::text_block::{PX_PER_PT, SINGLE_LINE_PITCH_EM};
use crate::writing::{Axis, Direction, Writing};

pub use keys::{Arrow, ArrowModifier};
pub use moves::{Cursor, Heading, Unit};
pub use placed::Placed;
pub use types::{Affinity, Caret, CompositionMark, Quad, SelectionRect, TextPos, TextSpan};

/// One character's place on its line.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slot {
    /// The line it stands on, an index into [`EditBody::lines`].
    line: usize,
    /// Where on the line its leading edge and its trailing edge stand, in
    /// frame px along the line's axis.
    lead: f64,
    trail: f64,
    direction: Direction,
}

/// One line of a body: drawn, or drawing nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Line {
    paragraph: usize,
    /// Where its strip stands across the line's axis, in frame px, the
    /// smaller coordinate first.
    cross: (f64, f64),
    /// Where its words stand along the line's axis, the smaller coordinate
    /// first: which of two lines side by side (columns) a point is on.
    along: (f64, f64),
    /// Where its baseline stands across the line's axis.
    baseline: f64,
    /// Where a caret stands on it when no character does: its alignment's
    /// start, for a line drawing nothing.
    blank: Option<f64>,
    /// How much of the room of its characters is not theirs but what an
    /// alignment spread over the line, px ([`crate::drawn::DrawnLine::spread`]).
    spread: f64,
}

/// One paragraph's characters and where they stand.
#[derive(Clone, Debug, PartialEq)]
struct Paragraph {
    text: Vec<char>,
    /// Whether each character is a word of its own: a run in Japanese or
    /// Chinese.
    each_a_word: Vec<bool>,
    slots: Vec<Slot>,
    /// Its lines, in order.
    lines: Vec<usize>,
    direction: Direction,
    /// What its margins and its indent take of its first line and of the others, px.
    beside: (f64, f64),
    /// What the end of each of the lines its line breaks part it in takes behind it, px
    /// ([`EditBody::with_line_ends`]).
    ends: Vec<f64>,
}

impl Paragraph {
    /// How long each of its lines is, px, with none broken for want of room: those its line
    /// breaks part it in, with the white space they end in and the room of their end, and
    /// without what an alignment spread over the lines of the body (`lines`) they are drawn on.
    fn unbroken(&self, lines: &[Line]) -> impl Iterator<Item = f64> {
        let mut at = 0;
        self.text
            .split(|c| *c == '\n')
            .enumerate()
            .map(move |(n, line)| {
                let slots = &self.slots[at..at + line.len()];
                at += line.len() + 1;
                let beside = if n == 0 { self.beside.0 } else { self.beside.1 };
                let end = self.ends.get(n).copied().unwrap_or(0.0);
                let long: f64 = slots.iter().map(|s| (s.trail - s.lead).abs()).sum();
                let spread: f64 = slots
                    .chunk_by(|a, b| a.line == b.line)
                    .filter_map(|on| lines.get(on[0].line))
                    .map(|line| line.spread)
                    .sum();
                beside + long - spread + end
            })
    }
}

/// What the margins and the indent of a paragraph of `p` take of its first line and of the
/// others, px. The words of a paragraph with a bullet begin at its margin, before which the
/// bullet hangs.
fn beside_words(p: &ParagraphProperties) -> (f64, f64) {
    let [left, right, indent] =
        [p.margin_left, p.margin_right, p.indent].map(|v| v.map_or(0.0, px));
    let bullet = !matches!(p.bullet, None | Some(BulletType::None));
    let first = match bullet {
        true => left.max(left + indent),
        false => left + indent,
    };
    (first.max(0.0) + right, left + right)
}

/// What the insets of a frame of `p` take of the lines of a body set `writing`, at both ends, px.
fn insets_along(p: &BodyProperties, writing: Writing) -> f64 {
    match writing.axis() {
        Axis::Horizontal => px(p.margin_left) + px(p.margin_right),
        Axis::Vertical => px(p.margin_top) + px(p.margin_bottom),
    }
}

#[allow(clippy::cast_precision_loss)] // margins on a page
fn px(v: Emu) -> f64 {
    v.0 as f64 / EMU_PER_PX
}

/// One laid-out body, answering where its places are.
#[derive(Clone, Debug, PartialEq)]
pub struct EditBody {
    writing: Writing,
    paragraphs: Vec<Paragraph>,
    lines: Vec<Line>,
    /// The places each field's words take (a run `<a:fld>` writes), in order.
    fields: Vec<TextSpan>,
    /// What the insets of its frame take of its lines at both ends, px.
    insets: f64,
}

impl EditBody {
    /// The places of `body` as `drawn` (drawn from it) lays it out.
    #[must_use]
    pub fn new(body: &TextBody, drawn: &DrawnBody) -> Self {
        Self::with_boxes(body, drawn, &char_boxes(body, drawn))
    }

    /// [`Self::new`] from the character boxes already read off `drawn`
    /// ([`char_boxes`]).
    #[must_use]
    pub fn with_boxes<'d>(body: &TextBody, drawn: &'d DrawnBody, boxes: &[CharBox]) -> Self {
        let writing = drawn.writing;
        let stacked = matches!(
            body.body_properties.vert,
            TextVerticalType::WordArtVert | TextVerticalType::WordArtVertRtl
        );
        let mut lines: Vec<Line> = Vec::new();
        // The advances of the white space each line of the body ends in.
        let mut ends: Vec<&'d [f64]> = Vec::new();
        // In a stacked body, the cells each paragraph's undrawn characters
        // (its spaces) take, in order: the column and the cell's extent
        // down it.
        let mut cells: Vec<Vec<(usize, (f64, f64))>> = vec![Vec::new(); body.paragraphs.len()];
        // The line of the body each drawn line and each blank line became.
        let mut of_drawn: Vec<Option<usize>> = vec![None; drawn.lines.len()];
        let mut blank = drawn.blank_lines.iter().peekable();
        let mut push_blanks =
            |upto: usize,
             lines: &mut Vec<Line>,
             ends: &mut Vec<&'d [f64]>,
             cells: &mut Vec<Vec<(usize, (f64, f64))>>| {
                while let Some(b) = blank.next_if(|b| b.line <= upto) {
                    let size = b.size_pt * PX_PER_PT;
                    let top = b.baseline - b.ascender_ratio * size;
                    let strip =
                        drawn
                            .turn
                            .covering(Rect::new(b.x, top, 0.0, SINGLE_LINE_PITCH_EM * size));
                    let at = drawn.turn.apply(Point::new(b.x, b.baseline));
                    let (along, cross) = split(writing, strip);
                    // A stacked body's blank line is a cell of a column: a
                    // space's, in the column of the characters around it.
                    if stacked {
                        let has_text = body
                            .paragraphs
                            .get(b.paragraph)
                            .is_some_and(|p| p.runs.iter().any(|r| !r.text.is_empty()));
                        let column = lines
                            .last_mut()
                            .filter(|l| same_column(l, b.paragraph, cross, along));
                        let at_line = match column {
                            Some(l) => {
                                l.along = (l.along.0.min(along.0), l.along.1.max(along.1));
                                l.spread += b.spread;
                                lines.len() - 1
                            }
                            None => {
                                lines.push(Line {
                                    paragraph: b.paragraph,
                                    cross,
                                    along,
                                    baseline: cross.0,
                                    blank: Some(along.0),
                                    spread: b.spread,
                                });
                                ends.push(&[]);
                                lines.len() - 1
                            }
                        };
                        if has_text && let Some(list) = cells.get_mut(b.paragraph) {
                            list.push((at_line, along));
                        }
                        continue;
                    }
                    lines.push(Line {
                        paragraph: b.paragraph,
                        cross,
                        along: (along.0, along.0),
                        baseline: cross_of(writing, at),
                        blank: Some(along.0),
                        spread: b.spread,
                    });
                    ends.push(&b.trailing);
                }
            };
        for (index, line) in drawn.lines.iter().enumerate() {
            push_blanks(index, &mut lines, &mut ends, &mut cells);
            let size = line.size_pt * PX_PER_PT;
            let top = line.baseline - line.ascender_ratio * size;
            let strip = drawn.turn.covering(Rect::new(
                line.words.0,
                top,
                (line.words.1 - line.words.0).max(0.0),
                SINGLE_LINE_PITCH_EM * size,
            ));
            let at = drawn.turn.apply(Point::new(line.words.0, line.baseline));
            // A stacked body draws every character as a line, centred
            // across its column; its columns are the lines a caret moves
            // between, each holding the characters standing across it.
            let same_column = stacked
                && lines.last().is_some_and(|l: &Line| {
                    same_column(l, line.paragraph, line.words, split(writing, strip).0)
                });
            if same_column {
                of_drawn[index] = Some(lines.len() - 1);
                if let Some(column) = lines.last_mut() {
                    column.spread += line.spread;
                }
                continue;
            }
            of_drawn[index] = Some(lines.len());
            ends.push(&line.trailing);
            lines.push(Line {
                paragraph: line.paragraph,
                cross: if stacked {
                    line.words
                } else {
                    split(writing, strip).1
                },
                along: split(writing, strip).0,
                baseline: if stacked { at.x } else { cross_of(writing, at) },
                blank: None,
                spread: line.spread,
            });
        }
        push_blanks(usize::MAX, &mut lines, &mut ends, &mut cells);
        let mut paragraphs: Vec<Paragraph> = body
            .paragraphs
            .iter()
            .map(|p| {
                let mut text = Vec::new();
                let mut each_a_word = Vec::new();
                for run in &p.runs {
                    let each = run.properties.lang.as_deref().is_some_and(each_char_a_word);
                    for c in run.text.chars() {
                        text.push(c);
                        each_a_word.push(each);
                    }
                }
                let joined: String = text.iter().collect();
                Paragraph {
                    direction: Direction::of_level(u8::from(base_is_rtl(
                        &joined,
                        p.properties.rtl,
                    ))),
                    slots: Vec::with_capacity(text.len()),
                    text,
                    each_a_word,
                    lines: Vec::new(),
                    beside: beside_words(&p.properties),
                    ends: Vec::new(),
                }
            })
            .collect();
        let fields = field_spans(body);
        let mut placed: Vec<Vec<Option<Slot>>> = paragraphs
            .iter()
            .map(|p| vec![None; p.text.len()])
            .collect();
        for b in boxes {
            let Some(line) = of_drawn.get(b.line).copied().flatten() else {
                continue;
            };
            let (along, cross) = split(writing, b.rect);
            if let Some(l) = lines.get_mut(line) {
                if stacked {
                    l.cross = (l.cross.0.min(cross.0), l.cross.1.max(cross.1));
                }
                l.along = (l.along.0.min(along.0), l.along.1.max(along.1));
            }
            let forward = writing.advance_sign(b.direction) > 0.0;
            let (lead, trail) = if forward {
                (along.0, along.1)
            } else {
                (along.1, along.0)
            };
            if let Some(slot) = placed
                .get_mut(b.paragraph)
                .and_then(|p| p.get_mut(b.offset))
            {
                *slot = Some(Slot {
                    line,
                    lead,
                    trail,
                    direction: b.direction,
                });
            }
        }
        for (index, line) in lines.iter().enumerate() {
            if let Some(p) = paragraphs.get_mut(line.paragraph) {
                p.lines.push(index);
            }
        }
        let mut used = vec![0; lines.len()];
        for ((p, slots), cells) in paragraphs.iter_mut().zip(placed).zip(&cells) {
            let along = Along {
                writing,
                lines: &lines,
                ends: &ends,
                cells,
                direction: p.direction,
            };
            p.slots = fill(&p.text, &slots, &p.lines, &along, &mut used);
            // A stacked column steps its characters by their cells, which
            // meet: each reaches to where the next in its column starts.
            if stacked {
                for i in 1..p.slots.len() {
                    let next = p.slots[i];
                    let held = &mut p.slots[i - 1];
                    if held.line == next.line {
                        held.trail = next.lead;
                    }
                }
            }
        }
        Self {
            writing,
            paragraphs,
            lines,
            fields,
            insets: insets_along(&body.body_properties, writing),
        }
    }

    /// The places each field's words take, in order: words the document computes (a slide
    /// number, a date), which the caret steps over as one piece and a selection takes whole.
    #[must_use]
    pub fn fields(&self) -> &[TextSpan] {
        &self.fields
    }

    /// The places of the body with `ends`, what the end of each line of each paragraph takes
    /// behind it, px ([`line_end_spaces`]), counted in [`Self::unbroken`]: the end of a line in a
    /// table's cell takes room, that of a shape's words none.
    ///
    /// [`line_end_spaces`]: crate::drawn::marks::line_end_spaces
    #[must_use]
    pub fn with_line_ends(mut self, ends: Vec<Vec<f64>>) -> Self {
        for (paragraph, ends) in self.paragraphs.iter_mut().zip(ends) {
            paragraph.ends = ends;
        }
        self
    }

    /// How long the frame of the body has to be along its lines, px, for none of them to be
    /// broken for want of room: its longest line with its paragraph's margins and indent, and
    /// the insets of the frame.
    #[must_use]
    pub fn unbroken(&self) -> f64 {
        let lines = self.paragraphs.iter().flat_map(|p| p.unbroken(&self.lines));
        lines.fold(0.0, f64::max) + self.insets
    }

    /// How the body's words run in its frame.
    #[must_use]
    pub fn writing(&self) -> Writing {
        self.writing
    }

    /// The body's answers mapped by `at` from its frame into the space the
    /// frame is placed in (a slide).
    #[must_use]
    pub fn placed(&self, at: Affine) -> Placed<'_> {
        Placed::new(self, at)
    }

    /// The number of paragraphs.
    #[must_use]
    pub fn paragraph_count(&self) -> usize {
        self.paragraphs.len()
    }

    /// The number of characters of `paragraph`, `0` past the last.
    #[must_use]
    pub fn paragraph_len(&self, paragraph: usize) -> usize {
        self.paragraphs.get(paragraph).map_or(0, |p| p.text.len())
    }

    /// The first place of the body.
    #[must_use]
    pub fn start(&self) -> TextPos {
        TextPos::new(0, 0)
    }

    /// The last place of the body.
    #[must_use]
    pub fn end(&self) -> TextPos {
        let last = self.paragraphs.len().saturating_sub(1);
        TextPos::new(last, self.paragraph_len(last))
    }

    /// `pos` brought into the body: its paragraph and offset clamped.
    #[must_use]
    pub fn clamp(&self, pos: TextPos) -> TextPos {
        if self.paragraphs.is_empty() {
            return TextPos::default();
        }
        let paragraph = pos.paragraph.min(self.paragraphs.len() - 1);
        TextPos {
            paragraph,
            offset: pos.offset.min(self.paragraph_len(paragraph)),
            affinity: pos.affinity,
        }
    }
}

/// Whether a run in `lang` makes each of its characters a word, as
/// PowerPoint's text ranges count words: Japanese and Chinese.
pub fn each_char_a_word(lang: &str) -> bool {
    let primary = lang.split(['-', '_']).next().unwrap_or("");
    primary.eq_ignore_ascii_case("ja") || primary.eq_ignore_ascii_case("zh")
}

/// A box's extent along a line's axis and across it.
fn split(writing: Writing, rect: Rect) -> ((f64, f64), (f64, f64)) {
    let (x, y) = ((rect.x, rect.right()), (rect.y, rect.bottom()));
    match writing.axis() {
        Axis::Horizontal => (x, y),
        Axis::Vertical => (y, x),
    }
}

/// Whether a stacked character of `paragraph` standing `cross` across
/// and `along` down is in the column `column`: of its paragraph, across
/// the column's extent, and below where the column starts (the next
/// column starts at the top again).
fn same_column(column: &Line, paragraph: usize, cross: (f64, f64), along: (f64, f64)) -> bool {
    column.paragraph == paragraph
        && column.cross.0 <= cross.1 + 1e-6
        && cross.0 <= column.cross.1 + 1e-6
        && along.0 > column.along.0 + 1e-6
}

/// A point's coordinate across a line's axis.
fn cross_of(writing: Writing, p: Point) -> f64 {
    match writing.axis() {
        Axis::Horizontal => p.y,
        Axis::Vertical => p.x,
    }
}

/// A point at `along` on a line's axis and `cross` across it.
fn point(writing: Writing, along: f64, cross: f64) -> Point {
    match writing.axis() {
        Axis::Horizontal => Point::new(along, cross),
        Axis::Vertical => Point::new(cross, along),
    }
}

/// What a paragraph's characters are placed along: the body's lines, the
/// advances of the white space each ends in, and the paragraph's direction.
struct Along<'a> {
    writing: Writing,
    lines: &'a [Line],
    ends: &'a [&'a [f64]],
    /// In a stacked body, the paragraph's cells its undrawn characters
    /// take in order.
    cells: &'a [(usize, (f64, f64))],
    direction: Direction,
}

impl Along<'_> {
    /// Where `line` starts in the paragraph's direction.
    fn start_of(&self, line: usize) -> Option<f64> {
        let (left, right) = self.lines.get(line)?.along;
        Some(if self.goes_on(left, right) {
            left
        } else {
            right
        })
    }

    /// Whether `to` lies past `from` in the paragraph's direction.
    fn goes_on(&self, from: f64, to: f64) -> bool {
        self.writing.advance_sign(self.direction) * (to - from) >= 0.0
    }

    /// The start of `line` where it draws nothing.
    fn start_of_blank(&self, line: usize) -> Option<Slot> {
        let at = self.lines.get(line)?.blank?;
        Some(Slot {
            line,
            lead: at,
            trail: at,
            direction: self.direction,
        })
    }

    /// The slot of the `index`th undrawn character of a stacked paragraph:
    /// the cell its space takes down its column.
    fn cell(&self, index: usize) -> Option<Slot> {
        let &(line, (from, to)) = self.cells.get(index)?;
        let (lead, trail) = if self.writing.advance_sign(self.direction) > 0.0 {
            (from, to)
        } else {
            (to, from)
        };
        Some(Slot {
            line,
            lead,
            trail,
            direction: self.direction,
        })
    }

    /// The slot of a white space character after `prev` that `line` ends
    /// in, the next of its trailing advances (`used` of them taken): from
    /// the line's end in the paragraph's direction for the first, which
    /// is where the line's words end, from `prev`'s trailing edge for the
    /// rest. `None` once the line's advances are taken.
    fn trailing(&self, prev: Slot, used: &mut [usize]) -> Option<Slot> {
        let taken = used.get_mut(prev.line)?;
        let advance = *self.ends.get(prev.line)?.get(*taken)?;
        let sign = self.writing.advance_sign(self.direction);
        let lead = if *taken == 0 {
            let line = self.lines.get(prev.line)?;
            if sign > 0.0 {
                line.along.1
            } else {
                line.along.0
            }
        } else {
            prev.trail
        };
        *taken += 1;
        Some(Slot {
            line: prev.line,
            lead,
            trail: lead + sign * advance,
            direction: self.direction,
        })
    }
}

/// Every character of a paragraph placed: a drawn one where it is drawn, a
/// stacked paragraph's space in the cell it takes ([`Along::cell`]), a
/// tab or a space a line ends in past the line's words by its advance
/// ([`Along::trailing`]), a tab right before a drawn character of its line
/// over the room up to it, one on a line that draws nothing there, and
/// another the drawing does not show where the character before it ends, or
/// where the next drawn one starts when none before it is placed. `used`
/// counts the trailing advances each line has given.
fn fill(
    text: &[char],
    drawn: &[Option<Slot>],
    own: &[usize],
    along: &Along<'_>,
    used: &mut [usize],
) -> Vec<Slot> {
    let mut out: Vec<Slot> = Vec::with_capacity(text.len());
    let mut cells = 0;
    // The first drawn character at or after the one being placed.
    let mut next = 0;
    for (i, slot) in drawn.iter().enumerate() {
        if let Some(slot) = slot {
            out.push(*slot);
            continue;
        }
        if text[i] != '\n'
            && let Some(cell) = along.cell(cells)
        {
            cells += 1;
            out.push(cell);
            continue;
        }
        next = next.max(i);
        while next < drawn.len() && drawn[next].is_none() {
            next += 1;
        }
        let ahead = drawn.get(next).copied().flatten();
        let before = out.last().copied();
        let opens_line = i == 0 || text[i - 1] == '\n';
        let room = text[i].is_whitespace() && text[i] != '\n';
        let line_after = match before {
            Some(prev) => next_line(own, prev.line),
            None => own.first().copied(),
        };
        // Its place on the line after, where that one draws nothing: such a line stands before
        // the one the next drawn character is on.
        let on_blank = |used: &mut [usize]| {
            let start = along.start_of_blank(line_after?)?;
            let advanced = room.then(|| along.trailing(start, used)).flatten();
            Some(advanced.unwrap_or(start))
        };
        let own_line = if opens_line {
            line_after
        } else {
            before.map(|prev| prev.line)
        };
        let placed = match ahead.filter(|ahead| Some(ahead.line) == own_line) {
            Some(ahead) => {
                let lead = if opens_line {
                    along.start_of(ahead.line)
                } else {
                    before.map(|prev| prev.trail)
                };
                lead.filter(|&lead| {
                    text[i] == '\t' && next == i + 1 && along.goes_on(lead, ahead.lead)
                })
                .map(|lead| Slot {
                    line: ahead.line,
                    lead,
                    trail: ahead.lead,
                    direction: along.direction,
                })
            }
            None if opens_line => on_blank(used),
            None if room => before
                .and_then(|prev| along.trailing(prev, used))
                .or_else(|| on_blank(used)),
            None => None,
        };
        out.push(placed.unwrap_or_else(|| match (before, ahead) {
            (Some(prev), _) => Slot {
                lead: prev.trail,
                ..prev
            },
            (None, Some(ahead)) => Slot {
                trail: ahead.lead,
                ..ahead
            },
            (None, None) => Slot {
                line: own.first().copied().unwrap_or(0),
                lead: 0.0,
                trail: 0.0,
                direction: along.direction,
            },
        }));
    }
    out
}

/// The line after `line` among a paragraph's own lines.
fn next_line(own: &[usize], line: usize) -> Option<usize> {
    let at = own.iter().position(|l| *l == line)?;
    own.get(at + 1).copied()
}

/// The places the field runs of `body` take, each counted in characters over its paragraph as
/// the body states them; a field with no words takes none.
fn field_spans(body: &TextBody) -> Vec<TextSpan> {
    let mut out = Vec::new();
    for (index, p) in body.paragraphs.iter().enumerate() {
        let mut at = 0;
        for run in &p.runs {
            let len = run.text.chars().count();
            if run.field_type.is_some() && len > 0 {
                out.push(TextSpan {
                    start: TextPos::new(index, at),
                    end: TextPos::new(index, at + len),
                });
            }
            at += len;
        }
    }
    out
}
