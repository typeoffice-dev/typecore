//! `<a:bodyPr vert="wordArtVert">`: every character upright, one under
//! another, in columns that run from the box's left inset to the right
//! (SlideGlance 1's `text/stacked.rs`).
//!
//! PowerPoint draws the characters of every run, Latin and digits
//! included, standing upright, each in a cell whose height is the face's
//! own ([`typecore_font::stacked_cell_of`]: 7/6 of its single-line
//! extent, so Malgun Gothic at 18 pt steps 27.94 pt and Yu Gothic 31.62)
//! whatever the paragraph's line spacing. A column is as wide as its cells
//! are tall and each character stands centred across it; the next column
//! follows by the cell, and between two columns of different sizes by the
//! mean of their cells. A column holds as many cells as the box's height
//! between its insets does, and the next character opens the next column;
//! each paragraph opens a column of its own. A cell's baseline stands its
//! descent above the cell's bottom. A bracket, a stop, a long vowel mark or
//! a dash steps down the column by its own advance instead
//! ([`mark_step`]). Nothing turns.

use typecore_font::text_model::{
    Paragraph, ParagraphAlignment, RunProperties, TextBody, TextRun, WrapMode,
};
use typecore_font::{
    FontStyle, Kinsoku, TextMeasurer, east_asian_language, forbids_break_in_run,
    is_east_asian_language,
};

use super::spread::{Cluster, spread};
use crate::text_block::PX_PER_PT;

/// One stacked cell in px: its height down the column, how far its
/// baseline stands above its bottom, and the width of the column the
/// face's cells make.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellPx {
    pub pitch: f64,
    pub descent: f64,
    pub across: f64,
}

/// How a mark steps down a stacked column in place of the face's cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MarkStep {
    /// By the vertical advance of the character's own glyph.
    Upright,
    /// By its horizontal advance: a mark a vertical line turns sideways.
    Sideways,
}

/// The step a full-width mark takes down a stacked column, or `None` for
/// a character that takes the face's cell.
///
/// Measured in PowerPoint 16.113 for Mac on the vertical probe deck
/// (`vertical.pptx`, slides 23 to 27), 18 pt marks between ideographs or
/// Hangul in Yu Gothic, Meiryo, Malgun Gothic, Batang, Microsoft YaHei,
/// SimSun, Microsoft JhengHei and MingLiU: the ideographic comma and full
/// stop, the corner, white corner, double angle, angle, lenticular,
/// tortoise-shell, square and curly brackets, the parentheses, the long
/// vowel mark and the full-width tilde step the `vmtx` advance of their
/// own glyph; the ellipses and the horizontal bar step their width. CJK
/// equality: the marks are the same in every script.
fn mark_step(ch: char) -> Option<MarkStep> {
    match ch {
        '\u{3001}'
        | '\u{3002}'
        | '\u{3008}'..='\u{3011}'
        | '\u{3014}'
        | '\u{3015}'
        | '\u{30FC}'
        | '\u{FF08}'
        | '\u{FF09}'
        | '\u{FF3B}'
        | '\u{FF3D}'
        | '\u{FF5B}'
        | '\u{FF5D}'
        | '\u{FF5E}' => Some(MarkStep::Upright),
        '\u{2015}' | '\u{2025}' | '\u{2026}' => Some(MarkStep::Sideways),
        _ => None,
    }
}

/// Whether a stacked line holding `text` (one character) in a run with
/// `props` may not open a column: its character is one the kinsoku rules
/// keep from opening a line, so PowerPoint hangs it past the end of the
/// column before it (Microsoft YaHei's `。` and Microsoft JhengHei's `，`
/// stand as a seventeenth cell below a column that holds sixteen).
#[must_use]
pub fn hangs(text: &str, props: &RunProperties, rules: &Kinsoku) -> bool {
    let Some(ch) = text.chars().next() else {
        return false;
    };
    let language = east_asian_language(props.lang.as_deref(), props.alt_lang.as_deref());
    // An ideograph before the character forbids nothing on its own, so a
    // forbidden break is the character's own refusal to open a line.
    forbids_break_in_run('\u{4E00}', ch, rules, language, false)
}

/// The cell `text` (a line's one character, or nothing for an empty line)
/// of a run with `props` takes at `size_pt`, as `measurer` reads the face
/// the character is drawn in: the face's cell, or a mark's own step
/// ([`mark_step`]).
///
/// Each character takes the cell of its own face. Measured in PowerPoint
/// 16.114 for Mac (`testing/powerpoint-probes/autofit`, `wordArtVert` resized
/// to its text with `wrap="none"`): an 18 pt `ko-KR` run of nine Hangul and
/// four spaces and an `en-US` run of one digit, the theme naming Calibri and
/// no Hangul face, stand 379.55 pt down their column, nine Malgun Gothic
/// cells (27.94 pt) and five Calibri cells (25.62 pt); the run's one face
/// would give 391.1 or 358.7 pt.
///
/// PowerPoint draws a mark in its vertical form, which this drawing does
/// not, so where the mark stands in its cell is not read from PowerPoint:
/// its baseline keeps the face's descent above the cell's bottom, or the
/// whole step where the step is shorter.
#[must_use]
pub fn cell_px(
    measurer: &dyn TextMeasurer,
    text: &str,
    props: &RunProperties,
    size_pt: f64,
) -> CellPx {
    let cell = measurer.stacked_cell(text, props);
    let px = size_pt * PX_PER_PT;
    let face = CellPx {
        pitch: cell.pitch * px,
        descent: cell.descent * px,
        across: cell.pitch * px,
    };
    let mut chars = text.chars();
    let (Some(ch), None) = (chars.next(), chars.next()) else {
        return face;
    };
    let Some(step) = mark_step(ch) else {
        return face;
    };
    let style = FontStyle {
        bold: props.bold.unwrap_or(false),
        italic: props.italic.unwrap_or(false),
    };
    let pitch = match step {
        MarkStep::Upright => measurer.measure_upright_advance(text, size_pt, style, props, None),
        MarkStep::Sideways => measurer.measure_run_width(text, size_pt, style, props, None),
    };
    CellPx {
        pitch,
        descent: face.descent.min(pitch),
        across: face.across,
    }
}

/// Where a stacked box's lines go: one character per line, down a column
/// until the box's height is used, then at the top of the next column to
/// the right (to the left for `wordArtVertRtl`).
///
/// In a table cell the columns take words: a word that does not fit what
/// is left of a column opens the next one, a word taller than a column
/// breaks into columns of the characters that fit, at least one each, and
/// a space never opens a column. A column whose left edge lies outside the
/// cell's text area is not drawn. Measured in PowerPoint 16.113.4 for Mac
/// (`testing/powerpoint-probes/vrt-variants`, `wordart-vert-cells`): 12 pt
/// Calibri in a cell 127.8 pt tall between its margins stood `vert`,
/// `over`, `three` and `rows,` in four columns 17 pt apart, the fifth
/// column past the cell's right edge left out; in a cell lower than one
/// character, `turn` stood one letter a column, right to left under
/// `wordArtVertRtl`, as many columns as start inside the text area.
#[derive(Debug, Clone, Copy)]
pub struct StackedColumns {
    /// The height a column has for its cells, in px.
    height: f64,
    /// The width the columns stand in, in px, and whether they run right
    /// to left across it.
    across: Option<(f64, bool)>,
    /// Whether a column takes words rather than characters.
    words: bool,
    /// How much of the current column its cells use, in px.
    used: f64,
    /// The widest column a cell of the current column makes, in px.
    pitch: f64,
    /// The last placed cell's baseline below the column's top, in px.
    baseline: f64,
    /// How far right of the first column the current one stands, in px.
    x: f64,
    started: bool,
}

/// One column of a stacked box as it was filled, in px: where it stands
/// right of the first column's left edge, how wide its cells make it, and
/// how far down it its cells reach; the paragraph and the stacked line
/// (one character each, counted from the paragraph's first) it opens with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StackedColumn {
    pub paragraph: usize,
    pub line: usize,
    pub x: f64,
    pub pitch: f64,
    pub length: f64,
}

/// A cell of a stacked column as a cluster of a line, as wide as it steps down the column: of the
/// character `ch` of a run with `props`, `size_pt` high.
pub(super) fn cell_of_column(
    ch: Option<char>,
    cell: CellPx,
    size_pt: f64,
    props: &RunProperties,
) -> Cluster {
    Cluster {
        ch,
        width: cell.pitch,
        em: size_pt * PX_PER_PT,
        east_asian: is_east_asian_language(props.lang.as_deref()),
        letters: 1,
        joint: None,
        kashida: None,
    }
}

/// The cells of a stacked column, in order, and the alignment that sets them down it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct ColumnCells {
    alignment: Option<ParagraphAlignment>,
    cells: Vec<Cluster>,
}

impl ColumnCells {
    pub(super) fn new(alignment: Option<ParagraphAlignment>) -> Self {
        Self {
            alignment,
            cells: Vec::new(),
        }
    }

    pub(super) fn push(&mut self, cell: Cluster) {
        self.cells.push(cell);
    }

    /// How far down each cell moves in a column `room` px long, and how much of the room stands
    /// after it; `length` is how far down the column its cells reach, `wraps` whether the box
    /// breaks its columns at its height and `ends_paragraph` whether the paragraph ends in this
    /// one.
    ///
    /// Under `ctr` half of what the cells leave of the room stands before them, under `r` all
    /// of it; a column longer than the room moves up. Measured in PowerPoint 16.114 for Mac
    /// (`wordArtVert` and `wordArtVertRtl`, 18 pt Korean and a digit, `noAutofit`): in a box
    /// 216 pt tall wrapping, under `algn="r"` each column ends at the foot of the text area,
    /// the full ones and the shorter last alike (the last glyphs end at 284.7 and 283.5 pt, the
    /// text area at 284.4 pt), and under `algn="ctr"` each stands half its spare length lower
    /// (8.9 pt for a column of 190.9 pt in 208.8 pt); in a box 60 pt tall not wrapping, a
    /// column of 379.5 pt ends at the foot under `r` and runs 163.4 pt above the text area
    /// under `ctr`.
    ///
    /// The other alignments spread a column over the room as they do a line ([`spread`]), the
    /// paragraph's last under `dist` alone, and a mark that hangs starts at the foot. Measured in
    /// the same version (`testing/powerpoint-probes/line-ends`, 14 pt in a box 180 pt tall): of
    /// Korean and Japanese every cell opens under `just` and `dist`, of Latin the spaces under
    /// `just`, `justLow` and `thaiDist` and every cell under `dist`.
    pub(super) fn moves(
        &self,
        room: f64,
        length: f64,
        (wraps, ends_paragraph): (bool, bool),
    ) -> Vec<(f64, f64)> {
        let whole = |dy: f64| vec![(dy, 0.0); self.cells.len()];
        let alignment = match self.alignment {
            Some(ParagraphAlignment::Ctr) => return whole((room - length) * 0.5),
            Some(ParagraphAlignment::R) => return whole(room - length),
            Some(alignment) if alignment.spreads() => alignment,
            _ => return whole(0.0),
        };
        let last_filled = alignment == ParagraphAlignment::Dist;
        let ends_words = |cell: &Cluster| cell.ch.is_none_or(|ch| !ch.is_whitespace());
        let Some(last) = self.cells.iter().rposition(ends_words) else {
            return whole(0.0);
        };
        if !wraps || (ends_paragraph && !last_filled) {
            return whole(0.0);
        }
        let held = &self.cells[..=last];
        let left = room - held.iter().map(|cell| cell.width).sum::<f64>();
        let hung = if left < 0.0 { held[last].width } else { 0.0 };
        let Some(openings) = spread(alignment, held, left + hung, false) else {
            return whole(if ends_paragraph && left > 0.0 {
                left / 2.0
            } else {
                0.0
            });
        };
        let mut moved = 0.0;
        (0..self.cells.len())
            .map(|i| {
                let after = openings.get(i).map_or(0.0, |opening| opening.after);
                let dy = moved;
                moved += after;
                (dy, after)
            })
            .collect()
    }
}

/// The width a stacked box's `columns` stand in side by side, and the
/// length of the longest, in px: what the box needs across and down to
/// hold its characters.
#[must_use]
pub fn stacked_extent(columns: &[StackedColumn]) -> (f64, f64) {
    let across = columns.iter().map(|c| c.x + c.pitch).fold(0.0, f64::max);
    let down = columns.iter().map(|c| c.length).fold(0.0, f64::max);
    (across, down)
}

/// What a stacked line holds besides its cell, for columns taking words.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StackedWord {
    /// The cells, in px down the column, of the word this line's character
    /// opens; `None` for a character inside a word or a space.
    pub opens: Option<f64>,
    /// Whether the character is a space.
    pub space: bool,
}

/// What each of a paragraph's stacked lines is to its word, from each
/// line's character and its cell down the column ([`StackedWord`]): a
/// character after a space or opening the paragraph opens a word as tall
/// as the cells up to the next space.
#[must_use]
pub fn stacked_words(lines: &[(&str, f64)]) -> Vec<StackedWord> {
    let is_space = |text: &str| !text.is_empty() && text.chars().all(char::is_whitespace);
    (0..lines.len())
        .map(|i| {
            let (text, _) = lines[i];
            if is_space(text) {
                return StackedWord {
                    opens: None,
                    space: true,
                };
            }
            let opens_word = i == 0 || is_space(lines[i - 1].0);
            StackedWord {
                opens: opens_word.then(|| {
                    lines[i..]
                        .iter()
                        .take_while(|(t, _)| !is_space(t))
                        .map(|(_, pitch)| pitch)
                        .sum()
                }),
                space: false,
            }
        })
        .collect()
}

impl StackedColumns {
    /// Columns `height` px tall.
    #[must_use]
    pub fn new(height: f64) -> Self {
        Self {
            height,
            across: None,
            words: false,
            used: 0.0,
            pitch: 0.0,
            baseline: 0.0,
            x: 0.0,
            started: false,
        }
    }

    /// The columns standing in `width` px, running right to left when
    /// `rtl` says so.
    #[must_use]
    pub fn across(mut self, width: f64, rtl: bool) -> Self {
        self.across = Some((width, rtl));
        self
    }

    /// The columns taking words, as a table cell's do.
    #[must_use]
    pub fn taking_words(mut self, words: bool) -> Self {
        self.words = words;
        self
    }

    /// The current column ([`StackedColumn`]), opened with stacked line
    /// `line` of paragraph `paragraph`; `None` before the first line.
    #[must_use]
    pub fn current(&self, paragraph: usize, line: usize) -> Option<StackedColumn> {
        self.started.then_some(StackedColumn {
            paragraph,
            line,
            x: self.x,
            pitch: self.pitch,
            length: self.used,
        })
    }

    /// Places the next line, a character in `cell`; `opens_paragraph`
    /// says it is its paragraph's first and `hangs` that its character
    /// may not open a column, so it stays at the end of the current one.
    /// Answers whether it opens a new column.
    pub fn place(&mut self, cell: CellPx, opens_paragraph: bool, hangs: bool) -> bool {
        self.place_in_words(cell, opens_paragraph, hangs, StackedWord::default())
    }

    /// [`Self::place`] for columns taking words, `word` saying what the
    /// character is to its word.
    pub fn place_in_words(
        &mut self,
        cell: CellPx,
        opens_paragraph: bool,
        hangs: bool,
        word: StackedWord,
    ) -> bool {
        // A hair of tolerance: cells that fill the column to within
        // rounding still fit it.
        const EPSILON: f64 = 0.01;
        let overflows = self.used + cell.pitch > self.height + EPSILON;
        let breaks = if self.words {
            let word_leaves = word
                .opens
                .is_some_and(|w| self.used > 0.0 && self.used + w > self.height + EPSILON);
            !word.space && (word_leaves || overflows)
        } else {
            !hangs && overflows
        };
        let opens = if !self.started {
            self.started = true;
            self.pitch = cell.across;
            self.used = 0.0;
            false
        } else if opens_paragraph || breaks {
            // Columns abut: two columns' centres stand the mean of their
            // cells apart.
            self.x += self.pitch;
            self.pitch = cell.across;
            self.used = 0.0;
            true
        } else {
            self.pitch = self.pitch.max(cell.across);
            false
        };
        self.used += cell.pitch;
        self.baseline = self.used - cell.descent;
        opens
    }

    /// The left edge of the current column right of the first column's
    /// place: the left of the width they stand in, or for columns running
    /// right to left its right less the column.
    #[must_use]
    pub fn x(&self) -> f64 {
        match self.across {
            Some((width, true)) => width - self.x - self.pitch,
            _ => self.x,
        }
    }

    /// Where a character `width` px wide starts, right of the first
    /// column's left edge: centred across the current column.
    #[must_use]
    pub fn x_for(&self, width: f64) -> f64 {
        self.x() + (self.pitch - width) / 2.0
    }

    /// Whether the current column is drawn: in a table cell, where the
    /// columns take words, when its left edge lies within the width the
    /// columns stand in; always elsewhere.
    #[must_use]
    pub fn shows(&self) -> bool {
        const EPSILON: f64 = 0.01;
        match self.across {
            Some((width, _)) if self.words => (-EPSILON..width - EPSILON).contains(&self.x()),
            _ => true,
        }
    }

    /// The last placed line's baseline below the column's top, in px.
    #[must_use]
    pub fn baseline(&self) -> f64 {
        self.baseline
    }
}

/// The body with every character on a line of its own and its text laid
/// out horizontally, which is what a stacked box is: `wrap` is on so each
/// break is taken, and the paragraphs, their runs' properties and their
/// alignment are kept. A run's characters are joined by line breaks, and a
/// run after another run in the same paragraph opens with one, so two runs
/// never share a line. A break the run already carries is kept, so
/// stacking a stacked body changes nothing.
#[must_use]
pub fn stacked_body(body: &TextBody) -> TextBody {
    let mut stacked = body.clone();
    stacked.body_properties.wrap = WrapMode::Square;
    for paragraph in &mut stacked.paragraphs {
        stack_paragraph(paragraph);
    }
    stacked
}

fn stack_paragraph(paragraph: &mut Paragraph) {
    let mut opened = false;
    for run in &mut paragraph.runs {
        if run.text.is_empty() {
            continue;
        }
        run.text = stack_run(run, opened);
        opened = true;
    }
}

/// `run`'s text with a break between every two characters, and one in
/// front when `after_another` says a run precedes it on the line.
fn stack_run(run: &TextRun, after_another: bool) -> String {
    let mut out = String::with_capacity(run.text.len() * 2);
    if after_another && !run.text.starts_with('\n') {
        out.push('\n');
    }
    let mut first = true;
    for ch in run.text.chars() {
        if ch == '\n' {
            out.push('\n');
            first = true;
            continue;
        }
        if !first {
            out.push('\n');
        }
        out.push(ch);
        first = false;
    }
    out
}
