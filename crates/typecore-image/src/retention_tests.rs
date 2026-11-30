//! Memory: decoding a picture or reading an SVG picture K times keeps
//! nothing of the input once each call returns.

use std::slice::from_ref;
use std::sync::Arc;

use png::{BitDepth, ColorType, Encoder};

use super::svg::tests::data_url;
use super::*;

/// How many times the operation is repeated.
const K: usize = 64;

/// An SVG picture holding text and an embedded PNG.
fn svg_with_text_and_a_picture(png: &[u8]) -> String {
    let url = data_url("image/png", png);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="40" height="20"><text x="1" y="16" font-family="DejaVu Sans" font-size="14">Hi</text><image x="30" width="10" height="10" xlink:href="{url}"/></svg>"##
    )
}

/// A 2 by 2 opaque PNG.
fn png_file() -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out, 2, 2);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    let mut writer = encoder.write_header().expect("a header");
    writer.write_image_data(&[200; 16]).expect("the pixels");
    writer.finish().expect("the end");
    out
}

#[test]
fn decoding_k_times_holds_nothing_of_the_file() {
    let image = ImageData {
        format: ImageFormat::Png,
        bytes: Arc::from(png_file()),
        width: 2,
        height: 2,
    };
    let first = decode(&image).expect("pixels");
    for _ in 0..K {
        assert_eq!(decode(&image).expect("pixels"), first);
    }
    assert_eq!(Arc::strong_count(&image.bytes), 1);
}

#[test]
fn reading_an_svg_picture_k_times_holds_nothing_of_its_faces() {
    let file = Arc::new(include_bytes!("../../../testing/fixtures/fonts/DejaVuSans.ttf").to_vec());
    let fonts = SvgFonts::new(from_ref(&file));
    let (holders, file_holders) = (fonts.holders(), Arc::strong_count(&file));
    let svg = svg_with_text_and_a_picture(&png_file());
    let first = read_svg(svg.as_bytes(), 40.0, 20.0, &fonts).expect("a picture");
    assert!(first.losses.is_empty(), "{:?}", first.losses);
    for _ in 0..K {
        let again = read_svg(svg.as_bytes(), 40.0, 20.0, &fonts).expect("a picture");
        assert_eq!(again.list, first.list);
    }
    assert_eq!(fonts.holders(), holders, "no picture holds the face table");
    assert_eq!(Arc::strong_count(&file), file_holders);
    drop(fonts);
    assert_eq!(
        Arc::strong_count(&file),
        1,
        "the table is released with its last holder"
    );
}
