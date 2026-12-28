//! The metafiles `emf-core` would panic on, found before it is called.
//!
//! Where panics abort (`wasm32-unknown-unknown`) a panic inside the
//! interpreter ends the app, so [`check`] reads the records the
//! interpreter indexes or subtracts from without a bound and refuses a
//! metafile whose values would take it out of range. The cases are the
//! ones fuzzing found (`tests/hostile.rs`: every truncation, field values
//! at their limits and seeded bit flips of the test metafiles), each
//! traced to the interpreter's code:
//!
//! - An object record whose index is past the handle table the header
//!   sizes: `EmfObjectTable::set` and `delete` index it unchecked.
//! - A text record whose string or spacing offset points before the bytes
//!   already read: `EmrText::parse` subtracts the read length from it
//!   unchecked, and the wrapped length drives an allocation.
//! - A record shorter than the fields it states. The interpreter reads a
//!   record's fields from the stream whatever its size says, so it reads the
//!   rest of them out of the records after it and from there parses the
//!   stream at other places than its sizes give, where the two cases above
//!   are found again in bytes this walk never reads as records. Refusing
//!   such a record keeps the walk and the interpreter on the same records.
//!   [`fields_read`] gives what each record type reads: the fixed part the
//!   interpreter reads (measured by playing each type with a zero-filled
//!   payload one word shorter and longer) and the arrays, strings and
//!   bitmaps its counts and offsets name. A type it does not list is one
//!   whose size the interpreter checks itself, or one no case reached.
//! - A bitmap whose header states more than the record holds
//!   ([`crate::bitmap`]).
//!
//! A WMF is walked by [`wmf`], which also counts what its records draw; what
//! the records of an EMF draw is counted while it plays (`emf-core`'s
//! `Work`), but for the bitmaps, which are counted here.

mod wmf;

use crate::VectorError;
use crate::bitmap::drawn_bytes;

/// `EMR_HEADER`, the first record of an EMF.
const EMR_HEADER: u32 = 1;
/// `EMR_EOF`, the last.
const EMR_EOF: u32 = 14;
/// `EMR_DELETEOBJECT`.
const EMR_DELETEOBJECT: u32 = 40;
/// The records that create an object at the index they carry after their
/// type and size: `EMR_CREATEPEN`, `EMR_CREATEBRUSHINDIRECT`,
/// `EMR_CREATEPALETTE`, `EMR_EXTCREATEFONTINDIRECTW`, `EMR_CREATEMONOBRUSH`,
/// `EMR_CREATEDIBPATTERNBRUSHPT`, `EMR_EXTCREATEPEN`, `EMR_CREATECOLORSPACE`
/// and `EMR_CREATECOLORSPACEW`.
const CREATES_OBJECT: [u32; 9] = [38, 39, 49, 82, 93, 94, 95, 99, 122];
/// `EMR_EXTTEXTOUTA` and `EMR_EXTTEXTOUTW`: one text structure after the
/// bounds, the graphics mode and the two scales.
const EMR_EXTTEXTOUTA: u32 = 83;
const EMR_EXTTEXTOUTW: u32 = 84;
/// `EMR_POLYTEXTOUTA` and `EMR_POLYTEXTOUTW`: a count of text structures
/// after the same fields.
const EMR_POLYTEXTOUTA: u32 = 96;
const EMR_POLYTEXTOUTW: u32 = 97;
/// Where the text structure of an `EMR_EXTTEXTOUT*` starts, and the count
/// of an `EMR_POLYTEXTOUT*`.
const TEXT_AT: usize = 36;
/// `EMR_STRETCHDIBITS` and `EMR_ALPHABLEND`, the records whose bitmap is drawn: where each
/// states its bitmap's header and pixels (an offset and a size) and the use of its colours.
const DRAWN_BITMAPS: [(u32, usize, usize, usize); 2] = [(81, 48, 56, 64), (114, 84, 92, 80)];
/// `ETO_PDY`: the spacing array holds two values a character.
const ETO_PDY: u32 = 0x2000;

/// Refuses a metafile the interpreter would panic on, or whose bitmaps (an EMF) or records (a WMF)
/// draw more than `left` bytes, and takes what they draw from it.
pub(crate) fn check(bytes: &[u8], left: &mut u64) -> Result<(), VectorError> {
    if u32_at(bytes, 0) != Some(EMR_HEADER) {
        return wmf::check(bytes, left);
    }
    // `nHandles` sizes the object table: indexes 0 to `nHandles` exist.
    let Some(handles) = u16_at(bytes, 56) else {
        return Ok(());
    };
    let mut at = 0;
    while let (Some(kind), Some(size)) = (u32_at(bytes, at), u32_at(bytes, at + 4)) {
        let size = size as usize;
        // The interpreter skips a record of no size and reads the next header after it.
        if size == 0 {
            at += 8;
            continue;
        }
        // A record smaller than its header, or not a whole number of words, leaves the
        // interpreter reading its fields out of the bytes of the records after it.
        if size < 8 || !size.is_multiple_of(4) {
            return Err(VectorError::Unreadable(String::from(
                "a record whose size is not a whole number of words past its header",
            )));
        }
        // A record the file ends inside is still read as far as the file goes.
        let end = at.saturating_add(size);
        let record = bytes.get(at..end.min(bytes.len())).unwrap_or_default();
        check_record(kind, record, u32::from(handles))?;
        if !take(left, bitmap_drawn(kind, record)?) {
            return Err(VectorError::Unreadable(
                "bitmaps of more bytes than there is work left for".to_owned(),
            ));
        }
        if kind == EMR_EOF || end >= bytes.len() {
            break;
        }
        at = end;
    }
    Ok(())
}

/// Takes `bytes` from `left`; whether that much was left.
fn take(left: &mut u64, bytes: u64) -> bool {
    let after = left.checked_sub(bytes);
    *left = after.unwrap_or(0);
    after.is_some()
}

/// The bytes the bitmap of `record` is drawn as, zero for a record that draws none.
fn bitmap_drawn(kind: u32, record: &[u8]) -> Result<u64, VectorError> {
    let Some((_, header, pixels, usage)) = DRAWN_BITMAPS.iter().find(|b| b.0 == kind) else {
        return Ok(0);
    };
    let part = |at: usize| {
        let (from, size) = (
            u32_at(record, at)? as usize,
            u32_at(record, at + 4)? as usize,
        );
        record.get(from..from.checked_add(size)?)
    };
    let (Some(header), Some(pixels), Some(usage)) =
        (part(*header), part(*pixels), u32_at(record, *usage))
    else {
        return Err(VectorError::Unreadable(
            "a bitmap past the end of its record".to_owned(),
        ));
    };
    // A record without a bitmap draws none.
    if header.is_empty() {
        return Ok(0);
    }
    drawn_bytes(header, usage, Some(pixels.len()))
}

fn check_record(kind: u32, record: &[u8], handles: u32) -> Result<(), VectorError> {
    let refuse = |why: &str| Err(VectorError::Unreadable(why.to_owned()));
    if CREATES_OBJECT.contains(&kind) || kind == EMR_DELETEOBJECT {
        match u32_at(record, 8) {
            Some(index) if index <= handles => {}
            Some(_) => return refuse("an object index past the header's handle table"),
            None => return refuse("an object record too short for its index"),
        }
    }
    let wide = matches!(kind, EMR_EXTTEXTOUTW | EMR_POLYTEXTOUTW);
    match kind {
        EMR_EXTTEXTOUTA | EMR_EXTTEXTOUTW => match text_end(record, TEXT_AT, wide) {
            Some(Some(_)) => {}
            Some(None) => return refuse("a text record whose offsets point before its own fields"),
            None => return refuse("a record shorter than the fields it states"),
        },
        EMR_POLYTEXTOUTA | EMR_POLYTEXTOUTW => {
            let Some(count) = u32_at(record, TEXT_AT) else {
                return refuse("a record shorter than the fields it states");
            };
            let mut at = TEXT_AT + 4;
            for _ in 0..count {
                match text_end(record, at, wide) {
                    Some(Some(end)) => at = end,
                    Some(None) => {
                        return refuse("a text record whose offsets point before its own fields");
                    }
                    None => return refuse("a record shorter than the fields it states"),
                }
            }
        }
        _ => {
            if fields_read(kind, record).is_some_and(|read| read > record.len() as u64) {
                return refuse("a record shorter than the fields it states");
            }
        }
    }
    Ok(())
}

/// How many bytes of a record of `kind` the interpreter reads, its header
/// included, from the counts and offsets `record` states; `None` for a type
/// whose size the interpreter checks itself or that this does not list. A
/// record too short to state a count reads past its end.
fn fields_read(kind: u32, record: &[u8]) -> Option<u64> {
    let at = |offset: usize| u32_at(record, offset).map(u64::from);
    // A count the record is too short to state reads past its end.
    let n = |offset: usize| Some(at(offset).unwrap_or(u64::MAX));
    Some(match kind {
        // EMR_HEADER: the header fields up to the device's size in millimetres.
        1 => 88,
        // EMR_POLYBEZIER to EMR_POLYLINETO: bounds, a count, that many points.
        2..=6 => 28u64.saturating_add(n(24)?.saturating_mul(8)),
        // EMR_POLYPOLYLINE, EMR_POLYPOLYGON: bounds, two counts, the polygon sizes, the points.
        7 | 8 => 32u64
            .saturating_add(n(24)?.saturating_mul(4))
            .saturating_add(n(28)?.saturating_mul(8)),
        // The 16-bit forms.
        85..=89 => 28u64.saturating_add(n(24)?.saturating_mul(4)),
        90 | 91 => 32u64
            .saturating_add(n(24)?.saturating_mul(4))
            .saturating_add(n(28)?.saturating_mul(4)),
        // EMR_POLYDRAW, EMR_POLYDRAW16: points, then a type byte a point.
        56 => 28u64.saturating_add(n(24)?.saturating_mul(9)),
        92 => 28u64.saturating_add(n(24)?.saturating_mul(5)),
        28 | 33 | 52 | 59 | 60 | 61 | 65 | 66 | 68 => 8,
        16 | 22 | 24 | 25 | 58 | 100 | 101 | 115 => 12,
        9..=13 | 26 | 27 | 51 | 54 | 109 | 120 => 16,
        15 | 112 | 113 => 20,
        29 | 30 | 39 | 42 | 43 | 53 | 62 | 63 | 64 | 111 => 24,
        38 | 41 | 103 => 28,
        35 | 44 => 32,
        45 | 46 | 47 | 55 => 40,
        // EMR_DELETEOBJECT: the index.
        40 => 12,
        // EMR_SETPALETTEENTRIES: its entries.
        50 => 20u64.saturating_add(n(16)?.saturating_mul(4)),
        // EMR_COMMENT: its data.
        70 => 12u64.saturating_add(n(8)?),
        // EMR_FILLRGN, EMR_FRAMERGN, EMR_INVERTRGN, EMR_PAINTRGN, EMR_EXTSELECTCLIPRGN:
        // the region data their size field names.
        71 => 32u64.saturating_add(n(24)?),
        72 => 40u64.saturating_add(n(24)?),
        73 | 74 => 28u64.saturating_add(n(24)?),
        75 => 16u64.saturating_add(n(8)?),
        // EMR_GRADIENTFILL: vertices, then triangles or rectangles.
        118 => {
            let per = if at(32) == Some(2) { 12 } else { 8 };
            36u64
                .saturating_add(n(24)?.saturating_mul(16))
                .saturating_add(n(28)?.saturating_mul(per))
        }
        // EMR_EXTCREATEPEN: its style entries and its brush bitmap.
        95 => 52u64
            .saturating_add(n(48)?.saturating_mul(4))
            .max(bitmap_end(record, &[(12, 16), (20, 24)])),
        // The bitmap records: their fixed fields and the bitmaps their offsets name.
        76 => bitmap_end(record, &[(84, 88), (92, 96)]).max(100),
        77 | 114 | 116 => bitmap_end(record, &[(84, 88), (92, 96)]).max(108),
        78 => bitmap_end(record, &[(84, 88), (92, 96), (112, 116), (120, 124)]).max(128),
        79 => bitmap_end(record, &[(96, 100), (104, 108), (124, 128), (132, 136)]).max(140),
        80 => bitmap_end(record, &[(48, 52), (56, 60)]).max(76),
        81 => bitmap_end(record, &[(48, 52), (56, 60)]).max(80),
        93 | 94 => bitmap_end(record, &[(16, 20), (24, 28)]).max(32),
        _ => return None,
    })
}

/// The end of the last of the `(offset, size)` fields' areas that holds
/// something; a field the record is too short to state counts as reaching
/// past it.
fn bitmap_end(record: &[u8], fields: &[(usize, usize)]) -> u64 {
    fields
        .iter()
        .map(
            |&(off, size)| match (u32_at(record, off), u32_at(record, size)) {
                (Some(_), Some(0)) => 0,
                (Some(off), Some(size)) => u64::from(off) + u64::from(size),
                _ => u64::MAX,
            },
        )
        .max()
        .unwrap_or(0)
}

/// Where the interpreter's reading of the text structure at `at` of
/// `record` ends: `Some(None)` where one of its unchecked subtractions
/// (`EmrText::parse`) would wrap, and `None` where the record ends first,
/// which the interpreter reports as an error of its own. Offsets count
/// from the record's start; the string and the spacing array are read
/// where they stand, after skipping to them.
fn text_end(record: &[u8], at: usize, wide: bool) -> Option<Option<usize>> {
    let chars = u64::from(u32_at(record, at + 8)?);
    let off_string = u64::from(u32_at(record, at + 12)?);
    let options = u32_at(record, at + 16)?;
    let start = at as u64;
    // The reference point, the count, the string offset and the options.
    let mut read = 20u64;
    let Some(room) = off_string
        .checked_sub(start)
        .and_then(|r| r.checked_sub(read))
    else {
        return Some(None);
    };
    if room >= 20 {
        read += 16;
    }
    let off_dx = u64::from(u32_at(record, at + read as usize)?);
    read += 4;
    let Some(skip) = off_string
        .checked_sub(start)
        .and_then(|r| r.checked_sub(read))
    else {
        return Some(None);
    };
    read += skip + chars * if wide { 2 } else { 1 };
    let Some(skip) = off_dx.checked_sub(start).and_then(|r| r.checked_sub(read)) else {
        return Some(None);
    };
    let per_char = if options & ETO_PDY != 0 { 8 } else { 4 };
    read += skip + chars * per_char;
    let end = start + read;
    (end <= record.len() as u64).then_some(Some(end as usize))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let b = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let b = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An EMF of one record of `kind` with `payload` zero bytes, after a
    /// header naming eight handles and before the end-of-file record.
    fn one_record(kind: u32, payload: usize) -> Vec<u8> {
        let words = |v: &[u32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        let size = u32::try_from(8 + payload).expect("small");
        let total = u32::try_from(88 + 8 + payload + 20).expect("small");
        let mut out = words(&[
            1,
            88,
            0,
            0,
            99,
            99,
            0,
            0,
            2645,
            2645,
            0x464D_4520,
            0x0001_0000,
            total,
            3,
        ]);
        out.extend_from_slice(&8u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend(words(&[0, 0, 0, 100, 100, 26, 26]));
        out.extend(words(&[kind, size]));
        out.extend(vec![0u8; payload]);
        out.extend(words(&[14, 20, 0, 16, 20]));
        out
    }

    /// The interpreter on `bytes`, its panics caught.
    fn plays(bytes: &[u8]) -> bool {
        std::panic::catch_unwind(|| emf_core::converter::convert_to_svg(bytes))
            .is_ok_and(|r| r.is_ok())
    }

    #[test]
    fn the_fixed_part_of_each_listed_type_is_what_the_interpreter_reads() {
        // Each type the interpreter plays from zeros: with the payload the table
        // gives it plays, and one word shorter it reads into the record after it.
        let kinds = [
            2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 15, 16, 22, 24, 25, 26, 27, 28, 29, 30, 33, 35,
            38, 39, 41, 42, 43, 44, 45, 46, 47, 50, 51, 52, 53, 54, 55, 56, 58, 59, 60, 61, 62, 63,
            64, 65, 66, 68, 70, 71, 72, 73, 74, 85, 86, 87, 88, 89, 90, 91, 92, 95, 100, 101, 103,
            109, 111, 112, 113, 115, 118, 120,
        ];
        for kind in kinds {
            let zeros = vec![0u8; 400];
            let read = fields_read(kind, &zeros).expect("a listed type");
            let payload = usize::try_from(read).expect("small") - 8;
            assert!(
                plays(&one_record(kind, payload)),
                "type {kind} with {payload} bytes"
            );
            if payload > 0 {
                assert!(
                    !plays(&one_record(kind, payload - 4)),
                    "type {kind} with {} bytes",
                    payload - 4
                );
            }
        }
    }
}
