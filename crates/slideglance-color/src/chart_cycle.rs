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
/// sits from the theme's text colour, in linear light: the first series
/// takes 12% white, the second 45%, and so on.
///
/// Measured in PowerPoint for Mac 16.113 on column charts under style 1:
/// with a black text colour three series drew 616161, B3B3B3 and 818181
/// and thirteen drew 505050, 959595 and DADADA in their middle round,
/// and with a text colour of 7F0000 two drew 966161 and C6B3B3.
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
/// the fourth 0.843 to 0.853. Under a text colour of 7F0000 the light
/// bars kept the faint red a tint that high over it leaves.
const DARK_GREY_TINTS: [f64; 6] = [0.95, 0.45, 0.22, 0.85, 0.30, 0.70];

/// The automatic colour of entry `index` out of `count` under the
/// built-in chart style `style` (`<c:style>`, 1 to 48), from the theme's
/// accents (as for [`automatic_chart_color`]) and its text colour `text`.
///
/// The 48 styles run in six rows of eight, and the place in the row
/// chooses the colours:
///
/// - **1, greyscale**: the six greys of `GREY_TINTS` over `text`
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
/// under the Office 2007 theme and under a theme whose accents and text
/// colour are not Office's: all 256 flat fills read back matched this
/// to the unit. A single series whose points vary took the same colours
/// as that many series.
#[must_use]
pub fn styled_chart_color(
    accents: &[Rgb],
    text: Rgb,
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
                decode(text).map(|c| quantize_linear(c.mul_add(1.0 - tint, tint * LINEAR_STEPS)));
            let (round, rounds) = cycle_round(index, count);
            encode(moved(grey, shift_percent(round, rounds)))
        }
        Some(place @ 3..=8) => {
            let accent = accents[(place as usize - 3) % accents.len()];
            let count = i64::try_from(count.max(index + 1)).unwrap_or(i64::MAX / 256);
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
    let rounds = i64::try_from(count.max(index + 1) / 6 + 1).unwrap_or(i64::MAX / 256);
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
mod tests {
    use super::*;

    const THEME: [Rgb; 6] = [
        Rgb::new(0xC0, 0x00, 0x00),
        Rgb::new(0x00, 0xB0, 0x50),
        Rgb::new(0x70, 0x30, 0xA0),
        Rgb::new(0x00, 0xB0, 0xF0),
        Rgb::new(0xFF, 0xC0, 0x00),
        Rgb::new(0xFF, 0x66, 0xCC),
    ];

    /// The fills PowerPoint drew, as `(count, index, hex)`.
    #[test]
    fn matches_the_fills_powerpoint_drew() {
        let rows: &[(usize, usize, &str)] = &[
            (4, 0, "C00000"),
            (4, 3, "00B0F0"),
            (6, 0, "AA0000"),
            (7, 5, "E259B4"),
            (7, 0, "AA0000"),
            (7, 6, "D18484"),
            (12, 0, "9E0000"),
            (12, 6, "C00000"),
            (14, 5, "D353A8"),
            (14, 12, "D9A0A0"),
            (14, 13, "A0D0AA"),
            (19, 6, "B30000"),
            (19, 12, "CA6969"),
            (19, 18, "DDADAD"),
            (25, 0, "900000"),
            (25, 24, "E0B5B5"),
            (31, 0, "8C0000"),
            (31, 16, "F3B700"),
            (31, 30, "E2BCBC"),
        ];
        for &(count, index, hex) in rows {
            let got = automatic_chart_color(&THEME, index, count).to_hex_upper();
            let got = got.trim_start_matches('#');
            assert_eq!(got, hex, "entry {index} of {count}");
        }
    }

    #[test]
    fn an_empty_theme_takes_the_office_accents() {
        assert_eq!(automatic_chart_color(&[], 1, 3), OFFICE_ACCENTS[1]);
    }

    /// Accents 1 to 6 of the Office 2007 theme and its black text colour.
    const OFFICE_2007: ([Rgb; 6], Rgb) = (
        [
            Rgb::new(0x4F, 0x81, 0xBD),
            Rgb::new(0xC0, 0x50, 0x4D),
            Rgb::new(0x9B, 0xBB, 0x59),
            Rgb::new(0x80, 0x64, 0xA2),
            Rgb::new(0x4B, 0xAC, 0xC6),
            Rgb::new(0xF7, 0x96, 0x46),
        ],
        Rgb::new(0, 0, 0),
    );

    /// [`THEME`]'s accents under a text colour of 7F0000.
    const RED_TEXT: ([Rgb; 6], Rgb) = (THEME, Rgb::new(0x7F, 0, 0));

    /// Every flat fill PowerPoint for Mac 16.113 exported for column
    /// charts of 1 to 13 series under styles 1 to 8, 9 and 11, as
    /// `(theme, style, fills in series order)`; the count is the number
    /// of fills, and the two `vary` rows of seven are one series whose
    /// points vary.
    const STYLE_ROWS: &[StyleRow] = &[
        (&OFFICE_2007, 1, &["616161", "B3B3B3", "818181"]),
        (
            &OFFICE_2007,
            1,
            &[
                "555555", "9E9E9E", "727272", "464646", "838383", "C1C1C1", "9A9A9A",
            ],
        ),
        (
            &OFFICE_2007,
            1,
            &[
                "4F4F4F", "939393", "6A6A6A", "404040", "7A7A7A", "B4B4B4", "616161", "B3B3B3",
                "818181", "505050", "959595", "DADADA", "AFAFAF",
            ],
        ),
        (&OFFICE_2007, 2, &["4F81BD", "C0504D", "9BBB59"]),
        (
            &OFFICE_2007,
            2,
            &[
                "4572A7", "AA4643", "89A54E", "71588F", "4198AF", "DB843D", "93A9CF",
            ],
        ),
        (
            &OFFICE_2007,
            2,
            &[
                "40699C", "9E413E", "7F9A48", "695185", "3C8DA3", "CC7B38", "4F81BD", "C0504D",
                "9BBB59", "8064A2", "4BACC6", "F79646", "AABAD7",
            ],
        ),
        (&OFFICE_2007, 3, &["40699C", "4F81BD", "AABAD7"]),
        (
            &OFFICE_2007,
            3,
            &[
                "365A86", "40699C", "4876AD", "4F81BD", "85A0CA", "AABAD7", "C5CFE2",
            ],
        ),
        (
            &OFFICE_2007,
            3,
            &[
                "31547D", "385D8A", "3D6696", "426DA1", "4774AB", "4B7BB4", "4F81BD", "7394C5",
                "8CA5CC", "A1B4D4", "B2C1DB", "C2CDE1", "D0D8E8",
            ],
        ),
        (&OFFICE_2007, 4, &["9E413E", "C0504D", "D9AAA9"]),
        (
            &OFFICE_2007,
            4,
            &[
                "883734", "9E413E", "B04946", "C0504D", "CD8684", "D9AAA9", "E4C5C5",
            ],
        ),
        (
            &OFFICE_2007,
            4,
            &[
                "7F3230", "8C3836", "993E3C", "A44340", "AE4845", "B74C49", "C0504D", "C87372",
                "CF8C8B", "D6A1A0", "DCB3B2", "E2C2C2", "E8D0D0",
            ],
        ),
        (&OFFICE_2007, 5, &["7F9A48", "9BBB59", "C6D6AC"]),
        (
            &OFFICE_2007,
            5,
            &[
                "6D853D", "7F9A48", "8EAB51", "9BBB59", "B1C98A", "C6D6AC", "D7E2C7",
            ],
        ),
        (
            &OFFICE_2007,
            5,
            &[
                "657B38", "71893F", "7B9445", "849F4B", "8CA950", "94B255", "9BBB59", "A9C379",
                "B5CB90", "C0D2A4", "CBDAB5", "D5E0C4", "DEE7D1",
            ],
        ),
        (&OFFICE_2007, 6, &["695185", "8064A2", "BAB0C9"]),
        (
            &OFFICE_2007,
            6,
            &[
                "5A4572", "695185", "755B94", "8064A2", "A08FB6", "BAB0C9", "CFC9D9",
            ],
        ),
        (
            &OFFICE_2007,
            6,
            &[
                "53406A", "5C4776", "654E80", "6C548A", "735A92", "7A5F9A", "8064A2", "9480AE",
                "A495BA", "B3A8C4", "C0B8CE", "CDC6D7", "D8D3E0",
            ],
        ),
        (&OFFICE_2007, 7, &["3C8DA3", "4BACC6", "A9CEDC"]),
        (
            &OFFICE_2007,
            7,
            &[
                "337A8D", "3C8DA3", "449DB5", "4BACC6", "83BED1", "A9CEDC", "C4DCE6",
            ],
        ),
        (
            &OFFICE_2007,
            7,
            &[
                "2F7183", "357D91", "3A889D", "3F92A9", "439BB3", "47A4BD", "4BACC6", "70B7CD",
                "8BC0D3", "A0CAD9", "B1D2DF", "C1DBE5", "D0E3EA",
            ],
        ),
        (&OFFICE_2007, 8, &["CC7B38", "F79646", "FAC3A8"]),
        (
            &OFFICE_2007,
            8,
            &[
                "B16A2F", "CC7B38", "E2893F", "F79646", "F8AE81", "FAC3A8", "FBD5C4",
            ],
        ),
        (
            &OFFICE_2007,
            8,
            &[
                "A4622B", "B66D31", "C57736", "D37F3A", "E0873F", "EC8F42", "F79646", "F8A56E",
                "F9B289", "F9BE9E", "FAC9B0", "FBD3C1", "FCDDCF",
            ],
        ),
        (
            &OFFICE_2007,
            9,
            &[
                "555555", "9E9E9E", "727272", "464646", "838383", "C1C1C1", "9A9A9A",
            ],
        ),
        (
            &OFFICE_2007,
            11,
            &[
                "365A86", "40699C", "4876AD", "4F81BD", "85A0CA", "AABAD7", "C5CFE2",
            ],
        ),
        (
            &OFFICE_2007,
            1,
            &[
                "555555", "9E9E9E", "727272", "464646", "838383", "C1C1C1", "9A9A9A",
            ],
        ),
        (
            &OFFICE_2007,
            3,
            &[
                "365A86", "40699C", "4876AD", "4F81BD", "85A0CA", "AABAD7", "C5CFE2",
            ],
        ),
        (
            &RED_TEXT,
            1,
            &["855555", "AF9E9E", "937272", "7E4646", "9E8383", "C8C1C1"],
        ),
        (
            &RED_TEXT,
            1,
            &[
                "855555", "AF9E9E", "937272", "7E4646", "9E8383", "C8C1C1", "B69A9A",
            ],
        ),
        (&RED_TEXT, 1, &["966161", "C6B3B3"]),
        (&RED_TEXT, 3, &["AA0000", "D18484"]),
        (&RED_TEXT, 3, &["960000", "B30000", "CA6969", "DDADAD"]),
        (
            &RED_TEXT,
            3,
            &["8C0000", "A40000", "B70000", "C85959", "D69595", "E2BCBC"],
        ),
        (&RED_TEXT, 8, &["C84EA0", "EF5FBF", "FF8AD4", "FFBBE3"]),
        (
            &RED_TEXT,
            2,
            &[
                "AA0000", "009B46", "62298D", "009BD5", "E2AA00", "E259B4", "D18484",
            ],
        ),
        (
            &RED_TEXT,
            4,
            &["00843A", "009B46", "00B050", "84C693", "B5D9BC"],
        ),
        (&RED_TEXT, 5, &["7030A0"]),
    ];

    /// One chart's reading: the theme's accents and text colour, the
    /// style, and the fills in series order.
    type StyleRow = (&'static ([Rgb; 6], Rgb), u32, &'static [&'static str]);

    /// Every row of [`STYLE_ROWS`] dealt by [`styled_chart_color`].
    #[test]
    fn styles_deal_the_fills_powerpoint_drew() {
        for &(theme, style, fills) in STYLE_ROWS {
            for (index, hex) in fills.iter().enumerate() {
                let got = styled_chart_color(&theme.0, theme.1, Some(style), index, fills.len())
                    .to_hex_upper();
                assert_eq!(
                    got.trim_start_matches('#'),
                    *hex,
                    "style {style}, entry {index} of {}",
                    fills.len()
                );
            }
        }
    }

    /// Style 41 lightens the first and fourth greys of every round and
    /// deals the rest as style 25 does.
    #[test]
    fn the_dark_greyscale_style_lightens_the_darkest_greys() {
        let black = Rgb::new(0, 0, 0);
        for count in [3, 7, 13] {
            for index in 0..count {
                let dark = styled_chart_color(&THEME, black, Some(41), index, count);
                let light = styled_chart_color(&THEME, black, Some(25), index, count);
                if index % 3 == 0 {
                    assert!(dark.r > light.r + 0x40, "entry {index} of {count}");
                } else {
                    assert_eq!(dark, light, "entry {index} of {count}");
                }
            }
        }
        // The unmoved round of thirteen: 95% and 85% toward white.
        assert_eq!(
            styled_chart_color(&THEME, black, Some(41), 6, 13),
            Rgb::new(0xF9, 0xF9, 0xF9)
        );
        assert_eq!(
            styled_chart_color(&THEME, black, Some(41), 9, 13),
            Rgb::new(0xED, 0xED, 0xED)
        );
    }

    #[test]
    fn no_style_deals_the_accent_cycle() {
        for index in 0..14 {
            assert_eq!(
                styled_chart_color(&THEME, Rgb::new(0x7F, 0, 0), None, index, 14),
                automatic_chart_color(&THEME, index, 14)
            );
        }
    }
}
