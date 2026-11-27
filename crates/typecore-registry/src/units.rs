//! Prop values to the lexical form of a model field, by the field's value type.
//!
//! A length, an angle, a percent and a font size are written with their unit (`"2.5cm"`,
//! `"30deg"`, `"50%"`, `"40pt"`) and converted to the integer the field holds; a bare
//! number is already in that integer unit.

use slideglance_units::authored::length_emu;

use crate::node::Prop;

/// Hundredths of a point per unit.
const HUNDREDTHS_OF_A_POINT_PER: &[(&str, f64)] = &[
    ("pt", 100.0),
    ("in", 7_200.0),
    ("cm", 7_200.0 / 2.54),
    ("mm", 720.0 / 2.54),
    ("pc", 1_200.0),
    ("pi", 1_200.0),
];

fn with_unit(s: &str, units: &[(&str, f64)]) -> Option<f64> {
    let s = s.trim();
    units.iter().find_map(|(unit, per)| {
        s.strip_suffix(unit)
            .and_then(|n| n.trim().parse::<f64>().ok())
            .map(|n| n * per)
    })
}

/// The nearest integer, an exact half going to the even one (`docs/design/model.md`,
/// units).
fn integer(x: f64) -> String {
    format!("{}", x.round_ties_even() as i64)
}

pub fn number(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        format!("{x}")
    }
}

/// The lexical form of `value` for a field whose value type is `ty` (the binding table's
/// `value`), or why it has none.
pub fn lexical(ty: &str, value: &Prop) -> Result<String, String> {
    let s = match value {
        Prop::String(s) => s.as_str(),
        Prop::Number(n) => {
            return Ok(match ty {
                "bool" | "units::OnOff" => (if *n != 0.0 { "1" } else { "0" }).to_string(),
                _ => number(*n),
            });
        }
        Prop::Bool(b) => {
            return match ty {
                "bool" | "units::OnOff" | "String" => Ok((if *b { "1" } else { "0" }).to_string()),
                _ => Err(format!("a {ty} value is not a boolean")),
            };
        }
        Prop::Null => return Err("null has no value".into()),
        Prop::List(_) | Prop::Object(_) => {
            return Err(format!("a {ty} value is not a list or an object"));
        }
    };
    let converted = match ty {
        "units::Emu" | "units::Measure" | "units::AdjCoordinate" => length_emu(s).map(integer),
        "units::TextPoint" => with_unit(s, HUNDREDTHS_OF_A_POINT_PER).map(integer),
        "units::FontSize" => with_unit(s, &[("pt", 100.0)]).map(integer),
        "units::Angle" => s
            .trim()
            .strip_suffix("deg")
            .and_then(|n| n.trim().parse::<f64>().ok())
            .map(|n| integer(n * 60_000.0)),
        "units::Percent" => s
            .trim()
            .strip_suffix('%')
            .and_then(|n| n.trim().parse::<f64>().ok())
            .map(|n| integer(n * 1_000.0)),
        _ => None,
    };
    Ok(converted.unwrap_or_else(|| s.to_string()))
}

/// What a bare number `n` reads as in a field of value type `ty` when the field is written
/// with a unit, in the unit an author would write: `914400` in a length is `"2.54cm"`.
/// `None` for a value type a bare number is meant for.
pub fn bare_reads_as(ty: &str, n: f64) -> Option<String> {
    let (per, unit) = match ty {
        "units::Emu" | "units::Measure" | "units::AdjCoordinate" => (360_000.0, "cm"),
        "units::TextPoint" | "units::FontSize" => (100.0, "pt"),
        "units::Angle" => (60_000.0, "deg"),
        "units::Percent" => (1_000.0, "%"),
        _ => return None,
    };
    // Four decimals are finer than any of these units can show.
    let value = (n / per * 10_000.0).round_ties_even() / 10_000.0;
    Some(format!("{}{unit}", number(value)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &str) -> Prop {
        Prop::String(v.into())
    }

    #[test]
    fn an_exact_half_rounds_to_the_even_integer() {
        assert_eq!(lexical("units::Emu", &s("0.5emu")).unwrap(), "0");
        assert_eq!(lexical("units::Emu", &s("1.5emu")).unwrap(), "2");
        assert_eq!(lexical("units::Emu", &s("2.5emu")).unwrap(), "2");
        assert_eq!(lexical("units::Emu", &s("-2.5emu")).unwrap(), "-2");
    }

    #[test]
    fn units_convert_to_the_integer_the_field_holds() {
        assert_eq!(lexical("units::Emu", &s("2.54cm")).unwrap(), "914400");
        assert_eq!(lexical("units::Emu", &s("1in")).unwrap(), "914400");
        assert_eq!(lexical("units::Emu", &s("96px")).unwrap(), "914400");
        assert_eq!(
            lexical("units::Emu", &Prop::Number(12700.0)).unwrap(),
            "12700"
        );
        assert_eq!(lexical("units::FontSize", &s("40pt")).unwrap(), "4000");
        assert_eq!(lexical("units::TextPoint", &s("1pt")).unwrap(), "100");
        assert_eq!(lexical("units::Angle", &s("30deg")).unwrap(), "1800000");
        assert_eq!(lexical("units::Percent", &s("50%")).unwrap(), "50000");
        assert_eq!(lexical("bool", &Prop::Bool(true)).unwrap(), "1");
        assert_eq!(lexical("String", &s("x")).unwrap(), "x");
        // A token or a guide name passes through.
        assert_eq!(lexical("units::AdjCoordinate", &s("hd2")).unwrap(), "hd2");
    }

    #[test]
    fn a_bare_number_reads_as_the_unit_an_author_writes() {
        assert_eq!(
            bare_reads_as("units::Emu", 914_400.0).as_deref(),
            Some("2.54cm")
        );
        assert_eq!(
            bare_reads_as("units::FontSize", 1800.0).as_deref(),
            Some("18pt")
        );
        assert_eq!(
            bare_reads_as("units::Angle", 5_400_000.0).as_deref(),
            Some("90deg")
        );
        assert_eq!(
            bare_reads_as("units::Percent", 50_000.0).as_deref(),
            Some("50%")
        );
        assert_eq!(bare_reads_as("i64", 3.0), None);
    }
}
