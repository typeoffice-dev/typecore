//! Workbooks written for tests the way Excel writes them: shared strings (one rich, with a
//! phonetic run), inline strings, error and truth cells, date cells by a built-in and a custom
//! number format, formulas with and without a stored value, defined names and the 1904 date
//! system.

#![allow(dead_code)]

use std::io::{Cursor, Write};

/// One cell as a test writes it.
#[derive(Debug, Clone)]
pub enum C {
    Empty,
    N(f64),
    /// A shared string.
    S(String),
    /// A shared string written as two rich runs with a phonetic run between them.
    Rich(String, String),
    Inline(String),
    B(bool),
    E(String),
    /// A number in the built-in date format 14.
    Date(f64),
    /// A number in the custom format `yyyy"년"`.
    CustomDate(f64),
    /// A formula and the number it stored, if any.
    F(String, Option<f64>),
    /// A date as `t="d"` writes it.
    Iso(String),
}

pub fn s(text: &str) -> C {
    C::S(text.to_string())
}

pub struct SheetSpec {
    pub name: String,
    pub rows: Vec<Vec<C>>,
}

#[derive(Default)]
pub struct BookSpec {
    pub sheets: Vec<SheetSpec>,
    /// Name, the sheet index it belongs to, and what it stands for.
    pub names: Vec<(String, Option<usize>, String)>,
    pub date1904: bool,
}

pub fn sheet(name: &str, rows: Vec<Vec<C>>) -> SheetSpec {
    SheetSpec {
        name: name.to_string(),
        rows,
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn column(mut col: usize) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b'A' + (col % 26) as u8);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const DOC: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// The workbook `book` as an `.xlsx` package.
pub fn xlsx(book: &BookSpec) -> Vec<u8> {
    let mut strings: Vec<String> = Vec::new();
    // A text written twice is one shared string, as Excel writes it.
    let mut string = |xml: String| match strings.iter().position(|s| *s == xml) {
        Some(i) => i,
        None => {
            strings.push(xml);
            strings.len() - 1
        }
    };
    let mut sheets_xml = Vec::new();
    for spec in &book.sheets {
        let mut xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="{MAIN}"><sheetData>"#
        );
        for (r, row) in spec.rows.iter().enumerate() {
            xml.push_str(&format!(r#"<row r="{}">"#, r + 1));
            for (c, cell) in row.iter().enumerate() {
                let at = format!("{}{}", column(c), r + 1);
                let body = match cell {
                    C::Empty => continue,
                    C::N(n) => format!(r#"<c r="{at}"><v>{n}</v></c>"#),
                    C::S(t) => {
                        let i = string(format!("<si><t>{}</t></si>", escape(t)));
                        format!(r#"<c r="{at}" t="s"><v>{i}</v></c>"#)
                    }
                    C::Rich(a, b) => {
                        let i = string(format!(
                            r#"<si><r><rPr><b/></rPr><t>{}</t></r><r><t xml:space="preserve">{}</t></r><rPh sb="0" eb="1"><t>ふりがな</t></rPh></si>"#,
                            escape(a),
                            escape(b)
                        ));
                        format!(r#"<c r="{at}" t="s"><v>{i}</v></c>"#)
                    }
                    C::Inline(t) => {
                        format!(
                            r#"<c r="{at}" t="inlineStr"><is><t>{}</t></is></c>"#,
                            escape(t)
                        )
                    }
                    C::B(b) => format!(r#"<c r="{at}" t="b"><v>{}</v></c>"#, u8::from(*b)),
                    C::E(e) => format!(r#"<c r="{at}" t="e"><v>{}</v></c>"#, escape(e)),
                    C::Date(n) => format!(r#"<c r="{at}" s="1"><v>{n}</v></c>"#),
                    C::CustomDate(n) => format!(r#"<c r="{at}" s="2"><v>{n}</v></c>"#),
                    C::F(f, Some(n)) => {
                        format!(r#"<c r="{at}"><f>{}</f><v>{n}</v></c>"#, escape(f))
                    }
                    C::F(f, None) => format!(r#"<c r="{at}"><f>{}</f></c>"#, escape(f)),
                    C::Iso(d) => format!(r#"<c r="{at}" t="d"><v>{d}</v></c>"#),
                };
                xml.push_str(&body);
            }
            xml.push_str("</row>");
        }
        xml.push_str("</sheetData></worksheet>");
        sheets_xml.push(xml);
    }
    let mut types = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>"#,
    );
    let pr = if book.date1904 {
        r#"<workbookPr date1904="1"/>"#
    } else {
        "<workbookPr/>"
    };
    let mut workbook = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="{MAIN}" xmlns:r="{DOC}">{pr}<sheets>"#
    );
    let mut rels = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="{RELS}">"#
    );
    for (i, spec) in book.sheets.iter().enumerate() {
        let n = i + 1;
        types.push_str(&format!(r#"<Override PartName="/xl/worksheets/sheet{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#));
        workbook.push_str(&format!(
            r#"<sheet name="{}" sheetId="{n}" r:id="rId{n}"/>"#,
            escape(&spec.name)
        ));
        rels.push_str(&format!(
            r#"<Relationship Id="rId{n}" Type="{DOC}/worksheet" Target="worksheets/sheet{n}.xml"/>"#
        ));
    }
    workbook.push_str("</sheets>");
    if !book.names.is_empty() {
        workbook.push_str("<definedNames>");
        for (name, sheet, formula) in &book.names {
            let local = sheet.map_or(String::new(), |s| format!(r#" localSheetId="{s}""#));
            workbook.push_str(&format!(
                r#"<definedName name="{}"{local}>{}</definedName>"#,
                escape(name),
                escape(formula)
            ));
        }
        workbook.push_str("</definedNames>");
    }
    workbook.push_str("</workbook>");
    let k = book.sheets.len();
    rels.push_str(&format!(
        r#"<Relationship Id="rId{}" Type="{DOC}/sharedStrings" Target="sharedStrings.xml"/><Relationship Id="rId{}" Type="{DOC}/styles" Target="styles.xml"/></Relationships>"#,
        k + 1,
        k + 2
    ));
    types.push_str("</Types>");
    let shared = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><sst xmlns="{MAIN}" count="{0}" uniqueCount="{0}">{1}</sst>"#,
        strings.len(),
        strings.concat()
    );
    let styles = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><styleSheet xmlns="{MAIN}"><numFmts count="1"><numFmt numFmtId="164" formatCode="yyyy&quot;년&quot;"/></numFmts><cellXfs count="3"><xf numFmtId="0"/><xf numFmtId="14" applyNumberFormat="1"/><xf numFmtId="164" applyNumberFormat="1"/></cellXfs></styleSheet>"#
    );
    let root = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="{RELS}"><Relationship Id="rId1" Type="{DOC}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
    );
    let mut parts = vec![
        ("[Content_Types].xml".to_string(), types),
        ("_rels/.rels".to_string(), root),
        ("xl/workbook.xml".to_string(), workbook),
        ("xl/_rels/workbook.xml.rels".to_string(), rels),
        ("xl/sharedStrings.xml".to_string(), shared),
        ("xl/styles.xml".to_string(), styles),
    ];
    for (i, xml) in sheets_xml.into_iter().enumerate() {
        parts.push((format!("xl/worksheets/sheet{}.xml", i + 1), xml));
    }
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    for (name, text) in parts {
        zip.start_file(name.as_str(), options).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
