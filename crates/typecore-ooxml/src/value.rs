//! Attribute values in their XSD value space.

use std::fmt;
use std::hash::{Hash, Hasher};

/// A value an attribute or a simple-content element holds.
pub trait Value {
    fn parse(s: &str) -> Result<Self, String>
    where
        Self: Sized;
    fn format(&self) -> String;
}

impl Value for String {
    fn parse(s: &str) -> Result<Self, String> {
        Ok(s.to_string())
    }
    fn format(&self) -> String {
        self.clone()
    }
}

impl Value for bool {
    fn parse(s: &str) -> Result<Self, String> {
        match s.trim() {
            "1" | "true" => Ok(true),
            "0" | "false" => Ok(false),
            other => Err(format!("not a boolean: {other}")),
        }
    }
    fn format(&self) -> String {
        if *self { "1".into() } else { "0".into() }
    }
}

impl Value for i64 {
    fn parse(s: &str) -> Result<Self, String> {
        s.trim().parse().map_err(|e| format!("{e}"))
    }
    fn format(&self) -> String {
        self.to_string()
    }
}

impl Value for u64 {
    fn parse(s: &str) -> Result<Self, String> {
        s.trim().parse().map_err(|e| format!("{e}"))
    }
    fn format(&self) -> String {
        self.to_string()
    }
}

/// A float in the `xsd:double` lexical space: the infinities are `INF` and `-INF` (Rust's
/// `Display` writes `inf`, which no schema reader accepts), `NaN` is `NaN`, and any other
/// value the shortest decimal that reads back as it.
impl Value for f64 {
    fn parse(s: &str) -> Result<Self, String> {
        s.trim().parse().map_err(|e| format!("{e}"))
    }
    fn format(&self) -> String {
        if self.is_infinite() {
            if self.is_sign_negative() {
                "-INF"
            } else {
                "INF"
            }
            .to_string()
        } else {
            self.to_string()
        }
    }
}

/// An `xsd:double` a schema-bound field holds. Equality is total, so a model holding a
/// `NaN` (a SmartArt layout's rule factors state `fact="NaN" max="NaN"`) equals itself:
/// two values are equal when they are written the same, that is when both are `NaN`
/// (every `NaN` is written `NaN`) or their bits are equal. `0` and `-0` are therefore
/// different values, as the two texts they write are. It prints as the float it holds.
///
/// A bound type is `Eq` (`#[derive(Ooxml)]` implements it and asserts it of every field), so a
/// field holds an `xsd:double` as this type, never as a bare `f64`:
///
/// ```
/// use typecore_ooxml::Unknown;
/// use typecore_ooxml::value::XsdDouble;
/// use typecore_ooxml_derive::Ooxml;
///
/// #[derive(Debug, Clone, PartialEq, Ooxml)]
/// #[ooxml(ct = "dgm:CT_NumericRule")]
/// struct Rule {
///     #[ooxml(attr = "fact")]
///     fact: Option<XsdDouble>,
///     #[ooxml(unknown)]
///     unknown: Unknown,
/// }
/// ```
///
/// ```compile_fail,E0277
/// use typecore_ooxml::Unknown;
/// use typecore_ooxml_derive::Ooxml;
///
/// #[derive(Debug, Clone, PartialEq, Ooxml)]
/// #[ooxml(ct = "dgm:CT_NumericRule")]
/// struct Rule {
///     #[ooxml(attr = "fact")]
///     fact: Option<f64>,
///     #[ooxml(unknown)]
///     unknown: Unknown,
/// }
/// ```
///
/// A value read in a spelling other than the shortest one that reads back to it keeps that
/// spelling ([`Spelling`]), so a part writes again the text it was read from: PowerPoint
/// writes seventeen significant digits and an exponent below 0.1
/// (`3.8646307333130334E-2`). The spelling is no part of the value: it takes no part in
/// equality, and a value made in code writes the shortest form.
#[derive(Clone, Copy)]
pub struct XsdDouble(pub f64, pub Spelling);

/// How an [`XsdDouble`] was spelled where that is not its shortest form: its count of
/// significant digits, and whether it was written with an exponent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Spelling {
    /// Zero for the shortest form.
    pub digits: u8,
    pub exponent: bool,
}

impl Spelling {
    /// `value` written with this spelling, `None` for the shortest form.
    fn write(self, value: f64) -> Option<String> {
        if self.digits == 0 || !value.is_finite() {
            return None;
        }
        let precision = usize::from(self.digits) - 1;
        if self.exponent {
            return Some(format!("{value:.precision$E}"));
        }
        // The decimal exponent of the leading digit, read from the exponent form so it
        // agrees with how the digits round.
        let rounded = format!("{value:.precision$E}");
        let magnitude: i64 = rounded.rsplit_once('E')?.1.parse().ok()?;
        let decimals = usize::try_from(precision as i64 - magnitude).ok()?;
        Some(format!("{value:.decimals$}"))
    }

    /// The spelling of `text`, read as `value`, when it is not the shortest form and this
    /// type writes it again exactly; the shortest form otherwise.
    fn of(text: &str, value: f64) -> Spelling {
        let text = text.trim();
        if !value.is_finite() || value.format() == text {
            return Spelling::default();
        }
        let exponent = text.contains(['E', 'e']);
        let mantissa = text.split(['E', 'e']).next().unwrap_or_default();
        let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
        let significant = digits.trim_start_matches('0').len();
        let spelling = u8::try_from(significant)
            .ok()
            .filter(|d| *d > 0)
            .map(|digits| Spelling { digits, exponent });
        match spelling {
            Some(s) if s.write(value).as_deref() == Some(text) => s,
            _ => Spelling::default(),
        }
    }
}

impl fmt::Debug for XsdDouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

impl XsdDouble {
    /// The bits that name this value: every `NaN` is one value.
    fn key(self) -> u64 {
        if self.0.is_nan() {
            f64::NAN.to_bits()
        } else {
            self.0.to_bits()
        }
    }
}

impl PartialEq for XsdDouble {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl Eq for XsdDouble {}

impl Hash for XsdDouble {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key().hash(state);
    }
}

impl From<f64> for XsdDouble {
    fn from(value: f64) -> Self {
        XsdDouble(value, Spelling::default())
    }
}

impl From<XsdDouble> for f64 {
    fn from(value: XsdDouble) -> Self {
        value.0
    }
}

impl Value for XsdDouble {
    fn parse(s: &str) -> Result<Self, String> {
        f64::parse(s).map(|v| XsdDouble(v, Spelling::of(s, v)))
    }
    fn format(&self) -> String {
        self.1.write(self.0).unwrap_or_else(|| self.0.format())
    }
}

/// `s:ST_OnOff`: a boolean that also reads `on` and `off`; it writes `1` and `0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnOff(pub bool);

impl Value for OnOff {
    fn parse(s: &str) -> Result<Self, String> {
        match s.trim() {
            "on" => Ok(OnOff(true)),
            "off" => Ok(OnOff(false)),
            other => bool::parse(other).map(OnOff),
        }
    }
    fn format(&self) -> String {
        self.0.format()
    }
}

/// An `xsd:boolean` member of a union whose other members are not booleans: it keeps
/// the lexical form it was read in (`true` or `1`), since the union's value is that text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct XsdBoolean {
    pub value: bool,
    /// Whether it was written as `1` or `0` rather than `true` or `false`.
    pub numeric: bool,
}

impl Value for XsdBoolean {
    fn parse(s: &str) -> Result<Self, String> {
        match s.trim() {
            "true" => Ok(XsdBoolean {
                value: true,
                numeric: false,
            }),
            "false" => Ok(XsdBoolean {
                value: false,
                numeric: false,
            }),
            "1" => Ok(XsdBoolean {
                value: true,
                numeric: true,
            }),
            "0" => Ok(XsdBoolean {
                value: false,
                numeric: true,
            }),
            other => Err(format!("not a boolean: {other}")),
        }
    }
    fn format(&self) -> String {
        match (self.value, self.numeric) {
            (true, false) => "true".into(),
            (false, false) => "false".into(),
            (true, true) => "1".into(),
            (false, true) => "0".into(),
        }
    }
}

/// `a:ST_AdjCoordinate`: a coordinate in EMU, or the name of a geometry guide that
/// gives one. `1in` reads as 914400.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AdjCoordinate {
    Emu(i64),
    Guide(String),
}

impl Value for AdjCoordinate {
    fn parse(s: &str) -> Result<Self, String> {
        match Measure::parse(s) {
            Ok(m) => Ok(AdjCoordinate::Emu(m.0)),
            Err(_) if !s.trim().is_empty() => Ok(AdjCoordinate::Guide(s.trim().to_string())),
            Err(e) => Err(e),
        }
    }
    fn format(&self) -> String {
        match self {
            AdjCoordinate::Emu(v) => v.to_string(),
            AdjCoordinate::Guide(name) => name.clone(),
        }
    }
}

/// `p:ST_TLTimeAnimateValueTime`: a point in an animation's duration in thousandths
/// of a percent (`50%` reads as 50000), or `indefinite`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnimateValueTime {
    Percent(i64),
    Indefinite,
}

impl Value for AnimateValueTime {
    fn parse(s: &str) -> Result<Self, String> {
        match s.trim() {
            "indefinite" => Ok(AnimateValueTime::Indefinite),
            other => Measure::parse(other).map(|m| AnimateValueTime::Percent(m.0)),
        }
    }
    fn format(&self) -> String {
        match self {
            AnimateValueTime::Percent(v) => v.to_string(),
            AnimateValueTime::Indefinite => "indefinite".into(),
        }
    }
}

/// Hundredths of a point, in a union with `s:ST_UniversalMeasure` (`a:ST_TextPoint`):
/// `12pt` reads as 1200 and `1in` as 7200.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TextPoint(pub i64);

impl Value for TextPoint {
    fn parse(s: &str) -> Result<Self, String> {
        let s = s.trim();
        if let Ok(v) = s.parse::<i64>() {
            return Ok(TextPoint(v));
        }
        for (unit, per) in [
            ("in", 7200.0),
            ("cm", 7200.0 / 2.54),
            ("mm", 720.0 / 2.54),
            ("pt", 100.0),
            ("pc", 1200.0),
            ("pi", 1200.0),
        ] {
            if let Some(n) = s.strip_suffix(unit) {
                let x: f64 = n.parse().map_err(|e| format!("{e}"))?;
                return Ok(TextPoint((x * per).round() as i64));
            }
        }
        Err(format!("not a point measure: {s}"))
    }
    fn format(&self) -> String {
        self.0.to_string()
    }
}

/// Twentieths of a point, in a union with `s:ST_PositiveUniversalMeasure`
/// (`s:ST_TwipsMeasure`): `1in` reads as 1440 and `1pt` as 20.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Twips(pub i64);

impl Value for Twips {
    fn parse(s: &str) -> Result<Self, String> {
        let s = s.trim();
        if let Ok(v) = s.parse::<i64>() {
            return Ok(Twips(v));
        }
        for (unit, per) in [
            ("in", 1440.0),
            ("cm", 1440.0 / 2.54),
            ("mm", 144.0 / 2.54),
            ("pt", 20.0),
            ("pc", 240.0),
            ("pi", 240.0),
        ] {
            if let Some(n) = s.strip_suffix(unit) {
                let x: f64 = n.parse().map_err(|e| format!("{e}"))?;
                return Ok(Twips((x * per).round() as i64));
            }
        }
        Err(format!("not a twips measure: {s}"))
    }
    fn format(&self) -> String {
        self.0.to_string()
    }
}

/// Whole percents, in a union with a percent string (the chart types such as
/// `c:ST_GapAmount`): `150%` and `150` both read as 150.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WholePercent(pub i64);

impl Value for WholePercent {
    fn parse(s: &str) -> Result<Self, String> {
        let s = s.trim();
        let n = s.strip_suffix('%').unwrap_or(s);
        n.parse::<i64>()
            .map(WholePercent)
            .map_err(|e| format!("not a whole percent: {s}: {e}"))
    }
    fn format(&self) -> String {
        self.0.to_string()
    }
}

/// An integer in a union with `s:ST_Percentage` or `s:ST_UniversalMeasure`: `50%`
/// reads as 50000 and `1in` as 914400, the forms PowerPoint writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Measure(pub i64);

impl Value for Measure {
    fn parse(s: &str) -> Result<Self, String> {
        let s = s.trim();
        if let Ok(v) = s.parse::<i64>() {
            return Ok(Measure(v));
        }
        if let Some(n) = s.strip_suffix('%') {
            let x: f64 = n.parse().map_err(|e| format!("{e}"))?;
            return Ok(Measure((x * 1000.0).round() as i64));
        }
        for (unit, emu) in [
            ("in", 914400.0),
            ("cm", 360000.0),
            ("mm", 36000.0),
            ("pt", 12700.0),
            ("pc", 152400.0),
            ("pi", 152400.0),
        ] {
            if let Some(n) = s.strip_suffix(unit) {
                let x: f64 = n.parse().map_err(|e| format!("{e}"))?;
                return Ok(Measure((x * emu).round() as i64));
            }
        }
        Err(format!("not a measure: {s}"))
    }
    fn format(&self) -> String {
        self.0.to_string()
    }
}

macro_rules! unit {
    ($(#[$m:meta])* $name:ident) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub i64);

        impl Value for $name {
            fn parse(s: &str) -> Result<Self, String> {
                Measure::parse(s).map(|m| $name(m.0))
            }
            fn format(&self) -> String {
                self.0.to_string()
            }
        }
    };
}

unit!(
    /// English Metric Units: 914400 to the inch, 12700 to the point.
    Emu
);
unit!(
    /// 1/60000 of a degree.
    Angle
);
unit!(
    /// 1/1000 of a percent: 100000 is 100%.
    Percent
);
unit!(
    /// 1/100 of a point.
    FontSize
);
