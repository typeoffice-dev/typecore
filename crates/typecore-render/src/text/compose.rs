//! A body's words with replacements made in them that are not built yet: an input method's
//! composition, and the edits an editor has asked for whose build has not come back
//! (`docs/design/viewer.md`, 「입력기 조합」).
//!
//! A replacement takes a range of the body's characters as edit mode counts them (the
//! paragraph and the character in its runs' text, a field counting the text it prints, a line
//! break one character) and puts its text there. The text takes the format of the character
//! it follows (the first character it replaces where it replaces some, the paragraph's first
//! character at a paragraph's start, the paragraph's end mark in an empty paragraph), and goes
//! into that character's run when the run is plain text, so a paragraph written as one run
//! stays one run: the run the build makes once the source literal is changed. A `\n` in the
//! text starts a paragraph in the format of the one it splits, and a `\u{b}` breaks the line.

use slideglance_font::text_model::{
    Paragraph, ParagraphProperties, RunProperties, TextBody, TextRun,
};
use typecore_text::applied::{ParagraphPaint, RunPaint};
use typecore_text::editing::{TextPos, TextSpan};

/// One replacement of an element's words drawn before it is built: `text` in place of the
/// characters `range`, a place of the words as the replacements before it in its list left
/// them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Composed<'a> {
    pub range: TextSpan,
    pub text: &'a str,
}

/// The characters a line break is held as in a run.
const BREAK: &str = "\n";

/// The format text written at a place takes: its run properties and its paint.
struct Format<'a> {
    properties: RunProperties,
    paint: Option<RunPaint<'a>>,
}

/// `body` (with `paints`, paragraph for paragraph and run for run) with each of `edits` made,
/// in order.
pub(crate) fn compose<'a>(
    body: &mut TextBody,
    paints: &mut Vec<ParagraphPaint<'a>>,
    edits: &[Composed<'_>],
) {
    for edit in edits {
        replace(body, paints, edit.range, edit.text);
    }
}

/// The characters of `range` in `body` replaced by `text`.
fn replace<'a>(
    body: &mut TextBody,
    paints: &mut Vec<ParagraphPaint<'a>>,
    range: TextSpan,
    text: &str,
) {
    if body.paragraphs.is_empty() {
        body.paragraphs.push(Paragraph {
            runs: Vec::new(),
            properties: ParagraphProperties::default(),
            end_para_run_properties: None,
        });
    }
    let start = clamp(body, range.start);
    let end = clamp(body, range.end);
    let (start, end) = if (start.paragraph, start.offset) <= (end.paragraph, end.offset) {
        (start, end)
    } else {
        (end, start)
    };
    let format = format_at(body, paints, start, start != end);
    delete(body, paints, start, end);
    insert(body, paints, start, text, &format);
}

/// `pos` within the body: its paragraph at most the last, its offset at most the paragraph's
/// characters.
fn clamp(body: &TextBody, pos: TextPos) -> Place {
    let last = body.paragraphs.len().saturating_sub(1);
    let paragraph = pos.paragraph.min(last);
    let length = body
        .paragraphs
        .get(paragraph)
        .map_or(0, |p| chars_of(&p.runs));
    let offset = if pos.paragraph > last {
        length
    } else {
        pos.offset.min(length)
    };
    Place { paragraph, offset }
}

/// A place in the body: a paragraph and a character offset in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place {
    paragraph: usize,
    offset: usize,
}

/// The characters `runs` hold.
fn chars_of(runs: &[TextRun]) -> usize {
    runs.iter().map(|r| r.text.chars().count()).sum()
}

/// The run holding the character `offset` of `runs`, and the character's offset in it.
fn run_of(runs: &[TextRun], offset: usize) -> Option<(usize, usize)> {
    let mut start = 0;
    for (index, run) in runs.iter().enumerate() {
        let n = run.text.chars().count();
        if offset < start + n {
            return Some((index, offset - start));
        }
        start += n;
    }
    None
}

/// The format text written at `at` takes: that of the first character it replaces when
/// `replaces`, of the character before it otherwise, of the paragraph's first character at its
/// start, and of the paragraph's end mark in a paragraph without characters.
fn format_at<'a>(
    body: &TextBody,
    paints: &[ParagraphPaint<'a>],
    at: Place,
    replaces: bool,
) -> Format<'a> {
    let paragraph = &body.paragraphs[at.paragraph];
    let paint = paints.get(at.paragraph);
    let source = if replaces {
        run_of(&paragraph.runs, at.offset)
    } else {
        at.offset
            .checked_sub(1)
            .and_then(|before| run_of(&paragraph.runs, before))
    }
    .or_else(|| run_of(&paragraph.runs, 0));
    match source {
        Some((run, _)) => Format {
            properties: paragraph.runs[run].properties.clone(),
            paint: paint.and_then(|p| p.runs.get(run)).cloned(),
        },
        None => Format {
            properties: paragraph
                .end_para_run_properties
                .clone()
                .unwrap_or_default(),
            paint: paint.map(|p| p.end.clone()),
        },
    }
}

/// The characters from `start` up to `end` taken out; the paragraphs they joined become one,
/// with the first's properties and end mark, as a source literal cut across them keeps the
/// first paragraph's element and drops the elements after it.
fn delete(body: &mut TextBody, paints: &mut Vec<ParagraphPaint<'_>>, start: Place, end: Place) {
    if start == end {
        return;
    }
    if start.paragraph == end.paragraph {
        cut(body, paints, start.paragraph, start.offset, end.offset);
        return;
    }
    let first_length = chars_of(&body.paragraphs[start.paragraph].runs);
    cut(body, paints, start.paragraph, start.offset, first_length);
    cut(body, paints, end.paragraph, 0, end.offset);
    let mut joined: Vec<Paragraph> = body
        .paragraphs
        .drain(start.paragraph + 1..=end.paragraph)
        .collect();
    let seam = body.paragraphs[start.paragraph].runs.len();
    if let Some(last) = joined.pop() {
        let first = &mut body.paragraphs[start.paragraph];
        first.runs.extend(last.runs);
    }
    if paints.len() > end.paragraph {
        let mut joined: Vec<ParagraphPaint<'_>> =
            paints.drain(start.paragraph + 1..=end.paragraph).collect();
        if let Some(last) = joined.pop() {
            let first = &mut paints[start.paragraph];
            first.runs.extend(last.runs);
        }
    } else {
        paints.truncate(start.paragraph + 1);
    }
    join_at(body, paints, start.paragraph, seam);
}

/// The runs of paragraph `index` on both sides of run `seam` made one when both are plain
/// text in one format and one paint: the one run a source literal holding both is built as.
fn join_at(body: &mut TextBody, paints: &mut [ParagraphPaint<'_>], index: usize, seam: usize) {
    let runs = &mut body.paragraphs[index].runs;
    let Some(before) = seam.checked_sub(1) else {
        return;
    };
    if seam >= runs.len() || !takes(&runs[seam], &runs[before].properties) {
        return;
    }
    if runs[before].field_type.is_some() || runs[before].text == BREAK {
        return;
    }
    let paint = paints.get_mut(index);
    if let Some(p) = &paint
        && p.runs.get(before) != p.runs.get(seam)
    {
        return;
    }
    let tail = runs.remove(seam);
    runs[before].text.push_str(&tail.text);
    if let Some(p) = paint
        && seam < p.runs.len()
    {
        p.runs.remove(seam);
    }
}

/// The characters `from` up to `to` of paragraph `index` taken out, a run left empty dropped
/// with its paint, and a field whose printed text loses a character drawn as the text left.
fn cut(
    body: &mut TextBody,
    paints: &mut [ParagraphPaint<'_>],
    index: usize,
    from: usize,
    to: usize,
) {
    if from >= to {
        return;
    }
    let paragraph = &mut body.paragraphs[index];
    let mut paint = paints.get_mut(index);
    let mut start = 0;
    let mut r = 0;
    while r < paragraph.runs.len() {
        let run = &mut paragraph.runs[r];
        let chars: Vec<char> = run.text.chars().collect();
        let end = start + chars.len();
        let (a, b) = (from.max(start), to.min(end));
        if a < b {
            run.text = chars[..a - start]
                .iter()
                .chain(&chars[b - start..])
                .collect();
            run.field_type = None;
        }
        start = end;
        if run.text.is_empty() {
            paragraph.runs.remove(r);
            if let Some(p) = paint.as_deref_mut()
                && r < p.runs.len()
            {
                p.runs.remove(r);
            }
        } else {
            r += 1;
        }
    }
}

/// `text` written at `at` in `format`.
fn insert<'a>(
    body: &mut TextBody,
    paints: &mut Vec<ParagraphPaint<'a>>,
    at: Place,
    text: &str,
    format: &Format<'a>,
) {
    let mut place = at;
    for (n, segment) in text.split('\n').enumerate() {
        if n > 0 {
            split_paragraph(body, paints, place);
            place = Place {
                paragraph: place.paragraph + 1,
                offset: 0,
            };
        }
        for (m, piece) in segment.split('\u{b}').enumerate() {
            if m > 0 {
                put_run(body, paints, place, BREAK, format);
                place.offset += 1;
            }
            if !piece.is_empty() {
                put_text(body, paints, place, piece, format);
                place.offset += piece.chars().count();
            }
        }
    }
}

/// Whether `run` is plain text in `properties`: neither a field nor a line break.
fn takes(run: &TextRun, properties: &RunProperties) -> bool {
    run.field_type.is_none() && run.text != BREAK && run.properties == *properties
}

/// `text` (no paragraph or line break in it) written at `at`: into the plain run in its format
/// that holds the place or ends at it, else as a run of its own.
fn put_text<'a>(
    body: &mut TextBody,
    paints: &mut Vec<ParagraphPaint<'a>>,
    at: Place,
    text: &str,
    format: &Format<'a>,
) {
    let runs = &mut body.paragraphs[at.paragraph].runs;
    // The run the place is inside or ends, then the run it starts.
    let before = at
        .offset
        .checked_sub(1)
        .and_then(|b| run_of(runs, b))
        .map(|(r, k)| (r, k + 1));
    let after = run_of(runs, at.offset);
    for (r, k) in [before, after].into_iter().flatten() {
        if takes(&runs[r], &format.properties) {
            let run = &mut runs[r];
            let byte = run
                .text
                .char_indices()
                .nth(k)
                .map_or(run.text.len(), |(i, _)| i);
            run.text.insert_str(byte, text);
            return;
        }
    }
    put_run(body, paints, at, text, format);
}

/// A run of `text` in `format` put at `at`, the run holding the place split there.
fn put_run<'a>(
    body: &mut TextBody,
    paints: &mut Vec<ParagraphPaint<'a>>,
    at: Place,
    text: &str,
    format: &Format<'a>,
) {
    let index = split_run(body, paints, at);
    body.paragraphs[at.paragraph].runs.insert(
        index,
        TextRun {
            text: text.to_owned(),
            properties: format.properties.clone(),
            field_type: None,
        },
    );
    if let Some(p) = paints.get_mut(at.paragraph) {
        let paint = format.paint.clone().unwrap_or_else(|| p.end.clone());
        let at_run = index.min(p.runs.len());
        p.runs.insert(at_run, paint);
    }
}

/// The run holding the place `at` split in two there; answers the index of the run starting
/// at the place (the paragraph's run count when the place is at its end).
fn split_run(body: &mut TextBody, paints: &mut [ParagraphPaint<'_>], at: Place) -> usize {
    let runs = &mut body.paragraphs[at.paragraph].runs;
    let Some((r, k)) = run_of(runs, at.offset) else {
        return runs.len();
    };
    if k == 0 {
        return r;
    }
    let mut tail = runs[r].clone();
    let chars: Vec<char> = runs[r].text.chars().collect();
    runs[r].text = chars[..k].iter().collect();
    tail.text = chars[k..].iter().collect();
    // A field split by an edit no longer prints its own text.
    runs[r].field_type = None;
    tail.field_type = None;
    runs.insert(r + 1, tail);
    if let Some(p) = paints.get_mut(at.paragraph)
        && let Some(paint) = p.runs.get(r).cloned()
    {
        p.runs.insert(r + 1, paint);
    }
    r + 1
}

/// The paragraph of `at` split there: the runs after the place go to a new paragraph after it,
/// with the same properties and end mark.
fn split_paragraph(body: &mut TextBody, paints: &mut Vec<ParagraphPaint<'_>>, at: Place) {
    let index = split_run(body, paints, at);
    let paragraph = &mut body.paragraphs[at.paragraph];
    let tail = Paragraph {
        runs: paragraph.runs.split_off(index),
        properties: paragraph.properties.clone(),
        end_para_run_properties: paragraph.end_para_run_properties.clone(),
    };
    body.paragraphs.insert(at.paragraph + 1, tail);
    if let Some(p) = paints.get_mut(at.paragraph) {
        let tail = ParagraphPaint {
            runs: p.runs.split_off(index.min(p.runs.len())),
            end: p.end.clone(),
            bullet: p.bullet,
        };
        paints.insert(at.paragraph + 1, tail);
    }
}

#[cfg(test)]
mod tests;
