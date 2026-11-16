//! A TrueType face cut down to the characters a deck uses, as PowerPoint 16.114 subsets the
//! faces it embeds under 「사용된 문자만 포함」.
//!
//! PowerPoint builds one character set for the whole document and gives it to every face it
//! subsets, adding a fixed set of ASCII characters and the characters of the face's family
//! name (measured on PowerPoint 16.114's Verdana subset, `testing/powerpoint-probes/embedded-fonts`).
//! The caller hands in that set;
//! [`REQUIRED_CHARACTERS`] is the ASCII part, taken here as every printable ASCII character,
//! which holds the 92 PowerPoint adds.
//!
//! Glyph IDs are kept, so the layout tables (`GSUB`, `GPOS`, `GDEF`, `kern`) and the metrics
//! stay valid as they are. The glyphs kept are `.notdef`, the glyphs the characters map to,
//! every glyph a substitution of `GSUB` can reach from those (any lookup, whatever feature
//! names it, so a ligature or a vertical form a run may take is kept) and the components of
//! the composite glyphs kept. Every other glyph keeps its metrics and loses its outline.

use std::collections::{BTreeMap, BTreeSet};

use ttf_parser::gsub::{SingleSubstitution, SubstitutionSubtable};
use ttf_parser::{Face, GlyphId, PlatformId};

use crate::sfnt::{self, HEAD, HEAD_INDEX_TO_LOC_FORMAT, Tag};

/// The characters every subset holds besides the deck's: the printable ASCII characters.
pub const REQUIRED_CHARACTERS: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";

/// The characters a subset of a Korean face holds besides: the date words PowerPoint adds to a
/// face of the Hangul character set (measured on PowerPoint 16.114's Gowun Dodum subset).
pub const KOREAN_CHARACTERS: &str = "년월일요화수목금토오전후";

/// The characters a subset of a Japanese face holds besides: the era, date, weekday and numeral
/// characters PowerPoint adds to a face of the Shift JIS character set (measured in PowerPoint
/// 16.114: a TrueType face of that character set holding these and other kanji gained exactly
/// these 24 beside the deck's characters and ASCII, `embedded-fonts` `japanese-used`).
pub const JAPANESE_CHARACTERS: &str = "昭和曜午後前上下日月火水木金土亍三四五六七八九十";

const GLYF: Tag = *b"glyf";
const LOCA: Tag = *b"loca";
const CMAP: Tag = *b"cmap";
const MAXP: Tag = *b"maxp";

/// The tables of `face` that its subset to `characters` replaces: `glyf`, `loca`, `cmap` and
/// `head`. `None` when the face's tables do not read.
pub(super) fn subset(
    face: &[u8],
    tables: &BTreeMap<Tag, &[u8]>,
    characters: &BTreeSet<char>,
) -> Option<BTreeMap<Tag, Vec<u8>>> {
    let parsed = Face::parse(face, 0).ok()?;
    let glyph_count = usize::from(u16::from_be_bytes(
        tables.get(&MAXP)?.get(4..6)?.try_into().ok()?,
    ));
    let head = tables.get(&HEAD)?;
    let long_loca = u16::from_be_bytes(
        head.get(HEAD_INDEX_TO_LOC_FORMAT..HEAD_INDEX_TO_LOC_FORMAT + 2)?
            .try_into()
            .ok()?,
    ) == 1;
    let offsets = loca(tables.get(&LOCA)?, glyph_count, long_loca)?;
    let glyf = tables.get(&GLYF)?;

    let mut unicode = BTreeMap::new();
    for &c in characters {
        if let Some(gid) = parsed.glyph_index(c) {
            unicode.insert(u32::from(c), gid.0);
        }
    }
    let symbol = symbol_codes(&parsed, characters);
    let mut kept: BTreeSet<u16> = BTreeSet::from([0]);
    kept.extend(unicode.values());
    kept.extend(symbol.values());
    loop {
        let before = kept.len();
        substitutions(&parsed, &mut kept);
        components(glyf, &offsets, &mut kept);
        if kept.len() == before {
            break;
        }
    }

    let mut glyf_out = Vec::new();
    let mut loca_out = Vec::with_capacity((glyph_count + 1) * 4);
    for gid in 0..glyph_count {
        loca_out.extend_from_slice(&(glyf_out.len() as u32).to_be_bytes());
        if kept.contains(&(gid as u16)) {
            let (start, end) = (offsets[gid] as usize, offsets[gid + 1] as usize);
            glyf_out.extend_from_slice(glyf.get(start..end)?);
            glyf_out.resize(glyf_out.len().div_ceil(4) * 4, 0);
        }
    }
    loca_out.extend_from_slice(&(glyf_out.len() as u32).to_be_bytes());
    let mut head_out = head.to_vec();
    head_out[HEAD_INDEX_TO_LOC_FORMAT..HEAD_INDEX_TO_LOC_FORMAT + 2]
        .copy_from_slice(&1u16.to_be_bytes());

    Some(BTreeMap::from([
        (GLYF, glyf_out),
        (LOCA, loca_out),
        (CMAP, cmap(&unicode, &symbol)?),
        (HEAD, head_out),
    ]))
}

/// The glyph offsets of `loca`, one more than the glyphs.
fn loca(data: &[u8], glyph_count: usize, long: bool) -> Option<Vec<u32>> {
    (0..=glyph_count)
        .map(|i| {
            if long {
                Some(u32::from_be_bytes(
                    data.get(i * 4..i * 4 + 4)?.try_into().ok()?,
                ))
            } else {
                Some(
                    u32::from(u16::from_be_bytes(
                        data.get(i * 2..i * 2 + 2)?.try_into().ok()?,
                    )) * 2,
                )
            }
        })
        .collect()
}

/// The codes of a symbol face's `(3, 0)` character map the characters reach: a character
/// below U+0100 is looked up at U+F000 plus its code too, as Windows maps a symbol face.
fn symbol_codes(face: &Face<'_>, characters: &BTreeSet<char>) -> BTreeMap<u32, u16> {
    let mut out = BTreeMap::new();
    let Some(cmap) = face.tables().cmap else {
        return out;
    };
    for table in cmap.subtables {
        if table.platform_id != PlatformId::Windows || table.encoding_id != 0 {
            continue;
        }
        for &c in characters {
            let code = u32::from(c);
            let codes = if code < 0x100 {
                vec![code, 0xF000 | code]
            } else {
                vec![code]
            };
            for code in codes {
                if let Some(gid) = table.glyph_index(code) {
                    out.insert(code, gid.0);
                }
            }
        }
    }
    out
}

/// Adds to `kept` every glyph a substitution of `GSUB` makes from glyphs in it.
fn substitutions(face: &Face<'_>, kept: &mut BTreeSet<u16>) {
    let Some(gsub) = face.tables().gsub else {
        return;
    };
    for lookup in gsub.lookups {
        for subtable in lookup.subtables.into_iter::<SubstitutionSubtable<'_>>() {
            let mut add = Vec::new();
            let covered = |gid: u16| subtable.coverage().get(GlyphId(gid));
            match subtable {
                SubstitutionSubtable::Single(single) => {
                    for &gid in kept.iter() {
                        let Some(index) = covered(gid) else { continue };
                        match single {
                            SingleSubstitution::Format1 { delta, .. } => {
                                add.push(gid.wrapping_add(delta as u16));
                            }
                            SingleSubstitution::Format2 { substitutes, .. } => {
                                add.extend(substitutes.get(index).map(|g| g.0))
                            }
                        }
                    }
                }
                SubstitutionSubtable::Multiple(multiple) => {
                    for &gid in kept.iter() {
                        let Some(index) = covered(gid) else { continue };
                        if let Some(sequence) = multiple.sequences.get(index) {
                            add.extend(sequence.substitutes.into_iter().map(|g| g.0));
                        }
                    }
                }
                SubstitutionSubtable::Alternate(alternate) => {
                    for &gid in kept.iter() {
                        let Some(index) = covered(gid) else { continue };
                        if let Some(set) = alternate.alternate_sets.get(index) {
                            add.extend(set.alternates.into_iter().map(|g| g.0));
                        }
                    }
                }
                SubstitutionSubtable::Ligature(ligature) => {
                    for &gid in kept.iter() {
                        let Some(index) = covered(gid) else { continue };
                        let Some(set) = ligature.ligature_sets.get(index) else {
                            continue;
                        };
                        for lig in set {
                            if lig.components.into_iter().all(|g| kept.contains(&g.0)) {
                                add.push(lig.glyph.0);
                            }
                        }
                    }
                }
                SubstitutionSubtable::ReverseChainSingle(reverse) => {
                    for &gid in kept.iter() {
                        let Some(index) = covered(gid) else { continue };
                        add.extend(reverse.substitutes.get(index).map(|g| g.0));
                    }
                }
                // A contextual lookup substitutes only through the lookups it names, each
                // of which this walk reads on its own.
                SubstitutionSubtable::Context(_) | SubstitutionSubtable::ChainContext(_) => {}
            }
            kept.extend(add);
        }
    }
}

/// Adds to `kept` the components of the composite glyphs in it.
fn components(glyf: &[u8], offsets: &[u32], kept: &mut BTreeSet<u16>) {
    const ARG_1_AND_2_ARE_WORDS: u16 = 0x0001;
    const WE_HAVE_A_SCALE: u16 = 0x0008;
    const MORE_COMPONENTS: u16 = 0x0020;
    const WE_HAVE_AN_X_AND_Y_SCALE: u16 = 0x0040;
    const WE_HAVE_A_TWO_BY_TWO: u16 = 0x0080;
    let mut add = Vec::new();
    for &gid in kept.iter() {
        let (Some(&start), Some(&end)) = (
            offsets.get(usize::from(gid)),
            offsets.get(usize::from(gid) + 1),
        ) else {
            continue;
        };
        let Some(glyph) = glyf.get(start as usize..end as usize) else {
            continue;
        };
        if glyph.len() < 10 || i16::from_be_bytes([glyph[0], glyph[1]]) >= 0 {
            continue;
        }
        let mut at = 10;
        while let Some(record) = glyph.get(at..at + 4) {
            let flags = u16::from_be_bytes([record[0], record[1]]);
            add.push(u16::from_be_bytes([record[2], record[3]]));
            at += 4 + if flags & ARG_1_AND_2_ARE_WORDS != 0 {
                4
            } else {
                2
            };
            at += if flags & WE_HAVE_A_SCALE != 0 {
                2
            } else if flags & WE_HAVE_AN_X_AND_Y_SCALE != 0 {
                4
            } else if flags & WE_HAVE_A_TWO_BY_TWO != 0 {
                8
            } else {
                0
            };
            if flags & MORE_COMPONENTS == 0 {
                break;
            }
        }
    }
    kept.extend(add);
}

/// A character map of `unicode` (format 4, and format 12 where a code lies past the Basic
/// Multilingual Plane) and of a symbol face's `symbol` codes (format 4 under `(3, 0)`).
fn cmap(unicode: &BTreeMap<u32, u16>, symbol: &BTreeMap<u32, u16>) -> Option<Vec<u8>> {
    let bmp: BTreeMap<u32, u16> = unicode
        .iter()
        .filter(|(c, _)| **c <= 0xFFFF)
        .map(|(c, g)| (*c, *g))
        .collect();
    let wide = unicode.keys().any(|c| *c > 0xFFFF);
    // (platform, encoding, subtable), in the order the directory sorts them.
    let mut subtables: Vec<(u16, u16, Vec<u8>)> = Vec::new();
    let format4 = format_4(&bmp)?;
    let format12 = wide.then(|| format_12(unicode));
    subtables.push((0, 3, format4.clone()));
    if let Some(f12) = &format12 {
        subtables.push((0, 4, f12.clone()));
    }
    if !symbol.is_empty() {
        subtables.push((3, 0, format_4(symbol)?));
    }
    subtables.push((3, 1, format4));
    if let Some(f12) = format12 {
        subtables.push((3, 10, f12));
    }
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&(subtables.len() as u16).to_be_bytes());
    let mut offset = 4 + 8 * subtables.len();
    for (platform, encoding, data) in &subtables {
        out.extend_from_slice(&platform.to_be_bytes());
        out.extend_from_slice(&encoding.to_be_bytes());
        out.extend_from_slice(&(offset as u32).to_be_bytes());
        offset += data.len();
    }
    for (_, _, data) in subtables {
        out.extend_from_slice(&data);
    }
    Some(out)
}

/// A format 4 subtable of `map` (codes up to U+FFFF): one segment for each run of codes whose
/// glyphs follow one another, then the closing segment. `None` past the format's size.
fn format_4(map: &BTreeMap<u32, u16>) -> Option<Vec<u8>> {
    let mut segments: Vec<(u16, u16, u16)> = Vec::new(); // start, end, first glyph
    for (&code, &gid) in map {
        let code = u16::try_from(code).ok()?;
        if code == 0xFFFF {
            continue;
        }
        match segments.last_mut() {
            Some((start, end, first))
                if end.checked_add(1) == Some(code) && first.wrapping_add(code - *start) == gid =>
            {
                *end = code;
            }
            _ => segments.push((code, code, gid)),
        }
    }
    // The closing segment maps U+FFFF to `.notdef` (an idDelta of 1).
    segments.push((0xFFFF, 0xFFFF, 0));
    // segCountX2 and the subtable's length are 16-bit fields.
    let length = u16::try_from(16 + 8 * segments.len()).ok()?;
    let (_, search_range, entry_selector, range_shift) = sfnt::search_fields(segments.len(), 2);
    let seg_count_x2 = u16::try_from(segments.len() * 2).ok()?;
    let mut out = Vec::with_capacity(usize::from(length));
    for v in [
        4,
        length,
        0,
        seg_count_x2,
        search_range,
        entry_selector,
        range_shift,
    ] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for (_, end, _) in &segments {
        out.extend_from_slice(&end.to_be_bytes());
    }
    out.extend_from_slice(&0u16.to_be_bytes()); // reservedPad
    for (start, _, _) in &segments {
        out.extend_from_slice(&start.to_be_bytes());
    }
    for (start, _, first) in &segments {
        out.extend_from_slice(&first.wrapping_sub(*start).to_be_bytes()); // idDelta
    }
    for _ in &segments {
        out.extend_from_slice(&0u16.to_be_bytes()); // idRangeOffset
    }
    Some(out)
}

/// A format 12 subtable of `map`: one group for each run of codes whose glyphs follow one
/// another.
fn format_12(map: &BTreeMap<u32, u16>) -> Vec<u8> {
    let mut groups: Vec<(u32, u32, u32)> = Vec::new();
    for (&code, &gid) in map {
        let gid = u32::from(gid);
        match groups.last_mut() {
            Some((start, end, first)) if *end + 1 == code && *first + (code - *start) == gid => {
                *end = code;
            }
            _ => groups.push((code, code, gid)),
        }
    }
    let mut out = Vec::with_capacity(16 + 12 * groups.len());
    out.extend_from_slice(&12u16.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&((16 + 12 * groups.len()) as u32).to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&(groups.len() as u32).to_be_bytes());
    for (start, end, first) in groups {
        for v in [start, end, first] {
            out.extend_from_slice(&v.to_be_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_format_4_map_past_its_sixteen_bit_size_is_refused() {
        // Every other code, so no two codes share a segment: 32 767 segments and the closing
        // one, whose count doubled passes 16 bits.
        let map: BTreeMap<u32, u16> = (0..32_767u32).map(|i| (i * 2, 1)).collect();
        assert_eq!(format_4(&map), None);
        // 8189 segments (8188 and the closing one) fit the 16-bit length; 8190 do not.
        let fits: BTreeMap<u32, u16> = (0..8188u32).map(|i| (i * 2, 1)).collect();
        assert!(format_4(&fits).is_some());
        let past: BTreeMap<u32, u16> = (0..8189u32).map(|i| (i * 2, 1)).collect();
        assert_eq!(format_4(&past), None);
        let small: BTreeMap<u32, u16> = [(0x41, 3), (0x42, 4), (0x44, 9)].into();
        let table = format_4(&small).unwrap();
        // Two segments for A-B and D, then the closing one.
        assert_eq!(u16::from_be_bytes([table[6], table[7]]), 6);
    }
}
