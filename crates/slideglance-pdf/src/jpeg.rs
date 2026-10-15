//! A JPEG's frame header read without decoding it: whether `DCTDecode`
//! reads the file as it is.

/// What a JPEG's header says about its samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct JpegInfo {
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// 1 (gray), 3 (YCbCr or RGB) or 4 (CMYK or YCCK).
    pub(crate) components: u8,
    /// An Adobe APP14 segment on a four-component image: Adobe writes
    /// those samples inverted, and the image's `/Decode` puts them back.
    pub(crate) adobe_inverted: bool,
}

/// Read the frame header of a JPEG without decoding it: the size, the
/// component count and whether Adobe wrote it.
///
/// Baseline and progressive frames (SOF0, SOF1, SOF2) with 8-bit samples
/// are what `DCTDecode` reads; anything else is refused.
pub(crate) fn probe_jpeg(data: &[u8]) -> Result<JpegInfo, String> {
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return Err("not a JPEG: no SOI marker".to_string());
    }
    let mut adobe = false;
    let mut i = 2;
    while i + 2 <= data.len() {
        if data[i] != 0xFF {
            return Err(format!("marker expected at byte {i}"));
        }
        let marker = data[i + 1];
        if marker == 0xFF {
            // A fill byte before the marker.
            i += 1;
            continue;
        }
        i += 2;
        match marker {
            // Standalone markers carry no length.
            0xD8 | 0x01 | 0xD0..=0xD7 => continue,
            0xD9 | 0xDA => return Err("no frame header before the scan".to_string()),
            _ => {}
        }
        if i + 2 > data.len() {
            return Err("truncated segment length".to_string());
        }
        let length = usize::from(u16::from_be_bytes([data[i], data[i + 1]]));
        if length < 2 || i + length > data.len() {
            return Err("truncated segment".to_string());
        }
        let segment = &data[i + 2..i + length];
        match marker {
            0xC0..=0xC2 => {
                if segment.len() < 6 {
                    return Err("truncated frame header".to_string());
                }
                let precision = segment[0];
                let height = u32::from(u16::from_be_bytes([segment[1], segment[2]]));
                let width = u32::from(u16::from_be_bytes([segment[3], segment[4]]));
                let components = segment[5];
                if precision != 8 {
                    return Err(format!("{precision}-bit JPEG samples are not supported"));
                }
                if width == 0 || height == 0 {
                    return Err("JPEG frame without a size".to_string());
                }
                if !matches!(components, 1 | 3 | 4) {
                    return Err(format!(
                        "JPEG with {components} components is not supported"
                    ));
                }
                return Ok(JpegInfo {
                    width,
                    height,
                    components,
                    adobe_inverted: adobe && components == 4,
                });
            }
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => {
                return Err(format!(
                    "JPEG process SOF{} is not supported",
                    marker - 0xC0
                ));
            }
            0xEE if segment.starts_with(b"Adobe") => adobe = true,
            _ => {}
        }
        i += length;
    }
    Err("no frame header".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
        let length = u16::try_from(payload.len() + 2).expect("short payload");
        let mut out = vec![0xFF, marker];
        out.extend_from_slice(&length.to_be_bytes());
        out.extend_from_slice(payload);
        out
    }

    fn sof(marker: u8, precision: u8, width: u16, height: u16, components: u8) -> Vec<u8> {
        let mut payload = vec![precision];
        payload.extend_from_slice(&height.to_be_bytes());
        payload.extend_from_slice(&width.to_be_bytes());
        payload.push(components);
        // One byte triple per component, as a real header carries.
        for c in 0..components {
            payload.extend_from_slice(&[c + 1, 0x11, 0]);
        }
        segment(marker, &payload)
    }

    fn jpeg(segments: &[Vec<u8>]) -> Vec<u8> {
        let mut out = vec![0xFF, 0xD8];
        for s in segments {
            out.extend_from_slice(s);
        }
        out.extend_from_slice(&[0xFF, 0xDA, 0, 2, 0xFF, 0xD9]);
        out
    }

    /// An 8 by 8 JPEG a real encoder wrote (`slideglance-image`'s fixture).
    fn encoded_jpeg() -> Vec<u8> {
        include_bytes!("../../slideglance-image/testdata/flat-8x8.jpg").to_vec()
    }

    #[test]
    fn reads_a_baseline_rgb_frame() {
        let app0 = segment(0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
        let data = jpeg(&[app0, sof(0xC0, 8, 4, 3, 3)]);
        assert_eq!(
            probe_jpeg(&data),
            Ok(JpegInfo {
                width: 4,
                height: 3,
                components: 3,
                adobe_inverted: false
            })
        );
    }

    #[test]
    fn adobe_cmyk_is_marked_inverted_and_progressive_is_read() {
        let app14 = segment(0xEE, b"Adobe\0\x64\0\0\0\0\x02");
        let data = jpeg(&[app14, sof(0xC2, 8, 10, 20, 4)]);
        let info = probe_jpeg(&data).expect("a header");
        assert_eq!((info.width, info.height, info.components), (10, 20, 4));
        assert!(info.adobe_inverted);
        // The same marker on a three-component image inverts nothing.
        let app14 = segment(0xEE, b"Adobe\0\x64\0\0\0\0\x01");
        let data = jpeg(&[app14, sof(0xC0, 8, 10, 20, 3)]);
        assert!(!probe_jpeg(&data).expect("a header").adobe_inverted);
    }

    #[test]
    fn refuses_what_dct_decode_cannot_read() {
        assert!(
            probe_jpeg(&jpeg(&[sof(0xC3, 8, 4, 3, 3)]))
                .expect_err("lossless")
                .contains("SOF3")
        );
        assert!(
            probe_jpeg(&jpeg(&[sof(0xC0, 12, 4, 3, 3)]))
                .expect_err("12-bit")
                .contains("12-bit")
        );
        assert!(
            probe_jpeg(&jpeg(&[sof(0xC0, 8, 4, 3, 2)]))
                .expect_err("two components")
                .contains("components")
        );
        assert!(
            probe_jpeg(&jpeg(&[]))
                .expect_err("no frame")
                .contains("frame")
        );
        assert!(probe_jpeg(b"\x89PNG").is_err());
        let mut truncated = jpeg(&[sof(0xC0, 8, 4, 3, 3)]);
        truncated.truncate(9);
        assert!(probe_jpeg(&truncated).is_err());
    }

    #[test]
    fn a_real_encoder_output_is_read() {
        let info = probe_jpeg(&encoded_jpeg()).expect("a header");
        assert_eq!((info.width, info.height, info.components), (8, 8, 3));
    }
}
