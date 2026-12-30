//! Where each character of a drawn body stands, in the frame's box: what a
//! caret, a selection, a search hit or a text-range animation is placed by
//! (SlideGlance 1's `text/char_boxes.rs`).
//!
//! The answer is read off the [`DrawnBody`] the renderer draws, never laid
//! out a second way: a character's box starts at the glyph drawn for it
//! and advances as far as that glyph does, on the strip of the line it is
//! drawn on, turned with the body for a vertical one. A character the
//! drawing does not show (a space a line ends in, a line break, a field's
//! stored text) has no box; nor does a body whose glyphs follow a WordArt
//! warp, where no upright box stands over a character, nor an equation,
//! whose glyphs are not its run's characters.
//!
//! Offsets count the characters of the body the drawing was asked for (its
//! fields printed), so a box addresses the character an edit changes. The
//! drawing's own text differs from it in four ways the mapping undoes: a
//! capitalised run draws its letters upper case, a tab draws as four spaces
//! (one box over all four), a soft hyphen a line breaks at draws as a hyphen,
//! and a stacked (`wordArtVert`) body puts a break between every two
//! characters.

use typecore_draw::Rect;
use typecore_font::text_model::TextBody;

use super::{DrawnBody, DrawnLine, DrawnPiece, PieceKind};
use crate::text_block::{PX_PER_PT, SINGLE_LINE_PITCH_EM};
use crate::text_wrap;
use crate::writing::Direction;

/// One character of a body, in the frame's box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharBox {
    /// The paragraph the character is in, 0-based.
    pub paragraph: usize,
    /// The run of that paragraph the character is in, 0-based, counting
    /// every run the paragraph states: the index a track naming a run
    /// addresses.
    pub run: usize,
    /// The drawn line the character is on, 0-based over the whole body:
    /// what a range groups by, since the characters of one line share a
    /// strip and those of two do not. In a stacked body, where every
    /// character is a line of its own, each character's line is its own.
    pub line: usize,
    /// The character's offset in its paragraph's text, in characters.
    pub offset: usize,
    /// The character itself, as the body states it.
    pub text: char,
    /// The box, in px in the frame: across a horizontal line, from where
    /// the character's glyph starts to where the next one starts; down,
    /// the strip its line takes, from its largest size's ascender above
    /// the baseline, single-spaced. A vertical body's boxes are turned
    /// with it, so a column's characters run down it.
    pub rect: Rect,
    /// The character's font size in px, which the strip around it is a
    /// multiple of.
    pub size: f64,
    /// The direction the character reads in, from its embedding level in
    /// its paragraph (the Unicode Bidirectional Algorithm, the paragraph's
    /// `@rtl` its base): where its box's leading edge is.
    pub direction: Direction,
    /// Whether the character is one of a field's words (`<a:fld>`): words
    /// the document computes, such as a slide number or a date, which a
    /// find does not search.
    pub field: bool,
}

/// Every character `drawn` shows of `body` (the body it was drawn from),
/// in drawing order.
#[must_use]
pub fn char_boxes(body: &TextBody, drawn: &DrawnBody) -> Vec<CharBox> {
    if drawn.warp.is_some() {
        return Vec::new();
    }
    let mut claimed = Claimed::of(body);
    let mut levels: Vec<Option<Vec<u8>>> = vec![None; body.paragraphs.len()];
    let mut out = Vec::new();
    for (index, line) in drawn.lines.iter().enumerate() {
        let Some(paragraph) = body.paragraphs.get(line.paragraph) else {
            continue;
        };
        let strip = Strip::of(line);
        let levels = levels[line.paragraph].get_or_insert_with(|| {
            let text: String = paragraph.runs.iter().map(|r| r.text.as_str()).collect();
            typecore_font::char_levels(&text, paragraph.properties.rtl)
        });
        for piece in &line.pieces {
            if piece.kind == PieceKind::Equation {
                continue;
            }
            let Some(run) = paragraph.runs.get(piece.run) else {
                continue;
            };
            let run_chars: Vec<char> = run.text.chars().collect();
            let before: usize = paragraph.runs[..piece.run]
                .iter()
                .map(|r| r.text.chars().count())
                .sum();
            let drawn_chars: Vec<char> = piece.text.chars().collect();
            let Some(sources) = claimed.take(line.paragraph, piece.run, &drawn_chars, &run_chars)
            else {
                continue;
            };
            let spans = spans(piece, drawn_chars.len());
            let mut last: Option<CharBox> = None;
            for (source, (x, w)) in sources.iter().zip(spans) {
                let Some(at) = *source else {
                    continue;
                };
                let rect = Rect::new(x, strip.top, w, strip.height);
                match last.as_mut() {
                    // The four spaces a tab draws as are one box.
                    Some(held) if held.offset == before + at => {
                        let (left, right) = (held.rect.x.min(x), held.rect.right().max(x + w));
                        held.rect = Rect::new(left, held.rect.y, right - left, held.rect.height);
                    }
                    _ => {
                        out.extend(last.take());
                        last = Some(CharBox {
                            paragraph: line.paragraph,
                            run: piece.run,
                            line: index,
                            offset: before + at,
                            text: run_chars.get(at).copied().unwrap_or(' '),
                            rect,
                            size: piece.size_pt * PX_PER_PT,
                            direction: Direction::of_level(
                                levels.get(before + at).copied().unwrap_or(0),
                            ),
                            field: run.field_type.is_some(),
                        });
                    }
                }
            }
            out.extend(last);
        }
    }
    for b in &mut out {
        b.rect = drawn.turn.covering(b.rect);
    }
    out
}

/// For each line of `drawn` (drawn from `body`), each of its pieces and each character of the
/// piece's drawn text, the offset in its paragraph's text of the character it shows; `None`
/// for a character it shows of none (an equation, a piece that matches no run). The four
/// spaces a tab draws as all show the tab, and a capitalised run's capital its letter, as in
/// [`char_boxes`].
#[must_use]
pub fn drawn_offsets(body: &TextBody, drawn: &DrawnBody) -> Vec<Vec<Vec<Option<usize>>>> {
    let mut claimed = Claimed::of(body);
    drawn
        .lines
        .iter()
        .map(|line| {
            line.pieces
                .iter()
                .map(|piece| {
                    let count = piece.text.chars().count();
                    let none = || vec![None; count];
                    if piece.kind == PieceKind::Equation {
                        return none();
                    }
                    let Some(paragraph) = body.paragraphs.get(line.paragraph) else {
                        return none();
                    };
                    let Some(run) = paragraph.runs.get(piece.run) else {
                        return none();
                    };
                    let run_chars: Vec<char> = run.text.chars().collect();
                    let before: usize = paragraph.runs[..piece.run]
                        .iter()
                        .map(|r| r.text.chars().count())
                        .sum();
                    let drawn_chars: Vec<char> = piece.text.chars().collect();
                    claimed
                        .take(line.paragraph, piece.run, &drawn_chars, &run_chars)
                        .map_or_else(none, |sources| {
                            sources
                                .into_iter()
                                .map(|s| s.map(|at| before + at))
                                .collect()
                        })
                })
                .collect()
        })
        .collect()
}

/// The strip a line takes down the frame, before the body's turn.
struct Strip {
    top: f64,
    height: f64,
}

impl Strip {
    fn of(line: &DrawnLine) -> Self {
        let size = line.size_pt * PX_PER_PT;
        Self {
            top: line.baseline - line.ascender_ratio * size,
            height: SINGLE_LINE_PITCH_EM * size,
        }
    }
}

/// Where each of a piece's `count` drawn characters starts along its line
/// and how far it reaches: a cluster from the left edge of its glyphs to
/// where the next cluster along the line starts (the piece's end for the
/// last), shared evenly by the characters the cluster holds (a ligature's
/// letters), so tracking and kerning fall inside the boxes and the boxes
/// of a line meet. A piece with no glyphs, or an upright cell, shares its
/// own width evenly.
fn spans(piece: &DrawnPiece, count: usize) -> Vec<(f64, f64)> {
    let even = |count: usize| {
        let w = piece.width / count.max(1) as f64;
        (0..count)
            .map(|i| (piece.x + i as f64 * w, w))
            .collect::<Vec<_>>()
    };
    if piece.glyphs.is_empty() || piece.kind == PieceKind::Upright {
        return even(count);
    }
    // Each cluster's first character and its glyphs' left edge.
    let mut clusters: Vec<(usize, f64)> = Vec::new();
    for g in &piece.glyphs {
        match clusters.iter_mut().find(|(start, _)| *start == g.cluster) {
            Some((_, left)) => *left = left.min(g.x),
            None => clusters.push((g.cluster, g.x)),
        }
    }
    let mut starts: Vec<usize> = clusters.iter().map(|(start, _)| *start).collect();
    starts.sort_unstable();
    let mut along = clusters.clone();
    along.sort_by(|a, b| a.1.total_cmp(&b.1));
    let end_of_piece = piece.x + piece.width;
    // Characters before the first cluster (none a shaper leaves) stand at
    // the piece's start with no width.
    let mut out = vec![(piece.x, 0.0); count];
    for (k, &(start, left)) in along.iter().enumerate() {
        let right = along
            .get(k + 1)
            .map_or(end_of_piece, |next| next.1)
            .max(left);
        let end = starts
            .iter()
            .find(|&&s| s > start)
            .copied()
            .unwrap_or(count)
            .min(count);
        if start >= end {
            continue;
        }
        let share = (right - left) / (end - start) as f64;
        for (i, slot) in out[start..end].iter_mut().enumerate() {
            *slot = (left + i as f64 * share, share);
        }
    }
    out
}

/// Which characters of each run a piece has been matched to, so the
/// pieces of one run (on successive lines, or split by script and set in
/// visual order) each take their own.
struct Claimed {
    runs: Vec<Vec<Vec<bool>>>,
}

impl Claimed {
    fn of(body: &TextBody) -> Self {
        Self {
            runs: body
                .paragraphs
                .iter()
                .map(|p| {
                    p.runs
                        .iter()
                        .map(|r| vec![false; r.text.chars().count()])
                        .collect()
                })
                .collect(),
        }
    }

    /// The run character each of `drawn` shows, matched at the first
    /// place in `run` none of whose characters another piece took; `None`
    /// where the piece matches nowhere.
    fn take(
        &mut self,
        paragraph: usize,
        run: usize,
        drawn: &[char],
        source: &[char],
    ) -> Option<Vec<Option<usize>>> {
        let claimed = self.runs.get_mut(paragraph)?.get_mut(run)?;
        let found = (0..=source.len()).find_map(|start| matched(drawn, source, claimed, start))?;
        for at in found.iter().flatten() {
            if let Some(slot) = claimed.get_mut(*at) {
                *slot = true;
            }
        }
        Some(found)
    }
}

/// `drawn` matched against `source` from `start`, each drawn character
/// mapped to the source character it shows; `None` where a character
/// differs or was taken.
fn matched(
    drawn: &[char],
    source: &[char],
    claimed: &[bool],
    start: usize,
) -> Option<Vec<Option<usize>>> {
    let mut out = Vec::with_capacity(drawn.len());
    let mut at = start;
    let mut i = 0;
    while i < drawn.len() {
        let (&c, &taken) = (source.get(at)?, claimed.get(at)?);
        if taken {
            return None;
        }
        if c == '\t' && drawn[i..].starts_with(&[' '; 4]) {
            out.extend([Some(at); 4]);
            i += 4;
        } else if shows(drawn[i], c) {
            out.push(Some(at));
            i += 1;
        } else {
            return None;
        }
        at += 1;
    }
    Some(out)
}

/// Whether the drawn character `d` shows the source character `c`: the
/// same, the hyphen of a soft hyphen a line breaks at, or its capital.
fn shows(d: char, c: char) -> bool {
    text_wrap::shows(d, c) || {
        let mut upper = c.to_uppercase();
        upper.next() == Some(d) && upper.next().is_none()
    }
}
