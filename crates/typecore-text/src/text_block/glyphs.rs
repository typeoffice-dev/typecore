//! Where a placed line's characters stand, and how each line ends.

use std::borrow::Cow;

use super::*;
use crate::text_wrap::hangs_past_line;
use typecore_font::CharacterGlyphs;

/// Where a block of text sits in its box: the insets of the box and the
/// anchor its words are held by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockBox {
    /// The box's width in px.
    pub width: f64,
    /// The box's height in px.
    pub height: f64,
    /// The left inset in px.
    pub margin_left: f64,
    /// The right inset in px.
    pub margin_right: f64,
    /// The top inset in px.
    pub margin_top: f64,
    /// The bottom inset in px.
    pub margin_bottom: f64,
    /// `t`, `ctr` or `b`, as `<a:bodyPr @anchor>` says it.
    pub anchor: BlockAnchor,
    /// A table cell's words take half the extra leading of their first
    /// line, whatever the anchor; see `render_text_body`.
    pub is_table_cell: bool,
    /// `<a:bodyPr @spcFirstLastPara>`: a block held at the middle or the
    /// foot counts the first paragraph's space before and the last's
    /// space after in its height.
    pub spc_first_last_para: bool,
    /// Every line is set by its face's own line
    /// (`BodyProperties::face_lines`, [`on_face_line`]).
    pub face_lines: bool,
}

/// Where the words of a block are held in their box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockAnchor {
    /// The words sit at the top inset.
    Top,
    /// The words are centred between the insets.
    Centre,
    /// The words sit on the bottom inset.
    Bottom,
}

/// Where one character of a line sits, for a caret or a selection drawn
/// on the words the page shows, and what draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct LineGlyph {
    /// The character's offset in its paragraph's text, in characters.
    pub offset: usize,
    /// The character's left edge, in px from where the line's words start.
    pub x: f64,
    /// How far the next character starts from this one's left edge, in px.
    pub advance: f64,
    /// The character itself, as the paragraph's text holds it.
    pub ch: char,
    /// The index of the run in its paragraph the character belongs to.
    pub run: usize,
    /// The face and the glyphs the character is drawn with, from the shaping
    /// that placed it: a cluster's glyphs stand from this character's `x`.
    /// `None` for a character nothing draws, and for every character a
    /// measurer that does not shape places.
    pub drawn: Option<CharacterGlyphs>,
}

/// What ends a line: where the paragraph's text goes on from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineEnding {
    /// The paragraph goes on on the next line because this one is full.
    Wrap,
    /// A line break in the paragraph's text (`<a:br/>`, a `\n`) ends it.
    Break,
    /// The paragraph ends here.
    #[default]
    Paragraph,
}

/// What ends `line`, `next` being the line after it in the block.
///
/// A line followed by one of the same paragraph ends at a break where
/// the characters between the two, past the spaces hanging after this
/// line's words, hold a line break; otherwise it wrapped.
#[must_use]
pub fn line_ending(para: &Paragraph, line: &BlockLine, next: Option<&BlockLine>) -> LineEnding {
    line_ending_in(&ParagraphText::of(para), line, next)
}

/// A paragraph's characters, collected once for the questions asked of
/// every line in it. Asking each of a paragraph's lines by walking the
/// runs from the paragraph's start costs the paragraph's length per line,
/// which a long unbroken run of text makes quadratic; a block lays out
/// each paragraph's text once here and answers every line from it. It
/// lives for one layout pass and is dropped with it.
pub(crate) struct ParagraphText {
    /// Every character of the paragraph, in order.
    pub(super) chars: Vec<char>,
    /// The index of the run each character belongs to.
    pub(super) run_of: Vec<usize>,
}

impl ParagraphText {
    pub(crate) fn of(para: &Paragraph) -> Self {
        let mut chars = Vec::new();
        let mut run_of = Vec::new();
        for (index, run) in para.runs.iter().enumerate() {
            for ch in run.text.chars() {
                chars.push(ch);
                run_of.push(index);
            }
        }
        Self { chars, run_of }
    }

    /// [`hanging_end`] over the collected characters.
    pub(super) fn hanging_end(&self, end: usize) -> usize {
        let hanging = self
            .chars
            .get(end..)
            .unwrap_or_default()
            .iter()
            .take_while(|ch| hangs_past_line(**ch))
            .count();
        end + hanging
    }

    /// The index of the run holding the first line break in `from..upto`.
    pub(super) fn break_run(&self, from: usize, upto: usize) -> Option<usize> {
        let upto = upto.min(self.chars.len());
        (from..upto).find_map(|k| {
            matches!(self.chars.get(k), Some('\n' | '\r' | '\u{b}'))
                .then(|| self.run_of.get(k).copied())
                .flatten()
        })
    }
}

/// [`line_ending`] for a paragraph whose characters are collected.
pub(super) fn line_ending_in(
    text: &ParagraphText,
    line: &BlockLine,
    next: Option<&BlockLine>,
) -> LineEnding {
    let Some(next) = next.filter(|next| next.paragraph == line.paragraph) else {
        return LineEnding::Paragraph;
    };
    let from = text.hanging_end(line.end);
    if text.break_run(from, next.start).is_some() {
        LineEnding::Break
    } else {
        LineEnding::Wrap
    }
}

/// Each paragraph's [`ParagraphText`], collected the first time a line of
/// it asks.
pub(super) struct ParagraphTexts<'a> {
    pub(super) paragraphs: &'a [Paragraph],
    pub(super) texts: Vec<Option<ParagraphText>>,
}

impl<'a> ParagraphTexts<'a> {
    pub(super) fn new(paragraphs: &'a [Paragraph]) -> Self {
        Self {
            paragraphs,
            texts: std::iter::repeat_with(|| None)
                .take(paragraphs.len())
                .collect(),
        }
    }

    pub(super) fn get(&mut self, paragraph: usize) -> Option<(&'a Paragraph, &ParagraphText)> {
        let para = self.paragraphs.get(paragraph)?;
        let slot = self.texts.get_mut(paragraph)?;
        Some((para, slot.get_or_insert_with(|| ParagraphText::of(para))))
    }
}

/// Every character of `line`, placed from where the line's words start,
/// with the face and glyphs that draw it.
///
/// Each character advances by its share of its run's shaped advances
/// ([`TextMeasurer::measure_run_glyphs`]) and its run's character
/// spacing, which is how the renderer lays a line out: it draws a run as
/// one sequence of shaped glyphs, so a character's place is the sum of the
/// advances before it, a kerned pair's second character moved by the pair
/// and a ligature's width on its first character.
///
/// **The spaces the wrap trimmed off the line's end are placed too**, each
/// after the one before it, past [`BlockLine::end`] and so past
/// [`BlockLine::width`]. Measured in PowerPoint 16.113 for Mac (Arial
/// 20 pt, 2 in and 1.2 in boxes, left, centred and right aligned):
/// trailing spaces on the last line of a paragraph and on a wrapped line
/// stand one after another at their own advances right after the words,
/// running past the box's right edge rather than wrapping (sixty spaces
/// in a 2 in box all stay on the first line), and they move neither a
/// centred nor a right-aligned line's words. So the line's width, its
/// alignment and its breaking leave them out, and a caret or a character
/// box placed among them finds them here. The spaces stop at a line
/// break and at a tab, whose advance is the wrap's and not the run's.
#[must_use]
pub fn line_glyphs(
    para: &Paragraph,
    line: &BlockLine,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> Vec<LineGlyph> {
    let mut glyphs = Vec::new();
    let mut offset = 0_usize;
    let mut x = 0.0_f64;
    let until = hanging_end(para, line.end);
    for (run_index, run) in para.runs.iter().enumerate() {
        let pt = run.properties.font_size.map_or(default_font_size, Pt::raw) * font_scale;
        let style = typecore_font::text_measurer::FontStyle {
            bold: run.properties.bold.unwrap_or(false),
            italic: run.properties.italic.unwrap_or(false),
        };
        let characters = run.text.chars().count();
        if offset + characters <= line.start || offset >= until {
            offset += characters;
            continue;
        }
        // A soft hyphen the line breaks at is drawn as a hyphen.
        let hyphen = line
            .hyphenated
            .then(|| (line.end - 1).checked_sub(offset))
            .flatten();
        let shown = match hyphen.filter(|at| *at < characters) {
            Some(at) => Cow::Owned(with_hyphen_at(&run.text, at)),
            None => Cow::Borrowed(run.text.as_str()),
        };
        // The run's own advances and glyphs, as the drawer steps them:
        // shaped together, so a kerned pair and a ligature place the
        // characters where they are drawn rather than where each would sit
        // alone, and the glyphs drawn are the ones that placed them.
        let shaped = measurer.measure_run_glyphs(&shown, pt, style, &run.properties, None);
        for (index, ch) in run.text.chars().enumerate() {
            if offset >= line.start && offset < until {
                let advance = typecore_font::shaping::tracked_advance_px(
                    shaped.advances.get(index).copied().unwrap_or(0.0),
                    crate::text_wrap::char_tracking_px(&run.properties),
                );
                glyphs.push(LineGlyph {
                    offset,
                    x,
                    advance,
                    ch,
                    run: run_index,
                    drawn: shaped.glyphs.get(index).cloned().flatten(),
                });
                x += advance;
            }
            offset += 1;
        }
    }
    glyphs
}

/// `text` with a hyphen for its character `at`.
fn with_hyphen_at(text: &str, at: usize) -> String {
    text.chars()
        .enumerate()
        .map(|(index, ch)| if index == at { '-' } else { ch })
        .collect()
}

/// Where the spaces hanging after a line's words end: the offset of the
/// first character from `end` on that is not a space the wrap trims, in
/// the paragraph's text.
pub(super) fn hanging_end(para: &Paragraph, end: usize) -> usize {
    let hanging = para
        .runs
        .iter()
        .flat_map(|run| run.text.chars())
        .skip(end)
        .take_while(|ch| hangs_past_line(*ch))
        .count();
    end + hanging
}
