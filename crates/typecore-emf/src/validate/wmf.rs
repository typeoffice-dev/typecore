//! What a WMF asks of the interpreter, counted before it runs.
//!
//! `wmf-core` reads each record within the size the record states, or ends with an error, so
//! this walk and it stay on the same records. What it does without a bound is counted here:
//!
//! - a record that names an object copies it (a brush's bitmap for every shape it fills, a
//!   region's scan lines for every record that paints it), and saving the state copies the whole
//!   object table;
//! - a new object is put into the first free place of the table, which is looked for from its
//!   start;
//! - a bitmap's colours and pixels are reserved by what its header states ([`drawn_bytes`]).

use std::collections::BTreeSet;

use super::{take, u16_at, u32_at};
use crate::VectorError;
use crate::bitmap::drawn_bytes;

/// The key a placeable metafile's header of 22 bytes starts with.
const PLACEABLE: u32 = 0x9AC6_CDD7;
/// `META_HEADER`: its size and where it states how many objects the table holds.
const HEADER: usize = 18;
const OBJECTS_AT: usize = 10;

/// What a record leaves in the document beside its text, and an object in the table.
const RECORD: u64 = 256;
/// The bytes written for one of a region's: a scan line of 4 becomes a rectangle in a path.
const REGION: u64 = 16;
/// The bytes written for one of a text's: a character and its advance become an element.
const TEXT: u64 = 128;
/// The bytes written for one of any other record's: a coordinate of 2 becomes its digits.
const OTHER: u64 = 4;

/// An object of the table; none where it is copied as no bytes.
#[derive(Clone, Copy, Default)]
struct Object {
    /// The bytes it is copied as.
    bytes: u64,
    brush: bool,
}

/// The table of the objects a WMF makes.
struct Objects {
    places: Vec<Object>,
    free: BTreeSet<u16>,
    total: u64,
}

impl Objects {
    fn new(places: u16) -> Self {
        Self {
            places: vec![Object::default(); usize::from(places)],
            free: (0..places).collect(),
            total: 0,
        }
    }

    /// Puts `object` into the first free place; a full table leaves it out. Gives what looking
    /// for the place takes.
    fn put(&mut self, object: Object) -> u64 {
        if let Some(place) = self.free.pop_first() {
            self.places[usize::from(place)] = object;
            self.total += object.bytes;
        }
        self.places.len() as u64 / 8
    }

    fn remove(&mut self, place: u16) {
        if let Some(object) = self.places.get_mut(usize::from(place)) {
            self.total -= std::mem::take(object).bytes;
            self.free.insert(place);
        }
    }

    /// The object at `place`, one of no bytes where there is none.
    fn at(&self, place: Option<u16>) -> Object {
        place
            .and_then(|p| self.places.get(usize::from(p)))
            .copied()
            .unwrap_or_default()
    }

    /// The bytes of a copy of the table.
    fn copied(&self) -> u64 {
        self.places.len() as u64 * RECORD + self.total
    }
}

/// Refuses a WMF the interpreter would panic on, or whose records together draw more than `left`
/// bytes, and takes what they draw from it. A stream that is no WMF is left to the interpreter.
pub(super) fn check(bytes: &[u8], left: &mut u64) -> Result<(), VectorError> {
    let start = if u32_at(bytes, 0) == Some(PLACEABLE) {
        22
    } else {
        0
    };
    let Some(places) = u16_at(bytes, start + OBJECTS_AT) else {
        return Ok(());
    };
    let mut objects = Objects::new(places);
    // The bytes of the brush last selected, which each shape copies. Pens, fonts and the rest
    // are held apart from it, and neither saving nor restoring the state changes it or the table.
    let mut brush = 0;
    let mut at = start + HEADER;
    while let (Some(words), Some(function)) = (u32_at(bytes, at), u16_at(bytes, at + 4)) {
        let size = words as usize * 2;
        let end = at.saturating_add(size);
        // The interpreter reports a record that does not hold its own header or that the file
        // ends inside.
        let Some(record) = bytes.get(at..end).filter(|_| size >= 6) else {
            return Ok(());
        };
        if function == 0 {
            return Ok(());
        }
        let field = |offset: usize| u16_at(record, offset);
        let length = record.len() as u64;
        let cost = match function {
            // META_CREATEPATTERNBRUSH: a 16-bit bitmap's header, then its pixels at 38.
            0x01F9 => {
                let bytes = bitmap16(record, 6, 38)?;
                objects.put(Object { bytes, brush: true })
            }
            // META_DIBCREATEPATTERNBRUSH: a style, the use of the colours, the bitmap. A
            // brush of the pattern style reads its colours whatever the use says.
            0x0142 => {
                const BS_PATTERN: u16 = 3;
                let usage = match field(6) {
                    Some(BS_PATTERN) => 0,
                    _ => u32::from(field(8).unwrap_or(0)),
                };
                let bytes = drawn_bytes(record.get(10..).unwrap_or_default(), usage, None)?;
                objects.put(Object { bytes, brush: true })
            }
            // META_CREATEBRUSHINDIRECT, and META_CREATEPALETTE, META_CREATEPENINDIRECT,
            // META_CREATEFONTINDIRECT, META_CREATEREGION.
            0x02FC | 0x00F7 | 0x02FA | 0x02FB | 0x06FF => objects.put(Object {
                bytes: length * 2,
                brush: function == 0x02FC,
            }),
            // META_DELETEOBJECT.
            0x01F0 => {
                if let Some(place) = field(6) {
                    objects.remove(place);
                }
                0
            }
            // META_SELECTOBJECT.
            0x012D => {
                let object = objects.at(field(6));
                if object.brush {
                    brush = object.bytes;
                }
                object.bytes
            }
            // META_SELECTPALETTE, META_SELECTCLIPREGION.
            0x0234 | 0x012C => objects.at(field(6)).bytes,
            // META_FILLREGION, META_FRAMEREGION: a region and a brush.
            0x0228 | 0x0429 => objects.at(field(6)).bytes * REGION + objects.at(field(8)).bytes,
            // META_INVERTREGION, META_PAINTREGION: a region.
            0x012A | 0x012B => objects.at(field(6)).bytes * REGION + brush,
            // META_SAVEDC, META_RESTOREDC.
            0x001E | 0x0127 => objects.copied(),
            // META_TEXTOUT, META_EXTTEXTOUT.
            0x0521 | 0x0A32 => length * TEXT + brush,
            // META_BITBLT, META_STRETCHBLT: a 16-bit bitmap, unless the record is as long as
            // its parameters alone.
            0x0922 if words != 12 => bitmap16(record, 22, 32)? + brush,
            0x0B23 if words != 14 => bitmap16(record, 26, 36)? + brush,
            // META_DIBBITBLT, META_DIBSTRETCHBLT: a bitmap whose colours are not read.
            0x0940 if words != 12 => drawn_bytes(&record[22.min(size)..], 2, None)? + brush,
            0x0B41 if words != 14 => drawn_bytes(&record[26.min(size)..], 2, None)? + brush,
            // META_SETDIBTODEV, META_STRETCHDIB: the use of the colours stands before the
            // rectangles.
            0x0D33 => {
                let usage = u32::from(field(6).unwrap_or(0));
                drawn_bytes(&record[24.min(size)..], usage, None)?
            }
            0x0F43 => {
                let usage = u32::from(field(10).unwrap_or(0));
                drawn_bytes(&record[28.min(size)..], usage, None)? + brush
            }
            _ => length * OTHER + brush,
        };
        if !take(left, cost.saturating_add(RECORD)) {
            return Err(VectorError::Unreadable(
                "records that draw more bytes than there is work left for".to_owned(),
            ));
        }
        at = end;
    }
    Ok(())
}

/// The bytes the 16-bit bitmap at `at` of `record` is copied as, its pixels standing at
/// `pixels`.
fn bitmap16(record: &[u8], at: usize, pixels: usize) -> Result<u64, VectorError> {
    let field = |offset: usize| u16_at(record, at + offset).map(|v| i64::from(v.cast_signed()));
    let (Some(width), Some(height), Some(depth)) = (field(2), field(4), record.get(at + 9)) else {
        return Err(VectorError::Unreadable(
            "a bitmap without a header".to_owned(),
        ));
    };
    let row = ((width * i64::from(*depth) + 15) >> 4) << 1;
    let stated = (row * height).unsigned_abs();
    if stated > record.len().saturating_sub(pixels) as u64 {
        return Err(VectorError::Unreadable(
            "a bitmap with fewer pixels than it states".to_owned(),
        ));
    }
    Ok(stated * 2)
}
