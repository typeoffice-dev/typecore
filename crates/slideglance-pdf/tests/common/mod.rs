//! What the export tests share: display lists built item by item, the
//! pictures and the face they draw with.

#![allow(dead_code, reason = "each test file uses the helpers it needs")]

use std::sync::Arc;

use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::{
    DisplayList, FaceRef, Fill, FillRule, Glyph, GlyphRun, Item, Paint, Path, PathItem, Point, Rect,
};
use slideglance_font::FontFace;
use slideglance_pdf::{PdfOptions, PdfOutput, PdfPage, export};

pub fn color(hex: &str, alpha: f64) -> ResolvedColor {
    ResolvedColor::new(Rgb::from_hex(hex).expect("a colour"), alpha)
}

pub fn solid(hex: &str) -> Fill {
    Fill {
        paint: Paint::Solid(color(hex, 1.0)),
        rule: FillRule::NonZero,
    }
}

pub fn rect(x: f64, y: f64, w: f64, h: f64) -> Path {
    Path::rect(Rect::new(x, y, w, h)).expect("a rectangle")
}

pub fn filled(path: Path, hex: &str) -> Item {
    Item::Path(PathItem::filled(path, solid(hex)))
}

/// A 960 by 540 px slide drawing `items`.
pub fn slide(items: Vec<Item>) -> DisplayList {
    let mut list = DisplayList::new(960.0, 540.0).expect("a list");
    list.items = items;
    list
}

/// `list` exported alone with no faces.
pub fn export_one(list: &DisplayList) -> PdfOutput {
    export(&[PdfPage::new(list, &[])], &PdfOptions::default()).expect("export")
}

/// The repository's DejaVu Sans.
pub fn dejavu() -> Arc<FontFace> {
    let bytes = include_bytes!("../../../../testing/fixtures/fonts/DejaVuSans.ttf");
    Arc::new(FontFace::from_bytes(bytes.to_vec(), 0).expect("DejaVu Sans parses"))
}

/// The face table entry DejaVu Sans is drawn as.
pub fn dejavu_ref() -> FaceRef {
    FaceRef {
        family: "DejaVu Sans".to_owned(),
        weight: 400,
        italic: false,
    }
}

/// A run of `text` in `face` at `size` px from `origin`, one glyph per
/// character at the face's own advances, filled black, the face added to
/// `list`'s table.
pub fn run(
    list: &mut DisplayList,
    face: &FontFace,
    text: &str,
    size: f64,
    origin: Point,
) -> GlyphRun {
    let id = list.add_face(dejavu_ref()).expect("a face id");
    let scale = size / f64::from(face.units_per_em());
    let mut x = 0.0;
    let glyphs = text
        .chars()
        .enumerate()
        .map(|(i, ch)| {
            let gid = face.glyph_index(ch);
            let advance = gid
                .and_then(|g| face.glyph_hor_advance(g))
                .map_or(0.0, |a| f64::from(a) * scale);
            let glyph = Glyph {
                id: gid.map_or(0, |g| g.0),
                cluster: i,
                x,
                y: 0.0,
                advance,
                rotate: 0.0,
            };
            x += advance;
            glyph
        })
        .collect();
    let mut run = GlyphRun::new(id, size, origin, text.to_owned(), glyphs).expect("a run");
    run.fill = Some(solid("000000"));
    run
}

/// A PNG of `width` by `height` straight RGBA `pixels`.
pub fn png(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("a header");
    writer.write_image_data(pixels).expect("the pixels");
    writer.finish().expect("the end");
    out
}

/// An 8 by 8 JPEG a real encoder wrote.
pub fn jpeg() -> Vec<u8> {
    include_bytes!("../../../slideglance-image/testdata/flat-8x8.jpg").to_vec()
}
