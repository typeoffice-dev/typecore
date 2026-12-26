//! The workbook a chart's data lives in, read from the chart itself: every string and
//! number reference (`c:strRef`, `c:numRef`) names its cells with a formula
//! (`Sheet1!$B$2:$B$5`) and carries their values in its cache, so the cells follow from
//! the chart whatever kind of chart it is.

use std::collections::{BTreeMap, HashMap};

use quick_xml::Reader;
use quick_xml::events::Event;
use typecore_model::chart::formula::formula_range;
use typecore_model::parts::{CellValue, Sheet};
use typecore_ooxml::reference_text;

use crate::node::Prop;

/// One reference read from the chart: its formula, whether it holds numbers, and its
/// cached points by index.
#[derive(Default)]
struct Reference {
    formula: Option<String>,
    numeric: bool,
    points: Vec<(u32, String)>,
}

/// A numeric cache point whose authored value is not a finite number: the reference's formula
/// and the point's index.
pub struct NonFinite {
    formula: String,
    idx: u32,
}

/// Writes every non-finite point of a numeric cache under `value` as `0`, which is what Excel
/// caches for a cell holding `#NUM!` and the only spelling PowerPoint opens without asking to
/// repair the document, and returns where they were so the workbook cells can state the error.
pub fn zero_non_finite(value: &mut Prop) -> Vec<NonFinite> {
    let mut found = Vec::new();
    match value {
        Prop::Object(o) => {
            let formula = match o.get("f") {
                Some(Prop::String(f)) => Some(f.clone()),
                _ => None,
            };
            if let (Some(formula), Some(Prop::Object(cache))) = (formula, o.get_mut("numCache"))
                && let Some(Prop::List(points)) = cache.get_mut("pt")
            {
                for point in points {
                    let Prop::Object(p) = point else { continue };
                    let idx = match p.get("idx") {
                        Some(Prop::Number(n)) if *n >= 0.0 && n.fract() == 0.0 => *n as u32,
                        _ => continue,
                    };
                    let Some(Prop::String(v)) = p.get_mut("v") else {
                        continue;
                    };
                    if v.trim().parse::<f64>().is_ok_and(|n| !n.is_finite()) {
                        *v = "0".to_string();
                        found.push(NonFinite {
                            formula: formula.clone(),
                            idx,
                        });
                    }
                }
            }
            for v in o.values_mut() {
                found.extend(zero_non_finite(v));
            }
        }
        Prop::List(items) => {
            for v in items {
                found.extend(zero_non_finite(v));
            }
        }
        _ => {}
    }
    found
}

/// The cell the cached point `idx` of a reference starting at `start` stands for: `idx` rows
/// below it in a column, `idx` columns right of it in a row; `None` where that is past the last
/// row or column a 32-bit index names.
fn point_cell(start: (u32, u32), vertical: bool, idx: u32) -> Option<(u32, u32)> {
    if vertical {
        Some((start.0.checked_add(idx)?, start.1))
    } else {
        Some((start.0, start.1.checked_add(idx)?))
    }
}

/// States each of `points` in `sheets` as the number Excel cannot hold, which the workbook
/// writes as the error cell `#NUM!`.
pub fn mark_non_finite(sheets: &mut [Sheet], points: &[NonFinite]) {
    let mut place: HashMap<String, usize> = HashMap::new();
    for (i, sheet) in sheets.iter().enumerate() {
        place.entry(sheet.name.clone()).or_insert(i);
    }
    for p in points {
        let Some((name, start, end)) = formula_range(&p.formula) else {
            continue;
        };
        let Some(at) = point_cell(start, start.1 == end.1, p.idx) else {
            continue;
        };
        if let Some(sheet) = place.get(&name).and_then(|i| sheets.get_mut(*i))
            && let Some(cell) = sheet.cells.get_mut(&at)
        {
            *cell = CellValue::Number(f64::NAN);
        }
    }
}

/// The sheets a chart's references fill, in the order the chart first names them; empty
/// when the chart names no cells.
pub fn sheets(chart_xml: &str) -> Result<Vec<Sheet>, String> {
    let mut reader = Reader::from_str(chart_xml);
    let mut refs = Vec::new();
    let mut current: Option<Reference> = None;
    let mut point: Option<u32> = None;
    let mut text_of: Option<&'static str> = None;
    // The text of the open `c:f` or `c:v`, `None` until a piece of it is read: a reference is
    // its own event, so a text with references in it arrives in pieces.
    let mut text: Option<String> = None;
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Start(s) => {
                let name = s.name();
                let local = name.local_name();
                match local.as_ref() {
                    "strRef" | "numRef" => {
                        current = Some(Reference {
                            numeric: local.as_ref() == "numRef",
                            ..Reference::default()
                        });
                    }
                    "f" if current.is_some() => text_of = Some("f"),
                    "pt" if current.is_some() => {
                        point = s
                            .attributes()
                            .with_checks(false)
                            .flatten()
                            .find(|a| a.key.local_name().as_ref() == "idx")
                            .and_then(|a| a.value.parse().ok());
                    }
                    "v" if point.is_some() => text_of = Some("v"),
                    _ => {}
                }
            }
            Event::Text(t) if text_of.is_some() => {
                text.get_or_insert_with(String::new).push_str(&t);
            }
            Event::GeneralRef(r) if text_of.is_some() => {
                let piece = reference_text(&r)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("unknown entity reference &{};", &*r))?;
                text.get_or_insert_with(String::new).push_str(&piece);
            }
            Event::End(e) => {
                let name = e.name();
                match name.local_name().as_ref() {
                    "strRef" | "numRef" => refs.extend(current.take()),
                    "f" | "v" => {
                        if let Some(text) = text.take() {
                            match (text_of, current.as_mut()) {
                                (Some("f"), Some(r)) => r.formula = Some(text),
                                (Some("v"), Some(r)) => {
                                    if let Some(idx) = point {
                                        r.points.push((idx, text));
                                    }
                                }
                                _ => {}
                            }
                        }
                        text_of = None;
                    }
                    "pt" => point = None,
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let mut sheets: Vec<Sheet> = Vec::new();
    // Where each sheet stands in `sheets`, by its name.
    let mut place: HashMap<String, usize> = HashMap::new();
    for r in refs {
        let Some(formula) = r.formula else { continue };
        let (name, start, end) =
            formula_range(&formula).ok_or_else(|| format!("{formula:?} is not a cell range"))?;
        let at = *place.entry(name).or_insert_with_key(|name| {
            sheets.push(Sheet {
                name: name.clone(),
                cells: BTreeMap::new(),
            });
            sheets.len() - 1
        });
        let vertical = start.1 == end.1;
        for (idx, value) in r.points {
            let position = point_cell(start, vertical, idx).ok_or_else(|| {
                format!("{formula:?}: the cached point {idx} lies past the last cell a sheet names")
            })?;
            let value = match (r.numeric, value.parse::<f64>()) {
                (true, Ok(n)) => CellValue::Number(n),
                _ => CellValue::Text(value),
            };
            sheets[at].cells.insert(position, value);
        }
    }
    Ok(sheets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::object;

    #[test]
    fn a_non_finite_cache_point_is_zero_and_its_cell_states_the_error() {
        let point =
            |idx: f64, v: &str| object([("idx", Prop::Number(idx)), ("v", Prop::String(v.into()))]);
        let mut value = object([(
            "numRef",
            object([
                ("f", Prop::String("Sheet1!$B$2:$B$5".into())),
                (
                    "numCache",
                    object([(
                        "pt",
                        Prop::List(vec![
                            point(0.0, "10"),
                            point(1.0, "Infinity"),
                            point(2.0, "NaN"),
                            point(3.0, "-Infinity"),
                        ]),
                    )]),
                ),
            ]),
        )]);
        let found = zero_non_finite(&mut value);
        assert_eq!(found.len(), 3);
        let Prop::Object(o) = &value else { panic!() };
        let Prop::Object(r) = &o["numRef"] else {
            panic!()
        };
        let Prop::Object(c) = &r["numCache"] else {
            panic!()
        };
        let Prop::List(points) = &c["pt"] else {
            panic!()
        };
        let texts: Vec<_> = points
            .iter()
            .map(|p| match p {
                Prop::Object(p) => p["v"].clone(),
                _ => panic!(),
            })
            .collect();
        assert_eq!(texts, ["10", "0", "0", "0"].map(|t| Prop::String(t.into())));
        let mut sheets = vec![Sheet {
            name: "Sheet1".into(),
            cells: (1..5).map(|r| ((r, 1), CellValue::Number(0.0))).collect(),
        }];
        mark_non_finite(&mut sheets, &found);
        let cells = &sheets[0].cells;
        assert_eq!(cells[&(1, 1)], CellValue::Number(0.0));
        for r in 2..5 {
            assert!(matches!(cells[&(r, 1)], CellValue::Number(n) if n.is_nan()));
        }
    }

    #[test]
    fn a_series_fills_its_name_categories_and_values() {
        let xml = r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:ser>
            <c:tx><c:strRef><c:f>Sheet1!$B$1</c:f><c:strCache><c:pt idx="0"><c:v>매출</c:v></c:pt></c:strCache></c:strRef></c:tx>
            <c:cat><c:strRef><c:f>Sheet1!$A$2:$A$3</c:f><c:strCache><c:pt idx="0"><c:v>Q1</c:v></c:pt><c:pt idx="1"><c:v>Q2</c:v></c:pt></c:strCache></c:strRef></c:cat>
            <c:val><c:numRef><c:f>Sheet1!$B$2:$B$3</c:f><c:numCache><c:pt idx="0"><c:v>10</c:v></c:pt><c:pt idx="1"><c:v>12.5</c:v></c:pt></c:numCache></c:numRef></c:val>
            </c:ser></c:chartSpace>"#;
        let sheets = sheets(xml).unwrap();
        assert_eq!(sheets.len(), 1);
        let cells = &sheets[0].cells;
        assert_eq!(cells[&(0, 1)], CellValue::Text("매출".into()));
        assert_eq!(cells[&(2, 0)], CellValue::Text("Q2".into()));
        assert_eq!(cells[&(2, 1)], CellValue::Number(12.5));
    }

    #[test]
    fn a_formula_and_a_value_with_references_are_read_whole() {
        let xml = r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart">
            <c:strRef><c:f>'R&amp;D'!$A$1:$A$2</c:f><c:strCache><c:pt idx="1"><c:v>A &lt; B &amp; C</c:v></c:pt></c:strCache></c:strRef>
            </c:chartSpace>"#;
        let sheets = sheets(xml).unwrap();
        assert_eq!(sheets.len(), 1);
        assert_eq!(sheets[0].name, "R&D");
        assert_eq!(
            sheets[0].cells[&(1, 0)],
            CellValue::Text("A < B & C".into())
        );
    }

    #[test]
    fn a_cache_point_past_the_last_cell_is_refused_not_added() {
        let chart = |range: &str, idx: &str| {
            format!(
                r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:numRef><c:f>{range}</c:f><c:numCache><c:pt idx="{idx}"><c:v>1</c:v></c:pt></c:numCache></c:numRef></c:chartSpace>"#
            )
        };
        for (range, idx) in [
            ("Sheet1!$B$2:$B$5", "4294967295"),
            ("Sheet1!$B$2:$D$2", "4294967295"),
            ("Sheet1!$B$4294967295", "2"),
            ("Sheet1!$XFD$2:$XFD$5", "4294967295"),
        ] {
            let found = sheets(&chart(range, idx));
            assert!(found.is_err(), "{range} idx {idx}: {found:?}");
        }
        assert_eq!(
            sheets(&chart("Sheet1!$B$4294967295", "0")).unwrap()[0]
                .cells
                .len(),
            1
        );
    }

    #[test]
    fn a_non_finite_point_past_the_last_cell_marks_no_cell() {
        let mut sheets = vec![Sheet {
            name: "Sheet1".into(),
            cells: (1..5).map(|r| ((r, 1), CellValue::Number(0.0))).collect(),
        }];
        let before = sheets[0].cells.clone();
        for (formula, idx) in [
            ("Sheet1!$B$2:$B$5", u32::MAX),
            ("Sheet1!$B$2:$D$2", u32::MAX),
            ("Sheet1!$B$4294967295", 2),
        ] {
            mark_non_finite(
                &mut sheets,
                &[NonFinite {
                    formula: formula.into(),
                    idx,
                }],
            );
        }
        assert_eq!(sheets[0].cells, before);
    }
}
