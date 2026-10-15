//! What the glyph reader needs from a font dictionary: how its strings
//! split into codes, each code's advance, and the text each code reads
//! as.

use std::collections::BTreeMap;

use crate::cmap::UnicodeMap;
use crate::document::Document;
use crate::glyph_error::GlyphError;
use crate::syntax::{Dict, Value};

/// The default vertical metrics of a composite font, `/DW2`.
const DEFAULT_DW2: [f64; 2] = [880.0, -1000.0];

/// How a font's codes become glyph advances.
#[derive(Debug, Clone)]
enum Metrics {
    /// A simple font (`/Type1`, `/TrueType`, `/MMType1`, `/Type3`): one
    /// byte per code, `/Widths` from `/FirstChar`, in glyph space scaled
    /// by `scale` to text space (1/1000, or a Type 3 font's matrix).
    Simple {
        first_char: u32,
        widths: Vec<f64>,
        missing: f64,
        scale: f64,
    },
    /// A composite font (`/Type0`) through `Identity-H` or `Identity-V`:
    /// two bytes per code, the code being the CID.
    Composite {
        widths: BTreeMap<u32, f64>,
        default_width: f64,
        /// `/W2`: CID to `[w1y, vx, vy]`.
        vertical_metrics: BTreeMap<u32, [f64; 3]>,
        default_vertical: [f64; 2],
        vertical: bool,
    },
}

/// One font resource, ready to read strings.
#[derive(Debug, Clone)]
pub(crate) struct Font {
    /// `/BaseFont`, the subset tag stripped.
    pub(crate) name: String,
    metrics: Metrics,
    to_unicode: Option<UnicodeMap>,
}

/// One code a string shows.
pub(crate) struct Code {
    pub(crate) value: u32,
    pub(crate) length: usize,
}

/// `name` without a subset tag: six capital letters and a `+`.
pub fn strip_subset_tag(name: &str) -> &str {
    match name.split_once('+') {
        Some((tag, rest)) if tag.len() == 6 && tag.bytes().all(|b| b.is_ascii_uppercase()) => rest,
        _ => name,
    }
}

impl Font {
    /// Read the font dictionary `dict`.
    pub(crate) fn read(document: &Document, dict: &Dict) -> Result<Self, GlyphError> {
        let base = dict
            .get("BaseFont")
            .and_then(Value::as_name)
            .unwrap_or("")
            .to_string();
        let subtype = dict.get("Subtype").and_then(Value::as_name).unwrap_or("");
        let metrics = if subtype == "Type0" {
            composite_metrics(document, dict, &base)?
        } else {
            simple_metrics(document, dict, subtype == "Type3")?
        };
        let to_unicode = match dict.get("ToUnicode") {
            Some(reference @ Value::Ref(..)) => {
                Some(UnicodeMap::parse(&document.stream_of(reference)?)?)
            }
            _ => None,
        };
        Ok(Self {
            name: strip_subset_tag(&base).to_string(),
            metrics,
            to_unicode,
        })
    }

    /// Whether the font writes top to bottom (`Identity-V`).
    pub(crate) fn vertical(&self) -> bool {
        matches!(self.metrics, Metrics::Composite { vertical: true, .. })
    }

    /// The codes a shown string holds.
    pub(crate) fn codes(&self, bytes: &[u8]) -> Vec<Code> {
        match self.metrics {
            Metrics::Simple { .. } => bytes
                .iter()
                .map(|byte| Code {
                    value: u32::from(*byte),
                    length: 1,
                })
                .collect(),
            Metrics::Composite { .. } => bytes
                .chunks(2)
                .map(|pair| Code {
                    value: pair
                        .iter()
                        .fold(0_u32, |code, byte| code << 8 | u32::from(*byte)),
                    length: 2,
                })
                .collect(),
        }
    }

    /// The horizontal advance of `code` in text space units (before the
    /// font size is applied).
    pub(crate) fn width(&self, code: &Code) -> f64 {
        match &self.metrics {
            Metrics::Simple {
                first_char,
                widths,
                missing,
                scale,
            } => {
                let width = code
                    .value
                    .checked_sub(*first_char)
                    .and_then(|index| widths.get(index as usize))
                    .copied()
                    .unwrap_or(*missing);
                width * scale
            }
            Metrics::Composite {
                widths,
                default_width,
                ..
            } => widths.get(&code.value).copied().unwrap_or(*default_width) / 1000.0,
        }
    }

    /// For a vertical font: the vertical advance `w1y` and the position
    /// vector `(vx, vy)` from the glyph's horizontal origin to its
    /// vertical origin, in text space units.
    pub(crate) fn vertical_metrics(&self, code: &Code) -> (f64, f64, f64) {
        match &self.metrics {
            Metrics::Composite {
                vertical_metrics,
                default_vertical,
                ..
            } => match vertical_metrics.get(&code.value) {
                Some([w1, vx, vy]) => (w1 / 1000.0, vx / 1000.0, vy / 1000.0),
                None => (
                    default_vertical[1] / 1000.0,
                    self.width(code) / 2.0,
                    default_vertical[0] / 1000.0,
                ),
            },
            Metrics::Simple { .. } => (0.0, 0.0, 0.0),
        }
    }

    /// The text `code` reads as: the `ToUnicode` map's answer, or for a
    /// simple font without one, the byte read as Latin-1; empty when
    /// neither says.
    pub(crate) fn text(&self, code: &Code) -> String {
        if let Some(text) = self
            .to_unicode
            .as_ref()
            .and_then(|map| map.get(code.length, code.value))
        {
            return text.to_string();
        }
        match self.metrics {
            Metrics::Simple { .. } if self.to_unicode.is_none() => char::from_u32(code.value)
                .map(String::from)
                .unwrap_or_default(),
            _ => String::new(),
        }
    }
}

fn simple_metrics(document: &Document, dict: &Dict, type3: bool) -> Result<Metrics, GlyphError> {
    let first_char = dict
        .get("FirstChar")
        .map(|v| document.resolve(v))
        .transpose()?
        .and_then(|v| v.as_num())
        .unwrap_or(0.0);
    let widths = match dict.get("Widths") {
        Some(value) => document.numbers(value)?,
        None => Vec::new(),
    };
    let missing = document
        .dict(dict.get("FontDescriptor"))?
        .and_then(|descriptor| descriptor.get("MissingWidth").and_then(Value::as_num))
        .unwrap_or(0.0);
    let scale = if type3 {
        match dict.get("FontMatrix") {
            Some(matrix) => document.numbers(matrix)?.first().copied().unwrap_or(0.001),
            None => 0.001,
        }
    } else {
        0.001
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Ok(Metrics::Simple {
        first_char: first_char.max(0.0) as u32,
        widths,
        missing,
        scale,
    })
}

fn composite_metrics(document: &Document, dict: &Dict, base: &str) -> Result<Metrics, GlyphError> {
    let encoding = dict
        .get("Encoding")
        .and_then(Value::as_name)
        .unwrap_or("(embedded CMap)")
        .to_string();
    let vertical = match encoding.as_str() {
        "Identity-H" => false,
        "Identity-V" => true,
        _ => {
            return Err(GlyphError::UnsupportedEncoding {
                font: base.to_string(),
                encoding,
            });
        }
    };
    let descendant = match dict.get("DescendantFonts") {
        Some(value) => document
            .resolve(value)?
            .as_array()
            .and_then(|items| items.first().cloned()),
        None => None,
    };
    let cid_font = document
        .dict(descendant.as_ref())?
        .ok_or_else(|| GlyphError::Malformed {
            what: format!("font {base}: no descendant CID font"),
        })?;
    let default_width = cid_font.get("DW").and_then(Value::as_num).unwrap_or(1000.0);
    let widths = match cid_font.get("W") {
        Some(value) => width_array(document, value, 1)?
            .into_iter()
            .map(|(cid, values)| (cid, values[0]))
            .collect(),
        None => BTreeMap::new(),
    };
    let vertical_metrics = match cid_font.get("W2") {
        Some(value) => width_array(document, value, 3)?
            .into_iter()
            .map(|(cid, values)| (cid, [values[0], values[1], values[2]]))
            .collect(),
        None => BTreeMap::new(),
    };
    let default_vertical = match cid_font.get("DW2") {
        Some(value) => match document.numbers(value)?.as_slice() {
            [vy, w1] => [*vy, *w1],
            _ => DEFAULT_DW2,
        },
        None => DEFAULT_DW2,
    };
    Ok(Metrics::Composite {
        widths,
        default_width,
        vertical_metrics,
        default_vertical,
        vertical,
    })
}

/// A `/W` (`per` = 1) or `/W2` (`per` = 3) array: CID to its values.
/// Both forms are read, `c [v v ...]` and `c_first c_last v...`.
fn width_array(
    document: &Document,
    value: &Value,
    per: usize,
) -> Result<BTreeMap<u32, Vec<f64>>, GlyphError> {
    let array = document.resolve(value)?;
    let items = array.as_array().ok_or_else(|| GlyphError::Malformed {
        what: "a /W array that is not an array".to_string(),
    })?;
    let malformed = || GlyphError::Malformed {
        what: "a /W or /W2 array".to_string(),
    };
    let mut out = BTreeMap::new();
    let mut index = 0;
    while index < items.len() {
        let first = document
            .resolve(&items[index])?
            .as_num()
            .ok_or_else(malformed)?;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let first = first.max(0.0) as u32;
        match items
            .get(index + 1)
            .map(|v| document.resolve(v))
            .transpose()?
        {
            Some(Value::Array(list)) => {
                let numbers: Vec<f64> = list.iter().filter_map(Value::as_num).collect();
                for (offset, chunk) in numbers.chunks(per).enumerate() {
                    if chunk.len() == per {
                        #[allow(clippy::cast_possible_truncation)]
                        out.insert(first + offset as u32, chunk.to_vec());
                    }
                }
                index += 2;
            }
            Some(Value::Num(last)) => {
                let values: Vec<f64> = items
                    .get(index + 2..index + 2 + per)
                    .ok_or_else(malformed)?
                    .iter()
                    .map(|v| document.resolve(v).map(|v| v.as_num()))
                    .collect::<Result<Option<Vec<f64>>, GlyphError>>()?
                    .ok_or_else(malformed)?;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let last = last.max(0.0) as u32;
                for cid in first..=last {
                    out.insert(cid, values.clone());
                }
                index += 2 + per;
            }
            _ => return Err(malformed()),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::strip_subset_tag;

    #[test]
    fn only_a_six_capital_tag_is_stripped() {
        assert_eq!(strip_subset_tag("AAAAAC+Calibri-Bold"), "Calibri-Bold");
        assert_eq!(strip_subset_tag("Calibri-Bold"), "Calibri-Bold");
        assert_eq!(strip_subset_tag("ABC+Font"), "ABC+Font");
        assert_eq!(strip_subset_tag("AbCDEF+Font"), "AbCDEF+Font");
    }
}
