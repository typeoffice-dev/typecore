//! A gradient's stops as PowerPoint runs them: sorted by position, and the
//! two-stops-at-the-ends case eased along half a cosine in linear light.

use std::f64::consts::PI;

use typecore_color::{ResolvedColor, Rgb, srgb_decode, srgb_encode};
use typecore_draw::{DrawError, GradientStop, Stops};

use crate::spec::GradientSpec;
use crate::spec::fill::Stop;

/// How many straight pieces draw the eased two-stop profile. Thirty-two keep
/// every channel within one level of the curve.
const EASED_STEPS: u8 = 32;

/// `fill`'s stops sorted by position (PowerPoint's stop list is not always
/// sorted: a down arrow's gradient listed 23000, then 65000, then 0).
fn sorted(fill: &GradientSpec) -> Vec<Stop> {
    let mut sorted = fill.stops.clone();
    sorted.sort_by(|a, b| a.position.total_cmp(&b.position));
    sorted
}

/// The stops a display list gradient draws `fill` with; `None` for a
/// gradient with no stops, which paints nothing.
pub fn gradient_stops(fill: &GradientSpec) -> Result<Option<Stops>, DrawError> {
    let sorted = sorted(fill);
    if sorted.is_empty() {
        return Ok(None);
    }
    let stop = |position: f64, color: ResolvedColor| GradientStop {
        offset: position.clamp(0.0, 1.0),
        color: ResolvedColor {
            alpha: color.alpha.clamp(0.0, 1.0),
            ..color
        },
    };
    let stops = match sorted[..] {
        [first, last] if first.position == 0.0 && last.position == 1.0 => {
            let end = |s: Stop| stop(s.position, s.color).color;
            return ease(&end(first), &end(last)).map(Some);
        }
        _ => sorted.iter().map(|s| stop(s.position, s.color)).collect(),
    };
    Stops::new(stops).map(Some)
}

/// `stops` that [`gradient_stops`] eased between two ends, eased between what
/// `tone` makes of those ends; `None` for stops it did not ease.
pub fn eased_between(
    stops: &Stops,
    tone: impl Fn(ResolvedColor) -> ResolvedColor,
) -> Result<Option<Stops>, DrawError> {
    let given = stops.as_slice();
    let (Some(first), Some(last)) = (given.first(), given.last()) else {
        return Ok(None);
    };
    if *stops != ease(&first.color, &last.color)? {
        return Ok(None);
    }
    ease(&tone(first.color), &tone(last.color)).map(Some)
}

/// The stops drawing the profile of [`eased`] from one end to the other.
fn ease(from: &ResolvedColor, to: &ResolvedColor) -> Result<Stops, DrawError> {
    Stops::new(
        (0..=EASED_STEPS)
            .map(|step| {
                let t = f64::from(step) / f64::from(EASED_STEPS);
                GradientStop {
                    offset: t,
                    color: eased(from, to, t),
                }
            })
            .collect(),
    )
}

/// The colour `along` the way along a gradient whose only two stops sit at
/// its two ends.
///
/// Measured in PowerPoint (the pixels of the PDF it saves): such a gradient
/// does not run straight from one colour to the other. It runs along half a
/// cosine, `(1 - cos(pi t)) / 2`, in linear light: black to white draws 42,
/// 84, 124, 157 and 186 at a tenth, a fifth, three tenths, two fifths and a
/// half. The same two colours at 20% and 80%, or any three stops, run
/// straight in sRGB, so this profile belongs to the two-ends case alone.
pub fn eased(from: &ResolvedColor, to: &ResolvedColor, along: f64) -> ResolvedColor {
    let share = (1.0 - libm::cos(PI * along)) / 2.0;
    let mix = |start: u8, end: u8| {
        let start = srgb_decode(f64::from(start) / 255.0);
        let end = srgb_decode(f64::from(end) / 255.0);
        level(srgb_encode(start + (end - start) * share) * 255.0)
    };
    ResolvedColor {
        rgb: Rgb::new(
            mix(from.rgb.r, to.rgb.r),
            mix(from.rgb.g, to.rgb.g),
            mix(from.rgb.b, to.rgb.b),
        ),
        alpha: from.alpha + (to.alpha - from.alpha) * share,
    }
}

/// `value` rounded to a channel level from 0 to 255.
fn level(value: f64) -> u8 {
    // Clamped to 0..=255 first, so the cast keeps the value.
    value.round().clamp(0.0, 255.0) as u8
}

/// The colour `at` of the way along `fill`'s run, `0` the first position
/// and `1` the last, by the profile [`gradient_stops`] states: half a cosine
/// for two stops at the two ends, straight lines in sRGB between the stops
/// otherwise. `None` for a gradient with no stops.
pub fn colour_at(fill: &GradientSpec, at: f64) -> Option<ResolvedColor> {
    let sorted = sorted(fill);
    if let [first, last] = sorted[..]
        && first.position == 0.0
        && last.position == 1.0
    {
        return Some(eased(&first.color, &last.color, at));
    }
    let first = sorted.first()?;
    let last = sorted.last()?;
    if at <= first.position {
        return Some(first.color);
    }
    if at >= last.position {
        return Some(last.color);
    }
    sorted.windows(2).find_map(|pair| {
        let [from, to] = pair else { return None };
        if at < from.position || at > to.position {
            return None;
        }
        let span = to.position - from.position;
        let share = if span > 0.0 {
            (at - from.position) / span
        } else {
            1.0
        };
        let mix = |a: u8, b: u8| level(f64::from(a) + (f64::from(b) - f64::from(a)) * share);
        Some(ResolvedColor {
            rgb: Rgb::new(
                mix(from.color.rgb.r, to.color.rgb.r),
                mix(from.color.rgb.g, to.color.rgb.g),
                mix(from.color.rgb.b, to.color.rgb.b),
            ),
            alpha: from.color.alpha + (to.color.alpha - from.color.alpha) * share,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fill::tests::gradient_of;

    fn grey(level: u8) -> ResolvedColor {
        ResolvedColor::new(Rgb::new(level, level, level), 1.0)
    }

    fn levels(stops: &Stops) -> Vec<(f64, u8)> {
        stops
            .as_slice()
            .iter()
            .map(|s| (s.offset, s.color.rgb.r))
            .collect()
    }

    /// Two stops at the two ends run along half a cosine in linear light.
    /// PowerPoint draws black to white as 42, 84, 124, 157, 186, 209, 228
    /// and 242 at each tenth from a tenth to four fifths (the pixels of the
    /// PDF it saves); the curve lands within four levels of each. The same
    /// stops at 20% and 80% run straight, as do three stops.
    #[test]
    fn two_stops_at_the_ends_ease_and_any_others_run_straight() {
        let eased = gradient_of(&[(0.0, grey(0)), (1.0, grey(255))]);
        let stops = gradient_stops(&eased).expect("stops").expect("some");
        let drawn = levels(&stops);
        assert_eq!(drawn.len(), 33);
        let level_at = |offset: f64| {
            // Straight between the two stops around `offset`, as a gradient
            // draws.
            let i = drawn
                .iter()
                .position(|&(o, _)| o >= offset)
                .expect("a stop");
            if drawn[i].0 == offset {
                return f64::from(drawn[i].1);
            }
            let (o0, l0) = drawn[i - 1];
            let (o1, l1) = drawn[i];
            f64::from(l0) + (f64::from(l1) - f64::from(l0)) * (offset - o0) / (o1 - o0)
        };
        for (offset, measured) in [
            (0.1, 42.0),
            (0.2, 84.0),
            (0.3, 124.0),
            (0.4, 157.0),
            (0.5, 186.0),
            (0.6, 209.0),
            (0.7, 228.0),
            (0.8, 242.0),
        ] {
            let level = level_at(offset);
            assert!(
                (level - measured).abs() <= 4.0,
                "{offset}: {level} against {measured}"
            );
        }
        let straight = gradient_of(&[(0.2, grey(0)), (0.8, grey(255))]);
        let stops = gradient_stops(&straight).expect("stops").expect("some");
        assert_eq!(levels(&stops), [(0.2, 0), (0.8, 255)]);
        let three = gradient_of(&[(0.0, grey(0)), (0.3, grey(255)), (1.0, grey(0))]);
        let stops = gradient_stops(&three).expect("stops").expect("some");
        assert_eq!(levels(&stops).len(), 3);
    }

    #[test]
    fn eased_stops_ease_between_the_tones_of_their_ends() {
        let halved = |c: ResolvedColor| grey(c.rgb.r / 2);
        let stops_of = |ends: &[(f64, ResolvedColor)]| {
            gradient_stops(&gradient_of(ends))
                .expect("stops")
                .expect("some")
        };
        let toned = eased_between(&stops_of(&[(0.0, grey(40)), (1.0, grey(200))]), halved);
        let want = stops_of(&[(0.0, grey(20)), (1.0, grey(100))]);
        assert_eq!(toned.expect("stops"), Some(want));
        let straight = stops_of(&[(0.0, grey(40)), (0.5, grey(90)), (1.0, grey(200))]);
        assert_eq!(eased_between(&straight, halved).expect("stops"), None);
    }

    #[test]
    fn stops_are_sorted_by_position() {
        let fill = gradient_of(&[(0.65, grey(2)), (0.23, grey(1)), (0.0, grey(0))]);
        let stops = gradient_stops(&fill).expect("stops").expect("some");
        assert_eq!(levels(&stops), [(0.0, 0), (0.23, 1), (0.65, 2)]);
    }

    #[test]
    fn a_gradient_with_no_stops_paints_nothing() {
        assert_eq!(gradient_stops(&gradient_of(&[])), Ok(None));
    }

    #[test]
    fn the_colour_along_a_run_follows_the_drawn_profile() {
        let straight = gradient_of(&[(0.0, grey(0)), (0.5, grey(100)), (1.0, grey(200))]);
        assert_eq!(colour_at(&straight, 0.25).map(|c| c.rgb.r), Some(50));
        assert_eq!(colour_at(&straight, 0.75).map(|c| c.rgb.r), Some(150));
        // Half a cosine in linear light: half way is within four levels of
        // PowerPoint's 186.
        let eased = gradient_of(&[(0.0, grey(0)), (1.0, grey(255))]);
        let half = colour_at(&eased, 0.5)
            .map(|c| f64::from(c.rgb.r))
            .expect("a colour");
        assert!((half - 186.0).abs() <= 4.0, "{half}");
        assert_eq!(colour_at(&gradient_of(&[]), 0.5), None);
    }
}
