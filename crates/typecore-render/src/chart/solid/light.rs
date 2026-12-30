//! How a 3D chart's faces are lit: the share of its own colour a face keeps by the way it faces the
//! light, and the white it adds toward the viewer.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::Point;
use typecore_units::float::det_powi;

use super::space::{Eye, P3, Space, unit};
use crate::spec::fill::{Mirror, Stop};
use crate::spec::{FillSpec, GradientKind, GradientSpec};

#[cfg(test)]
mod tests;

/// The share of its colour every face keeps, however it faces, and the share a light adds to a
/// face turned toward it, times the cosine between them.
const AMBIENT: f64 = 0.4;
const DIFFUSE: f64 = 0.75;
/// The share of white a face adds seen along the light's mirror image, and the power of the
/// cosine between the two it falls off by.
const SHINE: f64 = 0.22;
const SHINE_POWER: i32 = 8;
/// The box light's direction, (0.4, 0.6, 1) normalised: a unit vector of the box toward the
/// light, `z` into the depth.
const LIGHT: P3 = [
    0.324_442_842_261_334,
    0.486_664_263_392_001,
    -0.811_107_105_653_335,
];

/// How a chart's faces are lit: the share every face keeps, the share the light adds times the
/// cosine between a face and the light, the white it adds toward the viewer, the way to the
/// light, a unit vector of the box, and where the viewer stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Light {
    ambient: f64,
    diffuse: f64,
    shine: f64,
    toward: P3,
    eye: Eye,
}

impl Light {
    /// The light of the column, bar, line and area charts: ambient 0.4, and 0.75 from
    /// (0.4, 0.6, 1) toward the viewer, up and to the right. Under right-angle axes it stands
    /// still in the box. Where the axes turn with the box it stands on the side the viewer sees:
    /// a box seen from its left or from behind is lit from the left or from behind, so the
    /// front or back it shows is lit as a front and the side it shows as a right side.
    ///
    /// A face shines where the viewer stands in the light's mirror image: a front seen straight
    /// on, from below, or under right-angle axes from its left draws brighter.
    ///
    /// Measured in PowerPoint 16.114 (`testing/powerpoint-probes/chart-3d`): each flat face of
    /// the 28 column slides of `light` without a near eye drew the colour this gives, the tops
    /// one level below it, and those of `view` within 1 level.
    pub(super) fn of_box(space: &Space) -> Self {
        let toward = match space.turn() {
            None => LIGHT,
            Some((sin, cos)) => [
                LIGHT[0].copysign(sin),
                LIGHT[1],
                LIGHT[2] * 1_f64.copysign(cos),
            ],
        };
        Self {
            ambient: AMBIENT,
            diffuse: DIFFUSE,
            shine: SHINE,
            toward,
            eye: space.eye(),
        }
    }

    /// The light of a pie seen in `space`, which stands still while the disc tilts
    /// ([`PIE_VIEW_LIGHT`]).
    pub(super) fn of_pie(space: &Space) -> Self {
        Self {
            toward: space.box_direction(PIE_VIEW_LIGHT),
            ..Self::of_box(space)
        }
    }

    /// The light of a surface seen in `space` ([`SURFACE_VIEW_LIGHT`]).
    pub(super) fn of_surface(space: &Space) -> Self {
        Self {
            ambient: SURFACE_AMBIENT,
            diffuse: SURFACE_DIFFUSE,
            shine: 0.0,
            toward: space.box_direction(SURFACE_VIEW_LIGHT),
            eye: space.eye(),
        }
    }

    /// The share of its own colour a face with outward `normal` keeps.
    fn kept(&self, normal: P3) -> f64 {
        self.ambient + self.diffuse * dot(unit(normal), self.toward).max(0.0)
    }

    /// The share of white a face with outward `normal` adds at its point `at`.
    fn white(&self, normal: P3, at: P3) -> f64 {
        let n = unit(normal);
        let toward = dot(n, self.toward);
        if toward <= 0.0 {
            return 0.0;
        }
        let mirrored: P3 = std::array::from_fn(|k| 2.0 * toward * n[k] - self.toward[k]);
        self.shine * det_powi(dot(mirrored, self.eye.from(at)).max(0.0), SHINE_POWER)
    }

    /// The share of its own colour the face `corners` with outward `normal` keeps, and the share
    /// of white it adds in its middle.
    pub(super) fn shares(&self, normal: P3, corners: &[P3]) -> (f64, f64) {
        (self.kept(normal), self.white(normal, middle(corners)))
    }

    /// `color` on the face `corners` with outward `normal`, as it is lit in its middle.
    pub(super) fn lit(&self, normal: P3, corners: &[P3], color: ResolvedColor) -> ResolvedColor {
        let (kept, white) = self.shares(normal, corners);
        lit_by(color, kept, 255.0 * white)
    }

    /// What the face `corners` with outward `normal` in `color` is filled with: one colour where
    /// its corners add the same white, else that white running evenly over the page from corner
    /// to corner.
    ///
    /// Measured in PowerPoint 16.114: under `c:perspective` 100 the white over the front of a
    /// column fell from 19 to 2 levels from its top to its foot in equal steps, where the light
    /// worked out at each point falls to 6.6 half way (`light` slide 29).
    pub(super) fn fill(
        &self,
        space: &Space,
        corners: &[P3],
        normal: P3,
        color: ResolvedColor,
    ) -> FillSpec {
        let kept = self.kept(normal);
        let whites: Vec<f64> = corners
            .iter()
            .map(|c| 255.0 * self.white(normal, *c))
            .collect();
        let level = whites.first().map_or(0.0, |w| w.trunc());
        if whites.iter().all(|w| w.trunc() == level) {
            return FillSpec::Solid(lit_by(color, kept, level));
        }
        let at: Vec<Point> = corners.iter().map(|c| space.page(*c)).collect();
        match run_over(&at, &whites) {
            Some((angle, from, to)) => {
                // No light takes white away: a run that begins below none stays at none as far
                // as that. Its middle is a stop of its own, since a run of two is eased.
                let (dark, from) = if from < 0.0 {
                    (from / (from - to), 0.0)
                } else {
                    (0.0, from)
                };
                let middle = (f64::midpoint(dark, 1.0), f64::midpoint(from, to));
                let stops = (dark > 0.0)
                    .then_some((0.0, 0.0))
                    .into_iter()
                    .chain([(dark, from), middle, (1.0, to)])
                    .map(|(position, white)| Stop {
                        position,
                        color: lit_by(color, kept, white),
                    })
                    .collect();
                FillSpec::Gradient(GradientSpec {
                    stops,
                    angle,
                    scaled: true,
                    kind: GradientKind::Linear,
                    center: None,
                    start: None,
                    overlays: false,
                    tile_rect: None,
                    flip: Mirror::default(),
                    rotate_with_shape: false,
                })
            }
            None => FillSpec::Solid(self.lit(normal, corners, color)),
        }
    }
}

/// `color` with `kept` of each channel and `white` levels over it, each of the two cut to a whole
/// level: PowerPoint 16.114 drew the fronts of `light` seen straight on 1.008 of their colour and
/// 10 levels brighter, D30A6E of C80064. A channel past white stays white.
fn lit_by(color: ResolvedColor, kept: f64, white: f64) -> ResolvedColor {
    let channel =
        |v: u8| ((f64::from(v) * kept).trunc() + white.max(0.0).trunc()).clamp(0.0, 255.0) as u8;
    ResolvedColor {
        rgb: Rgb::new(
            channel(color.rgb.r),
            channel(color.rgb.g),
            channel(color.rgb.b),
        ),
        alpha: color.alpha,
    }
}

/// The point in the middle of `corners`.
fn middle(corners: &[P3]) -> P3 {
    let n = corners.len().max(1) as f64;
    std::array::from_fn(|k| corners.iter().map(|c| c[k]).sum::<f64>() / n)
}

/// The even run over the page nearest `values` at the points `at`: its direction in the unit
/// square of the points' box, degrees clockwise, and what it holds at the box's first and last
/// corner that way. `None` where the points span no area.
fn run_over(at: &[Point], values: &[f64]) -> Option<(f64, f64, f64)> {
    let n = at.len() as f64;
    let mean = |of: &dyn Fn(usize) -> f64| (0..at.len()).map(of).sum::<f64>() / n;
    let (mx, my, mv) = (mean(&|i| at[i].x), mean(&|i| at[i].y), mean(&|i| values[i]));
    let (xx, xy, yy) = (
        mean(&|i| (at[i].x - mx) * (at[i].x - mx)),
        mean(&|i| (at[i].x - mx) * (at[i].y - my)),
        mean(&|i| (at[i].y - my) * (at[i].y - my)),
    );
    let (xv, yv) = (
        mean(&|i| (at[i].x - mx) * (values[i] - mv)),
        mean(&|i| (at[i].y - my) * (values[i] - mv)),
    );
    let area = xx * yy - xy * xy;
    if area <= 1e-9 * (xx * yy).max(f64::MIN_POSITIVE) {
        return None;
    }
    let (gx, gy) = ((xv * yy - yv * xy) / area, (yv * xx - xv * xy) / area);
    let bounds = |of: &dyn Fn(&Point) -> f64| {
        at.iter()
            .map(of)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(v), hi.max(v))
            })
    };
    let ((x0, x1), (y0, y1)) = (bounds(&|p| p.x), bounds(&|p| p.y));
    let (across, down) = (gx * (x1 - x0), gy * (y1 - y0));
    let centre = mv + gx * (f64::midpoint(x0, x1) - mx) + gy * (f64::midpoint(y0, y1) - my);
    let half = f64::midpoint(across.abs(), down.abs());
    Some((
        libm::atan2(down, across).to_degrees().rem_euclid(360.0),
        centre - half,
        centre + half,
    ))
}

fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A pie's light, fixed to the view: (-1, 1, 1) normalised, left, up and toward the viewer. The
/// top of a disc under rotX 30 drew DD3E3E of E04040 and the rim was darkest at the right and
/// lightest at the left (`kinds` slide 4).
///
/// PowerPoint lights a chart in one of three modes: the box light turned with the view
/// ([`Light::of_box`]), the light of a pie, or the light of a surface ([`SURFACE_VIEW_LIGHT`]).
const PIE_VIEW_LIGHT: P3 = [
    -0.577_350_269_189_626,
    0.577_350_269_189_626,
    0.577_350_269_189_626,
];

/// What of the ambient and the diffuse share a surface takes: of the 18 facets of `kinds` slide
/// 11 (a top view) [`SURFACE_VIEW_LIGHT`] matched each facet within 0.012 of its share of its
/// band's colour and the box light did not.
///
/// The shares came out 0.88 of 0.4 and 0.75 (a free fit gave 0.354 and 0.653): PowerPoint's
/// surface material takes that much of each band's colour. The factor is the measurement.
const SURFACE_MATERIAL: f64 = 0.88;
const SURFACE_AMBIENT: f64 = AMBIENT * SURFACE_MATERIAL;
const SURFACE_DIFFUSE: f64 = DIFFUSE * SURFACE_MATERIAL;
/// A surface's light, fixed to the view: (1, 1, 1) normalised, right, up and toward the viewer.
const SURFACE_VIEW_LIGHT: P3 = [
    0.577_350_269_189_626,
    0.577_350_269_189_626,
    0.577_350_269_189_626,
];
