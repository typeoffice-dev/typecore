//! What a measured block is remembered under, and what it costs to remember.

use std::fmt::Write as _;

use crate::{BlockAnchor, PlacedLine};
use typecore_font::text_model::{BulletType, Paragraph};

use super::{PlacedBlock, TextFlow, TextRequest};

/// What one measured block is remembered under. The words themselves are part of the
/// key: a flex layout asks for the same words at the same width many times, and
/// autofit asks again at every font size it tries.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct MeasureKey {
    column: u64,
    box_height: u64,
    insets: [u64; 4],
    scales: [u64; 2],
    /// `wrap`, `compat_ln_spc`, `is_table_cell`, `spc_first_last_para`, running down,
    /// stacked, `face_lines`.
    flags: [bool; 7],
    anchor: u8,
    default_font_size: u64,
    paragraphs: String,
}

pub(super) fn key(request: &TextRequest, column: f64, box_height: f64) -> MeasureKey {
    MeasureKey {
        column: column.to_bits(),
        box_height: box_height.to_bits(),
        insets: [
            request.insets.left.to_bits(),
            request.insets.right.to_bits(),
            request.insets.top.to_bits(),
            request.insets.bottom.to_bits(),
        ],
        scales: [
            request.font_scale.to_bits(),
            request.ln_spc_reduction.to_bits(),
        ],
        flags: [
            request.wrap,
            request.compat_ln_spc,
            request.is_table_cell,
            request.spc_first_last_para,
            request.flow.runs_down(),
            request.flow == TextFlow::Stacked,
            request.face_lines,
        ],
        anchor: match request.anchor {
            BlockAnchor::Top => 0,
            BlockAnchor::Centre => 1,
            BlockAnchor::Bottom => 2,
        },
        default_font_size: request.default_font_size.0.to_bits(),
        paragraphs: paragraphs_key(&request.paragraphs),
    }
}

/// What a measured block is counted as taking in the cache: its key, its words, its
/// lines and the map's own entry.
pub(super) fn block_bytes(key: &MeasureKey, block: &PlacedBlock) -> usize {
    const ENTRY: usize = 64;
    std::mem::size_of::<MeasureKey>()
        + key.paragraphs.capacity()
        + std::mem::size_of::<PlacedBlock>()
        + block.lines.capacity() * std::mem::size_of::<PlacedLine>()
        + ENTRY
}

pub(super) fn has_caps(paragraphs: &[Paragraph]) -> bool {
    paragraphs
        .iter()
        .any(|p| p.runs.iter().any(|r| r.properties.caps.is_some()))
}

/// The paragraphs as a key: the words themselves with every property a measurement
/// reads. `Paragraph` carries no `Hash` and no `Ord`, and a hash of the words would hand
/// back another block's lines on a collision.
///
/// Every `write!` goes to a `String`, where the only error `fmt::Write` defines cannot
/// arise, so the results are dropped.
fn paragraphs_key(paragraphs: &[Paragraph]) -> String {
    let mut key = String::new();
    for para in paragraphs {
        key.push('\u{1}');
        let properties = &para.properties;
        let _ = write!(
            key,
            "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|",
            properties.line_spacing,
            properties.space_before,
            properties.space_after,
            properties.alignment,
            properties.margin_left,
            properties.line_spacing_points,
            properties.margin_right,
            properties.indent,
            properties.tab_stops,
            properties.default_tab_size,
            properties.bullet_font,
            properties.bullet_size_pct,
            properties.bullet_size_points,
            properties.rtl,
            properties.hanging_punctuation,
            properties.latin_line_break,
            properties.east_asian_line_break,
            properties.level,
            properties.bullet_follows_text,
        );
        let _ = match &properties.bullet {
            // A picture is drawn in a square of the bullet's size whatever it shows, and a file
            // has far more bytes than the words beside it.
            Some(BulletType::Picture { bytes, .. }) => {
                write!(key, "picture {}|", bytes.is_empty())
            }
            bullet => write!(key, "{bullet:?}|"),
        };
        if let Some(end) = para.end_para_run_properties.as_ref() {
            let _ = write!(key, "{:?}", end.font_size);
        }
        for run in &para.runs {
            key.push('\u{2}');
            let props = &run.properties;
            let _ = write!(
                key,
                "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|",
                props.font_size,
                props.bold,
                props.italic,
                props.font_family,
                props.font_family_ea,
                props.font_family_cs,
                props.font_family_sym,
                props.char_spacing,
                props.caps,
                props.kern,
                props.lang,
                props.alt_lang,
                props.baseline,
            );
            key.push('\u{3}');
            key.push_str(&run.text);
        }
    }
    key
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use typecore_font::text_model::ParagraphProperties;

    use super::*;

    /// The key of a paragraph under a picture of `bytes` bytes.
    fn picture_key(bytes: usize) -> String {
        paragraphs_key(&[Paragraph {
            runs: Vec::new(),
            properties: ParagraphProperties {
                bullet: Some(BulletType::Picture {
                    bytes: Arc::from(vec![7; bytes]),
                    mime: "image/png".to_owned(),
                }),
                ..ParagraphProperties::default()
            },
            end_para_run_properties: None,
        }])
    }

    /// A file of megabytes stands in no key: every paragraph that takes the bullet has one.
    #[test]
    fn a_picture_bullet_is_keyed_without_its_bytes() {
        assert_eq!(picture_key(1), picture_key(1 << 20));
        assert_ne!(
            picture_key(0),
            picture_key(1),
            "a picture without bytes has no size"
        );
    }
}
