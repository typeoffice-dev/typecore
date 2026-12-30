//! A run segment in the faces that draw it.

use super::*;

/// The weight from which a face counts as bold for [`by_style`], the
/// cut the font-set registration uses.
pub(super) const BOLD_WEIGHT: u16 = 600;

/// One piece of a [`FacedSegment`]: a run of whole clusters drawn from
/// one face.
#[derive(Clone, Debug)]
pub(super) struct FacedPiece {
    pub(super) face: Arc<FontFace>,
    pub(super) range: Range<usize>,
    pub(super) glyphs: Vec<ShapedGlyph>,
    pub(super) fallback: bool,
}

/// A piece of a [`FacedSegment`] as a consumer reads it.
#[derive(Clone, Copy, Debug)]
pub struct PieceView<'a> {
    /// The piece's text, cut from the segment's own text.
    pub text: &'a str,
    /// Where the piece starts in the segment's text, in bytes.
    pub offset: usize,
    /// The face that draws the piece.
    pub face: &'a Arc<FontFace>,
    /// The piece's glyphs as that face shapes them, in drawing order;
    /// each `cluster` is a byte index into [`Self::text`].
    pub glyphs: &'a [ShapedGlyph],
    /// Whether the face is not the one the segment was chosen to draw
    /// in: a face that carried what the chosen one did not.
    pub fallback: bool,
}

impl PieceView<'_> {
    /// The piece's advance in px at `font_size_pt` in the text of a
    /// shape: its glyphs' advances in its own face's units.
    #[must_use]
    pub fn advance_px(&self, font_size_pt: f64) -> f64 {
        advance_px(self.face, self.glyphs, font_size_pt, AdvanceGrid::Eighths)
    }
}

/// A segment of a run and the faces that draw it, piece by piece.
///
/// Built only by [`faced_segment`], which holds what makes it valid:
/// the pieces are contiguous, cover the text, start and end on grapheme
/// cluster boundaries, adjacent pieces differ in face, and every piece
/// is shaped once with the options the segment was asked for.
///
/// **Why the text travels inside it and the ranges do not come out.** A
/// consumer handed a face and a range beside a string can apply the
/// range to another string, the text before its tabs were expanded or
/// the model's text rather than the drawn one, and then draws the wrong
/// characters in somebody's slide with nothing raised. So the pieces are
/// read through [`PieceView`], whose text is already cut.
///
/// **Why there is no face of the segment.** A consumer that takes one
/// face for the whole segment measures it one way and draws it another:
/// the width with the fallback face's advances and the outlines as the
/// chosen face's boxes, or the reverse. Walking the pieces is the only
/// way to reach a face.
#[derive(Clone, Debug)]
pub struct FacedSegment {
    pub(super) text: String,
    pub(super) pieces: Vec<FacedPiece>,
    pub(super) right_to_left: bool,
    /// Clusters no face carried, as byte ranges into `text`.
    pub(super) uncovered: Vec<Range<usize>>,
}

impl FacedSegment {
    /// The segment's text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The pieces in drawing order: left to right on the page, which for
    /// a right-to-left segment is the last piece of the text first.
    pub fn pieces(&self) -> impl Iterator<Item = PieceView<'_>> {
        let mut ordered: Vec<PieceView<'_>> = self.pieces_in_text_order().collect();
        if self.right_to_left {
            ordered.reverse();
        }
        ordered.into_iter()
    }

    /// The pieces in the order of the text, first character first.
    pub fn pieces_in_text_order(&self) -> impl Iterator<Item = PieceView<'_>> {
        self.pieces.iter().map(|piece| PieceView {
            text: &self.text[piece.range.clone()],
            offset: piece.range.start,
            face: &piece.face,
            glyphs: &piece.glyphs,
            fallback: piece.fallback,
        })
    }

    /// The segment's advance in px at `font_size_pt` in the text of a
    /// shape: every piece's glyphs in its own face.
    #[must_use]
    pub fn advance_px(&self, font_size_pt: f64) -> f64 {
        self.advance_on(AdvanceGrid::Eighths, font_size_pt)
    }

    /// [`Self::advance_px`] with every glyph's advance on `grid`.
    #[must_use]
    pub fn advance_on(&self, grid: AdvanceGrid, font_size_pt: f64) -> f64 {
        self.pieces
            .iter()
            .map(|piece| advance_px(&piece.face, &piece.glyphs, font_size_pt, grid))
            .sum()
    }

    /// How far a vertical line steps past the segment standing upright,
    /// in px at `font_size_pt`: every piece's vertical advances in its
    /// own face. Meaningful for a segment shaped with
    /// [`ShapeOptions::upright`].
    #[must_use]
    pub fn upright_advance_px(&self, font_size_pt: f64) -> f64 {
        self.pieces
            .iter()
            .map(|piece| {
                let upem = f64::from(piece.face.units_per_em());
                if upem == 0.0 {
                    return 0.0;
                }
                let scale = font_size_pt * (96.0 / 72.0) / upem;
                let units: i64 = piece
                    .glyphs
                    .iter()
                    .map(|glyph| i64::from(glyph.y_advance))
                    .sum();
                units as f64 * scale
            })
            .sum()
    }

    /// Whether one face draws the whole segment.
    #[must_use]
    pub fn is_single_face(&self) -> bool {
        self.pieces.len() <= 1
    }

    /// The clusters no face in the list carried, which draw the chosen
    /// face's `.notdef`.
    pub fn uncovered(&self) -> impl Iterator<Item = &str> {
        self.uncovered.iter().map(|range| &self.text[range.clone()])
    }
}
