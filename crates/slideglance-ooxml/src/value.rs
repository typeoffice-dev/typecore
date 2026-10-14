//! Attribute values in their XSD value space.

/// A value an attribute or a simple-content element holds.
pub trait Value: Sized {
    fn parse(s: &str) -> Result<Self, String>;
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

impl Value for f64 {
    fn parse(s: &str) -> Result<Self, String> {
        s.trim().parse().map_err(|e| format!("{e}"))
    }
    fn format(&self) -> String {
        self.to_string()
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
