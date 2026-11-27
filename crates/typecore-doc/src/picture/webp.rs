//! The size of a WebP, read from the first chunk of the file.

use super::{bytes, positive};

/// A WebP file's first chunk: `VP8 ` (lossy) and `VP8L` (lossless) state the image, and
/// `VP8X` (extended) states the canvas the image and its animation frames sit on.
pub(super) fn size(b: &[u8]) -> Option<(f64, f64)> {
    if b.get(..4)? != b"RIFF" || b.get(8..12)? != b"WEBP" {
        return None;
    }
    let payload = b.get(20..)?;
    let (width, height) = match b.get(12..16)? {
        // A key frame's tag and start code, then two 14-bit sizes below a 2-bit scale.
        b"VP8 " => {
            if payload.get(3..6)? != b"\x9D\x01\x2A" {
                return None;
            }
            let side =
                |at: usize| Some(u32::from(u16::from_le_bytes(bytes(payload, at)?) & 0x3FFF));
            (side(6)?, side(8)?)
        }
        // The signature byte, then two 14-bit sizes less one.
        b"VP8L" => {
            if *payload.first()? != 0x2F {
                return None;
            }
            let bits = u32::from_le_bytes(bytes(payload, 1)?);
            ((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1)
        }
        // Flags and three reserved bytes, then two 24-bit sizes less one.
        b"VP8X" => {
            let side = |at: usize| {
                let [x, y, z] = bytes(payload, at)?;
                Some(u32::from_le_bytes([x, y, z, 0]) + 1)
            };
            (side(4)?, side(7)?)
        }
        _ => return None,
    };
    positive((f64::from(width), f64::from(height)))
}

#[cfg(test)]
mod tests {
    use crate::picture::pixel_size;

    /// A WebP whose first chunk is `chunk`, holding `payload`.
    fn webp_file(chunk: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let length = u32::try_from(payload.len()).unwrap();
        let mut b = b"RIFF".to_vec();
        b.extend((12 + length).to_le_bytes());
        b.extend(b"WEBP");
        b.extend(chunk);
        b.extend(length.to_le_bytes());
        b.extend(payload);
        b
    }

    fn lossy(width: u16, height: u16) -> Vec<u8> {
        // A key frame's tag, its start code, then both sizes with a scale in the top bits.
        let mut payload = vec![0x50, 0x01, 0x00, 0x9D, 0x01, 0x2A];
        payload.extend((width | 0x4000).to_le_bytes());
        payload.extend((height | 0x8000).to_le_bytes());
        webp_file(b"VP8 ", &payload)
    }

    fn lossless(width: u32, height: u32) -> Vec<u8> {
        let size = (width - 1) | ((height - 1) << 14);
        let mut payload = vec![0x2F];
        payload.extend((size | (1 << 28)).to_le_bytes());
        webp_file(b"VP8L", &payload)
    }

    fn extended(width: u32, height: u32) -> Vec<u8> {
        let mut payload = vec![0x10, 0, 0, 0];
        payload.extend(&(width - 1).to_le_bytes()[..3]);
        payload.extend(&(height - 1).to_le_bytes()[..3]);
        webp_file(b"VP8X", &payload)
    }

    #[test]
    fn a_webp_states_its_size_in_each_chunk_that_can_open_it() {
        assert_eq!(pixel_size(&lossy(40, 20)), Some((40.0, 20.0)));
        assert_eq!(pixel_size(&lossy(1600, 900)), Some((1600.0, 900.0)));
        assert_eq!(pixel_size(&lossless(40, 20)), Some((40.0, 20.0)));
        assert_eq!(pixel_size(&lossless(16_384, 1)), Some((16_384.0, 1.0)));
        assert_eq!(pixel_size(&extended(40, 20)), Some((40.0, 20.0)));
        assert_eq!(pixel_size(&extended(70_000, 300)), Some((70_000.0, 300.0)));
    }

    #[test]
    fn a_webp_without_a_readable_chunk_states_no_size() {
        for (name, whole) in [
            ("VP8 ", lossy(40, 20)),
            ("VP8L", lossless(40, 20)),
            ("VP8X", extended(40, 20)),
        ] {
            assert_eq!(pixel_size(&whole[..whole.len() - 1]), None, "{name}");
            assert_eq!(pixel_size(&whole[..20]), None, "{name}");
        }
        assert_eq!(pixel_size(&lossy(0, 20)), None);
        // Neither the lossy start code nor the lossless signature byte is there.
        let mut no_start_code = lossy(40, 20);
        no_start_code[23] = 0;
        assert_eq!(pixel_size(&no_start_code), None);
        let mut no_signature = lossless(40, 20);
        no_signature[20] = 0;
        assert_eq!(pixel_size(&no_signature), None);
        // A file that is no RIFF, a RIFF that is not a WebP, and a WebP chunk this does
        // not read.
        let mut not_riff = extended(40, 20);
        not_riff[3] = b'X';
        assert_eq!(pixel_size(&not_riff), None);
        let mut wave = extended(40, 20);
        wave[8..12].copy_from_slice(b"WAVE");
        assert_eq!(pixel_size(&wave), None);
        assert_eq!(pixel_size(&webp_file(b"ANIM", &[0; 6])), None);
    }
}
