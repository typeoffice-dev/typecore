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

/// The sum of `data` as big-endian 32-bit words, the last one padded with zeros.
pub(crate) fn checksum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0u32, |sum, chunk| {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

/// The sfnt version and the tables by tag of the sfnt `data`, or `None` when its directory
/// does not fit in it. A table stated with no length is left out.
pub(crate) fn tables(data: &[u8]) -> Option<(u32, BTreeMap<Tag, &[u8]>)> {
    let version = u32::from_be_bytes(data.get(..4)?.try_into().ok()?);
    let count = usize::from(u16::from_be_bytes(data.get(4..6)?.try_into().ok()?));
    let mut out = BTreeMap::new();
    for i in 0..count {
        let record = data.get(12 + 16 * i..28 + 16 * i)?;
        let tag: Tag = record[..4].try_into().ok()?;
        let offset = u32::from_be_bytes(record[8..12].try_into().ok()?) as usize;
        let length = u32::from_be_bytes(record[12..16].try_into().ok()?) as usize;
        if length == 0 {
            continue;
        }
        out.insert(tag, data.get(offset..offset.checked_add(length)?)?);
    }
    Some((version, out))
}

/// `tables` as an sfnt of `version` in tag order, each table 4-byte aligned, with the
/// directory's checksums and `head`'s checksum adjustment.
pub(crate) fn write(version: u32, tables: &BTreeMap<Tag, Vec<u8>>) -> Vec<u8> {
    let count = tables.len() as u16;
    let mut power = 1u16;
    while power * 2 <= count {
        power *= 2;
    }
    let search_range = power * 16;
    let entry_selector = power.trailing_zeros() as u16;
    let range_shift = count * 16 - search_range;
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
    out
}

/// `head` with its checksum adjustment zeroed, as its checksum is taken.
fn zeroed_adjustment(head: &[u8]) -> Vec<u8> {
    let mut head = head.to_vec();
    if let Some(field) = head.get_mut(HEAD_CHECKSUM_ADJUSTMENT..HEAD_CHECKSUM_ADJUSTMENT + 4) {
        field.fill(0);
    }
    head
}
