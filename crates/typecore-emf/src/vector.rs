//! Vector metafile interpretation: EMF or WMF records played into SVG.
//!
//! [`to_svg`] hands the bytes to `emf-core`, which plays the record
//! stream through an SVG player and falls back to the `wmf-core` player
//! it re-exports when the bytes turn out to be a WMF. The result is one
//! `<svg>` document the caller draws like any other vector picture.

use core::cell::Cell;
use core::fmt;
use std::error::Error;
#[cfg(not(target_arch = "wasm32"))]
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use emf_core::converter::{ConvertError, convert_to_svg_within};

/// The most bytes one metafile's bitmaps and records draw, together.
const WORK: u64 = 256 << 20;

/// Why a metafile produced no SVG.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VectorError {
    /// The interpreter could not read the record stream.
    Unreadable(String),
    /// The interpreter read the stream and drew nothing.
    ///
    /// A metafile whose records draw nothing reaches this (an EMF+
    /// metafile holding only its header, say), and so does one whose
    /// drawing lives in records the interpreter skips. Drawing an empty
    /// picture would lose the reader the fact that something is there,
    /// so the caller keeps the placeholder instead.
    Empty,
}

impl fmt::Display for VectorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(cause) => write!(f, "metafile could not be read: {cause}"),
            Self::Empty => f.write_str("metafile drew nothing"),
        }
    }
}

impl Error for VectorError {}

/// The SVG document a metafile's records draw.
///
/// Reads an EMF, a placeable WMF or a standard WMF. The bytes come back
/// as a complete `<svg>` document, so a caller draws them with the
/// `image/svg+xml` media type exactly as it draws an `<asvg:svgBlip>`. An
/// EMF's document is the box its frame maps to and is the frame's size
/// ([`crate::frame`]), and its pens stroke at the widths `PowerPoint` draws
/// them at (`vendor/emf-core`).
///
/// # Errors
///
/// [`VectorError::Unreadable`] when the record stream cannot be played,
/// and [`VectorError::Empty`] when it plays to a document with nothing
/// drawable in it.
pub fn to_svg(bytes: &[u8]) -> Result<Vec<u8>, VectorError> {
    let mut left = WORK;
    to_svg_within(bytes, &mut left)
}

/// [`to_svg`] for a caller that plays several metafiles within one amount: what this one's bitmaps
/// and records draw, at most 256 MiB, is taken from `left`, whether it plays or not.
///
/// # Errors
///
/// As [`to_svg`]; a metafile that draws more than is left is [`VectorError::Unreadable`].
pub fn to_svg_within(bytes: &[u8], left: &mut u64) -> Result<Vec<u8>, VectorError> {
    let most = WORK.min(*left);
    let mut own = most;
    let played = played_within(bytes, &mut own);
    *left -= most - own;
    played
}

fn played_within(bytes: &[u8], left: &mut u64) -> Result<Vec<u8>, VectorError> {
    // A metafile is untrusted input: it arrives inside whatever file the
    // caller was handed. The streams the interpreter panics on rather than
    // returning an error are refused before it runs ([`crate::validate`]),
    // which is what holds where panics abort (wasm32-unknown-unknown).
    crate::validate::check(bytes, left)?;
    let shared = Rc::new(Cell::new(usize::try_from(*left).unwrap_or(usize::MAX)));
    let played = play(bytes, &shared);
    *left = shared.get() as u64;
    let svg = played?.map_err(|error| VectorError::Unreadable(format!("{error:?}")))?;
    if !draws_anything(&svg) {
        return Err(VectorError::Empty);
    }
    Ok(crate::frame::fit_to_frame(bytes, svg))
}

/// The interpreter run on `bytes`. Natively a panic the validation did not
/// foresee is caught and reported as an unreadable metafile; this is a
/// fallback for a case the fuzzing in `tests/hostile.rs` has not found, not
/// the protection, since a `wasm32-unknown-unknown` build aborts on a panic
/// and has no unwinding to catch it.
#[cfg(not(target_arch = "wasm32"))]
fn play(
    bytes: &[u8],
    left: &Rc<Cell<usize>>,
) -> Result<Result<Vec<u8>, ConvertError>, VectorError> {
    catch_unwind(AssertUnwindSafe(|| convert_to_svg_within(bytes, left)))
        .map_err(|_| VectorError::Unreadable(String::from(PANICKED)))
}

/// The interpreter run on `bytes`.
#[cfg(target_arch = "wasm32")]
fn play(
    bytes: &[u8],
    left: &Rc<Cell<usize>>,
) -> Result<Result<Vec<u8>, ConvertError>, VectorError> {
    Ok(convert_to_svg_within(bytes, left))
}

/// What [`to_svg`] reports when the interpreter panicked on a metafile the
/// validation let through, natively.
#[cfg(not(target_arch = "wasm32"))]
const PANICKED: &str = "the interpreter panicked";

/// Whether an SVG document holds an element that puts ink on the page.
///
/// A metafile whose records the interpreter skips plays to a document
/// with a viewBox and nothing inside it. That is indistinguishable from
/// a blank picture in the output but not in the file, so it is worth
/// telling apart.
fn draws_anything(svg: &[u8]) -> bool {
    const DRAWING: [&[u8]; 8] = [
        b"<path",
        b"<polygon",
        b"<polyline",
        b"<rect",
        b"<image",
        b"<text",
        b"<circle",
        b"<ellipse",
    ];
    DRAWING.iter().any(|tag| contains(svg, tag))
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_not_a_metafile() {
        assert!(matches!(to_svg(b""), Err(VectorError::Unreadable(_))));
        assert!(matches!(
            to_svg(b"not a metafile at all"),
            Err(VectorError::Unreadable(_))
        ));
    }

    #[test]
    fn a_document_with_no_drawing_element_draws_nothing() {
        assert!(!draws_anything(b"<svg viewBox=\"0 0 10 10\"></svg>"));
        assert!(!draws_anything(b"<svg><defs></defs><g></g></svg>"));
    }

    #[test]
    fn a_document_with_any_drawing_element_draws_something() {
        for tag in [
            "<path d=\"M0 0\"/>",
            "<polygon points=\"0,0\"/>",
            "<polyline points=\"0,0\"/>",
            "<rect width=\"1\"/>",
            "<image href=\"x\"/>",
            "<text>a</text>",
            "<circle r=\"1\"/>",
            "<ellipse rx=\"1\"/>",
        ] {
            let svg = format!("<svg>{tag}</svg>");
            assert!(draws_anything(svg.as_bytes()), "{tag}");
        }
    }
}
