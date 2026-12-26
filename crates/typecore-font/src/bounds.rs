//! Whether a font that came with a document can be read for what its bytes are worth.
//!
//! A font names its parts by offsets, and one part may be named again and again: a composite
//! glyph is made of glyphs that may be composite, a CFF subroutine calls others, a layout
//! table lists its lookups by number, a directory names one stretch of the file under every
//! tag. Read as written, a few hundred bytes can ask for hours. Text is shaped, measured and
//! drawn by several readers, the SVG text by one of its own, so a document's font is held to
//! its size once, before any of them has it. A font of the machine or of the app is not asked.
//!
//! The readers differ in how many glyphs they take a font to have: some go by `maxp`, some by
//! the table that holds the outlines, and a component or a `cmap` can name a glyph past the
//! count of the first. Every glyph the outline tables can be asked for is gone through.

use std::collections::BTreeSet;

use ttf_parser::head::IndexToLocationFormat;
use ttf_parser::{CFFError, Face, GlyphId, OUTLINE_STEPS, OutlineBuilder, Tag};

use crate::sfnt::TABLES_TOGETHER;

/// The most subtables the lookups of a layout table name. Of 712 font files of a Mac with
/// Office the most is 2,488.
const LAYOUT_SUBTABLES: usize = 1 << 14;
/// The steps the glyphs of a file are gone through in: at the least, for each byte, and at
/// the most.
const STEPS: usize = 1 << 20;
const STEPS_PER_BYTE: usize = 64;
const MOST_STEPS: usize = 1 << 28;

const GLYF: Tag = Tag::from_bytes(b"glyf");
const LOCA: Tag = Tag::from_bytes(b"loca");
const CFF: Tag = Tag::from_bytes(b"CFF ");
const CFF2: Tag = Tag::from_bytes(b"CFF2");
const LAYOUT: [Tag; 2] = [Tag::from_bytes(b"GSUB"), Tag::from_bytes(b"GPOS")];

/// The glyphs an ID of 16 bits can name.
const GLYPH_IDS: usize = 1 << 16;

/// Everything a check of a table reads, by where it stands in the file: another face of a
/// collection that has all of it alike is not asked again, and one that differs in any of it is.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Asked {
    /// A layout table.
    Layout(Tag, Stretch),
    /// `glyf`, `loca` and whether its offsets are long.
    Glyphs(Stretch, Stretch, bool),
    Cff(Stretch),
    /// The table and the coordinates its outlines are taken at.
    Cff2(Stretch, Vec<i16>),
}

/// Where a table starts in its file and how long it is.
type Stretch = (usize, usize);

/// Whether every face of the font file `data` stays within the bounds above. What several
/// faces of a collection share is asked once. A face that does not parse is left to the
/// caller, which reads none of it.
#[must_use]
pub fn within_bounds(data: &[u8]) -> bool {
    within_bounds_counted(data, &mut 0)
}

/// As [`within_bounds`], `work` growing by the steps the answer took.
pub(crate) fn within_bounds_counted(data: &[u8], work: &mut u64) -> bool {
    let faces = ttf_parser::fonts_in_collection(data).unwrap_or(1);
    let budget = STEPS.saturating_add(data.len().saturating_mul(STEPS_PER_BYTE));
    let given = u32::try_from(budget.min(MOST_STEPS)).unwrap_or(u32::MAX);
    let mut steps = given;
    let mut asked = BTreeSet::new();
    let within = (0..faces).all(|index| {
        Face::parse(data, index)
            .ok()
            .is_none_or(|face| face_within_bounds(data, &face, &mut steps, &mut asked))
    });
    *work += u64::from(given - steps);
    within
}

/// Takes `by` from `steps`; `false`, with nothing left, where there are fewer.
fn take(steps: &mut u32, by: usize) -> bool {
    let left = u32::try_from(by).ok().and_then(|by| steps.checked_sub(by));
    *steps = left.unwrap_or(0);
    left.is_some()
}

fn face_within_bounds(
    data: &[u8],
    face: &Face<'_>,
    steps: &mut u32,
    asked: &mut BTreeSet<Asked>,
) -> bool {
    let raw = face.raw_face();
    // The directory is read for each face, however many of a collection's name the same one.
    if !take(steps, usize::from(raw.table_records.len())) {
        return false;
    }
    let together = raw.table_records.into_iter().fold(0usize, |sum, table| {
        sum.saturating_add(table.length as usize)
    });
    if together > data.len().saturating_mul(TABLES_TOGETHER) {
        return false;
    }
    let stretch = |table: &[u8]| {
        let at = (table.as_ptr() as usize).wrapping_sub(data.as_ptr() as usize);
        (at, table.len())
    };
    let layout = LAYOUT.iter().all(|tag| {
        raw.table(*tag).is_none_or(|table| {
            !asked.insert(Asked::Layout(*tag, stretch(table)))
                || layout_subtables(table, steps).is_some_and(|n| n <= LAYOUT_SUBTABLES)
        })
    });
    if !layout {
        return false;
    }
    // Every kind of outline the face holds is asked: the readers differ in which they take.
    let tables = face.tables();
    if let (Some(glyf), Some(loca)) = (raw.table(GLYF), raw.table(LOCA)) {
        let long = tables.head.index_to_location_format == IndexToLocationFormat::Long;
        let key = Asked::Glyphs(stretch(glyf), stretch(loca), long);
        if asked.insert(key) && !(Glyphs { glyf, loca, long }).within(steps) {
            return false;
        }
    }
    if let Some(table) = raw.table(CFF)
        && asked.insert(Asked::Cff(stretch(table)))
    {
        let within = tables.cff.is_some_and(|cff| {
            every_charstring(u32::from(cff.number_of_glyphs()), steps, |id, steps| {
                cff.outline_within(id, &mut Nowhere, steps)
            })
        });
        if !within {
            return false;
        }
    }
    let coordinates = face.variation_coordinates();
    let places = || coordinates.iter().map(|place| place.get()).collect();
    if let Some(table) = raw.table(CFF2)
        && asked.insert(Asked::Cff2(stretch(table), places()))
    {
        let within = tables.cff2.is_some_and(|cff2| {
            every_charstring(cff2.number_of_glyphs(), steps, |id, steps| {
                cff2.outline_within(coordinates, id, &mut Nowhere, steps)
            })
        });
        if !within {
            return false;
        }
    }
    true
}

/// Whether `outline` reads the charstring of each of the `glyphs` glyphs a table holds, as far as
/// an ID can name them, to its end, each within the steps of one glyph and all of them within
/// `steps`. A glyph this reader gives up on is one another reader may go on with, so a font that
/// has one is refused; a glyph that draws nothing is not.
fn every_charstring<T>(
    glyphs: u32,
    steps: &mut u32,
    outline: impl Fn(GlyphId, &mut u32) -> Result<T, CFFError>,
) -> bool {
    (0..glyphs)
        .map_while(|id| u16::try_from(id).ok())
        .all(|id| {
            let given = OUTLINE_STEPS.min(*steps);
            let mut left = given;
            let read = outline(GlyphId(id), &mut left);
            // One for the glyph itself.
            *steps = steps.saturating_sub(given - left + 1);
            *steps > 0 && matches!(read, Ok(_) | Err(CFFError::ZeroBBox | CFFError::NoGlyph))
        })
}

/// The glyphs of a `glyf` table.
struct Glyphs<'a> {
    glyf: &'a [u8],
    loca: &'a [u8],
    /// Whether `loca` holds offsets of 32 bits.
    long: bool,
}

/// What is known of the points a glyph draws, with those of the glyphs it is made of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Drawn {
    Unknown,
    /// The glyph is being gone through: met again, it is made of itself.
    Open,
    Points(u32),
}

impl Glyphs<'_> {
    /// Whether no glyph is made of itself or draws more than the steps of one outline, asked
    /// of each glyph once however many are made of it.
    fn within(&self, steps: &mut u32) -> bool {
        let count = self.addressed();
        let mut drawn = vec![Drawn::Unknown; count];
        // The composite glyphs being gone through, each with where its next component stands
        // and what it draws so far.
        let mut open: Vec<(u16, Option<usize>, u32)> = Vec::new();
        for id in (0..count).map_while(|id| u16::try_from(id).ok()) {
            if drawn[usize::from(id)] != Drawn::Unknown {
                continue;
            }
            open.push((id, self.components(id), self.own_points(id)));
            drawn[usize::from(id)] = Drawn::Open;
            while let Some((glyph, next, points)) = open.last_mut() {
                let Some(left) = steps.checked_sub(1) else {
                    return false;
                };
                *steps = left;
                let Some((part, after)) = next.and_then(|at| self.component(at)) else {
                    if *points > OUTLINE_STEPS {
                        return false;
                    }
                    drawn[usize::from(*glyph)] = Drawn::Points(*points);
                    open.pop();
                    continue;
                };
                match drawn.get(usize::from(part)).copied() {
                    Some(Drawn::Open) => return false,
                    Some(Drawn::Unknown) => {
                        // Gone through first; this component is read again after it.
                        drawn[usize::from(part)] = Drawn::Open;
                        let frame = (part, self.components(part), self.own_points(part));
                        open.push(frame);
                    }
                    Some(Drawn::Points(more)) => {
                        *points = points.saturating_add(more).saturating_add(1);
                        *next = after;
                    }
                    // A glyph `loca` has no offsets of draws nothing.
                    None => *next = after,
                }
            }
        }
        true
    }

    /// How many glyphs `loca` holds the two offsets of, as far as an ID can name them.
    fn addressed(&self) -> usize {
        let offset = if self.long { 4 } else { 2 };
        (self.loca.len() / offset).saturating_sub(1).min(GLYPH_IDS)
    }

    /// The bytes `glyf` holds from the start of glyph `id`, where it has any.
    fn glyph(&self, id: u16) -> Option<(usize, &[u8])> {
        let offset = |n: usize| {
            if self.long {
                let b = self.loca.get(4 * n..4 * n + 4)?;
                Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
            } else {
                read_u16(self.loca, 2 * n).map(|half| usize::from(half) * 2)
            }
        };
        let start = offset(usize::from(id))?;
        let end = offset(usize::from(id) + 1)?;
        if end <= start {
            return None;
        }
        Some((start, self.glyf.get(start..)?))
    }

    /// Where the first component of glyph `id` stands; `None` for one that has none.
    fn components(&self, id: u16) -> Option<usize> {
        let (start, glyph) = self.glyph(id)?;
        (*glyph.first()? & 0x80 != 0).then_some(start + 10)
    }

    /// The points glyph `id` states of its own.
    fn own_points(&self, id: u16) -> u32 {
        self.glyph(id)
            .filter(|(_, glyph)| glyph.first().is_some_and(|sign| sign & 0x80 == 0))
            .and_then(|(_, glyph)| {
                let contours = usize::from(read_u16(glyph, 0)?);
                read_u16(glyph, 10 + 2 * contours.checked_sub(1)?)
            })
            .map_or(1, |last| u32::from(last) + 1)
    }

    /// The glyph the component at `at` names, and where the one after it stands.
    fn component(&self, at: usize) -> Option<(u16, Option<usize>)> {
        const WORDS: u16 = 0x0001;
        const SCALE: u16 = 0x0008;
        const MORE: u16 = 0x0020;
        const TWO_SCALES: u16 = 0x0040;
        const MATRIX: u16 = 0x0080;
        let flags = read_u16(self.glyf, at)?;
        let part = read_u16(self.glyf, at + 2)?;
        let placed = if flags & WORDS != 0 { 4 } else { 2 };
        let turned = if flags & SCALE != 0 {
            2
        } else if flags & TWO_SCALES != 0 {
            4
        } else if flags & MATRIX != 0 {
            8
        } else {
            0
        };
        Some((
            part,
            (flags & MORE != 0).then_some(at + 4 + placed + turned),
        ))
    }
}

/// How many subtables the lookups of a `GSUB` or `GPOS` table name together, a step taken for
/// each lookup; `None` where the steps do not reach.
fn layout_subtables(table: &[u8], steps: &mut u32) -> Option<usize> {
    let at = |offset: usize| read_u16(table, offset).map(usize::from);
    let Some(list) = at(8).filter(|list| *list > 0) else {
        return Some(0);
    };
    let lookups = at(list).unwrap_or(0);
    take(steps, lookups).then(|| {
        (0..lookups)
            .filter_map(|n| at(list + at(list + 2 + 2 * n)? + 4))
            .sum()
    })
}

fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    let b = bytes.get(at..at + 2)?;
    Some(u16::from_be_bytes([b[0], b[1]]))
}

/// An outline that is not kept.
struct Nowhere;

impl OutlineBuilder for Nowhere {
    fn move_to(&mut self, _: f32, _: f32) {}
    fn line_to(&mut self, _: f32, _: f32) {}
    fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {}
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {}
    fn close(&mut self) {}
}
