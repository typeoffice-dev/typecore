//! A whole file read without trusting the writer: its indirect objects
//! (object streams included), its streams decoded, and its pages in
//! order with what each inherits from the page tree.

use std::collections::BTreeMap;
use std::str::from_utf8;

use crate::glyph_error::GlyphError;
use crate::syntax::{Dict, Lexer, Value};

/// How deep a page tree may nest before it is read as a cycle.
const MAX_TREE_DEPTH: usize = 64;

/// One indirect object: its value, and its raw stream body when it is a
/// stream.
#[derive(Debug, Clone)]
pub(crate) struct Object {
    pub(crate) value: Value,
    pub(crate) stream: Option<Vec<u8>>,
}

/// The objects of a file by number. A number defined twice keeps its
/// last definition, which is how an incremental update replaces one.
pub(crate) struct Document {
    objects: BTreeMap<u32, Object>,
}

/// One page and what it inherits.
pub(crate) struct PageEntry {
    pub(crate) dict: Dict,
    pub(crate) media_box: [f64; 4],
    pub(crate) resources: Dict,
    pub(crate) rotate: i64,
}

fn is_digit_run_before(data: &[u8], end: usize) -> Option<usize> {
    let start = data[..end]
        .iter()
        .rposition(|b| !b.is_ascii_digit())
        .map_or(0, |p| p + 1);
    (start < end).then_some(start)
}

impl Document {
    /// Every indirect object of `pdf`, found by its `n g obj` header.
    pub(crate) fn parse(pdf: &[u8]) -> Result<Self, GlyphError> {
        if !pdf.starts_with(b"%PDF-") {
            return Err(GlyphError::Syntax {
                offset: 0,
                what: "no `%PDF-` header".to_string(),
            });
        }
        let mut objects = BTreeMap::new();
        // Streams whose `/Length` is a reference, resolved once every
        // object has been read: (object, data start, the end `endstream`
        // gave).
        let mut deferred: Vec<(u32, usize, usize)> = Vec::new();
        let mut at = 0;
        while let Some(found) = find_from(pdf, b"obj", at) {
            at = found + 3;
            let Some(header) = object_header(pdf, found) else {
                continue;
            };
            if pdf.get(found + 3).is_some_and(|b| !ends_keyword(*b)) {
                continue;
            }
            let number = header;
            let mut lexer = Lexer::new(pdf, found + 3);
            let Some(value) = lexer.next_value()? else {
                break;
            };
            let after = lexer.pos();
            let mut probe = lexer.clone();
            let next = probe.next_value()?;
            let stream = if next == Some(Value::Keyword("stream".to_string())) {
                let mut start = probe.pos();
                if pdf.get(start) == Some(&b'\r') {
                    start += 1;
                }
                if pdf.get(start) == Some(&b'\n') {
                    start += 1;
                }
                let dict = value.as_dict().ok_or_else(|| GlyphError::Malformed {
                    what: format!("object {number}: a stream without a dictionary"),
                })?;
                let fallback_end =
                    find_from(pdf, b"endstream", start).ok_or_else(|| GlyphError::Syntax {
                        offset: start,
                        what: format!("object {number}: a stream with no `endstream`"),
                    })?;
                let end = match dict.get("Length") {
                    Some(Value::Num(length)) if *length >= 0.0 => {
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let end = start + *length as usize;
                        if end <= pdf.len() {
                            end
                        } else {
                            trim_eol(pdf, start, fallback_end)
                        }
                    }
                    Some(Value::Ref(..)) => {
                        deferred.push((number, start, trim_eol(pdf, start, fallback_end)));
                        trim_eol(pdf, start, fallback_end)
                    }
                    _ => trim_eol(pdf, start, fallback_end),
                };
                at = end.max(at);
                Some(pdf[start..end].to_vec())
            } else {
                at = after.max(at);
                None
            };
            objects.insert(number, Object { value, stream });
        }
        let mut document = Self { objects };
        for (number, start, guessed_end) in deferred {
            let length = document
                .objects
                .get(&number)
                .and_then(|object| object.value.as_dict())
                .and_then(|dict| dict.get("Length"))
                .cloned()
                .map(|length| document.resolve(&length))
                .transpose()?
                .and_then(|length| length.as_num());
            if let Some(length) = length {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let end = start + length.max(0.0) as usize;
                let end = if end <= pdf.len() { end } else { guessed_end };
                if let Some(object) = document.objects.get_mut(&number) {
                    object.stream = Some(pdf[start..end].to_vec());
                }
            }
        }
        document.expand_object_streams()?;
        Ok(document)
    }

    /// The objects compressed inside `/Type /ObjStm` streams, added
    /// where no direct definition of the same number exists.
    fn expand_object_streams(&mut self) -> Result<(), GlyphError> {
        let containers: Vec<u32> = self
            .objects
            .iter()
            .filter(|(_, object)| {
                object
                    .value
                    .as_dict()
                    .and_then(|dict| dict.get("Type"))
                    .and_then(Value::as_name)
                    == Some("ObjStm")
            })
            .map(|(number, _)| *number)
            .collect();
        for container in containers {
            let data = self.stream_data(container)?;
            let Some(dict) = self
                .objects
                .get(&container)
                .and_then(|object| object.value.as_dict())
            else {
                continue;
            };
            let count = dict.get("N").and_then(Value::as_num).unwrap_or(0.0);
            let first = dict.get("First").and_then(Value::as_num).unwrap_or(0.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let (count, first) = (count.max(0.0) as usize, first.max(0.0) as usize);
            let mut header = Lexer::new(&data, 0);
            let mut entries = Vec::with_capacity(count);
            for _ in 0..count {
                match (header.next_value()?, header.next_value()?) {
                    (Some(Value::Num(number)), Some(Value::Num(offset))) => {
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        entries.push((number as u32, offset as usize));
                    }
                    _ => {
                        return Err(GlyphError::Malformed {
                            what: format!("object stream {container}: its header"),
                        });
                    }
                }
            }
            for (number, offset) in entries {
                if self.objects.contains_key(&number) {
                    continue;
                }
                let mut lexer = Lexer::new(&data, first + offset);
                if let Some(value) = lexer.next_value()? {
                    self.objects.insert(
                        number,
                        Object {
                            value,
                            stream: None,
                        },
                    );
                }
            }
        }
        Ok(())
    }

    /// The object `number`.
    pub(crate) fn object(&self, number: u32) -> Result<&Object, GlyphError> {
        self.objects
            .get(&number)
            .ok_or(GlyphError::MissingObject(number))
    }

    /// `value` with a reference followed to what it names.
    pub(crate) fn resolve(&self, value: &Value) -> Result<Value, GlyphError> {
        let mut current = value.clone();
        // A reference to a reference is legal; a chain this long is a loop.
        for _ in 0..MAX_TREE_DEPTH {
            match current {
                Value::Ref(number, _) => current = self.object(number)?.value.clone(),
                other => return Ok(other),
            }
        }
        Err(GlyphError::Malformed {
            what: "a reference chain that loops".to_string(),
        })
    }

    /// The dictionary `value` is or names; `None` for anything else.
    pub(crate) fn dict(&self, value: Option<&Value>) -> Result<Option<Dict>, GlyphError> {
        match value {
            None => Ok(None),
            Some(value) => Ok(match self.resolve(value)? {
                Value::Dict(dict) => Some(dict),
                _ => None,
            }),
        }
    }

    /// The decoded body of the stream object `number`.
    pub(crate) fn stream_data(&self, number: u32) -> Result<Vec<u8>, GlyphError> {
        let object = self.object(number)?;
        let Some(raw) = &object.stream else {
            return Err(GlyphError::Malformed {
                what: format!("object {number}: not a stream"),
            });
        };
        let dict = object.value.as_dict().cloned().unwrap_or_default();
        let filters: Vec<String> = match dict.get("Filter").map(|f| self.resolve(f)).transpose()? {
            None => Vec::new(),
            Some(Value::Name(name)) => vec![name],
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(|item| item.as_name().map(str::to_string))
                .collect(),
            Some(_) => {
                return Err(GlyphError::Malformed {
                    what: format!("object {number}: its /Filter"),
                });
            }
        };
        let mut data = raw.clone();
        for filter in filters {
            data = match filter.as_str() {
                "FlateDecode" | "Fl" => miniz_oxide::inflate::decompress_to_vec_zlib(&data)
                    .map_err(|_| GlyphError::Inflate { object: number })?,
                other => {
                    return Err(GlyphError::UnsupportedFilter {
                        filter: other.to_string(),
                    });
                }
            };
        }
        Ok(data)
    }

    /// The decoded body of the stream `value` names.
    pub(crate) fn stream_of(&self, value: &Value) -> Result<Vec<u8>, GlyphError> {
        match value {
            Value::Ref(number, _) => self.stream_data(*number),
            _ => Err(GlyphError::Malformed {
                what: "a stream given directly rather than by reference".to_string(),
            }),
        }
    }

    /// Every page in document order, with the media box, resources and
    /// rotation it states or inherits.
    pub(crate) fn pages(&self) -> Result<Vec<PageEntry>, GlyphError> {
        let catalog = self
            .objects
            .values()
            .filter_map(|object| object.value.as_dict())
            .find(|dict| dict.get("Type").and_then(Value::as_name) == Some("Catalog"))
            .ok_or(GlyphError::NoPageTree)?;
        let root = catalog.get("Pages").ok_or(GlyphError::NoPageTree)?;
        let mut out = Vec::new();
        self.walk_pages(root, &Inherited::default(), 0, &mut out)?;
        Ok(out)
    }

    fn walk_pages(
        &self,
        node: &Value,
        inherited: &Inherited,
        depth: usize,
        out: &mut Vec<PageEntry>,
    ) -> Result<(), GlyphError> {
        if depth > MAX_TREE_DEPTH {
            return Err(GlyphError::Malformed {
                what: "a page tree that loops".to_string(),
            });
        }
        let dict = self
            .dict(Some(node))?
            .ok_or_else(|| GlyphError::Malformed {
                what: "a page tree node that is not a dictionary".to_string(),
            })?;
        let here = Inherited {
            media_box: match dict.get("MediaBox") {
                Some(value) => Some(self.rect(value)?),
                None => inherited.media_box,
            },
            resources: match self.dict(dict.get("Resources"))? {
                Some(resources) => Some(resources),
                None => inherited.resources.clone(),
            },
            rotate: match dict.get("Rotate").map(|r| self.resolve(r)).transpose()? {
                #[allow(clippy::cast_possible_truncation)]
                Some(Value::Num(rotate)) => Some(rotate as i64),
                _ => inherited.rotate,
            },
        };
        let kind = dict.get("Type").and_then(Value::as_name);
        if kind == Some("Pages") || (kind.is_none() && dict.contains_key("Kids")) {
            let kids = dict
                .get("Kids")
                .map(|kids| self.resolve(kids))
                .transpose()?
                .unwrap_or(Value::Array(Vec::new()));
            for kid in kids.as_array().unwrap_or_default() {
                self.walk_pages(kid, &here, depth + 1, out)?;
            }
        } else {
            out.push(PageEntry {
                media_box: here.media_box.ok_or_else(|| GlyphError::Malformed {
                    what: "a page with no /MediaBox".to_string(),
                })?,
                resources: here.resources.unwrap_or_default(),
                rotate: here.rotate.unwrap_or(0),
                dict,
            });
        }
        Ok(())
    }

    /// A rectangle `[x0 y0 x1 y1]`, normalised so x0 ≤ x1 and y0 ≤ y1.
    pub(crate) fn rect(&self, value: &Value) -> Result<[f64; 4], GlyphError> {
        let numbers = self.numbers(value)?;
        match numbers.as_slice() {
            [x0, y0, x1, y1] => Ok([x0.min(*x1), y0.min(*y1), x0.max(*x1), y0.max(*y1)]),
            _ => Err(GlyphError::Malformed {
                what: "a rectangle that is not four numbers".to_string(),
            }),
        }
    }

    /// The numbers of the array `value` is or names, references inside
    /// it followed.
    pub(crate) fn numbers(&self, value: &Value) -> Result<Vec<f64>, GlyphError> {
        let array = self.resolve(value)?;
        let items = array.as_array().ok_or_else(|| GlyphError::Malformed {
            what: "an array of numbers that is not an array".to_string(),
        })?;
        items
            .iter()
            .map(|item| {
                self.resolve(item)?
                    .as_num()
                    .ok_or_else(|| GlyphError::Malformed {
                        what: "an array of numbers holding something else".to_string(),
                    })
            })
            .collect()
    }
}

/// What a page node passes to the nodes under it.
#[derive(Default, Clone)]
struct Inherited {
    media_box: Option<[f64; 4]>,
    resources: Option<Dict>,
    rotate: Option<i64>,
}

fn find_from(data: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    data.get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|offset| from + offset)
}

/// Whether `byte` may follow the `obj` keyword: a blank or a delimiter.
fn ends_keyword(byte: u8) -> bool {
    matches!(
        byte,
        b' ' | b'\n' | b'\r' | b'\t' | b'\x0c' | b'\0' | b'<' | b'[' | b'(' | b'/' | b'%'
    )
}

/// The object number of an `n g obj` header whose `obj` keyword starts
/// at `keyword`, or `None` when the bytes before it are not a header.
fn object_header(pdf: &[u8], keyword: usize) -> Option<u32> {
    // `endobj` contains `obj`; so does any word ending in it.
    if keyword > 0
        && !matches!(
            pdf[keyword - 1],
            b' ' | b'\n' | b'\r' | b'\t' | b'\x0c' | b'\0'
        )
    {
        return None;
    }
    let mut end = keyword;
    while end > 0 && matches!(pdf[end - 1], b' ' | b'\n' | b'\r' | b'\t' | b'\x0c' | b'\0') {
        end -= 1;
    }
    let generation_start = is_digit_run_before(pdf, end)?;
    let mut end = generation_start;
    if end == 0 || !matches!(pdf[end - 1], b' ' | b'\n' | b'\r' | b'\t' | b'\x0c' | b'\0') {
        return None;
    }
    while end > 0 && matches!(pdf[end - 1], b' ' | b'\n' | b'\r' | b'\t' | b'\x0c' | b'\0') {
        end -= 1;
    }
    let number_start = is_digit_run_before(pdf, end)?;
    from_utf8(&pdf[number_start..end]).ok()?.parse().ok()
}

/// `end` moved back over the end-of-line marker before `endstream`.
fn trim_eol(pdf: &[u8], start: usize, end: usize) -> usize {
    let mut end = end;
    if end > start && pdf[end - 1] == b'\n' {
        end -= 1;
    }
    if end > start && pdf[end - 1] == b'\r' {
        end -= 1;
    }
    end
}
