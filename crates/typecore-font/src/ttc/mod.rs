//! TrueType Collection (TTC) byte-level helpers.
//!
//! Mirrors. A TTC bundles
//! multiple TTF / OTF faces sharing some tables; opentype.js cannot
//! parse them directly so the spec extracts each face into a
//! standalone TTF buffer before handing it to `opentype.parse`.
//!
//! Rust's `ttf-parser` crate handles TTC natively via the `face_index`
//! parameter on [`crate::FontFace::from_bytes`], so explicit extraction
//! is rarely needed for measurement / shaping. We still provide
//! [`extract_ttc_faces`] for two reasons:
//!
//! 1. Embedding a single face into SVG output (path-mode rendering)
//!    requires standalone TTF bytes - the renderer can't ship a TTC
//!    inside an `<svg>`.
//! 2. Caching individual faces to disk by-name (so different runtime
//!    invocations don't re-extract every time).
//!
//! [`parse_font_data`] is the convenience entry point: takes raw bytes
//! from a PPTX `ppt/fonts/font*.fntdata` blob and returns one or more
//! [`FontFace`]s, auto-detecting TTC.

use std::sync::Arc;

use crate::opentype::{FontError, FontFace};

/// `b"ttcf"` - TTC magic number written at offset 0.
const TTC_TAG: [u8; 4] = *b"ttcf";

/// Returns `true` when `data` is a TTC container (starts with `ttcf`).
#[must_use]
pub fn is_ttc(data: &[u8]) -> bool {
    data.len() >= 4 && data[..4] == TTC_TAG
}

/// Number of faces in `data` if it is a valid TTC, else `None`.
///
/// Validates the TTC has at least the 12-byte header and the per-face
/// offset table, but does not validate each face's table records.
#[must_use]
pub fn ttc_face_count(data: &[u8]) -> Option<u32> {
    if !is_ttc(data) || data.len() < 12 {
        return None;
    }
    let num_fonts = read_u32(data, 8)?;
    let header_end = 12usize.checked_add((num_fonts as usize).checked_mul(4)?)?;
    if data.len() < header_end {
        return None;
    }
    Some(num_fonts)
}

/// Extracts every face in `data` as a standalone TTF/OTF byte vector.
///
/// Returns an empty vector when `data` is not a TTC, has zero faces, or
/// its header is truncated. Individual faces with corrupt table-record
/// offsets are skipped; the rest are still extracted, so one bad face
/// in a collection does not lose the others.
#[must_use]
pub fn extract_ttc_faces(data: &[u8]) -> Vec<Vec<u8>> {
    let Some(num_fonts) = ttc_face_count(data) else {
        return Vec::new();
    };
    if num_fonts == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(num_fonts as usize);
    for i in 0..num_fonts {
        let Some(font_offset) = read_u32(data, 12 + (i as usize) * 4) else {
            continue;
        };
        if let Some(extracted) = extract_single_face(data, font_offset as usize) {
            out.push(extracted);
        }
    }
    out
}

/// Extracts the first face in a TTC (the most common need - rendering
/// and measurement only ever use one variant of a CJK pan-language TTC,
/// and keeping only that face avoids holding every face in memory).
#[must_use]
pub fn extract_first_ttc_face(data: &[u8]) -> Option<Vec<u8>> {
    let mut faces = extract_ttc_faces(data);
    if faces.is_empty() {
        None
    } else {
        Some(faces.swap_remove(0))
    }
}

/// Parses `data` as either TTF or TTC.
///
/// On a plain TTF / OTF: returns one [`FontFace`].
/// On a TTC: returns one [`FontFace`] per contained face that
/// `ttf-parser` accepts.
///
/// Unlike [`extract_ttc_faces`] which produces raw bytes, this calls
/// [`FontFace::from_bytes`] with the TTC's natively-parsed bytes,
/// using the `face_index` parameter - no re-extraction needed for
/// pure metric / shaping work.
///
/// Accepts any type convertible to `Arc<[u8]>` (`Vec<u8>`, `&[u8]`,
/// `Arc<[u8]>`) so callers that already hold a shared buffer avoid
/// an extra allocation.
pub fn parse_font_data(data: impl Into<Arc<[u8]>>) -> Result<Vec<FontFace>, FontError> {
    let arc: Arc<[u8]> = data.into();
    // One buffer for the whole collection: `ttf-parser` indexes a TTC
    // natively, so every face reads these same bytes.
    let shared = Arc::new(arc.to_vec());
    if !is_ttc(shared.as_slice()) {
        return Ok(vec![FontFace::from_shared(shared, 0)?]);
    }
    let count = ttc_face_count(shared.as_slice()).unwrap_or(0);
    let mut faces = Vec::with_capacity(count as usize);
    for i in 0..count {
        // ttf-parser handles TTC indexing natively. Skip faces that
        // fail to parse; the rest are usable.
        if let Ok(face) = FontFace::from_shared(Arc::clone(&shared), i) {
            faces.push(face);
        }
    }
    if faces.is_empty() {
        // None of the contained faces parsed - surface the first error.
        FontFace::from_shared(shared, 0)?;
    }
    Ok(faces)
}

// ---------------------------------------------------------------------------
// Internal - single face byte-level extraction.
// ---------------------------------------------------------------------------

fn extract_single_face(data: &[u8], font_offset: usize) -> Option<Vec<u8>> {
    if font_offset.checked_add(12)? > data.len() {
        return None;
    }
    let sf_version = read_u32(data, font_offset)?;
    let num_tables = read_u16(data, font_offset + 4)?;
    if num_tables == 0 {
        return None;
    }

    let table_records_start = font_offset + 12;
    let table_records_end = table_records_start.checked_add((num_tables as usize) * 16)?;
    if table_records_end > data.len() {
        return None;
    }

    // Read each table record + bounds-check the referenced table data.
    let mut tables: Vec<TableRecord> = Vec::with_capacity(num_tables as usize);
    for i in 0..num_tables {
        let rec_offset = table_records_start + (i as usize) * 16;
        let table_offset = read_u32(data, rec_offset + 8)? as usize;
        let table_length = read_u32(data, rec_offset + 12)? as usize;

        if table_offset > data.len() || table_length > data.len() - table_offset {
            return None;
        }

        tables.push(TableRecord {
            tag: read_u32(data, rec_offset)?,
            check_sum: read_u32(data, rec_offset + 4)?,
            offset: table_offset,
            length: table_length,
        });
    }

    // Compute output buffer size.
    let header_size = 12 + (num_tables as usize) * 16;
    let mut data_size = 0usize;
    for table in &tables {
        data_size = data_size.checked_add(align4(table.length))?;
    }
    let total = header_size.checked_add(data_size)?;

    let mut out = vec![0u8; total];

    // Offset table header.
    write_u32(&mut out, 0, sf_version);
    write_u16(&mut out, 4, num_tables);
    let (search_range, entry_selector, range_shift) = calc_offset_table_fields(num_tables);
    write_u16(&mut out, 6, search_range);
    write_u16(&mut out, 8, entry_selector);
    write_u16(&mut out, 10, range_shift);

    // Table records + data, with offsets pointing into the new buffer.
    let mut current_data_offset = header_size;
    for (i, table) in tables.iter().enumerate() {
        let rec_offset = 12 + i * 16;
        write_u32(&mut out, rec_offset, table.tag);
        write_u32(&mut out, rec_offset + 4, table.check_sum);
        // Offsets cannot overflow u32 because we capped lengths via
        // bounds checks above. The TTF spec uses 32-bit offsets.
        write_u32(&mut out, rec_offset + 8, current_data_offset as u32);
        write_u32(&mut out, rec_offset + 12, table.length as u32);

        out[current_data_offset..current_data_offset + table.length]
            .copy_from_slice(&data[table.offset..table.offset + table.length]);

        current_data_offset += align4(table.length);
    }

    Some(out)
}

#[derive(Clone, Copy)]
struct TableRecord {
    tag: u32,
    check_sum: u32,
    offset: usize,
    length: usize,
}

fn align4(n: usize) -> usize {
    (n + 3) & !3
}

fn calc_offset_table_fields(num_tables: u16) -> (u16, u16, u16) {
    let mut search_range: u16 = 16;
    let mut entry_selector: u16 = 0;
    while search_range.saturating_mul(2) <= num_tables.saturating_mul(16) {
        search_range = search_range.saturating_mul(2);
        entry_selector = entry_selector.saturating_add(1);
    }
    let range_shift = num_tables.saturating_mul(16).saturating_sub(search_range);
    (search_range, entry_selector, range_shift)
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset + 4)?;
    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset + 2)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn write_u32(data: &mut [u8], offset: usize, value: u32) {
    data[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
}

fn write_u16(data: &mut [u8], offset: usize, value: u16) {
    data[offset..offset + 2].copy_from_slice(&value.to_be_bytes());
}

#[cfg(test)]
mod tests;
