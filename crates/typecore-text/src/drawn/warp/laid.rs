//! A warped body's lines laid out unwarped, and the outlines of their
//! glyphs before the warp bends them (SlideGlance 1's `lay_out_lines` and
//! `outlines_of` of `text/warp_path.rs`).

use typecore_font::text_model::{ParagraphAlignment, RunProperties, TextBody};
use typecore_font::{
    CharacterGlyphs, FontStyle, OutlineCommand, TextMeasurer, effective_alignment,
    glyph_is_coloured, glyph_outline, is_east_asian_language,
};
use typecore_units::Pt;

use super::LINE_HEIGHT_EM;
use crate::drawn::spread::{Cluster, spread};
use crate::text_block::PX_PER_PT;

/// The size a run stating none is drawn at, in pt.
const DEFAULT_SIZE_PT: f64 = 18.0;

/// One character of the body, laid out unwarped: where it came from, its
/// pen position on its line, its advance and its glyphs.
pub(super) struct LaidChar<'a> {
    pub(super) ch: char,
    pub(super) paragraph: usize,
    pub(super) run: usize,
    pub(super) props: &'a RunProperties,
    pub(super) glyphs: Option<CharacterGlyphs>,
    pub(super) x: f64,
    pub(super) advance: f64,
}

/// One unwarped line: its characters, width, height and alignment.
pub(super) struct LaidLine<'a> {
    pub(super) chars: Vec<LaidChar<'a>>,
    pub(super) width: f64,
    pub(super) font_px: f64,
    pub(super) alignment: ParagraphAlignment,
}

/// One glyph's outline in the unwarped layout.
pub(super) struct Outline {
    pub(super) paragraph: usize,
    pub(super) run: usize,
    pub(super) text: String,
    pub(super) commands: Vec<OutlineCommand>,
}

fn size_pt(props: &RunProperties) -> f64 {
    props.font_size.map_or(DEFAULT_SIZE_PT, Pt::raw)
}

fn font_px(props: &RunProperties) -> f64 {
    size_pt(props) * PX_PER_PT
}

fn style_of(props: &RunProperties) -> FontStyle {
    FontStyle {
        bold: props.bold.unwrap_or(false),
        italic: props.italic.unwrap_or(false),
    }
}

/// The body's lines unwarped: each paragraph broken at `wrap_width` (at the
/// last space that fits, or between characters for a word wider than the
/// line), or not at all when `wrap_width` is `None`. A character is as wide
/// as the measurer measures it alone, and drawn with the glyphs the measurer
/// shaped its whole run into. A line its paragraph's alignment fills the
/// column with ([`openings`]) is as wide as `wrap_width`.
pub(super) fn lay_out_lines<'a>(
    body: &'a TextBody,
    measurer: &dyn TextMeasurer,
    wrap_width: Option<f64>,
) -> Vec<LaidLine<'a>> {
    let mut lines = Vec::new();
    for (p, paragraph) in body.paragraphs.iter().enumerate() {
        let alignment = effective_alignment(&paragraph.properties).unwrap_or(ParagraphAlignment::L);
        let spread_by = paragraph.properties.alignment.filter(|a| a.spreads());
        let mut chars: Vec<LaidChar<'a>> = Vec::new();
        for (r, run) in paragraph.runs.iter().enumerate() {
            let props = &run.properties;
            let (size, style) = (size_pt(props), style_of(props));
            let shaped = measurer.measure_run_glyphs(&run.text, size, style, props, None);
            for (k, ch) in run.text.chars().enumerate() {
                let advance = measurer.measure_text_width(
                    ch.encode_utf8(&mut [0; 4]),
                    size,
                    style,
                    props.font_family.as_deref(),
                    props.font_family_ea.as_deref(),
                );
                chars.push(LaidChar {
                    ch,
                    paragraph: p,
                    run: r,
                    props,
                    glyphs: shaped.glyphs.get(k).cloned().flatten(),
                    x: 0.0,
                    advance,
                });
            }
        }
        let paragraph_px = chars
            .first()
            .map(|c| font_px(c.props))
            .or_else(|| paragraph.end_para_run_properties.as_ref().map(font_px))
            .unwrap_or(DEFAULT_SIZE_PT * PX_PER_PT);
        let mut broken = break_lines(chars, wrap_width).into_iter().peekable();
        while let Some(mut line) = broken.next() {
            // Trailing spaces hang past the line's end and take no room.
            while line.last().is_some_and(|c| c.ch == ' ') {
                line.pop();
            }
            let filled = spread_by
                .filter(|a| broken.peek().is_some() || *a == ParagraphAlignment::Dist)
                .zip(wrap_width)
                .map(|(by, column)| openings(&line, by, column, paragraph.properties.rtl))
                .unwrap_or_default();
            let mut x = 0.0;
            for (k, c) in line.iter_mut().enumerate() {
                c.x = x;
                x += c.advance + filled.get(k).copied().unwrap_or(0.0);
            }
            let font_px = line
                .iter()
                .map(|c| font_px(c.props))
                .reduce(f64::max)
                .unwrap_or(paragraph_px);
            lines.push(LaidLine {
                chars: line,
                width: x,
                font_px,
                alignment,
            });
        }
    }
    lines
}

/// How much further each character after one of `line` stands on a line `alignment` fills its
/// `column` px wide with, as an unwarped line is filled ([`spread`]).
///
/// PowerPoint 16.114 for Mac set each line of a `textPlain` and a `textWave1` body over its box
/// under `dist` before it bent them: `one two three four`, 160.5 pt at 20 pt in a box 210 pt
/// wide, drew its letters 0.764 times as wide as under `l`
/// (`testing/powerpoint-probes/justified-text`).
fn openings(
    line: &[LaidChar<'_>],
    alignment: ParagraphAlignment,
    column: f64,
    rtl: bool,
) -> Vec<f64> {
    let mut clusters: Vec<Cluster> = Vec::with_capacity(line.len());
    // The last character of each cluster.
    let mut ends: Vec<usize> = Vec::with_capacity(line.len());
    for (k, c) in line.iter().enumerate() {
        let carried = c.glyphs.as_ref().is_some_and(|g| g.glyphs.is_empty());
        if let (true, Some(cluster), Some(end)) = (carried, clusters.last_mut(), ends.last_mut()) {
            cluster.width += c.advance;
            *end = k;
            continue;
        }
        clusters.push(Cluster {
            ch: Some(c.ch),
            width: c.advance,
            em: font_px(c.props),
            east_asian: is_east_asian_language(c.props.lang.as_deref()),
            letters: 1,
            joint: None,
            kashida: None,
        });
        ends.push(k);
    }
    let room = column - line.iter().map(|c| c.advance).sum::<f64>();
    let mut out = vec![0.0; line.len()];
    let spread = spread(alignment, &clusters, room, rtl).unwrap_or_default();
    for (end, opening) in ends.into_iter().zip(spread) {
        out[end] = opening.after;
    }
    out
}

/// `chars` broken into lines no wider than `wrap_width`.
fn break_lines(chars: Vec<LaidChar<'_>>, wrap_width: Option<f64>) -> Vec<Vec<LaidChar<'_>>> {
    let Some(limit) = wrap_width else {
        return vec![chars];
    };
    let mut lines = Vec::new();
    let mut line: Vec<LaidChar<'_>> = Vec::new();
    let mut width = 0.0;
    for c in chars {
        let fits = width + c.advance <= limit + 1e-6 || c.ch == ' ' || line.is_empty();
        if fits {
            width += c.advance;
            line.push(c);
            continue;
        }
        // Break after the last space, carrying the word begun since onto the
        // next line, or before this character when there is none.
        let carried = match line.iter().rposition(|l| l.ch == ' ') {
            Some(space) => line.split_off(space + 1),
            None => Vec::new(),
        };
        lines.push(std::mem::take(&mut line));
        line = carried;
        line.push(c);
        width = line.iter().map(|l| l.advance).sum();
    }
    lines.push(line);
    lines
}

/// How far the box a colour glyph with no outline is bent as reaches across, above its
/// baseline and below it, in ems of its run's size. PowerPoint 16.114 bent a colour emoji of
/// Apple Color Emoji (an `sbix` glyph whose outline is two lone points) as a box filled with
/// the run's fill, 2.2 em wide and centred on the glyph's advance, from 1.225 em above the
/// baseline to 0.875 em below it, the same under `textPlain`, `textArchUp` and `textWave1`
/// and in a coloured run (`testing/powerpoint-probes/text-gaps`, `warp-glyphs`). The figures
/// are measured.
const COLOUR_BOX_EM: (f64, f64, f64) = (2.2, 1.225, 0.875);

/// Whether some contour of `outline` spans an area: false for no contour, and for contours of
/// lone points or of points on one line.
fn encloses_area(outline: &[OutlineCommand]) -> bool {
    let mut spans = false;
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let close = |x0: f64, y0: f64, x1: f64, y1: f64| x1 > x0 && y1 > y0;
    for command in outline {
        let points: &[(f64, f64)] = match *command {
            OutlineCommand::MoveTo(x, y) => {
                spans |= close(x0, y0, x1, y1);
                (x0, y0, x1, y1) = (x, y, x, y);
                continue;
            }
            OutlineCommand::LineTo(x, y) => &[(x, y)],
            OutlineCommand::QuadTo(cx, cy, x, y) => &[(cx, cy), (x, y)],
            OutlineCommand::CubicTo(ax, ay, bx, by, x, y) => &[(ax, ay), (bx, by), (x, y)],
            OutlineCommand::Close => continue,
        };
        for &(x, y) in points {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
    }
    spans || close(x0, y0, x1, y1)
}

/// The box a colour glyph with no outline is bent as, its advance starting at `x` on the
/// baseline `y`, at `size_px`.
fn colour_box(x: f64, y: f64, advance: f64, size_px: f64) -> Vec<OutlineCommand> {
    let (wide, above, below) = COLOUR_BOX_EM;
    let centre = x + advance / 2.0;
    let (left, right) = (centre - wide * size_px / 2.0, centre + wide * size_px / 2.0);
    let (top, bottom) = (y - above * size_px, y + below * size_px);
    vec![
        OutlineCommand::MoveTo(left, top),
        OutlineCommand::LineTo(right, top),
        OutlineCommand::LineTo(right, bottom),
        OutlineCommand::LineTo(left, bottom),
        OutlineCommand::Close,
    ]
}

/// One character's outline from the pen origin `(x, y)`: each glyph the
/// measurer shaped it into, in the face that shaped it; a colour glyph with
/// no outline is bent as its box ([`COLOUR_BOX_EM`]).
fn char_outline(c: &LaidChar<'_>, (x, y): (f64, f64)) -> Option<Outline> {
    if c.ch.is_whitespace() {
        return None;
    }
    let shaped = c.glyphs.as_ref()?;
    let size_px = font_px(c.props);
    let commands: Vec<_> = shaped
        .glyphs
        .iter()
        .flat_map(|g| {
            let outline = glyph_outline(&shaped.face, g.id, x + g.x, y + g.y, size_px);
            if !encloses_area(&outline) && glyph_is_coloured(&shaped.face, g.id) {
                colour_box(x + g.x, y + g.y, g.advance, size_px)
            } else {
                outline
            }
        })
        .collect();
    (!commands.is_empty()).then(|| Outline {
        paragraph: c.paragraph,
        run: c.run,
        text: c.ch.to_string(),
        commands,
    })
}

/// The outlines of `lines` unwarped, each line's baseline one line height
/// below the last and each line aligned within the widest.
pub(super) fn outlines_of(lines: &[LaidLine<'_>]) -> Vec<Outline> {
    let widest = lines.iter().map(|l| l.width).fold(0.0, f64::max);
    let mut outlines = Vec::new();
    let mut baseline = 0.0;
    for line in lines {
        let shift = align_offset(line.alignment, widest - line.width);
        outlines.extend(
            line.chars
                .iter()
                .filter_map(|c| char_outline(c, (shift + c.x, baseline))),
        );
        baseline += line.font_px * LINE_HEIGHT_EM;
    }
    outlines
}

/// The outlines of one line on its own baseline at height zero, aligned
/// within a room `room` wide.
pub(super) fn outlines_of_line(line: &LaidLine<'_>, room: f64) -> Vec<Outline> {
    let shift = align_offset(line.alignment, room - line.width);
    line.chars
        .iter()
        .filter_map(|c| char_outline(c, (shift + c.x, 0.0)))
        .collect()
}

/// How far a line `slack` pixels narrower than its room starts in.
pub(super) fn align_offset(alignment: ParagraphAlignment, slack: f64) -> f64 {
    match alignment {
        ParagraphAlignment::Ctr => slack / 2.0,
        ParagraphAlignment::R => slack,
        ParagraphAlignment::L
        | ParagraphAlignment::Just
        | ParagraphAlignment::JustLow
        | ParagraphAlignment::Dist
        | ParagraphAlignment::ThaiDist => 0.0,
    }
}
