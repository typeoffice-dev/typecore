//! The size of a TIFF, read from the first directory of the file.

use super::{bytes, positive};

/// The byte order a TIFF file declares for everything after its first two bytes.
#[derive(Clone, Copy)]
enum ByteOrder {
    Little,
    Big,
}

impl ByteOrder {
    fn u16(self, b: &[u8], at: usize) -> Option<u16> {
        let raw = bytes(b, at)?;
        Some(match self {
            Self::Little => u16::from_le_bytes(raw),
            Self::Big => u16::from_be_bytes(raw),
        })
    }

    fn u32(self, b: &[u8], at: usize) -> Option<u32> {
        let raw = bytes(b, at)?;
        Some(match self {
            Self::Little => u32::from_le_bytes(raw),
            Self::Big => u32::from_be_bytes(raw),
        })
    }
}

/// The `ImageWidth` and `ImageLength` entries of a TIFF's first directory, each a single
/// SHORT or LONG value held in the entry itself.
pub(super) fn size(b: &[u8]) -> Option<(f64, f64)> {
    const IMAGE_WIDTH: u16 = 256;
    const IMAGE_LENGTH: u16 = 257;
    const SHORT: u16 = 3;
    const LONG: u16 = 4;
    let order = match b.get(..2)? {
        b"II" => ByteOrder::Little,
        b"MM" => ByteOrder::Big,
        _ => return None,
    };
    if order.u16(b, 2)? != 42 {
        return None;
    }
    // Everything after is read relative to the directory, which may sit anywhere in the
    // file but is usually at its end, after the image data.
    let directory = b.get(usize::try_from(order.u32(b, 4)?).ok()?..)?;
    let (mut width, mut height) = (None, None);
    for index in 0..usize::from(order.u16(directory, 0)?) {
        // Each entry is a tag, a value type, a count and four bytes of value.
        let entry = directory.get(2 + index * 12..)?;
        let tag = order.u16(entry, 0)?;
        if tag != IMAGE_WIDTH && tag != IMAGE_LENGTH {
            continue;
        }
        if order.u32(entry, 4)? != 1 {
            return None;
        }
        let value = match order.u16(entry, 2)? {
            SHORT => u32::from(order.u16(entry, 8)?),
            LONG => order.u32(entry, 8)?,
            _ => return None,
        };
        if tag == IMAGE_WIDTH {
            width = Some(value);
        } else {
            height = Some(value);
        }
        if width.is_some() && height.is_some() {
            break;
        }
    }
    positive((f64::from(width?), f64::from(height?)))
}

#[cfg(test)]
mod tests {
    use crate::picture::pixel_size;

    /// A TIFF whose first directory sits `gap` bytes past the header, holding a leading
    /// `NewSubfileType` entry and then both dimensions, as SHORT or as LONG values.
    fn tiff_file(big: bool, long: bool, gap: usize, width: u32, height: u32) -> Vec<u8> {
        let u16s = |v: u16| {
            if big {
                v.to_be_bytes()
            } else {
                v.to_le_bytes()
            }
        };
        let u32s = |v: u32| {
            if big {
                v.to_be_bytes()
            } else {
                v.to_le_bytes()
            }
        };
        let mut b = if big { b"MM".to_vec() } else { b"II".to_vec() };
        b.extend(u16s(42));
        b.extend(u32s(8 + u32::try_from(gap).unwrap()));
        b.extend(vec![0xAB; gap]);
        b.extend(u16s(3));
        b.extend(u16s(254));
        b.extend(u16s(4));
        b.extend(u32s(1));
        b.extend(u32s(0));
        for (tag, value) in [(256, width), (257, height)] {
            b.extend(u16s(tag));
            if long {
                b.extend(u16s(4));
                b.extend(u32s(1));
                b.extend(u32s(value));
            } else {
                b.extend(u16s(3));
                b.extend(u32s(1));
                b.extend(u16s(u16::try_from(value).unwrap()));
                b.extend([0u8; 2]);
            }
        }
        b.extend(u32s(0));
        b
    }

    #[test]
    fn a_tiff_states_its_size_in_either_byte_order_and_value_type() {
        for big in [false, true] {
            for long in [false, true] {
                for gap in [0, 24] {
                    assert_eq!(
                        pixel_size(&tiff_file(big, long, gap, 40, 20)),
                        Some((40.0, 20.0)),
                        "big endian {big}, long values {long}, gap {gap}"
                    );
                }
            }
        }
        assert_eq!(
            pixel_size(&tiff_file(false, true, 0, 70_000, 3)),
            Some((70_000.0, 3.0))
        );
    }

    #[test]
    fn a_tiff_without_both_dimensions_states_no_size() {
        let whole = tiff_file(false, false, 0, 40, 20);
        // Cut inside the directory header, an entry's value, and after the last entry.
        for cut in [3, 7, 9, 20, 40, 43] {
            assert_eq!(pixel_size(&whole[..cut]), None, "cut at {cut}");
        }
        // The last byte the final value needs is the 44th.
        assert_eq!(pixel_size(&whole[..44]), Some((40.0, 20.0)));
        assert_eq!(pixel_size(&tiff_file(false, false, 0, 0, 20)), None);
        assert_eq!(pixel_size(&tiff_file(true, true, 0, 40, 0)), None);
        let mut wrong_magic = whole.clone();
        wrong_magic[2] = 43;
        assert_eq!(pixel_size(&wrong_magic), None);
        // A dimension holding more than one value keeps them elsewhere, not in the entry.
        let mut two_values = whole.clone();
        two_values[26..30].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(pixel_size(&two_values), None);
        // A directory offset past the end of the file.
        let mut far = whole;
        far[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(pixel_size(&far), None);
    }
}
