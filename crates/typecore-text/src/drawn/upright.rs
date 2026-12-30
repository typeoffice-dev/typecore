//! A run in a body standing its East Asian characters upright (`eaVert`,
//! `mongolianVert`): each such character in a cell of its own, a
//! `kumimoji` run's digits two to a row, and every other part turned with
//! the line (SlideGlance 1's `emit_cjk_upright` and `emit_kumimoji`).
//!
//! The body's quarter turn turns every line clockwise, so a glyph drawn on
//! the line's baseline and turned a quarter back about its own centre stands
//! upright on the page. The glyphs are the measurer's, its vertical forms
//! and their `vmtx` advances ([`TextMeasurer::measure_upright_glyphs`]), so
//! the line laid out is the line drawn.

use std::ops::Range;

use ttf_parser::GlyphId;
use typecore_font::text_model::RunProperties;
use typecore_font::{
    FontFace, KumimojiPiece, TextPart, kumimoji_pieces, shapes_right_to_left, split_by_orientation,
    upright_glyph_centre_of, visual_order,
};

use super::pieces::{Along, place_chars};
use super::{DrawnGlyph, DrawnPiece, PieceKind};
use crate::text_block::PX_PER_PT;

/// What a run's upright drawing is placed from.
pub(super) struct Upright<'a> {
    pub text: &'a str,
    pub props: &'a RunProperties,
    pub run: usize,
    /// The baseline, a superscript's move included.
    pub y: f64,
    pub size_pt: f64,
    /// The measurer's glyphs and advances for the whole run, tracked, and what each character
    /// takes of its line's room.
    pub along: Along<'a>,
    /// The room each space of a run spelt out with spaces takes beside its advance, px.
    pub boost: f64,
}

impl Upright<'_> {
    fn piece(&self, text: String, x: f64, width: f64, glyphs: Vec<DrawnGlyph>) -> DrawnPiece {
        DrawnPiece {
            run: self.run,
            kind: PieceKind::Upright,
            text,
            props: self.props.clone(),
            x,
            width,
            baseline: self.y,
            size_pt: self.size_pt,
            glyphs,
        }
    }
}

/// `glyph` (drawn from `(x, y)` on the line) turned a quarter back about
/// `(cx, cy)`, as the body's quarter turn stands it upright.
fn turned_back(glyph: &mut DrawnGlyph, (cx, cy): (f64, f64)) {
    let (dx, dy) = (glyph.x - cx, glyph.y - cy);
    glyph.x = cx + dy;
    glyph.y = cy - dx;
    glyph.rotate = -90.0;
}

/// The middle of `face`'s em box on a line at `y`, which an upright glyph
/// turns about: its centre ([`upright_glyph_centre_of`]) or, for a face
/// stating none, half its ascender and descender.
fn centre_y(face: &FontFace, y: f64, size_px: f64) -> f64 {
    let centre = upright_glyph_centre_of(face).unwrap_or_else(|| {
        f64::midpoint(f64::from(face.ascender()), f64::from(face.descender()))
            / f64::from(face.units_per_em())
    });
    y - size_px * centre
}

/// The pairs of digits of a `kumimoji` run of `props` drawn as `text` that stand side by side
/// across the column, each the characters it holds: one digit where a run of them is odd.
pub(super) fn digit_pairs(text: &str, props: &RunProperties) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut at = 0;
    for oriented in split_by_orientation(text, props.lang.as_deref()) {
        if oriented.upright {
            at += oriented.part.text.chars().count();
            continue;
        }
        for piece in kumimoji_pieces(&oriented.part.text) {
            let (KumimojiPiece::Turned(text) | KumimojiPiece::Digits(text)) = piece;
            let end = at + text.chars().count();
            if matches!(piece, KumimojiPiece::Digits(_)) {
                out.extend((at..end).step_by(2).map(|i| i..(i + 2).min(end)));
            }
            at = end;
        }
    }
    out
}

/// The pieces of an upright run placed from `x = 0`, and how far they
/// advance.
pub(super) fn place(run: &Upright<'_>) -> (Vec<DrawnPiece>, f64) {
    // The partition `UprightMeasurer` measures by: the parts that stand
    // upright and the parts turned with the line.
    let parts = split_by_orientation(run.text, run.props.lang.as_deref());
    let mut ranges = Vec::with_capacity(parts.len());
    let mut at = 0;
    for oriented in &parts {
        let count = oriented.part.text.chars().count();
        ranges.push(at..at + count);
        at += count;
    }
    let texts: Vec<&str> = parts.iter().map(|p| p.part.text.as_str()).collect();
    let mut pieces = Vec::new();
    let mut pen = 0.0;
    for index in visual_order(&texts, run.props.right_to_left.unwrap_or(false)) {
        let (Some(oriented), Some(range)) = (parts.get(index), ranges.get(index)) else {
            continue;
        };
        let part = &oriented.part;
        let part_boost =
            if run.boost > 0.0 && !oriented.upright && part.text.chars().all(|c| c == ' ') {
                run.boost * part.text.chars().count() as f64
            } else {
                0.0
            };
        pen += part_boost / 2.0;
        if oriented.upright {
            pen = upright_chars(run, range.clone(), pen, &mut pieces);
        } else if run.props.kumimoji == Some(true) {
            pen = kumimoji(run, part, range.start, pen, &mut pieces);
        } else {
            pen = turned(run, &part.text, range.clone(), pen, &mut pieces);
        }
        pen += part_boost / 2.0;
    }
    (pieces, pen)
}

/// A part turned with the line, as horizontal text is drawn.
fn turned(
    run: &Upright<'_>,
    text: &str,
    range: Range<usize>,
    pen: f64,
    pieces: &mut Vec<DrawnPiece>,
) -> f64 {
    let width = run.along.width(range.clone());
    let mut glyphs = Vec::new();
    let start = range.start;
    place_chars(
        &run.along,
        range,
        (pen, run.y, shapes_right_to_left(text)),
        &mut glyphs,
    );
    // The piece holds the part's text alone, so its clusters count from the
    // part's start.
    for glyph in &mut glyphs {
        glyph.cluster -= start;
    }
    let mut piece = run.piece(text.to_owned(), pen, width, glyphs);
    piece.kind = PieceKind::Text;
    pieces.push(piece);
    pen + width
}

/// Each upright character of `range` standing in its cell: its
/// glyph centred across the cell as wide as its horizontal advance, moved so
/// the top of its own vertical cell meets the cell the line reserved where
/// the face states its vertical origin, and turned back a quarter. What the
/// character takes of its line's room stands after its cell.
fn upright_chars(
    run: &Upright<'_>,
    range: Range<usize>,
    mut pen: f64,
    pieces: &mut Vec<DrawnPiece>,
) -> f64 {
    let size_px = run.size_pt * PX_PER_PT;
    let chars: Vec<char> = run.text.chars().collect();
    for k in range {
        let cell = run.along.advance(k..k + 1);
        let mut glyphs = Vec::new();
        if let Some(Some(drawn)) = run.along.glyphs.get(k)
            && let Some(first) = drawn.glyphs.first()
        {
            let face = &drawn.face;
            let upem = f64::from(face.units_per_em());
            if upem > 0.0 {
                let scale = size_px / upem;
                let id = GlyphId(first.id);
                let width = face
                    .glyph_hor_advance(id)
                    .map_or(face.missing_glyph_advance(), f64::from)
                    * scale;
                let cx = pen + cell / 2.0;
                let cy = centre_y(face, run.y, size_px);
                let tables = face.face();
                let cell_top = tables.glyph_ver_side_bearing(id).map(|tsb| {
                    let top = tables.glyph_bounding_box(id).map_or(0, |b| b.y_max);
                    run.y - (f64::from(top) + f64::from(tsb)) * scale
                });
                let shift = cell_top.map_or(0.0, |top| (cy - cell / 2.0) - top);
                let shift = if shift.abs() < 0.005 { 0.0 } else { shift };
                let mut glyph = DrawnGlyph {
                    face: face.clone(),
                    id: first.id,
                    cluster: 0,
                    x: cx - width / 2.0,
                    y: run.y + shift,
                    advance: width,
                    rotate: 0.0,
                };
                turned_back(&mut glyph, (cx, cy));
                glyphs.push(glyph);
            }
        }
        let text = chars.get(k).map_or_else(String::new, char::to_string);
        let width = run.along.width(k..k + 1);
        pieces.push(run.piece(text, pen, width, glyphs));
        pen += width;
    }
    pen
}

/// A `kumimoji` part: its digits standing upright two to a row, each row as
/// long down the column as the measurer reserved and its digits centred
/// across it on the middle of the face's em band, turned back a quarter;
/// the rest turned with the line.
fn kumimoji(
    run: &Upright<'_>,
    part: &TextPart,
    start: usize,
    mut pen: f64,
    pieces: &mut Vec<DrawnPiece>,
) -> f64 {
    let size_px = run.size_pt * PX_PER_PT;
    let mut at = start;
    for piece in kumimoji_pieces(&part.text) {
        let (text, digits) = match piece {
            KumimojiPiece::Turned(text) => (text, false),
            KumimojiPiece::Digits(digits) => (digits, true),
        };
        let count = text.chars().count();
        if !digits {
            pen = turned(run, text, at..at + count, pen, pieces);
            at += count;
            continue;
        }
        let chars: Vec<char> = text.chars().collect();
        for pair in chars.chunks(2) {
            let range = at..at + pair.len();
            at += pair.len();
            let row = run.along.advance(range.clone());
            let width = run.along.width(range.clone());
            let drawn: Vec<_> = range
                .filter_map(|k| run.along.glyphs.get(k).cloned().flatten())
                .collect();
            let across: f64 = drawn
                .iter()
                .flat_map(|d| d.glyphs.iter().map(|g| g.advance))
                .sum();
            let cx = pen + row / 2.0;
            let cy = drawn.first().map_or(run.y - size_px * 0.35, |d| {
                let face = &d.face;
                run.y
                    - size_px * (f64::from(face.ascender()) + f64::from(face.descender()))
                        / 2.0
                        / f64::from(face.units_per_em())
            });
            let mut glyphs = Vec::new();
            let mut x = cx - across / 2.0;
            for (offset, d) in drawn.iter().enumerate() {
                for g in &d.glyphs {
                    let mut glyph = DrawnGlyph {
                        face: d.face.clone(),
                        id: g.id,
                        cluster: offset,
                        x: x + g.x,
                        y: run.y + g.y,
                        advance: g.advance,
                        rotate: 0.0,
                    };
                    turned_back(&mut glyph, (cx, cy));
                    glyphs.push(glyph);
                }
                x += d.glyphs.iter().map(|g| g.advance).sum::<f64>();
            }
            pieces.push(run.piece(pair.iter().collect(), pen, width, glyphs));
            pen += width;
        }
    }
    pen
}
