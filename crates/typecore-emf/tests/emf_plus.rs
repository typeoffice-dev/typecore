//! The EMF+ probe of `testing/powerpoint-probes/pictures-text` (deck
//! `emfplus`), built byte for byte as its `make_decks.py` builds it.
//!
//! `PowerPoint` 16.114 for Mac draws an EMF+-only metafile (an EmfPlusHeader
//! without the dual flag) from its EMF+ records: the red FillRects
//! rectangle, the green FillEllipse ellipse and the blue FillPolygon
//! triangle at alpha 200 over them. A dual metafile draws its EMF records
//! and not its EMF+ ones.

use typecore_emf::to_svg;

fn emf_record(kind: u32, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(kind.to_le_bytes());
    out.extend(u32::try_from(8 + body.len()).expect("small").to_le_bytes());
    out.extend(body);
    out
}

fn le32(values: &[i32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn u32s(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

pub(crate) fn floats(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// `EMR_HEADER` of a `width` x `height` px picture at 96 dpi on a
/// 1920 x 1080 px device.
fn emf_header(width: i32, height: i32, records_bytes: usize, n_records: usize) -> Vec<u8> {
    let frame = |px: i32| (f64::from(px) * 2540.0 / 96.0).round() as i32 - 1;
    let mut body = le32(&[0, 0, width - 1, height - 1]);
    body.extend(le32(&[0, 0, frame(width), frame(height)]));
    body.extend(u32s(&[0x464D_4520, 0x10000, 0]));
    body.extend(u32::try_from(n_records).expect("small").to_le_bytes());
    body.extend(2_u16.to_le_bytes());
    body.extend(0_u16.to_le_bytes());
    body.extend(u32s(&[0, 0, 0]));
    body.extend(le32(&[1920, 1080, 508, 286]));
    body.extend(u32s(&[0, 0, 0]));
    body.extend(le32(&[508_000, 285_750]));
    let mut header = emf_record(1, &body);
    // nBytes is the whole file's size.
    let total = u32::try_from(header.len() + records_bytes).expect("small");
    header[48..52].copy_from_slice(&total.to_le_bytes());
    header
}

/// An EMF of `records` (already framed) ending in `EMR_EOF`.
pub(crate) fn emf_file(width: i32, height: i32, records: &[Vec<u8>]) -> Vec<u8> {
    let eof = emf_record(14, &u32s(&[0, 16, 20]));
    let mut body: Vec<u8> = records.iter().flatten().copied().collect();
    body.extend(eof);
    let mut out = emf_header(width, height, body.len(), records.len() + 2);
    out.extend(body);
    out
}

pub(crate) fn plus(kind: u16, flags: u16, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(kind.to_le_bytes());
    out.extend(flags.to_le_bytes());
    out.extend(u32::try_from(12 + data.len()).expect("small").to_le_bytes());
    out.extend(u32::try_from(data.len()).expect("small").to_le_bytes());
    out.extend(data);
    out
}

pub(crate) fn plus_comment(records: &[Vec<u8>]) -> Vec<u8> {
    let mut data = 0x2B46_4D45_u32.to_le_bytes().to_vec();
    for record in records {
        data.extend(record);
    }
    let mut body = u32::try_from(data.len())
        .expect("small")
        .to_le_bytes()
        .to_vec();
    body.extend(data);
    emf_record(70, &body)
}

fn argb(a: u8, r: u8, g: u8, b: u8) -> Vec<u8> {
    vec![b, g, r, a]
}

pub(crate) fn plus_header(dual: bool) -> Vec<u8> {
    plus(0x4001, u16::from(dual), &u32s(&[0xDBC0_1002, 1, 96, 96]))
}

/// SetPageTransform, `UnitPixel`, scale 1.
pub(crate) fn plus_page() -> Vec<u8> {
    plus(0x4030, 2, &floats(&[1.0]))
}

pub(crate) fn plus_eof() -> Vec<u8> {
    plus(0x4002, 0, &[])
}

/// `FillRects` with a colour brush (S) and float rectangles.
fn plus_fill_rect(colour: &[u8], x: f32, y: f32, w: f32, h: f32) -> Vec<u8> {
    let mut data = colour.to_vec();
    data.extend(u32s(&[1]));
    data.extend(floats(&[x, y, w, h]));
    plus(0x400A, 0x8000, &data)
}

fn plus_fill_ellipse(colour: &[u8], x: f32, y: f32, w: f32, h: f32) -> Vec<u8> {
    let mut data = colour.to_vec();
    data.extend(floats(&[x, y, w, h]));
    plus(0x400E, 0x8000, &data)
}

fn plus_fill_polygon(colour: &[u8], points: &[(f32, f32)]) -> Vec<u8> {
    let mut data = colour.to_vec();
    data.extend(u32::try_from(points.len()).expect("small").to_le_bytes());
    for (x, y) in points {
        data.extend(floats(&[*x, *y]));
    }
    plus(0x400C, 0x8000, &data)
}

fn gdi_blue_rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<Vec<u8>> {
    // BS_SOLID, COLORREF BGR.
    let brush = emf_record(39, &u32s(&[1, 0, 0x00DC_781E, 0]));
    let select = emf_record(37, &u32s(&[1]));
    let null_pen = emf_record(37, &u32s(&[0x8000_0008]));
    let rect = emf_record(43, &le32(&[x0, y0, x1, y1]));
    vec![brush, select, null_pen, rect]
}

fn plus_drawing() -> Vec<Vec<u8>> {
    vec![
        plus_fill_rect(&argb(255, 220, 30, 30), 8.0, 8.0, 176.0, 80.0),
        plus_fill_ellipse(&argb(255, 30, 160, 60), 24.0, 16.0, 64.0, 64.0),
        plus_fill_polygon(
            &argb(200, 30, 60, 220),
            &[(110.0, 80.0), (150.0, 16.0), (182.0, 80.0)],
        ),
    ]
}

fn plus_records(dual: bool) -> Vec<u8> {
    let mut records = vec![plus_header(dual), plus_page()];
    records.extend(plus_drawing());
    records.push(plus_eof());
    plus_comment(&records)
}

fn emf_plus_only() -> Vec<u8> {
    emf_file(192, 96, &[plus_records(false)])
}

fn emf_dual() -> Vec<u8> {
    let mut records = vec![plus_records(true)];
    records.extend(gdi_blue_rect(8, 8, 184, 88));
    emf_file(192, 96, &records)
}

/// The start tags of `element` in `svg`.
fn tags<'a>(svg: &'a str, element: &str) -> Vec<&'a str> {
    let open = format!("<{element} ");
    svg.match_indices(&open)
        .map(|(at, _)| &svg[at..at + svg[at..].find('>').expect("tag ends")])
        .collect()
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let from = tag.find(&key)? + key.len();
    Some(&tag[from..from + tag[from..].find('"')?])
}

/// The path elements filled with `colour`.
fn filled<'a>(svg: &'a str, colour: &str) -> Vec<&'a str> {
    tags(svg, "path")
        .into_iter()
        .filter(|t| attr(t, "fill") == Some(colour))
        .collect()
}

#[test]
fn an_emf_plus_only_metafile_draws_its_emf_plus_records() {
    let svg = String::from_utf8(to_svg(&emf_plus_only()).expect("draws")).expect("utf-8");

    let red = filled(&svg, "#DC1E1E");
    assert_eq!(red.len(), 1, "{svg}");
    assert_eq!(
        attr(red[0], "d"),
        Some("M 8 8 L 184 8 L 184 88 L 8 88 Z"),
        "{svg}"
    );

    let green = filled(&svg, "#1EA03C");
    assert_eq!(green.len(), 1, "{svg}");
    let d = attr(green[0], "d").expect("outline");
    assert!(d.starts_with("M 88 48 C") && d.ends_with('Z'), "{d}");
    assert_eq!(d.matches('C').count(), 4, "{d}");

    let blue = filled(&svg, "#1E3CDC");
    assert_eq!(blue.len(), 1, "{svg}");
    assert_eq!(
        attr(blue[0], "d"),
        Some("M 110 80 L 150 16 L 182 80 Z"),
        "{svg}"
    );
    let opacity: f64 = attr(blue[0], "fill-opacity")
        .expect("translucent")
        .parse()
        .expect("number");
    assert!((opacity - 200.0 / 255.0).abs() < 1e-3, "{opacity}");

    // Drawn in order: the triangle over the ellipse over the rectangle.
    let at = |colour: &str| svg.find(&format!("fill=\"{colour}\"")).expect("drawn");
    assert!(
        at("#DC1E1E") < at("#1EA03C") && at("#1EA03C") < at("#1E3CDC"),
        "{svg}"
    );
}

#[test]
fn a_dual_metafile_draws_only_its_emf_records() {
    let svg = String::from_utf8(to_svg(&emf_dual()).expect("draws")).expect("utf-8");

    assert!(svg.contains("#1E78DC"), "{svg}");
    for colour in ["#DC1E1E", "#1EA03C", "#1E3CDC"] {
        assert!(!svg.contains(colour), "{colour} in {svg}");
    }
}
