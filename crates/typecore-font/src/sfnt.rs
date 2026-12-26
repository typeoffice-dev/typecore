//! The sfnt container read into its tables and written back: what the MicroType Express
//! decoder and the embedding writer both rebuild a font with.

use std::collections::BTreeMap;

/// A table tag.
pub(crate) type Tag = [u8; 4];

pub(crate) const HEAD: Tag = *b"head";
/// `head.checkSumAdjustment`.
pub(crate) const HEAD_CHECKSUM_ADJUSTMENT: usize = 8;
/// `head.indexToLocFormat`.
pub(crate) const HEAD_INDEX_TO_LOC_FORMAT: usize = 50;

/// The sfnt version of a font with TrueType outlines.
pub(crate) const TRUETYPE: u32 = 0x0001_0000;

/// How many times its file a font's tables may be long together. A directory names its tables
/// by offset, so a small file can name one stretch of itself thousands of times; a font that
/// shares nothing between two tables takes one.
pub(crate) const TABLES_TOGETHER: usize = 4;

/// The sum of `data` as big-endian 32-bit words, the last one padded with zeros.
pub(crate) fn checksum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0u32, |sum, chunk| {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

/// The sfnt version and the tables by tag of the sfnt `data`, or `None` when its directory
/// does not fit in it or names more than [`TABLES_TOGETHER`] times its length. A table stated
/// with no length is left out.
pub(crate) fn tables(data: &[u8]) -> Option<(u32, BTreeMap<Tag, &[u8]>)> {
    let version = u32::from_be_bytes(data.get(..4)?.try_into().ok()?);
    let count = usize::from(u16::from_be_bytes(data.get(4..6)?.try_into().ok()?));
    let mut out = BTreeMap::new();
    let mut room = data.len().saturating_mul(TABLES_TOGETHER);
    for i in 0..count {
        let record = data.get(12 + 16 * i..28 + 16 * i)?;
        let tag: Tag = record[..4].try_into().ok()?;
        let offset = u32::from_be_bytes(record[8..12].try_into().ok()?) as usize;
        let length = u32::from_be_bytes(record[12..16].try_into().ok()?) as usize;
        if length == 0 {
            continue;
        }
        room = room.checked_sub(length)?;
        out.insert(tag, data.get(offset..offset.checked_add(length)?)?);
    }
    Some((version, out))
}

/// The most tables an sfnt directory holds here: `numTables * 16`, the range shift's bound,
/// fits its 16-bit field.
pub(crate) const MAX_TABLES: usize = 4095;

/// `tables` as an sfnt of `version` in tag order, each table 4-byte aligned, with the
/// directory's checksums and `head`'s checksum adjustment; `None` past [`MAX_TABLES`] tables.
pub(crate) fn write(version: u32, tables: &BTreeMap<Tag, Vec<u8>>) -> Option<Vec<u8>> {
    if tables.len() > MAX_TABLES {
        return None;
    }
    let (count, search_range, entry_selector, range_shift) = search_fields(tables.len(), 16);
    let mut out = Vec::new();
    out.extend_from_slice(&version.to_be_bytes());
    for v in [count, search_range, entry_selector, range_shift] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    let mut offset = 12 + 16 * tables.len();
    let mut head_at = None;
    for (tag, data) in tables {
        let data = if *tag == HEAD {
            head_at = Some(offset);
            &zeroed_adjustment(data)
        } else {
            data
        };
        out.extend_from_slice(tag);
        out.extend_from_slice(&checksum(data).to_be_bytes());
        out.extend_from_slice(&(offset as u32).to_be_bytes());
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        offset += data.len().div_ceil(4) * 4;
    }
    for (tag, data) in tables {
        if *tag == HEAD {
            out.extend_from_slice(&zeroed_adjustment(data));
        } else {
            out.extend_from_slice(data);
        }
        out.resize(out.len().div_ceil(4) * 4, 0);
    }
    if let Some(at) = head_at
        && out.len() >= at + HEAD_CHECKSUM_ADJUSTMENT + 4
    {
        let adjustment = 0xB1B0_AFBAu32.wrapping_sub(checksum(&out));
        out[at + HEAD_CHECKSUM_ADJUSTMENT..at + HEAD_CHECKSUM_ADJUSTMENT + 4]
            .copy_from_slice(&adjustment.to_be_bytes());
    }
    Some(out)
}

/// The binary search fields of a table of `count` records of `size` bytes (the sfnt directory,
/// a `cmap` format 4 subtable): the count, the search range, the entry selector and the range
/// shift, each as its 16-bit field holds it. The largest power of two not above `count` is
/// taken in 32 bits, so no count overflows the arithmetic; a field past 16 bits keeps its low
/// bits, which a reader of a table that large does not rely on.
pub(crate) fn search_fields(count: usize, size: u32) -> (u16, u16, u16, u16) {
    let count = u32::try_from(count)
        .unwrap_or(u32::MAX)
        .min(u32::from(u16::MAX));
    let power = if count == 0 {
        1
    } else {
        1u32 << (31 - count.leading_zeros())
    };
    let search_range = power * size;
    let range_shift = (count * size).saturating_sub(search_range);
    (
        count as u16,
        search_range as u16,
        power.trailing_zeros() as u16,
        range_shift as u16,
    )
}

/// `head` with its checksum adjustment zeroed, as its checksum is taken.
fn zeroed_adjustment(head: &[u8]) -> Vec<u8> {
    let mut head = head.to_vec();
    if let Some(field) = head.get_mut(HEAD_CHECKSUM_ADJUSTMENT..HEAD_CHECKSUM_ADJUSTMENT + 4) {
        field.fill(0);
    }
    head
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_fields_follow_the_largest_power_of_two() {
        assert_eq!(search_fields(1, 16), (1, 16, 0, 0));
        assert_eq!(search_fields(12, 16), (12, 128, 3, 64));
        assert_eq!(search_fields(16, 2), (16, 32, 4, 0));
    }

    #[test]
    fn a_directory_past_its_sixteen_bit_fields_is_refused() {
        let many: BTreeMap<Tag, Vec<u8>> = (0..=MAX_TABLES as u32)
            .map(|i| (i.to_be_bytes(), vec![0]))
            .collect();
        assert_eq!(many.len(), MAX_TABLES + 1);
        assert_eq!(write(TRUETYPE, &many), None);
        let mut fit = many;
        fit.pop_first();
        let font = write(TRUETYPE, &fit).expect("4095 tables fit");
        assert_eq!(u16::from_be_bytes([font[4], font[5]]), 4095);
    }

    #[test]
    fn a_count_past_sixteen_bits_takes_no_overflowing_step() {
        // 40 000 records: the power of two is 32 768, whose search range passes 16 bits.
        let (count, _, selector, _) = search_fields(40_000, 16);
        assert_eq!((count, selector), (40_000, 15));
        assert_eq!(search_fields(usize::MAX, 2).0, u16::MAX);
    }
}
