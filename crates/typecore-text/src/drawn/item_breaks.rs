//! The middle-dot and parenthesis line-break rule
//! ([`slideglance_font::item_breaks`]) over a drawn body's paragraphs, the
//! drawing itself answering where each line starts (SlideGlance 1's
//! `slide/item_breaks.rs`).
//!
//! Each paragraph holding a middle dot or a parenthesis is reviewed: the
//! breaks the rule inserts are taken out, the body is drawn again with a
//! line forced wherever the review asks, the lines read back from the
//! drawn characters ([`char_boxes`]), and what the rule needs is compared
//! with what the paragraph holds. The body is drawn by [`draw_body`] with
//! the request and measurer the caller draws it with, so the lines
//! reviewed are the lines the slide shows.

use slideglance_font::TextMeasurer;
use slideglance_font::item_breaks::{
    LINE_BREAK, Laid, apply_tagged, is_separator, review, strip_tagged,
};
use slideglance_font::text_model::{Paragraph, TextBody, TextRun};

use super::char_boxes::char_boxes;
use super::{DrawRequest, draw_body};

/// One paragraph whose forced breaks are not the ones the rule needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemBreakFinding {
    /// The paragraph, counted from 0 in its body.
    pub paragraph: usize,
    /// The paragraph's words as they are, a forced break as
    /// [`LINE_BREAK`].
    pub words: String,
    /// The paragraph's words as the rule needs them.
    pub fixed: String,
    /// The lines the paragraph is drawn in now.
    pub lines: Vec<String>,
    /// The lines it would be drawn in with `fixed`.
    pub fixed_lines: Vec<String>,
    /// How many of its forced breaks the words no longer need.
    pub stale: usize,
    /// How many lines start inside an item wider than its line on its
    /// own, broken at a word space (R4): information, not a fault.
    pub overwide: usize,
}

impl ItemBreakFinding {
    /// Whether the paragraph's words should change.
    #[must_use]
    pub fn changes(&self) -> bool {
        self.words != self.fixed
    }
}

/// Every paragraph of `request`'s body whose forced breaks are not what
/// the middle-dot and parenthesis rule needs, the body drawn by `measurer`
/// as the slide draws it.
#[must_use]
pub fn item_breaks(
    request: &DrawRequest<'_>,
    measurer: &dyn TextMeasurer,
) -> Vec<ItemBreakFinding> {
    (0..request.body.paragraphs.len())
        .filter_map(|index| review_paragraph(request, index, measurer))
        .collect()
}

/// The paragraph's characters as the rule counts them, a break run as
/// [`LINE_BREAK`], each with the run it came from; `None` for a paragraph
/// holding a field, whose drawn words are not its own.
fn words_of(paragraph: &Paragraph) -> Option<(Vec<char>, Vec<usize>)> {
    let mut chars = Vec::new();
    let mut runs = Vec::new();
    for (index, run) in paragraph.runs.iter().enumerate() {
        if run.field_type.is_some() {
            return None;
        }
        if run.text == "\n" {
            chars.push(LINE_BREAK);
            runs.push(index);
            continue;
        }
        for ch in run.text.chars() {
            chars.push(ch);
            runs.push(index);
        }
    }
    Some((chars, runs))
}

/// `paragraph` with its words replaced by `chars`, each character keeping
/// the properties of the run `runs` names, a [`LINE_BREAK`] as a break
/// run.
fn rebuilt(paragraph: &Paragraph, chars: &[char], runs: &[usize]) -> Paragraph {
    let mut out: Vec<TextRun> = Vec::new();
    let mut open: Option<usize> = None;
    for (ch, run) in chars.iter().zip(runs) {
        let Some(source) = paragraph.runs.get(*run) else {
            continue;
        };
        if *ch == LINE_BREAK {
            out.push(TextRun {
                text: "\n".to_owned(),
                properties: source.properties.clone(),
                field_type: None,
            });
            open = None;
            continue;
        }
        match (open, out.last_mut()) {
            (Some(o), Some(last)) if o == *run => last.text.push(*ch),
            _ => {
                out.push(TextRun {
                    text: ch.to_string(),
                    properties: source.properties.clone(),
                    field_type: None,
                });
                open = Some(*run);
            }
        }
    }
    Paragraph {
        runs: out,
        ..paragraph.clone()
    }
}

/// The lines of paragraph `index` drawn with `paragraph` standing in: where
/// each line after the first starts, in its characters, each line's text,
/// and each line's drawn width.
fn lines_of(
    request: &DrawRequest<'_>,
    index: usize,
    paragraph: Paragraph,
    measurer: &dyn TextMeasurer,
) -> (Vec<usize>, Vec<String>, Vec<f64>) {
    let words: Vec<char> = paragraph.runs.iter().flat_map(|r| r.text.chars()).collect();
    let mut body: TextBody = request.body.clone();
    if let Some(slot) = body.paragraphs.get_mut(index) {
        *slot = paragraph;
    }
    let drawn = draw_body(
        &DrawRequest {
            body: &body,
            ..*request
        },
        measurer,
    );
    let boxes = char_boxes(&body, &drawn);
    let mut starts = Vec::new();
    let mut lines = Vec::new();
    let mut widths = Vec::new();
    let mut current: Option<usize> = None;
    let mut first_of_line = Vec::new();
    for b in boxes.iter().filter(|b| b.paragraph == index) {
        if current != Some(b.line) {
            current = Some(b.line);
            first_of_line.push((b.line, b.offset));
        }
    }
    for (k, &(line, start)) in first_of_line.iter().enumerate() {
        if k > 0 {
            starts.push(start);
        }
        let end = first_of_line.get(k + 1).map_or(words.len(), |next| next.1);
        let text: String = words
            .get(start..end.max(start))
            .unwrap_or_default()
            .iter()
            .filter(|c| **c != '\n')
            .collect();
        lines.push(text.trim_end().to_owned());
        let width = drawn.lines.get(line).map_or(0.0, |l| l.words.1 - l.words.0);
        widths.push(width);
    }
    (starts, lines, widths)
}

fn review_paragraph(
    request: &DrawRequest<'_>,
    index: usize,
    measurer: &dyn TextMeasurer,
) -> Option<ItemBreakFinding> {
    let paragraph = request.body.paragraphs.get(index)?;
    let (chars, runs) = words_of(paragraph)?;
    if !chars
        .iter()
        .any(|c| is_separator(*c) || matches!(c, '(' | '（'))
    {
        return None;
    }
    let (stripped, stripped_runs, _) = strip_tagged(&chars, &runs);
    // The words with a line forced at each asked index, drawn; the starts
    // are counted back into the stripped words.
    let mut layout = |forced: &[usize]| -> Laid {
        let (with, with_runs) = with_breaks(&stripped, &stripped_runs, forced);
        let (starts, _, widths) = lines_of(
            request,
            index,
            rebuilt(paragraph, &with, &with_runs),
            measurer,
        );
        let starts = starts
            .into_iter()
            .map(|s| {
                s - forced
                    .iter()
                    .enumerate()
                    .filter(|(k, f)| **f + k < s)
                    .count()
            })
            .collect();
        Laid { starts, widths }
    };
    let found = review(&chars, &mut layout);
    let overwide = found.plan.overwide.len();
    if !found.changed() {
        return None;
    }
    let (_, lines, _) = lines_of(request, index, paragraph.clone(), measurer);
    let (_, fixed_runs) = apply_tagged(&stripped, &stripped_runs, &found.plan.breaks);
    let (_, fixed_lines, _) = lines_of(
        request,
        index,
        rebuilt(paragraph, &found.fixed, &fixed_runs),
        measurer,
    );
    Some(ItemBreakFinding {
        paragraph: index,
        words: chars.iter().collect(),
        fixed: found.fixed.iter().collect(),
        lines,
        fixed_lines,
        stale: found.stale().len(),
        overwide,
    })
}

/// The words with a [`LINE_BREAK`] inserted before each of `forced`, each
/// break in the run of the character after it.
fn with_breaks(chars: &[char], runs: &[usize], forced: &[usize]) -> (Vec<char>, Vec<usize>) {
    let mut out = Vec::with_capacity(chars.len() + forced.len());
    let mut out_runs = Vec::with_capacity(chars.len() + forced.len());
    for (i, (ch, run)) in chars.iter().zip(runs).enumerate() {
        if forced.contains(&i) {
            out.push(LINE_BREAK);
            out_runs.push(*run);
        }
        out.push(*ch);
        out_runs.push(*run);
    }
    (out, out_runs)
}
