//! Compact Table Format back to an sfnt: block 1's tables kept as they are except
//! `glyf`, `loca`, `cvt `, `hdmx` and `VDMX`, which are decoded, then the whole written
//! as an sfnt with its table checksums and `head`'s checksum adjustment.

use std::collections::BTreeMap;

use super::MtxError;
use super::reader::Reader;
use super::{glyf, tables};

use crate::sfnt::{self, HEAD, HEAD_CHECKSUM_ADJUSTMENT, HEAD_INDEX_TO_LOC_FORMAT, Tag};

const MAXP: Tag = *b"maxp";
const HHEA: Tag = *b"hhea";
const HMTX: Tag = *b"hmtx";
const GLYF: Tag = *b"glyf";
const LOCA: Tag = *b"loca";
const CVT: Tag = *b"cvt ";
const HDMX: Tag = *b"hdmx";
const VDMX: Tag = *b"VDMX";

/// `head.unitsPerEm`.
const HEAD_UNITS_PER_EM: usize = 18;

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
    sfnt::write(sfnt::TRUETYPE, &out).ok_or(MtxError::Malformed("table count"))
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
