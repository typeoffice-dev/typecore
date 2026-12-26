//! Why a display list item was refused.

use core::fmt;
use std::error::Error;

use crate::node::NodeKey;
use crate::picture::ImageId;
use crate::text::FaceId;

/// A value a display list item cannot hold. Each constructor that checks an
/// invariant returns one, so a backend never meets a value it would have to
/// guess about.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawError {
    /// A coordinate, length or factor is NaN or infinite.
    NotFinite(&'static str),
    /// A path holds no elements.
    EmptyPath,
    /// A path's first element is not a move: the pen has no place to start.
    PathStartsWithoutMove,
    /// A gradient has no stops.
    NoStops,
    /// A gradient stop's offset lies outside 0 to 1.
    StopOffsetOutOfRange(f64),
    /// A gradient stop's offset is smaller than the one before it.
    StopsOutOfOrder {
        /// The index of the stop that goes backwards.
        index: usize,
    },
    /// An opacity or an alpha lies outside 0 to 1.
    OpacityOutOfRange(f64),
    /// A length that must be above zero is not.
    NotPositive(&'static str),
    /// A length that must not be below zero is.
    Negative(&'static str),
    /// A dash pattern has a negative entry, or entries that add up to zero.
    InvalidDash,
    /// A rectangle that must cover some area does not.
    NoArea(&'static str),
    /// A filter has no primitives.
    EmptyFilter,
    /// A filter primitive reads the result of itself or of a later one.
    FilterForwardReference {
        /// The primitive reading the result.
        primitive: usize,
        /// The result it reads.
        input: usize,
    },
    /// A transfer table or a merge has no entries.
    EmptyList(&'static str),
    /// A glyph's cluster lies past the run's text.
    ClusterOutOfRange {
        /// The glyph's index in the run.
        glyph: usize,
        /// The cluster it names, in characters.
        cluster: usize,
    },
    /// A glyph run names a face the display list does not hold.
    UnknownFace(FaceId),
    /// A picture names an image the display list does not hold.
    UnknownImage(ImageId),
    /// A picture's source rectangle reaches outside its image.
    SourceOutsideImage(ImageId),
    /// A path item has neither a fill nor a stroke, so it draws nothing.
    PaintsNothing,
    /// A node key is empty.
    EmptyKey,
    /// Two groups of one display list carry the same node key.
    DuplicateKey(NodeKey),
    /// A link names an empty URL.
    EmptyLink,
    /// Decoded pixels are not as many bytes as the image's size asks for.
    PixelCount {
        /// Width times height times four.
        expected: u64,
        /// The bytes held.
        found: u64,
    },
    /// A premultiplied pixel has a colour channel above its alpha.
    NotPremultiplied {
        /// The pixel's index, rows top first.
        pixel: usize,
    },
    /// A warp holds more cells than `warp::MAX_WARP_CELLS`.
    TooManyCells(usize),
    /// A warp cell's source triangle reaches past the warp's area.
    CellOutsideSource(usize),
    /// A list stated once a filter primitive (subregions, colour spaces) or once a
    /// convolution kernel entry holds another number of entries.
    CountMismatch {
        /// What the list states.
        what: &'static str,
        /// The entries it needs.
        expected: usize,
        /// The entries it holds.
        found: usize,
    },
    /// A number says how much is computed at each pixel, and says more than a filter takes.
    PastBound {
        /// What the number states.
        what: &'static str,
        /// The most it may be.
        most: usize,
        /// What it is.
        found: usize,
    },
}

impl fmt::Display for DrawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFinite(what) => write!(f, "{what} is not a finite number"),
            Self::EmptyPath => f.write_str("a path holds no elements"),
            Self::PathStartsWithoutMove => f.write_str("a path does not start with a move"),
            Self::NoStops => f.write_str("a gradient has no stops"),
            Self::StopOffsetOutOfRange(v) => write!(f, "a stop offset of {v} lies outside 0 to 1"),
            Self::StopsOutOfOrder { index } => {
                write!(f, "gradient stop {index} lies before the stop ahead of it")
            }
            Self::OpacityOutOfRange(v) => write!(f, "an opacity of {v} lies outside 0 to 1"),
            Self::NotPositive(what) => write!(f, "{what} must be above zero"),
            Self::Negative(what) => write!(f, "{what} must not be negative"),
            Self::InvalidDash => f.write_str("a dash pattern is negative or adds up to zero"),
            Self::NoArea(what) => write!(f, "{what} covers no area"),
            Self::EmptyFilter => f.write_str("a filter has no primitives"),
            Self::FilterForwardReference { primitive, input } => write!(
                f,
                "filter primitive {primitive} reads result {input}, which is not before it"
            ),
            Self::EmptyList(what) => write!(f, "{what} has no entries"),
            Self::ClusterOutOfRange { glyph, cluster } => {
                write!(
                    f,
                    "glyph {glyph} names cluster {cluster}, past the run's text"
                )
            }
            Self::UnknownFace(id) => write!(f, "face {} is not in the display list", id.index()),
            Self::UnknownImage(id) => {
                write!(f, "image {} is not in the display list", id.index())
            }
            Self::SourceOutsideImage(id) => {
                write!(f, "a source rectangle reaches outside image {}", id.index())
            }
            Self::PaintsNothing => f.write_str("a path has neither a fill nor a stroke"),
            Self::EmptyKey => f.write_str("a node key is empty"),
            Self::DuplicateKey(key) => {
                write!(f, "node key {} is used by two groups", key.as_str())
            }
            Self::EmptyLink => f.write_str("a link names an empty URL"),
            Self::PixelCount { expected, found } => {
                write!(f, "decoded pixels need {expected} bytes, {found} are held")
            }
            Self::NotPremultiplied { pixel } => {
                write!(
                    f,
                    "premultiplied pixel {pixel} has a channel above its alpha"
                )
            }
            Self::TooManyCells(n) => write!(f, "a warp holds {n} cells, past its bound"),
            Self::CellOutsideSource(index) => {
                write!(f, "warp cell {index} reads past the warp's area")
            }
            Self::CountMismatch {
                what,
                expected,
                found,
            } => write!(
                f,
                "{what} holds {found} entries where {expected} are needed"
            ),
            Self::PastBound { what, most, found } => {
                write!(f, "{found} is more than the {most} {what} may be")
            }
        }
    }
}

impl Error for DrawError {}

/// `Ok` when `value` is finite.
pub(crate) fn finite(value: f64, what: &'static str) -> Result<f64, DrawError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(DrawError::NotFinite(what))
    }
}

/// `Ok` when `value` is finite and above zero.
pub(crate) fn positive(value: f64, what: &'static str) -> Result<f64, DrawError> {
    if finite(value, what)? > 0.0 {
        Ok(value)
    } else {
        Err(DrawError::NotPositive(what))
    }
}

/// `Ok` when `value` is finite and not below zero.
pub(crate) fn non_negative(value: f64, what: &'static str) -> Result<f64, DrawError> {
    if finite(value, what)? >= 0.0 {
        Ok(value)
    } else {
        Err(DrawError::Negative(what))
    }
}

/// An opacity between 0 (nothing shows) and 1 (fully opaque).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opacity(f64);

impl Opacity {
    /// Fully opaque.
    pub const OPAQUE: Self = Self(1.0);

    /// `value` as an opacity.
    ///
    /// # Errors
    ///
    /// [`DrawError::OpacityOutOfRange`] when `value` is not a number from 0 to 1.
    pub fn new(value: f64) -> Result<Self, DrawError> {
        if (0.0..=1.0).contains(&value) {
            Ok(Self(value))
        } else {
            Err(DrawError::OpacityOutOfRange(value))
        }
    }

    /// The opacity as a number from 0 to 1.
    #[must_use]
    pub fn get(self) -> f64 {
        self.0
    }
}

impl Default for Opacity {
    fn default() -> Self {
        Self::OPAQUE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opacity_is_a_number_from_zero_to_one() {
        assert_eq!(Opacity::new(0.0).map(Opacity::get), Ok(0.0));
        assert_eq!(Opacity::new(1.0).map(Opacity::get), Ok(1.0));
        assert_eq!(Opacity::new(1.5), Err(DrawError::OpacityOutOfRange(1.5)));
        assert!(Opacity::new(-0.1).is_err());
        assert!(Opacity::new(f64::NAN).is_err());
    }

    #[test]
    fn the_length_checks_tell_zero_from_negative() {
        assert_eq!(positive(0.0, "w"), Err(DrawError::NotPositive("w")));
        assert_eq!(non_negative(0.0, "w"), Ok(0.0));
        assert_eq!(non_negative(-1.0, "w"), Err(DrawError::Negative("w")));
        assert_eq!(positive(f64::INFINITY, "w"), Err(DrawError::NotFinite("w")));
    }
}
