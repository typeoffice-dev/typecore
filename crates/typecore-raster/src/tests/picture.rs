//! Pictures: decoded pixels, encoded files, crops, opacity and SVG.

use std::io::Cursor;

use image::ExtendedColorType;
use image::codecs::webp::WebPEncoder;
use tiff::encoder::{TiffEncoder, colortype};
use typecore_draw::{Alpha, ImageData, ImageFormat, Opacity, Picture, SvgOrigin};
use typecore_image::{SvgFonts, SvgLoss, read_svg};

use super::*;

/// A 2 by 1 picture: red, then blue, straight.
fn red_blue() -> ImageData {
    ImageData::rgba8(
        2,
        1,
        Alpha::Straight,
        Arc::from(&[255u8, 0, 0, 255, 0, 0, 255, 255][..]),
    )
    .expect("pixels")
}

fn picture_list(image: ImageData, dest: Rect, source: Option<Rect>) -> (DisplayList, Picture) {
    let mut l = list(Vec::new());
    let id = l.add_image(image).expect("an id");
    let picture = Picture::new(id, dest, source).expect("a picture");
    (l, picture)
}

#[test]
fn a_picture_maps_its_pixels_onto_its_destination() {
    let (mut l, picture) = picture_list(red_blue(), Rect::new(0.0, 0.0, 20.0, 10.0), None);
    l.items = vec![Item::Picture(picture)];
    let raster = drawn(&l);
    assert_eq!(px(&raster, 2, 5), [255, 0, 0, 255]);
    assert_eq!(px(&raster, 17, 5), [0, 0, 255, 255]);
    assert_eq!(px(&raster, 25, 5), [0; 4], "nothing past the destination");
}

#[test]
fn a_picture_decoded_reduced_still_fills_its_destination() {
    // 4097 by 3072 pixels, past the decoder's budget: decoded at 2049 by 1536 and
    // stretched back over the picture's own size. Red left of x = 2048, blue from it.
    let (w, h) = (4097usize, 3072usize);
    let row: Vec<u8> = (0..w)
        .flat_map(|x| {
            if x < 2048 {
                [255, 0, 0, 255]
            } else {
                [0, 0, 255, 255]
            }
        })
        .collect();
    let bytes: Vec<u8> = row.iter().copied().cycle().take(w * h * 4).collect();
    let image = ImageData::rgba8(4097, 3072, Alpha::Straight, Arc::from(bytes)).expect("pixels");
    let (mut l, picture) = picture_list(image, Rect::new(0.0, 0.0, 40.0, 20.0), None);
    l.items = vec![Item::Picture(picture)];
    let raster = drawn(&l);
    assert_eq!(px(&raster, 15, 10), [255, 0, 0, 255]);
    assert_eq!(px(&raster, 25, 10), [0, 0, 255, 255]);
}

#[test]
fn a_source_rectangle_crops_the_picture() {
    // Red, blue, blue, red: the middle two kept.
    let image = ImageData::rgba8(
        4,
        1,
        Alpha::Straight,
        Arc::from(
            &[
                255u8, 0, 0, 255, 0, 0, 255, 255, 0, 0, 255, 255, 255, 0, 0, 255,
            ][..],
        ),
    )
    .expect("pixels");
    let (mut l, picture) = picture_list(
        image,
        Rect::new(0.0, 0.0, 20.0, 10.0),
        Some(Rect::new(1.0, 0.0, 2.0, 1.0)),
    );
    l.items = vec![Item::Picture(picture)];
    let raster = drawn(&l);
    // Between the kept pixels' centres the picture is blue alone; nearer
    // the cut, bilinear sampling reads the neighbour too, as SVG viewers do.
    for x in 5..15 {
        assert_eq!(px(&raster, x, 5), [0, 0, 255, 255], "{x}");
    }
    assert_eq!(px(&raster, 25, 5), [0; 4]);
}

#[test]
fn a_pictures_opacity_fades_it() {
    let (mut l, mut picture) = picture_list(red_blue(), Rect::new(0.0, 0.0, 20.0, 10.0), None);
    picture.opacity = Opacity::new(0.5).expect("an opacity");
    l.items = vec![Item::Picture(picture)];
    assert!(near(px(&drawn(&l), 2, 5), [128, 0, 0, 128], 1));
}

#[test]
fn premultiplied_pixels_are_drawn_as_they_are() {
    let image = ImageData::rgba8(
        1,
        1,
        Alpha::Premultiplied,
        Arc::from(&[64u8, 0, 0, 128][..]),
    )
    .expect("pixels");
    let (mut l, picture) = picture_list(image, Rect::new(0.0, 0.0, 10.0, 10.0), None);
    l.items = vec![Item::Picture(picture)];
    assert!(near(px(&drawn(&l), 5, 5), [64, 0, 0, 128], 1));
}

/// A 1 by 1 PNG of one opaque green pixel.
pub(super) fn green_png() -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().expect("a header");
    writer.write_image_data(&[0, 255, 0, 255]).expect("a pixel");
    writer.finish().expect("the end");
    out
}

#[test]
fn an_encoded_picture_is_decoded() {
    let image = ImageData {
        format: ImageFormat::Png,
        bytes: Arc::from(green_png()),
        width: 1,
        height: 1,
    };
    let (mut l, picture) = picture_list(image, Rect::new(5.0, 5.0, 10.0, 10.0), None);
    l.items = vec![Item::Picture(picture)];
    assert_eq!(px(&drawn(&l), 8, 8), [0, 255, 0, 255]);
}

/// A 1 by 1 TIFF and a 1 by 1 lossless WebP, each of one opaque green
/// pixel.
fn green_tiff_and_webp() -> [ImageData; 2] {
    let mut tiff = Cursor::new(Vec::new());
    TiffEncoder::new(&mut tiff)
        .expect("an encoder")
        .write_image::<colortype::RGB8>(1, 1, &[0, 255, 0])
        .expect("a TIFF");
    let mut webp = Vec::new();
    WebPEncoder::new_lossless(&mut webp)
        .encode(&[0, 255, 0, 255], 1, 1, ExtendedColorType::Rgba8)
        .expect("a WebP");
    [
        (ImageFormat::Tiff, tiff.into_inner()),
        (ImageFormat::Webp, webp),
    ]
    .map(|(format, bytes)| ImageData {
        format,
        bytes: Arc::from(bytes),
        width: 1,
        height: 1,
    })
}

#[test]
fn a_tiff_and_a_webp_picture_are_decoded() {
    for image in green_tiff_and_webp() {
        let format = image.format;
        let (mut l, picture) = picture_list(image, Rect::new(5.0, 5.0, 10.0, 10.0), None);
        l.items = vec![Item::Picture(picture)];
        assert_eq!(px(&drawn(&l), 8, 8), [0, 255, 0, 255], "{format:?}");
    }
}

fn svg(text: &str, width: u32, height: u32) -> ImageData {
    ImageData {
        format: ImageFormat::Svg(SvgOrigin::Blip),
        bytes: Arc::from(text.as_bytes()),
        width,
        height,
    }
}

#[test]
fn an_svg_picture_is_drawn_from_its_own_items_into_its_destination() {
    let image = svg(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="5" height="10" fill="#FF0000"/></svg>"##,
        10,
        10,
    );
    let (mut l, picture) = picture_list(image, Rect::new(10.0, 0.0, 20.0, 20.0), None);
    l.items = vec![Item::Picture(picture)];
    let raster = drawn(&l);
    // Its left half, red, stretched to 10 px.
    assert_eq!(px(&raster, 12, 10), [255, 0, 0, 255]);
    assert_eq!(px(&raster, 25, 10), [0; 4]);
    assert!(raster.losses.is_empty());
}

#[test]
fn an_svg_picture_is_cut_to_its_destination() {
    let image = svg(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect x="-10" width="30" height="10" fill="#FF0000"/></svg>"##,
        10,
        10,
    );
    let (mut l, picture) = picture_list(image, Rect::new(10.0, 0.0, 10.0, 10.0), None);
    l.items = vec![Item::Picture(picture)];
    let raster = drawn(&l);
    assert_eq!(px(&raster, 15, 5), [255, 0, 0, 255]);
    assert_eq!(px(&raster, 5, 5), [0; 4]);
    assert_eq!(px(&raster, 25, 5), [0; 4]);
}

#[test]
fn what_an_svg_picture_cannot_draw_is_reported() {
    let image = svg(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><text x="1" y="8">Hi</text></svg>"##,
        10,
        10,
    );
    let (mut l, picture) = picture_list(image, Rect::new(0.0, 0.0, 10.0, 10.0), None);
    l.items = vec![Item::Picture(picture)];
    // No glyph run, so no face to set the picture's text in.
    assert_eq!(drawn(&l).losses, vec![SvgLoss::Text]);
}

/// A 10 by 10 SVG picture: a red rectangle over its left half, every
/// pixel spread one filter pixel to each side by a convolution, so how far
/// the red reaches past x = 5 is one pixel of the raster the filter is
/// computed on. `tag` makes the bytes, and so the print raster cache's
/// entry, the calling test's own.
pub(super) fn spread_svg(tag: &str) -> ImageData {
    svg(
        &format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" id="{tag}"><filter id="f" filterUnits="userSpaceOnUse" x="0" y="0" width="10" height="10"><feConvolveMatrix order="3" kernelMatrix="0 0 0 1 1 1 0 0 0" divisor="1"/></filter><rect width="5" height="10" fill="#FF0000" filter="url(#f)"/></svg>"##
        ),
        10,
        10,
    )
}

#[test]
fn a_filtered_svg_picture_is_drawn_as_vectors_and_printed_on_the_300_dpi_grid() {
    let image = spread_svg("print-raster");
    let (mut l, picture) = picture_list(image.clone(), Rect::new(0.0, 0.0, 10.0, 10.0), None);
    l.items = vec![Item::Picture(picture)];
    // A PNG draws the picture's items at its own pixels: the red fills the
    // pixel past the rectangle.
    let raster = drawn(&l);
    assert_eq!(raster.printed(), (0, 0));
    assert_eq!(px(&raster, 5, 5)[3], 255);
    // The print raster computes the filter on the 300 dpi grid: 32 pixels
    // over the 10 px box, the red one grid pixel past x = 15.6.
    let svg = read_svg(&image.bytes, 10.0, 10.0, &SvgFonts::new(&[])).expect("a picture");
    let printed = print_raster(
        &image,
        &svg,
        &[],
        Affine::IDENTITY,
        Rect::new(0.0, 0.0, 40.0, 20.0),
    )
    .expect("drawn")
    .expect("visible");
    let (w, h) = (printed.raster.width(), printed.raster.height());
    assert_eq!((w, h), (32, 32));
    assert_eq!(printed.raster.printed(), (1, 0));
    assert!(px(&printed.raster, 16, 16)[3] > 0, "spread one grid pixel");
    assert_eq!(px(&printed.raster, 18, 16), [0; 4], "and no further");
}

#[test]
fn a_print_raster_lies_on_the_300_dpi_grid_of_the_slide() {
    // PowerPoint 16.114's rasters for these boxes, all at 180, 120 px.
    for ((w, h), want) in [
        ((600.0, 450.0), (1876, 1407)),
        ((333.0, 251.0), (1042, 785)),
        ((100.0, 77.0), (313, 241)),
        ((601.0, 450.0), (1879, 1407)),
    ] {
        let print = print_box(180.0, 120.0, w, h);
        assert_eq!((print.width, print.height), want, "a {w} by {h} box");
        assert_eq!((print.x, print.y), (562.0, 375.0));
    }
    // Past MAX_PIXELS the grid is coarser, the raster within the limit.
    let big = print_box(0.0, 0.0, 10_000.0, 10_000.0);
    assert!(u64::from(big.width) * u64::from(big.height) <= MAX_PIXELS);
    assert!(big.scale < PRINT_DPI / 96.0);
}

/// A `width` by `height` RGBA PNG of pixels from a fixed sequence; the alpha is `alpha(i)` of the
/// pixel's number.
fn noise_png(width: u32, height: u32, alpha: impl Fn(usize) -> u8) -> Vec<u8> {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 24) as u8
    };
    let mut raw = Vec::new();
    for i in 0..(width * height) as usize {
        raw.extend_from_slice(&[next(), next(), next(), alpha(i)]);
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().expect("a header");
    writer.write_image_data(&raw).expect("pixels");
    writer.finish().expect("the end");
    out
}

/// The pixel-by-pixel rule: a colour times the alpha, plus half a level, over 255.
fn reference(image: &ImageData) -> Vec<[u8; 4]> {
    let pixels = typecore_image::decode(image).expect("decoded");
    let typecore_image::Samples::Eight(v) = pixels.samples else {
        panic!("an 8-bit picture");
    };
    v.as_chunks::<4>()
        .0
        .iter()
        .map(|px| {
            let a = u16::from(px[3]);
            let mul = |c: u8| ((u16::from(c) * a + 127) / 255) as u8;
            [mul(px[0]), mul(px[1]), mul(px[2]), px[3]]
        })
        .collect()
}

#[test]
fn eight_bit_pictures_premultiply_to_the_same_pixels_whatever_their_alpha() {
    type Alpha = Box<dyn Fn(usize) -> u8>;
    let cases: [(&str, Alpha); 4] = [
        ("opaque", Box::new(|_| 255)),
        (
            "one clear pixel",
            Box::new(|i| if i == 700 { 254 } else { 255 }),
        ),
        ("every level", Box::new(|i| (i % 256) as u8)),
        ("clear", Box::new(|_| 0)),
    ];
    for (name, alpha) in cases {
        let image = ImageData {
            format: ImageFormat::Png,
            bytes: Arc::from(noise_png(41, 29, &alpha)),
            width: 41,
            height: 29,
        };
        let pixmap =
            crate::picture::premultiplied(&image, typecore_image::MAX_PIXELS).expect("a pixmap");
        let want = reference(&image);
        let got: Vec<[u8; 4]> = pixmap.data().iter().map(|p| [p.r, p.g, p.b, p.a]).collect();
        assert_eq!(got, want, "{name}");
    }
}

/// A picture whose file does not decode leaves the page drawn: its frame is a white box, the
/// raster reports it with why, and a caller's cache keeps that it failed so the next call does
/// not decode it again (PowerPoint 16.114 draws such a picture as a box, measured).
#[test]
fn a_picture_that_does_not_decode_is_a_white_box_the_raster_reports() {
    let image = ImageData {
        format: ImageFormat::Png,
        bytes: Arc::from(vec![7u8; 64]),
        width: 10,
        height: 10,
    };
    let (mut l, picture) = picture_list(image, Rect::new(5.0, 5.0, 10.0, 10.0), None);
    l.items = vec![
        filled(rect(0.0, 0.0, 40.0, 20.0), "#FF0000"),
        Item::Picture(picture),
    ];
    let cache = ImageCache::default();
    let r = render_cached(&l, &[], 1.0, Some(&cache)).expect("the page is drawn");
    assert_eq!(r.undrawn.len(), 1);
    assert_eq!(r.undrawn[0].frame, [5.0, 5.0, 10.0, 10.0]);
    assert_eq!(px(&r, 10, 10), [255, 255, 255, 255], "the frame is white");
    assert_eq!(px(&r, 1, 1), [255, 0, 0, 255], "the rest is drawn");
    assert_eq!(r.decoded(), 1, "tried once");
    let again = render_cached(&l, &[], 1.0, Some(&cache)).expect("drawn again");
    assert_eq!(
        again.decoded(),
        0,
        "the cache keeps that it does not decode"
    );
    assert_eq!(again.undrawn.len(), 1);
}

/// An SVG document the reader refuses is a box as well, and is read once however many elements
/// draw it.
#[test]
fn an_svg_picture_that_does_not_read_is_a_white_box_the_raster_reports() {
    let mut image = spread_svg("refused");
    image.bytes = Arc::from(&b"<svg"[..]);
    let (mut l, picture) = picture_list(image, Rect::new(5.0, 5.0, 10.0, 10.0), None);
    l.items = vec![filled(rect(0.0, 0.0, 40.0, 20.0), "#FF0000")];
    l.items
        .extend((0..50).map(|_| Item::Picture(picture.clone())));
    let r = drawn(&l);
    assert_eq!((r.undrawn.len(), r.decoded()), (50, 1));
    assert_eq!(px(&r, 10, 10), [255, 255, 255, 255], "the frame is white");
    assert_eq!(px(&r, 1, 1), [255, 0, 0, 255], "the rest is drawn");
}

/// The pictures of a page are read within one amount: past it a picture is a box, and drawn
/// again with what an earlier call decoded the page is the same.
#[test]
fn the_pictures_of_a_page_are_read_within_one_amount() {
    // Each states more pixels than a fifth of the amount, and none decodes.
    let stated = |tag: u8| ImageData {
        format: ImageFormat::Png,
        bytes: Arc::from(vec![tag; 16]),
        width: 60_000,
        height: 15_000,
    };
    let small = |tag: u8| ImageData::rgba8(1, 1, Alpha::Straight, Arc::from(vec![tag, 0, 0, 255]));
    let mut l = DisplayList::new(40.0, 20.0).expect("a list");
    let at = Rect::new(5.0, 5.0, 10.0, 10.0);
    let mut place = |image: ImageData| {
        let id = l.add_image(image).expect("an image");
        Item::Picture(Picture::new(id, at, None).expect("a picture"))
    };
    let mut items: Vec<Item> = (0..9).map(|tag| place(stated(tag))).collect();
    items.extend((0..3).map(|tag| place(small(tag).expect("a pixel"))));
    l.items = items;
    let cache = ImageCache::default();
    let first = render_cached(&l, &[], 1.0, Some(&cache)).expect("drawn");
    // Four were tried and five refused unread; the small ones are drawn.
    assert_eq!((first.undrawn.len(), first.decoded()), (9, 4 + 3));
    let again = render_cached(&l, &[], 1.0, Some(&cache)).expect("drawn");
    assert_eq!((again.undrawn.len(), again.decoded()), (9, 0));
    assert_eq!(again.premultiplied(), first.premultiplied());
}

/// A picture whose bytes no reader recognises is drawn as a white box over its destination and
/// reported, as a picture that does not decode is.
#[test]
fn a_picture_no_reader_recognises_is_a_white_box_the_raster_reports() {
    let image = ImageData::unread(Arc::from(vec![7u8; 64]));
    let (mut l, picture) = picture_list(image, Rect::new(5.0, 5.0, 10.0, 10.0), None);
    l.items = vec![
        filled(rect(0.0, 0.0, 40.0, 20.0), "#FF0000"),
        Item::Picture(picture),
    ];
    let r = drawn(&l);
    assert_eq!(r.undrawn.len(), 1);
    assert_eq!(r.undrawn[0].frame, [5.0, 5.0, 10.0, 10.0]);
    assert_eq!(px(&r, 10, 10), [255, 255, 255, 255], "the frame is white");
    assert_eq!(px(&r, 1, 1), [255, 0, 0, 255], "the rest is drawn");
}
