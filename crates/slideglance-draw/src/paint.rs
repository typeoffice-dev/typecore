//! What fills an area or a stroke: a colour, a gradient or a tiled pattern.
//!
//! Every paint is in the user space of the item it paints. SVG's
//! `objectBoundingBox` units (a gradient or a pattern stated as fractions of
//! the shape's box) are resolved by `slideglance-render`, which knows the
//! box: it states the same paint in user space with the box's map in the
//! paint's `transform`.

use slideglance_color::ResolvedColor;

use crate::error::{DrawError, finite, non_negative};
use crate::geom::{Affine, Point, Rect};
use crate::item::Item;

/// What fills an area or a stroke.
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    /// One colour, its alpha the paint's opacity.
    Solid(ResolvedColor),
    /// A gradient along a line.
    Linear(Box<LinearGradient>),
    /// A gradient between two circles.
    Radial(Box<RadialGradient>),
    /// Items repeated on a grid of tiles.
    Pattern(Box<Pattern>),
}

/// One colour of a gradient at one place along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    /// Where along the gradient the colour stands, from 0 to 1.
    pub offset: f64,
    /// The colour there, its alpha the stop's opacity.
    pub color: ResolvedColor,
}

/// The stops of a gradient.
///
/// Invariants, checked by [`Stops::new`]: at least one stop, every offset
/// from 0 to 1, no offset smaller than the one before it, and every alpha
/// from 0 to 1. Two stops may share an offset: that is a hard edge, which
/// the presets' banded fills use.
#[derive(Clone, Debug, PartialEq)]
pub struct Stops(Vec<GradientStop>);

impl Stops {
    /// The stops of `stops`, in order.
    ///
    /// # Errors
    ///
    /// [`DrawError::NoStops`], [`DrawError::StopOffsetOutOfRange`],
    /// [`DrawError::StopsOutOfOrder`] or [`DrawError::OpacityOutOfRange`]
    /// when an invariant does not hold.
    pub fn new(stops: Vec<GradientStop>) -> Result<Self, DrawError> {
        if stops.is_empty() {
            return Err(DrawError::NoStops);
        }
        let mut previous = 0.0;
        for (index, stop) in stops.iter().enumerate() {
            if !(0.0..=1.0).contains(&stop.offset) {
                return Err(DrawError::StopOffsetOutOfRange(stop.offset));
            }
            if stop.offset < previous {
                return Err(DrawError::StopsOutOfOrder { index });
            }
            if !(0.0..=1.0).contains(&stop.color.alpha) {
                return Err(DrawError::OpacityOutOfRange(stop.color.alpha));
            }
            previous = stop.offset;
        }
        Ok(Self(stops))
    }

    /// The stops, in order.
    #[must_use]
    pub fn as_slice(&self) -> &[GradientStop] {
        &self.0
    }
}

/// What a gradient paints past its ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Spread {
    /// The end colours carry on.
    #[default]
    Pad,
    /// The gradient repeats, mirrored each time.
    Reflect,
    /// The gradient repeats from its start.
    Repeat,
}

/// A gradient along the line from `start` to `end`, in the space
/// `transform` maps to the item's user space.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearGradient {
    /// Where offset 0 stands.
    pub start: Point,
    /// Where offset 1 stands.
    pub end: Point,
    /// The colours along the line.
    pub stops: Stops,
    /// What is painted past the ends.
    pub spread: Spread,
    /// The gradient's own space within the item's user space.
    pub transform: Affine,
}

/// A gradient from a focal circle to an end circle, as SVG states one, in
/// the space `transform` maps to the item's user space.
///
/// Invariants, checked by [`RadialGradient::new`]: every point and radius
/// finite, the end radius above zero, the focal radius not negative.
#[derive(Clone, Debug, PartialEq)]
pub struct RadialGradient {
    center: Point,
    radius: f64,
    focus: Point,
    focus_radius: f64,
    /// The colours from the focal circle (offset 0) to the end circle (1).
    pub stops: Stops,
    /// What is painted past the end circle.
    pub spread: Spread,
    /// The gradient's own space within the item's user space.
    pub transform: Affine,
}

impl RadialGradient {
    /// The gradient from the circle at `focus` of `focus_radius` to the
    /// circle at `center` of `radius`.
    ///
    /// # Errors
    ///
    /// [`DrawError::NotFinite`], [`DrawError::NotPositive`] or
    /// [`DrawError::Negative`] when an invariant does not hold.
    pub fn new(
        center: Point,
        radius: f64,
        focus: Point,
        focus_radius: f64,
        stops: Stops,
    ) -> Result<Self, DrawError> {
        if !center.is_finite() || !focus.is_finite() {
            return Err(DrawError::NotFinite("a radial gradient's centre"));
        }
        if finite(radius, "a radial gradient's radius")? <= 0.0 {
            return Err(DrawError::NotPositive("a radial gradient's radius"));
        }
        non_negative(focus_radius, "a radial gradient's focal radius")?;
        Ok(Self {
            center,
            radius,
            focus,
            focus_radius,
            stops,
            spread: Spread::Pad,
            transform: Affine::IDENTITY,
        })
    }

    /// The end circle's centre.
    #[must_use]
    pub fn center(&self) -> Point {
        self.center
    }

    /// The end circle's radius.
    #[must_use]
    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// The focal circle's centre.
    #[must_use]
    pub fn focus(&self) -> Point {
        self.focus
    }

    /// The focal circle's radius.
    #[must_use]
    pub fn focus_radius(&self) -> f64 {
        self.focus_radius
    }
}

/// Items drawn once in a tile and repeated across the plane.
///
/// The tile is a rectangle in the pattern's own space, and `transform` maps
/// that space to the item's user space (SVG's `patternTransform`). The
/// items are drawn in the tile's space with its top-left corner at the
/// tile's `x`, `y` and are clipped to it.
///
/// Invariant, checked by [`Pattern::new`]: the tile covers some area.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    tile: Rect,
    /// The pattern's own space within the item's user space.
    pub transform: Affine,
    /// What one tile draws.
    pub items: Vec<Item>,
}

impl Pattern {
    /// The pattern repeating `items` on tiles of `tile`.
    ///
    /// # Errors
    ///
    /// [`DrawError::NoArea`] when `tile` has no area or a field that is not finite.
    pub fn new(tile: Rect, transform: Affine, items: Vec<Item>) -> Result<Self, DrawError> {
        if !tile.has_area() {
            return Err(DrawError::NoArea("a pattern tile"));
        }
        Ok(Self {
            tile,
            transform,
            items,
        })
    }

    /// The tile, in the pattern's own space.
    #[must_use]
    pub fn tile(&self) -> Rect {
        self.tile
    }
}

#[cfg(test)]
mod tests {
    use slideglance_color::Rgb;

    use super::*;

    fn stop(offset: f64) -> GradientStop {
        GradientStop {
            offset,
            color: ResolvedColor::opaque(Rgb::new(0, 0, 0)),
        }
    }

    #[test]
    fn stops_must_not_go_backwards() {
        assert!(Stops::new(vec![stop(0.0), stop(0.5), stop(1.0)]).is_ok());
        assert_eq!(
            Stops::new(vec![stop(0.0), stop(0.6), stop(0.4)]),
            Err(DrawError::StopsOutOfOrder { index: 2 })
        );
    }

    #[test]
    fn two_stops_at_one_offset_are_a_hard_edge_not_an_error() {
        assert!(Stops::new(vec![stop(0.0), stop(0.5), stop(0.5), stop(1.0)]).is_ok());
    }

    #[test]
    fn a_gradient_has_a_stop_and_every_offset_lies_from_zero_to_one() {
        assert_eq!(Stops::new(Vec::new()), Err(DrawError::NoStops));
        assert_eq!(
            Stops::new(vec![stop(0.0), stop(1.2)]),
            Err(DrawError::StopOffsetOutOfRange(1.2))
        );
        assert!(Stops::new(vec![stop(f64::NAN)]).is_err());
        let translucent = GradientStop {
            offset: 0.5,
            color: ResolvedColor::new(Rgb::new(1, 2, 3), 1.5),
        };
        assert_eq!(
            Stops::new(vec![translucent]),
            Err(DrawError::OpacityOutOfRange(1.5))
        );
    }

    #[test]
    fn a_radial_gradient_has_a_positive_radius_and_no_negative_focal_radius() {
        let stops = || Stops::new(vec![stop(0.0)]).expect("valid");
        let c = Point::new(10.0, 10.0);
        assert!(RadialGradient::new(c, 5.0, c, 0.0, stops()).is_ok());
        assert_eq!(
            RadialGradient::new(c, 0.0, c, 0.0, stops()),
            Err(DrawError::NotPositive("a radial gradient's radius"))
        );
        assert_eq!(
            RadialGradient::new(c, 5.0, c, -1.0, stops()),
            Err(DrawError::Negative("a radial gradient's focal radius"))
        );
        assert!(RadialGradient::new(Point::new(f64::NAN, 0.0), 5.0, c, 0.0, stops()).is_err());
    }

    #[test]
    fn a_pattern_tile_covers_some_area() {
        assert!(Pattern::new(Rect::new(0.0, 0.0, 8.0, 8.0), Affine::IDENTITY, Vec::new()).is_ok());
        assert_eq!(
            Pattern::new(Rect::new(0.0, 0.0, 0.0, 8.0), Affine::IDENTITY, Vec::new()),
            Err(DrawError::NoArea("a pattern tile"))
        );
    }
}
