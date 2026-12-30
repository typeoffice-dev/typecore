// OOXML / OpenType identifiers are mixed-case proper nouns rather
// than code identifiers - same rationale as `mapping.rs`.
#![allow(clippy::doc_markdown)]

//! Greedy paragraph line-wrap with CJK character-boundary breaks.
//!
//! The algorithm:
//!
//! 1. Tokenize each run by splitting on whitespace / CJK boundaries:
//!    spaces and tabs become tokens of their own, each Han, kana or
//!    Hangul character is its own token, and Latin sequences form word
//!    tokens, cut behind each of their hyphens. A run whose East Asian
//!    language is Korean sets every word whole instead, Hangul and Han
//!    alike, so an 어절 stays whole unless it cannot fit its column at
//!    all. Measured in PowerPoint 16.113 for Mac (Malgun Gothic, 16 pt,
//!    2.2 and 3.1 inch columns): a run with no `lang`, or with `en-US`,
//!    `ja-JP`, `zh-CN` or `zh-TW`, breaks Hangul between any two
//!    syllables (`기술은필` / `요치`); `ko-KR`, or `altLang` `ko-KR`,
//!    breaks it between words. Embedded `\n` produces a `force_break`
//!    token.
//! 2. Mark the tokens a line may not open with: where the CJK
//!    line-breaking restrictions forbid it, so a closing bracket never
//!    opens a line and an opening one never closes it (see
//!    [`typecore_font::kinsoku`]), at a run boundary inside a word, and
//!    behind a tab.
//! 3. Greedy layout: a line takes tokens until one does not fit and ends
//!    at the last place it may, or, where it has none, at the letter its
//!    width runs out at ([`Filler`]).
//! 4. Merge consecutive same-run tokens into [`LineSegment`]s and leave
//!    out the spaces a line ends in ([`hangs_past_line`]).
//!
//! `text-wrap` algorithm - paragraph runs to wrapped output lines.
//!
//! ## Measurer abstraction
//!
//! [`TextMeasurer`] is a minimal trait so this module can stay
//! independent of the ttf-parser-backed measurer.
//! [`crate::HeuristicTextMeasurer`] delegates to
//! [`typecore_font::text_measure::measure_text_width`] and is the default for
//! callers that have not yet plugged in an opentype-backed measurer.

use typecore_font::text_model::{
    Paragraph, ParagraphAlignment, ParagraphProperties, RunProperties, TabStopAlignment, TextRun,
};
use typecore_units::Emu;

use crate::memo::wraps_of;

use typecore_font::kinsoku::{
    EastAsianBreaking, Kinsoku, KinsokuLevel, east_asian_language, forbids_break_in_run,
    forbids_spaced_break_in_run,
};
use typecore_font::shaping::ADVANCE_GRID_PX;
use typecore_font::text_measure::is_cjk_codepoint;
use typecore_font::text_measurer::{AtomicRunBox, FontStyle, TextMeasurer};
use unicode_segmentation::UnicodeSegmentation;

pub use typecore_font::line_metrics::DEFAULT_FONT_SIZE;

/// How far a line's measured width may exceed its column and still fit:
/// float noise only.
///
/// PowerPoint lets no line run past its column. Measured in PowerPoint
/// 16.113 for Mac, a 2.2 in box of 16 pt Yu Gothic (a 144 pt column) set
/// eight kana to a line where nine measure 148.6 pt at PowerPoint's
/// advances; the lines it keeps whole measure within the column once
/// advances are on its grid ([`typecore_font::shaping::ADVANCE_GRID_PX`]).
const FIT_EPSILON_PX: f64 = 1e-6;

/// The room a line has in a column `width` px wide: the width on
/// PowerPoint's advance grid ([`typecore_font::shaping::ADVANCE_GRID_PX`]),
/// rounded down, so a line whose kerning leaves it off the grid fits
/// only where the grid step it reaches into does.
///
/// Measured in PowerPoint 16.113 for Mac on the vertical probe deck
/// (`SlideGlance/slideglance:testing/corpus/decks/probes/vertical.pptx`, slides 19 to 22),
/// measures 0.05 px apart: five words of Calibri 24 pt `i`, 159 pt on
/// the grid, fit a 159 pt measure and break in one 0.05 px shorter; `the
/// frame it is set in at`, 217.78 pt with its three kerned pairs, breaks
/// in a measure 0.15 px past 217.75 pt and fits one 0.2 px past it, where
/// the grid step 217.875 pt lies, between 3.75 pt and 3.6 pt insets and
/// in `vert` boxes alike.
pub(crate) fn line_room(width: f64) -> f64 {
    (width / ADVANCE_GRID_PX + FIT_EPSILON_PX).floor() * ADVANCE_GRID_PX
}

/// The narrowest column that holds a line `width` px wide: `width` on the
/// advance grid, rounded up, whose room (`line_room`) is that width
/// again. A caller that sizes a column from the words it will wrap in it
/// asks this, so the widest line stays whole when it is off the grid.
#[must_use]
pub fn column_holding(width: f64) -> f64 {
    (width / ADVANCE_GRID_PX - FIT_EPSILON_PX).ceil() * ADVANCE_GRID_PX
}

/// Bond between a run's text fragment and its source run properties.
///
/// A wrapped line owns one or more contiguous segments. Two consecutive
/// segments always have *different* source run indices, since adjacent
/// segments from the same run are merged.
#[derive(Clone, Debug, PartialEq)]
pub struct LineSegment {
    /// The run's text on the line, without the spaces the line ends in; a
    /// soft hyphen the line breaks at reads as the hyphen drawn there.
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
    /// Whether a line break of the text ends it (`<a:br>`, a `\n`).
    pub broken: bool,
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
    run: &TextRun,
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
    let Some(tokens) = paragraph_tokens(
        paragraph,
        column,
        default_font_size,
        font_scale,
        (measurer, chain_for_run),
        None,
    ) else {
        return vec![WrappedLine::default()];
    };
    let sizes = (default_font_size, font_scale);
    let part_width = part_measure(paragraph, sizes, measurer, chain_for_run);
    let part_steps = part_advances(paragraph, sizes, measurer, chain_for_run);
    let ruler = TabRuler::new(&paragraph.properties);
    let filler = filler(paragraph, column, &ruler, (&part_width, &part_steps));
    filler
        .fill(&tokens, FillState::default(), Vec::new(), &mut |_, _| {
            Fill::Go
        })
        .0
}

/// Like [`wrap_paragraph_with_first_line`], each run measured in the faces it names: through
/// the lines a memo `measurer` keeps ([`TextMeasurer::memo`], [`incremental`]) when it
/// keeps them, laying out again only the lines an edit changed. The lines are the same.
#[must_use]
pub fn wrap_paragraph_in(
    paragraph: &Paragraph,
    column: &WrapColumn,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> Vec<WrappedLine> {
    match measurer
        .memo()
        .and_then(|(memo, context)| wraps_of(memo).map(|wraps| (wraps, context)))
    {
        Some((wraps, context)) => wraps.wrap(
            paragraph,
            column,
            (default_font_size, font_scale),
            measurer,
            context,
        ),
        None => wrap_paragraph_with_first_line(
            paragraph,
            column,
            default_font_size,
            font_scale,
            measurer,
            &|_| None,
        ),
    }
}

/// `paragraph`'s tokens, measured (their pieces from `pieces` where it holds them) and
/// marked where a line may not open; `None` for a paragraph that is one empty line.
fn paragraph_tokens(
    paragraph: &Paragraph,
    column: &WrapColumn,
    default_font_size: f64,
    font_scale: f64,
    (measurer, chain_for_run): (&dyn TextMeasurer, &ChainFor<'_>),
    pieces: Option<&dyn FragmentPieces>,
) -> Option<Vec<Token>> {
    if paragraph.runs.is_empty()
        || !paragraph
            .runs
            .iter()
            .any(|r| run_has_content(r, default_font_size, font_scale, measurer))
    {
        return None;
    }
    let breaks = word_breaks(&paragraph.properties);
    let mut tokens = tokenize_runs(
        &paragraph.runs,
        breaks,
        default_font_size,
        font_scale,
        measurer,
        chain_for_run,
        pieces,
    );
    mark_no_break_before(&mut tokens, &paragraph.runs, &column.kinsoku, breaks);
    (!tokens.is_empty()).then_some(tokens)
}

/// The `font-family` chain a run is measured with ([`wrap_paragraph_with_chain`]).
type ChainFor<'a> = dyn Fn(&RunProperties) -> Option<String> + 'a;

/// Where a paragraph's words may break, as its own properties say.
fn word_breaks(properties: &ParagraphProperties) -> WordBreaks {
    WordBreaks {
        inside_latin_words: properties.latin_line_break.unwrap_or(false),
        east_asian_words_whole: properties.east_asian_line_break == Some(false),
    }
}

/// The width of a part of a token of `paragraph`, measured as the token was.
fn part_measure<'a>(
    paragraph: &'a Paragraph,
    (default_font_size, font_scale): (f64, f64),
    measurer: &'a dyn TextMeasurer,
    chain_for_run: &'a ChainFor<'a>,
) -> impl Fn(&Token, &str) -> f64 + 'a {
    move |token: &Token, text: &str| -> f64 {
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
    }
}

/// How far each character of a part of a token of `paragraph` moves the pen.
fn part_advances<'a>(
    paragraph: &'a Paragraph,
    (default_font_size, font_scale): (f64, f64),
    measurer: &'a dyn TextMeasurer,
    chain_for_run: &'a ChainFor<'a>,
) -> impl Fn(&Token, &str) -> Vec<f64> + 'a {
    move |token: &Token, text: &str| -> Vec<f64> {
        paragraph
            .runs
            .get(token.run_index)
            .map_or_else(Vec::new, |run| {
                let props = &run.properties;
                char_steps(
                    measurer,
                    text,
                    effective_font_size(props, default_font_size, font_scale),
                    style_of(props),
                    props,
                    chain_for_run(props).as_deref(),
                )
            })
    }
}

/// How the letters of a run of `props` are styled.
fn style_of(props: &RunProperties) -> FontStyle {
    FontStyle {
        bold: props.bold.unwrap_or(false),
        italic: props.italic.unwrap_or(false),
    }
}

/// Whether closing punctuation that does not fit a line of a paragraph of `properties` hangs past
/// its column: as `@hangingPunct` says, and never where `algn` is `justLow` or `thaiDist`.
///
/// Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/justified-text`): the lines
/// of a Japanese paragraph broke under `justLow` and `thaiDist` where they break under
/// `hangingPunct="0"`, and under `just` and `dist` where they break under `l`.
pub(crate) fn hangs_marks(properties: &ParagraphProperties) -> bool {
    properties.hanging_punctuation.unwrap_or(true)
        && !matches!(
            properties.alignment,
            Some(ParagraphAlignment::JustLow | ParagraphAlignment::ThaiDist)
        )
}

/// What fills `paragraph`'s lines in `column`.
fn filler<'a>(
    paragraph: &'a Paragraph,
    column: &'a WrapColumn,
    ruler: &'a TabRuler,
    (part_width, part_steps): (&'a PartWidth<'a>, &'a PartSteps<'a>),
) -> Filler<'a> {
    Filler {
        runs: &paragraph.runs,
        available_width: line_room(column.width).max(1.0),
        first_line_width: line_room(column.first_line_width).max(1.0),
        hanging: hangs_marks(&paragraph.properties),
        ruler,
        starts: (column.first_line_start, column.line_start),
        part_width,
        part_steps,
    }
}

mod breaks;
pub mod incremental;
mod lines;
mod tabs;
mod tokens;
mod tracking;

#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
mod hangul_wrap_tests;

#[cfg(test)]
mod kinsoku_wrap_tests;

#[cfg(test)]
mod break_opportunity_tests;

#[cfg(test)]
mod tracking_tests;

#[cfg(test)]
mod kinsoku_level_tests;

#[cfg(test)]
mod atomic_run_tests;

#[cfg(test)]
mod measured_breaks;

#[cfg(test)]
mod kerned_break_tests;

use breaks::*;
use lines::*;
use tabs::*;
use tokens::*;

pub(crate) use breaks::shows;
pub(crate) use tabs::hangs_past_line;
pub(crate) use tokens::SOFT_HYPHEN;
pub use tracking::*;
