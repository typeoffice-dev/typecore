//! The faces a document's text layer draws with: one embedded subset per
//! face, however many pages and runs read it.
//!
//! A face is the one a run's outlines were drawn from, never a
//! re-resolution through a family name, so the glyph ids a run carries
//! address the embedded program. Two runs share a face when they share
//! the shaped bytes and the index into them, which is what
//! [`FaceKey`] holds.
//!
//! Every face goes out as a CID font with an identity CID-to-glyph
//! mapping, because [`subsetter`] drops the face's `cmap` and rewrites a
//! SID-keyed CFF as CID-keyed: the remapped glyph id is the CID.
//! TrueType outlines become `FontFile2` under `CIDFontType2`, CFF
//! outlines the subset's `CFF ` table in `FontFile3` under
//! `CIDFontType0`. A face `subsetter` refuses is embedded not at all and
//! its runs keep their outlines alone, and so is a face whose `OS/2`
//! `fsType` does not permit embedding it: restricted-license embedding, or
//! bitmap embedding only ([`embedding_permitted`]). Such a face is often
//! one installed on the machine, which a deck neither carries nor pins.
//!
//! A face carrying variation axes is embedded at its default instance,
//! because `subsetter` is built without `variable-fonts`. What that
//! changes is the shape of glyphs nobody sees; where they sit does not
//! move, because a pen step is written from the width the file states
//! and the difference from the shaped advance is corrected by the `TJ`
//! adjustment beside it.
//!
//! The document's text is invisible (`3 Tr`), so nothing here can change
//! a pixel. What it decides is what a reader extracts, and the rule there
//! is that no path yields wrong text: a glyph id that draws different
//! source text in two places keeps the first mapping in `ToUnicode` and
//! every later cluster states its own text in `ActualText`, and glyph 0,
//! which stands for whatever character the face lacked, is mapped to
//! nothing and always states its source.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;

use pdf_writer::types::{CidFontType, FontFlags, SystemInfo};
use pdf_writer::{Filter, Finish, Name, Rect, Ref, Str};
use slideglance_font::FontFace;
use subsetter::GlyphRemapper;
use ttf_parser::{Face, GlyphId, Permissions, RawFace, Tag};

use crate::writer::{Writer, deflate};

/// What makes two faces one face: the shaped bytes and the index into
/// them. The `Arc` the address belongs to is held for the document's
/// lifetime by [`Fonts`], so no freed buffer's address comes back as
/// another face's.
type FaceKey = (usize, u32);

/// A face in the document, by the order its first run appeared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct FaceId(usize);

/// The glyphs of one face the document drew, and what they drew.
struct Collected {
    data: Arc<Vec<u8>>,
    index: u32,
    /// Every glyph id the document showed, `.notdef` included when it
    /// was shown.
    glyphs: BTreeSet<u16>,
    /// The source text a glyph id first drew, which is the mapping
    /// `ToUnicode` keeps. Glyph 0 is never entered: it draws whatever
    /// character the face lacked, so no one mapping is right for it.
    to_unicode: BTreeMap<u16, String>,
}

/// Every face the document's runs named, in first-use order.
pub(crate) struct Fonts {
    faces: Vec<Collected>,
    index: BTreeMap<FaceKey, usize>,
}

impl Fonts {
    pub(crate) fn new() -> Self {
        Self {
            faces: Vec::new(),
            index: BTreeMap::new(),
        }
    }

    /// The id of `face` in this document, entering it the first time it
    /// is named.
    pub(crate) fn intern(&mut self, face: &Arc<FontFace>) -> FaceId {
        let data = face.shared_data();
        let key: FaceKey = (Arc::as_ptr(&data).cast::<u8>() as usize, face.face_index());
        if let Some(position) = self.index.get(&key) {
            return FaceId(*position);
        }
        let position = self.faces.len();
        self.faces.push(Collected {
            index: face.face_index(),
            data,
            glyphs: BTreeSet::new(),
            to_unicode: BTreeMap::new(),
        });
        self.index.insert(key, position);
        FaceId(position)
    }

    /// Record one shown glyph and the source text it draws, and answer
    /// whether its cluster has to state that text in `ActualText`.
    ///
    /// It has to when the glyph is `.notdef`, which stands for a
    /// different character every time it is drawn, and when the glyph id
    /// already draws other text elsewhere in the document: the first
    /// mapping stays in `ToUnicode` and the later cluster carries its
    /// own.
    pub(crate) fn use_glyph(&mut self, face: FaceId, glyph: u16, source: &str) -> bool {
        let Some(entry) = self.faces.get_mut(face.0) else {
            return false;
        };
        entry.glyphs.insert(glyph);
        if glyph == 0 {
            return true;
        }
        match entry.to_unicode.get(&glyph) {
            None => {
                entry.to_unicode.insert(glyph, source.to_string());
                false
            }
            Some(first) => first != source,
        }
    }

    /// Subset and write every face, and answer what a page's text needs
    /// to name them: nothing for a face `subsetter` refused or whose
    /// bytes `ttf-parser` could not read, whose runs then keep their
    /// outlines alone.
    pub(crate) fn embed(&self, writer: &mut Writer) -> Embedded {
        let faces = self
            .faces
            .iter()
            .enumerate()
            .map(|(position, face)| embed_face(writer, position, face))
            .collect();
        Embedded { faces }
    }
}

/// One face as the document's content streams address it.
pub(crate) struct EmbeddedFace {
    /// The `Identity-H` dictionary every run names.
    pub(crate) font: Ref,
    /// Old glyph id to the CID the subset gave it.
    cids: BTreeMap<u16, u16>,
    /// Old glyph id to the width `W` states, in 1/1000 of the em, as the
    /// file carries it. A pen that steps by this steps by what the
    /// reader steps by.
    widths: BTreeMap<u16, f32>,
}

impl EmbeddedFace {
    /// The CID of an old glyph id, when the subset carries it.
    pub(crate) fn cid(&self, glyph: u16) -> Option<u16> {
        self.cids.get(&glyph).copied()
    }

    /// How far the pen steps after a glyph, in px at `font_size_px`,
    /// computed from the width the file states rather than from the
    /// face, so the bookkeeping here and the reader's agree.
    pub(crate) fn advance_px(&self, glyph: u16, font_size_px: f64) -> f64 {
        let width = self.widths.get(&glyph).copied().unwrap_or(0.0);
        f64::from(width) / 1000.0 * font_size_px
    }
}

/// Every face of the document, `None` where the face was not embedded.
pub(crate) struct Embedded {
    faces: Vec<Option<EmbeddedFace>>,
}

impl Embedded {
    pub(crate) fn get(&self, face: FaceId) -> Option<&EmbeddedFace> {
        self.faces.get(face.0).and_then(Option::as_ref)
    }
}

/// Whether the face's license, as its `OS/2` `fsType` states it, lets its
/// outlines be embedded in a document: not where it asks for
/// restricted-license embedding (nothing may be embedded) or allows
/// bitmaps alone. `ttf-parser` reads the bits by the table's version, the
/// most permissive bit winning before version 3. A face with no `OS/2`
/// table states no restriction.
pub(crate) fn embedding_permitted(face: &Face<'_>) -> bool {
    !matches!(face.permissions(), Some(Permissions::Restricted))
        && face.is_outline_embedding_allowed()
}

/// How many 1/1000 of the em `units` font units are.
fn thousandths(units: f64, upem: f64) -> f32 {
    (units * 1000.0 / upem) as f32
}

/// Subset one face and write its font program, descriptor, CID font,
/// `ToUnicode` map and one or two `Type0` dictionaries.
fn embed_face(writer: &mut Writer, position: usize, face: &Collected) -> Option<EmbeddedFace> {
    let parsed = Face::parse(&face.data, face.index).ok()?;
    if !embedding_permitted(&parsed) {
        return None;
    }
    let upem = f64::from(parsed.units_per_em());
    if upem <= 0.0 {
        return None;
    }

    let used: Vec<u16> = face.glyphs.iter().copied().collect();
    let remapper = GlyphRemapper::new_from_glyphs_sorted(&used);
    // Answering `None` here is what makes a face's runs count as text the
    // page does not carry. No test reaches it: every face this repository
    // ships is one `subsetter` accepts, and a face broken on purpose would
    // test the breakage rather than the branch. A CFF2 face would reach it,
    // since `subsetter` is built without `variable-fonts`.
    let subset = subsetter::subset(&face.data, face.index, &remapper).ok()?;
    let raw = RawFace::parse(&subset, 0).ok()?;
    let cff = raw.table(Tag::from_bytes(b"CFF "));

    let base_name = base_font_name(&parsed, position);
    let base = Name(base_name.as_bytes());

    let font_file = writer.alloc();
    if let Some(cff) = cff {
        let deflated = deflate(cff);
        let mut stream = writer.pdf.stream(font_file, &deflated);
        stream.filter(Filter::FlateDecode);
        stream.pair(Name(b"Subtype"), Name(b"CIDFontType0C"));
        stream.finish();
    } else {
        let deflated = deflate(&subset);
        let mut stream = writer.pdf.stream(font_file, &deflated);
        stream.filter(Filter::FlateDecode);
        stream.pair(
            Name(b"Length1"),
            i32::try_from(subset.len()).unwrap_or(i32::MAX),
        );
        stream.finish();
    }

    let descriptor_id = writer.alloc();
    write_descriptor(
        writer,
        descriptor_id,
        &parsed,
        base,
        font_file,
        cff.is_some(),
    );

    // The widths and the CIDs, in CID order, so the arrays the file
    // carries are a function of the glyphs alone.
    let mut cids = BTreeMap::new();
    let mut widths = BTreeMap::new();
    let mut by_cid: BTreeMap<u16, (u16, f32)> = BTreeMap::new();
    for glyph in remapper.remapped_gids() {
        let Some(cid) = remapper.get(glyph) else {
            continue;
        };
        let units = parsed
            .glyph_hor_advance(GlyphId(glyph))
            .map_or(0.0, f64::from);
        let width = thousandths(units, upem);
        cids.insert(glyph, cid);
        widths.insert(glyph, width);
        by_cid.insert(cid, (glyph, width));
    }

    let to_unicode_id = writer.alloc();
    let cmap = to_unicode_cmap(&face.to_unicode, &cids);
    writer.flate_stream_at(to_unicode_id, cmap.as_bytes());

    let cid_font_id = writer.alloc();
    write_cid_font(
        writer,
        cid_font_id,
        base,
        descriptor_id,
        cff.is_some(),
        &by_cid,
    );

    let font = writer.alloc();
    write_type0(writer, font, base, cid_font_id, to_unicode_id);

    Some(EmbeddedFace { font, cids, widths })
}

/// `/BaseFont`: a subset tag naming the face's place in the document,
/// then the face's own PostScript name reduced to what a PDF name holds.
fn base_font_name(face: &Face<'_>, position: usize) -> String {
    let mut name = String::with_capacity(16);
    let mut n = position;
    for _ in 0..6 {
        let letter = u8::try_from(b'A' as usize + n % 26).unwrap_or(b'A');
        name.insert(0, char::from(letter));
        n /= 26;
    }
    name.push('+');
    // The PostScript name where the face states one, its family name
    // otherwise, and neither where the face states them in an encoding
    // `ttf-parser` does not decode.
    let named = |id: u16| {
        face.names()
            .into_iter()
            .filter(|record| record.name_id == id)
            .find_map(|record| record.to_string())
    };
    let own = named(ttf_parser::name_id::POST_SCRIPT_NAME)
        .or_else(|| named(ttf_parser::name_id::FAMILY))
        .unwrap_or_default();
    let cleaned: String = own
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    if cleaned.is_empty() {
        name.push_str("Face");
    } else {
        name.push_str(&cleaned);
    }
    name
}

/// The descriptor a CID font needs: the face's own metrics scaled to
/// 1/1000 of the em, and the program the glyphs come out of.
fn write_descriptor(
    writer: &mut Writer,
    id: Ref,
    face: &Face<'_>,
    base: Name<'_>,
    font_file: Ref,
    cff: bool,
) {
    let upem = f64::from(face.units_per_em());
    let bbox = face.global_bounding_box();
    let mut flags = FontFlags::SYMBOLIC;
    if face.is_italic() {
        flags |= FontFlags::ITALIC;
    }
    if face.is_monospaced() {
        flags |= FontFlags::FIXED_PITCH;
    }
    let mut descriptor = writer.pdf.font_descriptor(id);
    descriptor
        .name(base)
        .flags(flags)
        .bbox(Rect::new(
            thousandths(f64::from(bbox.x_min), upem),
            thousandths(f64::from(bbox.y_min), upem),
            thousandths(f64::from(bbox.x_max), upem),
            thousandths(f64::from(bbox.y_max), upem),
        ))
        .italic_angle(face.italic_angle())
        .ascent(thousandths(f64::from(face.ascender()), upem))
        .descent(thousandths(f64::from(face.descender()), upem))
        .cap_height(thousandths(
            face.capital_height()
                .map_or_else(|| f64::from(face.ascender()), f64::from),
            upem,
        ))
        // `/StemV` is the vertical stem width, which no OpenType table
        // states; readers use it only to synthesize a face they cannot
        // find, and this document always embeds the face it draws with.
        .stem_v(80.0);
    if cff {
        descriptor.font_file3(font_file);
    } else {
        descriptor.font_file2(font_file);
    }
    descriptor.finish();
}

/// The descendant CID font the `Type0` dictionary names: the widths.
fn write_cid_font(
    writer: &mut Writer,
    id: Ref,
    base: Name<'_>,
    descriptor: Ref,
    cff: bool,
    by_cid: &BTreeMap<u16, (u16, f32)>,
) {
    let mut cid_font = writer.pdf.cid_font(id);
    cid_font
        .subtype(if cff {
            CidFontType::Type0
        } else {
            CidFontType::Type2
        })
        .base_font(base)
        .system_info(SystemInfo {
            registry: Str(b"Adobe"),
            ordering: Str(b"Identity"),
            supplement: 0,
        })
        .font_descriptor(descriptor)
        .default_width(0.0);
    {
        let mut widths = cid_font.widths();
        for (cid, (_, width)) in by_cid {
            widths.consecutive(*cid, [*width]);
        }
        widths.finish();
    }
    if !cff {
        // A CFF CID font addresses its glyphs by the charset the subset
        // rewrote; `/CIDToGIDMap` belongs to `CIDFontType2` alone.
        cid_font.cid_to_gid_map_predefined(Name(b"Identity"));
    }
    cid_font.finish();
}

/// The `Type0` dictionary: horizontal writing over the descendant. A
/// turned glyph is shown under a turned text matrix, so no vertical
/// writing mode is needed.
fn write_type0(writer: &mut Writer, id: Ref, base: Name<'_>, cid_font: Ref, to_unicode: Ref) {
    let mut font = writer.pdf.type0_font(id);
    font.base_font(base)
        .encoding_predefined(Name(b"Identity-H"))
        .descendant_font(cid_font)
        .to_unicode(to_unicode);
    font.finish();
}

/// How many `bfchar` entries one block of a `ToUnicode` map holds.
const BFCHAR_BLOCK: usize = 100;

/// The `ToUnicode` map: every CID the subset carries, mapped to the text
/// its glyph first drew. A glyph that draws nothing of its own, the
/// second glyph of a decomposed character or one the shaper inserted,
/// maps to the empty string rather than to a guess, and so does glyph 0,
/// whose source its cluster states in `ActualText` instead.
fn to_unicode_cmap(sources: &BTreeMap<u16, String>, cids: &BTreeMap<u16, u16>) -> String {
    let mut entries: Vec<(u16, &str)> = cids
        .iter()
        .map(|(glyph, cid)| (*cid, sources.get(glyph).map_or("", String::as_str)))
        .collect();
    entries.sort_unstable();

    let mut out = String::with_capacity(256 + entries.len() * 24);
    out.push_str(
        "/CIDInit /ProcSet findresource begin\n\
         12 dict begin\n\
         begincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n\
         /CMapType 2 def\n\
         1 begincodespacerange\n\
         <0000> <ffff>\n\
         endcodespacerange\n",
    );
    for block in entries.chunks(BFCHAR_BLOCK) {
        let _ = writeln!(out, "{} beginbfchar", block.len());
        for (cid, source) in block {
            let _ = write!(out, "<{cid:04x}> <");
            for unit in source.encode_utf16() {
                let _ = write!(out, "{unit:04x}");
            }
            out.push_str(">\n");
        }
        out.push_str("endbfchar\n");
    }
    out.push_str(
        "endcmap\n\
         CMapName currentdict /CMap defineresource pop\n\
         end\n\
         end",
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_subset_tag_counts_the_faces_in_base_26() {
        let data = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("the bundled DejaVu Sans file");
        let face = Face::parse(&data, 0).expect("a face");
        assert_eq!(base_font_name(&face, 0), "AAAAAA+DejaVuSans");
        assert_eq!(base_font_name(&face, 27), "AAAABB+DejaVuSans");
    }

    #[test]
    fn a_glyph_drawing_two_texts_keeps_the_first_and_asks_for_actual_text() {
        let data = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("the bundled DejaVu Sans file");
        let face = Arc::new(FontFace::from_bytes(data, 0).expect("a face"));
        let mut fonts = Fonts::new();
        let id = fonts.intern(&face);
        assert_eq!(id, fonts.intern(&face), "one face, one id");
        assert!(!fonts.use_glyph(id, 5, "a"), "the first mapping stands");
        assert!(!fonts.use_glyph(id, 5, "a"), "the same text again");
        assert!(fonts.use_glyph(id, 5, "b"), "a second text");
        assert!(fonts.use_glyph(id, 0, "?"), "notdef always states it");
    }

    #[test]
    fn the_map_states_the_empty_string_rather_than_a_guess() {
        let sources = BTreeMap::from([(5_u16, "a".to_string()), (7, String::new())]);
        let cids = BTreeMap::from([(0_u16, 0_u16), (5, 1), (7, 2)]);
        let cmap = to_unicode_cmap(&sources, &cids);
        assert!(cmap.contains("3 beginbfchar\n"), "{cmap}");
        assert!(cmap.contains("<0000> <>\n"), "notdef maps to nothing");
        assert!(cmap.contains("<0001> <0061>\n"), "{cmap}");
        assert!(cmap.contains("<0002> <>\n"), "{cmap}");
    }
}
