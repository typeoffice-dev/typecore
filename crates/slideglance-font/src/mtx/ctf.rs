//! Compact Table Format back to an sfnt: block 1's tables kept as they are except
//! `glyf`, `loca`, `cvt `, `hdmx` and `VDMX`, which are decoded, then the whole written
//! as an sfnt with its table checksums and `head`'s checksum adjustment.

use std::collections::BTreeMap;

use super::MtxError;
use super::reader::Reader;
use super::{glyf, tables};

type Tag = [u8; 4];

const HEAD: Tag = *b"head";
const MAXP: Tag = *b"maxp";
const HHEA: Tag = *b"hhea";
const HMTX: Tag = *b"hmtx";
const GLYF: Tag = *b"glyf";
const LOCA: Tag = *b"loca";
const CVT: Tag = *b"cvt ";
const HDMX: Tag = *b"hdmx";
const VDMX: Tag = *b"VDMX";

/// `head`'s fields this rebuild writes.
const HEAD_CHECKSUM_ADJUSTMENT: usize = 8;
const HEAD_UNITS_PER_EM: usize = 18;
const HEAD_INDEX_TO_LOC_FORMAT: usize = 50;

/// The sfnt the three decompressed blocks describe.
pub(super) fn rebuild(rest: &[u8], push: &[u8], code: &[u8]) -> Result<Vec<u8>, MtxError> {
    let source = directory(rest)?;
    let table = |tag: &Tag| source.get(tag).copied();
    let maxp = table(&MAXP).ok_or(MtxError::Malformed("no maxp"))?;
    let glyph_count = usize::from(Reader::new(maxp.get(4..).ok_or(MtxError::Truncated)?).u16()?);
    let mut head = table(&HEAD).ok_or(MtxError::Malformed("no head"))?.to_vec();
    if head.len() < 54 {
        return Err(MtxError::Malformed("head size"));
    }
    let units_per_em = u16::from_be_bytes([head[HEAD_UNITS_PER_EM], head[HEAD_UNITS_PER_EM + 1]]);

    let mut out: BTreeMap<Tag, Vec<u8>> = source
        .iter()
        .filter(|(tag, _)| ![GLYF, LOCA, CVT, HDMX, VDMX, HEAD].contains(tag))
        .map(|(tag, data)| (*tag, data.to_vec()))
        .collect();
    if let Some(glyf_data) = table(&GLYF) {
        let (glyf_table, offsets) = glyf::rebuild(glyf_data, push, code, glyph_count)?;
        let mut loca = Vec::with_capacity(offsets.len() * 4);
        for offset in offsets {
            loca.extend_from_slice(&offset.to_be_bytes());
        }
        out.insert(GLYF, glyf_table);
        out.insert(LOCA, loca);
        head[HEAD_INDEX_TO_LOC_FORMAT..HEAD_INDEX_TO_LOC_FORMAT + 2]
            .copy_from_slice(&1u16.to_be_bytes());
    }
    if let Some(cvt) = table(&CVT) {
        out.insert(CVT, tables::cvt(cvt)?);
    }
    if let Some(hdmx) = table(&HDMX) {
        let advances = advances(table(&HHEA), table(&HMTX), glyph_count)?;
        out.insert(HDMX, tables::hdmx(hdmx, &advances, units_per_em)?);
    }
    if let Some(vdmx) = table(&VDMX) {
        out.insert(VDMX, tables::vdmx(vdmx)?);
    }
    head[HEAD_CHECKSUM_ADJUSTMENT..HEAD_CHECKSUM_ADJUSTMENT + 4].fill(0);
    out.insert(HEAD, head);
    Ok(write_sfnt(&out))
}

/// Block 1's tables by tag. A table stated with no length (`loca`) is left out.
fn directory(data: &[u8]) -> Result<BTreeMap<Tag, &[u8]>, MtxError> {
    let mut r = Reader::new(data);
    r.u32()?; // sfnt version
    let count = r.u16()?;
    r.bytes(6)?;
    let mut tables = BTreeMap::new();
    for _ in 0..count {
        let tag: Tag = r
            .bytes(4)?
            .try_into()
            .map_err(|_| MtxError::Malformed("table tag"))?;
        r.u32()?; // checksum, not kept by the encoder
        let offset = r.u32()? as usize;
        let length = r.u32()? as usize;
        if length == 0 {
            continue;
        }
        let end = offset.checked_add(length).ok_or(MtxError::Truncated)?;
        tables.insert(tag, data.get(offset..end).ok_or(MtxError::Truncated)?);
    }
    Ok(tables)
}

/// Each glyph's advance width from `hmtx`, the last stated one repeated past
/// `hhea`'s count.
fn advances(
    hhea: Option<&[u8]>,
    hmtx: Option<&[u8]>,
    glyph_count: usize,
) -> Result<Vec<u16>, MtxError> {
    let hhea = hhea.ok_or(MtxError::Malformed("hdmx with no hhea"))?;
    let hmtx = hmtx.ok_or(MtxError::Malformed("hdmx with no hmtx"))?;
    let metrics = usize::from(Reader::new(hhea.get(34..).ok_or(MtxError::Truncated)?).u16()?);
    let mut r = Reader::new(hmtx);
    let mut out = Vec::with_capacity(glyph_count);
    let mut last = 0;
    for i in 0..glyph_count {
        if i < metrics {
            last = r.u16()?;
            r.u16()?;
        }
        out.push(last);
    }
    Ok(out)
}

fn checksum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0u32, |sum, chunk| {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

/// `tables` as an sfnt in tag order, each table 4-byte aligned, with the directory's
/// checksums and `head`'s checksum adjustment.
fn write_sfnt(tables: &BTreeMap<Tag, Vec<u8>>) -> Vec<u8> {
    let count = tables.len() as u16;
    let mut power = 1u16;
    while power * 2 <= count {
        power *= 2;
    }
    let search_range = power * 16;
    let entry_selector = power.trailing_zeros() as u16;
    let range_shift = count * 16 - search_range;
    let mut out = Vec::new();
    out.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    for v in [count, search_range, entry_selector, range_shift] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    let mut offset = 12 + 16 * tables.len();
    let mut head_at = None;
    for (tag, data) in tables {
        out.extend_from_slice(tag);
        out.extend_from_slice(&checksum(data).to_be_bytes());
        out.extend_from_slice(&(offset as u32).to_be_bytes());
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        if *tag == HEAD {
            head_at = Some(offset);
        }
        offset += data.len().div_ceil(4) * 4;
    }
    for data in tables.values() {
        out.extend_from_slice(data);
        out.resize(out.len().div_ceil(4) * 4, 0);
    }
    if let Some(at) = head_at {
        let adjustment = 0xB1B0_AFBAu32.wrapping_sub(checksum(&out));
        out[at + HEAD_CHECKSUM_ADJUSTMENT..at + HEAD_CHECKSUM_ADJUSTMENT + 4]
            .copy_from_slice(&adjustment.to_be_bytes());
    }
    out
}
