//! The tables Compact Table Format re-encodes besides `glyf`: `cvt ` as deltas in one to
//! three bytes (section 5.2), and `hdmx` and `VDMX` as the surprise against a prediction
//! in magnitude dependent bits (sections 5.3 to 5.5).

use super::MtxError;
use super::bits::MagnitudeReader;
use super::reader::Reader;

/// A table version at or above this marks one stored as it was, its version written as
/// `0xFFFF - version`.
const STORED_AS_IS: u16 = 0x8000;

/// The `cvt ` table: each value stored as its difference from the one before.
pub(super) fn cvt(data: &[u8]) -> Result<Vec<u8>, MtxError> {
    const LOWEST: i32 = 238;
    let mut r = Reader::new(data);
    let count = r.u16()?;
    let mut out = Vec::with_capacity(usize::from(count) * 2);
    let mut last: i16 = 0;
    for _ in 0..count {
        let code = r.u8()?;
        let delta: i32 = match code {
            0..=237 => i32::from(code),
            238 => i32::from(r.i16()?),
            239..=247 => -(i32::from(r.u8()?) + i32::from(code - 239) * LOWEST),
            248..=255 => i32::from(r.u8()?) + i32::from(code - 247) * LOWEST,
        };
        // Differences wrap modulo 2^16.
        last = last.wrapping_add(delta as i16);
        out.extend_from_slice(&last.to_be_bytes());
    }
    Ok(out)
}

/// A device advance width as predicted from the design advance: scaled to `ppem`,
/// rounded at 1/64 pixel and then to the pixel.
fn predicted_width(ppem: u8, advance: u16, units_per_em: u16) -> i32 {
    let upem = i64::from(units_per_em.max(1));
    let scaled = (64 * i64::from(ppem) * i64::from(advance) + upem / 2) / upem;
    ((scaled + 32) / 64) as i32
}

/// The `hdmx` table: each record's widths as surprises against the advances of `hmtx`.
pub(super) fn hdmx(data: &[u8], advances: &[u16], units_per_em: u16) -> Result<Vec<u8>, MtxError> {
    let mut r = Reader::new(data);
    let version = r.u16()?;
    if version >= STORED_AS_IS {
        let mut out = data.to_vec();
        out[..2].copy_from_slice(&(0xFFFF - version).to_be_bytes());
        return Ok(out);
    }
    let records = r.u16()?;
    let record_size = r.u32()? as usize;
    let mut sizes = Vec::with_capacity(usize::from(records));
    for _ in 0..records {
        sizes.push((r.u8()?, r.u8()?));
    }
    let glyphs = advances.len();
    if record_size < glyphs + 2 {
        return Err(MtxError::Malformed("hdmx record size"));
    }
    let mut bits = MagnitudeReader::new(&data[r.position()..]);
    let mut out = Vec::with_capacity(8 + record_size * usize::from(records));
    out.extend_from_slice(&version.to_be_bytes());
    out.extend_from_slice(&records.to_be_bytes());
    out.extend_from_slice(&(record_size as u32).to_be_bytes());
    for (ppem, max_width) in sizes {
        let start = out.len();
        out.push(ppem);
        out.push(max_width);
        for &advance in advances {
            let width = predicted_width(ppem, advance, units_per_em) + bits.value()?;
            out.push(u8::try_from(width).map_err(|_| MtxError::Malformed("hdmx width"))?);
        }
        out.resize(start + record_size, 0);
    }
    Ok(out)
}

/// The `VDMX` table: each group's heights as surprises against the ppem after the last
/// and the group's average multipliers (7.11 fixed point).
///
/// The encoder leaves everything before the first ratio's offset as it was, offsets
/// included, and writes the groups one after another from there; decoded the same way,
/// the offsets name the decoded groups.
pub(super) fn vdmx(data: &[u8]) -> Result<Vec<u8>, MtxError> {
    let mut r = Reader::new(data);
    let version = r.u16()?;
    if version >= STORED_AS_IS {
        let mut out = data.to_vec();
        out[..2].copy_from_slice(&(0xFFFF - version).to_be_bytes());
        return Ok(out);
    }
    let groups = r.u16()?;
    let ratios = r.u16()?;
    r.bytes(4 * usize::from(ratios))?;
    let mut first = None;
    for _ in 0..ratios {
        let offset = usize::from(r.u16()?);
        first.get_or_insert(offset);
    }
    let first = first.ok_or(MtxError::Malformed("VDMX ratios"))?;
    if first < r.position() {
        return Err(MtxError::Malformed("VDMX offset"));
    }
    let mut out = data.get(..first).ok_or(MtxError::Truncated)?.to_vec();
    let mut at = first;
    for _ in 0..groups {
        at += vdmx_group(data.get(at..).ok_or(MtxError::Truncated)?, &mut out)?;
    }
    Ok(out)
}

/// Decodes the compressed group at the start of `data` onto `out` and returns the number
/// of compressed bytes it took.
fn vdmx_group(data: &[u8], out: &mut Vec<u8>) -> Result<usize, MtxError> {
    let mut g = Reader::new(data);
    let recs = g.u16()?;
    let y_max_mult = i32::from(g.i16()?);
    let y_min_mult = i32::from(g.i16()?);
    let mut bits = MagnitudeReader::new(&data[6..]);
    let mut entries = Vec::with_capacity(usize::from(recs));
    let mut predicted_ppem = 8i32;
    for _ in 0..recs {
        let ppem = predicted_ppem + bits.value()?;
        let y_max = (ppem * y_max_mult + 1024) / 2048 + bits.value()?;
        let y_min = -((ppem * y_min_mult + 1024) / 2048) + bits.value()?;
        entries.push((ppem, y_max, y_min));
        predicted_ppem = ppem + 1;
    }
    let (start, end) = match (entries.first(), entries.last()) {
        (Some(f), Some(l)) => (f.0, l.0),
        _ => (0, 0),
    };
    let narrow = |v: i32, what| u8::try_from(v).map_err(|_| MtxError::Malformed(what));
    out.extend_from_slice(&recs.to_be_bytes());
    out.push(narrow(start, "VDMX start size")?);
    out.push(narrow(end, "VDMX end size")?);
    for (ppem, y_max, y_min) in entries {
        let word = |v: i32, what| i16::try_from(v).map_err(|_| MtxError::Malformed(what));
        let ppem = u16::try_from(ppem).map_err(|_| MtxError::Malformed("VDMX ppem"))?;
        out.extend_from_slice(&ppem.to_be_bytes());
        out.extend_from_slice(&word(y_max, "VDMX yMax")?.to_be_bytes());
        out.extend_from_slice(&word(y_min, "VDMX yMin")?.to_be_bytes());
    }
    Ok(6 + bits.next_byte())
}

#[cfg(test)]
mod tests {
    use super::super::MtxError;
    use super::{cvt, vdmx};

    #[test]
    fn cvt_values_are_running_sums_of_their_codes() {
        // 5 (one byte), +238*1+2 (248 then 2), -(238*2+3) (241 then 3), word 0x7000.
        let data = [0, 4, 5, 248, 2, 241, 3, 238, 0x70, 0x00];
        let out = cvt(&data).unwrap();
        let values: Vec<i16> = out
            .chunks(2)
            .map(|c| i16::from_be_bytes([c[0], c[1]]))
            .collect();
        let a = 5i16;
        let b = a + 240;
        let c = b - 479;
        let d = c.wrapping_add(0x7000);
        assert_eq!(values, [a, b, c, d]);
    }

    /// One ratio, one group of two heights: the prediction from the multipliers (1.0 and
    /// 0.5 in 7.11) with the surprises +1 on the first yMax, +1 on the second ppem and -1
    /// on the second yMin.
    /// The offset points past a padding byte after the header, where the encoder found
    /// the group in the uncompressed table; the header and the padding are kept as written.
    #[test]
    fn vdmx_heights_are_predictions_plus_surprises() {
        let mut data = vec![0, 1, 0, 1, 0, 1, 1, 1, 1, 1, 0, 13, 0];
        data.extend_from_slice(&[0, 2, 0x08, 0x00, 0x04, 0x00]);
        // 0 | 100 | 0 | 100 | 0 | 101, least significant bit first.
        data.extend_from_slice(&[0x22, 0x0A]);
        let out = vdmx(&data).unwrap();
        let mut expected = vec![0, 1, 0, 1, 0, 1, 1, 1, 1, 1, 0, 13, 0];
        expected.extend_from_slice(&[0, 2, 8, 10]);
        for (ppem, y_max, y_min) in [(8i16, 9i16, -4i16), (10, 10, -6)] {
            expected.extend_from_slice(&ppem.to_be_bytes());
            expected.extend_from_slice(&y_max.to_be_bytes());
            expected.extend_from_slice(&y_min.to_be_bytes());
        }
        assert_eq!(out, expected);
    }

    #[test]
    fn a_table_stored_as_it_was_gets_its_version_back() {
        let out = vdmx(&[0xFF, 0xFE, 1, 2, 3]).unwrap();
        assert_eq!(out, [0, 1, 1, 2, 3]);
    }

    /// Two groups: the second ratio's offset is where the second group starts once the
    /// first is decoded (18 + 4 + 6), not where it starts in the compressed table.
    #[test]
    fn vdmx_offsets_name_the_decoded_positions() {
        let mut data = vec![0, 1, 0, 2, 0, 2, 1, 1, 1, 1, 1, 2, 2, 2, 0, 18, 0, 28];
        // One entry each, every surprise zero: ppem 8, yMax 4, yMin -2.
        for _ in 0..2 {
            data.extend_from_slice(&[0, 1, 0x04, 0x00, 0x02, 0x00, 0x00]);
        }
        let out = vdmx(&data).unwrap();
        let mut expected = vec![0, 1, 0, 2, 0, 2, 1, 1, 1, 1, 1, 2, 2, 2, 0, 18, 0, 28];
        for _ in 0..2 {
            expected.extend_from_slice(&[0, 1, 8, 8, 0, 8, 0, 4, 0xFF, 0xFE]);
        }
        assert_eq!(out, expected);
    }

    #[test]
    fn a_vdmx_offset_inside_the_header_is_refused() {
        let mut data = vec![0, 1, 0, 1, 0, 1, 1, 1, 1, 1, 0, 11];
        data.extend_from_slice(&[0, 2, 0x08, 0x00, 0x04, 0x00, 0x22, 0x0A]);
        assert_eq!(vdmx(&data), Err(MtxError::Malformed("VDMX offset")));
    }
}
