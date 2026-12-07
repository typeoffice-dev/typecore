//! Memory of a reduced decode, counted by the allocator: a 9000 by 6000 picture decodes to
//! 2250 by 1500 holding little more than the output at its peak, never the 216 MB the whole
//! picture's RGBA would take, and decoding a reduced picture again and again holds nothing
//! once each call returns.

use std::sync::Arc;

use png::{BitDepth, ColorType, Encoder};
use typecore_alloc_count::{Counting, bytes_alive, measuring, peak_bytes, reset_peak};
use typecore_draw::{ImageData, ImageFormat};
use typecore_image::{Samples, decode, decode_within};

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The output of a 9000 by 6000 picture, 2250 by 1500 RGBA at 8 bits.
const OUTPUT: usize = 2250 * 1500 * 4;

fn picture(format: ImageFormat, bytes: Vec<u8>) -> ImageData {
    ImageData {
        format,
        bytes: Arc::from(bytes),
        width: 9000,
        height: 6000,
    }
}

/// A grey PNG of `width` by `height`, its value `(x / 4 + y / 4) % 256`, written row by
/// row so the test itself never holds the whole picture.
fn grey_png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = Encoder::new(&mut out, width, height);
        encoder.set_color(ColorType::Grayscale);
        encoder.set_depth(BitDepth::Eight);
        encoder.set_compression(png::Compression::Fastest);
        let mut writer = encoder.write_header().expect("a header");
        let mut stream = writer.stream_writer().expect("a stream");
        let mut row = vec![0u8; width as usize];
        for y in 0..height as usize {
            for (x, v) in row.iter_mut().enumerate() {
                *v = ((x / 4 + y / 4) % 256) as u8;
            }
            std::io::Write::write_all(&mut stream, &row).expect("a row");
        }
        stream.finish().expect("the end");
    }
    out
}

/// Bits appended most significant first, `0xFF` bytes stuffed with `0x00`.
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}

impl Bits {
    fn put(&mut self, value: u32, len: u32) {
        for i in (0..len).rev() {
            self.acc = (self.acc << 1) | ((value >> i) & 1);
            self.n += 1;
            if self.n == 8 {
                let byte = (self.acc & 0xFF) as u8;
                self.out.push(byte);
                if byte == 0xFF {
                    self.out.push(0);
                }
                self.acc = 0;
                self.n = 0;
            }
        }
    }

    fn finish(mut self) -> Vec<u8> {
        while self.n != 0 {
            self.put(1, 1);
        }
        self.out
    }
}

/// The level of block `(bx, by)` of the hand-made JPEG.
fn level(bx: usize, by: usize) -> i32 {
    20 + ((bx * 5 + by * 3) % 200) as i32
}

/// A baseline grey JPEG of `width` by `height` (multiples of 8) whose every block is flat
/// at [`level`]: one DC coefficient a block and an end of block, all quantizers 1, the DC
/// differences coded with T.81's luminance DC table (K.3) and the end of block as the AC
/// table's one code.
fn flat_blocks_jpeg(width: u16, height: u16) -> Vec<u8> {
    const DC_BITS: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
    let mut out = vec![0xFF, 0xD8];
    // DQT: table 0, eight-bit, all ones.
    out.extend_from_slice(&[0xFF, 0xDB, 0, 67, 0]);
    out.extend_from_slice(&[1; 64]);
    // SOF0: eight bits, one component, 1x1, table 0.
    out.extend_from_slice(&[0xFF, 0xC0, 0, 11, 8]);
    out.extend_from_slice(&height.to_be_bytes());
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&[1, 1, 0x11, 0]);
    // DHT: DC table 0, then AC table 0 holding the end of block alone.
    out.extend_from_slice(&[0xFF, 0xC4, 0, 31, 0x00]);
    out.extend_from_slice(&DC_BITS);
    out.extend(0..12u8);
    out.extend_from_slice(&[0xFF, 0xC4, 0, 20, 0x10, 1]);
    out.extend_from_slice(&[0; 15]);
    out.push(0);
    // SOS: one component, tables 0 and 0, the whole band.
    out.extend_from_slice(&[0xFF, 0xDA, 0, 8, 1, 1, 0x00, 0, 63, 0]);
    // The DC table's canonical codes, by category.
    let mut codes = [(0u32, 0u32); 12];
    let (mut code, mut k) = (0u32, 0usize);
    for (len, &count) in DC_BITS.iter().enumerate() {
        for _ in 0..count {
            codes[k] = (code, len as u32 + 1);
            code += 1;
            k += 1;
        }
        code <<= 1;
    }
    let mut bits = Bits::default();
    let mut previous = 0;
    for by in 0..usize::from(height) / 8 {
        for bx in 0..usize::from(width) / 8 {
            // A flat block at `level` holds DC (level - 128) * 8 under the accurate IDCT.
            let dc = (level(bx, by) - 128) * 8;
            let diff = dc - previous;
            previous = dc;
            let category = 32 - diff.unsigned_abs().leading_zeros();
            let (code, len) = codes[category as usize];
            bits.put(code, len);
            let extra = if diff < 0 { diff - 1 } else { diff };
            bits.put((extra as u32) & ((1 << category) - 1), category);
            // End of block.
            bits.put(0, 1);
        }
    }
    out.extend_from_slice(&bits.finish());
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

#[test]
fn a_9000_by_6000_png_decodes_reduced_holding_about_its_output() {
    let _counts = measuring();
    let image = picture(ImageFormat::Png, grey_png(9000, 6000));
    reset_peak();
    let before = bytes_alive();
    let pixels = decode(&image).expect("decoded");
    let peak = peak_bytes() - before;
    assert_eq!((pixels.width, pixels.height), (2250, 1500));
    // Rows streamed into one output row of sums: the output and a few rows besides.
    assert!(peak < OUTPUT + OUTPUT / 4, "{peak} bytes at the peak");
    let Samples::Eight(v) = &pixels.samples else {
        panic!("eight-bit samples");
    };
    // Each output pixel averages a 4 by 4 block of one value.
    assert_eq!(v[(10 * 2250 + 7) * 4], 17);
}

#[test]
fn a_9000_by_6000_jpeg_decodes_reduced_in_the_dct_domain() {
    let _counts = measuring();
    let image = picture(ImageFormat::Jpeg, flat_blocks_jpeg(9000, 6000));
    reset_peak();
    let before = bytes_alive();
    let pixels = decode(&image).expect("decoded");
    let peak = peak_bytes() - before;
    assert_eq!((pixels.width, pixels.height), (2250, 1500));
    // No coefficients and no whole-size samples: the reduced plane, its colour and the
    // output, under three times the output.
    assert!(peak < 3 * OUTPUT, "{peak} bytes at the peak");
    let Samples::Eight(v) = &pixels.samples else {
        panic!("eight-bit samples");
    };
    // A flat block's quarter-size samples are its level.
    for (x, y) in [(0, 0), (7, 3), (2249, 1499), (1001, 640)] {
        let expected = level(x / 2, y / 2) as u8;
        assert_eq!(v[(y * 2250 + x) * 4], expected, "({x}, {y})");
    }
}

#[test]
fn decoding_a_reduced_picture_k_times_holds_nothing_after() {
    let _counts = measuring();
    let png = ImageData {
        format: ImageFormat::Png,
        bytes: Arc::from(grey_png(300, 200)),
        width: 300,
        height: 200,
    };
    let jpeg = ImageData {
        format: ImageFormat::Jpeg,
        bytes: Arc::from(flat_blocks_jpeg(320, 200)),
        width: 320,
        height: 200,
    };
    for image in [png, jpeg] {
        let first = decode_within(&image, 4000).expect("decoded");
        assert!(first.width < image.width);
        let level = bytes_alive();
        for _ in 0..64 {
            let again = decode_within(&image, 4000).expect("decoded");
            assert_eq!(again, first);
            drop(again);
            assert_eq!(bytes_alive(), level, "a decode left memory behind");
        }
        assert_eq!(Arc::strong_count(&image.bytes), 1);
    }
}
