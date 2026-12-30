//! The automatic colours a chart gives its series, or the points of a
//! series whose colours vary.

use crate::rgb::Rgb;
use crate::transforms::{LINEAR_STEPS, byte_of_linear, linear_of_byte, quantize_linear};

/// Accents 1 to 6 of the Office theme, the colours a chart cycles through
/// when it has no theme of its own to read them from.
pub const OFFICE_ACCENTS: [Rgb; 6] = [
    Rgb::new(0x44, 0x72, 0xC4),
    Rgb::new(0xED, 0x7D, 0x31),
    Rgb::new(0xA5, 0xA5, 0xA5),
    Rgb::new(0xFF, 0xC0, 0x00),
    Rgb::new(0x5B, 0x9B, 0xD5),
    Rgb::new(0x70, 0xAD, 0x47),
];

/// The automatic colour of entry `index` out of `count`, cycling through
/// `accents` (the theme's accent 1 to 6; [`OFFICE_ACCENTS`] when empty).
///
/// Entries are dealt out six at a time, and every entry of one round
/// takes the same shade or tint of its accent. With `count / 6 + 1`
/// rounds, round `r` moves by `0.7 * (2r - rounds + 1) / (rounds + 1)`,
/// rounded down to a whole percentage: negative is a shade (linear light scaled by `1 + s`), positive a tint
/// (linear light blended toward white by `s`), and zero the accent as it
/// is. So four entries take the accents unchanged, six take them shaded
/// by 0.24 with no second round drawn, and twelve take them shaded by
/// 0.35 and then unchanged.
///
/// Measured by exporting single-series column charts with 6, 7, 12, 14,
/// 19, 25 and 31 points, and a 14-series column chart, to PDF from
/// PowerPoint for Mac under a theme whose accents are not Office's: all
/// 108 fills read back matched this to the unit, and without the
/// rounding 20 of them were one unit off.
#[must_use]
pub fn automatic_chart_color(accents: &[Rgb], index: usize, count: usize) -> Rgb {
    let accents = if accents.is_empty() {
        &OFFICE_ACCENTS[..]
    } else {
        accents
    };
    let (round, rounds) = cycle_round(index, count);
    let percent = shift_percent(round, rounds);
    if percent == 0 {
        return accents[index % accents.len()];
    }
    encode(moved(decode(accents[index % accents.len()]), percent))
}

/// How far toward white each of the six greys of a greyscale chart style
/// sits from the theme's dark colour, in linear light: the first series
/// takes 12% white, the second 45%, and so on.
///
/// Measured in PowerPoint for Mac 16.113 on column charts under style 1:
/// with a black dark colour three series drew 616161, B3B3B3 and 818181
/// and thirteen drew 505050, 959595 and DADADA in their middle round,
/// and with a dark colour of 7F0000 two drew 966161 and C6B3B3.
const GREY_TINTS: [f64; 6] = [0.12, 0.45, 0.22, 0.08, 0.30, 0.70];

/// [`GREY_TINTS`] for style 41, the greyscale style of the dark row (41
/// to 48, a black frame over a 3F3F3F plot): the two darkest greys, the
/// first and the fourth, are replaced by light ones, 95% and 85% toward
/// white, and the other four are the same.
///
/// Measured in PowerPoint for Mac 16.113 on column charts of 7 and 13
/// series under styles 25 and 41, which draw the same bevelled gradient
/// bars in the same places: every other series drew the same pixels
/// under both, and series 1, 4, 7, 10 and 13 drew light under 41. Those
/// bars are pictures, so the tints are read through the bevel's own
/// mapping from colour to pixel, taken from style 25's bars of known
/// colour: the first grey read 0.946 to 0.961 over its five sightings and
/// the fourth 0.843 to 0.853. Under a dark colour of 7F0000 the light
/// bars kept the faint red a tint that high over it leaves.
const DARK_GREY_TINTS: [f64; 6] = [0.95, 0.45, 0.22, 0.85, 0.30, 0.70];

/// The automatic colour of entry `index` out of `count` under the
/// built-in chart style `style` (`<c:style>`, 1 to 48), from the theme's
/// accents (as for [`automatic_chart_color`]) and its dark colour `dark`
/// (`dk1`, whatever the slide's colour map takes the text from: PowerPoint
/// 16.114 for Mac drew the same greys on a dark slide as on a light one).
/// The entry past the last, `index` equal to `count`, is the slice of a pie
/// of a pie that stands for its second plot.
///
/// The 48 styles run in six rows of eight, and the place in the row
/// chooses the colours:
///
/// - **1, greyscale**: the six greys of `GREY_TINTS` over `dark`
///   (`DARK_GREY_TINTS` under style 41),
///   dealt out six at a time with each round shaded or tinted as
///   [`automatic_chart_color`] shades or tints an accent, the round's
///   move applied to the grey before it is stored as bytes.
/// - **2, and no style**: [`automatic_chart_color`].
/// - **3 to 8, one accent each** (accents 1 to 6): every entry takes that
///   accent, entry `i` of `count` moved by
///   `0.7 * (2i - count + 1) / (count + 1)`, rounded down to a whole
///   percentage, so the entries run from dark to light with the accent
///   itself in the middle of an odd count.
///
/// Measured by exporting column charts of 1 to 13 series under styles 1
/// to 8, 9, 11, 33, 41 and 48 to PDF from PowerPoint for Mac 16.113,
/// under the Office 2007 theme and under a theme whose accents and dark
/// colour are not Office's: all 256 flat fills read back matched this
/// to the unit. A single series whose points vary took the same colours
/// as that many series, and the slice past the last of 5, 7 and 8 points
/// that of its place without raising the count (16.114).
#[must_use]
pub fn styled_chart_color(
    accents: &[Rgb],
    dark: Rgb,
    style: Option<u32>,
    index: usize,
    count: usize,
) -> Rgb {
    let accents = if accents.is_empty() {
        &OFFICE_ACCENTS[..]
    } else {
        accents
    };
    match style.map(|s| s.saturating_sub(1) % 8 + 1) {
        Some(1) => {
            let tints = if style == Some(41) {
                &DARK_GREY_TINTS
            } else {
                &GREY_TINTS
            };
            let tint = tints[index % tints.len()];
            let grey =
                decode(dark).map(|c| quantize_linear(c.mul_add(1.0 - tint, tint * LINEAR_STEPS)));
            let (round, rounds) = cycle_round(index, count);
            encode(moved(grey, shift_percent(round, rounds)))
        }
        Some(place @ 3..=8) => {
            let accent = accents[(place as usize - 3) % accents.len()];
            let count = i64::try_from(count.max(index)).unwrap_or(i64::MAX / 256);
            let entry = i64::try_from(index).unwrap_or(i64::MAX / 256);
            let percent = shift_percent(entry, count);
            if percent == 0 {
                return accent;
            }
            encode(moved(decode(accent), percent))
        }
        _ => automatic_chart_color(accents, index, count),
    }
}

/// Entry `index`'s round and the number of rounds when `count` entries
/// are dealt out six at a time.
fn cycle_round(index: usize, count: usize) -> (i64, i64) {
    // Whole numbers throughout: the counts are small, and the shift is a
    // whole percentage, rounded down.
    let rounds = i64::try_from(count.max(index) / 6 + 1).unwrap_or(i64::MAX / 256);
    let round = i64::try_from(index / 6).unwrap_or(i64::MAX / 256);
    (round, rounds)
}

/// Step `step` of `steps`, spread evenly from dark to light:
/// `70 * (2 * step - steps + 1) / (steps + 1)`, rounded down to a whole
/// percentage.
fn shift_percent(step: i64, steps: i64) -> i64 {
    (70 * (2 * step - steps + 1)).div_euclid(steps + 1)
}

/// A colour's channels in linear light, in the whole steps `PowerPoint`
/// holds a shape's `shade` and `tint` in.
fn decode(rgb: Rgb) -> [f64; 3] {
    [rgb.r, rgb.g, rgb.b].map(linear_of_byte)
}

/// Linear-light channels stored as bytes.
fn encode(linear: [f64; 3]) -> Rgb {
    let [r, g, b] = linear.map(byte_of_linear);
    Rgb::new(r, g, b)
}

/// Linear-light channels moved by `percent`: negative is a shade (scaled
/// by `1 + s`), positive a tint (blended toward white by `s`).
fn moved(linear: [f64; 3], percent: i64) -> [f64; 3] {
    let shift = percent as f64 / 100.0;
    linear.map(|c| {
        quantize_linear(if shift < 0.0 {
            c * (1.0 + shift)
        } else {
            c.mul_add(1.0 - shift, shift * LINEAR_STEPS)
        })
    })
}

#[cfg(test)]
mod tests;
