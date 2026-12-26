//! Fonts that ask for far more than their bytes are worth: refused as a document's font, and
//! read within bounds where the parser is given one all the same.

use crate::common;

use ttf_parser::{Face, GlyphId, OUTLINE_STEPS, OutlineBuilder};
use typecore_font::FontFace;
use typecore_font::bounds::within_bounds;
use typecore_font::embedded::{
    EmbeddedFaceError, embedded_face_bytes, embedded_face_bytes_counted,
};

type Table = (&'static [u8; 4], Vec<u8>);

/// The tables of the test face, those named left out.
fn tables(without: &[&[u8; 4]]) -> Vec<Table> {
    const KEPT: [&[u8; 4]; 7] = [
        b"OS/2", b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name",
    ];
    let font = common::font("TypecoreTest-Regular.ttf");
    let face = Face::parse(&font, 0).expect("the test face parses");
    KEPT.into_iter()
        .filter(|tag| !without.contains(tag))
        .filter_map(|tag| {
            let table = face.raw_face().table(ttf_parser::Tag::from_bytes(tag))?;
            Some((tag, table.to_vec()))
        })
        .collect()
}

/// An sfnt of `tables`, each named by its directory where it stands.
fn sfnt(version: u32, mut tables: Vec<Table>) -> Vec<u8> {
    tables.sort_by_key(|(tag, _)| *tag);
    let mut directory = version.to_be_bytes().to_vec();
    directory.extend((tables.len() as u16).to_be_bytes());
    directory.extend([0; 6]);
    let mut data = Vec::new();
    let start = 12 + 16 * tables.len();
    for (tag, table) in &tables {
        directory.extend(*tag);
        directory.extend([0; 4]);
        directory.extend(((start + data.len()) as u32).to_be_bytes());
        directory.extend((table.len() as u32).to_be_bytes());
        data.extend(table);
        data.resize(data.len().div_ceil(4) * 4, 0);
    }
    directory.extend(data);
    directory
}

fn glyph_count(tables: &[Table]) -> usize {
    let maxp = &tables
        .iter()
        .find(|(tag, _)| *tag == b"maxp")
        .expect("maxp")
        .1;
    usize::from(u16::from_be_bytes([maxp[4], maxp[5]]))
}

/// A font whose glyphs are `glyphs`, the rest of the test face's drawing nothing.
fn font_of(glyphs: &[Vec<u8>]) -> Vec<u8> {
    sfnt(0x0001_0000, glyph_tables(glyphs))
}

/// [`font_of`], every glyph of `glyphs` counted by the face.
fn counted(glyphs: &[Vec<u8>]) -> Vec<u8> {
    let mut tables = glyph_tables(glyphs);
    let count = u16::try_from(glyphs.len()).expect("an ID of 16 bits");
    let (_, maxp) = tables
        .iter_mut()
        .find(|(tag, _)| *tag == b"maxp")
        .expect("maxp");
    maxp[4..6].copy_from_slice(&count.to_be_bytes());
    sfnt(0x0001_0000, tables)
}

/// The tables of [`font_of`]. `loca` holds the offsets of as many glyphs as `glyphs` are, however
/// few `maxp` counts.
fn glyph_tables(glyphs: &[Vec<u8>]) -> Vec<Table> {
    let mut tables = tables(&[]);
    let count = glyph_count(&tables).max(glyphs.len());
    let (mut glyf, mut loca) = (Vec::new(), Vec::new());
    for id in 0..=count {
        loca.extend((glyf.len() as u32).to_be_bytes());
        glyf.extend(glyphs.get(id).into_iter().flatten());
    }
    head(&mut tables)[50..52].copy_from_slice(&1u16.to_be_bytes());
    tables.extend([(b"glyf", glyf), (b"loca", loca)]);
    tables
}

fn head(tables: &mut [Table]) -> &mut Vec<u8> {
    let (_, head) = tables
        .iter_mut()
        .find(|(tag, _)| *tag == b"head")
        .expect("head");
    head
}

/// A collection of the fonts of `tables` whose faces are `faces`, each the tables it takes with
/// the length it states of each.
fn collection(tables: &[Table], faces: &[&[(usize, usize)]]) -> Vec<u8> {
    let directories: usize = faces.iter().map(|face| 12 + 16 * face.len()).sum();
    let mut at = 12 + 4 * faces.len();
    let mut data = Vec::new();
    let starts: Vec<usize> = tables
        .iter()
        .map(|(_, table)| {
            let start = at + directories + data.len();
            data.extend(table);
            data.resize(data.len().div_ceil(4) * 4, 0);
            start
        })
        .collect();
    let mut out = b"ttcf\0\x01\0\0".to_vec();
    out.extend((faces.len() as u32).to_be_bytes());
    let mut written = Vec::new();
    for face in faces {
        out.extend((at as u32).to_be_bytes());
        at += 12 + 16 * face.len();
        written.extend(0x0001_0000u32.to_be_bytes());
        written.extend((face.len() as u16).to_be_bytes());
        written.extend([0; 6]);
        let mut records = face.to_vec();
        records.sort_by_key(|(table, _)| tables[*table].0);
        for (table, length) in records {
            written.extend(tables[table].0);
            written.extend([0; 4]);
            written.extend((starts[table] as u32).to_be_bytes());
            written.extend((length as u32).to_be_bytes());
        }
    }
    out.extend(written);
    out.extend(data);
    out
}

/// A triangle.
fn triangle() -> Vec<u8> {
    let mut glyph = Vec::new();
    for value in [1i16, 0, 0, 100, 100, 2, 0] {
        glyph.extend(value.to_be_bytes());
    }
    // Three points on the curve, their coordinates words.
    glyph.extend([1, 1, 1]);
    for value in [0i16, 100, -50, 0, 0, 100] {
        glyph.extend(value.to_be_bytes());
    }
    glyph
}

/// A glyph made of `parts`, each placed where it is.
fn composite(parts: &[u16]) -> Vec<u8> {
    let mut glyph = Vec::new();
    for value in [-1i16, 0, 0, 100, 100] {
        glyph.extend(value.to_be_bytes());
    }
    for (n, part) in parts.iter().enumerate() {
        // Offsets rather than points, and whether another component follows.
        let flags = 0x0002 | if n + 1 < parts.len() { 0x0020 } else { 0u16 };
        glyph.extend(flags.to_be_bytes());
        glyph.extend(part.to_be_bytes());
        glyph.extend([0, 0]);
    }
    glyph
}

/// How often an outline is added to.
#[derive(Default)]
struct Calls(u32);

impl OutlineBuilder for Calls {
    fn move_to(&mut self, _: f32, _: f32) {
        self.0 += 1;
    }
    fn line_to(&mut self, _: f32, _: f32) {
        self.0 += 1;
    }
    fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {
        self.0 += 1;
    }
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {
        self.0 += 1;
    }
    fn close(&mut self) {
        self.0 += 1;
    }
}

/// How often outlining glyph `id` of `font` adds to its outline, and whether it is whole.
fn outlined(font: &[u8], id: u16) -> (u32, bool) {
    let face = Face::parse(font, 0).expect("the font parses");
    let mut calls = Calls::default();
    let whole = face.outline_glyph(GlyphId(id), &mut calls).is_some();
    (calls.0, whole)
}

fn assert_refused(font: &[u8]) {
    assert!(
        FontFace::from_bytes(font.to_vec(), 0).is_ok(),
        "the font parses"
    );
    assert!(!within_bounds(font));
    assert_eq!(
        embedded_face_bytes(font, "ppt/fonts/font1.fntdata"),
        Err(EmbeddedFaceError::Malformed)
    );
}

#[test]
fn a_glyph_made_of_others_is_read() {
    let font = counted(&[triangle(), composite(&[0, 0]), composite(&[1, 0, 1])]);
    assert!(within_bounds(&font));
    let (one, whole) = outlined(&font, 0);
    assert!(whole && one > 0);
    assert_eq!(outlined(&font, 2), (5 * one, true));
}

/// Each glyph is made of the one before it, twice: the last draws the first 2^20 times.
#[test]
fn glyphs_that_double_one_another_are_refused() {
    let mut glyphs = vec![triangle()];
    glyphs.extend((0..20).map(|before| composite(&[before, before])));
    assert_refused(&font_of(&glyphs));
    let font = counted(&glyphs);
    assert_refused(&font);
    let (calls, whole) = outlined(&font, 20);
    assert!(!whole);
    assert!(calls > 0 && calls <= 2 * OUTLINE_STEPS, "{calls} calls");
}

/// A glyph the face counts is made of ones past its count, which some readers follow.
#[test]
fn glyphs_past_the_count_of_the_face_are_gone_through() {
    let count = glyph_count(&tables(&[]));
    let past = |doublings: usize| {
        let mut glyphs = vec![Vec::new(); count];
        glyphs.push(triangle());
        glyphs.extend((count..count + doublings).map(|id| composite(&[id as u16, id as u16])));
        glyphs[0] = composite(&[(count + doublings) as u16]);
        font_of(&glyphs)
    };
    assert!(within_bounds(&past(3)));
    assert_refused(&past(20));
}

/// Two faces of a collection that take the same tables are gone through once; a face that takes
/// another stretch of `loca`, or reads it as other offsets, is not the same.
#[test]
fn a_face_is_taken_for_another_only_where_it_reads_the_same() {
    let mut glyphs = vec![triangle()];
    glyphs.extend((0..20).map(|before| composite(&[before, before])));
    let mut tables = glyph_tables(&glyphs);
    let mut short = head(&mut tables).clone();
    short[50..52].copy_from_slice(&0u16.to_be_bytes());
    tables.push((b"head", short));
    let index = |name: &[u8; 4]| {
        let place = tables.iter().position(|(tag, _)| *tag == name);
        place.expect("the table")
    };
    let (long, loca, short) = (index(b"head"), index(b"loca"), tables.len() - 1);
    let whole = |head: usize| -> Vec<(usize, usize)> {
        (0..tables.len())
            .filter(|table| tables[*table].0 != b"head" || *table == head)
            .map(|table| (table, tables[table].1.len()))
            .collect()
    };
    // The first glyph alone: its two offsets.
    let mut first = whole(long);
    first
        .iter_mut()
        .filter(|(table, _)| *table == loca)
        .for_each(|(_, length)| *length = 8);

    let work = |faces: &[&[(usize, usize)]]| {
        let mut work = 0;
        let font = collection(&tables, faces);
        let read = embedded_face_bytes_counted(&font, "ppt/fonts/font1.fntdata", &mut work);
        (read.is_ok(), work - font.len() as u64)
    };
    let (read, one) = work(&[&first]);
    assert!(read);
    // The second face adds its directory.
    assert_eq!(work(&[&first, &first]), (true, one + first.len() as u64));
    // The first glyph alone, then all of them.
    assert_refused(&collection(&tables, &[&first, &whole(long)]));
    // Read as offsets of two bytes the same `loca` names nothing that is a glyph made of others.
    assert!(work(&[&whole(short)]).0);
    assert_refused(&collection(&tables, &[&whole(short), &whole(long)]));
}

/// Deeper than one reader follows and not as deep as another, so none may be asked.
#[test]
fn a_glyph_made_of_itself_is_refused() {
    assert_refused(&font_of(&[triangle(), composite(&[2, 2]), composite(&[1])]));
    assert_refused(&font_of(&[composite(&[0])]));
}

/// A CFF index of `items`.
fn index(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = (items.len() as u16).to_be_bytes().to_vec();
    if items.is_empty() {
        return out;
    }
    out.push(4);
    let mut offset = 1u32;
    out.extend(offset.to_be_bytes());
    for item in items {
        offset += item.len() as u32;
        out.extend(offset.to_be_bytes());
    }
    out.extend(items.concat());
    out
}

/// A font with CFF outlines: glyph `id` draws `charstring`, the rest nothing, and `subroutines`
/// are the global ones. The table holds glyph `id` also where it is past the count of `maxp`.
fn cff_font(id: usize, charstring: Vec<u8>, subroutines: &[Vec<u8>]) -> Vec<u8> {
    const END: u8 = 14;
    let mut tables = tables(&[]);
    let mut charstrings = vec![vec![END]; glyph_count(&tables).max(id + 1)];
    charstrings[id] = charstring;
    let head = [vec![1, 0, 4, 4], index(&[b"Test".to_vec()])].concat();
    let rest = [index(&[]), index(subroutines)].concat();
    // `CharStrings` names where the glyphs stand in five bytes and the operator.
    let top = |at: usize| {
        let number = [vec![29], (at as u32).to_be_bytes().to_vec()].concat();
        index(&[[number, vec![17]].concat()])
    };
    let at = head.len() + top(0).len() + rest.len();
    let cff = [head, top(at), rest, index(&charstrings)].concat();
    tables.push((b"CFF ", cff));
    sfnt(u32::from_be_bytes(*b"OTTO"), tables)
}

/// Subroutines each of which calls the one before it `times` times, the first drawing a line,
/// and a glyph `id` that calls the last.
fn nested(id: usize, depth: u8, times: usize) -> Vec<u8> {
    const ZERO: u8 = 139;
    // A subroutine is called by its number less 107.
    let call = |number: u8| [ZERO + number - 107, 29];
    let mut subroutines = vec![vec![ZERO + 1, ZERO + 1, 5, 11]];
    for number in 1..depth {
        let mut calls = call(number - 1).repeat(times);
        calls.push(11);
        subroutines.push(calls);
    }
    let mut glyph = vec![ZERO, ZERO, 21];
    glyph.extend(call(depth - 1));
    glyph.push(14);
    cff_font(id, glyph, &subroutines)
}

#[test]
fn a_glyph_that_calls_subroutines_is_read() {
    let font = nested(0, 3, 4);
    assert!(within_bounds(&font));
    // A start, sixteen lines and the end.
    assert_eq!(outlined(&font, 0), (18, true));
}

#[test]
fn subroutines_that_call_one_another_again_and_again_are_refused() {
    let font = nested(0, 9, 6);
    assert_refused(&font);
    let (calls, whole) = outlined(&font, 0);
    assert!(!whole);
    assert!(calls <= OUTLINE_STEPS, "{calls} calls");
}

#[test]
fn charstrings_past_the_count_of_the_face_are_gone_through() {
    let count = glyph_count(&tables(&[]));
    assert!(within_bounds(&nested(count, 3, 4)));
    assert_refused(&nested(count, 9, 6));
}

/// A `GSUB` whose lookups are `lookups` times the same one, which names one subtable
/// `subtables` times.
fn layout(lookups: u16, subtables: u16) -> Vec<u8> {
    let lookup = 2 + 2 * lookups;
    let mut table = vec![0, 1, 0, 0, 0, 0, 0, 0, 0, 10];
    table.extend(lookups.to_be_bytes());
    table.extend(lookup.to_be_bytes().repeat(usize::from(lookups)));
    for value in [1, 0, subtables] {
        table.extend(value.to_be_bytes());
    }
    table.extend([0, 0].repeat(usize::from(subtables)));
    table
}

#[test]
fn lookups_that_name_one_subtable_again_and_again_are_refused() {
    let with = |gsub| {
        let mut tables = tables(&[]);
        tables.push((b"GSUB", gsub));
        sfnt(0x0001_0000, tables)
    };
    assert!(within_bounds(&with(layout(100, 10))));
    assert_refused(&with(layout(1000, 1000)));
}

/// A directory that names the whole file under each of its tags.
#[test]
fn tables_that_are_the_file_over_and_over_are_refused() {
    let mut font = common::font("TypecoreTest-Regular.ttf");
    assert!(within_bounds(&font));
    let count = usize::from(u16::from_be_bytes([font[4], font[5]]));
    let mut added = Vec::new();
    for n in 0..8 {
        added.extend([b'z', b'z', b'z', b'0' + n]);
        added.extend([0; 8]);
        added.extend((font.len() as u32).to_be_bytes());
    }
    // The tables stand past the records added, so each moves by their length.
    for record in 0..count {
        let at = 12 + 16 * record + 8;
        let offset = u32::from_be_bytes([font[at], font[at + 1], font[at + 2], font[at + 3]]);
        font[at..at + 4].copy_from_slice(&(offset + added.len() as u32).to_be_bytes());
    }
    let end = 12 + 16 * count;
    font.splice(end..end, added);
    font[4..6].copy_from_slice(&(count as u16 + 8).to_be_bytes());
    assert_refused(&font);
}

/// A `name` table of `count` family names of `length` characters that share their text.
fn names(count: u16, length: u16) -> Vec<u8> {
    let mut table = Vec::new();
    for value in [0, count, 6 + 12 * count] {
        table.extend(value.to_be_bytes());
    }
    for n in 0..count {
        for value in [3, 1, 0x0409, 1, 2 * length, 2 * n] {
            table.extend(value.to_be_bytes());
        }
    }
    let text = (0..count + length).flat_map(|n| (0x4E00 + n).to_be_bytes());
    table.extend(text);
    table
}

#[test]
fn a_face_answers_to_no_more_names_than_a_font_has() {
    let with = |table| {
        let mut tables = tables(&[b"name"]);
        tables.push((b"name", table));
        FontFace::from_bytes(sfnt(0x0001_0000, tables), 0).expect("the font parses")
    };
    let few = with(names(3, 5));
    assert_eq!(few.registered_names().len(), 3);
    assert_eq!(few.bare_family_names().len(), 3);
    let many = with(names(5000, 5));
    assert_eq!(many.registered_names().len(), 256);
    assert_eq!(many.bare_family_names().len(), 256);
    // Names of a kilobyte are none that a document can ask for.
    assert_eq!(with(names(5000, 500)).registered_names(), [""; 0]);
}
