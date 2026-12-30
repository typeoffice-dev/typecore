//! A bevel's surface: how wide it is drawn, the corners of its profile and which way it leans at each
//! place across it, and the light on it there.

use std::collections::BTreeMap;

use typecore_draw::{DrawError, Shade, Shades};
use typecore_model::schema::a::BevelPresetType;

use super::light::{Lighting, Vec3};
use super::spec::BevelSpec;
use super::table::{BEVEL_SAMPLES, bevel_heights, bevel_slopes};

/// How far the planes of a bevel may stray from its profile, in px.
const PROFILE_TOLERANCE: f64 = 0.1;

/// A place on the profile of a bevel, in px: how far in from the outline it lies, and how high.
pub(crate) type Place = (f64, f64);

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

    /// The corners of its profile from the outline inward, as many as its planes need to follow
    /// it, each as far below its highest place as its height says: `0` at that place and less
    /// elsewhere.
    pub(crate) fn profile(&self) -> Vec<Place> {
        let width = self.width();
        let mut out: Vec<Place> = Vec::new();
        for (at, height) in bevel_heights(&self.bevel.preset) {
            let next = (at * self.bevel.width, height * self.bevel.height);
            match out.last() {
                Some(&last) if next.0 > width => {
                    let share = (width - last.0) / (next.0 - last.0);
                    out.push((width, (next.1 - last.1).mul_add(share, last.1)));
                    break;
                }
                _ => out.push(next),
            }
        }
        thinned(&out)
    }

    /// The light on a part of the bevel facing `normal`.
    fn lit(&self, normal: Vec3) -> Shade {
        if self.back {
            self.lighting.shade_back(normal, self.view)
        } else {
            self.lighting.shade_seen(normal, self.view)
        }
    }

    /// The light across the bevel along edges facing `outward`: the shade at each sampled place,
    /// `0` at the edge and `1` at the bevel's inner side, in order.
    pub(crate) fn across(&self, outward: (f64, f64)) -> Vec<(f64, Shade)> {
        let slopes = bevel_slopes(&self.bevel.preset);
        let rise = self.bevel.height / self.bevel.width;
        // A quarter circle stands upright at the edge: PowerPoint's domed 3
        // in disc darkened over its last 2 percent of radius to the colour of
        // a side facing the same way, (70, 95, 161) of #4472C4 at its
        // lower-left edge under threePt, where the first sample's colour
        // padded to the edge drew (101, 133, 190).
        let upright = matches!(self.bevel.preset, BevelPresetType::Circle);
        let edge = upright.then(|| (0.0, self.lit([outward.0, outward.1, 0.0])));
        let leaning = |at: f64, slope: f64| {
            let s = slope * rise;
            let lean = 1.0 / libm::hypot(s, 1.0);
            let normal = [outward.0 * s * lean, outward.1 * s * lean, lean];
            (at, self.lit(normal))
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

/// `profile` without the corners that stand nearer than [`PROFILE_TOLERANCE`] to a straight line
/// between those kept.
fn thinned(profile: &[Place]) -> Vec<Place> {
    let Some(last) = profile.len().checked_sub(1) else {
        return Vec::new();
    };
    let mut kept = vec![false; profile.len()];
    (kept[0], kept[last]) = (true, true);
    let mut parts = vec![(0, last)];
    while let Some((from, to)) = parts.pop() {
        let far = (from + 1..to)
            .map(|k| (k, away(profile[k], profile[from], profile[to])))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, by)| *by > PROFILE_TOLERANCE);
        if let Some((k, _)) = far {
            kept[k] = true;
            parts.extend([(from, k), (k, to)]);
        }
    }
    let corners = profile.iter().zip(kept);
    corners
        .filter(|(_, kept)| *kept)
        .map(|(at, _)| *at)
        .collect()
}

/// How far `at` stands from the straight line between `from` and `to`.
fn away(at: Place, from: Place, to: Place) -> f64 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let (x, y) = (at.0 - from.0, at.1 - from.1);
    let length = libm::hypot(dx, dy);
    if length <= f64::EPSILON {
        return libm::hypot(x, y);
    }
    (x * dy - y * dx).abs() / length
}

/// The light across one bevel, made once for each direction its edges face, so a curve's many
/// short edges light alike.
pub(crate) struct Slants<'a> {
    relief: &'a Relief<'a>,
    /// Its shades for each direction, by their place among the solid's.
    made: BTreeMap<i32, usize>,
    /// Those of its upright walls, by the direction they face.
    walls: BTreeMap<i32, usize>,
}

impl<'a> Slants<'a> {
    pub(crate) const fn new(relief: &'a Relief<'a>) -> Self {
        Self {
            relief,
            made: BTreeMap::new(),
            walls: BTreeMap::new(),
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
        let place = shades.len();
        shades.push(Shades::new(self.relief.across(direction(key)))?);
        self.made.insert(key, place);
        Ok(place)
    }

    /// The light on the upright walls facing `toward`, by its place among `shades`.
    pub(crate) fn wall(&mut self, toward: (f64, f64), shades: &mut Vec<Shades>) -> usize {
        let key = facing_degrees(toward);
        *self.walls.entry(key).or_insert_with(|| {
            let (x, y) = direction(key);
            shades.push(Shades::even(self.relief.lit([x, y, 0.0])));
            shades.len() - 1
        })
    }
}

/// The whole degree `outward` points along.
pub(super) fn facing_degrees(outward: (f64, f64)) -> i32 {
    #[allow(clippy::cast_possible_truncation)]
    {
        libm::atan2(outward.1, outward.0).to_degrees().round() as i32
    }
}

/// The direction `degrees` points along.
fn direction(degrees: i32) -> (f64, f64) {
    let angle = f64::from(degrees).to_radians();
    (libm::cos(angle), libm::sin(angle))
}

/// The preset's slope `f` of its width from the edge, between the samples
/// next to it.
fn slope_at(slopes: &[f64; BEVEL_SAMPLES], f: f64) -> f64 {
    let at = (f * BEVEL_SAMPLES as f64 - 0.5).clamp(0.0, (BEVEL_SAMPLES - 1) as f64);
    let below = at.floor() as usize;
    let above = (below + 1).min(BEVEL_SAMPLES - 1);
    slopes[below] + (slopes[above] - slopes[below]) * (at - below as f64)
}
