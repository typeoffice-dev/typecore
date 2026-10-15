//! The indirect objects of the file.

use crate::bytes::{contains, find};

/// One indirect object of the file: its number, the text of its
/// dictionary, and its stream body inflated when it carries one.
pub struct Object {
    /// The object number.
    pub number: i32,
    /// The text of the dictionary, as written.
    pub dict: String,
    /// The stream body, inflated when the dictionary names `FlateDecode`.
    pub stream: Option<Vec<u8>>,
}

/// Every indirect object of the file, in file order.
pub fn objects(pdf: &[u8]) -> Vec<Object> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = find(&pdf[from..], b" 0 obj\n") {
        let header = from + at;
        let digits_start = pdf[..header]
            .iter()
            .rposition(|b| !b.is_ascii_digit())
            .map_or(0, |p| p + 1);
        let number: i32 = String::from_utf8_lossy(&pdf[digits_start..header])
            .parse()
            .expect("an object number");
        let body = header + " 0 obj\n".len();
        let rest = &pdf[body..];
        let stream_at = find(rest, b"stream\n");
        let endobj_at = find(rest, b"endobj").expect("every object ends");
        let (dict_end, stream) = match stream_at {
            Some(s) if s < endobj_at => {
                let dict = &rest[..s];
                let length = find(dict, b"/Length ")
                    .map(|p| {
                        let digits: String = dict[p + "/Length ".len()..]
                            .iter()
                            .take_while(|b| b.is_ascii_digit())
                            .map(|b| *b as char)
                            .collect();
                        digits.parse::<usize>().expect("a length")
                    })
                    .expect("a /Length on every stream");
                let start = s + "stream\n".len();
                let raw = &rest[start..start + length];
                let data = if contains(dict, b"/FlateDecode") {
                    miniz_oxide::inflate::decompress_to_vec_zlib(raw).expect("a Flate stream")
                } else {
                    raw.to_vec()
                };
                (s, Some(data))
            }
            _ => (endobj_at, None),
        };
        out.push(Object {
            number,
            dict: String::from_utf8_lossy(&rest[..dict_end]).into_owned(),
            stream,
        });
        from = body + endobj_at;
    }
    out
}

/// Every object whose dictionary holds `needle`, in file order.
pub fn objects_with<'a>(objects: &'a [Object], needle: &str) -> Vec<&'a Object> {
    objects
        .iter()
        .filter(|object| object.dict.contains(needle))
        .collect()
}

/// The object whose dictionary holds `needle`.
pub fn object_with<'a>(objects: &'a [Object], needle: &str) -> &'a Object {
    objects
        .iter()
        .find(|object| object.dict.contains(needle))
        .unwrap_or_else(|| panic!("no object holding {needle}"))
}

/// The page's content stream: the one that starts with the flip.
pub fn page_stream(objects: &[Object]) -> Vec<u8> {
    objects
        .iter()
        .filter_map(|object| object.stream.as_ref())
        .find(|stream| stream.starts_with(b"0.75 0 0 -0.75"))
        .expect("a page content stream")
        .clone()
}
