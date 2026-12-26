//! Files that state a size twice, the picture's and that of a frame, a strip or a tile inside
//! it: the second one is bounded as the first is, before a pixel of it is read.

use std::borrow::Cow;
use std::sync::Arc;

use gif::{DisposalMethod, Encoder, Frame};

use super::reduce_tests::gif_file;
use super::tiff_webp_tests::{Field, base, written, written_as};
use super::*;

fn decoded(format: ImageFormat, bytes: Vec<u8>, budget: u64) -> Result<Pixels, ImageError> {
    let image = ImageData {
        format,
        bytes: Arc::from(bytes),
        width: 0,
        height: 0,
    };
    decode_within(&image, budget)
}

fn eight(pixels: &Pixels) -> &[u8] {
    match &pixels.samples {
        Samples::Eight(v) => v,
        Samples::Sixteen(_) => panic!("sixteen-bit samples"),
    }
}

/// A GIF of a `width` by `height` screen, red and blue, whose frames each state the size given
/// and hold `rows` rows of blue pixels.
fn stating(
    (width, height): (u16, u16),
    frames: &[(u16, u16)],
    rows: usize,
    interlaced: bool,
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder =
        Encoder::new(&mut out, width, height, &[255, 0, 0, 0, 0, 255]).expect("a header");
    for &(frame_w, frame_h) in frames {
        let mut frame = Frame {
            width: frame_w,
            height: frame_h,
            interlaced,
            dispose: DisposalMethod::Keep,
            buffer: Cow::Owned(vec![1; usize::from(frame_w) * rows]),
            ..Frame::default()
        };
        frame.make_lzw_pre_encoded();
        encoder
            .write_lzw_pre_encoded_frame(&frame)
            .expect("a frame");
    }
    drop(encoder);
    out
}

#[test]
fn a_gif_frame_far_larger_than_its_screen_is_refused_before_a_row_is_read() {
    let refused = Err(ImageError::TooLarge {
        width: 65_535,
        height: 65_535,
    });
    for interlaced in [false, true] {
        // The frame holds no row, so reading one would find the file malformed.
        let file = stating((3, 3), &[(65_535, 65_535)], 0, interlaced);
        // The screen kept whole, and reduced.
        for budget in [9, 1] {
            assert_eq!(decoded(ImageFormat::Gif, file.clone(), budget), refused);
        }
        let second = stating((3, 3), &[(3, 3), (65_535, 65_535)], 3, interlaced);
        assert!(matches!(
            gif_animation(&second, usize::MAX),
            Err(ImageError::TooLarge { .. })
        ));
    }
}

#[test]
fn a_gif_frame_past_the_budget_is_read_as_far_as_its_screen() {
    // 12,607,488 pixels, of which the file holds the two rows the screen shows.
    let file = stating((2, 2), &[(4096, 3078)], 2, false);
    let pixels = decoded(ImageFormat::Gif, file, MAX_PIXELS).expect("the rows of the screen");
    assert_eq!((pixels.width, pixels.height), (2, 2));
    assert_eq!(eight(&pixels), [0, 0, 255, 255].repeat(4));
}

#[test]
fn a_gif_frame_a_little_larger_than_its_screen_is_cut_to_it() {
    for interlaced in [false, true] {
        let file = gif_file((5, 4), (1, 1, 9, 8), interlaced);
        let pixels = decoded(ImageFormat::Gif, file, MAX_PIXELS).expect("a GIF");
        let expected: Vec<u8> = (0..4usize)
            .flat_map(|y| (0..5usize).map(move |x| (x, y)))
            .flat_map(|(x, y)| {
                if x == 0 || y == 0 {
                    return [0; 4];
                }
                let i = (((x - 1) * 3 + (y - 1) * 5) % 256) as u8;
                let alpha = if i == 0 { 0 } else { u8::MAX };
                [i, 255 - i, i.wrapping_mul(7), alpha]
            })
            .collect();
        assert_eq!(eight(&pixels), expected);
    }
}

#[test]
fn an_animations_frames_count_by_their_own_size() {
    let file = stating((1, 1), &[(40, 40); 3], 40, false);
    let frame = 40 * 40 * 4 + FRAME_OVERHEAD;
    let animation = gif_animation(&file, frame * 3).expect("a GIF");
    assert_eq!(animation.expect("three frames").frames.len(), 3);
    assert_eq!(gif_animation(&file, frame * 3 - 1), Ok(None));
}

/// A TIFF of `width` by `height` pixels of `samples` samples of 8 bits, whose tiles, each named
/// with the same few bytes, are `tile` large.
fn tiled((width, height): (u32, u32), tile: (u32, u32), samples: u16, photometric: u16) -> Vec<u8> {
    let mut fields = base(width, height, vec![8], photometric);
    fields.retain(|(tag, _)| *tag != 277 && *tag != 278);
    fields.push((277, Field::Short(vec![samples])));
    fields.push((322, Field::Long(vec![tile.0])));
    fields.push((323, Field::Long(vec![tile.1])));
    if samples > 3 {
        fields.push((338, Field::Short(vec![0; usize::from(samples) - 3])));
    }
    if photometric == 3 {
        fields.push((320, Field::Short(vec![0; 3 * 256])));
    }
    let tiles = width.div_ceil(tile.0) * height.div_ceil(tile.1);
    let packed: &[u8] = &[7; 4];
    written_as(fields, &vec![packed; tiles as usize], (324, 325))
}

#[test]
fn a_tiff_whose_tiles_unpack_to_far_more_than_it_shows_is_refused() {
    // Grey, and a palette's indices.
    for photometric in [1, 3] {
        for (size, tile) in [
            // One row of a tile past what the decoder may hold.
            ((1, 2), (1 << 31, 16)),
            // Rows it may hold, and far too many of them.
            ((1, 65_535), (100_000_000, 65_536)),
            // The same of a picture that is reduced.
            ((400, 65_535), (600_000_000, 16)),
            // Tiles of one pixel, a decompressor made for each.
            ((8, 65_535), (1, 1)),
        ] {
            assert_eq!(
                decoded(
                    ImageFormat::Tiff,
                    tiled(size, tile, 1, photometric),
                    MAX_PIXELS
                ),
                Err(ImageError::TooLarge {
                    width: size.0,
                    height: size.1
                }),
                "{size:?} in tiles of {tile:?}"
            );
        }
    }
    // Samples no colour of the picture is made of.
    assert_eq!(
        decoded(
            ImageFormat::Tiff,
            tiled((4096, 16), (4096, 16), u16::MAX, 2),
            MAX_PIXELS
        ),
        Err(ImageError::TooLarge {
            width: 4096,
            height: 16
        })
    );
}

#[test]
fn a_tiff_drawn_from_a_tile_larger_than_itself_is_drawn() {
    let grey = [40u8, 50, 60, 70];
    let mut tile = vec![9u8; 16 * 16];
    tile[..2].copy_from_slice(&grey[..2]);
    tile[16..18].copy_from_slice(&grey[2..]);
    let mut fields = base(2, 2, vec![8], 1);
    fields.retain(|(tag, _)| *tag != 278);
    fields.push((322, Field::Long(vec![16])));
    fields.push((323, Field::Long(vec![16])));
    let file = written_as(fields, &[&tile], (324, 325));
    let pixels = decoded(ImageFormat::Tiff, file, MAX_PIXELS).expect("a tiled TIFF");
    let expected: Vec<u8> = grey.iter().flat_map(|&g| [g, g, g, 255]).collect();
    assert_eq!(eight(&pixels), expected);
}

#[test]
fn the_streams_of_a_jpeg_tiff_are_counted_together_before_one_is_read() {
    // 60,000 strips of one row, tables of 9,000 bytes in front of every one.
    let mut fields = base(1, 60_000, vec![8], 1);
    fields.retain(|(tag, _)| *tag != 259 && *tag != 278);
    fields.push((259, Field::Short(vec![7])));
    fields.push((278, Field::Long(vec![1])));
    fields.push((347, Field::Bytes(vec![0; 9000])));
    let stream: &[u8] = &[0xFF, 0xD8];
    let file = written(fields, &vec![stream; 60_000]);
    assert_eq!(
        decoded(ImageFormat::Tiff, file, MAX_PIXELS),
        Err(ImageError::TooLarge {
            width: 1,
            height: 60_000
        })
    );
}

/// How many pictures of `format` and `bytes`, 2 by 2 pixels as they are placed, a page opens.
fn opened(format: ImageFormat, bytes: Vec<u8>) -> u64 {
    let image = ImageData {
        format,
        bytes: Arc::from(bytes),
        width: 2,
        height: 2,
    };
    let mut work = PictureWork::default();
    let opened = (0..100_000).take_while(|_| work.open(&image).is_some());
    opened.count() as u64
}

#[test]
fn a_page_is_charged_what_is_read_inside_its_pictures() {
    let page = 8 * MAX_READ_PIXELS;
    // As many as a page may have, for a file that is what it states.
    let small = stating((2, 2), &[(2, 2)], 2, false);
    assert_eq!(opened(ImageFormat::Gif, small), 100_000);
    let frame = stating((2, 2), &[(20_000, 20_000)], 0, false);
    assert_eq!(opened(ImageFormat::Gif, frame), page / (20_000 * 20_000));
    // Two rows of one tile of a hundred million bytes, grey and a palette's indices.
    for photometric in [1, 3] {
        let tiles = tiled((2, 2), (100_000_000, 16), 1, photometric);
        let opened = opened(ImageFormat::Tiff, tiles);
        assert!(opened >= 80 && opened <= page / 50_000_000, "{opened}");
    }
    // A file that is refused before it is read takes no more than it states.
    let refused = stating((2, 2), &[(65_535, 65_535)], 0, false);
    assert_eq!(opened(ImageFormat::Gif, refused), 100_000);
}

#[test]
fn the_streams_of_a_jpeg_tiff_hold_a_few_times_the_pixels_of_its_tiles() {
    let plan = reduce::plan(2, 2, MAX_PIXELS).expect("a plan");
    assert_eq!(tiff_jpeg::most_pixels(plan, 16, 16), 4 * 256);
    assert_eq!(tiff_jpeg::most_pixels(plan, 2, 1), 4 * 4);
    assert_eq!(
        tiff_jpeg::most_pixels(plan, u32::MAX, u32::MAX),
        MAX_READ_PIXELS
    );
}
