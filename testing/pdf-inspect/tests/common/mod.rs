//! What the glyph reader's cases share: a PDF assembled from numbered
//! objects, and the comparison of the glyphs read against the expected
//! origins.

use slideglance_pdf_inspect::Glyph;

/// What two answers may differ by: far below the 0.01 pt the writer's
/// operands carry, far above `f64` noise.
pub const EPSILON: f64 = 1e-6;

/// A file holding `objects` (number, body) in that order, with no cross
/// reference table: the reader finds objects by their headers.
pub fn file(objects: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = b"%PDF-1.3\n%\xc4\xe5\xf2\xe5\n".to_vec();
    for (number, body) in objects {
        out.extend(format!("{number} 0 obj\n").as_bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    }
    out.extend(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");
    out
}

pub fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    out.extend(data);
    out.extend(b"\nendstream");
    out
}

/// One expected glyph: its text, origin in points, and font.
pub struct Expected {
    pub text: &'static str,
    pub x_pt: f64,
    pub y_pt: f64,
    pub font: &'static str,
    pub size_pt: f64,
}

pub fn assert_glyphs(read: &[Glyph], expected: &[Expected]) {
    let texts: Vec<&str> = read.iter().map(|g| g.text.as_str()).collect();
    assert_eq!(
        read.len(),
        expected.len(),
        "glyph count; the page read {texts:?}"
    );
    for (index, (glyph, want)) in read.iter().zip(expected).enumerate() {
        assert_eq!(glyph.text, want.text, "glyph {index}'s text");
        assert_eq!(glyph.font, want.font, "glyph {index}'s font");
        assert!(
            (glyph.x_pt - want.x_pt).abs() < EPSILON && (glyph.y_pt - want.y_pt).abs() < EPSILON,
            "glyph {index} ({}) stands at ({}, {}), expected ({}, {})",
            want.text,
            glyph.x_pt,
            glyph.y_pt,
            want.x_pt,
            want.y_pt
        );
        assert!(
            (glyph.size_pt - want.size_pt).abs() < EPSILON,
            "glyph {index}'s size {} against {}",
            glyph.size_pt,
            want.size_pt
        );
        // The page is 720 x 540 pt; 96 dpi is 4/3 px per pt, y down.
        assert!((glyph.x_px - want.x_pt * 4.0 / 3.0).abs() < EPSILON);
        assert!((glyph.y_px - (540.0 - want.y_pt) * 4.0 / 3.0).abs() < EPSILON);
    }
}
