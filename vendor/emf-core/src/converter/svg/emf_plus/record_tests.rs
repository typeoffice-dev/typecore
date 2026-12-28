//! Record-level tests of the EMF+ SVG player: each builds the bytes of an
//! EMF+-only metafile by hand, converts it with [`convert_to_svg`], and
//! reads the SVG it draws.

use alloc::rc::Rc;
use core::cell::Cell;

use crate::{
    converter::{convert_to_svg, convert_to_svg_within},
    imports::*,
};

// ── Metafile framing ────────────────────────────────────────────────

fn emf_record(kind: u32, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(kind.to_le_bytes());
    out.extend(u32::try_from(8 + body.len()).unwrap().to_le_bytes());
    out.extend(body);
    out
}

fn le32(values: &[i32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn lef(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn u32s(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// An EMF of a 192 x 96 px picture at 96 dpi holding `records`.
fn emf_file(records: &[Vec<u8>]) -> Vec<u8> {
    let eof = emf_record(14, &u32s(&[0, 16, 20]));
    let body: Vec<u8> =
        records.iter().flatten().copied().chain(eof.iter().copied()).collect();

    let mut header_body = le32(&[0, 0, 191, 95]);
    header_body.extend(le32(&[0, 0, 5079, 2539]));
    header_body.extend(u32s(&[0x464D_4520, 0x10000, 0]));
    header_body.extend(u32::try_from(records.len() + 2).unwrap().to_le_bytes());
    header_body.extend(2_u16.to_le_bytes());
    header_body.extend(0_u16.to_le_bytes());
    header_body.extend(u32s(&[0, 0, 0]));
    header_body.extend(le32(&[1920, 1080, 508, 286]));
    header_body.extend(u32s(&[0, 0, 0]));
    header_body.extend(le32(&[508_000, 285_750]));
    let mut header = emf_record(1, &header_body);
    let total = u32::try_from(header.len() + body.len()).unwrap();
    header[48..52].copy_from_slice(&total.to_le_bytes());

    header.extend(body);
    header
}

/// An EMF+ record.
fn plus(kind: u16, flags: u16, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(kind.to_le_bytes());
    out.extend(flags.to_le_bytes());
    out.extend(u32::try_from(12 + data.len()).unwrap().to_le_bytes());
    out.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
    out.extend(data);
    out
}

fn plus_comment(records: &[Vec<u8>]) -> Vec<u8> {
    let mut data = Vec::from(*b"EMF+");
    for r in records {
        data.extend(r);
    }
    let mut body = u32::try_from(data.len()).unwrap().to_le_bytes().to_vec();
    body.extend(data);
    emf_record(70, &body)
}

fn argb(a: u8, r: u8, g: u8, b: u8) -> Vec<u8> {
    vec![b, g, r, a]
}

const VERSION: u32 = 0xDBC0_1002;

fn plus_header(dual: bool) -> Vec<u8> {
    plus(0x4001, u16::from(dual), &u32s(&[VERSION, 1, 96, 96]))
}

/// SetPageTransform to pixels at scale 1.
fn page_pixel() -> Vec<u8> {
    plus(0x4030, 2, &lef(&[1.0]))
}

/// The SVG an EMF+-only metafile of `records` draws.
fn svg_of(records: &[Vec<u8>]) -> String {
    svg_with(false, records)
}

fn svg_with(dual: bool, records: &[Vec<u8>]) -> String {
    let emf = plus_file(dual, records);

    String::from_utf8(convert_to_svg(emf.as_slice()).unwrap()).unwrap()
}

/// The metafile holding `records` as EMF+ records.
fn plus_file(dual: bool, records: &[Vec<u8>]) -> Vec<u8> {
    let mut all = vec![plus_header(dual), page_pixel()];
    all.extend_from_slice(records);
    all.push(plus(0x4002, 0, &[]));

    emf_file(&[plus_comment(&all)])
}

// ── Records ─────────────────────────────────────────────────────────

const S: u16 = 0x8000;
const C: u16 = 0x4000;
const P: u16 = 0x0800;

fn fill_rect(colour: &[u8], x: f32, y: f32, w: f32, h: f32) -> Vec<u8> {
    let mut data = colour.to_vec();
    data.extend(u32s(&[1]));
    data.extend(lef(&[x, y, w, h]));
    plus(0x400A, S, &data)
}

fn object(kind: u16, id: u8, data: &[u8]) -> Vec<u8> {
    plus(0x4008, (kind << 8) | u16::from(id), data)
}

fn solid_brush(id: u8, colour: &[u8]) -> Vec<u8> {
    let mut data = u32s(&[VERSION, 0]);
    data.extend(colour);
    object(1, id, &data)
}

/// A pen object: `flags` and `optional` are the PenData flags and the
/// optional fields they announce, followed by a solid brush.
fn pen(
    id: u8,
    unit: u32,
    width: f32,
    flags: u32,
    optional: &[u8],
    colour: &[u8],
) -> Vec<u8> {
    let mut data = u32s(&[VERSION, 0, flags, unit]);
    data.extend(lef(&[width]));
    data.extend(optional);
    data.extend(u32s(&[VERSION, 0]));
    data.extend(colour);
    object(2, id, &data)
}

fn draw_rect(pen_id: u8, x: f32, y: f32, w: f32, h: f32) -> Vec<u8> {
    let mut data = u32s(&[1]);
    data.extend(lef(&[x, y, w, h]));
    plus(0x400B, u16::from(pen_id), &data)
}

fn red() -> Vec<u8> {
    argb(255, 220, 30, 30)
}

/// The value of attribute `name` on the first element whose start tag
/// contains `marker`.
fn attr(svg: &str, marker: &str, name: &str) -> String {
    let at = svg.find(marker).unwrap_or_else(|| panic!("{marker} in {svg}"));
    let start = svg[..at].rfind('<').unwrap();
    let end = at + svg[at..].find('>').unwrap();
    let tag = &svg[start..end];
    let key = format!(" {name}=\"");
    let from =
        tag.find(&key).unwrap_or_else(|| panic!("{name} in {tag}")) + key.len();
    let to = from + tag[from..].find('"').unwrap();
    String::from(&tag[from..to])
}

/// Whether the document has an `element` start tag carrying every
/// attribute of `pairs` with that value.
fn has(svg: &str, element: &str, pairs: &[(&str, &str)]) -> bool {
    svg.split('<').skip(1).any(|rest| {
        let tag = &rest[..rest.find('>').unwrap_or(rest.len())];
        let Some(attrs) =
            tag.strip_prefix(element).filter(|a| a.starts_with(' '))
        else {
            return false;
        };
        pairs.iter().all(|(name, value)| {
            attrs.contains(&format!(" {name}=\"{value}\""))
        })
    })
}

/// Every `d` attribute of the document.
fn path_data(svg: &str) -> Vec<String> {
    svg.split(" d=\"")
        .skip(1)
        .map(|rest| String::from(&rest[..rest.find('"').unwrap()]))
        .collect()
}

fn numbers(text: &str) -> Vec<f64> {
    text.split(|c: char| {
        !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e')
    })
    .filter(|s| !s.is_empty())
    .map(|s| s.parse().unwrap())
    .collect()
}

#[test]
fn colour_brush_fills_draw_rectangles_ellipses_and_polygons() {
    let mut ellipse = argb(255, 30, 160, 60);
    ellipse.extend(lef(&[24.0, 16.0, 64.0, 64.0]));
    let mut polygon = argb(200, 30, 60, 220);
    polygon.extend(u32s(&[3]));
    polygon.extend(lef(&[110.0, 80.0, 150.0, 16.0, 182.0, 80.0]));
    let svg = svg_of(&[
        fill_rect(&red(), 8.0, 8.0, 176.0, 80.0),
        plus(0x400E, S, &ellipse),
        plus(0x400C, S, &polygon),
    ]);

    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 8 8 L 184 8 L 184 88 L 8 88 Z"), ("fill", "#DC1E1E")]
        ),
        "{svg}"
    );
    let d = attr(&svg, "fill=\"#1EA03C\"", "d");
    let n = numbers(&d);
    assert_eq!((n[0], n[1]), (88.0, 48.0), "{d}");
    assert!(d.matches('C').count() == 4, "{d}");
    assert!(
        has(
            &svg,
            "path",
            &[
                ("d", "M 110 80 L 150 16 L 182 80 Z"),
                ("fill", "#1E3CDC"),
                ("fill-opacity", "0.784")
            ]
        ),
        "{svg}"
    );
}

#[test]
fn compressed_and_relative_points_are_read() {
    // FillPolygon with int16 points (C).
    let mut compressed = argb(255, 0, 0, 255);
    compressed.extend(u32s(&[3]));
    for v in [10_i16, 20, 30, 20, 20, 40] {
        compressed.extend(v.to_le_bytes());
    }
    // FillPolygon with relative 7-bit points (P): (5, 5), (+10, 0), (0, +10).
    let mut relative = argb(255, 0, 255, 0);
    relative.extend(u32s(&[3]));
    relative.extend([5, 5, 10, 0, 0, 10]);
    relative.extend([0, 0]);
    // FillRects with an int16 rectangle (C).
    let mut rects = argb(255, 255, 0, 0);
    rects.extend(u32s(&[1]));
    for v in [1_i16, 2, 3, 4] {
        rects.extend(v.to_le_bytes());
    }
    let svg = svg_of(&[
        plus(0x400C, S | C, &compressed),
        plus(0x400C, S | P, &relative),
        plus(0x400A, S | C, &rects),
    ]);

    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 10 20 L 30 20 L 20 40 Z"), ("fill", "#0000FF")]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 5 5 L 15 5 L 15 15 Z"), ("fill", "#00FF00")]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 1 2 L 4 2 L 4 6 L 1 6 Z"), ("fill", "#FF0000")]
        ),
        "{svg}"
    );
}

#[test]
fn brush_objects_fill_by_id() {
    // A hatch brush (horizontal, red on white) and a linear gradient with
    // horizontal blend factors.
    let mut hatch = u32s(&[VERSION, 1, 0]);
    hatch.extend(red());
    hatch.extend(argb(255, 255, 255, 255));
    let mut linear = u32s(&[VERSION, 4, 0x08, 0]);
    linear.extend(lef(&[0.0, 0.0, 100.0, 10.0]));
    linear.extend(argb(255, 0, 0, 0));
    linear.extend(argb(255, 255, 255, 255));
    linear.extend(u32s(&[0, 0, 3]));
    linear.extend(lef(&[0.0, 0.5, 1.0, 0.0, 0.25, 1.0]));
    // A path gradient: centre red, one surrounding colour blue, boundary
    // points 10 away from the centre.
    let mut path_gradient = u32s(&[VERSION, 3, 0, 0]);
    path_gradient.extend(red());
    path_gradient.extend(lef(&[50.0, 50.0]));
    path_gradient.extend(u32s(&[1]));
    path_gradient.extend(argb(255, 0, 0, 255));
    path_gradient.extend(u32s(&[2]));
    path_gradient.extend(lef(&[40.0, 50.0, 60.0, 50.0]));
    let fill = |id: u32| {
        let mut data = u32s(&[id, 1]);
        data.extend(lef(&[0.0, 0.0, 10.0, 10.0]));
        plus(0x400A, 0, &data)
    };
    let svg = svg_of(&[
        object(1, 1, &hatch),
        object(1, 2, &linear),
        object(1, 3, &path_gradient),
        solid_brush(4, &argb(255, 1, 2, 3)),
        fill(1),
        fill(2),
        fill(3),
        fill(4),
    ]);

    assert!(
        has(
            &svg,
            "pattern",
            &[
                ("id", "defs0"),
                ("patternUnits", "userSpaceOnUse"),
                ("width", "8"),
                ("height", "8")
            ]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[
                (
                    "d",
                    "M0 0h1v1h-1ZM1 0h1v1h-1ZM2 0h1v1h-1ZM3 0h1v1h-1ZM4 0h1v1h-1ZM5 0h1v1h-1ZM6 0h1v1h-1ZM7 0h1v1h-1Z"
                ),
                ("fill", "#DC1E1E")
            ]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "linearGradient",
            &[
                ("id", "defs1"),
                ("x1", "0"),
                ("y1", "5"),
                ("x2", "100"),
                ("y2", "5"),
                ("spreadMethod", "repeat")
            ]
        ),
        "{svg}"
    );
    assert!(
        has(&svg, "stop", &[("offset", "0.5"), ("stop-color", "#404040")]),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "radialGradient",
            &[("id", "defs2"), ("cx", "50"), ("cy", "50"), ("r", "10")]
        ),
        "{svg}"
    );
    assert!(
        has(&svg, "stop", &[("offset", "0"), ("stop-color", "#DC1E1E")]),
        "{svg}"
    );
    assert!(
        has(&svg, "stop", &[("offset", "1"), ("stop-color", "#0000FF")]),
        "{svg}"
    );
    assert!(has(&svg, "path", &[("fill", "url(#defs0)")]), "{svg}");
    assert!(has(&svg, "path", &[("fill", "url(#defs1)")]), "{svg}");
    assert!(has(&svg, "path", &[("fill", "url(#defs2)")]), "{svg}");
    assert!(has(&svg, "path", &[("fill", "#010203")]), "{svg}");
}

/// A 2 x 1 32bppARGB bitmap image object.
fn bitmap_image() -> Vec<u8> {
    let mut data = u32s(&[VERSION, 1]);
    data.extend(le32(&[2, 1, 8]));
    data.extend(u32s(&[0x0026_200A, 0]));
    data.extend([0, 0, 255, 255, 255, 0, 0, 255]);
    data
}

#[test]
fn a_texture_brush_fills_with_its_image() {
    let mut texture = u32s(&[VERSION, 2, 0, 0]);
    texture.extend(bitmap_image());
    let mut fill = u32s(&[5, 1]);
    fill.extend(lef(&[0.0, 0.0, 10.0, 10.0]));
    let svg = svg_of(&[object(1, 5, &texture), plus(0x400A, 0, &fill)]);

    assert!(
        has(
            &svg,
            "pattern",
            &[("id", "defs0"), ("width", "2"), ("height", "1")]
        ),
        "{svg}"
    );
    assert!(svg.contains("href=\"data:image/bmp;base64,"), "{svg}");
    assert!(has(&svg, "path", &[("fill", "url(#defs0)")]), "{svg}");
}

#[test]
fn pens_stroke_with_width_caps_joins_and_dashes() {
    // A world-unit pen 2 wide under a world scale of 3, round start cap,
    // bevel join, miter limit 4, dashed.
    let optional: Vec<u8> = [u32s(&[2, 1]), lef(&[4.0]), u32s(&[1])].concat();
    let world_pen =
        pen(1, 0, 2.0, 0x02 | 0x08 | 0x10 | 0x20, &optional, &red());
    // A point-unit pen 3 wide (4 device pixels at 96 dpi) with custom
    // dash data (2, 1) and a dash offset of 1.
    let optional: Vec<u8> =
        [lef(&[1.0]), u32s(&[2]), lef(&[2.0, 1.0])].concat();
    let point_pen = pen(2, 3, 3.0, 0x80 | 0x100, &optional, &red());
    // A zero-width pixel pen is GDI+'s one-pixel pen.
    let hairline = pen(3, 2, 0.0, 0, &[], &red());
    let scale = plus(0x402E, 0, &lef(&[3.0, 3.0]));
    let svg = svg_of(&[
        world_pen,
        point_pen,
        hairline,
        scale,
        draw_rect(1, 1.0, 1.0, 10.0, 10.0),
        draw_rect(2, 1.0, 1.0, 10.0, 10.0),
        draw_rect(3, 1.0, 1.0, 10.0, 10.0),
    ]);

    assert!(svg.contains(r##"d="M 3 3 L 33 3 L 33 33 L 3 33 Z""##), "{svg}");
    assert!(
        has(
            &svg,
            "path",
            &[
                ("d", "M 3 3 L 33 3 L 33 33 L 3 33 Z"),
                ("stroke-width", "6"),
                ("stroke-linecap", "butt"),
                ("stroke-linejoin", "bevel"),
                ("stroke-miterlimit", "4"),
                ("stroke-dasharray", "18 6")
            ]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[
                ("stroke-width", "4"),
                ("stroke-linejoin", "miter"),
                ("stroke-dasharray", "8 4"),
                ("stroke-dashoffset", "4")
            ]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[
                ("stroke-width", "1"),
                ("stroke-linecap", "butt"),
                ("fill", "none")
            ]
        ),
        "{svg}"
    );
}

#[test]
fn an_inset_pen_strokes_inside_the_rectangle() {
    let optional = u32s(&[1]);
    let inset = pen(1, 0, 2.0, 0x200, &optional, &red());
    let svg = svg_of(&[inset, draw_rect(1, 0.0, 0.0, 10.0, 10.0)]);

    assert!(has(&svg, "path", &[("d", "M 1 1 L 9 1 L 9 9 L 1 9 Z")]), "{svg}");
}

#[test]
fn round_caps_apply_when_the_pen_is_solid() {
    let round = pen(1, 0, 1.0, 0x02, &u32s(&[2]), &red());
    let mut lines = u32s(&[2]);
    lines.extend(lef(&[0.0, 0.0, 10.0, 0.0]));
    let svg = svg_of(&[round, plus(0x400D, 1, &lines)]);

    assert!(
        has(
            &svg,
            "path",
            &[
                ("d", "M 0 0 L 10 0"),
                ("stroke", "#DC1E1E"),
                ("fill", "none"),
                ("stroke-width", "1"),
                ("stroke-linecap", "round")
            ]
        ),
        "{svg}"
    );
}

/// A path object of float points with plain point types.
fn path_object(id: u8, points: &[f32], types: &[u8]) -> Vec<u8> {
    let mut data = u32s(&[VERSION, u32::try_from(types.len()).unwrap(), 0]);
    data.extend(lef(points));
    data.extend(types);
    while data.len() % 4 != 0 {
        data.push(0);
    }
    object(3, id, &data)
}

#[test]
fn path_objects_draw_lines_beziers_and_closed_figures() {
    // Start, Bezier x3 and a line closing the figure.
    let path = path_object(
        1,
        &[0.0, 0.0, 10.0, 0.0, 20.0, 10.0, 20.0, 20.0, 0.0, 20.0],
        &[0x00, 0x03, 0x03, 0x03, 0x81],
    );
    // The same figure with RLE point types: one start, three Bezier and a
    // closing line.
    let mut rle = u32s(&[VERSION, 5, 0x1000]);
    rle.extend(lef(&[0.0, 0.0, 10.0, 0.0, 20.0, 10.0, 20.0, 20.0, 0.0, 20.0]));
    rle.extend([0x01, 0x00, 0x83, 0x03, 0x01, 0x81]);
    rle.extend([0, 0]);
    let fill = |id: u8| plus(0x4014, S | u16::from(id), &argb(255, 9, 9, 9));
    let svg = svg_of(&[
        path,
        object(3, 2, &rle),
        pen(3, 0, 1.0, 0, &[], &red()),
        fill(1),
        fill(2),
        plus(0x4015, 1, &u32s(&[3])),
    ]);

    let expected = r#"d="M 0 0 C 10 0 20 10 20 20 L 0 20 Z""#;
    assert_eq!(svg.matches(expected).count(), 3, "{svg}");
    assert!(
        has(&svg, "path", &[("fill-rule", "evenodd"), ("fill", "#090909")]),
        "{svg}"
    );
}

#[test]
fn world_transforms_prepend_and_append() {
    let translate = |append: bool| {
        plus(0x402D, if append { 0x2000 } else { 0 }, &lef(&[10.0, 0.0]))
    };
    let scale = plus(0x402E, 0, &lef(&[2.0, 2.0]));
    let unit = |c: u8| fill_rect(&argb(255, c, 0, 0), 1.0, 1.0, 1.0, 1.0);
    let reset = plus(0x402B, 0, &[]);
    let svg = svg_of(&[
        // Prepend: the translation applies before the scale.
        scale.clone(),
        translate(false),
        unit(1),
        reset.clone(),
        // Append: the translation applies after the scale.
        scale,
        translate(true),
        unit(2),
        reset,
        // Set and multiply (append) a matrix, then rotate by 90 degrees.
        plus(0x402A, 0, &lef(&[1.0, 0.0, 0.0, 1.0, 5.0, 5.0])),
        plus(0x402C, 0x2000, &lef(&[2.0, 0.0, 0.0, 2.0, 0.0, 0.0])),
        unit(3),
        plus(0x402B, 0, &[]),
        plus(0x402F, 0, &lef(&[90.0])),
        unit(4),
    ]);

    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 22 2 L 24 2 L 24 4 L 22 4 Z"), ("fill", "#010000")]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 12 2 L 14 2 L 14 4 L 12 4 Z"), ("fill", "#020000")]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 12 12 L 14 12 L 14 14 L 12 14 Z"), ("fill", "#030000")]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[("d", "M -1 1 L -1 2 L -2 2 L -2 1 Z"), ("fill", "#040000")]
        ),
        "{svg}"
    );
}

#[test]
fn page_units_scale_by_the_logical_dpi() {
    let page = |unit: u16, scale: f32| plus(0x4030, unit, &lef(&[scale]));
    let svg = svg_of(&[
        page(4, 1.0), // inch: 96 px
        fill_rect(&argb(255, 1, 0, 0), 0.0, 0.0, 1.0, 1.0),
        page(3, 2.0), // point at scale 2: 96 / 72 * 2 px
        fill_rect(&argb(255, 2, 0, 0), 0.0, 0.0, 9.0, 9.0),
        page(6, 1.0), // millimetre: 96 / 25.4 px
        fill_rect(&argb(255, 3, 0, 0), 0.0, 0.0, 25.4, 25.4),
        page(5, 1.0), // document: 96 / 300 px
        fill_rect(&argb(255, 4, 0, 0), 0.0, 0.0, 300.0, 300.0),
        page(1, 1.0), // display on a video display: a pixel
        fill_rect(&argb(255, 5, 0, 0), 0.0, 0.0, 7.0, 7.0),
    ]);

    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 0 0 L 96 0 L 96 96 L 0 96 Z"), ("fill", "#010000")]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 0 0 L 24 0 L 24 24 L 0 24 Z"), ("fill", "#020000")]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 0 0 L 96 0 L 96 96 L 0 96 Z"), ("fill", "#030000")]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 0 0 L 96 0 L 96 96 L 0 96 Z"), ("fill", "#040000")]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 0 0 L 7 0 L 7 7 L 0 7 Z"), ("fill", "#050000")]
        ),
        "{svg}"
    );
}

#[test]
fn save_restore_and_containers_bring_back_the_state() {
    let unit = |c: u8| fill_rect(&argb(255, c, 0, 0), 1.0, 1.0, 1.0, 1.0);
    let translate = plus(0x402D, 0, &lef(&[10.0, 10.0]));
    // BeginContainer mapping src (0, 0, 1, 1) onto dest (100, 0, 2, 2)
    // in pixels.
    let mut container = lef(&[100.0, 0.0, 2.0, 2.0, 0.0, 0.0, 1.0, 1.0]);
    container.extend(u32s(&[7]));
    let svg = svg_of(&[
        plus(0x4025, 0, &u32s(&[1])), // Save 1
        translate.clone(),
        unit(1),
        plus(0x4026, 0, &u32s(&[1])), // Restore 1
        unit(2),
        plus(0x4028, 0, &u32s(&[2])), // BeginContainerNoParams 2
        translate.clone(),
        unit(3),
        plus(0x4029, 0, &u32s(&[2])), // EndContainer 2
        translate,
        plus(0x4027, 2, &container), // BeginContainer 7
        unit(4),
        plus(0x4029, 0, &u32s(&[7])),
        plus(0x4026, 0, &u32s(&[99])), // an index never saved
        unit(5),
    ]);

    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 11 11 L 12 11 L 12 12 L 11 12 Z"), ("fill", "#010000")]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 1 1 L 2 1 L 2 2 L 1 2 Z"), ("fill", "#020000")]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 11 11 L 12 11 L 12 12 L 11 12 Z"), ("fill", "#030000")]
        ),
        "{svg}"
    );
    // Inside the container (1, 1) maps to (102, 2) and is then translated
    // by the enclosing world transform.
    assert!(
        has(
            &svg,
            "path",
            &[
                ("d", "M 112 12 L 114 12 L 114 14 L 112 14 Z"),
                ("fill", "#040000")
            ]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 11 11 L 12 11 L 12 12 L 11 12 Z"), ("fill", "#050000")]
        ),
        "{svg}"
    );
}

fn clip_rect(mode: u16, x: f32, y: f32, w: f32, h: f32) -> Vec<u8> {
    plus(0x4032, mode << 8, &lef(&[x, y, w, h]))
}

#[test]
fn clip_rectangles_become_clip_paths_and_masks() {
    let unit = |c: u8| fill_rect(&argb(255, c, 0, 0), 0.0, 0.0, 50.0, 50.0);
    let svg = svg_of(&[
        clip_rect(0, 0.0, 0.0, 10.0, 10.0),
        unit(1),
        clip_rect(1, 5.0, 5.0, 10.0, 10.0), // intersect
        unit(2),
        clip_rect(4, 6.0, 6.0, 2.0, 2.0), // exclude
        unit(3),
        plus(0x4031, 0, &[]), // ResetClip
        unit(4),
        clip_rect(0, 0.0, 0.0, 10.0, 10.0),
        plus(0x4035, 0, &lef(&[20.0, 30.0])), // OffsetClip
        unit(5),
    ]);

    assert!(
        has(
            &svg,
            "clipPath",
            &[("id", "defs0"), ("clipPathUnits", "userSpaceOnUse")]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 0 0 L 10 0 L 10 10 L 0 10 Z"), ("clip-rule", "evenodd")]
        ),
        "{svg}"
    );
    assert!(svg.contains(r##"<g clip-path="url(#defs0)" id="elem1"><path d="M 0 0 L 50 0 L 50 50 L 0 50 Z" fill="#010000""##), "{svg}");
    assert!(
        has(&svg, "clipPath", &[("id", "defs3"), ("clip-path", "url(#defs1)")]),
        "{svg}"
    );
    assert!(
        has(&svg, "g", &[("id", "elem1-1"), ("clip-path", "url(#defs3)")]),
        "{svg}"
    );
    assert!(has(&svg, "mask", &[("maskUnits", "userSpaceOnUse")]), "{svg}");
    assert!(has(&svg, "path", &[("fill", "#000000")]), "{svg}");
    assert!(svg.contains(r##"<g id="elem1-2" mask="url(#defs8)">"##), "{svg}");
    assert!(
        has(
            &svg,
            "path",
            &[
                ("d", "M 0 0 L 50 0 L 50 50 L 0 50 Z"),
                ("fill", "#040000"),
                ("id", "elem1-3")
            ]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[
                ("d", "M 20 30 L 30 30 L 30 40 L 20 40 Z"),
                ("clip-rule", "evenodd")
            ]
        ),
        "{svg}"
    );
}

/// A region object: the union of two rectangles.
fn union_region(id: u8) -> Vec<u8> {
    let mut data = u32s(&[VERSION, 3, 2, 0x1000_0000]);
    data.extend(lef(&[0.0, 0.0, 4.0, 4.0]));
    data.extend(u32s(&[0x1000_0000]));
    data.extend(lef(&[10.0, 0.0, 4.0, 4.0]));
    object(4, id, &data)
}

#[test]
fn regions_fill_and_clip() {
    let svg = svg_of(&[
        union_region(1),
        plus(0x4013, S | 1, &argb(255, 7, 7, 7)), // FillRegion
        plus(0x4034, 1, &[]),                     // SetClipRegion (replace)
        clip_rect(2, 50.0, 50.0, 1.0, 1.0),       // union with a third
        fill_rect(&red(), 0.0, 0.0, 99.0, 99.0),
    ]);

    // The union of two rectangle clip paths lists both.
    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 0 0 L 4 0 L 4 4 L 0 4 Z"), ("clip-rule", "evenodd")]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 10 0 L 14 0 L 14 4 L 10 4 Z"), ("clip-rule", "evenodd")]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[
                (
                    "d",
                    "M -10000000 -10000000 L 10000000 -10000000 L 10000000 10000000 L -10000000 10000000 Z"
                ),
                ("fill", "#070707")
            ]
        ),
        "{svg}"
    );
    assert!(
        has(
            &svg,
            "path",
            &[
                ("d", "M 50 50 L 51 50 L 51 51 L 50 51 Z"),
                ("clip-rule", "evenodd")
            ]
        ),
        "{svg}"
    );
    assert!(svg.contains(r##"<g clip-path="url(#defs"##), "{svg}");
}

#[test]
fn clear_paints_the_clip_area() {
    let svg = svg_of(&[plus(0x4009, 0, &argb(255, 1, 2, 3))]);

    assert!(
        has(
            &svg,
            "path",
            &[
                (
                    "d",
                    "M -10000000 -10000000 L 10000000 -10000000 L 10000000 10000000 L -10000000 10000000 Z"
                ),
                ("fill", "#010203")
            ]
        ),
        "{svg}"
    );
}

#[test]
fn curves_follow_the_cardinal_spline() {
    let pen = pen(1, 0, 1.0, 0, &[], &red());
    // DrawCurve with tension 0: straight segments, control points on the
    // chord ends.
    let mut curve = lef(&[0.0]);
    curve.extend(u32s(&[0, 2, 3]));
    curve.extend(lef(&[0.0, 0.0, 30.0, 0.0, 30.0, 30.0]));
    // DrawCurve with tension 1.5: the tangent at a point is half the chord
    // between its neighbours.
    let mut tense = lef(&[1.5]);
    tense.extend(u32s(&[1, 1, 3]));
    tense.extend(lef(&[0.0, 0.0, 30.0, 0.0, 30.0, 30.0]));
    // DrawBeziers: one segment.
    let mut bez = u32s(&[4]);
    bez.extend(lef(&[0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0]));
    // DrawClosedCurve and FillClosedCurve over a triangle.
    let mut closed = lef(&[0.5]);
    closed.extend(u32s(&[3]));
    closed.extend(lef(&[0.0, 0.0, 60.0, 0.0, 30.0, 60.0]));
    let mut fill_closed = argb(255, 8, 8, 8);
    fill_closed.extend(lef(&[0.5]));
    fill_closed.extend(u32s(&[3]));
    fill_closed.extend(lef(&[0.0, 0.0, 60.0, 0.0, 30.0, 60.0]));
    let svg = svg_of(&[
        pen,
        plus(0x4018, 1, &curve),
        plus(0x4018, 1, &tense),
        plus(0x4019, 1, &bez),
        plus(0x4017, 1, &closed),
        plus(0x4016, S | 0x2000, &fill_closed),
    ]);

    assert!(
        svg.contains(r##"d="M 0 0 C 0 0 30 0 30 0 C 30 0 30 30 30 30""##),
        "{svg}"
    );
    // From (30, 0) to (30, 30): first control (30,0) + (30,30)-(0,0) / 2.
    assert!(svg.contains(r##"d="M 30 0 C 45 15 30 15 30 30""##), "{svg}");
    assert!(svg.contains(r##"d="M 0 0 C 1 2 3 4 5 6""##), "{svg}");
    assert!(
        path_data(&svg).iter().any(|d| d.starts_with("M 0 0 C")
            && d.ends_with('Z')
            && d.matches('C').count() == 3),
        "{svg}"
    );
    assert!(
        has(&svg, "path", &[("fill", "#080808"), ("fill-rule", "nonzero")]),
        "{svg}"
    );
}

#[test]
fn arcs_and_pies_start_and_sweep_like_gdi_plus() {
    let pen = pen(1, 0, 1.0, 0, &[], &red());
    let arc = |start: f32, sweep: f32| {
        let mut data = lef(&[start, sweep]);
        data.extend(lef(&[0.0, 0.0, 20.0, 10.0]));
        data
    };
    let mut fill_pie = argb(255, 4, 4, 4);
    fill_pie.extend(arc(0.0, 90.0));
    let svg = svg_of(&[
        pen,
        plus(0x4012, 1, &arc(0.0, 90.0)), // DrawArc
        plus(0x4011, 1, &arc(45.0, -90.0)), // DrawPie
        plus(0x4010, S, &fill_pie),       // FillPie
    ]);

    // A quarter arc from (20, 5) to (10, 10).
    let d = attr(&svg, "d=\"M 20 5 C", "d");
    let n = numbers(&d);
    assert_eq!(n[n.len() - 2..], [10.0, 10.0], "{d}");
    // The pie starts at the centre; its ray at 45 degrees meets the
    // ellipse where x - 10 = y - 5 = 10 * 5 / sqrt(125).
    let pie = attr(&svg, "d=\"M 10 5 L 14.472 9.472", "d");
    assert!(pie.ends_with('Z'), "{pie}");
    assert!(has(&svg, "path", &[("fill", "#040404")]), "{svg}");
    assert!(
        path_data(&svg).iter().any(|d| d.starts_with("M 10 5 L 20 5 C")),
        "{svg}"
    );
}

fn font(id: u8, family: &str, em: f32, unit: u32, style: u32) -> Vec<u8> {
    let name: Vec<u16> = family.encode_utf16().collect();
    let mut data = u32s(&[VERSION]);
    data.extend(lef(&[em]));
    data.extend(u32s(&[unit, style, 0, u32::try_from(name.len()).unwrap()]));
    for u in name {
        data.extend(u.to_le_bytes());
    }
    while data.len() % 4 != 0 {
        data.push(0);
    }
    object(6, id, &data)
}

#[test]
fn strings_are_written_as_text_in_the_font() {
    let text: Vec<u16> = "Hi".encode_utf16().collect();
    let mut draw_string = argb(255, 1, 1, 1);
    draw_string.extend(u32s(&[0xFFFF_FFFF, 2]));
    draw_string.extend(lef(&[10.0, 20.0, 0.0, 0.0]));
    for u in &text {
        draw_string.extend(u.to_le_bytes());
    }
    // DrawDriverString of "Ab" with Unicode code points at two positions.
    let mut driver = argb(255, 2, 2, 2);
    driver.extend(u32s(&[0x1, 0, 2]));
    for u in "Ab".encode_utf16() {
        driver.extend(u.to_le_bytes());
    }
    driver.extend(lef(&[5.0, 50.0, 15.0, 50.0]));
    // The same with glyph indices only: skipped.
    let mut glyphs = argb(255, 3, 3, 3);
    glyphs.extend(u32s(&[0, 0, 2]));
    glyphs.extend(7_u16.to_le_bytes());
    glyphs.extend(8_u16.to_le_bytes());
    glyphs.extend(lef(&[5.0, 50.0, 15.0, 50.0]));
    let svg = svg_of(&[
        font(1, "Arial", 12.0, 3, 0x1 | 0x2), // 12 pt bold italic: 16 px
        plus(0x401C, S | 1, &draw_string),
        plus(0x4036, S | 1, &driver),
        plus(0x4036, S | 1, &glyphs),
    ]);

    assert!(
        has(
            &svg,
            "text",
            &[
                ("font-family", "Arial"),
                ("font-size", "16"),
                ("font-weight", "bold"),
                ("font-style", "italic"),
                ("x", "10"),
                ("y", "34.4"),
                ("text-anchor", "start"),
                ("fill", "#010101")
            ]
        ),
        "{svg}"
    );
    assert!(svg.contains(">Hi</text>"), "{svg}");
    assert!(
        has(
            &svg,
            "text",
            &[("x", "5 15"), ("y", "50 50"), ("fill", "#020202")]
        ),
        "{svg}"
    );
    assert!(svg.contains(">Ab</text>"), "{svg}");
    assert!(!svg.contains("#030303"), "{svg}");
}

#[test]
fn images_draw_through_the_transform_and_onto_three_points() {
    let mut draw_image = u32s(&[0, 2]);
    draw_image.extend(lef(&[0.0, 0.0, 2.0, 1.0, 10.0, 10.0, 20.0, 10.0]));
    let mut points = u32s(&[0, 2]);
    points.extend(lef(&[0.0, 0.0, 2.0, 1.0]));
    points.extend(u32s(&[3]));
    points.extend(lef(&[10.0, 0.0, 30.0, 0.0, 10.0, 5.0]));
    let svg = svg_of(&[
        object(5, 1, &bitmap_image()),
        plus(0x401A, 1, &draw_image),
        plus(0x402D, 0, &lef(&[1.0, 2.0])),
        plus(0x401A, 1, &draw_image),
        plus(0x401B, 1, &points),
    ]);

    assert!(
        has(
            &svg,
            "svg",
            &[
                ("id", "elem1"),
                ("x", "10"),
                ("y", "10"),
                ("width", "20"),
                ("height", "10"),
                ("viewBox", "0 0 2 1"),
                ("preserveAspectRatio", "none")
            ]
        ),
        "{svg}"
    );
    assert!(svg.contains(r##"<g id="elem1-1" transform="matrix(1 0 0 1 1 2)"><svg height="10""##), "{svg}");
    assert!(svg.contains(r##"<g id="elem1-2" transform="matrix(20 0 0 5 11 2)"><svg height="1" preserveAspectRatio="none" viewBox="0 0 2 1" width="1" x="0" y="0">"##), "{svg}");
}

#[test]
fn a_dual_metafile_draws_none_of_its_emf_plus_records() {
    let svg = svg_with(
        true,
        &[
            fill_rect(&red(), 8.0, 8.0, 176.0, 80.0),
            plus(0x4009, 0, &argb(255, 1, 2, 3)),
            clip_rect(0, 0.0, 0.0, 1.0, 1.0),
        ],
    );

    assert!(!svg.contains("<path"), "{svg}");
    assert!(!svg.contains("<defs"), "{svg}");
}

#[test]
fn unusable_records_are_skipped() {
    let mut nan = argb(255, 1, 0, 0);
    nan.extend(u32s(&[1]));
    nan.extend(lef(&[f32::NAN, 0.0, 1.0, 1.0]));
    let svg = svg_of(&[
        plus(0x4100, 0, &[1, 2, 3, 4]), // an unknown record type
        plus(0x400A, S, &nan),          // a rectangle at NaN
        plus(0x402A, 0, &lef(&[f32::INFINITY, 0.0, 0.0, 1.0, 0.0, 0.0])),
        plus(0x400A, 0, &[u32s(&[7, 1]), lef(&[0.0, 0.0, 1.0, 1.0])].concat()), // brush 7 is undefined
        plus(0x4015, 9, &u32s(&[9])), // path and pen undefined
        plus(0x4030, 2, &lef(&[0.0])), // page scale 0
        fill_rect(&argb(255, 2, 0, 0), 1.0, 1.0, 1.0, 1.0),
    ]);

    assert!(!svg.contains("NaN") && !svg.contains("#010000"), "{svg}");
    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 1 1 L 2 1 L 2 2 L 1 2 Z"), ("fill", "#020000")]
        ),
        "{svg}"
    );
}

#[test]
fn many_combined_clips_stay_shallow() {
    // Every intersecting clip record nests the region one level deeper;
    // walking a region tens of thousands of levels deep would exhaust
    // the stack.
    let mut records = vec![clip_rect(0, 0.0, 0.0, 100.0, 100.0)];
    for i in 0..60_000_u16 {
        records.push(clip_rect(1, f32::from(i % 7), 0.0, 100.0, 100.0));
    }
    records.push(plus(0x4035, 0, &lef(&[1.0, 2.0]))); // OffsetClip
    records.push(fill_rect(&red(), 0.0, 0.0, 10.0, 10.0));
    // The records go through more bytes than those of one metafile may.
    let left = Rc::new(Cell::new(usize::MAX));
    let emf = plus_file(false, &records);
    let svg = convert_to_svg_within(emf.as_slice(), &left).unwrap();
    let svg = String::from_utf8(svg).unwrap();

    assert!(
        has(
            &svg,
            "path",
            &[("d", "M 0 0 L 10 0 L 10 10 L 0 10 Z"), ("fill", "#DC1E1E")]
        ),
        "the fill is drawn"
    );
    assert!(
        has(&svg, "path", &[("transform", "translate(1 2)")]),
        "the written clip is moved"
    );
}
