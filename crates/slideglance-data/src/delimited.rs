//! CSV and TSV files (`csv`), decoded by their BOM (UTF-8, UTF-16), else by the reference's
//! `encoding` option (`encoding_rs`), else as UTF-8. Nothing is guessed: bytes that do not
//! decode in that encoding are refused, since a guess could read the same file two ways.
//!
//! A field is a number when it is written as one (`12`, `-3.5`, `1e3`), `TRUE` or `FALSE`
//! (in any case) is a truth value, an empty field is no cell, and every other field is text,
//! as Excel opens a CSV.

use std::borrow::Cow;
use std::collections::BTreeMap;

use encoding_rs::{Encoding, UTF_8};

use crate::limits::{DataLimits, Limit, TextBudget, exceeded};
use crate::{Cell, DataError, Sheet, Workbook, sheet_of_file};

/// The text of `bytes`: by the BOM, else by `label`, else UTF-8.
fn decode<'b>(bytes: &'b [u8], label: Option<&str>) -> Result<Cow<'b, str>, DataError> {
    let (encoding, body) = match Encoding::for_bom(bytes) {
        Some((encoding, bom)) => (encoding, &bytes[bom..]),
        None => match label {
            Some(label) => {
                let encoding = Encoding::for_label(label.trim().as_bytes()).ok_or_else(|| {
                    DataError::Encoding {
                        message: format!(
                            "{label:?} is not an encoding: write a WHATWG label such as \"euc-kr\", \"shift_jis\" or \"gb18030\""
                        ),
                    }
                })?;
                (encoding, bytes)
            }
            None => (UTF_8, bytes),
        },
    };
    let decoded = encoding.decode_without_bom_handling_and_without_replacement(body);
    decoded.ok_or_else(|| DataError::Encoding {
        message: match label {
            Some(label) if Encoding::for_bom(bytes).is_none() => {
                format!("the file does not decode as {label}")
            }
            _ if encoding == UTF_8 => {
                "the file is not UTF-8 and has no BOM: name its encoding with the `encoding` option"
                    .to_string()
            }
            _ => format!("the file does not decode as {}", encoding.name()),
        },
    })
}

/// A field as a cell: a number, a truth value or text; `None` for an empty field.
fn field(text: &str) -> Option<Cell> {
    if text.is_empty() {
        return None;
    }
    if text.eq_ignore_ascii_case("true") {
        return Some(Cell::Bool(true));
    }
    if text.eq_ignore_ascii_case("false") {
        return Some(Cell::Bool(false));
    }
    if is_number(text)
        && let Ok(n) = text.parse::<f64>()
        && n.is_finite()
    {
        return Some(Cell::Number(n));
    }
    Some(Cell::Text(text.into()))
}

/// Whether `text` is a decimal number: a sign, digits with a point, an exponent.
fn is_number(text: &str) -> bool {
    let b = text.as_bytes();
    let mut i = 0;
    if matches!(b.first(), Some(b'+' | b'-')) {
        i += 1;
    }
    let int = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    i += int;
    let mut frac = 0;
    if b.get(i) == Some(&b'.') {
        i += 1;
        frac = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        i += frac;
    }
    if int + frac == 0 {
        return false;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let exp = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        if exp == 0 {
            return false;
        }
        i += exp;
    }
    i == b.len()
}

pub(crate) fn read(
    path: &str,
    bytes: &[u8],
    delimiter: u8,
    encoding: Option<&str>,
    limits: &DataLimits,
) -> Result<Workbook, DataError> {
    let text = decode(bytes, encoding)?;
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter)
        .from_reader(text.as_bytes());
    let mut cells = BTreeMap::new();
    let mut count: u64 = 0;
    let mut text_budget = TextBudget::new(limits);
    for (row, record) in reader.records().enumerate() {
        let record = record.map_err(|e| DataError::format(format!("{path}: {e}")))?;
        count += record.len() as u64;
        if count > limits.cells {
            return Err(DataError::Limit(exceeded(Limit::Cells, None, limits.cells)));
        }
        let row = u32::try_from(row).map_err(|_| DataError::format("too many rows"))?;
        for (col, text) in record.iter().enumerate() {
            if let Some(cell) = field(text) {
                if let Cell::Text(t) = &cell {
                    text_budget.take(t.len()).map_err(DataError::Limit)?;
                }
                cells.insert((row, col as u32), cell);
            }
        }
    }
    Ok(Workbook {
        sheets: vec![Sheet {
            name: sheet_of_file(path),
            cells,
        }],
        names: Vec::new(),
        date1904: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DataLimits;

    fn sheet(bytes: &[u8], encoding: Option<&str>) -> Result<Sheet, DataError> {
        read(
            "data/지역.csv",
            bytes,
            b',',
            encoding,
            &DataLimits::default(),
        )
        .map(|mut w| w.sheets.remove(0))
    }

    #[test]
    fn fields_are_numbers_truth_values_or_text_and_an_empty_field_is_no_cell() {
        let s = sheet(
            "지역,매출,흑자\n서울,12.5,TRUE\n부산,,false\n\"대구, 경북\",1e3,x\n".as_bytes(),
            None,
        )
        .unwrap();
        assert_eq!(s.name, "지역");
        assert_eq!(s.get((1, 1)), Some(&Cell::Number(12.5)));
        assert_eq!(s.get((1, 2)), Some(&Cell::Bool(true)));
        assert_eq!(s.get((2, 1)), None);
        assert_eq!(s.get((2, 2)), Some(&Cell::Bool(false)));
        assert_eq!(s.get((3, 0)), Some(&Cell::Text("대구, 경북".into())));
        assert_eq!(s.get((3, 1)), Some(&Cell::Number(1000.0)));
        assert!(!is_number("1,000"));
        assert!(!is_number("."));
        assert!(!is_number("1e"));
    }

    #[test]
    fn the_bom_decides_the_encoding_then_the_option_then_utf_8() {
        let (euc, _, _) = encoding_rs::EUC_KR.encode("지역,비중\n서울,0.4\n");
        assert!(matches!(sheet(&euc, None), Err(DataError::Encoding { .. })));
        let s = sheet(&euc, Some("euc-kr")).unwrap();
        assert_eq!(s.get((0, 0)), Some(&Cell::Text("지역".into())));
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend_from_slice("지역\n".as_bytes());
        // The BOM is taken over the option.
        assert_eq!(
            sheet(&bom, Some("euc-kr")).unwrap().get((0, 0)),
            Some(&Cell::Text("지역".into()))
        );
        let mut utf16 = vec![0xFF, 0xFE];
        for u in "a,1\n".encode_utf16() {
            utf16.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(
            sheet(&utf16, None).unwrap().get((0, 1)),
            Some(&Cell::Number(1.0))
        );
        assert!(matches!(
            sheet(b"a", Some("klingon")),
            Err(DataError::Encoding { .. })
        ));
        // UTF-8 Korean read as EUC-KR does not decode.
        assert!(matches!(
            sheet("지역\n".as_bytes(), Some("euc-kr")),
            Err(DataError::Encoding { .. })
        ));
    }

    #[test]
    fn a_file_past_the_cell_bound_is_refused() {
        let limits = DataLimits {
            cells: 3,
            ..DataLimits::default()
        };
        let err = read("a.csv", b"1,2\n3,4\n", b',', None, &limits).unwrap_err();
        assert!(matches!(err, DataError::Limit(e) if e.limit == Limit::Cells));
    }
}
