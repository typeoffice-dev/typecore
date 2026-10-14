// OOXML / OpenType identifiers are mixed-case proper nouns rather
// than code identifiers - same rationale as `mapping.rs`.
#![allow(clippy::doc_markdown)]

//! Greedy paragraph line-wrap with CJK character-boundary breaks.
//!
//! Mirrors 1:1. The algorithm:
//!
//! 1. Tokenize each run by splitting on whitespace / CJK boundaries:
//!    spaces become standalone breakable tokens, each Han, kana or
//!    Hangul character is its own token, and Latin sequences form word
//!    tokens. A run whose East Asian language is Korean sets every word
//!    whole instead, Hangul and Han alike, so an 어절 stays whole unless
//!    it cannot fit its column at all. Measured in PowerPoint 16.113 for
//!    Mac (Malgun Gothic, 16 pt, 2.2 and 3.1 inch columns): a run with no
//!    `lang`, or with `en-US`, `ja-JP`, `zh-CN` or `zh-TW`, breaks
//!    Hangul between any two syllables (`기술은필` / `요치`); `ko-KR`, or
//!    `altLang` `ko-KR`, breaks it between words. Embedded `\n` produces
//!    a `force_break` token.
//! 2. Greedy layout: append tokens until adding the next would exceed
//!    `available_width`, then break before / at the token depending on
//!    its `breakable` flag.
//! 3. Kinsoku: a break the CJK line-breaking restrictions forbid moves
//!    one position earlier, so a closing bracket never opens a line and
//!    an opening one never closes it. See [`crate::kinsoku`]. A break
//!    with no opportunity behind it moves the same way: one before a
//!    hyphen touching the character before it, and one at a run boundary
//!    inside a word.
//!    A wrapped line never opens with the whitespace it broke at.
//! 4. Empty-line + non-breakable token: split by character with
//!    `split_token_by_chars`.
//! 5. Merge consecutive same-run tokens into [`LineSegment`]s and trim
//!    trailing whitespace.
//!
//! `text-wrap` algorithm - paragraph runs to wrapped output lines.
//!
//! ## Measurer abstraction
//!
//! [`TextMeasurer`] is a minimal trait so this module can stay
//! independent of the ttf-parser-backed measurer.
//! [`crate::HeuristicTextMeasurer`] delegates to
//! [`crate::text_measure::measure_text_width`] and is the default for
//! callers that have not yet plugged in an opentype-backed measurer.

use std::collections::VecDeque;

use crate::text_model::{Paragraph, ParagraphProperties, RunProperties, TabStopAlignment};
use slideglance_units::Emu;

use crate::kinsoku::{
    EastAsianBreaking, Kinsoku, KinsokuLevel, east_asian_language, forbids_break_in_run,
    forbids_spaced_break_in_run,
};
use crate::text_measure::is_cjk_codepoint;
use crate::text_measurer::{AtomicRunBox, FontStyle, TextMeasurer};
use unicode_segmentation::UnicodeSegmentation;

/// Default font size when a run has no explicit size and no defaults
/// resolve.
pub const DEFAULT_FONT_SIZE: f64 = 18.0;

/// How far a line's measured width may exceed its column and still fit:
/// float noise only.
///
/// PowerPoint lets no line run past its column. Measured in PowerPoint
/// 16.113 for Mac, a 2.2 in box of 16 pt Yu Gothic (a 144 pt column) set
/// eight kana to a line where nine measure 148.6 pt at PowerPoint's
/// advances; the lines it keeps whole measure within the column once
/// advances are on its grid ([`crate::shaping::ADVANCE_GRID_PX`]).
const FIT_EPSILON_PX: f64 = 1e-6;

/// The room a line has in a column `width` px wide: the width on
/// PowerPoint's advance grid ([`crate::shaping::ADVANCE_GRID_PX`]),
/// rounded down, so a line whose kerning leaves it off the grid fits
/// only where the grid step it reaches into does.
///
/// Measured in PowerPoint 16.113 for Mac on the vertical probe deck
/// (`testing/corpus/decks/probes/vertical.pptx`, slides 19 to 22),
/// measures 0.05 px apart: five words of Calibri 24 pt `i`, 159 pt on
/// the grid, fit a 159 pt measure and break in one 0.05 px shorter; `the
/// frame it is set in at`, 217.78 pt with its three kerned pairs, breaks
/// in a measure 0.15 px past 217.75 pt and fits one 0.2 px past it, where
/// the grid step 217.875 pt lies, between 3.75 pt and 3.6 pt insets and
/// in `vert` boxes alike.
fn line_room(width: f64) -> f64 {
    let grid = crate::shaping::ADVANCE_GRID_PX;
    (width / grid + FIT_EPSILON_PX).floor() * grid
}

/// The narrowest column that holds a line `width` px wide: `width` on the
/// advance grid, rounded up, whose room (`line_room`) is that width
/// again. A caller that sizes a column from the words it will wrap in it
/// asks this, so the widest line stays whole when it is off the grid.
#[must_use]
pub fn column_holding(width: f64) -> f64 {
    let grid = crate::shaping::ADVANCE_GRID_PX;
    (width / grid - FIT_EPSILON_PX).ceil() * grid
}

/// Bond between a run's text fragment and its source run properties.
///
/// A wrapped line owns one or more contiguous segments. Two consecutive
/// segments always have *different* source run indices, since adjacent
/// segments from the same run are merged.
#[derive(Clone, Debug, PartialEq)]
pub struct LineSegment {
    /// Fragment text (after whitespace trimming for trailing segments).
    pub text: String,
    /// Source run properties (cloned). All fragments coming from the
    /// same run share equal `properties`.
    pub properties: RunProperties,
    /// Which run of the paragraph the fragment came from, counted from
    /// zero over the paragraph's own runs.
    ///
    /// An animation names a range of text by paragraph and run
    /// (`<p:txEl>`), so a player has to find the fragments of one run
    /// wherever wrapping put them. The properties cannot answer that:
    /// two runs set the same way are equal.
    pub source_run: usize,
    /// A tab's advance, in px: set on a segment that is one tab and
    /// nothing else, which draws no glyph and moves the pen by this much
    /// to the stop it reached. `None` on every other segment.
    pub tab_advance: Option<f64>,
}

/// One wrapped output line - an ordered list of [`LineSegment`]s.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WrappedLine {
    /// Segments in source order; concatenating their `text` yields the
    /// rendered line.
    pub segments: Vec<LineSegment>,
}

/// The box a run occupies on its own, at the size the wrap sets it in,
/// or `None` for an ordinary run measured from its characters.
fn atomic_box(
    props: &RunProperties,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> Option<AtomicRunBox> {
    measurer.atomic_run_box(
        props,
        effective_font_size(props, default_font_size, font_scale),
    )
}

/// True when the run puts something on its line: characters to draw, or
/// a box of its own that is drawn whatever the run's text holds.
///
/// A run standing in for an equation may carry an empty `mc:Fallback`,
/// and the equation still draws, so a caller that skips a paragraph or a
/// run for having no text asks this instead.
#[must_use]
pub fn run_has_content(
    run: &crate::text_model::TextRun,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> bool {
    !run.text.is_empty()
        || atomic_box(&run.properties, default_font_size, font_scale, measurer).is_some()
}

/// Wraps a paragraph's runs into lines fitting `available_width`.
///
/// `default_font_size` applies to runs with no explicit `<a:rPr @sz>`;
/// `font_scale` multiplies *every* run's font size (used by the
/// renderer's auto-fit pass). `measurer` is consulted per fragment to
/// compute its width.
///
/// Returns at least one (possibly empty) line; never returns an empty
/// `Vec`.
#[must_use]
pub fn wrap_paragraph(
    paragraph: &Paragraph,
    available_width: f64,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> Vec<WrappedLine> {
    wrap_paragraph_with_chain(
        paragraph,
        available_width,
        default_font_size,
        font_scale,
        measurer,
        &|_| None,
    )
}

/// Like [`wrap_paragraph`] but accepts a per-run `font-family` chain
/// resolver so browser-backed measurers receive the same chain string
/// that the renderer will emit on the SVG `<text>` element (KDD-15).
///
/// The resolver is called once per run; returning `None` is equivalent
/// to using the run's raw `font_family` / `font_family_ea` (current
/// behavior of [`wrap_paragraph`]). The chain - when supplied - /// overrides the raw names for the wasm canvas measurement path,
/// preventing wrap drift between measurement and SVG render.
#[must_use]
pub fn wrap_paragraph_with_chain(
    paragraph: &Paragraph,
    available_width: f64,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
    chain_for_run: &dyn Fn(&RunProperties) -> Option<String>,
) -> Vec<WrappedLine> {
    wrap_paragraph_with_first_line(
        paragraph,
        &WrapColumn::new(available_width),
        default_font_size,
        font_scale,
        measurer,
        chain_for_run,
    )
}

/// The column a paragraph wraps in.
#[derive(Clone, Debug, PartialEq)]
pub struct WrapColumn {
    /// The width every line after the first wraps to, in px.
    pub width: f64,
    /// The first line's width. A paragraph whose bullet overruns its
    /// hanging indent starts its first line at the next default tab stop
    /// rather than at the left margin, the way `PowerPoint` lays it out, so
    /// that line has less room than the lines under it.
    pub first_line_width: f64,
    /// The characters that may not open or close a line: the deck's own
    /// `<p:kinsoku>` sets when it states them, else the default tables at
    /// the level its `<p:presentation @strictFirstAndLastChars>` names.
    /// The constructors take the schema default, so a caller that does
    /// not carry the deck's answer breaks lines the way every caller did
    /// before the element was read.
    pub kinsoku: Kinsoku,
    /// How far in from the inset the lines after the first start, in px:
    /// the paragraph's `marL`. A tab moves the pen to the next stop
    /// measured from the inset, so where the line starts decides how far
    /// the stop is.
    pub line_start: f64,
    /// Where the first line starts, measured the same way: `marL` moved
    /// by the indent or by the bullet's push.
    pub first_line_start: f64,
}

impl WrapColumn {
    /// A column of `width`, every line the same width. No line runs past
    /// it, whatever room the shape around it leaves.
    #[must_use]
    pub fn new(width: f64) -> Self {
        Self {
            width,
            first_line_width: width,
            kinsoku: Kinsoku::level(KinsokuLevel::Strict),
            line_start: 0.0,
            first_line_start: 0.0,
        }
    }

    /// The same column, breaking lines on the characters `rules` names.
    #[must_use]
    pub fn with_kinsoku(mut self, rules: &Kinsoku) -> Self {
        self.kinsoku = rules.clone();
        self
    }
}

/// Like [`wrap_paragraph_with_chain`], in a [`WrapColumn`]: a first line of
/// its own width, and a box the lines stay inside.
#[must_use]
pub fn wrap_paragraph_with_first_line(
    paragraph: &Paragraph,
    column: &WrapColumn,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
    chain_for_run: &dyn Fn(&RunProperties) -> Option<String>,
) -> Vec<WrappedLine> {
    if paragraph.runs.is_empty()
        || !paragraph
            .runs
            .iter()
            .any(|r| run_has_content(r, default_font_size, font_scale, measurer))
    {
        return vec![WrappedLine::default()];
    }

    let safe_width = line_room(column.width).max(1.0);
    let break_words = paragraph.properties.latin_line_break.unwrap_or(false);
    let breaks = WordBreaks {
        inside_latin_words: break_words,
        east_asian_words_whole: paragraph.properties.east_asian_line_break == Some(false),
    };
    let mut tokens = tokenize_runs(
        &paragraph.runs,
        breaks,
        default_font_size,
        font_scale,
        measurer,
        chain_for_run,
    );
    mark_no_break_before(&mut tokens, &paragraph.runs, &column.kinsoku, breaks);
    if tokens.is_empty() {
        return vec![WrappedLine::default()];
    }

    // The width of the start of a token, measured as the token was.
    let prefix_width = |token: &Token, text: &str| -> f64 {
        paragraph.runs.get(token.run_index).map_or(0.0, |run| {
            text_width(
                run,
                text,
                default_font_size,
                font_scale,
                measurer,
                chain_for_run,
            )
        })
    };
    layout_tokens_into_lines(
        tokens,
        &paragraph.runs,
        safe_width,
        line_room(column.first_line_width).max(1.0),
        &column.kinsoku,
        paragraph.properties.hanging_punctuation.unwrap_or(true),
        &TabRuler::new(&paragraph.properties),
        (column.first_line_start, column.line_start),
        default_font_size,
        font_scale,
        measurer,
        chain_for_run,
        &prefix_width,
    )
}

// The flags are independent properties of one token, not states of a
// machine: a hard break, a break point, a line a token may not open, and
// a run that measures itself can each be set without the others. Folding
// them into an enum would have to enumerate the combinations.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug)]
struct Token {
    text: String,
    run_index: usize,
    width: f64,
    breakable: bool,
    force_break: bool,
    /// A line may not open with this token: a kinsoku rule binds it to
    /// what precedes it (see [`crate::kinsoku`]), or no break
    /// opportunity lies before it ([`glued_at`]). Set by
    /// [`mark_no_break_before`] once the whole token list is known, and read by
    /// [`honour_kinsoku`] at every break point.
    no_break_before: bool,
    /// The token is a whole run that measures itself, an equation for
    /// one. Its `width` is the box the run answered and not a
    /// measurement of `text`, it is never split by character, and it
    /// keeps its segment even when `text` is empty.
    atomic: bool,
}

/// The empty token that ends a line where the author broke it.
fn force_break_token(run_index: usize) -> Token {
    Token {
        text: String::new(),
        run_index,
        width: 0.0,
        breakable: true,
        force_break: true,
        no_break_before: false,
        atomic: false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FragmentKind {
    Latin,
    Cjk,
    Space,
}

/// Where a paragraph's words may break, as its own properties say.
#[derive(Clone, Copy)]
struct WordBreaks {
    /// `latinLnBrk`: a break may fall inside a word, before any of its
    /// characters.
    inside_latin_words: bool,
    /// `eaLnBrk="0"`: an unspaced stretch of East Asian text is a word,
    /// set whole as a Korean run sets its 어절, rather than broken
    /// between any two of its characters. ECMA-376 Part 1, 21.1.2.2.7:
    /// the attribute says whether an East Asian word may be broken in
    /// half and wrapped to the next line. It applies to Chinese,
    /// Japanese and Korean text alike (CJK equality); a word wider than
    /// the column is still split by character.
    east_asian_words_whole: bool,
}

fn tokenize_runs(
    runs: &[crate::text_model::TextRun],
    breaks: WordBreaks,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
    chain_for_run: &dyn Fn(&RunProperties) -> Option<String>,
) -> Vec<Token> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut is_first = true;

    for (run_index, run) in runs.iter().enumerate() {
        // A run that measures itself is one token, whatever its text
        // says: an equation is drawn as a unit, so the wrap decides
        // where it goes and never where it splits. Its fallback text
        // rides along so a reader that refuses the markup still has the
        // characters to draw.
        if let Some(own) = atomic_box(&run.properties, default_font_size, font_scale, measurer) {
            tokens.push(Token {
                text: run.text.clone(),
                run_index,
                width: own.advance,
                // The token is not itself a break point, only something
                // a break may fall before, so whitespace pushed down
                // with it belongs to the line it came from.
                breakable: false,
                force_break: false,
                no_break_before: false,
                atomic: true,
            });
            is_first = false;
            continue;
        }

        if run.text.is_empty() {
            continue;
        }

        if run.text.contains('\n') {
            for (pi, part) in run.text.split('\n').enumerate() {
                if pi > 0 {
                    tokens.push(force_break_token(run_index));
                    is_first = false;
                }
                if part.is_empty() {
                    continue;
                }
                tokenize_run_part(
                    part,
                    run,
                    run_index,
                    breaks,
                    default_font_size,
                    font_scale,
                    measurer,
                    chain_for_run,
                    &mut tokens,
                    &mut is_first,
                );
            }
            continue;
        }

        tokenize_run_part(
            &run.text,
            run,
            run_index,
            breaks,
            default_font_size,
            font_scale,
            measurer,
            chain_for_run,
            &mut tokens,
            &mut is_first,
        );
    }

    tokens
}

#[allow(clippy::too_many_arguments)] // Inline tokenizer scope needs all of these together.
fn tokenize_run_part(
    part: &str,
    run: &crate::text_model::TextRun,
    run_index: usize,
    breaks: WordBreaks,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
    chain_for_run: &dyn Fn(&RunProperties) -> Option<String>,
    tokens: &mut Vec<Token>,
    is_first: &mut bool,
) {
    let font_size = effective_font_size(&run.properties, default_font_size, font_scale);
    let style = FontStyle {
        bold: run.properties.bold.unwrap_or(false),
        italic: run.properties.italic.unwrap_or(false),
    };
    let chain = chain_for_run(&run.properties);
    let chain_ref = chain.as_deref();

    // A Korean run breaks between words only: an unspaced stretch of
    // ideographs or kana is a word as a Hangul one is (measured in
    // PowerPoint, see `EastAsianBreaking`). A paragraph stating
    // `eaLnBrk="0"` sets every script's words whole that way.
    let words_whole = breaks.east_asian_words_whole
        || EastAsianBreaking::of_language(east_asian_language(
            run.properties.lang.as_deref(),
            run.properties.alt_lang.as_deref(),
        )) == EastAsianBreaking::Korean;
    let fragments = split_text_into_fragments_in(part, words_whole);
    let measure = |text: &str| {
        tracked_run_width(measurer, text, font_size, style, &run.properties, chain_ref)
    };
    // A paragraph that may break inside a word (`latinLnBrk`) offers a
    // break before every character of it: each grapheme is a token of its
    // own, as each ideograph is. Each takes its step within the word as
    // the word is drawn, so a kerned pair keeps its kerning in the line's
    // length: PowerPoint set `resize to the text in` (tdf160487, Calibri
    // 24 pt, kerned from 12 pt) in a column its unkerned width overran.
    let mut fragments_with_widths: Vec<(String, bool, f64)> = Vec::new();
    for (fragment, breakable) in fragments {
        if !breaks.inside_latin_words || is_space_only(&fragment) {
            let width = measure(&fragment);
            fragments_with_widths.push((fragment, breakable, width));
            continue;
        }
        let steps = grapheme_steps(&fragment, &measure, |word| {
            clamped_char_advances(measurer, word, font_size, style, &run.properties, chain_ref)
                .unwrap_or_else(|| {
                    measurer
                        .measure_run_advances(word, font_size, style, &run.properties, chain_ref)
                        .into_iter()
                        .zip(word.chars())
                        .map(|(advance, ch)| {
                            advance + tracking_px(ch.encode_utf8(&mut [0; 4]), &run.properties)
                        })
                        .collect()
                })
        });
        for (i, (grapheme, width)) in steps.into_iter().enumerate() {
            fragments_with_widths.push((grapheme, breakable || i > 0, width));
        }
    }
    for (fragment, breakable, width) in fragments_with_widths {
        tokens.push(Token {
            text: fragment,
            run_index,
            width,
            breakable: !*is_first && breakable,
            force_break: false,
            no_break_before: false,
            atomic: false,
        });
        *is_first = false;
    }
}

/// `word`'s graphemes, each with its step as the whole word is drawn: the
/// per-character advances `advances` answers for the word, summed over
/// each grapheme's characters. Where `advances` does not answer one entry
/// per character, each grapheme is measured alone by `measure`.
fn grapheme_steps(
    word: &str,
    measure: &dyn Fn(&str) -> f64,
    advances: impl FnOnce(&str) -> Vec<f64>,
) -> Vec<(String, f64)> {
    let per_char = advances(word);
    if per_char.len() != word.chars().count() {
        return word
            .graphemes(true)
            .map(|g| (g.to_string(), measure(g)))
            .collect();
    }
    let mut steps = per_char.into_iter();
    word.graphemes(true)
        .map(|g| {
            let width = steps.by_ref().take(g.chars().count()).sum();
            (g.to_string(), width)
        })
        .collect()
}

fn effective_font_size(props: &RunProperties, default_font_size: f64, font_scale: f64) -> f64 {
    match props.font_size {
        Some(pt) if pt.0 > 0.0 => pt.0 * font_scale,
        _ => default_font_size,
    }
}

/// Splits `text` into fragments + their per-fragment `breakable` flag.
///
/// - Whitespace runs become a `Space` fragment.
/// - Each CJK code point becomes its own fragment.
/// - Latin (and any other non-CJK non-whitespace) runs together as one
///   word fragment.
/// - CJK punctuation is a fragment of its own, beside a Latin word as
///   beside an ideograph: whether a break before or after it is allowed
///   is the kinsoku rules' question, and a mark that may hang must be a
///   fragment to hang. Measured in PowerPoint 16.113 for Mac: a `ja-JP`
///   run hung the `、` of `25 ℃、` past its column, and a run naming no
///   East Asian language opened the next line on it.
#[cfg(test)]
fn split_text_into_fragments(text: &str) -> Vec<(String, bool)> {
    split_text_into_fragments_in(text, false)
}

/// [`split_text_into_fragments`], with every non-whitespace character a
/// word character when `words_whole`, as a Korean run sets its text: no
/// ideograph, kana, Hangul or mark then stands as a fragment of its own.
fn split_text_into_fragments_in(text: &str, words_whole: bool) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut current = String::new();
    let mut current_kind: Option<FragmentKind> = None;

    for ch in text.chars() {
        let cp = ch as u32;
        if ch == '\t' {
            // A tab is a token of its own: its advance is the distance to
            // a stop, which no neighbouring space shares.
            if !current.is_empty() {
                let breakable =
                    matches!(current_kind, Some(FragmentKind::Cjk | FragmentKind::Space));
                out.push((std::mem::take(&mut current), breakable));
            }
            out.push(("\t".to_owned(), true));
            current_kind = Some(FragmentKind::Space);
        } else if is_whitespace(cp) {
            if !current.is_empty() && current_kind != Some(FragmentKind::Space) {
                let breakable = matches!(current_kind, Some(FragmentKind::Cjk));
                out.push((std::mem::take(&mut current), breakable));
            }
            current_kind = Some(FragmentKind::Space);
            current.push(ch);
        } else if is_cjk_codepoint(cp) && !words_whole {
            if !current.is_empty() {
                let breakable =
                    matches!(current_kind, Some(FragmentKind::Cjk | FragmentKind::Space));
                out.push((std::mem::take(&mut current), breakable));
            }
            // Each CJK code point is its own breakable fragment.
            out.push((ch.to_string(), true));
            current_kind = Some(FragmentKind::Cjk);
            current.clear();
        } else {
            // Latin and other non-CJK non-whitespace, and every character
            // of a Korean run, which sets its words whole.
            if !current.is_empty() && current_kind != Some(FragmentKind::Latin) {
                let breakable = matches!(current_kind, Some(FragmentKind::Space));
                out.push((std::mem::take(&mut current), breakable));
            }
            current_kind = Some(FragmentKind::Latin);
            current.push(ch);
        }
    }

    if !current.is_empty() {
        let breakable = matches!(current_kind, Some(FragmentKind::Space | FragmentKind::Cjk));
        out.push((current, breakable));
    }

    out
}

/// Whether `token` is a tab, which the tokenizer always makes a token of
/// its own.
fn is_tab(token: &Token) -> bool {
    token.text == "\t"
}

/// A paragraph's tab stops in px from the inset, in order, and the
/// spacing of the default stops that follow them.
///
/// A right-to-left paragraph measures its stops from the right inset
/// and lays its line from the right, so every distance here runs from
/// the line's start edge. Its stated stops keep their physical sides:
/// the text after a left stop has its left edge on the stop and the
/// text after a right stop its right edge, which in a right-to-left line
/// are the far and the near side. A default stop takes the text's near
/// (right) edge, as it takes the left edge in a left-to-right line, and
/// a decimal stop puts the left edge of the separator on it. Measured in
/// `PowerPoint` 16 on `AB<tab>CD` at 18 pt in a right-aligned `rtl="1"`
/// paragraph, saved as PDF: a left stop 72 pt in put `CD` at 72 to 46 pt
/// from the right edge, a right stop at 98 to 72, a centred one at 85 to
/// 59, a default stop of 36 pt `CD`'s right edge at 36, and a decimal
/// stop the dot of `1.5` at 72.
pub(crate) struct TabRuler {
    stops: Vec<(f64, TabStopAlignment)>,
    default_spacing: f64,
    rtl: bool,
}

/// Where the text after a tab sits against its stop, along the line's
/// direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TabPlacement {
    /// The text's near edge, the one the line starts from, is on the stop.
    Near,
    /// The text's far edge is on the stop.
    Far,
    /// The text is centred on the stop.
    Centre,
    /// The left edge of the text's decimal separator is on the stop, or,
    /// with no separator, the text's right edge.
    Decimal,
}

impl TabRuler {
    /// `PowerPoint`'s default stop spacing where nothing names one: an
    /// inch.
    const DEFAULT_SPACING_PX: f64 = 96.0;

    pub(crate) fn new(props: &ParagraphProperties) -> Self {
        let mut stops: Vec<(f64, TabStopAlignment)> = props
            .tab_stops
            .iter()
            .map(|stop| (stop.position.to_pixels(), stop.alignment))
            .collect();
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        let default_spacing = props
            .default_tab_size
            .map(Emu::to_pixels)
            .filter(|px| *px > 0.0)
            .unwrap_or(Self::DEFAULT_SPACING_PX);
        Self {
            stops,
            default_spacing,
            rtl: props.rtl,
        }
    }

    /// How far a tab standing at `pos` moves the pen while its line is
    /// still filling. A stop taking the text's near edge has its advance
    /// known where the tab stands; the other placements depend on what
    /// follows, so they take no room until [`finish_line`] settles them.
    fn provisional_advance(&self, pos: f64) -> f64 {
        match self.next_stop(pos) {
            (stop, TabPlacement::Near) => stop - pos,
            _ => 0.0,
        }
    }

    /// The first stop past `pos`: a stated one where one lies further
    /// on, else the next default stop, which takes the text's near edge.
    fn next_stop(&self, pos: f64) -> (f64, TabPlacement) {
        const EPSILON: f64 = 0.01;
        if let Some((at, alignment)) = self.stops.iter().find(|(at, _)| *at > pos + EPSILON) {
            let placement = match (alignment, self.rtl) {
                (TabStopAlignment::L, false) | (TabStopAlignment::R, true) => TabPlacement::Near,
                (TabStopAlignment::R, false) | (TabStopAlignment::L, true) => TabPlacement::Far,
                (TabStopAlignment::Ctr, _) => TabPlacement::Centre,
                (TabStopAlignment::Dec, _) => TabPlacement::Decimal,
            };
            return (*at, placement);
        }
        let steps = ((pos + EPSILON) / self.default_spacing).floor() + 1.0;
        (steps * self.default_spacing, TabPlacement::Near)
    }
}

/// Settles every tab of a finished line at its stop and returns the
/// line's segments. A right stop ends the text after it at the stop, a
/// centred one centres it there, and a decimal one puts the left edge
/// of the text's first decimal separator on it, or ends the text there
/// when it holds none; the text after a tab runs to the next tab or the
/// line's end, without the spaces a break left there. `prefix_width`
/// measures the part of a token before its separator.
fn finish_line(
    line: &mut [Token],
    runs: &[crate::text_model::TextRun],
    line_start: f64,
    ruler: &TabRuler,
    prefix_width: &dyn Fn(&Token, &str) -> f64,
) -> Vec<LineSegment> {
    let mut pos = line_start;
    for i in 0..line.len() {
        if is_tab(&line[i]) {
            let (stop, placement) = ruler.next_stop(pos);
            let run: Vec<&Token> = line[i + 1..].iter().take_while(|t| !is_tab(t)).collect();
            let reaches_end = i + 1 + run.len() == line.len();
            let kept = if reaches_end {
                run.iter()
                    .rposition(|t| t.atomic || !is_space_only(&t.text))
                    .map_or(0, |last| last + 1)
            } else {
                run.len()
            };
            let follow: f64 = run[..kept].iter().map(|t| t.width).sum();
            line[i].width = match placement {
                TabPlacement::Near => stop - pos,
                TabPlacement::Centre => (stop - pos - follow / 2.0).max(0.0),
                TabPlacement::Far => (stop - pos - follow).max(0.0),
                TabPlacement::Decimal => {
                    let before = before_decimal_separator(&run[..kept], runs, prefix_width)
                        .unwrap_or(follow);
                    // A number reads left to right in either direction,
                    // so in a right-to-left line the part before the
                    // separator lies on the far side of the stop.
                    let near = if ruler.rtl { follow - before } else { before };
                    (stop - pos - near).max(0.0)
                }
            };
        }
        pos += line[i].width;
    }
    line_segments(line, runs)
}

/// The width of `text` set in `run`'s properties, measured as a token of
/// the run is.
fn text_width(
    run: &crate::text_model::TextRun,
    text: &str,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
    chain_for_run: &dyn Fn(&RunProperties) -> Option<String>,
) -> f64 {
    if text.is_empty() {
        return 0.0;
    }
    let font_size = effective_font_size(&run.properties, default_font_size, font_scale);
    let style = FontStyle {
        bold: run.properties.bold.unwrap_or(false),
        italic: run.properties.italic.unwrap_or(false),
    };
    let chain = chain_for_run(&run.properties);
    tracked_run_width(
        measurer,
        text,
        font_size,
        style,
        &run.properties,
        chain.as_deref(),
    )
}

/// The width of the text in `run` before its first decimal separator, or
/// `None` when it holds none. Each character is judged in the language
/// of its own run, as `PowerPoint` does: `1` in an `en-US` run followed
/// by `,5` in a `de-DE` one aligns on the comma.
fn before_decimal_separator(
    run: &[&Token],
    runs: &[crate::text_model::TextRun],
    prefix_width: &dyn Fn(&Token, &str) -> f64,
) -> Option<f64> {
    let mut width = 0.0;
    for token in run {
        if !token.atomic {
            let lang = runs
                .get(token.run_index)
                .and_then(|r| r.properties.lang.as_deref());
            if let Some((at, _)) = token
                .text
                .char_indices()
                .find(|(_, ch)| crate::decimal::is_decimal_separator(*ch, lang))
            {
                return Some(width + prefix_width(token, &token.text[..at]));
            }
        }
        width += token.width;
    }
    None
}

/// Whether `text` is one closing punctuation mark that hangs past the
/// end of a line in a run whose East Asian language is `language`
/// ([`EastAsianBreaking::hangs`]).
fn hangs(text: &str, language: Option<&str>) -> bool {
    let mut chars = text.chars();
    let (Some(ch), None) = (chars.next(), chars.next()) else {
        return false;
    };
    EastAsianBreaking::of_language(language).hangs(ch)
}

/// Whether `token` ends in a mark that hangs past the column
/// ([`EastAsianBreaking::hangs`]) while the rest of it fits in `room`.
/// A token that is the mark alone hangs only after something on its line.
fn hangs_at_end(
    token: &Token,
    room: f64,
    line_has_text: bool,
    language: Option<&str>,
    prefix_width: &dyn Fn(&Token, &str) -> f64,
) -> bool {
    let Some((at, mark)) = token.text.char_indices().next_back() else {
        return false;
    };
    if !EastAsianBreaking::of_language(language).hangs(mark) {
        return false;
    }
    if at == 0 {
        return line_has_text;
    }
    let rest = &token.text[..at];
    !is_space_only(rest) && prefix_width(token, rest) <= room
}

fn is_whitespace(cp: u32) -> bool {
    matches!(cp, 0x20 | 0x09 | 0x0A | 0x0D)
}

fn is_space_only(text: &str) -> bool {
    text.chars().all(|c| is_whitespace(c as u32))
}

#[allow(clippy::too_many_arguments)]
fn split_token_by_chars(
    token: &Token,
    runs: &[crate::text_model::TextRun],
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
fn line_segments(tokens: &[Token], runs: &[crate::text_model::TextRun]) -> Vec<LineSegment> {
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

fn trim_trailing_spaces(mut segments: Vec<LineSegment>, atomic: &[bool]) -> Vec<LineSegment> {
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
fn mark_no_break_before(
    tokens: &mut [Token],
    runs: &[crate::text_model::TextRun],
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
fn glued_at(
    tokens: &[Token],
    runs: &[crate::text_model::TextRun],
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
fn spaced_at(tokens: &[Token], index: usize) -> bool {
    let is_space = |t: &Token| !t.atomic && !t.text.is_empty() && is_space_only(&t.text);
    tokens.get(index).is_some_and(is_space) || tokens[..index].last().is_some_and(is_space)
}

/// The East Asian language of the run at `index`, as the rules read it.
fn run_language(runs: &[crate::text_model::TextRun], index: usize) -> Option<&str> {
    let properties = &runs.get(index)?.properties;
    east_asian_language(properties.lang.as_deref(), properties.alt_lang.as_deref())
}

/// Last character before the break at `index`, skipping whitespace and
/// stopping at a hard break.
fn preceding_char(tokens: &[Token], index: usize) -> Option<char> {
    tokens[..index]
        .iter()
        .rev()
        .take_while(|t| !t.force_break)
        .find(|t| !t.atomic && !t.text.is_empty() && !is_space_only(&t.text))
        .and_then(|t| t.text.chars().last())
}

/// First character after the break at `index`, skipping whitespace and
/// stopping at a hard break.
fn following_char(tokens: &[Token], index: usize) -> Option<char> {
    tokens[index..]
        .iter()
        .take_while(|t| !t.force_break)
        .find(|t| !t.atomic && !t.text.is_empty() && !is_space_only(&t.text))
        .and_then(|t| t.text.chars().next())
}

/// Number of tokens on a line that are not pure whitespace. A run that
/// measures itself counts whatever its text holds: what it puts on the
/// line is drawn from its properties.
fn content_token_count(line: &[Token]) -> usize {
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
fn honour_kinsoku(line: &mut Vec<Token>, next: &mut Vec<Token>, consume_space: bool) {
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
fn keep_all_but_last(
    split: Vec<Vec<Token>>,
    lines: &mut Vec<WrappedLine>,
    runs: &[crate::text_model::TextRun],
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
#[allow(clippy::too_many_arguments)]
fn layout_tokens_into_lines(
    tokens: Vec<Token>,
    runs: &[crate::text_model::TextRun],
    available_width: f64,
    first_line_width: f64,
    kinsoku: &Kinsoku,
    hanging: bool,
    ruler: &TabRuler,
    (first_start, rest_start): (f64, f64),
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
    chain_for_run: &dyn Fn(&RunProperties) -> Option<String>,
    prefix_width: &dyn Fn(&Token, &str) -> f64,
) -> Vec<WrappedLine> {
    if tokens.is_empty() {
        return vec![WrappedLine::default()];
    }

    let tolerance = FIT_EPSILON_PX;
    let mut lines: Vec<WrappedLine> = Vec::new();
    let mut current_line: Vec<Token> = Vec::new();
    let mut current_width = 0.0_f64;
    // A paragraph whose last token is a forced break ends on an empty
    // line: measured in PowerPoint for Mac 16.113, `<a:r/><a:br/>`,
    // `<a:r>x</a:r><a:br/>` and a lone `<a:br/>` each took two lines
    // between the paragraphs around them, as `x<a:br/>y` does.
    let ends_on_break = tokens.last().is_some_and(|t| t.force_break);
    let mut queue: VecDeque<Token> = tokens.into();
    // Whether the line being filled was opened by a wrap, rather than by
    // the paragraph's start or the author's own break. Whitespace at a
    // wrap belongs to the line it ends, so such a line never opens with
    // it, whichever branch below decided the break: a mark that hangs
    // ends its line before the space after it is read.
    let mut opened_by_wrap = false;

    while let Some(mut token) = queue.pop_front() {
        if opened_by_wrap && current_line.is_empty() && is_break_space(&token) {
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
            token.width = ruler.provisional_advance(line_start + current_width);
        }
        let fits = current_width + token.width <= line_width + tolerance;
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
                line_width + tolerance - current_width,
                !current_line.is_empty(),
                run_language(runs, token.run_index),
                prefix_width,
            );
        if token.force_break || hangs_here {
            opened_by_wrap = !token.force_break;
            if hangs_here {
                current_line.push(token);
            }
            let segments = finish_line(&mut current_line, runs, line_start, ruler, prefix_width);
            lines.push(WrappedLine { segments });
            current_line.clear();
            current_width = 0.0;
        } else if fits {
            current_width += token.width;
            current_line.push(token);
        } else if current_line.is_empty() {
            // Empty line + 1 token won't fit. A run that measures
            // itself is drawn as one unit, so it takes the line on its
            // own and overhangs the column rather than breaking; every
            // other token force-char-splits, and whitespace is skipped.
            if token.atomic {
                current_width = token.width;
                current_line.push(token);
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
            opened_by_wrap |= split.len() > 1;
            (current_line, current_width) = keep_all_but_last(split, &mut lines, runs);
        } else {
            // The token does not fit. Break before it - or at it when it
            // is a space, which `honour_kinsoku` then drops - after
            // moving the break earlier wherever a kinsoku rule forbids
            // it at this position.
            let consume_space = token.breakable;
            let mut next = vec![token];
            honour_kinsoku(&mut current_line, &mut next, consume_space);
            opened_by_wrap = true;
            let segments = finish_line(&mut current_line, runs, line_start, ruler, prefix_width);
            if !segments.is_empty() {
                lines.push(WrappedLine { segments });
            }
            // A word wider than the whole column opens the next line and
            // is broken by character there, as it is when it opens a
            // paragraph: taken back to the queue, it meets an empty line.
            if let [only] = next.as_slice()
                && !only.atomic
                && !is_space_only(&only.text)
                && only.width > available_width + tolerance
            {
                current_line.clear();
                current_width = 0.0;
                queue.push_front(next.remove(0));
                continue;
            }
            current_width = next.iter().map(|t| t.width).sum();
            current_line = next;
        }
    }

    let line_start = [rest_start, first_start][usize::from(lines.is_empty())];
    let last = ParagraphEnd {
        ends_on_break,
        line_start,
    };
    last.close(lines, current_line, runs, ruler, prefix_width)
}

/// How the paragraph's last line closes: whether the author's own break
/// ended it, and where a line still being filled starts.
struct ParagraphEnd {
    ends_on_break: bool,
    line_start: f64,
}

impl ParagraphEnd {
    /// `lines` with the line still being filled finished after them, and
    /// the empty line a closing forced break leaves; one empty line where
    /// nothing was set.
    fn close(
        &self,
        mut lines: Vec<WrappedLine>,
        mut current_line: Vec<Token>,
        runs: &[crate::text_model::TextRun],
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
                lines.push(WrappedLine { segments });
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
fn is_break_space(token: &Token) -> bool {
    !token.atomic && !token.force_break && is_space_only(&token.text)
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::text_model::{BulletFollowsText, ParagraphAlignment, ParagraphProperties, TextRun};
    use slideglance_units::Pt;

    use crate::text_measurer::HeuristicTextMeasurer;

    use super::*;

    fn make_run_props(font_size_pt: f64) -> RunProperties {
        RunProperties {
            font_size: Some(Pt(font_size_pt)),
            ..RunProperties::default()
        }
    }

    fn make_run_props_bold(font_size_pt: f64, bold: bool) -> RunProperties {
        RunProperties {
            font_size: Some(Pt(font_size_pt)),
            bold: Some(bold),
            ..RunProperties::default()
        }
    }

    /// The language a CJK sample is written in, for a case that states
    /// the East Asian rules of its script: Hangul is `ko-KR`, kana
    /// `ja-JP`, Han with a traditional form `zh-TW` and other Han
    /// `zh-CN`. PowerPoint applies no East Asian rule to a run naming no
    /// East Asian language, so a case about the rules names one.
    pub(crate) fn cjk_language_of(text: &str) -> Option<String> {
        const TRADITIONAL: &str = "擇畫範圍鈕設儲這會議錄審發數檢體傷過隻懶驗換繁臺灣襲歷經長時間";
        let has = |range: std::ops::RangeInclusive<char>| text.chars().any(|c| range.contains(&c));
        let tag = if has('\u{AC00}'..='\u{D7AF}') {
            "ko-KR"
        } else if has('\u{3040}'..='\u{30FF}') {
            "ja-JP"
        } else if text.chars().any(|c| TRADITIONAL.contains(c)) {
            "zh-TW"
        } else if has('\u{4E00}'..='\u{9FFF}') {
            "zh-CN"
        } else {
            return None;
        };
        Some(tag.to_string())
    }

    pub(crate) fn make_paragraph_with_props(texts: &[&str], props: &RunProperties) -> Paragraph {
        Paragraph {
            runs: texts
                .iter()
                .map(|t| TextRun {
                    text: (*t).to_string(),
                    properties: props.clone(),
                    field_type: None,
                })
                .collect(),
            properties: ParagraphProperties {
                hanging_punctuation: None,
                latin_line_break: None,
                east_asian_line_break: None,
                alignment: Some(ParagraphAlignment::L),
                line_spacing: None,
                line_spacing_points: None,
                space_before: None,
                space_after: None,
                level: 0,
                bullet: None,
                bullet_font: None,
                bullet_size_pct: None,
                bullet_follows_text: BulletFollowsText::default(),
                margin_left: None,
                indent: None,
                tab_stops: Vec::new(),
                default_tab_size: None,
                rtl: false,
                bullet_size_points: None,
                font_alignment: None,
                margin_right: None,
                default_run_properties: None,
            },
            end_para_run_properties: None,
        }
    }

    fn make_paragraph(texts: &[&str]) -> Paragraph {
        make_paragraph_with_props(texts, &make_run_props(18.0))
    }

    fn measurer() -> HeuristicTextMeasurer {
        HeuristicTextMeasurer
    }

    fn line_text(line: &WrappedLine) -> String {
        line.segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<String>()
    }

    fn all_text(lines: &[WrappedLine]) -> String {
        lines.iter().map(line_text).collect::<String>()
    }

    // -- Wrapping behavior tests -----------------------------------------------

    #[test]
    fn short_text_does_not_wrap() {
        let p = make_paragraph(&["Hi"]);
        let lines = wrap_paragraph(&p, 500.0, 18.0, 1.0, &measurer());
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].segments.len(), 1);
        assert_eq!(lines[0].segments[0].text, "Hi");
    }

    #[test]
    fn long_english_wraps_on_word_boundaries() {
        let p = make_paragraph(&["The quick brown fox jumps over the lazy dog"]);
        let lines = wrap_paragraph(&p, 100.0, 18.0, 1.0, &measurer());
        assert!(lines.len() > 1);
        for line in &lines {
            assert!(!line.segments.is_empty());
        }
    }

    #[test]
    fn long_cjk_wraps_on_character_boundaries() {
        let p = make_paragraph(&["本日は晴天なり今日もいい天気です"]);
        let lines = wrap_paragraph(&p, 100.0, 18.0, 1.0, &measurer());
        assert!(lines.len() > 1);
    }

    #[test]
    fn empty_paragraph_returns_one_empty_line() {
        let p = make_paragraph(&[]);
        let lines = wrap_paragraph(&p, 500.0, 18.0, 1.0, &measurer());
        assert_eq!(lines.len(), 1);
        assert!(lines[0].segments.is_empty());
    }

    #[test]
    fn empty_text_run_returns_one_empty_line() {
        let p = make_paragraph(&[""]);
        let lines = wrap_paragraph(&p, 500.0, 18.0, 1.0, &measurer());
        assert_eq!(lines.len(), 1);
        assert!(lines[0].segments.is_empty());
    }

    #[test]
    fn multiple_runs_preserved_in_segments() {
        let bold = make_run_props_bold(18.0, true);
        let normal = make_run_props_bold(18.0, false);
        let p = Paragraph {
            runs: vec![
                TextRun {
                    text: "Bold ".to_string(),
                    properties: bold,
                    field_type: None,
                },
                TextRun {
                    text: "Normal".to_string(),
                    properties: normal,
                    field_type: None,
                },
            ],
            properties: ParagraphProperties {
                hanging_punctuation: None,
                latin_line_break: None,
                east_asian_line_break: None,
                alignment: Some(ParagraphAlignment::L),
                line_spacing: None,
                line_spacing_points: None,
                space_before: None,
                space_after: None,
                level: 0,
                bullet: None,
                bullet_font: None,
                bullet_size_pct: None,
                bullet_follows_text: BulletFollowsText::default(),
                margin_left: None,
                indent: None,
                tab_stops: Vec::new(),
                default_tab_size: None,
                rtl: false,
                bullet_size_points: None,
                font_alignment: None,
                margin_right: None,
                default_run_properties: None,
            },
            end_para_run_properties: None,
        };
        let lines = wrap_paragraph(&p, 500.0, 18.0, 1.0, &measurer());
        assert_eq!(lines.len(), 1);
        assert_eq!(line_text(&lines[0]), "Bold Normal");
    }

    #[test]
    fn bold_normal_runs_wrap_across_boundaries() {
        let bold = make_run_props_bold(18.0, true);
        let normal = make_run_props_bold(18.0, false);
        let p = Paragraph {
            runs: vec![
                TextRun {
                    text: "First part is bold and ".to_string(),
                    properties: bold,
                    field_type: None,
                },
                TextRun {
                    text: "second part is normal text".to_string(),
                    properties: normal,
                    field_type: None,
                },
            ],
            properties: ParagraphProperties {
                hanging_punctuation: None,
                latin_line_break: None,
                east_asian_line_break: None,
                alignment: Some(ParagraphAlignment::L),
                line_spacing: None,
                line_spacing_points: None,
                space_before: None,
                space_after: None,
                level: 0,
                bullet: None,
                bullet_font: None,
                bullet_size_pct: None,
                bullet_follows_text: BulletFollowsText::default(),
                margin_left: None,
                indent: None,
                tab_stops: Vec::new(),
                default_tab_size: None,
                rtl: false,
                bullet_size_points: None,
                font_alignment: None,
                margin_right: None,
                default_run_properties: None,
            },
            end_para_run_properties: None,
        };
        let lines = wrap_paragraph(&p, 150.0, 18.0, 1.0, &measurer());
        assert!(lines.len() > 1);
        // Concat per-line text with a space separator.
        let joined: String = lines.iter().map(line_text).collect::<Vec<_>>().join(" ");
        assert!(joined.contains("First part"), "got {joined}");
        assert!(joined.contains("bold and"), "got {joined}");
        assert!(joined.contains("second part"), "got {joined}");
        assert!(joined.contains("normal text"), "got {joined}");
    }

    #[test]
    fn very_small_width_still_emits_at_least_one_char() {
        let p = make_paragraph(&["AB"]);
        let lines = wrap_paragraph(&p, 1.0, 18.0, 1.0, &measurer());
        assert!(!lines.is_empty());
        assert_eq!(all_text(&lines), "AB");
    }

    #[test]
    fn trailing_spaces_trimmed() {
        let p = make_paragraph(&["Hello World"]);
        // Width tight enough to wrap between "Hello" and "World".
        let lines = wrap_paragraph(&p, 80.0, 18.0, 1.0, &measurer());
        assert!(!lines.is_empty());
        for line in &lines {
            if let Some(last) = line.segments.last() {
                assert!(
                    !last.text.ends_with(char::is_whitespace),
                    "trailing whitespace in {:?}",
                    last.text
                );
            }
        }
    }

    #[test]
    fn font_scale_applies_to_run_font_size() {
        // run fontSize=36 with scale=0.5 must wrap the same as fontSize=18 scale=1.
        let p_scaled = make_paragraph_with_props(
            &["The quick brown fox jumps over the lazy dog"],
            &make_run_props(36.0),
        );
        let scaled = wrap_paragraph(&p_scaled, 200.0, 18.0, 0.5, &measurer());

        let p_small = make_paragraph_with_props(
            &["The quick brown fox jumps over the lazy dog"],
            &make_run_props(18.0),
        );
        let small = wrap_paragraph(&p_small, 200.0, 18.0, 1.0, &measurer());

        assert_eq!(scaled.len(), small.len());
    }

    #[test]
    fn no_line_runs_past_its_column() {
        // PowerPoint 16.113 for Mac set eight 16 pt kana in a 144 pt column
        // where nine measure past it: a line a hair wider than its room
        // breaks, and one exactly as wide stays whole. The room is the
        // column on the advance grid, rounded down (`line_room`).
        let para = make_paragraph(&["abc def"]);
        let m = measurer();
        let whole = m.measure_text_width("abc def", 18.0, FontStyle::default(), None, None);
        let grid = crate::shaping::ADVANCE_GRID_PX;
        let room = (whole / grid).ceil() * grid;
        assert_eq!(wrap_paragraph(&para, room - 0.01, 18.0, 1.0, &m).len(), 2);
        assert_eq!(wrap_paragraph(&para, room, 18.0, 1.0, &m).len(), 1);
    }

    /// A line whose kerning leaves it off the advance grid fits only where
    /// the grid step it reaches into does (vertical probe, slides 19 to
    /// 22): a 290.375 px line breaks in a 290.48 px column and fits in a
    /// 290.53 px one, the grid step above it at 290.5.
    /// A column sized by `column_holding` holds the line it was sized
    /// from, on the grid or off it.
    #[test]
    fn a_column_sized_from_a_line_holds_it() {
        let grid = crate::shaping::ADVANCE_GRID_PX;
        for width in [290.375, 212.0, 1000.25 * grid, 0.01] {
            let column = column_holding(width);
            assert!(line_room(column) >= width, "{width}: {column}");
            assert!(column - width < grid, "{width}: {column}");
        }
    }

    #[test]
    fn a_line_off_the_grid_fits_the_grid_step_it_reaches_into() {
        assert!((line_room(290.48) - 290.333_333_333).abs() < 1e-6);
        assert!((line_room(290.53) - 290.5).abs() < 1e-6);
        assert!(
            (line_room(212.0) - 212.0).abs() < 1e-9,
            "a column on the grid keeps its width"
        );
    }

    #[test]
    fn metric_overshoot_within_tolerance_does_not_wrap() {
        // "ABCシステム" measured ≈ 135.74px (Carlito ABC + NotoSansJP CJK*4 at 18pt).
        // After WRAP_TOLERANCE_RATIO was retuned to -0.003 (wrap slightly
        // earlier than the metric overshoot to better match PowerPoint's
        // PDF wrap), 134 × -0.003 = -0.402 → effective threshold 133.598.
        // 135.74 still overshoots, so this case now wraps. Use a wider
        // available_width that comfortably accommodates the metric so the
        // "no-wrap-when-fits" intent of the test is preserved.
        let props = RunProperties {
            font_size: Some(Pt(18.0)),
            font_family: Some("Calibri".to_string()),
            font_family_ea: Some("Meiryo".to_string()),
            ..RunProperties::default()
        };
        let p = make_paragraph_with_props(&["ABCシステム"], &props);
        let lines = wrap_paragraph(&p, 145.0, 18.0, 1.0, &measurer());
        assert_eq!(lines.len(), 1);
        assert_eq!(line_text(&lines[0]), "ABCシステム");
    }

    #[test]
    fn wrap_when_overshoot_exceeds_tolerance() {
        let props = RunProperties {
            font_size: Some(Pt(18.0)),
            font_family: Some("Calibri".to_string()),
            font_family_ea: Some("Meiryo".to_string()),
            ..RunProperties::default()
        };
        let p = make_paragraph_with_props(&["ABCシステム"], &props);
        let lines = wrap_paragraph(&p, 120.0, 18.0, 1.0, &measurer());
        assert!(lines.len() > 1);
    }

    #[test]
    fn font_scale_1_uses_run_font_size_as_is() {
        let p_large = make_paragraph_with_props(&["Hello World"], &make_run_props(36.0));
        let large = wrap_paragraph(&p_large, 200.0, 18.0, 1.0, &measurer());
        let p_small = make_paragraph_with_props(&["Hello World"], &make_run_props(18.0));
        let small = wrap_paragraph(&p_small, 200.0, 18.0, 1.0, &measurer());
        assert!(large.len() >= small.len());
    }

    // -- Force break ----------------------------------------------------------

    #[test]
    fn embedded_newline_force_breaks() {
        let p = make_paragraph(&["foo\nbar"]);
        let lines = wrap_paragraph(&p, 500.0, 18.0, 1.0, &measurer());
        assert_eq!(lines.len(), 2);
        assert_eq!(line_text(&lines[0]), "foo");
        assert_eq!(line_text(&lines[1]), "bar");
    }

    #[test]
    fn a_newline_run_between_two_runs_force_breaks() {
        // What the parser makes of `<a:r>foo</a:r><a:br/><a:r>bar</a:r>`.
        let p = make_paragraph(&["foo", "\n", "bar"]);
        let lines = wrap_paragraph(&p, 500.0, 18.0, 1.0, &measurer());
        assert_eq!(lines.len(), 2);
        assert_eq!(line_text(&lines[0]), "foo");
        assert_eq!(line_text(&lines[1]), "bar");
    }

    #[test]
    fn a_newline_run_last_ends_on_an_empty_line() {
        // PowerPoint for Mac 16.113 gives `<a:r>foo</a:r><a:br/>` and a
        // lone `<a:br/>` two lines each (see `layout_tokens_into_lines`).
        for texts in [&["foo", "\n"][..], &["\n"][..], &["foo\n"][..]] {
            let lines = wrap_paragraph(&make_paragraph(texts), 500.0, 18.0, 1.0, &measurer());
            assert_eq!(lines.len(), 2, "{texts:?}");
            assert!(lines[1].segments.is_empty(), "{texts:?}");
        }
    }

    #[test]
    fn a_newline_run_first_keeps_an_empty_first_line() {
        let p = make_paragraph(&["\n", "bar"]);
        let lines = wrap_paragraph(&p, 500.0, 18.0, 1.0, &measurer());
        assert_eq!(lines.len(), 2);
        assert!(lines[0].segments.is_empty());
        assert_eq!(line_text(&lines[1]), "bar");
    }

    #[test]
    fn newline_at_start_keeps_empty_first_line() {
        let p = make_paragraph(&["\nbar"]);
        let lines = wrap_paragraph(&p, 500.0, 18.0, 1.0, &measurer());
        assert_eq!(lines.len(), 2);
        assert!(lines[0].segments.is_empty());
        assert_eq!(line_text(&lines[1]), "bar");
    }

    // -- Internal helpers -----------------------------------------------------

    #[test]
    fn split_text_into_fragments_basic_latin() {
        let frags = split_text_into_fragments("Hello world");
        let texts: Vec<&str> = frags.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(texts, vec!["Hello", " ", "world"]);
        // A pushed-on-transition fragment carries `breakable =
        // current-kind matches`. Latin → Space pushes Latin with
        // breakable=(was-cjk)=false. Space → Latin pushes Space with
        // breakable=(was-space)=true. End-of-input pushes the Latin
        // tail with breakable=(latin → false).
        assert!(!frags[0].1, "Latin head non-breakable, got {}", frags[0].1);
        assert!(frags[1].1, "Space middle breakable, got {}", frags[1].1);
        assert!(!frags[2].1, "Latin tail non-breakable, got {}", frags[2].1);
    }

    #[test]
    fn split_text_into_fragments_cjk_per_char() {
        let frags = split_text_into_fragments("漢字");
        assert_eq!(frags.len(), 2);
        assert_eq!(frags[0].0, "漢");
        assert_eq!(frags[1].0, "字");
        assert!(frags[0].1);
        assert!(frags[1].1);
    }

    #[test]
    fn split_text_into_fragments_mixed() {
        let frags = split_text_into_fragments("ABシ");
        let texts: Vec<&str> = frags.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(texts, vec!["AB", "シ"]);
    }

    #[test]
    fn a_narrower_first_line_breaks_earlier_and_later_lines_take_the_full_width() {
        let props = make_run_props(18.0);
        let para = make_paragraph_with_props(&["one two three four five six"], &props);
        let measurer = HeuristicTextMeasurer;
        let line_text = |line: &WrappedLine| -> String {
            line.segments.iter().map(|seg| seg.text.as_str()).collect()
        };

        let full = wrap_paragraph(&para, 10_000.0, 18.0, 1.0, &measurer);
        assert_eq!(full.len(), 1);

        let narrow = wrap_paragraph_with_first_line(
            &para,
            &WrapColumn {
                width: 10_000.0,
                first_line_width: 60.0,
                ..WrapColumn::new(10_000.0)
            },
            18.0,
            1.0,
            &measurer,
            &|_| None,
        );
        assert_eq!(
            narrow.len(),
            2,
            "one short first line, then the rest in full"
        );
        assert!(line_text(&narrow[0]).starts_with("one"));
        assert!(line_text(&narrow[1]).ends_with("six"));
    }
}

#[cfg(test)]
mod hangul_wrap_tests {
    use super::tests::make_paragraph_with_props;
    use super::*;
    use crate::text_measurer::HeuristicTextMeasurer;
    use slideglance_units::Pt;

    fn lines(text: &str, width: f64) -> Vec<String> {
        let props = RunProperties {
            font_size: Some(Pt(12.0)),
            lang: super::tests::cjk_language_of(text),
            ..RunProperties::default()
        };
        wrap_paragraph(
            &make_paragraph_with_props(&[text], &props),
            width,
            12.0,
            1.0,
            &HeuristicTextMeasurer,
        )
        .into_iter()
        .map(|line| {
            line.segments
                .iter()
                .map(|s| s.text.as_str())
                .collect::<String>()
        })
        .collect()
    }

    /// `text` wrapped at `width` with `eaLnBrk` stated as `ea_line_break`.
    fn lines_breaking(text: &str, width: f64, ea_line_break: Option<bool>) -> Vec<String> {
        let props = RunProperties {
            font_size: Some(Pt(12.0)),
            lang: super::tests::cjk_language_of(text),
            ..RunProperties::default()
        };
        let mut paragraph = make_paragraph_with_props(&[text], &props);
        paragraph.properties.east_asian_line_break = ea_line_break;
        wrap_paragraph(&paragraph, width, 12.0, 1.0, &HeuristicTextMeasurer)
            .iter()
            .map(|line| line.segments.iter().map(|s| s.text.as_str()).collect())
            .collect()
    }

    /// `eaLnBrk="0"` keeps an unspaced East Asian word whole and breaks at
    /// the space before it, in Chinese, Japanese and Korean text alike
    /// (CJK equality); stated `1` or left out, Han and kana break between
    /// characters as before.
    #[test]
    fn ea_line_break_off_keeps_every_scripts_words_whole() {
        let cases = [
            ("简化字是 中华人民共和国", "中华人民共和国"),
            ("正體字是 未經簡化的漢字", "未經簡化的漢字"),
            ("仮名は 日本語を表記する", "日本語を表記する"),
            ("한글은 조선의제4대임금", "조선의제4대임금"),
        ];
        for (text, word) in cases {
            let whole = lines_breaking(text, 140.0, Some(false));
            assert!(whole.len() > 1, "the case does not wrap: {whole:?}");
            assert_eq!(
                whole.iter().filter(|l| l.contains(word)).count(),
                1,
                "「{word}」 is broken under eaLnBrk=0: {whole:?}"
            );
        }
        for (text, word) in &cases[..3] {
            for stated in [None, Some(true)] {
                let broken = lines_breaking(text, 140.0, stated);
                assert!(
                    !broken.iter().any(|l| l.contains(word)),
                    "「{word}」 stays whole under eaLnBrk={stated:?}: {broken:?}"
                );
            }
        }
    }

    #[test]
    fn a_hangul_eojeol_is_not_split_across_lines() {
        // Korean writes spaces between 어절 and breaks at them. Splitting
        // 「플랫폼을」 into 「플랫」/「폼을」 is what every Korean word
        // processor turns off.
        let out = lines("인메모리 플랫폼을 24개월 안에 개발한다", 120.0);
        assert!(
            out.len() > 1,
            "줄이 나뉘지 않아 시험이 성립하지 않는다: {out:?}"
        );
        for word in ["인메모리", "플랫폼을", "24개월", "안에", "개발한다"] {
            let whole = out.iter().filter(|l| l.contains(word)).count();
            assert_eq!(whole, 1, "「{word}」가 한 줄에 온전히 있지 않다: {out:?}");
        }
    }

    #[test]
    fn han_and_kana_still_break_between_characters() {
        // Chinese and Japanese carry no word delimiter, so the per-character
        // break has to survive the Hangul change.
        let out = lines("電力系統安定度監視制御装置", 60.0);
        assert!(out.len() > 1, "한자가 한 줄에 다 들어갔다: {out:?}");
    }

    #[test]
    fn an_eojeol_wider_than_the_column_still_splits() {
        // keep-all is a preference, not a guarantee - a 어절 that cannot fit
        // falls back to per-character splitting rather than overflowing.
        let out = lines("전력계통안정도통합감시시스템개발사업", 60.0);
        assert!(out.len() > 1, "칸보다 긴 어절이 쪼개지지 않았다: {out:?}");
    }

    #[test]
    fn an_eojeol_wider_than_the_column_splits_after_other_words() {
        // The same 어절 carried down after words that started the line was
        // carried whole and overhung the column: only a line's first token
        // was split. Three lines of it at least, so the split is not only
        // the first break.
        for text in [
            "표지 전력계통안정도통합감시시스템개발사업전력계통안정도통합감시시스템개발사업",
            "표지 제외한다.가나다라마바사아자차카타파하가나다라마바사아자차카타파하",
        ] {
            let out = lines(text, 120.0);
            assert!(out.len() > 3, "칸보다 긴 어절이 쪼개지지 않았다: {out:?}");
            assert_eq!(out[0], "표지", "{out:?}");
            assert_eq!(out.concat().replace(' ', ""), text.replace(' ', ""));
        }
    }

    // -- Kinsoku (CJK line-breaking restrictions) -----------------------------

    use crate::kinsoku::forbids_break_for;

    /// Every adjacent line pair whose break a kinsoku rule forbids.
    fn kinsoku_violations(out: &[String]) -> Vec<String> {
        let mut found = Vec::new();
        for pair in out.windows(2) {
            let (Some(before), Some(after)) = (pair[0].chars().last(), pair[1].chars().next())
            else {
                continue;
            };
            if forbids_break_for(before, after, &Kinsoku::level(KinsokuLevel::Strict), None) {
                found.push(format!("{} / {}", pair[0], pair[1]));
            }
        }
        found
    }

    /// Wraps `text` at every column width in the sweep and returns the
    /// forbidden breaks, each tagged with the width that produced it. A
    /// single width proves nothing: the break lands on a different
    /// character at every column.
    fn violations_across_widths(text: &str, widths: std::ops::Range<u32>) -> Vec<String> {
        let mut found = Vec::new();
        for width in widths.step_by(7) {
            let out = lines(text, f64::from(width));
            for hit in kinsoku_violations(&out) {
                found.push(format!("{width}px: {hit}"));
            }
        }
        found
    }

    #[test]
    fn a_closing_bracket_never_opens_a_line() {
        // Korean, Japanese, Simplified Chinese, Traditional Chinese - the
        // project's CJK-equality rule admits no per-script exception.
        for text in [
            "화면 오른쪽 위의 「선택 창」을 선택합니다",
            "画面右上の 「選択ウィンドウ」 を選択します",
            "选择屏幕右上角的 （选择窗格） 按钮",
            "選擇畫面右上角的 《選取範圍窗格》 按鈕",
        ] {
            let found = violations_across_widths(text, 120..400);
            assert!(found.is_empty(), "닫는 괄호가 줄 앞에 왔다: {found:?}");
        }
    }

    #[test]
    fn an_opening_bracket_never_ends_a_line() {
        for text in [
            "설정 화면에서 「자동 저장」 항목을 확인해 주세요",
            "設定画面で 「自動保存」 の項目を確認してください",
            "在设置页面确认 「自动保存」 这一项",
            "在設定畫面確認 「自動儲存」 這一項",
        ] {
            let found = violations_across_widths(text, 120..400);
            assert!(found.is_empty(), "여는 괄호가 줄 끝에 남았다: {found:?}");
        }
    }

    /// The middle dot is not among the marks here: Korean, Japanese and
    /// Traditional Chinese runs let it open or end a line, measured, and
    /// `a_middle_dot_ends_a_line_where_the_language_lets_it` covers it.
    #[test]
    fn sentence_punctuation_never_opens_a_line() {
        for text in [
            "첫째 항목을 저장한다, 둘째 항목을 반출한다 … 끝으로 승인한다",
            "会議の記録を保存する。承認を待つ、そして公開する。",
            "保存会议记录。等待批准，然后发布。",
            "儲存會議記錄。等待核准，然後發佈。",
        ] {
            let found = violations_across_widths(text, 120..400);
            assert!(found.is_empty(), "문장 부호가 줄 앞에 왔다: {found:?}");
        }
    }

    #[test]
    fn a_unit_stays_with_its_number() {
        // SI spacing puts a space before the unit, which is the only way
        // the sign can open a token at all.
        let found =
            violations_across_widths("측정 결과 온도는 25 ℃ 이고 습도는 60 % 이다", 120..400);
        assert!(found.is_empty(), "단위 기호가 줄 앞에 왔다: {found:?}");
    }

    #[test]
    fn a_currency_sign_stays_with_its_number() {
        // A Korean run holds the rules across the space between words; the
        // Korean set names the fullwidth won sign.
        let found = violations_across_widths("이번 분기 매출은 ￦ 1200 억원 규모다", 120..400);
        assert!(found.is_empty(), "통화 기호가 줄 끝에 남았다: {found:?}");
    }

    /// `text` wrapped at `width` in a run whose language is `lang`.
    fn lines_in(text: &str, width: f64, lang: Option<&str>) -> Vec<String> {
        let props = RunProperties {
            font_size: Some(Pt(12.0)),
            lang: lang.map(str::to_owned),
            ..RunProperties::default()
        };
        wrap_paragraph(
            &make_paragraph_with_props(&[text], &props),
            width,
            12.0,
            1.0,
            &HeuristicTextMeasurer,
        )
        .into_iter()
        .map(|line| {
            line.segments
                .iter()
                .map(|s| s.text.as_str())
                .collect::<String>()
        })
        .collect()
    }

    /// Whether some line of `out` ends between two Hangul syllables that
    /// touch in `text`: a word split where no column forced it.
    fn splits_a_word(out: &[String], text: &str) -> bool {
        let hangul = |c: char| ('\u{AC00}'..='\u{D7AF}').contains(&c);
        out.windows(2).any(|pair| {
            let (Some(last), Some(first)) = (pair[0].chars().last(), pair[1].chars().next()) else {
                return false;
            };
            hangul(last) && hangul(first) && text.contains(&format!("{last}{first}"))
        })
    }

    #[test]
    fn hangul_outside_a_korean_run_breaks_between_syllables() {
        // Measured in PowerPoint 16.113 for Mac: Malgun Gothic with no
        // `lang`, `en-US`, `ja-JP`, `zh-CN` or `zh-TW` set `기술은필` /
        // `요치`, and `ko-KR` kept every word whole. CJK equality: the
        // three other languages' runs break Hangul as they break their
        // own scripts.
        let text = "키스의 고유조건은 입술끼리 만나야 하고 특별한 기술은 필요치 않다";
        for lang in [
            None,
            Some("en-US"),
            Some("ja-JP"),
            Some("zh-CN"),
            Some("zh-TW"),
        ] {
            let split = (100..300)
                .step_by(7)
                .any(|w| splits_a_word(&lines_in(text, f64::from(w), lang), text));
            assert!(split, "{lang:?} never broke inside a word");
        }
        // From a column every word fits in.
        for w in (100..300).step_by(7) {
            let out = lines_in(text, f64::from(w), Some("ko-KR"));
            assert!(!splits_a_word(&out, text), "ko-KR at {w}: {out:?}");
        }
    }

    #[test]
    fn a_degree_sign_after_a_space_opens_a_line_outside_korean() {
        // Measured in PowerPoint 16.113 for Mac: `ja-JP`, `zh-CN` and
        // `zh-TW` runs broke `25 ℃` at the space, and a `ko-KR` run kept
        // it whole. CJK equality: one sweep per language.
        let opens = |text: &str, lang: &str| {
            (40..300).step_by(3).any(|w| {
                lines_in(text, f64::from(w), Some(lang))
                    .iter()
                    .any(|l| l.starts_with('℃'))
            })
        };
        for (lang, text) in [
            ("ja-JP", "気温は 25 ℃ でした"),
            ("zh-CN", "气温为 25 ℃ 左右"),
            ("zh-TW", "氣溫為 25 ℃ 左右"),
        ] {
            assert!(opens(text, lang), "{lang}");
        }
        assert!(!opens("기온은 25 ℃ 이었다", "ko-KR"));
    }

    #[test]
    fn a_mark_after_a_latin_word_hangs_in_a_japanese_run() {
        // Measured in PowerPoint 16.113 for Mac: a `ja-JP` run hung the `、`
        // of `または25 ℃、` past a column the `℃` just filled.
        let m = HeuristicTextMeasurer;
        let fits = m.measure_text_width("または25 ℃", 12.0, FontStyle::default(), None, None);
        let out = lines_in("または25 ℃、湿度", fits + 0.5, Some("ja-JP"));
        assert!(out[0].ends_with("℃、"), "{out:?}");
    }

    /// The per-character split of a word wider than its column keeps the
    /// same fallback: where every position on the line is forbidden, the
    /// break stays where the width put it rather than where the search
    /// ran out, so the line keeps what fits.
    #[test]
    fn a_split_word_with_no_legal_break_keeps_what_fits() {
        for (plain, bound) in [
            ("가나다라마바사아자차", "「「가나다라마바사아"),
            ("かきくけこさしすせそ", "「「かきくけこさしす"),
            ("甲乙丙丁戊己庚辛壬癸", "「「甲乙丙丁戊己庚辛"),
            ("甲乙丙丁戊己庚辛壬癸", "《《甲乙丙丁戊己庚辛"),
        ] {
            let width = (10..200)
                .map(f64::from)
                .find(|w| {
                    lines(plain, *w)
                        .first()
                        .is_some_and(|l| l.chars().count() == 2)
                })
                .expect("a width that fits two characters");
            let out = lines(bound, width);
            assert_eq!(
                out.first().map(|l| l.chars().count()),
                Some(2),
                "{bound:?} at {width}px: {out:?}"
            );
        }
    }

    /// A spaced middle dot is both no-start and no-end, so a short line
    /// holding one has no break the rules allow near it. The break the
    /// width chose then stands: the dot ends its line, which only the
    /// Simplified Chinese set forbids, rather than being pushed down to
    /// open the next one, which every documented set forbids. Moving it
    /// also costs a line: in a narrow label 「가안 · 전수 검수」 takes three,
    /// 「가안」/「· 전수」/「검수」, where two, 「가안 ·」/「전수 검수」, fit.
    #[test]
    fn a_middle_dot_with_no_legal_break_stays_at_the_end_of_its_line() {
        for text in [
            "가안 · 전수 검수",
            "甲案 · 全数 検査",
            "甲案 · 全数 检查",
            "甲案 · 全數 檢查",
        ] {
            // Only a column the words before the dot fit in with it has a
            // break to keep; a narrower one leaves the dot a line of its
            // own whatever the rule.
            let head = text.split(" · ").next().unwrap_or(text).to_owned() + " ·";
            let mut opened = Vec::new();
            let mut tried = 0;
            for width in 20..200 {
                if lines(&head, f64::from(width)).len() != 1 {
                    continue;
                }
                tried += 1;
                let out = lines(text, f64::from(width));
                if out.iter().skip(1).any(|line| line.starts_with('·')) {
                    opened.push(format!("{width}px: {out:?}"));
                }
            }
            assert!(tried > 0, "no width in the sweep fits {head:?} on one line");
            assert!(
                opened.is_empty(),
                "a middle dot opened a line in {text:?}:\n{}",
                opened.join("\n")
            );
        }
    }

    /// Where a space without a dot is on the line, a Korean, Japanese or
    /// Traditional Chinese run still ends the line on the dot when the dot
    /// fits and nothing after it does, because none of them holds U+00B7
    /// at a line's end (measured in PowerPoint, see
    /// `EastAsianBreaking::ends_line_on`). A rule holding it moved the
    /// break back to that space and set `연계 API` / `개발 · 엔지니어링`
    /// where PowerPoint sets `연계 API 개발 ·` / `엔지니어링`. A Simplified
    /// Chinese run, whose set lists the dot at both ends, still moves the
    /// break back. CJK equality: one text per script, and three words so
    /// the dot-free space is not at an end.
    #[test]
    fn a_middle_dot_ends_a_line_where_the_language_lets_it() {
        for (text, held) in [
            ("가나 다라 · 마바사 아자", false),
            ("あい うえ · かきく けこ", false),
            // Traditional forms the case helper reads as `zh-TW`.
            ("會議 審發 · 數檢體 傷過", false),
            ("汉字 中文 · 文字汉 字中", true),
        ] {
            let (before, after) = text.split_once(" · ").unwrap_or((text, ""));
            let head = format!("{before} ·");
            let next = after.chars().next().unwrap_or(' ');
            let mut asked = 0;
            for width in 20..300 {
                let w = f64::from(width);
                // Only a column that fits the words through the dot and not
                // the character after it asks the question.
                if lines(&head, w).len() != 1 || lines(&format!("{head} {next}"), w).len() == 1 {
                    continue;
                }
                asked += 1;
                let out = lines(text, w);
                let first = out.first().map(|l| l.trim_end().to_owned());
                assert_eq!(
                    first.as_deref() == Some(head.as_str()),
                    !held,
                    "{text:?} at {width}px: {out:?}"
                );
            }
            assert!(asked > 0, "no column in the sweep asks about {text:?}");
        }
    }

    /// Concatenated text of one wrapped line.
    fn line_text(line: &WrappedLine) -> String {
        line.segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<String>()
    }

    #[test]
    fn a_bracket_in_its_own_run_moves_down_too() {
        // PowerPoint often gives the bracket its own run. The break has
        // to move even though the offending character and the word it
        // binds to carry different properties.
        let plain = RunProperties {
            font_size: Some(Pt(12.0)),
            lang: Some("ko-KR".to_string()),
            ..RunProperties::default()
        };
        let bold = RunProperties {
            bold: Some(true),
            ..plain.clone()
        };
        let mut paragraph = make_paragraph_with_props(
            &["화면 오른쪽 위의 「선택 창", "」", "을 선택합니다"],
            &plain,
        );
        paragraph.runs[1].properties = bold;
        let out: Vec<String> = wrap_paragraph(&paragraph, 190.0, 12.0, 1.0, &HeuristicTextMeasurer)
            .iter()
            .map(line_text)
            .collect();
        assert!(
            out.len() > 1,
            "줄이 나뉘지 않아 시험이 성립하지 않는다: {out:?}"
        );
        assert!(
            kinsoku_violations(&out).is_empty(),
            "런이 나뉘면 금칙이 풀렸다: {out:?}"
        );
    }

    #[test]
    fn the_bracket_moves_down_with_the_word_before_it() {
        // The repro: the column fits 「선택 창 but not the closing bracket,
        // so 창」 goes down together instead of 」 opening the line.
        let out = lines("화면 오른쪽 위의 「선택 창」을 선택합니다", 190.0);
        assert!(
            out.len() > 1,
            "줄이 나뉘지 않아 시험이 성립하지 않는다: {out:?}"
        );
        for line in &out {
            assert!(
                !line.starts_with('」'),
                "닫는 괄호로 줄이 시작했다: {out:?}"
            );
        }
        assert!(
            out.iter().any(|l| l.contains("창」")),
            "닫는 괄호가 앞 낱말과 붙어 있지 않다: {out:?}"
        );
    }

    #[test]
    fn a_break_is_allowed_when_the_rule_cannot_be_honoured() {
        // One 어절 fills the column, so moving the bracket down would
        // leave the line empty. The rule yields and the wrap terminates
        // with every character still present.
        let out = lines("계통감시장치」를", 40.0);
        assert!(out.len() > 1, "칸보다 긴 글이 나뉘지 않았다: {out:?}");
        assert_eq!(
            out.concat().replace(' ', ""),
            "계통감시장치」를",
            "글자가 사라지거나 늘었다: {out:?}"
        );
    }

    #[test]
    fn wrapping_keeps_every_character() {
        let text = "화면 오른쪽 위의 「선택 창」을 선택합니다";
        for width in (120..400).step_by(7) {
            let out = lines(text, f64::from(width));
            assert_eq!(
                out.concat().replace(' ', ""),
                text.replace(' ', ""),
                "{width}px에서 글자가 달라졌다: {out:?}"
            );
        }
    }

    #[test]
    fn latin_word_boundaries_are_unchanged() {
        let out = lines("The quick brown fox jumps over the lazy dog", 160.0);
        assert!(out.len() > 1, "줄이 나뉘지 않았다: {out:?}");
        for line in &out {
            assert!(
                !line.trim().contains("  "),
                "라틴 문자 줄바꿈이 달라졌다: {out:?}"
            );
        }
        assert_eq!(
            out.iter()
                .map(|l| l.trim().to_string())
                .collect::<Vec<_>>()
                .join(" "),
            "The quick brown fox jumps over the lazy dog"
        );
    }
}

/// Where a wrapped line may begin and end: the space a break consumes,
/// and the break opportunities a run boundary does not create.
#[cfg(test)]
mod break_opportunity_tests {
    use super::*;
    use crate::text_measurer::HeuristicTextMeasurer;
    use crate::text_model::TextRun;
    use slideglance_units::Pt;

    const KO: Option<&str> = Some("ko-KR");

    /// The lines `runs`, each a text and its `lang`, wrap into at
    /// `width`, at 12 pt.
    fn lines_of(runs: &[(&str, Option<&str>)], width: f64) -> Vec<String> {
        let mut paragraph =
            super::tests::make_paragraph_with_props(&[""], &RunProperties::default());
        paragraph.runs = runs
            .iter()
            .map(|(text, lang)| TextRun {
                text: (*text).to_owned(),
                properties: RunProperties {
                    font_size: Some(Pt(12.0)),
                    lang: lang.map(str::to_owned),
                    ..RunProperties::default()
                },
                field_type: None,
            })
            .collect();
        wrap_paragraph(&paragraph, width, 12.0, 1.0, &HeuristicTextMeasurer)
            .into_iter()
            .map(|line| {
                line.segments
                    .iter()
                    .map(|s| s.text.as_str())
                    .collect::<String>()
            })
            .collect()
    }

    /// `text` split as the builder splits it for a deck with a numeral
    /// family: every Roman numeral a run of its own with no language,
    /// the words around it runs in `lang`
    /// (`slideglance_layout::nodes::text_style::numeral_pieces` and
    /// `script_lang`).
    fn numeral_runs(text: &str, lang: Option<&'static str>) -> Vec<(String, Option<&'static str>)> {
        let numeral = |c: char| ('\u{2160}'..='\u{216B}').contains(&c);
        let mut out: Vec<(String, Option<&'static str>)> = Vec::new();
        for ch in text.chars() {
            let run_lang = if numeral(ch) { None } else { lang };
            match out.last_mut() {
                Some((words, last)) if *last == run_lang && !numeral(ch) => words.push(ch),
                _ => out.push((ch.to_string(), run_lang)),
            }
        }
        out
    }

    fn numeral_lines(text: &str, width: f64) -> Vec<String> {
        let runs = numeral_runs(text, KO);
        let borrowed: Vec<(&str, Option<&str>)> =
            runs.iter().map(|(t, l)| (t.as_str(), *l)).collect();
        lines_of(&borrowed, width)
    }

    #[test]
    fn the_numeral_runs_split_where_the_builder_splits() {
        assert_eq!(
            numeral_runs("참조(Ⅶ-3·Ⅶ-5)", KO),
            [
                ("참조(".to_owned(), KO),
                ("Ⅶ".to_owned(), None),
                ("-3·".to_owned(), KO),
                ("Ⅶ".to_owned(), None),
                ("-5)".to_owned(), KO),
            ]
        );
    }

    #[test]
    fn a_space_after_a_hung_comma_does_not_open_the_next_line() {
        // The comma overruns the column and hangs; the space after it is
        // the break, so it hangs with it.
        assert_eq!(
            lines_of(
                &[(
                    "전남 광주통합특별시 나주시 우정로 56, 2층 비204호(빛가람동)",
                    KO
                )],
                269.0
            ),
            [
                "전남 광주통합특별시 나주시 우정로 56,",
                "2층 비204호(빛가람동)"
            ]
        );
    }

    #[test]
    fn a_space_after_a_hung_closing_parenthesis_does_not_open_the_next_line() {
        assert_eq!(
            lines_of(
                &[("정해진 기간(14개월) 후 수행하고 결과를 보고한다", KO)],
                131.0
            ),
            ["정해진 기간(14개월)", "후 수행하고", "결과를 보고한다"]
        );
    }

    #[test]
    fn a_comma_that_fits_still_breaks_at_the_space_after_it() {
        // The form the hanging fix leaves alone: the comma fits, the next
        // word does not, and the break falls at the space between them
        // with the space at the end of the first line.
        assert_eq!(
            lines_of(
                &[(
                    "전남 광주통합특별시 나주시 우정로 56, 2층 비204호(빛가람동)",
                    KO
                )],
                285.0
            ),
            [
                "전남 광주통합특별시 나주시 우정로 56,",
                "2층 비204호(빛가람동)"
            ]
        );
        assert_eq!(
            lines_of(&[("one, two three", None)], 50.0),
            ["one,", "two", "three"]
        );
    }

    #[test]
    fn a_line_the_author_breaks_keeps_its_leading_space() {
        // A forced break is not a wrap: what follows it is the author's.
        assert_eq!(lines_of(&[("가,\n  나다", KO)], 200.0), ["가,", "  나다"]);
    }

    #[test]
    fn an_opening_bracket_before_a_numeral_run_does_not_end_a_line() {
        assert_eq!(
            numeral_lines(
                "인터페이스는 다음과 같이 처리한다(Ⅴ-2 01 인터페이스 전체 맵과 목록)",
                248.0
            ),
            [
                "인터페이스는 다음과 같이",
                "처리한다(Ⅴ-2 01 인터페이스 전체",
                "맵과 목록)"
            ]
        );
        assert_eq!(
            numeral_lines("장애 시 처리 절차(Ⅳ-1 04 태스크 분배와 절체)", 126.0),
            ["장애 시 처리", "절차(Ⅳ-1 04", "태스크 분배와", "절체)"]
        );
    }

    #[test]
    fn a_middle_dot_before_a_numeral_run_does_not_end_a_line() {
        assert_eq!(
            numeral_lines("관련 참조(Ⅶ-3·Ⅶ-5)", 104.0),
            ["관련", "참조(Ⅶ-3·Ⅶ-5)"]
        );
    }

    #[test]
    fn a_group_wider_than_its_column_breaks_where_the_width_puts_it() {
        // The form the run-boundary rule yields to: the bracketed group
        // has no break opportunity inside it and does not fit the column
        // on a line of its own, so it splits where the width does, as a
        // Korean word too wide for its column splits by character.
        assert_eq!(numeral_lines("참조(Ⅶ-3·Ⅶ-5)", 79.0), ["참조(Ⅶ-3·Ⅶ", "-5)"]);
    }

    #[test]
    fn no_break_falls_before_a_hyphen_glued_to_a_numeral() {
        assert_eq!(
            numeral_lines("장애 시 처리 절차(Ⅳ-1 04 태스크 분배와 절체)", 136.0),
            ["장애 시 처리", "절차(Ⅳ-1 04 태스크", "분배와 절체)"]
        );
        assert_eq!(
            numeral_lines("실측은 Ⅳ-2 03 절에 따른다", 60.0),
            ["실측은", "Ⅳ-2 03", "절에", "따른다"]
        );
        assert_eq!(
            numeral_lines("관련 참조(Ⅶ-3·Ⅶ-5)", 114.0),
            ["관련", "참조(Ⅶ-3·Ⅶ-5)"]
        );
    }

    #[test]
    fn no_break_falls_before_a_hyphen_glued_to_a_syllable() {
        // UAX #14 LB21: no break before a hyphen-minus, whatever the
        // run's language, so a run naming none holds it too.
        assert_eq!(
            lines_of(&[("가나다-1 라마", None)], 46.0),
            ["가나", "다-1 라", "마"]
        );
    }

    #[test]
    fn a_spaced_hyphen_and_a_script_change_still_break() {
        // The forms the run-boundary rule leaves alone: a hyphen after a
        // space, and ideographs followed by a Latin run, which UAX #14
        // breaks between (ID / AL).
        assert_eq!(
            lines_of(&[("가나다 - 라마", None)], 46.0),
            ["가나다", "- 라마"]
        );
        assert_eq!(
            lines_of(&[("가나다 - 라마", None)], 56.0),
            ["가나다 -", "라마"]
        );
        assert_eq!(
            lines_of(&[("漢字漢字", Some("ja-JP")), ("abcdef", None)], 61.0),
            ["漢字漢字", "abcdef"]
        );
    }

    #[test]
    fn a_word_split_across_runs_stays_whole() {
        // A style change inside a word is not a break opportunity: the
        // Latin word and the Korean 어절 each wrap as one.
        assert_eq!(
            lines_of(&[("aaa bbb", None), ("ccc", None)], 63.0),
            ["aaa", "bbbccc"]
        );
        assert_eq!(
            lines_of(&[("가나 다라", KO), ("마바", KO)], 66.0),
            ["가나", "다라마바"]
        );
    }
}

/// The width `text` takes in a run with `props`, its `<a:rPr @spc>`
/// tracking included, as the drawer steps it: each character's advance
/// plus the tracking, never below zero ([`crate::shaping::tracking_step_px`]).
///
/// A run tracked by zero or more, or tightened by less than any of its
/// characters is wide, is its measured width plus [`tracking_px`], the
/// figure a run has always measured at; only a run where some character
/// would step back is summed character by character.
#[must_use]
pub fn tracked_run_width(
    measurer: &dyn TextMeasurer,
    text: &str,
    font_size_pt: f64,
    style: FontStyle,
    props: &RunProperties,
    chain: Option<&str>,
) -> f64 {
    match clamped_char_advances(measurer, text, font_size_pt, style, props, chain) {
        Some(advances) => advances.into_iter().sum(),
        None => {
            measurer.measure_run_width(text, font_size_pt, style, props, chain)
                + tracking_px(text, props)
        }
    }
}

/// Each character's step in a run whose `<a:rPr @spc>` would step some
/// character back past its own start, one entry per character, each
/// never below zero ([`crate::shaping::tracked_advance_px`]); `None` for
/// a run where no character is held, which a uniform letter spacing
/// draws exactly.
#[must_use]
pub fn clamped_char_advances(
    measurer: &dyn TextMeasurer,
    text: &str,
    font_size_pt: f64,
    style: FontStyle,
    props: &RunProperties,
    chain: Option<&str>,
) -> Option<Vec<f64>> {
    let per_char = char_tracking_px(props);
    if per_char >= 0.0 || text.is_empty() {
        return None;
    }
    let advances = measurer.measure_run_advances(text, font_size_pt, style, props, chain);
    if advances.iter().all(|advance| advance + per_char >= 0.0) {
        return None;
    }
    Some(
        advances
            .into_iter()
            .map(|advance| crate::shaping::tracked_advance_px(advance, per_char))
            .collect(),
    )
}

/// What a run's `<a:rPr @spc>` adds after each character, in px.
#[must_use]
pub fn char_tracking_px(props: &RunProperties) -> f64 {
    props
        .char_spacing
        .map_or(0.0, |spc| spc.to_points().raw() * (96.0 / 72.0))
}

/// Extra advance a run's `<a:rPr @spc>` adds to `text`, in pixels.
///
/// PowerPoint tracks by adding the value after every character, and the
/// SVG the renderer emits says the same thing with CSS `letter-spacing`.
/// Measuring without it makes a tracked line read as a different width
/// from the one that gets drawn: a negative `spc` on a running head
/// leaves the measured line too long and a positive one too short, and
/// the wrap and the right edge both land somewhere else than PowerPoint
/// puts them.
/// @param text The run's text.
/// @param props The run's properties.
/// @returns Pixels to add to the measured width; zero when untracked.
#[must_use]
pub fn tracking_px(text: &str, props: &RunProperties) -> f64 {
    let Some(spc) = props.char_spacing else {
        return 0.0;
    };
    let pt = spc.to_points().raw();
    if pt == 0.0 {
        return 0.0;
    }
    // Points to CSS pixels at 96 dpi.
    pt * (96.0 / 72.0) * text.chars().count() as f64
}

#[cfg(test)]
mod tracking_tests {
    use super::*;
    use crate::text_measurer::HeuristicTextMeasurer;
    use slideglance_units::{HundredthPt, Pt};

    fn tracked(spc: i64) -> RunProperties {
        RunProperties {
            font_size: Some(Pt(40.0)),
            char_spacing: Some(HundredthPt::new(spc)),
            ..RunProperties::default()
        }
    }

    /// A character's step never goes below zero: `WiW` at 40 pt with
    /// `spc="-4000"` takes no width at all, as PowerPoint sets it, and a
    /// run tightened within its characters' widths still measures its
    /// width plus the tracking after every character.
    #[test]
    fn a_character_tightened_past_its_width_steps_zero() {
        let measurer = HeuristicTextMeasurer;
        let style = FontStyle::default();
        let stacked = tracked(-4000);
        assert!(tracked_run_width(&measurer, "WiW", 40.0, style, &stacked, None).abs() < 1e-9);
        let advances = clamped_char_advances(&measurer, "WiW", 40.0, style, &stacked, None)
            .expect("every character is held");
        assert_eq!(advances, vec![0.0, 0.0, 0.0]);

        let slight = tracked(-100);
        let plain = measurer.measure_run_width("WiW", 40.0, style, &slight, None);
        let ours = tracked_run_width(&measurer, "WiW", 40.0, style, &slight, None);
        assert!(
            (ours - (plain - 3.0 * 96.0 / 72.0)).abs() < 1e-9,
            "{ours} {plain}"
        );
        assert!(clamped_char_advances(&measurer, "WiW", 40.0, style, &slight, None).is_none());
    }
}

#[cfg(test)]
mod kinsoku_level_tests {
    use super::tests::make_paragraph_with_props;
    use super::*;
    use crate::text_measurer::HeuristicTextMeasurer;
    use slideglance_units::Pt;

    /// Wraps `text` in a column of `width` at `level` and returns the
    /// lines as plain strings.
    fn lines(text: &str, width: f64, level: KinsokuLevel) -> Vec<String> {
        let props = RunProperties {
            font_size: Some(Pt(12.0)),
            lang: super::tests::cjk_language_of(text),
            ..RunProperties::default()
        };
        wrap_paragraph_with_first_line(
            &make_paragraph_with_props(&[text], &props),
            &WrapColumn::new(width).with_kinsoku(&Kinsoku::level(level)),
            12.0,
            1.0,
            &HeuristicTextMeasurer,
            &|_| None,
        )
        .into_iter()
        .map(|line| {
            line.segments
                .iter()
                .map(|s| s.text.as_str())
                .collect::<String>()
        })
        .collect()
    }

    /// Whether any line opens with `ch` across a sweep of column widths.
    /// One width proves nothing: the break lands on a different
    /// character at every column.
    ///
    /// The sweep starts at a column that holds several tokens. A column
    /// too narrow for the bracketed group has nowhere to carry the
    /// bracket back to, and the wrapper keeps one token on the finished
    /// line rather than emit an empty one; that escape is not what these
    /// tests are about.
    fn ever_opens_a_line(text: &str, ch: char, level: KinsokuLevel) -> bool {
        (60..200).any(|w| {
            lines(text, f64::from(w), level)
                .iter()
                .skip(1)
                .any(|line| line.starts_with(ch))
        })
    }

    #[test]
    fn a_small_kana_opens_a_line_only_at_the_standard_level() {
        // `っ` belongs to the syllable before it, so the strict set holds
        // it back and the standard set lets it through.
        let text = "きょうはいいてんきですからさんぽにいきましょう";
        assert!(
            !ever_opens_a_line(text, 'ょ', KinsokuLevel::Strict),
            "the strict set must never let a small kana open a line"
        );
        assert!(
            ever_opens_a_line(text, 'ょ', KinsokuLevel::Standard),
            "the standard set has no small kana in it"
        );
    }

    /// In Japanese and both Chinese scripts the bracket never opens a
    /// line. A Korean run breaks between words, and `검토（초안）를` is one:
    /// where it fits the column the bracket stays inside it, and where it
    /// does not it is split by character with no rule held, as
    /// `PowerPoint` splits it, so the sweep for it starts at a column the
    /// word fits in.
    #[test]
    fn a_closing_bracket_opens_no_line_at_either_level() {
        for level in [KinsokuLevel::Strict, KinsokuLevel::Standard] {
            for text in [
                "会議録（検討本）を配布します",
                "会议录（审议本）分发",
                "會議錄（審議本）分發",
            ] {
                assert!(!ever_opens_a_line(text, '）', level), "{text} at {level:?}");
            }
            let korean = "문서 검토（초안）를 배포합니다";
            let fits = (60..400)
                .find(|w| lines("검토（초안）를", f64::from(*w), level).len() == 1)
                .expect("a column the word fits");
            let opened = (fits..fits + 140).any(|w| {
                lines(korean, f64::from(w), level)
                    .iter()
                    .skip(1)
                    .any(|line| line.starts_with('）'))
            });
            assert!(!opened, "{korean} at {level:?}");
        }
    }

    #[test]
    fn the_column_constructors_take_the_schema_default() {
        assert_eq!(
            WrapColumn::new(100.0).kinsoku,
            Kinsoku::level(KinsokuLevel::Strict),
            "a caller that carries no deck answer breaks lines as before"
        );
        assert_eq!(
            WrapColumn::new(100.0).kinsoku,
            Kinsoku::level(KinsokuLevel::Strict)
        );
    }
}

#[cfg(test)]
mod atomic_run_tests {
    use super::tests::make_paragraph_with_props;
    use super::*;
    use crate::text_measurer::HeuristicTextMeasurer;
    use crate::text_model::{RunProperties, TextRun};
    use slideglance_units::Pt;

    /// The advance the stub gives a run it measures itself.
    const OWN_ADVANCE: f64 = 40.0;

    /// A measurer that answers for one shape of run the font metrics do
    /// not describe: any run carrying `<a:rPr>` math markup occupies a
    /// fixed box, however many characters its text holds.
    ///
    /// This is the shape of the answer the renderer's equation measurer
    /// gives, without an equation engine behind it: the wrap's contract
    /// is that such a run is one unbreakable unit of the width it
    /// answered, and this crate never asks what is in it.
    struct BoxedRunMeasurer;

    impl TextMeasurer for BoxedRunMeasurer {
        fn measure_text_width(
            &self,
            text: &str,
            font_size_pt: f64,
            style: FontStyle,
            font_family: Option<&str>,
            font_family_ea: Option<&str>,
        ) -> f64 {
            HeuristicTextMeasurer.measure_text_width(
                text,
                font_size_pt,
                style,
                font_family,
                font_family_ea,
            )
        }

        fn get_line_height_ratio(
            &self,
            font_family: Option<&str>,
            font_family_ea: Option<&str>,
        ) -> f64 {
            HeuristicTextMeasurer.get_line_height_ratio(font_family, font_family_ea)
        }

        fn get_ascender_ratio(
            &self,
            font_family: Option<&str>,
            font_family_ea: Option<&str>,
        ) -> f64 {
            HeuristicTextMeasurer.get_ascender_ratio(font_family, font_family_ea)
        }

        fn atomic_run_box(
            &self,
            props: &RunProperties,
            _font_size_pt: f64,
        ) -> Option<AtomicRunBox> {
            props.math.as_ref().map(|_| AtomicRunBox {
                advance: OWN_ADVANCE,
                ascent: 40.0,
                descent: 12.0,
            })
        }
    }

    /// A paragraph of `(text, measures_itself)` runs at 18pt.
    fn paragraph(runs: &[(&str, bool)]) -> Paragraph {
        let mut para = make_paragraph_with_props(&[], &RunProperties::default());
        para.runs = runs
            .iter()
            .map(|(text, own)| TextRun {
                text: (*text).to_string(),
                properties: RunProperties {
                    font_size: Some(Pt::new(18.0)),
                    math: own.then(|| "<m:oMath/>".to_string()),
                    ..RunProperties::default()
                },
                field_type: None,
            })
            .collect();
        para
    }

    fn wrap(para: &Paragraph, width: f64) -> Vec<WrappedLine> {
        wrap_paragraph_with_first_line(
            para,
            &WrapColumn::new(width),
            18.0,
            1.0,
            &BoxedRunMeasurer,
            &|_| None,
        )
    }

    /// An equation asks its line for its ascent and the room PowerPoint
    /// leaves above it, 0.144 of its size, and for its descent below.
    #[test]
    fn an_equation_asks_its_room_above_and_its_descent_below() {
        let lines = wrap(&paragraph(&[("stand-in", true)]), 400.0);
        let line =
            crate::text_block::AtomicLine::of(&lines[0].segments, 18.0, 1.0, &BoxedRunMeasurer);
        let px = crate::text_block::PX_PER_PT;
        assert!(
            (line.above_pt - (40.0 / px + 0.144 * 18.0)).abs() < 1e-9,
            "{line:?}"
        );
        assert!((line.below_pt - 12.0 / px).abs() < 1e-9, "{line:?}");
        let text = wrap(&paragraph(&[("words", false)]), 400.0);
        assert!(
            crate::text_block::AtomicLine::of(&text[0].segments, 18.0, 1.0, &BoxedRunMeasurer)
                .is_empty()
        );
    }

    /// A line holding an equation is set with an ascender ratio no lower
    /// than `EQUATION_LINE_ASCENDER_RATIO`: at 24 pt, single spacing,
    /// Calibri's 0.936 leaves 6.336 pt below the baseline of a text line
    /// and 6.2616 below an equation's (PowerPoint draws a lone equation's
    /// first baseline 23 pt below the top, where 0.936 gives 22.464), and
    /// Arial's 0.9724 is kept as it is.
    #[test]
    fn a_line_holding_an_equation_takes_at_least_the_equation_ratio() {
        use crate::text_block::{AtomicLine, EQUATION_LINE_ASCENDER_RATIO};
        let equation = AtomicLine {
            above_pt: 10.0,
            below_pt: 2.0,
            size_pt: 24.0,
        };
        let (above, below) = equation.line_box_pt(24.0 * 1.2, 24.0, 0.936);
        assert!((below - 6.2616).abs() < 1e-9, "{below}");
        assert!((above - 22.5384).abs() < 1e-9, "{above}");
        let (_, text_below) = AtomicLine::default().line_box_pt(24.0 * 1.2, 24.0, 0.936);
        assert!((text_below - 6.336).abs() < 1e-9, "{text_below}");
        assert!((equation.ascender_ratio(0.936) - EQUATION_LINE_ASCENDER_RATIO).abs() < 1e-12);
        assert!((equation.ascender_ratio(0.9724) - 0.9724).abs() < 1e-12);
        assert!((AtomicLine::default().ascender_ratio(0.936) - 0.936).abs() < 1e-12);
    }

    /// An equation set larger than its line's text makes the line the
    /// single-spaced line of text at the equation's size, although the
    /// equation's own box reaches less far: a 24 pt equation on a 20 pt
    /// line takes 28.8 pt, 6.2616 below the baseline and 22.5384 above, and
    /// the block's first baseline drops by what the text part above grew.
    #[test]
    fn an_equation_larger_than_its_text_takes_the_line_of_its_size() {
        use crate::text_block::AtomicLine;
        let equation = AtomicLine {
            above_pt: 15.0,
            below_pt: 2.0,
            size_pt: 24.0,
        };
        let (above, below) = equation.line_box_pt(20.0 * 1.2, 20.0, 0.936);
        assert!((below - 6.2616).abs() < 1e-9, "{below}");
        assert!((above - 22.5384).abs() < 1e-9, "{above}");
        let first = equation.first_offset_pt(18.782, 24.0, 20.0, 0.936);
        assert!((first - 22.5384).abs() < 1e-9, "{first}");
        // At the text's size or below, the text's line is kept.
        let small = AtomicLine {
            size_pt: 16.0,
            ..equation
        };
        let (above, below) = small.line_box_pt(20.0 * 1.2, 20.0, 0.936);
        assert!((below - 5.218).abs() < 1e-9, "{below}");
        assert!((above - 18.782).abs() < 1e-9, "{above}");
        assert!((small.first_offset_pt(18.782, 24.0, 20.0, 0.936) - 18.782).abs() < 1e-9);
    }

    /// An equation reaching further below the baseline than its size's
    /// share sets the line's part below, and the text keeps the rest of the
    /// pitch above, but no less than `EQUATION_DEEP_LINE_ABOVE_EM` of the
    /// equation's size: 7 pt deep at 20 pt, 19.01 above where the text
    /// alone takes 18.782; 5.9 deep at 17 pt beside 20 pt text, 18.1 above,
    /// and the block's first baseline raised by as much.
    #[test]
    fn an_equation_reaching_below_the_text_sets_the_part_below() {
        use crate::text_block::{AtomicLine, EQUATION_DEEP_LINE_ABOVE_EM};
        let deep = AtomicLine {
            above_pt: 12.0,
            below_pt: 7.0,
            size_pt: 20.0,
        };
        let (above, below) = deep.line_box_pt(20.0 * 1.2, 20.0, 0.936);
        assert!((below - 7.0).abs() < 1e-9, "{below}");
        assert!(
            (above - EQUATION_DEEP_LINE_ABOVE_EM * 20.0).abs() < 1e-9,
            "{above}"
        );
        let smaller = AtomicLine {
            above_pt: 10.5,
            below_pt: 5.9,
            size_pt: 17.0,
        };
        let (above, below) = smaller.line_box_pt(20.0 * 1.2, 20.0, 0.936);
        assert!((below - 5.9).abs() < 1e-9, "{below}");
        assert!((above - 18.1).abs() < 1e-9, "{above}");
        let first = smaller.first_offset_pt(18.782, 24.0, 20.0, 0.936);
        assert!((first - 18.1).abs() < 1e-9, "{first}");
        // Short of the equation size's share, the text's line is kept.
        let shallow = AtomicLine {
            below_pt: 4.0,
            ..smaller
        };
        assert!((shallow.line_box_pt(24.0, 20.0, 0.936).0 - 18.782).abs() < 1e-9);
    }

    /// A line whose equation reaches higher above the baseline than the
    /// text keeps `EQUATION_SET_LINE_BELOW_EM` below it, not the 0.2609 of
    /// a line the text sets: at 24 pt, 6.1248 pt, and the equation's own
    /// part above.
    #[test]
    fn a_line_its_equation_sets_above_keeps_the_smaller_share_below() {
        use crate::text_block::{AtomicLine, EQUATION_SET_LINE_BELOW_EM};
        let equation = AtomicLine {
            above_pt: 24.0,
            below_pt: 2.0,
            size_pt: 24.0,
        };
        let (above, below) = equation.line_box_pt(24.0 * 1.2, 24.0, 0.936);
        assert!(
            (below - EQUATION_SET_LINE_BELOW_EM * 24.0).abs() < 1e-9,
            "{below}"
        );
        assert!((above - 24.0).abs() < 1e-9, "{above}");
        // An equation passing the text's part above by less than the
        // margin leaves the text its own share below.
        let barely = AtomicLine {
            above_pt: 22.5384 + 0.1,
            below_pt: 2.0,
            size_pt: 24.0,
        };
        let (_, below) = barely.line_box_pt(24.0 * 1.2, 24.0, 0.936);
        assert!((below - 6.2616).abs() < 1e-9, "{below}");
        // Its own depth still wins where it reaches further.
        let deep = AtomicLine {
            above_pt: 24.0,
            below_pt: 9.0,
            size_pt: 24.0,
        };
        assert!((deep.line_box_pt(24.0 * 1.2, 24.0, 0.936).1 - 9.0).abs() < 1e-9);
    }

    /// A block whose first line holds only an equation shorter than the
    /// line puts its first baseline where the floor ratio puts it: at 40
    /// pt with a face of ratio 0.936 (Calibri in the heuristic table),
    /// 37.564 pt drawn at 38 where the face's own ratio gives 37.44, drawn
    /// at 37; the equation's own 30 pt and its room stay under both.
    #[test]
    fn a_block_sets_an_equation_larger_than_its_text_as_text_of_its_size() {
        // A 40 pt equation whose box reaches 35.76 pt up, its room included,
        // on a 20 pt line: the line is 40 pt text's, 48 pt with 10.436 below
        // the baseline, so the first baseline is 37.564 pt down, drawn at 38.
        let mut para = paragraph(&[("H", false), ("x", true)]);
        para.runs[0].properties.font_size = Some(Pt::new(20.0));
        para.runs[0].properties.font_family = Some("Calibri".to_string());
        para.runs[1].properties.font_size = Some(Pt::new(40.0));
        let at = crate::text_block::BlockBox {
            width: 400.0,
            height: 400.0,
            margin_left: 0.0,
            margin_right: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            anchor: crate::text_block::BlockAnchor::Top,
            is_table_cell: false,
        };
        let placed = crate::text_block::place_paragraphs(
            &[para],
            at,
            18.0,
            true,
            0.0,
            1.0,
            false,
            &crate::kinsoku::Kinsoku::default(),
            &BoxedRunMeasurer,
        );
        let px = crate::text_block::PX_PER_PT;
        assert!(
            (placed[0].baseline / px - 38.0).abs() < 1e-6,
            "{}",
            placed[0].baseline / px
        );
    }

    #[test]
    fn a_block_sets_a_line_of_only_an_equation_at_the_floor_ratio() {
        let mut para = paragraph(&[("x", true)]);
        para.runs[0].properties.font_size = Some(Pt::new(40.0));
        para.runs[0].properties.font_family = Some("Calibri".to_string());
        let at = crate::text_block::BlockBox {
            width: 400.0,
            height: 400.0,
            margin_left: 0.0,
            margin_right: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            anchor: crate::text_block::BlockAnchor::Top,
            is_table_cell: false,
        };
        let placed = crate::text_block::place_paragraphs(
            &[para],
            at,
            18.0,
            true,
            0.0,
            1.0,
            false,
            &crate::kinsoku::Kinsoku::default(),
            &BoxedRunMeasurer,
        );
        let px = crate::text_block::PX_PER_PT;
        assert!(BoxedRunMeasurer.get_ascender_ratio(Some("Calibri"), None) < 0.937);
        assert!(
            (placed[0].baseline / px - 38.0).abs() < 1e-6,
            "{}",
            placed[0].baseline / px
        );
    }

    /// A line of text after an equation steps by the equation's descent
    /// and the text's ascent, and the block's first baseline sits the
    /// equation's ascent and room below its top, as PowerPoint sets a
    /// fraction and the line after it.
    #[test]
    fn a_block_places_an_equation_line_by_its_parts_above_and_below() {
        let paras = [
            paragraph(&[("stand-in", true)]),
            paragraph(&[("words", false)]),
        ];
        let at = crate::text_block::BlockBox {
            width: 400.0,
            height: 400.0,
            margin_left: 0.0,
            margin_right: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            anchor: crate::text_block::BlockAnchor::Top,
            is_table_cell: false,
        };
        let placed = crate::text_block::place_paragraphs(
            &paras,
            at,
            18.0,
            true,
            0.0,
            1.0,
            false,
            &crate::kinsoku::Kinsoku::default(),
            &BoxedRunMeasurer,
        );
        let px = crate::text_block::PX_PER_PT;
        let on_point = crate::text_block::baseline_on_whole_point_pt;
        let above = 40.0 / px + 0.144 * 18.0;
        assert!(
            (placed[0].baseline - on_point(above) * px).abs() < 1e-6,
            "{:?}",
            placed[0].baseline
        );
        // The next baseline steps by the equation's descent and the
        // text's ascent from where the first one fell, not from the point
        // it was drawn on.
        let ratio = BoxedRunMeasurer.get_ascender_ratio(None, None);
        let step = 12.0 / px + ratio * 18.0;
        assert!(
            (placed[1].baseline - on_point(above + step) * px).abs() < 1e-6,
            "{} {}",
            placed[0].baseline,
            placed[1].baseline
        );
    }

    /// Every segment of `lines` that came from a run measuring itself.
    fn own_segments(lines: &[WrappedLine]) -> Vec<&LineSegment> {
        lines
            .iter()
            .flat_map(|line| line.segments.iter())
            .filter(|seg| seg.properties.math.is_some())
            .collect()
    }

    #[test]
    fn a_run_that_measures_itself_is_one_segment_however_long_its_text() {
        let text = "a stand-in long enough to fill several lines of this column";
        let lines = wrap(&paragraph(&[(text, true)]), OWN_ADVANCE * 1.5);
        assert_eq!(lines.len(), 1, "{lines:?}");
        let own = own_segments(&lines);
        assert_eq!(own.len(), 1, "{lines:?}");
        assert_eq!(own[0].text, text, "{lines:?}");
    }

    #[test]
    fn a_run_that_measures_itself_keeps_its_segment_with_no_text_at_all() {
        let lines = wrap(&paragraph(&[("", true)]), 200.0);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(own_segments(&lines).len(), 1, "{lines:?}");
    }

    #[test]
    fn a_run_that_measures_itself_moves_whole_when_it_does_not_fit() {
        // Room for the word and half the box: the run that measures
        // itself has to leave the line, and it is the only thing that
        // can.
        let filler = HeuristicTextMeasurer.measure_text_width(
            "filler",
            18.0,
            FontStyle::default(),
            None,
            None,
        );
        let lines = wrap(
            &paragraph(&[("filler", false), ("stand-in", true)]),
            OWN_ADVANCE.mul_add(0.5, filler),
        );
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(own_segments(&lines[..1]).is_empty(), "{lines:?}");
        assert_eq!(own_segments(&lines).len(), 1, "{lines:?}");
    }

    #[test]
    fn a_run_wider_than_the_column_is_still_never_split() {
        let lines = wrap(&paragraph(&[("stand-in", true)]), OWN_ADVANCE / 8.0);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(own_segments(&lines).len(), 1, "{lines:?}");
    }

    #[test]
    fn the_line_takes_the_box_the_run_answered_and_not_its_text() {
        let lines = wrap(&paragraph(&[("stand-in", true)]), 400.0);
        let width = crate::text_block::compute_line_natural_height(
            &lines[0].segments,
            18.0,
            1.0,
            &BoxedRunMeasurer,
        );
        // 52 px of box is 39 pt, taller than 18 pt of text at any of the
        // ratios the fallback metrics answer.
        assert!(width > 18.0 * 1.2, "got {width}");
        assert!(
            crate::text_block::atomic_line_extent_pt(
                &lines[0].segments,
                18.0,
                1.0,
                &BoxedRunMeasurer
            ) > 0.0
        );
    }

    #[test]
    fn a_paragraph_of_one_self_measuring_run_names_that_runs_size() {
        // `<a:spcBef>` and `<a:spcAft>` percentages scale the size this
        // answers, so a paragraph that is one self-measuring run has to
        // reach that run's size rather than fall through to the body's
        // default.
        let para = paragraph(&[("", true)]);
        assert!(
            (crate::text_block::get_paragraph_font_size(&para, 11.0, 1.0, &BoxedRunMeasurer)
                - 18.0)
                .abs()
                < f64::EPSILON
        );
        // A measurer that answers for nothing sees a run with no text
        // and falls through, which is what every caller had before.
        assert!(
            (crate::text_block::get_paragraph_font_size(&para, 11.0, 1.0, &HeuristicTextMeasurer)
                - 11.0)
                .abs()
                < f64::EPSILON
        );
    }

    #[test]
    fn a_measurer_that_answers_for_nothing_wraps_the_text_as_before() {
        let text = "a stand-in long enough to fill several lines of this column";
        let lines = wrap_paragraph_with_first_line(
            &paragraph(&[(text, true)]),
            &WrapColumn::new(OWN_ADVANCE * 1.5),
            18.0,
            1.0,
            &HeuristicTextMeasurer,
            &|_| None,
        );
        assert!(lines.len() > 1, "{lines:?}");
    }
}

/// The line-break rules measured in `PowerPoint`: hanging punctuation,
/// punctuation inside a word, breaking inside a word, and the widths a
/// word split by character wraps to. Every character is 10 px and a space
/// 5 px, so each case states its break by counting.
#[cfg(test)]
mod measured_breaks {
    use crate::text_model::{
        Paragraph, ParagraphProperties, RunProperties, TabStop, TabStopAlignment, TextRun,
    };
    use slideglance_units::Emu;

    use super::{WrapColumn, WrappedLine, wrap_paragraph_with_first_line};
    use crate::text_measurer::{FontStyle, TextMeasurer};

    struct TenPx;

    impl TextMeasurer for TenPx {
        fn measure_text_width(
            &self,
            text: &str,
            _font_size_pt: f64,
            _style: FontStyle,
            _font_family: Option<&str>,
            _font_family_ea: Option<&str>,
        ) -> f64 {
            text.chars()
                .map(|c| if c == ' ' { 5.0 } else { 10.0 })
                .sum()
        }

        fn get_line_height_ratio(&self, _: Option<&str>, _: Option<&str>) -> f64 {
            1.2
        }

        fn get_ascender_ratio(&self, _: Option<&str>, _: Option<&str>) -> f64 {
            0.8
        }
    }

    fn paragraph(text: &str, properties: ParagraphProperties) -> Paragraph {
        Paragraph {
            runs: vec![TextRun {
                text: text.to_owned(),
                properties: RunProperties {
                    lang: super::tests::cjk_language_of(text),
                    ..RunProperties::default()
                },
                field_type: None,
            }],
            properties,
            end_para_run_properties: None,
        }
    }

    fn lines(paragraph: &Paragraph, column: &WrapColumn) -> Vec<String> {
        wrap_paragraph_with_first_line(paragraph, column, 18.0, 1.0, &TenPx, &|_| None)
            .iter()
            .map(|line: &WrappedLine| line.segments.iter().map(|s| s.text.as_str()).collect())
            .collect()
    }

    /// A column 110 px wide, with no room beside it: eleven characters.
    fn eleven() -> WrapColumn {
        WrapColumn::new(110.0)
    }

    const ZH: &str = "這些字形大致承襲自楷書，歷經長時間";

    /// `PowerPoint` hangs the `，` that is the twelfth character past a
    /// column of eleven, both where `hangingPunct` is `1` and where
    /// nothing in the chain states it.
    #[test]
    fn closing_punctuation_hangs_past_the_column() {
        for hang in [None, Some(true)] {
            let p = paragraph(
                ZH,
                ParagraphProperties {
                    hanging_punctuation: hang,
                    ..ParagraphProperties::default()
                },
            );
            assert_eq!(
                lines(&p, &eleven()),
                ["這些字形大致承襲自楷書，", "歷經長時間"],
                "hangingPunct {hang:?}"
            );
        }
    }

    /// With `hangingPunct="0"` `PowerPoint` takes `書` down with the `，`
    /// that may not open a line.
    #[test]
    fn without_hanging_the_character_before_goes_down_with_it() {
        let p = paragraph(
            ZH,
            ParagraphProperties {
                hanging_punctuation: Some(false),
                ..ParagraphProperties::default()
            },
        );
        assert_eq!(
            lines(&p, &eleven()),
            ["這些字形大致承襲自楷", "書，歷經長時間"]
        );
    }

    /// A word wider than two columns is split by characters, and there
    /// too a closing mark that falls one past the column hangs where
    /// `hangingPunct` allows it. Where it does not, the mark stays off the
    /// line it fell past. The mark is inside the word, so the check that a
    /// word hangs when all of it but a final mark fits does not decide it.
    #[test]
    fn a_split_word_hangs_its_closing_mark_only_where_hanging_is_on() {
        let word = format!("{}.後", "x".repeat(22));
        let wrapped = |hang: Option<bool>| {
            let mut p = paragraph(
                &word,
                ParagraphProperties {
                    hanging_punctuation: hang,
                    ..ParagraphProperties::default()
                },
            );
            p.runs[0].properties.lang = Some("zh-TW".to_owned());
            lines(&p, &eleven())
        };
        assert_eq!(
            wrapped(Some(true)),
            [
                "x".repeat(11),
                format!("{}.", "x".repeat(11)),
                "後".to_owned()
            ]
        );
        let off = wrapped(Some(false));
        assert!(!off[1].ends_with('.'), "hanging is off: {off:?}");
        assert_eq!(off.concat(), word, "no character is lost: {off:?}");
    }

    /// Where `PowerPoint` puts a mark that falls one past a column of
    /// eleven, by the run's language (measured in a 13-em column, the
    /// fourteenth character the mark): Chinese hangs `」`, `）` and `！`
    /// and takes the character before `．` down; Japanese hangs `、` and
    /// `。` and takes the character before `」` down; Korean and a run
    /// naming no East Asian language let every mark open the next line.
    /// CJK equality: each script is asked the same question and answers
    /// from the one table.
    #[test]
    fn a_mark_past_the_column_breaks_as_the_runs_language_sets_it() {
        const HAN: &str = "字書寫形式臺灣香港香港";
        const KANA: &str = "いろはにほへとちりぬる";
        const HANGUL: &str = "가나다라마바사아자차카";
        let with = |base: &str, mark: char, lang: Option<&str>| {
            let mut p = paragraph(&format!("{base}{mark}與後"), ParagraphProperties::default());
            p.runs[0].properties.lang = lang.map(str::to_owned);
            let out = lines(&p, &eleven());
            if out[0].chars().count() == 12 {
                "hangs"
            } else if out[0].chars().count() == 10 {
                "takes one down"
            } else if out[1].starts_with(mark) {
                "opens the next line"
            } else {
                panic!("{base}{mark} in {lang:?}: {out:?}")
            }
        };
        for (base, mark, lang, expected) in [
            (HAN, '」', Some("zh-TW"), "hangs"),
            (HAN, '」', Some("zh-CN"), "hangs"),
            (HAN, '）', Some("zh-CN"), "hangs"),
            (HAN, '！', Some("zh-TW"), "hangs"),
            (HAN, '．', Some("zh-CN"), "takes one down"),
            (KANA, '。', Some("ja-JP"), "hangs"),
            (KANA, '、', Some("ja-JP"), "hangs"),
            (KANA, '」', Some("ja-JP"), "takes one down"),
            (KANA, '」', Some("ko-KR"), "opens the next line"),
            (HANGUL, '」', Some("ko-KR"), "opens the next line"),
            (HANGUL, '。', Some("ko-KR"), "opens the next line"),
            (HAN, '。', None, "opens the next line"),
            (HAN, '」', Some("en-US"), "opens the next line"),
            (KANA, '」', None, "opens the next line"),
        ] {
            assert_eq!(with(base, mark, lang), expected, "{base}{mark} in {lang:?}");
        }
    }

    /// Where `PowerPoint` puts a mark that ends a word fitting the column
    /// but for the mark, by the run's language. Measured in PowerPoint
    /// 16.113 for Mac: `가나다 이다`, the mark, ` 끝` at 12 pt in a column
    /// 0.3 pt wider than the text before the mark, one box per slide, and
    /// again with native text before the mark (see
    /// [`crate::kinsoku::EastAsianBreaking::hangs`] and
    /// [`crate::kinsoku::EastAsianBreaking::opens_line_on`]). A Korean run
    /// sets `이다` whole, so taking one down takes the word. CJK equality:
    /// the four scripts are each asked about the marks where they differ.
    #[test]
    fn a_mark_after_a_fitting_word_breaks_as_the_runs_language_sets_it() {
        // `가나다 이다` is 55 px; the column holds it with 2 px to spare.
        let column = WrapColumn::new(57.0);
        let first_line = |mark: char, lang: &str| {
            let mut p = paragraph(
                &format!("가나다 이다{mark} 끝"),
                ParagraphProperties::default(),
            );
            p.runs[0].properties.lang = Some(lang.to_owned());
            let out = lines(&p, &column);
            match out[0].trim_end() {
                l if l.ends_with(mark) => "hangs",
                "가나다 이다" if out[1].starts_with(mark) => "opens the next line",
                "가나다 이" | "가나다" => "takes one down",
                _ => panic!("{mark} in {lang}: {out:?}"),
            }
        };
        for (mark, lang, expected) in [
            ('.', "ko-KR", "hangs"),
            (')', "ko-KR", "hangs"),
            ('”', "ko-KR", "hangs"),
            ('．', "ko-KR", "hangs"),
            ('%', "ko-KR", "takes one down"),
            ('.', "ja-JP", "hangs"),
            (',', "ja-JP", "hangs"),
            ('、', "ja-JP", "hangs"),
            (')', "ja-JP", "takes one down"),
            ('%', "ja-JP", "takes one down"),
            ('〗', "ja-JP", "opens the next line"),
            ('～', "ja-JP", "opens the next line"),
            ('.', "zh-CN", "hangs"),
            ('！', "zh-CN", "hangs"),
            ('］', "zh-CN", "hangs"),
            ('．', "zh-CN", "takes one down"),
            ('〙', "zh-CN", "opens the next line"),
            ('ー', "zh-CN", "opens the next line"),
            ('っ', "zh-CN", "opens the next line"),
            ('」', "zh-TW", "hangs"),
            ('］', "zh-TW", "opens the next line"),
            ('｝', "zh-TW", "opens the next line"),
            ('々', "zh-TW", "opens the next line"),
            ('.', "en-US", "opens the next line"),
        ] {
            assert_eq!(first_line(mark, lang), expected, "{mark} in {lang}");
        }
    }

    /// `altLang` names the run's East Asian language as `lang` does:
    /// `en-US` beside `zh-CN` hangs as Chinese does.
    #[test]
    fn the_alternate_language_sets_the_rules_as_the_language_does() {
        let mut p = paragraph(
            "字書寫形式臺灣香港香港」與後",
            ParagraphProperties::default(),
        );
        p.runs[0].properties.lang = Some("en-US".to_owned());
        p.runs[0].properties.alt_lang = Some("zh-CN".to_owned());
        assert_eq!(lines(&p, &eleven())[0].chars().count(), 12);
    }

    /// `PowerPoint` sets `카타파하「거너더러」머버서` as one word: no break
    /// at either bracket, so a line that cannot hold the word breaks it
    /// by character and `머` follows `」` on the line the word overran.
    #[test]
    fn cjk_punctuation_inside_a_hangul_word_opens_no_break() {
        let p = paragraph(
            "가나 카타파하「거너더러」머버서어저처커터",
            ParagraphProperties::default(),
        );
        let out = lines(&p, &WrapColumn::new(115.0));
        assert_eq!(out, ["가나", "카타파하「거너더러」머", "버서어저처커터"]);
    }

    /// A word split by character wraps its first chunk to the first
    /// line's width and every chunk after it to the column's.
    #[test]
    fn a_word_split_by_character_wraps_later_chunks_to_the_column() {
        let column = WrapColumn {
            first_line_width: 150.0,
            ..WrapColumn::new(100.0)
        };
        let p = paragraph(
            "가나다라마바사아자차카타파하거너더러머버서어저처커터퍼허고노도로",
            ParagraphProperties::default(),
        );
        let out = lines(&p, &column);
        assert_eq!(out[0].chars().count(), 15, "{out:?}");
        assert_eq!(out[1].chars().count(), 10, "{out:?}");
        assert_eq!(out[2].chars().count(), 7, "{out:?}");
    }

    fn tab_advances(
        text: &str,
        stops: &[(i64, TabStopAlignment)],
        column: &WrapColumn,
    ) -> Vec<f64> {
        let props = ParagraphProperties {
            tab_stops: stops
                .iter()
                .map(|(px, alignment)| TabStop {
                    position: Emu::new(px * 9525),
                    alignment: *alignment,
                })
                .collect(),
            ..ParagraphProperties::default()
        };
        wrap_paragraph_with_first_line(&paragraph(text, props), column, 18.0, 1.0, &TenPx, &|_| {
            None
        })
        .iter()
        .flat_map(|line| line.segments.iter().filter_map(|s| s.tab_advance))
        .collect()
    }

    /// `PowerPoint` sets `Name\tRole\tScore` on a left stop at 288 px and
    /// a right one at 624 px, measured from the inset: `Role` starts at
    /// the first and `Score` ends at the second. A centred stop centres
    /// what follows it on the stop.
    #[test]
    fn a_tab_moves_the_pen_to_its_stop_by_its_alignment() {
        let column = WrapColumn::new(1000.0);
        let stops = [(288, TabStopAlignment::L), (624, TabStopAlignment::R)];
        // "Alice" is 50 px, "Engineer" 80, "98" 20.
        assert_eq!(
            tab_advances("Alice\tEngineer\t98", &stops, &column),
            [238.0, 624.0 - 368.0 - 20.0]
        );
        let centred = [(300, TabStopAlignment::Ctr)];
        assert_eq!(
            tab_advances("ab\tcdef", &centred, &column),
            [300.0 - 20.0 - 20.0]
        );
    }

    /// A right-to-left paragraph measures its stops from the right and
    /// keeps their physical sides, as `PowerPoint` sets `AB<tab>CD` in an
    /// `rtl="1"` paragraph: after a left stop `CD`'s left edge is on the
    /// stop, after a right stop its right edge, after a centred one its
    /// middle, after a default stop its right edge, and after a decimal
    /// stop the left edge of the dot of `1.5`. Each advance runs from the
    /// right: "ab" is 20 px, "cd" 20 and the stop 100 px in.
    #[test]
    fn a_right_to_left_tab_keeps_its_stops_physical_side() {
        let column = WrapColumn::new(1000.0);
        let rtl_advances = |text: &str, stops: &[(i64, TabStopAlignment)]| {
            let props = ParagraphProperties {
                rtl: true,
                tab_stops: stops
                    .iter()
                    .map(|(px, alignment)| TabStop {
                        position: Emu::new(px * 9525),
                        alignment: *alignment,
                    })
                    .collect(),
                ..ParagraphProperties::default()
            };
            wrap_paragraph_with_first_line(
                &paragraph(text, props),
                &column,
                18.0,
                1.0,
                &TenPx,
                &|_| None,
            )
            .iter()
            .flat_map(|line| line.segments.iter().filter_map(|s| s.tab_advance))
            .collect::<Vec<f64>>()
        };
        assert_eq!(
            rtl_advances("ab\tcd", &[(100, TabStopAlignment::L)]),
            [60.0]
        );
        assert_eq!(
            rtl_advances("ab\tcd", &[(100, TabStopAlignment::R)]),
            [80.0]
        );
        assert_eq!(
            rtl_advances("ab\tcd", &[(100, TabStopAlignment::Ctr)]),
            [70.0]
        );
        assert_eq!(rtl_advances("ab\tcd", &[]), [76.0]);
        // "1.5" is 30 px, "1" 10: the dot's left edge is 20 px from the
        // text's right edge, so the text starts 80 px in.
        assert_eq!(
            rtl_advances("ab\t1.5", &[(100, TabStopAlignment::Dec)]),
            [60.0]
        );
        assert_eq!(
            rtl_advances(
                "ab\tcd\tef",
                &[(100, TabStopAlignment::L), (200, TabStopAlignment::L)]
            ),
            [60.0, 80.0]
        );
    }

    /// A decimal stop puts the left edge of the first decimal separator
    /// on the stop, the separator judged in its own run's language, and
    /// ends text holding none there, as `PowerPoint` sets `12.345` and
    /// `1,234.5` in `en-US`, `1,5` in `de-DE` (on the comma) and `1,5`
    /// in `en-US` and `1.5` in `de-DE` (ending at the stop).
    #[test]
    fn a_decimal_stop_aligns_the_separator_of_the_texts_language() {
        let column = WrapColumn::new(1000.0);
        let advance = |runs: &[(&str, Option<&str>)]| -> Vec<f64> {
            let props = ParagraphProperties {
                tab_stops: vec![TabStop {
                    position: Emu::new(300 * 9525),
                    alignment: TabStopAlignment::Dec,
                }],
                ..ParagraphProperties::default()
            };
            let mut para = paragraph(runs[0].0, props);
            para.runs = runs
                .iter()
                .map(|(text, lang)| {
                    let mut run = para.runs[0].clone();
                    run.text = (*text).to_owned();
                    run.properties.lang = lang.map(str::to_owned);
                    run
                })
                .collect();
            wrap_paragraph_with_first_line(&para, &column, 18.0, 1.0, &TenPx, &|_| None)
                .iter()
                .flat_map(|line| line.segments.iter().filter_map(|s| s.tab_advance))
                .collect()
        };
        // "a" is 10 px; the stop is 300 px in.
        assert_eq!(advance(&[("a\t12.345", Some("en-US"))]), [270.0]);
        assert_eq!(advance(&[("a\t1,234.5", Some("en-US"))]), [240.0]);
        assert_eq!(advance(&[("a\t1,5", Some("de-DE"))]), [280.0]);
        assert_eq!(advance(&[("a\t1,5", Some("en-US"))]), [260.0]);
        assert_eq!(advance(&[("a\t1.5", Some("de-DE"))]), [260.0]);
        assert_eq!(advance(&[("a\t1,5", None)]), [260.0]);
        assert_eq!(
            advance(&[("a\t1", Some("en-US")), (",5", Some("de-DE"))]),
            [280.0]
        );
    }

    /// Past the stated stops, and with none, a tab goes to the next
    /// default stop, an inch apart where `defTabSz` names none; the stops
    /// count from the inset, so a line starting 30 px in is 30 px nearer.
    #[test]
    fn a_tab_past_the_stated_stops_goes_to_the_next_default_one() {
        let column = WrapColumn::new(1000.0);
        assert_eq!(tab_advances("ab\tc", &[], &column), [76.0]);
        assert_eq!(
            tab_advances("ab\tc\td", &[(40, TabStopAlignment::L)], &column),
            [20.0, 96.0 - 50.0]
        );
        let indented = WrapColumn {
            line_start: 30.0,
            first_line_start: 30.0,
            ..column
        };
        assert_eq!(tab_advances("ab\tc", &[], &indented), [46.0]);
    }

    /// `latinLnBrk` on: `PowerPoint` breaks `brow|n` and `반|포한` at the
    /// character that fills the line. Off, both words stay whole.
    #[test]
    fn breaking_inside_words_fills_the_line_to_the_character() {
        let on = ParagraphProperties {
            latin_line_break: Some(true),
            ..ParagraphProperties::default()
        };
        let column = WrapColumn::new(135.0);
        assert_eq!(
            lines(&paragraph("The quick brown fox", on.clone()), &column),
            ["The quick brow", "n fox"]
        );
        assert_eq!(
            lines(
                &paragraph("세종이 창제하여 반포한", on),
                &WrapColumn::new(95.0)
            ),
            ["세종이 창제하여 반", "포한"]
        );
        assert_eq!(
            lines(
                &paragraph("The quick brown fox", ParagraphProperties::default()),
                &column
            ),
            ["The quick", "brown fox"]
        );
    }
}

#[cfg(test)]
mod kerned_break_tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use super::tests::make_paragraph_with_props;
    use super::*;
    use crate::{CjkPlatform, FontFace, FontMapping, OpentypeTextMeasurer};
    use slideglance_units::{HundredthPt, Pt};

    fn dejavu() -> OpentypeTextMeasurer {
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("the bundled Latin face");
        let face = FontFace::from_bytes(bytes, 0).expect("parses");
        let mut fonts = BTreeMap::new();
        fonts.insert(String::from("DejaVu Sans"), face.clone());
        OpentypeTextMeasurer::from_fonts(
            fonts,
            vec![Arc::new(face)],
            FontMapping::new(),
            CjkPlatform::Other,
        )
    }

    /// A word broken by character under `latinLnBrk` is as long in the
    /// wrap as it is drawn kerned: a column between its kerned and its
    /// unkerned length holds it on one line.
    #[test]
    fn a_kerned_word_split_by_character_keeps_its_kerned_length() {
        let measurer = dejavu();
        let props = RunProperties {
            font_size: Some(Pt(24.0)),
            font_family: Some("DejaVu Sans".into()),
            kern: Some(HundredthPt::new(1200)),
            ..RunProperties::default()
        };
        let style = FontStyle::default();
        let word = "AVAVAVAVAV";
        let kerned = measurer.measure_run_width(word, 24.0, style, &props, None);
        let unkerned: f64 = word
            .chars()
            .map(|c| measurer.measure_run_width(&c.to_string(), 24.0, style, &props, None))
            .sum();
        assert!(
            kerned + 4.0 < unkerned,
            "no kerning to measure: {kerned} {unkerned}"
        );
        let mut paragraph = make_paragraph_with_props(&[word], &props);
        paragraph.properties.latin_line_break = Some(true);
        let width = f64::midpoint(kerned, unkerned);
        let lines = wrap_paragraph(&paragraph, width, 24.0, 1.0, &measurer);
        assert_eq!(
            lines.len(),
            1,
            "split at {width} px though {kerned} px fits"
        );
    }
}
