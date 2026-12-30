//! The contour of a solid (`a:sp3d @contourW`): tubes along its edges.
//!
//! PowerPoint 16.114 draws an edge as a tube with six sides, as wide from corner to corner as the
//! contour, its middle on the edge: along the outline of the front and along that of the back, and
//! through the depth where the outline turns by 15 degrees or more and where a curve turns away
//! from the viewer. A ball stands at each corner, the section of the tube turned about the depth
//! in eight steps. The inner side of a bevel has none. The tubes are of one colour, opaque and
//! unlit, and the solid hides what of them lies behind it
//! (`testing/powerpoint-probes/three-d-kinds`, `contours` and `edges`).

use std::array::from_fn;

use typecore_color::{ResolvedColor, Rgb};

use super::bevel::opaque;
use super::body::normals;
use super::light::Vec3;
use super::planes::Planes;
use super::spec::ThreeD;
use crate::polygons::Polygon;

/// The sides of a tube, and the steps in which its section goes round a corner.
const SIDES: usize = 6;
const STEPS: usize = 8;

/// The least the outline turns by at an edge through the depth, in degrees: PowerPoint 16.114 drew
/// one where it turned by 15 and none where it turned by 10.
const TURN: f64 = 12.5;

/// The farthest the outline may stray from a curve it is cut from, in px, for a bend one px around
/// to turn by less than [`TURN`] from one line to the next.
pub(super) const TOLERANCE: f64 = 0.005;

/// How high over the middle of a tube its corners stand beside the topmost, as a share of its
/// radius: the sine of 60 degrees.
const SIXTIETH: f64 = 0.866_025_403_784_438_6;

/// The most sides of a tube that face the viewer, and the most facets of a ball: of two that lie
/// across it from each other one does.
const SEEN_OF_TUBE: u64 = SIDES as u64 / 2;
const SEEN_OF_BALL: u64 = STEPS as u64 + 1;

/// The contour of a solid.
#[derive(Clone, Copy)]
pub(super) struct Contour {
    colour: ResolvedColor,
    /// Half its width.
    pub radius: f64,
}

impl Contour {
    /// The contour of `three_d`, black where it states no colour; `None` for a solid without one.
    pub(super) fn of(three_d: &ThreeD) -> Option<Self> {
        let shape = &three_d.shape;
        let black = ResolvedColor::opaque(Rgb::new(0, 0, 0));
        (shape.contour_width > 0.0).then(|| Self {
            colour: shape.contour_color.map_or(black, opaque),
            radius: shape.contour_width / 2.0,
        })
    }

    /// The most planes the contour of a solid raised over `outlines` takes, which has a back of
    /// its own where it is `deep`.
    pub(super) fn planes(outlines: &[Polygon], deep: bool) -> u64 {
        let (mut edges, mut corners) = (0, 0);
        for outline in outlines {
            let outward = normals(outline, 1.0);
            let turning = (0..outline.len()).filter(|&i| turns(before(&outward, i), outward[i]));
            corners += turning.count() as u64;
            edges += outline.len() as u64;
        }
        let ends = if deep { 2 } else { 1 };
        // Any edge may be the one where a curve turns away.
        let tubes = edges * if deep { ends + 1 } else { ends };
        tubes * SEEN_OF_TUBE + corners * ends * SEEN_OF_BALL
    }

    /// Lays the contour of a solid raised over `outlines` among its `planes`, the outline of its
    /// front at the depth `near` and that of its back at `far`.
    pub(super) fn lay(
        self,
        planes: &mut Planes<'_>,
        outlines: &[Polygon],
        (near, far): (f64, f64),
    ) {
        let ends: &[f64] = if far < near { &[near, far] } else { &[near] };
        for outline in outlines {
            let outward = normals(outline, 1.0);
            let corner = |i: usize| turns(before(&outward, i), outward[i]);
            // A tube ends square to its edge at a corner, and where a curve goes on halfway to the
            // next one.
            let end = |i: usize, along: usize| {
                if corner(i) {
                    outward[along]
                } else {
                    halfway(before(&outward, i), outward[i])
                }
            };
            for (i, &at) in outline.iter().enumerate() {
                let next = (i + 1) % outline.len();
                for &z in ends {
                    let sections = [
                        self.section(at, end(i, i), z),
                        self.section(outline[next], end(next, i), z),
                    ];
                    let middle = [at.0, at.1, z];
                    self.tube(planes, &sections, middle);
                    if corner(i) {
                        self.ball(planes, middle);
                    }
                }
                let through =
                    far < near && (corner(i) || planes.turns_away(outline, i, (near, far)));
                if through {
                    let sections = [near, far].map(|z| self.upright(at, z));
                    self.tube(planes, &sections, [at.0, at.1, near]);
                }
            }
        }
    }

    /// The section of a tube along the outline, at the point `at` of it and the depth `z`: two of
    /// its corners lie on the face, the way `outward` and the way back.
    fn section(self, at: (f64, f64), outward: (f64, f64), z: f64) -> [Vec3; SIDES] {
        ROUND.map(|(across, up)| {
            let (across, up) = (across * self.radius, up * self.radius);
            [outward.0 * across + at.0, outward.1 * across + at.1, z + up]
        })
    }

    /// The section of a tube through the depth, at the point `at` of the outline and the depth
    /// `z`: two of its corners lie above and below the edge.
    fn upright(self, at: (f64, f64), z: f64) -> [Vec3; SIDES] {
        ROUND.map(|(down, across)| [across * self.radius + at.0, down * self.radius + at.1, z])
    }

    /// The tube between two of its `sections` along an edge through `middle`.
    fn tube(self, planes: &mut Planes<'_>, [from, to]: &[[Vec3; SIDES]; 2], middle: Vec3) {
        for side in 0..SIDES {
            let next = (side + 1) % SIDES;
            let corners = [from[side], to[side], to[next], from[next]];
            planes.facet(&corners, middle, self.colour);
        }
    }

    /// The ball at the corner `middle`.
    fn ball(self, planes: &mut Planes<'_>, middle: Vec3) {
        let ring = |radius: f64, up: f64| -> [Vec3; STEPS] {
            from_fn(|step| {
                let angle = (step as f64 * 360.0 / STEPS as f64).to_radians();
                [
                    libm::cos(angle) * radius + middle[0],
                    libm::sin(angle) * radius + middle[1],
                    middle[2] + up,
                ]
            })
        };
        let widest = ring(self.radius, 0.0);
        for up in [SIXTIETH, -SIXTIETH] {
            let end = ring(self.radius / 2.0, up * self.radius);
            planes.facet(&end, middle, self.colour);
            for step in 0..STEPS {
                let next = (step + 1) % STEPS;
                let corners = [widest[step], widest[next], end[next], end[step]];
                planes.facet(&corners, middle, self.colour);
            }
        }
    }
}

/// The corners of a tube's section about its middle: how far each stands along two directions
/// square to the tube, in its radius.
const ROUND: [(f64, f64); SIDES] = [
    (1.0, 0.0),
    (0.5, SIXTIETH),
    (-0.5, SIXTIETH),
    (-1.0, 0.0),
    (-0.5, -SIXTIETH),
    (0.5, -SIXTIETH),
];

/// What the edge of an outline before the one `i` faces, `outward` telling it of each.
pub(super) fn before(outward: &[(f64, f64)], i: usize) -> (f64, f64) {
    outward[(i + outward.len() - 1) % outward.len()]
}

/// Whether an outline turns far enough between two edges that face `a` and `b` for an edge through
/// the depth.
fn turns(a: (f64, f64), b: (f64, f64)) -> bool {
    a.0 * b.0 + a.1 * b.1 < libm::cos(TURN.to_radians())
}

/// From the point between two edges that face `a` and `b` to the one between the same two moved
/// out by one.
fn halfway(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let along = 1.0 + a.0 * b.0 + a.1 * b.1;
    ((a.0 + b.0) / along, (a.1 + b.1) / along)
}
