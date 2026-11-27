//! SlideGlance 1's measured colours for averaged pictures, and the colour
//! change keyed on a picture's pixels.

use slideglance_color::Rgb;
use slideglance_draw::{ImageFormat, SvgOrigin};

use super::*;
use crate::test_support::{encoded_png, pixels_of};

fn png_image(bytes: Vec<u8>) -> ImageData {
    ImageData {
        format: ImageFormat::Png,
        bytes: Arc::from(bytes),
        width: 2,
        height: 2,
    }
}

fn rgb_png(width: u32, height: u32, pixels: &[[u8; 3]]) -> Vec<u8> {
    let data: Vec<u8> = pixels.iter().flatten().copied().collect();
    encoded_png(
        width,
        height,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &data,
    )
}

fn colours(image: &ImageData) -> Vec<[u8; 4]> {
    pixels_of(image)
}

/// The colours PowerPoint drew for four measured 2 by 2 pictures.
#[test]
fn a_two_by_two_picture_draws_as_the_ceiling_of_its_mean() {
    let rgba: Vec<u8> = [
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [0, 0, 0, 128],
    ]
    .iter()
    .flatten()
    .copied()
    .collect();
    let cases: [(Vec<u8>, [u8; 4]); 4] = [
        (
            rgb_png(
                2,
                2,
                &[[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]],
            ),
            [128, 128, 128, 255],
        ),
        (
            rgb_png(
                2,
                2,
                &[[255, 0, 0], [255, 0, 0], [255, 0, 0], [255, 255, 255]],
            ),
            [255, 64, 64, 255],
        ),
        (
            rgb_png(
                2,
                2,
                &[[10, 10, 10], [20, 20, 20], [30, 30, 30], [41, 41, 41]],
            ),
            [26, 26, 26, 255],
        ),
        (
            encoded_png(2, 2, png::ColorType::Rgba, png::BitDepth::Eight, &rgba),
            [64, 64, 64, 224],
        ),
    ];
    for (file, expected) in cases {
        let drawn = averaged(&png_image(file)).expect("averaged");
        assert_eq!(drawn.format, ImageFormat::Rgba8(Alpha::Straight));
        assert_eq!(colours(&drawn), vec![expected; 4]);
    }
}

/// The colours PowerPoint 16 drew for grey, grey and alpha, and 16 bit 2 by
/// 2 PNGs, saved as PDF and read back.
#[test]
fn grey_and_sixteen_bit_pictures_average_as_powerpoint_draws_them() {
    let grey = |v: [u8; 4]| encoded_png(2, 2, png::ColorType::Grayscale, png::BitDepth::Eight, &v);
    let wide = |samples: &[u16], colour| {
        let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_be_bytes()).collect();
        encoded_png(2, 2, colour, png::BitDepth::Sixteen, &bytes)
    };
    let full = u16::MAX;
    let cases: [(Vec<u8>, [u8; 4]); 5] = [
        (grey([10, 20, 30, 41]), [26, 26, 26, 255]),
        (grey([0, 255, 255, 255]), [192, 192, 192, 255]),
        (
            encoded_png(
                2,
                2,
                png::ColorType::GrayscaleAlpha,
                png::BitDepth::Eight,
                &[0, 255, 255, 255, 255, 0, 0, 0],
            ),
            [128, 128, 128, 128],
        ),
        (
            wide(&[0, full, full, full], png::ColorType::Grayscale),
            [191, 191, 191, 255],
        ),
        (
            wide(
                &[full, 0, 0, 0, full, 0, 0, 0, full, full, full, full],
                png::ColorType::Rgb,
            ),
            [128, 128, 128, 255],
        ),
    ];
    for (file, expected) in cases {
        let drawn = averaged(&png_image(file)).expect("averaged");
        assert_eq!(colours(&drawn), vec![expected; 4]);
    }
}

#[test]
fn other_sizes_keep_their_pixels() {
    for (w, h) in [(1, 1), (1, 2), (2, 1), (3, 3), (2, 3), (4, 4)] {
        let file = rgb_png(w, h, &vec![[255, 0, 0]; (w * h) as usize]);
        assert!(averaged(&png_image(file)).is_none(), "{w}x{h}");
    }
}

#[test]
fn a_two_by_two_jpeg_is_averaged_too() {
    let jpeg = include_bytes!("../../../slideglance-image/testdata/four-2x2.jpg");
    let image = ImageData {
        format: ImageFormat::Jpeg,
        bytes: Arc::from(&jpeg[..]),
        width: 2,
        height: 2,
    };
    let drawn = averaged(&image).expect("averaged");
    let all = colours(&drawn);
    assert!(all.iter().all(|c| *c == all[0]), "{all:?}");
    assert_eq!(all[0][3], 255);
    // The four colours are red, green, blue and white: near mid grey.
    assert!(all[0][..3].iter().all(|c| c.abs_diff(128) <= 8), "{all:?}");
}

fn change(alpha: f64) -> ColourChange {
    ColourChange {
        from: ResolvedColor::new(Rgb::new(255, 0, 0), 1.0),
        to: ResolvedColor::new(Rgb::new(0, 255, 255), alpha),
        use_alpha: true,
    }
}

/// A 4 by 1 picture, red, a red one level off, a red two levels off and
/// blue: only the first two are replaced, at the target's colour and alpha,
/// and the others keep their pixels.
#[test]
fn a_colour_change_replaces_only_the_pixels_of_the_colour_it_names() {
    let source = png_image(rgb_png(
        4,
        1,
        &[[255, 0, 0], [254, 0, 0], [253, 0, 0], [0, 0, 255]],
    ));
    for (alpha, expected) in [(1.0, 255), (0.5, 128), (0.0, 0)] {
        let keyed = colour_changed(&source, &change(alpha)).expect("keyed");
        assert_eq!(
            colours(&keyed),
            vec![
                [0, 255, 255, expected],
                [0, 255, 255, expected],
                [253, 0, 0, 255],
                [0, 0, 255, 255]
            ],
            "alpha {alpha}"
        );
    }
    let svg = ImageData {
        format: ImageFormat::Svg(SvgOrigin::Blip),
        ..source.clone()
    };
    assert!(colour_changed(&svg, &change(1.0)).is_none());
    let broken = png_image(b"not a picture".to_vec());
    assert!(colour_changed(&broken, &change(1.0)).is_none());
}

#[test]
fn a_picture_decoded_reduced_is_left_to_the_filter() {
    // 4097 by 3072 pixels decode at 2049 by 1536: keying those would hand back a picture of
    // another size.
    let data = [255u8, 0, 0].repeat(4097 * 3072);
    let image = ImageData {
        format: ImageFormat::Png,
        bytes: Arc::from(encoded_png(
            4097,
            3072,
            png::ColorType::Rgb,
            png::BitDepth::Eight,
            &data,
        )),
        width: 4097,
        height: 3072,
    };
    assert!(colour_changed(&image, &change(1.0)).is_none());
}

/// `@useA`: a pixel of the colour at another alpha is kept.
#[test]
fn a_colour_change_using_alpha_keeps_a_pixel_of_another_alpha() {
    let rgba = [255, 0, 0, 255, 255, 0, 0, 100];
    let source = png_image(encoded_png(
        2,
        1,
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        &rgba,
    ));
    let keyed = colour_changed(&source, &change(1.0)).expect("keyed");
    assert_eq!(colours(&keyed), vec![[0, 255, 255, 255], [255, 0, 0, 100]]);
    let ignoring = ColourChange {
        use_alpha: false,
        ..change(1.0)
    };
    let keyed = colour_changed(&source, &ignoring).expect("keyed");
    assert_eq!(
        colours(&keyed),
        vec![[0, 255, 255, 255], [0, 255, 255, 100]]
    );
}
