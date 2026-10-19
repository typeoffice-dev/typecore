//! Memory: a document interns each face and each picture once however many
//! pages draw it, and an export keeps nothing once it returns.

mod common;

use std::sync::Arc;

use slideglance_draw::{
    DisplayList, ImageData, ImageFormat, Item, Picture, Point, Rect, SvgOrigin,
};
use slideglance_font::FontFace;
use slideglance_pdf::{PdfOptions, PdfOutput, PdfPage, export};
use slideglance_pdf_inspect::count;

use common::{dejavu, png, run, slide};

/// How many times the operation is repeated, and how many pages draw the
/// same slide.
const K: usize = 16;

/// An SVG picture holding text, which loads the page's faces for it.
const SVG_WITH_TEXT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><text x="1" y="16" font-family="DejaVu Sans" font-size="14">Hi</text></svg>"##;

/// A slide drawing a run in `face`, a PNG twice and an SVG picture with
/// text.
fn busy_slide(face: &FontFace) -> DisplayList {
    let mut list = slide(Vec::new());
    let text = run(&mut list, face, "Hello", 24.0, Point::new(10.0, 40.0));
    let mut image = |format, bytes: Vec<u8>, width, height| {
        list.add_image(ImageData {
            format,
            bytes: Arc::from(bytes),
            width,
            height,
        })
        .expect("an image")
    };
    let green = image(ImageFormat::Png, png(1, 1, &[0, 255, 0, 255]), 1, 1);
    let svg = image(
        ImageFormat::Svg(SvgOrigin::Blip),
        SVG_WITH_TEXT.as_bytes().to_vec(),
        40,
        20,
    );
    let picture = |id, x| {
        Item::Picture(Picture::new(id, Rect::new(x, 100.0, 40.0, 20.0), None).expect("a picture"))
    };
    list.items = vec![
        Item::Glyphs(text),
        picture(green, 0.0),
        picture(green, 50.0),
        picture(svg, 100.0),
    ];
    list
}

/// The references held to the caller's face, its font file and the
/// list's picture bytes.
fn holders(face: &Arc<FontFace>, list: &DisplayList) -> Vec<usize> {
    let file = face.shared_data();
    let mut counts = vec![Arc::strong_count(face), Arc::strong_count(&file) - 1];
    counts.extend(list.images().iter().map(|i| Arc::strong_count(&i.bytes)));
    counts
}

fn exported(list: &DisplayList, faces: &[Arc<FontFace>], pages: usize) -> PdfOutput {
    let pages: Vec<PdfPage<'_>> = (0..pages).map(|_| PdfPage::new(list, faces)).collect();
    export(&pages, &PdfOptions::default()).expect("export")
}

#[test]
fn many_pages_embed_one_face_and_one_picture_and_exports_keep_nothing() {
    let face = dejavu();
    let faces = vec![face.clone()];
    let list = busy_slide(&face);
    let before = holders(&face, &list);
    let one = exported(&list, &faces, 1);
    let many = exported(&list, &faces, K);
    assert_eq!(count(&many.pdf, b"/FontFile2"), 1, "one embedded face");
    assert!(
        count(&one.pdf, b"/Subtype /Image") > 0,
        "the PNG is an image"
    );
    assert_eq!(
        count(&many.pdf, b"/Subtype /Image"),
        count(&one.pdf, b"/Subtype /Image"),
        "the pictures of every page are the first page's"
    );
    for _ in 0..K {
        assert_eq!(exported(&list, &faces, K).pdf, many.pdf);
    }
    drop((one, many));
    assert_eq!(
        holders(&face, &list),
        before,
        "nothing the export was handed is held"
    );
}
