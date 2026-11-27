//! The size of an EMF or a placeable WMF, read from the physical size its header states.

use super::{bytes, positive};

/// CSS pixels to the inch, which turns a metafile's physical size into pixels.
const PX_PER_INCH: f64 = 96.0;
/// Hundredths of a millimetre to the inch, the unit of an EMF header's frame.
const HUNDREDTH_MM_PER_INCH: f64 = 2540.0;

/// An enhanced metafile: its `EMR_HEADER` record states the frame that surrounds the
/// picture in hundredths of a millimetre, the picture's size on paper.
pub(super) fn emf(b: &[u8]) -> Option<(f64, f64)> {
    const EMR_HEADER: u32 = 1;
    if u32::from_le_bytes(bytes(b, 0)?) != EMR_HEADER || b.get(40..44)? != b" EMF" {
        return None;
    }
    let edge = |at: usize| Some(f64::from(i32::from_le_bytes(bytes(b, at)?)));
    let (left, top, right, bottom) = (edge(24)?, edge(28)?, edge(32)?, edge(36)?);
    positive((
        (right - left) * PX_PER_INCH / HUNDREDTH_MM_PER_INCH,
        (bottom - top) * PX_PER_INCH / HUNDREDTH_MM_PER_INCH,
    ))
}

/// A placeable Windows metafile: the Aldus header states the bounding box in logical
/// units and how many of them make an inch. A standard metafile has neither, so it
/// states no size.
pub(super) fn wmf(b: &[u8]) -> Option<(f64, f64)> {
    if !b.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A]) {
        return None;
    }
    let edge = |at: usize| Some(f64::from(i16::from_le_bytes(bytes(b, at)?)));
    let (left, top, right, bottom) = (edge(6)?, edge(8)?, edge(10)?, edge(12)?);
    let units_per_inch = f64::from(u16::from_le_bytes(bytes(b, 14)?));
    if units_per_inch == 0.0 {
        return None;
    }
    positive((
        (right - left) * PX_PER_INCH / units_per_inch,
        (bottom - top) * PX_PER_INCH / units_per_inch,
    ))
}

#[cfg(test)]
mod tests {
    use crate::picture::pixel_size;

    /// An `EMR_HEADER` up to its signature; `frame` is left, top, right, bottom in 0.01 mm.
    fn emf_header(frame: [i32; 4]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend(1u32.to_le_bytes());
        b.extend(88u32.to_le_bytes());
        b.extend([0u8; 16]);
        for v in frame {
            b.extend(v.to_le_bytes());
        }
        b.extend(b" EMF");
        b
    }

    #[test]
    fn an_emf_states_its_frame_in_hundredths_of_a_millimetre() {
        // 25.4 by 12.7 mm is 1 by 0.5 inch.
        assert_eq!(
            pixel_size(&emf_header([0, 0, 2540, 1270])),
            Some((96.0, 48.0))
        );
        // Only the frame's extent counts, not where it sits.
        assert_eq!(
            pixel_size(&emf_header([-1270, 635, 1270, 1905])),
            Some((96.0, 48.0))
        );
        assert_eq!(
            pixel_size(&emf_header([0, 0, 635, 5080])),
            Some((24.0, 192.0))
        );
    }

    #[test]
    fn an_emf_without_a_usable_frame_states_no_size() {
        let whole = emf_header([0, 0, 2540, 1270]);
        assert_eq!(pixel_size(&whole[..whole.len() - 1]), None);
        assert_eq!(pixel_size(&whole[..24]), None);
        assert_eq!(pixel_size(&emf_header([0, 0, 0, 1270])), None);
        assert_eq!(pixel_size(&emf_header([0, 0, 2540, 0])), None);
        assert_eq!(pixel_size(&emf_header([2540, 0, 0, 1270])), None);
        // The record type and the signature must both say it is an enhanced metafile.
        let mut other_record = whole.clone();
        other_record[0] = 2;
        assert_eq!(pixel_size(&other_record), None);
        let mut other_signature = whole;
        other_signature[40] = b'X';
        assert_eq!(pixel_size(&other_signature), None);
    }

    /// A placeable metafile header; `bounds` is left, top, right, bottom in logical units.
    fn wmf_header(bounds: [i16; 4], units_per_inch: u16) -> Vec<u8> {
        let mut b = vec![0xD7, 0xCD, 0xC6, 0x9A, 0, 0];
        for v in bounds {
            b.extend(v.to_le_bytes());
        }
        b.extend(units_per_inch.to_le_bytes());
        b.extend([0u8; 6]);
        b
    }

    #[test]
    fn a_placeable_wmf_states_its_box_in_units_per_inch() {
        assert_eq!(
            pixel_size(&wmf_header([0, 0, 1440, 720], 1440)),
            Some((96.0, 48.0))
        );
        // The units per inch is read, not assumed to be a twip.
        assert_eq!(
            pixel_size(&wmf_header([0, 0, 576, 288], 576)),
            Some((96.0, 48.0))
        );
        assert_eq!(
            pixel_size(&wmf_header([-720, -360, 720, 360], 1440)),
            Some((96.0, 48.0))
        );
        assert_eq!(
            pixel_size(&wmf_header([0, 0, 360, 2880], 1440)),
            Some((24.0, 192.0))
        );
    }

    #[test]
    fn a_wmf_without_a_usable_box_states_no_size() {
        let whole = wmf_header([0, 0, 1440, 720], 1440);
        assert_eq!(pixel_size(&whole[..15]), None);
        assert_eq!(pixel_size(&wmf_header([0, 0, 1440, 720], 0)), None);
        assert_eq!(pixel_size(&wmf_header([0, 0, 0, 720], 1440)), None);
        assert_eq!(pixel_size(&wmf_header([0, 0, 1440, 0], 1440)), None);
        assert_eq!(pixel_size(&wmf_header([1440, 0, 0, 720], 1440)), None);
        // A standard metafile has no placeable header and so no physical size, even when
        // its fields, read as a placeable header's, would state one: the record type and
        // header size, the version, the file size, the object count, the largest record.
        let mut standard = vec![0x01, 0x00, 0x09, 0x00, 0x00, 0x03];
        standard.extend(0x0001_0000u32.to_le_bytes());
        standard.extend(96u16.to_le_bytes());
        standard.extend((96u32 << 16 | 48).to_le_bytes());
        standard.extend([0u8; 2]);
        assert_eq!(pixel_size(&standard), None);
    }
}
