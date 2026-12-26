//! Excel workbooks (`.xlsx`, `.xlsm`) read with `zip` and `quick-xml`: the workbook part's
//! sheets, defined names and date system, its relationships, the shared strings (a rich
//! string's runs joined, its phonetic runs left out), the cell formats' number formats (which
//! say whether a number is a date) and every sheet's cells. A formula cell is read as the
//! value it stored; nothing is calculated.

use std::collections::BTreeMap;
use std::sync::Arc;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use typecore_ooxml::{attribute_value, reference_text};

use crate::cell::parse_cell;
use crate::format::{is_date_format, serial_of_iso};
use crate::limits::{DataLimits, Entries, Limit, TextBudget, UnzipError, exceeded};
use crate::{Cell, DataError, DefinedName, Sheet, Workbook};

const OFFICE_DOCUMENT: &str = "/officeDocument";
const SHARED_STRINGS: &str = "/sharedStrings";
const STYLES: &str = "/styles";

fn unzip(e: UnzipError) -> DataError {
    match e {
        UnzipError::Zip(m) => DataError::format(format!("the workbook is not a ZIP package: {m}")),
        UnzipError::Limit(l) => DataError::Limit(l),
    }
}

fn xml(part: &str, e: impl std::fmt::Display) -> DataError {
    DataError::format(format!("{part}: {e}"))
}

/// The value of the attribute `local` of `e`, its references resolved; with `prefixed`, only
/// a prefixed one (`r:id`).
fn attr(e: &BytesStart<'_>, local: &str, prefixed: bool) -> Option<String> {
    e.attributes().with_checks(false).flatten().find_map(|a| {
        (a.key.local_name().as_ref() == local && a.key.prefix().is_some() == prefixed)
            .then(|| attribute_value(&a).ok().map(|v| v.into_owned()))
            .flatten()
    })
}

/// (Id, Type, Target) of every relationship of a relationships part.
fn relationships(part: &str, bytes: &[u8]) -> Result<Vec<(String, String, String)>, DataError> {
    let mut reader = Reader::from_reader(bytes);
    let mut buf = Vec::new();
    let mut out = Vec::new();
    loop {
        match reader.read_event_into(&mut buf).map_err(|e| xml(part, e))? {
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == "Relationship" => {
                out.push((
                    attr(&e, "Id", false).unwrap_or_default(),
                    attr(&e, "Type", false).unwrap_or_default(),
                    attr(&e, "Target", false).unwrap_or_default(),
                ));
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
}

/// The part a relationship of the part in `dir` targets.
fn resolve(dir: &str, target: &str) -> String {
    let joined = match target.strip_prefix('/') {
        Some(absolute) => absolute.to_string(),
        None if dir.is_empty() => target.to_string(),
        None => format!("{dir}/{target}"),
    };
    let mut parts: Vec<&str> = Vec::new();
    for seg in joined.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

/// The relationships part of `part`.
fn rels_of(part: &str) -> String {
    match part.rsplit_once('/') {
        Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
        None => format!("_rels/{part}.rels"),
    }
}

/// Appends a text event or a reference to `out`.
fn text(part: &str, event: &Event<'_>, out: &mut String) -> Result<(), DataError> {
    match event {
        Event::Text(t) => out.push_str(&t.xml10_content()),
        Event::CData(t) => out.push_str(t),
        Event::GeneralRef(r) => {
            let piece = reference_text(r)
                .map_err(|e| xml(part, e))?
                .ok_or_else(|| xml(part, format!("unknown entity reference &{};", &**r)))?;
            out.push_str(&piece);
        }
        _ => {}
    }
    Ok(())
}

/// The sheets (name, relationship ID), the defined names and the date system of a workbook
/// part.
type Book = (Vec<(String, String)>, Vec<DefinedName>, bool);

fn book(part: &str, bytes: &[u8]) -> Result<Book, DataError> {
    let mut reader = Reader::from_reader(bytes);
    let mut buf = Vec::new();
    let mut sheets = Vec::new();
    let mut names = Vec::new();
    let mut date1904 = false;
    let mut name: Option<(String, Option<usize>, String)> = None;
    loop {
        let event = reader.read_event_into(&mut buf).map_err(|e| xml(part, e))?;
        match &event {
            Event::Start(e) | Event::Empty(e) => match e.local_name().as_ref() {
                "workbookPr" => {
                    date1904 = matches!(attr(e, "date1904", false).as_deref(), Some("1" | "true"));
                }
                "sheet" => {
                    if let (Some(n), Some(id)) = (attr(e, "name", false), attr(e, "id", true)) {
                        sheets.push((n, id));
                    }
                }
                "definedName" if matches!(event, Event::Start(_)) => {
                    let sheet = attr(e, "localSheetId", false).and_then(|s| s.parse().ok());
                    name = attr(e, "name", false).map(|n| (n, sheet, String::new()));
                }
                _ => {}
            },
            Event::End(e) if e.local_name().as_ref() == "definedName" => {
                if let Some((name, sheet, formula)) = name.take() {
                    names.push(DefinedName {
                        name,
                        sheet,
                        formula,
                    });
                }
            }
            Event::Eof => break,
            other => {
                if let Some((_, _, formula)) = &mut name {
                    text(part, other, formula)?;
                }
            }
        }
        buf.clear();
    }
    Ok((sheets, names, date1904))
}

/// The shared strings: each item's text, a rich item's runs joined, phonetic runs left out.
fn shared_strings(part: &str, bytes: &[u8]) -> Result<Vec<String>, DataError> {
    let mut reader = Reader::from_reader(bytes);
    let mut buf = Vec::new();
    let mut out = Vec::new();
    let mut item: Option<String> = None;
    let mut in_text = false;
    let mut phonetic = 0usize;
    loop {
        let event = reader.read_event_into(&mut buf).map_err(|e| xml(part, e))?;
        match &event {
            Event::Start(e) => match e.local_name().as_ref() {
                "si" => item = Some(String::new()),
                "t" => in_text = true,
                "rPh" => phonetic += 1,
                _ => {}
            },
            Event::Empty(e) if e.local_name().as_ref() == "si" => out.push(String::new()),
            Event::End(e) => match e.local_name().as_ref() {
                "si" => out.extend(item.take()),
                "t" => in_text = false,
                "rPh" => phonetic = phonetic.saturating_sub(1),
                _ => {}
            },
            Event::Eof => break,
            other if in_text && phonetic == 0 => {
                if let Some(item) = &mut item {
                    text(part, other, item)?;
                }
            }
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
}

/// The number format IDs Excel builds in that write dates and times ([ISO/IEC 29500-1]
/// 18.8.30, and the East Asian ones 27 to 36 and 50 to 58).
fn builtin_date(id: u32) -> bool {
    matches!(id, 14..=22 | 27..=36 | 45..=47 | 50..=58)
}

/// For each cell format (`cellXfs/xf`, by index), whether its number format writes a date.
fn date_formats(part: &str, bytes: &[u8]) -> Result<Vec<bool>, DataError> {
    let mut reader = Reader::from_reader(bytes);
    let mut buf = Vec::new();
    let mut custom: BTreeMap<u32, bool> = BTreeMap::new();
    let mut xfs: Vec<u32> = Vec::new();
    let mut in_cell_xfs = false;
    loop {
        match reader.read_event_into(&mut buf).map_err(|e| xml(part, e))? {
            Event::Start(e) | Event::Empty(e) => match e.local_name().as_ref() {
                "numFmt" => {
                    if let (Some(id), Some(code)) = (
                        attr(&e, "numFmtId", false).and_then(|i| i.parse().ok()),
                        attr(&e, "formatCode", false),
                    ) {
                        custom.insert(id, is_date_format(&code));
                    }
                }
                "cellXfs" => in_cell_xfs = true,
                "xf" if in_cell_xfs => {
                    xfs.push(
                        attr(&e, "numFmtId", false)
                            .and_then(|i| i.parse().ok())
                            .unwrap_or(0),
                    );
                }
                _ => {}
            },
            Event::End(e) if e.local_name().as_ref() == "cellXfs" => in_cell_xfs = false,
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(xfs
        .into_iter()
        .map(|id| custom.get(&id).copied().unwrap_or_else(|| builtin_date(id)))
        .collect())
}

/// What a sheet's cells are read with.
struct Context<'c> {
    strings: &'c [Arc<str>],
    dates: &'c [bool],
    date1904: bool,
    limits: &'c DataLimits,
}

/// One `c` element as read.
#[derive(Default)]
struct Raw {
    at: Option<(u32, u32)>,
    kind: Option<String>,
    style: usize,
    value: Option<String>,
    inline: Option<String>,
    formula: bool,
}

impl Raw {
    fn cell(self, part: &str, cx: &Context<'_>) -> Result<Option<Cell>, DataError> {
        let number = |v: &str| {
            v.trim()
                .parse::<f64>()
                .map_err(|_| xml(part, format!("{v:?} is not a number")))
        };
        Ok(match (self.kind.as_deref().unwrap_or("n"), self.value) {
            ("s", Some(v)) => {
                let i: usize = v
                    .trim()
                    .parse()
                    .map_err(|_| xml(part, format!("{v:?} is not a shared string index")))?;
                Some(Cell::Text(cx.strings.get(i).cloned().ok_or_else(|| {
                    xml(part, format!("shared string {i} is not in the workbook"))
                })?))
            }
            ("inlineStr", _) => self.inline.map(|t| Cell::Text(t.into())),
            ("str", Some(v)) => Some(Cell::Text(v.into())),
            ("b", Some(v)) => Some(Cell::Bool(matches!(v.trim(), "1" | "true"))),
            ("e", Some(v)) => Some(Cell::Error(v)),
            ("d", Some(v)) => Some(match serial_of_iso(v.trim(), cx.date1904) {
                Some(serial) => Cell::Date(serial),
                None => Cell::Text(v.into()),
            }),
            ("n", Some(v)) => {
                let n = number(&v)?;
                Some(if cx.dates.get(self.style).copied().unwrap_or(false) {
                    Cell::Date(n)
                } else {
                    Cell::Number(n)
                })
            }
            (_, None) if self.formula => Some(Cell::NoValue),
            (_, None) => None,
            (other, Some(_)) => {
                return Err(xml(part, format!("cell type {other:?} is not a cell type")));
            }
        })
    }
}

/// A sheet part's cells; `count` adds them to the cells read so far and `text` their text.
fn sheet_cells(
    part: &str,
    bytes: &[u8],
    cx: &Context<'_>,
    count: &mut u64,
    text_budget: &mut TextBudget,
) -> Result<BTreeMap<(u32, u32), Cell>, DataError> {
    let mut reader = Reader::from_reader(bytes);
    let mut buf = Vec::new();
    let mut cells = BTreeMap::new();
    let mut row: u32 = 0;
    let mut next_row: u32 = 0;
    let mut next_col: u32 = 0;
    let mut raw: Option<Raw> = None;
    // The element whose text is read: `v`, or `t` inside `is`.
    let mut reading: Option<&'static str> = None;
    let mut in_inline = false;
    let mut in_phonetic = 0usize;
    loop {
        let event = reader.read_event_into(&mut buf).map_err(|e| xml(part, e))?;
        let empty = matches!(event, Event::Empty(_));
        match &event {
            Event::Start(e) | Event::Empty(e) => match e.local_name().as_ref() {
                "row" => {
                    row = attr(e, "r", false)
                        .and_then(|r| r.parse::<u32>().ok())
                        .and_then(|r| r.checked_sub(1))
                        .unwrap_or(next_row);
                    next_row = row + 1;
                    next_col = 0;
                }
                "c" => {
                    let at = match attr(e, "r", false) {
                        Some(r) => parse_cell(&r)
                            .ok_or_else(|| xml(part, format!("{r:?} is not a cell")))?,
                        None => (row, next_col),
                    };
                    if empty {
                        // A cell with no content holds a format alone.
                        next_col = at.1 + 1;
                    } else {
                        raw = Some(Raw {
                            at: Some(at),
                            kind: attr(e, "t", false),
                            style: attr(e, "s", false)
                                .and_then(|s| s.parse().ok())
                                .unwrap_or(0),
                            ..Raw::default()
                        });
                    }
                }
                "v" if !empty => {
                    reading = Some("v");
                    if let Some(c) = &mut raw {
                        c.value = Some(String::new());
                    }
                }
                "f" => {
                    if let Some(c) = &mut raw {
                        c.formula = true;
                    }
                }
                "is" if !empty => {
                    in_inline = true;
                    if let Some(c) = &mut raw {
                        c.inline = Some(String::new());
                    }
                }
                "rPh" if !empty => in_phonetic += 1,
                "t" if in_inline && !empty => reading = Some("t"),
                _ => {}
            },
            Event::End(e) => match e.local_name().as_ref() {
                "v" | "t" => reading = None,
                "is" => in_inline = false,
                "rPh" => in_phonetic = in_phonetic.saturating_sub(1),
                "c" => {
                    if let Some(c) = raw.take() {
                        let at = c.at.unwrap_or((row, next_col));
                        next_col = at.1 + 1;
                        if let Some(cell) = c.cell(part, cx)? {
                            *count += 1;
                            if *count > cx.limits.cells {
                                return Err(DataError::Limit(exceeded(
                                    Limit::Cells,
                                    None,
                                    cx.limits.cells,
                                )));
                            }
                            match &cell {
                                Cell::Text(t) => text_budget.take(t.len()),
                                Cell::Error(e) => text_budget.take(e.len()),
                                _ => Ok(()),
                            }
                            .map_err(DataError::Limit)?;
                            cells.insert(at, cell);
                        }
                    }
                }
                _ => {}
            },
            Event::Eof => break,
            other => {
                if let (Some(which), Some(c)) = (reading, &mut raw) {
                    let target = match which {
                        "v" => c.value.as_mut(),
                        _ if in_phonetic == 0 => c.inline.as_mut(),
                        _ => None,
                    };
                    if let Some(target) = target {
                        text(part, other, target)?;
                    }
                }
            }
        }
        buf.clear();
    }
    Ok(cells)
}

pub(crate) fn read(bytes: &[u8], limits: &DataLimits) -> Result<Workbook, DataError> {
    let mut entries = Entries::open(bytes, limits).map_err(unzip)?;
    let mut entry = |name: &str| entries.get(name).map_err(unzip);
    let root = match entry("_rels/.rels")? {
        Some(rels) => relationships("_rels/.rels", &rels)?
            .into_iter()
            .find(|(_, ty, _)| ty.ends_with(OFFICE_DOCUMENT))
            .map(|(_, _, target)| resolve("", &target)),
        None => None,
    };
    let book_name = root.unwrap_or_else(|| "xl/workbook.xml".to_string());
    let book_bytes = entry(&book_name)?.ok_or_else(|| {
        DataError::format(format!("the workbook has no workbook part {book_name}"))
    })?;
    let (sheets, names, date1904) = book(&book_name, &book_bytes)?;
    let dir = book_name
        .rsplit_once('/')
        .map_or("", |(d, _)| d)
        .to_string();
    let rels_name = rels_of(&book_name);
    let rels = match entry(&rels_name)? {
        Some(r) => relationships(&rels_name, &r)?,
        None => Vec::new(),
    };
    let target_of = |kind: &str| {
        rels.iter()
            .find(|(_, ty, _)| ty.ends_with(kind))
            .map(|(_, _, t)| resolve(&dir, t))
    };
    let strings = match target_of(SHARED_STRINGS) {
        Some(part) => match entry(&part)? {
            Some(b) => shared_strings(&part, &b)?
                .into_iter()
                .map(Arc::from)
                .collect(),
            None => Vec::new(),
        },
        None => Vec::new(),
    };
    let dates = match target_of(STYLES) {
        Some(part) => match entry(&part)? {
            Some(b) => date_formats(&part, &b)?,
            None => Vec::new(),
        },
        None => Vec::new(),
    };
    let targets: BTreeMap<&str, String> = rels
        .iter()
        .map(|(id, _, t)| (id.as_str(), resolve(&dir, t)))
        .collect();
    let cx = Context {
        strings: &strings,
        dates: &dates,
        date1904,
        limits,
    };
    let mut count = 0;
    let mut text_budget = TextBudget::new(limits);
    let mut out = Vec::new();
    for (name, id) in sheets {
        let part = targets
            .get(id.as_str())
            .ok_or_else(|| DataError::format(format!("sheet {name:?} names no part ({id})")))?;
        let bytes = entry(part)?
            .ok_or_else(|| DataError::format(format!("sheet {name:?}: no part {part}")))?;
        let cells = sheet_cells(part, &bytes, &cx, &mut count, &mut text_budget)?;
        out.push(Sheet { name, cells });
    }
    Ok(Workbook {
        sheets: out,
        names,
        date1904,
    })
}
