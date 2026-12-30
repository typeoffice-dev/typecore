//! The colours across a bevel's width: the lit colour of its surface at
//! each distance from the edge.

use std::collections::BTreeMap;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{DrawError, GradientStop, Shade as Lit, Stops};

use super::bevel::{BevelLight, opaque};
use super::relief::facing_degrees;

/// The colours across one bevel, made once for each direction its edges
/// face, so a curve's many short edges light alike.
pub(crate) struct Shades<'a> {
    light: &'a BevelLight<'a>,
    /// What the surface is painted with from the edge inward: each colour
    /// with the share of the width it ends at, the last at 1.
    paints: Vec<(f64, ResolvedColor)>,
    made: BTreeMap<i32, Stops>,
}

impl<'a> Shades<'a> {
    /// The colours of `light`'s bevel, drawn `width` wide: the line, then the fill.
    pub(crate) fn new(light: &'a BevelLight<'a>, width: f64) -> Self {
        let line = light
            .line
            .map(|line| ((line.width / width).min(1.0), line.colour));
        let mut paints: Vec<_> = line.into_iter().collect();
        if paints.last().is_none_or(|(end, _)| *end < 1.0) {
            paints.push((1.0, opaque(light.colour)));
        }
        Self {
            light,
            paints,
            made: BTreeMap::new(),
        }
    }

    /// The colours across the strips along edges facing `outward`.
    pub(crate) fn of(&mut self, outward: (f64, f64)) -> Result<Stops, DrawError> {
        let key = facing_degrees(outward);
        if let Some(made) = self.made.get(&key) {
            return Ok(made.clone());
        }
        let angle = f64::from(key).to_radians();
        let across = self
            .light
            .relief
            .across((libm::cos(angle), libm::sin(angle)));
        let made = self.lit(&across)?;
        self.made.insert(key, made.clone());
        Ok(made)
    }

    /// The stops of the paints lit by the shades `across` the bevel, each paint's between its ends.
    fn lit(&self, across: &[(f64, Lit)]) -> Result<Stops, DrawError> {
        if let [(_, only)] = self.paints.as_slice() {
            return lit_stops(across, *only);
        }
        let mut out = Vec::new();
        let mut from = 0.0;
        for (end, colour) in &self.paints {
            let stops = lit_stops(across, *colour)?;
            let at = |offset: f64| GradientStop {
                offset,
                color: colour_at(&stops, offset),
            };
            out.push(at(from));
            let within = |stop: &&GradientStop| stop.offset > from && stop.offset < *end;
            out.extend(stops.as_slice().iter().filter(within).cloned());
            out.push(at(*end));
            from = *end;
        }
        Stops::new(out)
    }
}

/// The stops of `colour` lit by the shades `across` a bevel, at the
/// material's opacity at each.
fn lit_stops(across: &[(f64, Lit)], colour: ResolvedColor) -> Result<Stops, DrawError> {
    let stops = across
        .iter()
        .map(|(offset, shade)| GradientStop {
            offset: *offset,
            color: shade.apply(colour),
        })
        .collect();
    Stops::new(stops)
}

/// The colour of `stops` at `offset`, between its neighbouring stops.
pub(super) fn colour_at(stops: &Stops, offset: f64) -> ResolvedColor {
    let all = stops.as_slice();
    let first = &all[0];
    if offset <= first.offset {
        return first.color;
    }
    for pair in all.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if offset <= b.offset {
            let t = if b.offset - a.offset <= f64::EPSILON {
                1.0
            } else {
                (offset - a.offset) / (b.offset - a.offset)
            };
            let mix = |x: u8, y: u8| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                {
                    (f64::from(x) + (f64::from(y) - f64::from(x)) * t)
                        .round()
                        .clamp(0.0, 255.0) as u8
                }
            };
            return ResolvedColor::new(
                Rgb::new(
                    mix(a.color.rgb.r, b.color.rgb.r),
                    mix(a.color.rgb.g, b.color.rgb.g),
                    mix(a.color.rgb.b, b.color.rgb.b),
                ),
                a.color.alpha + (b.color.alpha - a.color.alpha) * t,
            );
        }
    }
    all[all.len() - 1].color
}
