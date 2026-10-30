//! Cutting a run into segments by the face that draws each character.

use super::*;
use crate::drawn_fonts::{Walk, note_waiting};

/// `text` cut into the faces that carry it: [`FacedSegment`] for a
/// segment `primary` was chosen to draw.
///
/// `text` is shaped in `primary` first. When no glyph comes back as
/// `.notdef` that is the answer, one piece, and `fallbacks` is never
/// called, so a segment its face carries costs what it cost before.
/// Otherwise every grapheme cluster `primary` lacks is given the first
/// face of `fallbacks` that carries it ([`FallbackFaces`] states the
/// order), neighbouring clusters of one face are joined, and each piece
/// is shaped in its face with the rest of the segment as context. A
/// cluster no face carries stays with `primary`.
///
/// A variable fallback face is pinned to the run's weight and slant
/// ([`crate::variants::pin_axes`]), as the chosen face is.
#[must_use]
pub fn faced_segment(
    primary: &Arc<FontFace>,
    text: &str,
    options: ShapeOptions,
    fallbacks: impl FnOnce() -> FallbackFaces,
) -> FacedSegment {
    let right_to_left = !options.upright && direction_of(text) == rustybuzz::Direction::RightToLeft;
    let glyphs = shape(primary, text, options);
    let whole = |glyphs: Vec<ShapedGlyph>, uncovered: Vec<Range<usize>>| FacedSegment {
        text: text.to_owned(),
        pieces: if text.is_empty() {
            Vec::new()
        } else {
            vec![FacedPiece {
                face: Arc::clone(primary),
                range: 0..text.len(),
                glyphs,
                fallback: false,
            }]
        },
        right_to_left,
        uncovered,
    };
    if glyphs.iter().all(|glyph| glyph.glyph.0 != 0) {
        return whole(glyphs, Vec::new());
    }
    let fallbacks = fallbacks();
    let (runs, uncovered) = runs_of_faces(primary, &fallbacks, text);
    if runs.len() == 1 && runs[0].1.is_none() {
        return whole(glyphs, uncovered);
    }
    let pieces = runs
        .into_iter()
        .map(|(range, face)| {
            let fallback = face.is_some();
            let face = face.map_or_else(
                || Arc::clone(primary),
                |face| crate::variants::pin_axes(face, fallbacks.style),
            );
            let glyphs = shape_with_context(&face, text, range.clone(), options);
            FacedPiece {
                face,
                range,
                glyphs,
                fallback,
            }
        })
        .collect();
    FacedSegment {
        text: text.to_owned(),
        pieces,
        right_to_left,
        uncovered,
    }
}

/// The face that draws each cluster of `text`, neighbours of one face
/// joined: `None` for `primary`. Beside it, the clusters no face carried.
fn runs_of_faces(
    primary: &FontFace,
    fallbacks: &FallbackFaces,
    text: &str,
) -> (Vec<FaceRun>, Vec<Range<usize>>) {
    let primary_parsed = primary.face();
    let clusters: Vec<(Range<usize>, &str, bool)> = text
        .grapheme_indices(true)
        .map(|(start, cluster)| {
            (
                start..start + cluster.len(),
                cluster,
                carries(&primary_parsed, cluster),
            )
        })
        .collect();
    // Every face a lacking cluster may ask, each parsed once for the
    // segment: a parse walks the face's tables, and `glyph_index` on the
    // face itself would parse again for every character.
    let mut candidate_faces: Vec<Arc<FontFace>> = Vec::new();
    for (_, cluster, carried) in &clusters {
        if *carried {
            continue;
        }
        for face in fallbacks.candidates_for(cluster) {
            if !candidate_faces.iter().any(|held| held.same_face(face)) {
                candidate_faces.push(Arc::clone(face));
            }
        }
    }
    let parsed: Vec<Face<'_>> = candidate_faces.iter().map(|face| face.face()).collect();
    // For each cluster, the face that draws it: `None` for `primary`.
    let mut assigned: Vec<FaceRun> = Vec::new();
    let mut uncovered: Vec<Range<usize>> = Vec::new();
    for (range, cluster, carried) in clusters {
        if carried {
            assigned.push((range, None));
            continue;
        }
        let chosen = fallbacks.candidates_for(cluster).into_iter().find(|face| {
            candidate_faces
                .iter()
                .position(|held| held.same_face(face))
                .and_then(|index| parsed.get(index))
                .is_some_and(|parsed| carries(parsed, cluster))
        });
        if let Some(face) = chosen {
            assigned.push((range, Some(Arc::clone(face))));
        } else {
            uncovered.push(range.clone());
            assigned.push((range, None));
        }
    }
    // Neighbouring clusters of one face become one piece.
    let mut runs: Vec<FaceRun> = Vec::new();
    for (range, face) in assigned {
        let same = runs.last().is_some_and(|(_, last)| match (last, &face) {
            (None, None) => true,
            (Some(a), Some(b)) => a.same_face(b),
            _ => false,
        });
        if same {
            if let Some((last, _)) = runs.last_mut() {
                last.end = range.end;
            }
        } else {
            runs.push((range, face));
        }
    }
    (runs, uncovered)
}

/// A stretch of a segment and the fallback face drawing it, `None` for
/// the face the segment was chosen to draw in.
type FaceRun = (Range<usize>, Option<Arc<FontFace>>);

/// [`faced_segment`] for a segment of a run the chain chose `primary`
/// for, with the run's fallback list built through `resolver` only if a
/// cluster needs it: the call the renderer's drawer and the measurer
/// paired to it both make, so they answer from one list.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn faced_run_segment(
    resolver: &dyn FontResolver,
    primary: &Arc<FontFace>,
    props: &RunProperties,
    script: Script,
    text: &str,
    script_fonts: &ScriptFontContext,
    theme_fallback: Option<&str>,
    options: ShapeOptions,
) -> FacedSegment {
    let segment = faced_segment(primary, text, options, || {
        FallbackFaces::for_run(resolver, props, script, text, script_fonts, theme_fallback)
    });
    wait_for_uncovered(resolver, &segment);
    segment
}

/// Makes the drawing under way wait when `segment` holds characters no face of the chain carries
/// and the chain-end face of their script in `resolver` has not arrived
/// ([`FontResolver::chain_end_waiting`]): that face may carry them, so the text waits for it
/// rather than drawing `.notdef` in its place (viewer.md D11), and only that face is asked for. A character no face of the whole set carries draws `.notdef` once every
/// chain-end face has arrived.
pub(crate) fn wait_for_uncovered(resolver: &dyn FontResolver, segment: &FacedSegment) {
    for text in segment.uncovered() {
        if let Some(waiting) = resolver.chain_end_waiting(text) {
            let _walk = Walk::start();
            note_waiting(&waiting);
        }
    }
}
