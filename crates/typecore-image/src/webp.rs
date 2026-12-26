//! The size a lossy WebP frame states, read before the frame is decoded.
//!
//! An extended WebP states the size of its canvas in a chunk of its own, an animation the size
//! of each frame in the frame's chunk, and a lossy frame states its size once more in front of
//! its data. The `image-webp` crate (0.2.4 and 0.2.5, its latest release, crates.io, 2026-12-26)
//! makes the planes of a lossy frame at the frame's own size, up to 16383 by 16383, before it
//! compares the two, and a frame with an alpha chunk inside an animation it does not compare at
//! all. The frame it decodes is found here by the same chunks, and one that states another size
//! than its file is refused.

use crate::ImageError;

/// The bytes of the RIFF header: `RIFF`, the file's length and `WEBP`.
const RIFF_HEADER: usize = 12;
/// The bytes of an `ANMF` chunk in front of its frame's chunks.
const FRAME_HEADER: usize = 16;
/// The flag of a `VP8X` chunk that says the file is an animation.
const ANIMATION: u8 = 0b10;
/// The bits of a lossy frame's side that state its length; the two above them ask for a scale.
const SIDE: u16 = 0x3FFF;

/// The chunks standing one after another in `bytes`: each one's name and data, cut where the
/// bytes end. A chunk of an odd length is followed by one byte of padding.
fn chunks(mut bytes: &[u8]) -> impl Iterator<Item = ([u8; 4], &[u8])> {
    std::iter::from_fn(move || {
        let (name, rest) = bytes.split_first_chunk::<4>()?;
        let (length, rest) = rest.split_first_chunk::<4>()?;
        let length = usize::try_from(u32::from_le_bytes(*length)).unwrap_or(usize::MAX);
        let (data, after) = rest.split_at(length.min(rest.len()));
        bytes = after.get(length % 2..).unwrap_or_default();
        Some((*name, data))
    })
}

/// Three bytes at `at` of `bytes`, least significant first.
fn three_bytes(bytes: &[u8], at: usize) -> Option<u32> {
    let b = bytes.get(at..at.checked_add(3)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], 0]))
}

/// The size the lossy frame `data` states: three bytes of tag, the start code and the two sides.
/// `None` for a frame that is no key frame or whose header is cut, which no decoder makes
/// planes for.
fn lossy_size(data: &[u8]) -> Option<(u32, u32)> {
    let header = data.first_chunk::<10>()?;
    if header[0] & 1 != 0 || header[3..6] != [0x9D, 0x01, 0x2A] {
        return None;
    }
    let side = |at: usize| u32::from(u16::from_le_bytes([header[at], header[at + 1]]) & SIDE);
    Some((side(6), side(8)))
}

/// The lossy frame `decode` reads of the WebP `bytes` hold, with the size its file states for
/// it: `canvas` for a still picture, the size in the frame's chunk for an animation's first
/// frame. `None` for a lossless frame, whose size the decoder compares first.
fn lossy_frame(bytes: &[u8], canvas: (u32, u32)) -> Option<(&[u8], (u32, u32))> {
    let mut top = chunks(bytes.get(RIFF_HEADER..)?);
    let (first, header) = top.next()?;
    if first == *b"VP8 " {
        return Some((header, canvas));
    }
    if first != *b"VP8X" {
        return None;
    }
    if header.first()? & ANIMATION == 0 {
        let (_, frame) = top.find(|(name, _)| name == b"VP8 ")?;
        return Some((frame, canvas));
    }
    let (_, frame) = top.find(|(name, _)| name == b"ANMF")?;
    let size = (three_bytes(frame, 6)? + 1, three_bytes(frame, 9)? + 1);
    let mut inner = chunks(frame.get(FRAME_HEADER..)?);
    match inner.next()? {
        (name, data) if name == *b"VP8 " => Some((data, size)),
        // The decoder takes the chunk after an alpha chunk as lossy, whatever its name.
        (name, _) if name == *b"ALPH" => Some((inner.next()?.1, size)),
        _ => None,
    }
}

/// Refuses the WebP `bytes` hold, whose canvas is `canvas`, when the lossy frame its picture is
/// decoded from states another size than the file states for it.
///
/// # Errors
///
/// [`ImageError::Malformed`] for such a frame.
pub(crate) fn check_frame(bytes: &[u8], canvas: (u32, u32)) -> Result<(), ImageError> {
    let Some((frame, stated)) = lossy_frame(bytes, canvas) else {
        return Ok(());
    };
    match lossy_size(frame) {
        Some(size) if size != stated => Err(ImageError::Malformed(format!(
            "a frame of {} by {} pixels where the file states {} by {}",
            size.0, size.1, stated.0, stated.1
        ))),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use typecore_draw::{ImageData, ImageFormat};

    use crate::{ImageError, Pixels, decode};

    /// A lossy key frame of 1 by 1 pixels, grey.
    const GREY: [u8; 22] = [
        0x30, 0x01, 0x00, 0x9D, 0x01, 0x2A, 0x01, 0x00, 0x01, 0x00, 0x0E, 0xC0, 0xFE, 0x25, 0xA4,
        0x00, 0x03, 0x70, 0x00, 0x00, 0x00, 0x00,
    ];
    /// The lossy key frame of a 1 by 1 picture that is transparent.
    const CLEAR: [u8; 24] = [
        0x14, 0x01, 0x00, 0x9D, 0x01, 0x2A, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0xFE, 0x00, 0x00,
        0x0D, 0xC0, 0x00, 0xFE, 0xE6, 0xB5, 0x00, 0x00, 0x00,
    ];
    /// Its alpha, compressed without loss.
    const ALPHA: [u8; 12] = [
        0x11, 0x07, 0x10, 0x11, 0xFD, 0x0F, 0x44, 0x44, 0xFF, 0x03, 0x00, 0x00,
    ];

    fn chunk(name: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = name.to_vec();
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(2), 0);
        out
    }

    fn webp(parts: &[Vec<u8>]) -> Result<Pixels, ImageError> {
        let mut body = b"WEBP".to_vec();
        body.extend(parts.iter().flatten());
        let mut file = b"RIFF".to_vec();
        file.extend_from_slice(&(body.len() as u32).to_le_bytes());
        file.extend_from_slice(&body);
        decode(&ImageData {
            format: ImageFormat::Webp,
            bytes: Arc::from(file),
            width: 1,
            height: 1,
        })
    }

    /// The `VP8X` chunk of a canvas of 1 by 1 pixels.
    fn canvas(flags: u8) -> Vec<u8> {
        chunk(b"VP8X", &[flags, 0, 0, 0, 0, 0, 0, 0, 0, 0])
    }

    /// An animation's chunks: `frame`'s chunks in a frame of 1 by 1 pixels.
    fn animation(frame: &[Vec<u8>]) -> Vec<Vec<u8>> {
        let mut data = vec![0; 16];
        data.extend(frame.iter().flatten());
        vec![
            canvas(0b1_0010),
            chunk(b"ANIM", &[0; 6]),
            chunk(b"ANMF", &data),
        ]
    }

    /// `frame` stating the largest size a lossy frame can.
    fn huge(frame: &[u8]) -> Vec<u8> {
        let mut frame = frame.to_vec();
        frame[6..10].copy_from_slice(&[0xFF, 0x3F, 0xFF, 0x3F]);
        frame
    }

    /// The four places a lossy frame stands in, each holding what `frame` makes of its frame.
    fn files(frame: impl Fn(&[u8]) -> Vec<u8>) -> [(&'static str, Vec<Vec<u8>>); 4] {
        let grey = chunk(b"VP8 ", &frame(&GREY));
        let clear = chunk(b"VP8 ", &frame(&CLEAR));
        let alpha = chunk(b"ALPH", &ALPHA);
        [
            ("still", vec![canvas(0), grey.clone()]),
            (
                "still with alpha",
                vec![canvas(0b1_0000), alpha.clone(), clear.clone()],
            ),
            ("animation", animation(&[grey])),
            ("animation with alpha", animation(&[alpha, clear])),
        ]
    }

    #[test]
    fn a_lossy_frame_of_its_files_size_is_drawn() {
        for (name, parts) in files(<[u8]>::to_vec) {
            let pixels = webp(&parts).expect(name);
            assert_eq!((pixels.width, pixels.height), (1, 1), "{name}");
        }
        assert!(webp(&[chunk(b"VP8 ", &GREY)]).is_ok());
    }

    #[test]
    fn a_lossy_frame_of_another_size_than_its_file_is_refused_before_it_is_decoded() {
        for (name, parts) in files(huge) {
            let refused = webp(&parts).expect_err(name);
            assert_eq!(
                refused,
                ImageError::Malformed(String::from(
                    "a frame of 16383 by 16383 pixels where the file states 1 by 1"
                )),
                "{name}"
            );
        }
    }

    #[test]
    fn a_chunk_of_an_odd_length_is_followed_by_its_padding() {
        let odd = chunk(b"ICCP", &[7; 5]);
        let parts = [canvas(0b10_0000), odd, chunk(b"VP8 ", &huge(&GREY))];
        assert!(matches!(webp(&parts), Err(ImageError::Malformed(why)) if why.contains("16383")));
    }
}
