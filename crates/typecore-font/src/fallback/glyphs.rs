//! Per-character advances and glyphs of a run.

use super::*;

/// Each character's advance across `segments`, in text order, in px at
/// `font_size_pt` on `grid`: a shaped cluster's width shared evenly among the
/// graphemes it covers, on each grapheme's first character, and zero on
/// a grapheme's other characters. A kerned pair moves the second
/// character, a ligature of two letters puts half its width on each,
/// and a combining mark advances nothing. The advances sum to the
/// segments' width.
#[must_use]
pub fn character_advances(
    segments: &[FacedSegment],
    font_size_pt: f64,
    grid: AdvanceGrid,
) -> Vec<f64> {
    let mut out = Vec::new();
    for segment in segments {
        for piece in segment.pieces_in_text_order() {
            let upem = f64::from(piece.face.units_per_em());
            let scale = if upem == 0.0 {
                0.0
            } else {
                font_size_pt * (96.0 / 72.0) / upem
            };
            // A shaped cluster's width in px, keyed by where it starts.
            let mut starts: Vec<(usize, f64)> = Vec::new();
            for glyph in piece.glyphs {
                let at = glyph.cluster as usize;
                let advance = grid.glyph_advance_px(glyph, scale);
                match starts.iter_mut().find(|(start, _)| *start == at) {
                    Some((_, px)) => *px += advance,
                    None => starts.push((at, advance)),
                }
            }
            starts.sort_by_key(|(start, _)| *start);
            // Every character belongs to a cluster, the first from the
            // piece's start, so the advances count the piece's
            // characters whatever the shaper reported.
            if starts.first().is_none_or(|(start, _)| *start != 0) && !piece.text.is_empty() {
                starts.insert(0, (0, 0.0));
            }
            for (index, (start, px)) in starts.iter().enumerate() {
                let end = starts
                    .get(index + 1)
                    .map_or(piece.text.len(), |(next, _)| *next);
                let cluster = piece.text.get(*start..end).unwrap_or_default();
                // A ligature is one cluster over several graphemes, and
                // its width is shared out among them evenly, which is
                // where a caret between its letters is placed; a mark is
                // inside its base's grapheme and advances nothing.
                let graphemes = cluster.graphemes(true).count().max(1);
                let share = *px / graphemes as f64;
                for grapheme in cluster.graphemes(true) {
                    for (index, _) in grapheme.char_indices() {
                        out.push(if index == 0 { share } else { 0.0 });
                    }
                }
            }
        }
    }
    out
}

/// The glyphs a character is drawn with: the face that shapes it and the glyphs of
/// the cluster it starts.
#[derive(Clone, Debug)]
pub struct CharacterGlyphs {
    /// The face that draws the character: the run's, or the face of a fallback chain
    /// that carried what the run's face did not.
    pub face: Arc<FontFace>,
    /// The glyphs of the cluster the character starts, in drawing order; empty for a
    /// character inside a cluster (a ligature's second letter, a combining mark), whose
    /// glyphs the cluster's first character carries.
    pub glyphs: Vec<ClusterGlyph>,
}

impl PartialEq for CharacterGlyphs {
    fn eq(&self, other: &Self) -> bool {
        self.face.same_face(&other.face) && self.glyphs == other.glyphs
    }
}

/// One shaped glyph of a cluster.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClusterGlyph {
    /// The glyph's id in [`CharacterGlyphs::face`], as the shaper chose it.
    pub id: u16,
    /// Where the glyph is drawn, in px from where the cluster's first character
    /// starts: the advances of the cluster's glyphs before it and its own offset.
    pub x: f64,
    /// The glyph's shift off the baseline, in px, downwards positive.
    pub y: f64,
    /// The glyph's own advance, in px.
    pub advance: f64,
}

/// What a run is drawn with, character by character, in text order: each character's
/// advance (as [`character_advances`] gives it) and its glyphs (`None` for a character
/// nothing draws). The two are one answer so a caret and a glyph are placed from the
/// same shaping.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunGlyphs {
    /// Each character's advance in px.
    pub advances: Vec<f64>,
    /// Each character's glyphs.
    pub glyphs: Vec<Option<CharacterGlyphs>>,
}

/// Each character's glyphs across `segments`, in text order, at `font_size_pt`, their
/// advances on `grid`: a cluster's glyphs on its first character, the face that shaped them
/// on every character of it. A character no piece holds draws nothing and answers `None`.
#[must_use]
pub fn character_glyphs(
    segments: &[FacedSegment],
    font_size_pt: f64,
    grid: AdvanceGrid,
) -> Vec<Option<CharacterGlyphs>> {
    let mut out = Vec::new();
    for segment in segments {
        let text = segment.text();
        // The character index of every byte a character starts at.
        let mut char_at = vec![usize::MAX; text.len() + 1];
        let mut count = 0;
        for (index, (byte, _)) in text.char_indices().enumerate() {
            char_at[byte] = index;
            count = index + 1;
        }
        char_at[text.len()] = count;
        let mut chars: Vec<Option<CharacterGlyphs>> = vec![None; count];
        for piece in segment.pieces_in_text_order() {
            let upem = f64::from(piece.face.units_per_em());
            let scale = if upem == 0.0 {
                0.0
            } else {
                font_size_pt * (96.0 / 72.0) / upem
            };
            // Every character of the piece is drawn by its face; the glyphs go on the
            // character each cluster starts at.
            let start = char_at.get(piece.offset).copied().unwrap_or(usize::MAX);
            let end = char_at
                .get(piece.offset + piece.text.len())
                .copied()
                .unwrap_or(usize::MAX);
            for slot in chars.get_mut(start..end).into_iter().flatten() {
                *slot = Some(CharacterGlyphs {
                    face: Arc::clone(piece.face),
                    glyphs: Vec::new(),
                });
            }
            let mut pen: Vec<(usize, f64)> = Vec::new();
            for glyph in piece.glyphs {
                let byte = piece.offset + glyph.cluster as usize;
                let Some(&index) = char_at.get(byte).filter(|&&i| i != usize::MAX) else {
                    continue;
                };
                let advance = grid.glyph_advance_px(glyph, scale);
                let at = match pen.iter_mut().find(|(i, _)| *i == index) {
                    Some((_, x)) => {
                        let at = *x;
                        *x += advance;
                        at
                    }
                    None => {
                        pen.push((index, advance));
                        0.0
                    }
                };
                if let Some(Some(drawn)) = chars.get_mut(index) {
                    drawn.glyphs.push(ClusterGlyph {
                        id: glyph.glyph.0,
                        x: at + f64::from(glyph.x_offset) * scale,
                        y: -f64::from(glyph.y_offset) * scale,
                        advance,
                    });
                }
            }
        }
        out.extend(chars);
    }
    out
}

/// `glyphs` of `face` as px at `font_size_pt`, each on `grid`.
pub(super) fn advance_px(
    face: &FontFace,
    glyphs: &[ShapedGlyph],
    font_size_pt: f64,
    grid: AdvanceGrid,
) -> f64 {
    let upem = f64::from(face.units_per_em());
    if upem == 0.0 {
        return 0.0;
    }
    let scale = font_size_pt * (96.0 / 72.0) / upem;
    glyphs
        .iter()
        .map(|glyph| grid.glyph_advance_px(glyph, scale))
        .sum()
}

/// Whether `ch` is drawn as nothing wherever it appears, so a face
/// lacking it lacks nothing: the joiners, the variation selectors, the
/// other default-ignorable code points, and the C0 and C1 controls.
pub(crate) fn is_default_ignorable(ch: char) -> bool {
    let cp = ch as u32;
    ch.is_control()
        || matches!(
            cp,
            0x00AD
                | 0x034F
                | 0x061C
                | 0x115F..=0x1160
                | 0x17B4..=0x17B5
                | 0x180B..=0x180F
                | 0x200B..=0x200F
                | 0x202A..=0x202E
                | 0x2060..=0x206F
                | 0x3164
                | 0xFE00..=0xFE0F
                | 0xFEFF
                | 0xFFA0
                | 0xFFF0..=0xFFF8
                | 0x1BCA0..=0x1BCA3
                | 0x1D173..=0x1D17A
                | 0xE0000..=0xE0FFF
        )
}

/// Whether `face` has a glyph for every character of `cluster` that
/// draws anything.
pub(super) fn carries(face: &Face<'_>, cluster: &str) -> bool {
    cluster
        .chars()
        .filter(|ch| !is_default_ignorable(*ch))
        .all(|ch| face.glyph_index(ch).is_some())
}
