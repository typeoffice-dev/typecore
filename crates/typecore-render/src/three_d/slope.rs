//! The colours across a bevel's width: the lit colour of its surface at
//! each distance from the edge, and the height it has risen there.

use std::collections::BTreeMap;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{DrawError, GradientStop, Stops};
use typecore_model::schema::a::BevelPresetType;

use super::bevel::{BevelLight, opaque};
use super::light::Vec3;
use super::table::{BEVEL_SAMPLES, bevel_slopes};

/// The colours across one bevel, made once for each direction its edges
/// face, so a curve's many short edges light alike.
pub(crate) struct Shades<'a> {
    light: &'a BevelLight<'a>,
    rise: f64,
    /// What the surface is painted with from the edge inward: each colour
    /// with the share of the width it ends at, the last at 1.
    paints: Vec<(f64, ResolvedColor)>,
    made: BTreeMap<i32, Shade>,
}

/// The colours across the strips along the edges facing one way: the stops
/// of each paint, with the share of the width it ends at.
#[derive(Clone)]
pub(crate) struct Shade(Vec<(f64, Stops)>);

/// A part of a strip across its width.
pub(crate) struct Span {
    pub from: f64,
    pub to: f64,
    /// Whether nothing shows through it.
    pub opaque: bool,
}

impl<'a> Shades<'a> {
    /// The colours of `light`'s bevel, drawn `width` wide: the line where
    /// it lies past the fill, the line over the fill, then the fill.
    pub(crate) fn new(light: &'a BevelLight<'a>, width: f64) -> Self {
        let fill = opaque(light.colour);
        let mut paints: Vec<(f64, ResolvedColor)> = Vec::new();
        if let Some(line) = light.line {
            for (end, colour) in [(line.bare(), line.colour), (line.width, line.over(fill))] {
                let end = (end / width).clamp(0.0, 1.0);
                let from = paints.last().map_or(0.0, |(end, _)| *end);
                match paints.last_mut() {
                    Some(last) if last.1 == colour => last.0 = end.max(last.0),
                    _ if end > from => paints.push((end, colour)),
                    _ => {}
                }
            }
        }
        if paints.last().is_none_or(|(end, _)| *end < 1.0) {
            paints.push((1.0, fill));
        }
        Self {
            light,
            rise: light.bevel.height / light.bevel.width,
            paints,
            made: BTreeMap::new(),
        }
    }

    /// Where the strips are cut across their width into `count` pieces and
    /// where one paint ends.
    pub(crate) fn cuts(&self, count: usize) -> Vec<f64> {
        let mut cuts: Vec<f64> = (0..=count).map(|m| m as f64 / count as f64).collect();
        for (end, _) in &self.paints {
            if cuts.iter().all(|c| (c - end).abs() > 1e-6) {
                cuts.push(*end);
            }
        }
        cuts.sort_by(f64::total_cmp);
        cuts
    }

    /// The strips' parts that are clear and those that are opaque, in
    /// order from the edge.
    pub(crate) fn spans(&self) -> Vec<Span> {
        let mut spans: Vec<Span> = Vec::new();
        for (end, colour) in &self.paints {
            let opaque = colour.alpha >= 1.0;
            match spans.last_mut() {
                Some(last) if last.opaque == opaque => last.to = *end,
                last => {
                    let from = last.map_or(0.0, |last| last.to);
                    spans.push(Span {
                        from,
                        to: *end,
                        opaque,
                    });
                }
            }
        }
        spans
    }

    /// The colours of the strips along edges facing `outward`.
    pub(crate) fn of(&mut self, outward: (f64, f64)) -> Result<Shade, DrawError> {
        let key = libm::atan2(outward.1, outward.0).to_degrees().round() as i32;
        if let Some(made) = self.made.get(&key) {
            return Ok(made.clone());
        }
        let angle = f64::from(key).to_radians();
        let outward = (libm::cos(angle), libm::sin(angle));
        let slopes = bevel_slopes(&self.light.bevel.preset);
        let made = self
            .paints
            .iter()
            .map(|(end, colour)| {
                let stops = edge_stops(outward, slopes, self.rise, self.light, *colour)?;
                Ok((*end, stops))
            })
            .collect::<Result<_, DrawError>>()
            .map(Shade)?;
        self.made.insert(key, made.clone());
        Ok(made)
    }
}

impl Shade {
    /// The stops across the width of the paints in `span`, each paint's
    /// between its ends, so that a strip's seam next to a clear part runs on
    /// in the strip's own colour.
    pub(crate) fn across(&self, span: &Span) -> Result<Stops, DrawError> {
        if let [(_, only)] = self.0.as_slice() {
            return Ok(only.clone());
        }
        let mut out = Vec::new();
        let mut from = 0.0;
        for (end, stops) in &self.0 {
            if *end <= span.from || from >= span.to {
                from = *end;
                continue;
            }
            let at = |offset: f64| GradientStop {
                offset,
                color: colour_at(stops, offset),
            };
            out.push(at(from));
            let within = |stop: &&GradientStop| stop.offset > from && stop.offset < *end;
            out.extend(stops.as_slice().iter().filter(within).cloned());
            out.push(at(*end));
            from = *end;
        }
        Stops::new(out)
    }

    /// The colours at both sides of the piece from `from` to `to`, which
    /// lies within one paint.
    pub(crate) fn between(&self, from: f64, to: f64) -> (ResolvedColor, ResolvedColor) {
        let middle = f64::midpoint(from, to);
        let last = self.0.len() - 1;
        let stops = self
            .0
            .iter()
            .find(|(end, _)| middle < *end)
            .map_or(&self.0[last].1, |(_, stops)| stops);
        (colour_at(stops, from), colour_at(stops, to))
    }
}

/// The stops of an edge facing `outward`: the lit colour at each sampled
/// distance from the edge, `0` at the edge and `1` at the bevel's inner
/// side, at the material's opacity there.
fn edge_stops(
    outward: (f64, f64),
    slopes: &[f64; BEVEL_SAMPLES],
    rise: f64,
    light: &BevelLight<'_>,
    colour: ResolvedColor,
) -> Result<Stops, DrawError> {
    let stop = |offset: f64, normal: Vec3| {
        let shade = if light.back {
            light.lighting.shade_back(normal, light.view)
        } else {
            light.lighting.shade_seen(normal, light.view)
        };
        let lit = shade.apply(opaque(colour));
        GradientStop {
            offset,
            color: ResolvedColor::new(lit.rgb, lit.alpha * colour.alpha),
        }
    };
    // A quarter circle stands upright at the edge: PowerPoint's domed 3
    // in disc darkened over its last 2 percent of radius to the colour of
    // a side facing the same way, (70, 95, 161) of #4472C4 at its
    // lower-left edge under threePt, where the first sample's colour
    // padded to the edge drew (101, 133, 190).
    let upright = matches!(light.bevel.preset, BevelPresetType::Circle);
    let edge = upright.then(|| stop(0.0, [outward.0, outward.1, 0.0]));
    let leaning = |offset: f64, slope: f64| {
        let s = slope * rise;
        let lean = 1.0 / libm::hypot(s, 1.0);
        stop(offset, [outward.0 * s * lean, outward.1 * s * lean, lean])
    };
    let share = light.share();
    let place = |k: usize| (k as f64 + 0.5) / BEVEL_SAMPLES as f64;
    let ridge = (share < 1.0).then(|| leaning(1.0, slope_at(slopes, share)));
    let stops = edge
        .into_iter()
        .chain(
            slopes
                .iter()
                .enumerate()
                .filter(|(k, _)| place(*k) < share)
                .map(|(k, slope)| leaning(place(k) / share, *slope)),
        )
        .chain(ridge)
        .collect();
    Stops::new(stops)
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
pub(crate) fn rise_at(slopes: &[f64; BEVEL_SAMPLES], f: f64) -> f64 {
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
