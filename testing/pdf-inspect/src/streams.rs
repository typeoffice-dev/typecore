//! The content streams of the file, inflated.

use crate::bytes::find;

/// Every Flate stream of the file, inflated, in file order.
pub fn inflated_streams(pdf: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = find(&pdf[from..], b"stream\n") {
        let keyword = from + at;
        if keyword >= 3 && &pdf[keyword - 3..keyword] == b"end" {
            // The `endstream` closing the body just consumed.
            from = keyword + "stream\n".len();
            continue;
        }
        let start = keyword + "stream\n".len();
        let dict = &pdf[from..keyword];
        let length = find(dict, b"/Length ")
            .map(|p| {
                let digits: String = dict[p + "/Length ".len()..]
                    .iter()
                    .take_while(|b| b.is_ascii_digit())
                    .map(|b| *b as char)
                    .collect();
                digits.parse::<usize>().expect("a length")
            })
            .expect("a /Length before every stream");
        let body = &pdf[start..start + length];
        if let Ok(data) = miniz_oxide::inflate::decompress_to_vec_zlib(body) {
            out.push(data);
        }
        from = start + length;
    }
    out
}

/// The page content stream of a page `height_pt` points tall, read by the
/// pixel-to-point flip it starts with.
pub fn page_content(pdf: &[u8], height_pt: &str) -> String {
    let head = format!("0.75 0 0 -0.75 0 {height_pt} cm");
    let streams = inflated_streams(pdf);
    let content = streams
        .iter()
        .find(|s| s.starts_with(head.as_bytes()))
        .unwrap_or_else(|| panic!("no content stream starts with {head}"));
    String::from_utf8_lossy(content).into_owned()
}
