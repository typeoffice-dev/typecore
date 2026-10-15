//! The text objects of a content stream, the metrics the fonts state,
//! and the text they read back to through the `ToUnicode` map.

use std::collections::BTreeMap;

use crate::objects::{Object, object_with, objects};
use crate::tokens::{Token, array_after, ref_after, tokens, utf16be};

/// One text object of a content stream, as the file states it.
#[derive(Debug, Clone, Default)]
pub struct TextObject {
    /// The matrix in force when the text object opened, which is the
    /// `<path>`'s own placement.
    pub cm: [f64; 6],
    /// The font resource name `Tf` set.
    pub font: String,
    /// The size `Tf` set, in points.
    pub size: f64,
    /// The text matrix `Tm` set.
    pub tm: [f64; 6],
    /// Every `TJ` item and `Td` step, in the order they are written.
    pub items: Vec<Item>,
    /// The `ActualText` of every marked-content span, in order.
    pub actual_text: Vec<String>,
    /// Whether the text is shown in rendering mode 3, invisible.
    pub invisible: bool,
}

/// One step of a text object: a string shown, a `TJ` adjustment, or a
/// `Td` move to the next line.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// The bytes a `TJ` element shows, two per CID.
    Show(Vec<u8>),
    /// A `TJ` number, in thousandths of the text space, subtracted from
    /// the pen.
    Adjust(f64),
    /// A `Td` step, in text space.
    Line(f64, f64),
}

/// Every text object of a content stream, in the order it is written.
#[allow(clippy::too_many_lines)]
pub fn text_objects(content: &[u8]) -> Vec<TextObject> {
    let tokens = tokens(content);
    let mut out: Vec<TextObject> = Vec::new();
    let mut current: Option<TextObject> = None;
    let mut operands: Vec<Token> = Vec::new();
    let mut array: Option<Vec<Token>> = None;
    let mut dict: Vec<Token> = Vec::new();
    let mut in_dict = false;
    let mut cm = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    for token in tokens {
        match token {
            Token::ArrayStart => array = Some(Vec::new()),
            Token::ArrayEnd => {
                if let (Some(items), Some(object)) = (array.take(), current.as_mut()) {
                    for item in items {
                        match item {
                            Token::Hex(bytes) => object.items.push(Item::Show(bytes)),
                            Token::Literal(bytes) => object.items.push(Item::Show(bytes)),
                            Token::Num(value) => object.items.push(Item::Adjust(value)),
                            _ => {}
                        }
                    }
                }
            }
            Token::DictStart => {
                in_dict = true;
                dict.clear();
            }
            Token::DictEnd => in_dict = false,
            other if in_dict => dict.push(other),
            other if array.is_some() => {
                if let Some(items) = array.as_mut() {
                    items.push(other);
                }
            }
            Token::Op(op) => {
                match op.as_str() {
                    "cm" => {
                        for (slot, operand) in cm.iter_mut().zip(&operands) {
                            if let Token::Num(value) = operand {
                                *slot = *value;
                            }
                        }
                    }
                    "BT" => {
                        current = Some(TextObject {
                            cm,
                            ..TextObject::default()
                        });
                    }
                    "ET" => {
                        if let Some(object) = current.take() {
                            out.push(object);
                        }
                    }
                    "Tr" => {
                        if let (Some(object), Some(Token::Num(mode))) =
                            (current.as_mut(), operands.first())
                        {
                            object.invisible = (*mode - 3.0).abs() < 1e-9;
                        }
                    }
                    "Tf" => {
                        if let Some(object) = current.as_mut() {
                            if let Some(Token::Name(name)) = operands.first() {
                                object.font.clone_from(name);
                            }
                            if let Some(Token::Num(size)) = operands.get(1) {
                                object.size = *size;
                            }
                        }
                    }
                    "Tm" => {
                        if let Some(object) = current.as_mut() {
                            for (slot, operand) in object.tm.iter_mut().zip(&operands) {
                                if let Token::Num(value) = operand {
                                    *slot = *value;
                                }
                            }
                        }
                    }
                    "Td" => {
                        if let (Some(object), Some(Token::Num(x)), Some(Token::Num(y))) =
                            (current.as_mut(), operands.first(), operands.get(1))
                        {
                            object.items.push(Item::Line(*x, *y));
                        }
                    }
                    "BDC" => {
                        if let Some(object) = current.as_mut() {
                            let mut keyed = dict.iter();
                            while let Some(entry) = keyed.next() {
                                if *entry == Token::Name("ActualText".to_string()) {
                                    match keyed.next() {
                                        Some(Token::Hex(bytes)) => {
                                            object.actual_text.push(utf16be(bytes));
                                        }
                                        Some(Token::Literal(bytes)) => {
                                            object
                                                .actual_text
                                                .push(String::from_utf8_lossy(bytes).into_owned());
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
                operands.clear();
            }
            other => operands.push(other),
        }
    }
    out
}

/// The `/W` array of the descendant CID font: CID to the width the file
/// states, in 1/1000 of the em.
pub fn widths(objects: &[Object]) -> BTreeMap<u16, f64> {
    let cid_font = object_with(objects, "/CIDSystemInfo");
    array_after(&cid_font.dict, "W")
        .chunks(2)
        .filter_map(|pair| match pair {
            [Token::Num(cid), Token::Num(width)] => Some((*cid as u16, *width)),
            _ => None,
        })
        .collect()
}

/// The `/W2` array: CID to `[w1, vx, vy]`, in 1/1000 of the em.
pub fn vertical_metrics(objects: &[Object]) -> BTreeMap<u16, [f64; 3]> {
    let cid_font = object_with(objects, "/CIDSystemInfo");
    let flat = array_after(&cid_font.dict, "W2");
    let mut out = BTreeMap::new();
    let mut index = 0;
    while index + 3 < flat.len() + 1 {
        match flat.get(index..index + 4) {
            Some(
                [
                    Token::Num(cid),
                    Token::Num(w1),
                    Token::Num(vx),
                    Token::Num(vy),
                ],
            ) => {
                out.insert(*cid as u16, [*w1, *vx, *vy]);
                index += 4;
            }
            _ => break,
        }
    }
    out
}

/// The `ToUnicode` map a font states, CID to the text its glyph drew.
/// A CID mapped to nothing reads back as the empty string, which is how
/// the exporter writes a glyph whose source its cluster states in
/// `ActualText` instead.
pub fn to_unicode(cmap: &str) -> BTreeMap<u16, String> {
    let mut map: BTreeMap<u16, String> = BTreeMap::new();
    for line in cmap.lines() {
        let Some(rest) = line.strip_prefix('<') else {
            continue;
        };
        let Some((cid, rest)) = rest.split_once("> <") else {
            continue;
        };
        let Some(hex) = rest.strip_suffix('>') else {
            continue;
        };
        let cid = u16::from_str_radix(cid, 16).expect("a CID");
        let units: Vec<u16> = hex
            .as_bytes()
            .chunks(4)
            .map(|chunk| {
                u16::from_str_radix(&String::from_utf8_lossy(chunk), 16).expect("a code unit")
            })
            .collect();
        map.insert(cid, String::from_utf16_lossy(&units));
    }
    map
}

/// The text the objects show, read through one `ToUnicode` map: every
/// shown CID in order, the adjustments and line moves between them
/// carrying no text.
pub fn shown_text(texts: &[TextObject], map: &BTreeMap<u16, String>) -> String {
    let mut read = String::new();
    for object in texts {
        for item in &object.items {
            if let Item::Show(codes) = item {
                for pair in codes.as_chunks::<2>().0 {
                    let cid = u16::from_be_bytes([pair[0], pair[1]]);
                    read.push_str(map.get(&cid).map_or("", String::as_str));
                }
            }
        }
    }
    read
}

/// The font resources a page dictionary names: the resource name to the
/// number of the font object it refers to.
fn font_refs(dict: &str) -> BTreeMap<String, i32> {
    let tokens = tokens(dict.as_bytes());
    let mut out = BTreeMap::new();
    let Some(at) = tokens
        .iter()
        .position(|token| *token == Token::Name("Font".to_string()))
    else {
        return out;
    };
    let mut index = at + 1;
    if tokens.get(index) != Some(&Token::DictStart) {
        return out;
    }
    index += 1;
    while let Some(Token::Name(name)) = tokens.get(index) {
        match (tokens.get(index + 1), tokens.get(index + 3)) {
            (Some(Token::Num(number)), Some(Token::Op(op))) if op == "R" => {
                out.insert(name.clone(), *number as i32);
            }
            _ => break,
        }
        index += 4;
    }
    out
}

/// The text every page carries, one string per page in file order: each
/// text object read through the `ToUnicode` map of the font it names,
/// text objects joined by a newline. A page whose text sits in a form
/// XObject, as a handout sheet's does, reads as empty here.
pub fn document_text(pdf: &[u8]) -> Vec<String> {
    let objects = objects(pdf);
    let by_number = |number: i32| objects.iter().find(|object| object.number == number);
    let mut pages = Vec::new();
    for page in objects
        .iter()
        .filter(|object| object.dict.contains("/Type /Page") && !object.dict.contains("/Pages"))
    {
        let content = ref_after(&page.dict, "Contents")
            .and_then(by_number)
            .and_then(|object| object.stream.clone())
            .unwrap_or_default();
        let maps: BTreeMap<String, BTreeMap<u16, String>> = font_refs(&page.dict)
            .into_iter()
            .filter_map(|(name, number)| {
                let font = by_number(number)?;
                let cmap = ref_after(&font.dict, "ToUnicode").and_then(by_number)?;
                let cmap = cmap.stream.as_ref()?;
                Some((name, to_unicode(&String::from_utf8_lossy(cmap))))
            })
            .collect();
        let lines: Vec<String> = text_objects(&content)
            .iter()
            .map(|object| {
                maps.get(&object.font).map_or_else(String::new, |map| {
                    shown_text(std::slice::from_ref(object), map)
                })
            })
            .collect();
        pages.push(lines.join("\n"));
    }
    pages
}
