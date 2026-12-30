//! A bevel's surface: how wide it is drawn, how far it has risen and which way it leans at each
//! place across it, and the light on it there.

use std::collections::BTreeMap;

use typecore_draw::{DrawError, Shade, Shades};
use typecore_model::schema::a::BevelPresetType;

use super::light::{Lighting, Vec3};
use super::spec::BevelSpec;
use super::table::{BEVEL_SAMPLES, bevel_slopes};

/// A bevel and what lights it.
pub(crate) struct Relief<'a> {
    /// The bevel's preset and size.
    pub bevel: &'a BevelSpec,
    /// The rig and material.
    pub lighting: &'a Lighting,
    /// The widest the bevel may be: half the solid's shorter side.
    pub max_width: f64,
    /// Whether this is the bottom bevel seen from behind, lit by the
    /// rig's back lights with its normals mirrored through the face.
    pub back: bool,
    /// The direction toward the eye at the face's centre, in the shape's
    /// space (mirrored with the normals for a back bevel).
    pub view: Vec3,
}

impl Relief<'_> {
    /// How wide the bevel is drawn.
    pub(crate) fn width(&self) -> f64 {
        self.bevel.width.min(self.max_width)
    }

    /// The share of the bevel's own width that is drawn. A bevel wider than
    /// the solid has room for keeps its slope and ends at the ridge where it
    /// meets the one opposite (PowerPoint 16.114, a circle of 60 pt by 15 pt
    /// on a rectangle 80 pt high).
    pub(crate) fn share(&self) -> f64 {
        (self.width() / self.bevel.width).clamp(0.0, 1.0)
    }

    /// The share of its height the surface has risen at `f` of the drawn width from the edge.
    pub(crate) fn rise(&self, f: f64) -> f64 {
        rise_at(bevel_slopes(&self.bevel.preset), f * self.share())
    }

    /// The light across the bevel along edges facing `outward`: the shade at each sampled place,
    /// `0` at the edge and `1` at the bevel's inner side, in order.
    pub(crate) fn across(&self, outward: (f64, f64)) -> Vec<(f64, Shade)> {
        let slopes = bevel_slopes(&self.bevel.preset);
        let rise = self.bevel.height / self.bevel.width;
        let lit = |normal: Vec3| {
            if self.back {
                self.lighting.shade_back(normal, self.view)
            } else {
                self.lighting.shade_seen(normal, self.view)
            }
        };
        // A quarter circle stands upright at the edge: PowerPoint's domed 3
        // in disc darkened over its last 2 percent of radius to the colour of
        // a side facing the same way, (70, 95, 161) of #4472C4 at its
        // lower-left edge under threePt, where the first sample's colour
        // padded to the edge drew (101, 133, 190).
        let upright = matches!(self.bevel.preset, BevelPresetType::Circle);
        let edge = upright.then(|| (0.0, lit([outward.0, outward.1, 0.0])));
        let leaning = |at: f64, slope: f64| {
            let s = slope * rise;
            let lean = 1.0 / libm::hypot(s, 1.0);
            (at, lit([outward.0 * s * lean, outward.1 * s * lean, lean]))
        };
        let share = self.share();
        let place = |k: usize| (k as f64 + 0.5) / BEVEL_SAMPLES as f64;
        let ridge = (share < 1.0).then(|| leaning(1.0, slope_at(slopes, share)));
        edge.into_iter()
            .chain(
                slopes
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| place(*k) < share)
                    .map(|(k, slope)| leaning(place(k) / share, *slope)),
            )
            .chain(ridge)
            .collect()
    }
}

/// The light across one bevel, made once for each direction its edges face, so a curve's many
/// short edges light alike.
pub(crate) struct Slants<'a> {
    relief: &'a Relief<'a>,
    /// Its shades for each direction, by their place among the solid's.
    made: BTreeMap<i32, usize>,
}

impl<'a> Slants<'a> {
    pub(crate) const fn new(relief: &'a Relief<'a>) -> Self {
        Self {
            relief,
            made: BTreeMap::new(),
        }
    }

    /// The light across the strips along edges facing `outward`, by its place among `shades`.
    pub(crate) fn of(
        &mut self,
        outward: (f64, f64),
        shades: &mut Vec<Shades>,
    ) -> Result<usize, DrawError> {
        let key = facing_degrees(outward);
        if let Some(made) = self.made.get(&key) {
            return Ok(*made);
        }
        let angle = f64::from(key).to_radians();
        let across = self.relief.across((libm::cos(angle), libm::sin(angle)));
        let place = shades.len();
        shades.push(Shades::new(across)?);
        self.made.insert(key, place);
        Ok(place)
    }
}

/// The whole degree `outward` points along.
pub(super) fn facing_degrees(outward: (f64, f64)) -> i32 {
    #[allow(clippy::cast_possible_truncation)]
    {
        libm::atan2(outward.1, outward.0).to_degrees().round() as i32
    }
}

/// The preset's slope `f` of its width from the edge, between the samples
/// next to it.
fn slope_at(slopes: &[f64; BEVEL_SAMPLES], f: f64) -> f64 {
    let at = (f * BEVEL_SAMPLES as f64 - 0.5).clamp(0.0, (BEVEL_SAMPLES - 1) as f64);
    let below = at.floor() as usize;
    let above = (below + 1).min(BEVEL_SAMPLES - 1);
    slopes[below] + (slopes[above] - slopes[below]) * (at - below as f64)
}

/// The share of the bevel's height its profile has risen `f` of its width
/// from the edge, from the preset's slopes; a straight rise where the
/// slopes do not rise overall.
fn rise_at(slopes: &[f64; BEVEL_SAMPLES], f: f64) -> f64 {
    let total: f64 = slopes.iter().sum();
    if total <= 0.1 * BEVEL_SAMPLES as f64 {
        return f;
    }
    let at = f.clamp(0.0, 1.0) * BEVEL_SAMPLES as f64;
    let whole = (at.floor() as usize).min(BEVEL_SAMPLES);
    let mut sum: f64 = slopes[..whole].iter().sum();
    if whole < BEVEL_SAMPLES {
        sum += slopes[whole] * (at - whole as f64);
    }
    sum / total
}
