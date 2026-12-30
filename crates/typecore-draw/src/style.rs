//! How a path is filled and stroked.
//!
//! Arrowheads (SVG's `<marker>`) and text decorations are not styles here:
//! `typeslides-render` draws each as paths of its own, so a backend has no
//! marker or decoration to place.

use crate::error::{DrawError, finite, positive};
use crate::paint::Paint;

/// Which points a self-crossing path's fill covers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FillRule {
    /// A point is inside when the path winds round it a non-zero number of times.
    #[default]
    NonZero,
    /// A point is inside when a ray from it crosses the path an odd number of times.
    EvenOdd,
}

/// The fill of an area.
#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    /// What fills it.
    pub paint: Paint,
    /// Which points are inside.
    pub rule: FillRule,
}

/// How a backend draws the edges of an area.
///
/// SlideGlance 1 wrote SVG's `shape-rendering="crispEdges"` on hairlines,
/// background rectangles, table rules, pattern cells and one clip, so each
/// edge lands on whole device pixels as PowerPoint draws it; anti-aliasing
/// those edges blurs a one-pixel rule across two pixels and lets the page
/// show through a seam between two abutting rectangles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EdgeMode {
    /// Anti-aliased: an edge partly covering a pixel paints it partly.
    #[default]
    Smooth,
    /// Aliased: a pixel is painted whole or not at all, by whether its
    /// centre is inside. A stroke draws as PowerPoint draws a shape's
    /// outline: the geometry fitted to its box with each of the box's
    /// edges moved to where a band of whole device pixels about it centres,
    /// the line whole device pixels wide and anti-aliased, so a side on the
    /// box is crisp and one inside it lies where the fitted geometry puts it
    /// (`testing/powerpoint-probes/axis-edges`, `remaining`).
    Crisp,
    /// A connector's line as PowerPoint draws it: the path moved whole so
    /// the top-left corner of its bounds lands where a crisp band's centre
    /// would, the line whole device pixels wide and anti-aliased
    /// (`testing/powerpoint-probes/axis-edges`, `outlines`). A fill draws
    /// smooth.
    Anchored,
    /// A picture's line, its path the picture's frame moved out by half the
    /// line's width, as PowerPoint draws it: whole device pixels wide, each
    /// axis-aligned side centred on the frame's edge rounded to a whole pixel
    /// and moved out by half the stated width, on a quarter pixel,
    /// anti-aliased (`testing/powerpoint-probes/axis-edges`, `outlines`). A
    /// fill draws smooth.
    Outside,
    /// A rectangle's inset line as PowerPoint draws it on its pixels: the
    /// item's frame gives the rectangle, and each side is a band of whole
    /// device pixels inside its edge rounded to a whole pixel
    /// (`testing/powerpoint-probes/axis-edges`, `outlines`). A backend
    /// drawing no pixels strokes the path as given. A fill draws smooth.
    Inset,
    /// A rectangle's inset compound line as PowerPoint draws it on its
    /// pixels: as [`EdgeMode::Inset`] places one line, a whole device pixel
    /// further in on every side (`testing/powerpoint-probes/axis-edges`,
    /// `remaining`). A backend drawing no pixels strokes the path as given.
    /// A fill draws smooth.
    InsetCompound,
    /// An inset line on geometry other than a rectangle as PowerPoint places
    /// a compound one on any and a single one on geometry with a corner
    /// bending in. The path is the geometry moved in by half
    /// the line's width, and the frame moved in by half the width is fitted
    /// to the box [`EdgeMode::InsetCompound`] places a rectangle's compound
    /// line on, so a side on the frame lies where a rectangle's would and a
    /// curve or a slanted side moves with it
    /// (`testing/powerpoint-probes/axis-edges`, `residue3`). A backend
    /// drawing no pixels strokes the path as given. A fill draws smooth.
    InsetShape,
    /// The line of a shape PowerPoint draws in a 3D scene, which it renders
    /// into a raster of its own on whole device pixels: the line's outer box
    /// fitted to that box rounded out to whole pixels, the line at its
    /// stated width and anti-aliased, an inset line drawn about the edge as
    /// a centred one is (`testing/powerpoint-probes/axis-edges`, `residue`).
    /// A backend drawing no pixels strokes the path as given. A fill draws
    /// smooth.
    Scene,
    /// A rectangle's inset line in a 3D scene as PowerPoint draws it into
    /// the scene's raster: on the path its PDF strokes an inset line on
    /// (`Inset`), the line's outer box fitted to that box with each edge on
    /// the nearest whole pixel, at its stated width, anti-aliased
    /// (`testing/powerpoint-probes/axis-edges`, `residue2`: its outer edge
    /// 1/300 inch outside the rectangle's in the PDF's 300 dpi raster of
    /// the scene, and on the same whole pixel at every phase in the
    /// pictures). A backend drawing no pixels strokes the path as given. A
    /// fill draws smooth.
    SceneInset,
}

/// How a backend drawing pixels counts a stroke's coverage of a pixel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Coverage {
    /// The area of the pixel the stroke covers.
    #[default]
    Area,
    /// Which of eight sample points the stroke holds, as PowerPoint 16.114
    /// covers a shape's line in its pictures: 32 levels a sample
    /// (`testing/powerpoint-probes/axis-edges`, `coverage`). A line it draws
    /// as a filled outline, split into compound lines or stopped under its
    /// arrowheads, takes the area. A backend drawing no pixels ignores it.
    Eighths,
}

/// The shape of a stroke's open ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineCap {
    /// The stroke stops at the end point.
    #[default]
    Butt,
    /// A half circle past the end point.
    Round,
    /// A half square past the end point.
    Square,
}

/// The shape of a stroke's corners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineJoin {
    /// A sharp corner, cut to a bevel past the miter limit.
    #[default]
    Miter,
    /// A rounded corner.
    Round,
    /// A corner cut straight across.
    Bevel,
}

/// A dash pattern: lengths of dash and gap in turn, and where along the
/// pattern the stroke starts.
///
/// Invariants, checked by [`Dash::new`]: at least one length, every length
/// finite and not negative, the lengths adding up to more than zero, and
/// the offset finite. An odd count repeats once more, as SVG states.
#[derive(Clone, Debug, PartialEq)]
pub struct Dash {
    lengths: Vec<f64>,
    offset: f64,
}

impl Dash {
    /// The pattern of `lengths`, started `offset` along it.
    ///
    /// # Errors
    ///
    /// [`DrawError::InvalidDash`] or [`DrawError::NotFinite`] when an
    /// invariant does not hold.
    pub fn new(lengths: Vec<f64>, offset: f64) -> Result<Self, DrawError> {
        if lengths.iter().any(|l| !l.is_finite() || *l < 0.0) {
            return Err(DrawError::InvalidDash);
        }
        if lengths.iter().sum::<f64>() <= 0.0 {
            return Err(DrawError::InvalidDash);
        }
        finite(offset, "a dash offset")?;
        Ok(Self { lengths, offset })
    }

    /// The dash and gap lengths, in px.
    #[must_use]
    pub fn lengths(&self) -> &[f64] {
        &self.lengths
    }

    /// How far along the pattern the stroke starts, in px.
    #[must_use]
    pub fn offset(&self) -> f64 {
        self.offset
    }
}

/// The stroke of a path's outline.
///
/// Invariants, checked by [`Stroke::new`] and [`Stroke::with_miter_limit`]:
/// the width is above zero (a zero-width stroke draws nothing, and the
/// caller drops it) and the miter limit is at least 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    /// What paints the stroke.
    pub paint: Paint,
    width: f64,
    /// The shape of open ends.
    pub cap: LineCap,
    /// The shape of corners.
    pub join: LineJoin,
    miter_limit: f64,
    /// The dash pattern; `None` for a solid stroke.
    pub dash: Option<Dash>,
    /// How a backend drawing pixels counts the stroke's coverage.
    pub coverage: Coverage,
}

impl Stroke {
    /// A solid stroke `width` px wide with butt caps, miter joins and SVG's
    /// default miter limit of 4.
    ///
    /// # Errors
    ///
    /// [`DrawError::NotPositive`] or [`DrawError::NotFinite`] when `width`
    /// is not a length above zero.
    pub fn new(paint: Paint, width: f64) -> Result<Self, DrawError> {
        positive(width, "a stroke width")?;
        Ok(Self {
            paint,
            width,
            cap: LineCap::Butt,
            join: LineJoin::Miter,
            miter_limit: 4.0,
            dash: None,
            coverage: Coverage::Area,
        })
    }

    /// The stroke with a miter limit of `limit`.
    ///
    /// # Errors
    ///
    /// [`DrawError::NotPositive`] when `limit` is below 1, the smallest
    /// ratio a miter can have.
    pub fn with_miter_limit(mut self, limit: f64) -> Result<Self, DrawError> {
        if finite(limit, "a miter limit")? < 1.0 {
            return Err(DrawError::NotPositive("a miter limit above 1"));
        }
        self.miter_limit = limit;
        Ok(self)
    }

    /// The width, in px.
    #[must_use]
    pub fn width(&self) -> f64 {
        self.width
    }

    /// The miter limit, as a ratio of the miter's length to the width.
    #[must_use]
    pub fn miter_limit(&self) -> f64 {
        self.miter_limit
    }

    /// The dash and gap lengths in turn, an even count of them, for a stroker that draws
    /// nothing along a segment of no length: under a cap that reaches past the ends of a
    /// dash, a dash of no length is a hair long and the gap after it as much shorter, so
    /// that its caps are drawn as the dot SVG and PDF draw. `None` for a solid stroke.
    #[must_use]
    pub fn stroked_dashes(&self) -> Option<Vec<f64>> {
        let mut lengths = self.dash.as_ref()?.lengths().to_vec();
        if lengths.len() % 2 == 1 {
            lengths.extend_from_within(..);
        }
        if self.cap != LineCap::Butt {
            let hair = DOT_LENGTH * self.width;
            for [dash, gap] in lengths.as_chunks_mut().0 {
                if *dash == 0.0 {
                    *dash = hair.min(*gap);
                    *gap -= *dash;
                }
            }
        }
        Some(lengths)
    }
}

/// The length [`Stroke::stroked_dashes`] gives a dash of none, in stroke widths: far below a
/// pixel for any line, and long enough for its two ends to be told apart.
const DOT_LENGTH: f64 = 1e-3;

#[cfg(test)]
mod tests {
    use typecore_color::{ResolvedColor, Rgb};

    use super::*;

    fn black() -> Paint {
        Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0)))
    }

    #[test]
    fn a_stroke_has_a_width_above_zero() {
        assert_eq!(Stroke::new(black(), 1.5).map(|s| s.width()), Ok(1.5));
        assert_eq!(
            Stroke::new(black(), 0.0),
            Err(DrawError::NotPositive("a stroke width"))
        );
        assert!(Stroke::new(black(), -2.0).is_err());
        assert!(Stroke::new(black(), f64::NAN).is_err());
    }

    #[test]
    fn a_miter_limit_is_at_least_one() {
        let stroke = Stroke::new(black(), 1.0).expect("valid");
        assert_eq!(stroke.miter_limit(), 4.0);
        assert!(stroke.clone().with_miter_limit(1.0).is_ok());
        assert!(stroke.with_miter_limit(0.5).is_err());
    }

    #[test]
    fn a_dash_of_no_length_is_stroked_as_a_hair_under_a_cap_that_reaches_past_it() {
        let dashed = |cap, lengths: &[f64]| {
            let mut stroke = Stroke::new(black(), 8.0).expect("valid");
            stroke.cap = cap;
            stroke.dash = Some(Dash::new(lengths.to_vec(), 0.0).expect("valid"));
            stroke.stroked_dashes().expect("dashed")
        };
        assert_eq!(dashed(LineCap::Round, &[0.0, 16.0]), [0.008, 15.992]);
        assert_eq!(
            dashed(LineCap::Square, &[24.0, 32.0, 0.0, 32.0]),
            [24.0, 32.0, 0.008, 31.992]
        );
        // A flat end draws nothing at a dash of no length.
        assert_eq!(dashed(LineCap::Butt, &[0.0, 16.0]), [0.0, 16.0]);
        // An odd list repeats with dash and gap swapped, as SVG reads it.
        assert_eq!(dashed(LineCap::Butt, &[4.0]), [4.0, 4.0]);
        assert_eq!(
            Stroke::new(black(), 8.0).expect("valid").stroked_dashes(),
            None
        );
    }

    #[test]
    fn a_dash_pattern_has_length_and_no_negative_entry() {
        assert!(Dash::new(vec![4.0, 2.0], 0.0).is_ok());
        // A zero dash with a gap draws dots under round caps: allowed.
        assert!(Dash::new(vec![0.0, 3.0], 1.0).is_ok());
        assert_eq!(Dash::new(Vec::new(), 0.0), Err(DrawError::InvalidDash));
        assert_eq!(Dash::new(vec![0.0, 0.0], 0.0), Err(DrawError::InvalidDash));
        assert_eq!(Dash::new(vec![4.0, -1.0], 0.0), Err(DrawError::InvalidDash));
        assert!(Dash::new(vec![4.0, 2.0], f64::INFINITY).is_err());
    }
}
