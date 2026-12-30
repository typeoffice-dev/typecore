//! A solid as the page shows it: the planes it is made of, each under its own light.
//!
//! One drawing lies over the whole solid, straight through its depth. A [`Plane`] shows the part
//! of it that stands over the plane, or a colour of its own, in what its light makes of it, and
//! hides whatever of the solid lies behind it, or shows it where it is clear if that is a plane
//! meant to be seen so ([`Plane::beneath`]). So the planes come in any order: a backend finds
//! the nearest at every place it samples, and draws the smooth edge where one ends before
//! another as it draws the solid's own. A smooth edge of the drawing where a plane ends would
//! thin the plane's a second time, so a drawing laid over depth reaches past the solid's. The
//! drawing and the solid together are a [`Warp`](crate::warp::Warp).

use std::sync::Arc;

use typecore_color::{ResolvedColor, Rgb};

use crate::error::DrawError;
use crate::geom::{Point, Rect};

/// The most planes one solid holds, so that one item's work is bounded whatever a caller asks
/// for.
pub const MAX_SOLID_PLANES: usize = 1 << 18;

/// What a surface makes of a colour under its lights: each channel, in 8-bit units, times `gain`
/// and with `added` on top, for red, green and blue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shade {
    /// What each channel is multiplied by.
    pub gain: [f64; 3],
    /// What is added to it, in 8-bit units.
    pub added: [f64; 3],
    /// What the colour's opacity is multiplied by, 0 to 1.
    pub alpha: f64,
}

impl Shade {
    /// The shade that leaves a colour as it is.
    pub const CLEAR: Self = Self {
        gain: [1.0; 3],
        added: [0.0; 3],
        alpha: 1.0,
    };

    /// Whether the surface shows what lies behind it.
    #[must_use]
    pub const fn is_translucent(&self) -> bool {
        self.alpha < 1.0
    }

    /// This shade over a surface painted `opacity` opaque. What the light adds is a gleam on the
    /// surface, as bright on a clear one as on an opaque one, so the paint it shows through is
    /// brighter by as much more.
    #[must_use]
    pub fn over(self, opacity: f64) -> Self {
        if opacity <= 0.0 || opacity >= 1.0 {
            return self;
        }
        Self {
            added: self.added.map(|v| v / opacity),
            ..self
        }
    }

    /// `colour` under this shade, its opacity times the shade's.
    #[must_use]
    pub fn apply(self, colour: ResolvedColor) -> ResolvedColor {
        let shade = self.over(colour.alpha);
        let channel = |c: u8, k: usize| {
            (f64::from(c) * shade.gain[k] + shade.added[k])
                .round()
                .clamp(0.0, 255.0) as u8
        };
        ResolvedColor::new(
            Rgb::new(
                channel(colour.rgb.r, 0),
                channel(colour.rgb.g, 1),
                channel(colour.rgb.b, 2),
            ),
            colour.alpha * self.alpha,
        )
    }

    /// The shade `share` of the way from this one to `other`.
    #[must_use]
    pub fn toward(self, other: Self, share: f64) -> Self {
        let mix = |a: f64, b: f64| (b - a) * share + a;
        Self {
            gain: [0, 1, 2].map(|c| mix(self.gain[c], other.gain[c])),
            added: [0, 1, 2].map(|c| mix(self.added[c], other.added[c])),
            alpha: mix(self.alpha, other.alpha),
        }
    }
}

/// Shades one after another, each at its share of the way from one end to the other, the first and
/// the last going on past them. The planes of a solid that turn alike share them.
#[derive(Clone, Debug, PartialEq)]
pub struct Shades(Arc<[(f64, Shade)]>);

impl Shades {
    /// The same shade all the way.
    #[must_use]
    pub fn even(shade: Shade) -> Self {
        Self(Arc::new([(0.0, shade)]))
    }

    /// `shades`, each with its share of the way, in order.
    ///
    /// # Errors
    ///
    /// [`DrawError::EmptyList`] for none, [`DrawError::NotFinite`] for a number that is not
    /// finite, [`DrawError::StopOffsetOutOfRange`] and [`DrawError::StopsOutOfOrder`] for the
    /// shares of a gradient that breaks the same rules, and [`DrawError::OpacityOutOfRange`] for
    /// an alpha outside 0 to 1.
    pub fn new(shades: Vec<(f64, Shade)>) -> Result<Self, DrawError> {
        if shades.is_empty() {
            return Err(DrawError::EmptyList("the shades of a plane"));
        }
        let mut last = 0.0;
        for (index, (share, shade)) in shades.iter().enumerate() {
            if !(0.0..=1.0).contains(share) {
                return Err(DrawError::StopOffsetOutOfRange(*share));
            }
            if *share < last {
                return Err(DrawError::StopsOutOfOrder { index });
            }
            last = *share;
            if !shade.gain.iter().chain(&shade.added).all(|v| v.is_finite()) {
                return Err(DrawError::NotFinite("a shade"));
            }
            if !(0.0..=1.0).contains(&shade.alpha) {
                return Err(DrawError::OpacityOutOfRange(shade.alpha));
            }
        }
        Ok(Self(shades.into()))
    }

    /// The shades, each at its share of the way.
    #[must_use]
    pub fn all(&self) -> &[(f64, Shade)] {
        &self.0
    }
}

/// The light over a plane, by the place of the drawing that stands over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shading {
    /// The place of the drawing the shades start at.
    pub from: Point,
    /// The place they end at; the same place for a shade that is even.
    pub to: Point,
    /// The shades, by their place among the solid's.
    pub shades: usize,
}

/// One point of a plane: where the page shows it and what lies over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    /// Where the page shows it.
    pub page: Point,
    /// How far from the eye it lies, by which a lens makes it smaller: the same throughout for a
    /// camera without perspective.
    pub distance: f64,
    /// How near the viewer it lies against the other planes of the solid, in a measure that
    /// changes evenly across the page.
    pub near: f64,
    /// The point of the drawing that stands over it.
    pub source: Point,
}

/// Where the points of a plane stand, by the points of the page that show them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    source: [[f64; 3]; 3],
    near: [f64; 3],
}

impl Sight {
    /// A plane lying on the page as it is drawn, `near` the viewer all over.
    #[must_use]
    pub const fn flat(near: f64) -> Self {
        Self {
            source: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            near: [0.0, 0.0, near],
        }
    }

    /// A plane lying on the page as it is drawn, as near the viewer at `(x, y)` as `near[0] * x +
    /// near[1] * y + near[2]`.
    #[must_use]
    pub const fn lying(near: [f64; 3]) -> Self {
        Self {
            near,
            ..Self::flat(0.0)
        }
    }

    /// The plane through three of its points; `None` where the page shows them on one line, a
    /// plane seen edge on.
    #[must_use]
    pub fn through(corners: [Corner; 3]) -> Option<Self> {
        let page = corners.map(|c| [c.page.x, c.page.y, 1.0]);
        let shares = inverse(columns(page))?;
        let near = times_row(corners.map(|c| c.near), &shares);
        // As the eye sees them the points weigh by their distance: their middles do not lie in
        // the middle of the page's.
        let seen = [0, 1, 2].map(|k| page[k].map(|v| v * corners[k].distance));
        let shares = inverse(columns(seen))?;
        let source = [
            times_row(corners.map(|c| c.source.x), &shares),
            times_row(corners.map(|c| c.source.y), &shares),
            times_row([1.0; 3], &shares),
        ];
        let sight = Self { source, near };
        sight.is_finite().then_some(sight)
    }

    /// The matrix from a point `(x, y, 1)` of the page to the drawing's, rows first: the first two
    /// numbers it gives, over the third, are the point of the drawing.
    #[must_use]
    pub const fn source(&self) -> &[[f64; 3]; 3] {
        &self.source
    }

    /// How near the viewer the plane lies at a point `(x, y)` of the page: `n[0] * x + n[1] * y +
    /// n[2]`.
    #[must_use]
    pub const fn near(&self) -> [f64; 3] {
        self.near
    }

    /// Whether the page shows the drawing on this plane where the drawing itself lies.
    #[must_use]
    pub fn is_flat(&self) -> bool {
        self.source == Self::flat(0.0).source
    }

    fn is_finite(&self) -> bool {
        self.source
            .iter()
            .flatten()
            .chain(&self.near)
            .all(|v| v.is_finite())
    }
}

/// The matrix whose columns are `of`.
fn columns(of: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    [0, 1, 2].map(|row| [of[0][row], of[1][row], of[2][row]])
}

fn times_row(row: [f64; 3], m: &[[f64; 3]; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| row[0] * m[0][k] + row[1] * m[1][k] + row[2] * m[2][k])
}

/// The inverse of `m`; `None` for a matrix that flattens what it maps.
fn inverse(m: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let minor =
        |r0: usize, r1: usize, c0: usize, c1: usize| m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0];
    let first = [minor(1, 2, 1, 2), -minor(1, 2, 0, 2), minor(1, 2, 0, 1)];
    let det = m[0][0] * first[0] + m[0][1] * first[1] + m[0][2] * first[2];
    if !det.is_finite() || det.abs() < 1e-12 {
        return None;
    }
    let adjugate = [
        [first[0], -minor(0, 2, 1, 2), minor(0, 1, 1, 2)],
        [first[1], minor(0, 2, 0, 2), -minor(0, 1, 0, 2)],
        [first[2], -minor(0, 2, 0, 1), minor(0, 1, 0, 1)],
    ];
    Some(adjugate.map(|row| row.map(|v| v / det)))
}

/// What a plane shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlanePaint {
    /// The drawing that stands over it.
    Drawing,
    /// One colour.
    Colour(ResolvedColor),
}

/// Where a plane ends on the page.
#[derive(Clone, Debug, PartialEq)]
pub enum PlaneOutline {
    /// Its four corners in order.
    Quad([Point; 4]),
    /// Closed polygons; a hole runs the other way round than what it is cut from.
    Polygons(Vec<Vec<Point>>),
}

impl PlaneOutline {
    /// The polygons.
    pub fn polygons(&self) -> impl Iterator<Item = &[Point]> {
        let (quad, polygons): (Option<&[Point]>, &[Vec<Point>]) = match self {
            Self::Quad(corners) => (Some(corners), &[]),
            Self::Polygons(polygons) => (None, polygons),
        };
        quad.into_iter().chain(polygons.iter().map(Vec::as_slice))
    }
}

/// One plane of a solid.
#[derive(Clone, Debug, PartialEq)]
pub struct Plane {
    /// Its outline on the page.
    pub outline: PlaneOutline,
    /// Where its points stand.
    pub sight: Sight,
    /// What it shows.
    pub paint: PlanePaint,
    /// The light over it; `None` shows it as it is.
    pub shading: Option<Shading>,
    /// Whether the planes that are not so show it where they are clear: the nearest of them lies
    /// over the nearest of these, unless that is nearer still. No plane shows more of the solid.
    pub beneath: bool,
}

/// The planes of a solid the page shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    planes: Arc<[Plane]>,
    shades: Arc<[Shades]>,
    /// The box the planes cover, found once: a canvas asks for it at every frame.
    bounds: Option<Rect>,
}

impl Solid {
    /// A solid of `planes`, whose shadings name `shades`.
    ///
    /// # Errors
    ///
    /// [`DrawError::PastBound`] past [`MAX_SOLID_PLANES`], [`DrawError::NotFinite`] for a point
    /// that is not finite, and [`DrawError::CountMismatch`] for a plane naming shades that are not
    /// there.
    pub fn new(planes: Vec<Plane>, shades: Vec<Shades>) -> Result<Self, DrawError> {
        if planes.len() > MAX_SOLID_PLANES {
            return Err(DrawError::PastBound {
                what: "planes a solid holds",
                most: MAX_SOLID_PLANES,
                found: planes.len(),
            });
        }
        for plane in &planes {
            let shading = plane.shading;
            let mut points = plane.outline.polygons().flatten();
            if !points.all(|p| p.is_finite())
                || !plane.sight.is_finite()
                || shading.is_some_and(|s| !(s.from.is_finite() && s.to.is_finite()))
            {
                return Err(DrawError::NotFinite("a solid's plane"));
            }
            if let Some(shading) = shading
                && shading.shades >= shades.len()
            {
                return Err(DrawError::CountMismatch {
                    what: "the shades of a solid",
                    expected: shading.shades + 1,
                    found: shades.len(),
                });
            }
        }
        let points = planes.iter().flat_map(|p| p.outline.polygons().flatten());
        Ok(Self {
            bounds: Rect::covering(points.copied()),
            planes: planes.into(),
            shades: shades.into(),
        })
    }

    /// The solid with `tone` applied to each colour its planes have of their own; what they show
    /// of the drawing is the drawing's to change.
    #[must_use]
    pub fn toned(&self, tone: impl Fn(ResolvedColor) -> ResolvedColor) -> Self {
        let plane = |plane: &Plane| Plane {
            paint: match plane.paint {
                PlanePaint::Drawing => PlanePaint::Drawing,
                PlanePaint::Colour(colour) => PlanePaint::Colour(tone(colour)),
            },
            ..plane.clone()
        };
        Self {
            planes: self.planes.iter().map(plane).collect(),
            ..self.clone()
        }
    }

    /// The planes, in no order.
    #[must_use]
    pub fn planes(&self) -> &[Plane] {
        &self.planes
    }

    /// The shades the planes' shadings name.
    #[must_use]
    pub fn shades(&self) -> &[Shades] {
        &self.shades
    }

    /// Whether any plane shows the drawing.
    #[must_use]
    pub fn shows_drawing(&self) -> bool {
        self.planes.iter().any(|p| p.paint == PlanePaint::Drawing)
    }

    /// Whether every plane that shows the drawing shows it where it lies.
    #[must_use]
    pub fn is_flat(&self) -> bool {
        self.planes
            .iter()
            .filter(|p| p.paint == PlanePaint::Drawing)
            .all(|p| p.sight.is_flat())
    }

    /// The box the planes cover on the page; `None` for none.
    #[must_use]
    pub const fn bounds(&self) -> Option<Rect> {
        self.bounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(sight: &Sight, x: f64, y: f64) -> (Point, f64) {
        let m = sight.source();
        let row = |r: usize| m[r][0] * x + m[r][1] * y + m[r][2];
        let near = sight.near();
        (
            Point::new(row(0) / row(2), row(1) / row(2)),
            near[0] * x + near[1] * y + near[2],
        )
    }

    fn close(a: Point, b: Point) -> bool {
        (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9
    }

    #[test]
    fn a_plane_shows_the_points_that_stand_over_it() {
        // A sheet turned about its left edge: its right half as wide on the page as deep.
        let corner = |x: f64, y: f64| Corner {
            page: Point::new(x / 2.0, y),
            distance: 1.0,
            near: -x,
            source: Point::new(x, y),
        };
        let sight = Sight::through([corner(0.0, 0.0), corner(10.0, 0.0), corner(0.0, 10.0)])
            .expect("a plane");
        let (over, near) = at(&sight, 4.0, 3.0);
        assert!(close(over, Point::new(8.0, 3.0)), "{over:?}");
        assert!((near + 8.0).abs() < 1e-9);
    }

    #[test]
    fn a_lens_draws_the_far_half_of_a_plane_smaller() {
        // The eye 10 px in front of the page, a floor running away from it: what lies 10 px
        // behind the page is drawn at half its size about the point straight ahead.
        let seen = |x: f64, z: f64| {
            let distance = 10.0 + z;
            Corner {
                page: Point::new(x * 10.0 / distance, 5.0 * 10.0 / distance),
                distance,
                near: 1.0 / distance,
                source: Point::new(x, z),
            }
        };
        let sight =
            Sight::through([seen(0.0, 0.0), seen(4.0, 0.0), seen(0.0, 10.0)]).expect("a plane");
        for (x, z) in [(1.0, 5.0), (3.0, 30.0), (0.5, 0.0)] {
            let c = seen(x, z);
            let (over, near) = at(&sight, c.page.x, c.page.y);
            assert!(close(over, c.source), "{over:?}");
            assert!((near - c.near).abs() < 1e-9);
        }
    }

    #[test]
    fn a_plane_seen_edge_on_has_no_sight() {
        let corner = |x: f64, y: f64| Corner {
            page: Point::new(x, 2.0 * x),
            distance: 1.0,
            near: 0.0,
            source: Point::new(x, y),
        };
        assert_eq!(
            Sight::through([corner(0.0, 0.0), corner(1.0, 0.0), corner(2.0, 5.0)]),
            None
        );
    }

    #[test]
    fn a_solid_refuses_what_a_backend_would_have_to_guess() {
        let corners = [(0.0, 0.0), (4.0, 0.0), (4.0, 3.0), (0.0, 3.0)];
        let plane = Plane {
            outline: PlaneOutline::Quad(corners.map(|(x, y)| Point::new(x, y))),
            sight: Sight::flat(0.0),
            paint: PlanePaint::Drawing,
            shading: Some(Shading {
                from: Point::default(),
                to: Point::default(),
                shades: 0,
            }),
            beneath: false,
        };
        let light = Shades::even(Shade::CLEAR);
        let solid = Solid::new(vec![plane.clone()], vec![light]).expect("a solid");
        assert_eq!(solid.bounds(), Some(Rect::new(0.0, 0.0, 4.0, 3.0)));
        assert!(solid.is_flat() && solid.shows_drawing());
        assert_eq!(
            Solid::new(vec![plane.clone()], Vec::new()),
            Err(DrawError::CountMismatch {
                what: "the shades of a solid",
                expected: 1,
                found: 0
            })
        );
        let lost = Plane {
            outline: PlaneOutline::Polygons(vec![vec![Point::new(f64::NAN, 0.0)]]),
            shading: None,
            ..plane
        };
        assert!(Solid::new(vec![lost], Vec::new()).is_err());
    }

    #[test]
    fn shades_are_kept_in_order() {
        let dark = Shade {
            gain: [0.5; 3],
            ..Shade::CLEAR
        };
        assert!(Shades::new(vec![(0.0, dark), (1.0, Shade::CLEAR)]).is_ok());
        assert_eq!(
            Shades::new(vec![(0.6, dark), (0.5, Shade::CLEAR)]),
            Err(DrawError::StopsOutOfOrder { index: 1 })
        );
        assert!(Shades::new(Vec::new()).is_err());
        let half = dark.toward(Shade::CLEAR, 0.5);
        assert_eq!(half.gain, [0.75; 3]);
    }

    #[test]
    fn a_shade_lights_each_channel_and_thins_the_colour() {
        let shade = Shade {
            gain: [0.5, 1.0, 2.0],
            added: [10.0, -300.0, 0.0],
            alpha: 0.5,
        };
        let lit = shade.apply(ResolvedColor::opaque(Rgb::new(100, 200, 200)));
        assert_eq!(lit, ResolvedColor::new(Rgb::new(60, 0, 255), 0.5));
        assert!(shade.is_translucent() && !Shade::CLEAR.is_translucent());
    }

    #[test]
    fn a_clear_colour_takes_as_much_light_on_top_as_an_opaque_one() {
        let shade = Shade {
            gain: [0.5; 3],
            added: [20.0; 3],
            alpha: 1.0,
        };
        // Over black a quarter of the paint shows, and all of the light.
        let quarter = shade.apply(ResolvedColor::new(Rgb::new(100, 100, 100), 0.25));
        assert_eq!(quarter, ResolvedColor::new(Rgb::new(130, 130, 130), 0.25));
        assert_eq!(shade.over(0.0), shade);
        assert_eq!(shade.over(1.0), shade);
    }
}
