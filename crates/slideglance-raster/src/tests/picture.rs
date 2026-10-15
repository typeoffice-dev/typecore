//! Pictures: decoded pixels, encoded files, crops, opacity and SVG.

use std::io::Cursor;

use image::ExtendedColorType;
use image::codecs::webp::WebPEncoder;
use slideglance_draw::{Alpha, ImageData, ImageFormat, Opacity, Picture};
use slideglance_image::SvgLoss;
use tiff::encoder::{TiffEncoder, colortype};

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

#[test]
fn a_picture_that_does_not_decode_is_refused() {
    let image = ImageData {
        format: ImageFormat::Png,
        bytes: Arc::from(&b"not a png"[..]),
        width: 1,
        height: 1,
    };
    let (mut l, picture) = picture_list(image, Rect::new(5.0, 5.0, 10.0, 10.0), None);
    l.items = vec![Item::Picture(picture)];
    assert!(matches!(render(&l, &[], 1.0), Err(RasterError::Image(_))));
}

fn svg(text: &str, width: u32, height: u32) -> ImageData {
    ImageData {
        format: ImageFormat::Svg,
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
