//! Lengths as an author writes them (`2.5cm`, `40pt`, `96px`) in EMU
//! (`docs/design/model.md`, units).

/// EMU per authored length unit. `px` is a CSS pixel, 96 to the inch.
pub const EMU_PER_UNIT: &[(&str, f64)] = &[
    ("in", 914_400.0),
    ("cm", 360_000.0),
    ("mm", 36_000.0),
    ("pt", 12_700.0),
    ("pc", 152_400.0),
    ("pi", 152_400.0),
    ("px", 9_525.0),
    ("emu", 1.0),
];

/// EMU per `unit`, when it is an authored length unit.
#[must_use]
pub fn emu_per(unit: &str) -> Option<f64> {
    EMU_PER_UNIT
        .iter()
        .find(|(u, _)| *u == unit)
        .map(|(_, per)| *per)
}

/// The EMU a length such as `2.5cm` names, unrounded; `None` when it is not a number
/// followed by an authored length unit. The unit is the letters that end the text, so a
/// number in exponent form (`1e2cm`) is read as TypeScript's `${number}cm` reads it.
#[must_use]
pub fn length_emu(s: &str) -> Option<f64> {
    let s = s.trim();
    let number = s.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let unit = &s[number.len()..];
    Some(number.trim().parse::<f64>().ok()? * emu_per(unit)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_lengths_convert_to_emu() {
        assert_eq!(length_emu("2.54cm"), Some(914_400.0));
        assert_eq!(length_emu("1in"), Some(914_400.0));
        assert_eq!(length_emu("40pt"), Some(508_000.0));
        assert_eq!(length_emu("96px"), Some(914_400.0));
        assert_eq!(length_emu("-3mm"), Some(-108_000.0));
        assert_eq!(length_emu("12"), None);
        assert_eq!(length_emu("2em"), None);
        assert_eq!(length_emu("cm"), None);
        assert_eq!(length_emu("1e2cm"), Some(36_000_000.0));
        assert_eq!(length_emu("1.5e1pt"), Some(190_500.0));
        assert_eq!(length_emu("Infinitycm"), None);
    }
}
