//! The font-free measurer, answering from per-character class widths.

use super::*;

/// The figures of every face `segments` draw in, in text order, each face
/// once; `None` when they draw nothing.
pub(super) fn drawn_faces_metrics<'a, I>(
    segments: I,
) -> Option<Vec<crate::decoration::DecorationMetrics>>
where
    I: IntoIterator<Item = &'a crate::fallback::FacedSegment>,
{
    let mut faces: Vec<&Arc<FontFace>> = Vec::new();
    for segment in segments {
        for piece in segment.pieces_in_text_order() {
            if !faces.iter().any(|face| face.same_face(piece.face)) {
                faces.push(piece.face);
            }
        }
    }
    (!faces.is_empty()).then(|| {
        faces
            .into_iter()
            .map(|face| crate::decoration::DecorationMetrics::of_face(face))
            .collect()
    })
}

/// Each character of `text` measured alone, as a run of `props`: the
/// advances [`TextMeasurer::measure_run_advances`] answers by default.
pub(super) fn per_character_advances<M: TextMeasurer + ?Sized>(
    measurer: &M,
    text: &str,
    font_size_pt: f64,
    style: FontStyle,
    props: &RunProperties,
    chain: Option<&str>,
) -> Vec<f64> {
    text.chars()
        .map(|ch| {
            let mut buf = [0_u8; 4];
            measurer.measure_run_width(ch.encode_utf8(&mut buf), font_size_pt, style, props, chain)
        })
        .collect()
}

/// Heuristic + fallback-metrics backend.
///
/// Delegates every method to [`crate::text_measure`]. Renderer chooses
/// this when no real ttf data is available.
#[derive(Debug, Default, Clone, Copy)]
pub struct HeuristicTextMeasurer;

impl TextMeasurer for HeuristicTextMeasurer {
    /// The ratios are this measurer's whole method.
    fn measures_by_ratio(&self) -> bool {
        true
    }

    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        // Italic is accepted but not yet used here - D3 will add an
        // italic advance correction. Bold is still the only signal that
        // changes the heuristic width today.
        text_measure::measure_text_width(
            text,
            font_size_pt,
            style.bold,
            font_family,
            font_family_ea,
        )
    }

    fn get_line_height_ratio(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        text_measure::get_line_height_ratio(font_family, font_family_ea)
    }

    fn get_ascender_ratio(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        text_measure::get_ascender_ratio(font_family, font_family_ea)
    }
}
