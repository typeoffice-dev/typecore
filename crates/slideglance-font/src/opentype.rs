//! `ttf-parser`-backed glyph metrics and family-name extraction.
//!
//! Replaces the `opentype.js` runtime from
//! /
//! . Provides the same surface needed by
//! the renderer: scalar metrics (`units_per_em`, ascender / descender,
//! cap- and x-height), glyph index lookup via `cmap`, horizontal
//! advance, and the OS/2-derived `font-family` name string.
//!
//! ## Self-borrow
//!
//! [`ttf_parser::Face`] borrows from its source `&[u8]`, so a `Face`
//! cannot be stored alongside the buffer it parses without a
//! self-referential structure. [`FontFace`] holds the bytes behind an
//! `Arc` and keeps the parsed face and its shaper beside them in one
//! (`crate::shaper`), made on first use; its scalar and per-glyph
//! helpers read a copy of the kept face.
//!
//! Higher layers (e.g. [`crate::OpentypeTextMeasurer`]) keep a
//! `FontFace` per loaded family and call its measurement helpers.

use std::fmt;
use std::sync::Arc;

use ttf_parser::{Face, FaceParsingError, GlyphId, Tag};

use crate::font_file::FontFile;
use crate::name_table::name_record_text;
use crate::shaper::{PlanKey, ShaperCache};
use crate::shaping::MissingGlyphAdvance;
use crate::text_path::MISSING_GLYPH_ADVANCE_EM;

/// Errors produced while constructing a [`FontFace`].
#[derive(Debug)]
pub enum FontError {
    /// `ttf-parser` rejected the bytes (truncated / unsupported tables).
    Parse(FaceParsingError),
}

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(err) => write!(f, "failed to parse font: {err}"),
        }
    }
}

impl std::error::Error for FontError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Parse(_) => None,
        }
    }
}

impl From<FaceParsingError> for FontError {
    fn from(value: FaceParsingError) -> Self {
        Self::Parse(value)
    }
}

/// Shared font bytes + face index.
///
/// Holds the raw font data behind an `Arc` so it can be moved between
/// threads, cached, and serialized to disk. Construct with
/// [`FontFace::from_bytes`] which validates that the data parses;
/// subsequent metric / glyph queries read the face parsed once and kept.
///
/// The buffer is shared rather than owned because callers hold one
/// face per family-name alias and one per face of a collection. A
/// deep copy at either point multiplies the file: a host font walk
/// that reaches a 162 MB CJK collection with 35 faces produces
/// gigabytes of identical bytes. Cloning a `FontFace`, and building
/// several faces from one buffer via [`FontFace::from_shared`], cost
/// a reference count.
///
/// `face_index` is 0 for plain TTF / OTF; TTC containers use higher
/// indices. Use [`crate::ttc`] to enumerate TTC faces.
///
/// Variable font axes (e.g. `wght`, `wdth`) are stored via
/// [`FontFace::set_variation`] and applied when [`FontFace::face`]
/// parses the face; setting one discards the face kept for the axes
/// before.
#[derive(Clone, Debug)]
pub struct FontFace {
    source: FaceSource,
    face_index: u32,
    /// Variation axis settings: `(tag, value)` pairs accumulated via
    /// [`Self::set_variation`]. Empty for non-variable faces.
    variations: Vec<(Tag, f32)>,
    /// `head.unitsPerEm`, read once when the face is made: no variation
    /// moves it, and a measurer asks for it once per character, where
    /// reading it again meant parsing the face again.
    units_per_em: u16,
    /// Whether the face carries an `fvar` table, read once for the same
    /// reason.
    variable: bool,
    /// The face parsed, its shaper and its shaping plans, made on first
    /// use and shared by its clones ([`crate::shaper`]); a new axis
    /// starts a new one.
    shaper: Arc<ShaperCache>,
}

/// Where a face's bytes come from: a buffer the caller read, or a file
/// read the first time a face of it is asked about a glyph.
#[derive(Clone, Debug)]
enum FaceSource {
    Bytes(Arc<Vec<u8>>),
    File(Arc<FontFile>),
}

impl FontFace {
    /// Parses `data` as a TTF / OTF face at `face_index` and validates
    /// it. Returns the wrapper on success.
    ///
    /// Takes sole ownership of the buffer. Reach for
    /// [`FontFace::from_shared`] when several faces read the same
    /// bytes - every face of a collection, for one.
    pub fn from_bytes(data: Vec<u8>, face_index: u32) -> Result<Self, FontError> {
        Self::from_shared(Arc::new(data), face_index)
    }

    /// Parses `face_index` out of a buffer other faces also read.
    ///
    /// A collection indexes natively, so each of its faces borrows the
    /// whole file. Sharing one `Arc` keeps the file in memory once
    /// however many faces are built from it.
    ///
    /// # Errors
    ///
    /// [`FontError::Parse`] when the bytes do not hold a face at
    /// `face_index`.
    pub fn from_shared(data: Arc<Vec<u8>>, face_index: u32) -> Result<Self, FontError> {
        let face = Face::parse(&data, face_index)?;
        let units_per_em = face.units_per_em();
        // `fvar` presence is the canonical "this is a variable font" check.
        let variable = face.raw_face().table(Tag::from_bytes(b"fvar")).is_some();
        Ok(Self {
            source: FaceSource::Bytes(data),
            face_index,
            variations: Vec::new(),
            units_per_em,
            variable,
            shaper: Arc::default(),
        })
    }

    /// Face `face_index` of `file`, made from its header tables: the file
    /// itself is read the first time the face is asked about a glyph, an
    /// advance or a shaping plan ([`crate::font_file`]). Its weight, its
    /// names and its tables are answered from the same table bytes the
    /// whole file holds.
    ///
    /// # Errors
    ///
    /// [`FontError::Parse`] when the face's header tables do not parse.
    pub fn from_file(file: Arc<FontFile>, face_index: u32) -> Result<Self, FontError> {
        let header = file
            .face(face_index)
            .ok_or(FontError::Parse(FaceParsingError::FaceIndexOutOfBounds))?;
        let face = Face::parse(&header.sfnt, 0)?;
        let units_per_em = face.units_per_em();
        let variable = file.face_has_table(face_index, Tag::from_bytes(b"fvar"));
        Ok(Self {
            source: FaceSource::File(file),
            face_index,
            variations: Vec::new(),
            units_per_em,
            variable,
            shaper: Arc::default(),
        })
    }

    /// The bytes and face index every glyph question reads: the whole
    /// file, read now for a face made from a file; that face's header
    /// sfnt when the file can no longer be read.
    fn full(&self) -> (&Arc<Vec<u8>>, u32) {
        match &self.source {
            FaceSource::Bytes(data) => (data, self.face_index),
            FaceSource::File(file) => match file.bytes() {
                Some(bytes) => (bytes, self.face_index),
                None => (self.header_sfnt(file), 0),
            },
        }
    }

    /// The bytes the face's header questions read: the whole file when it
    /// has been read, else the header sfnt, which holds the same tables.
    fn header(&self) -> (&Arc<Vec<u8>>, u32) {
        match &self.source {
            FaceSource::File(file) if !file.is_loaded() => (self.header_sfnt(file), 0),
            _ => self.full(),
        }
    }

    fn header_sfnt<'a>(&self, file: &'a FontFile) -> &'a Arc<Vec<u8>> {
        // `from_file` checked the index, and a file's faces never change.
        &file
            .face(self.face_index)
            .expect("FontFace::from_file checked the face index")
            .sfnt
    }

    /// A face parsed from [`Self::header`], for the questions its header
    /// tables answer.
    fn header_face(&self) -> Face<'_> {
        if let FaceSource::File(file) = &self.source
            && !file.is_loaded()
        {
            let (data, index) = self.header();
            // The header sfnt parsed in `from_file`.
            return Face::parse(data, index).expect("the header sfnt parsed when made");
        }
        self.face()
    }

    /// Borrows the underlying bytes (e.g. for serialization), reading the
    /// file of a face made from one.
    #[must_use]
    pub fn data(&self) -> &[u8] {
        self.full().0.as_slice()
    }

    /// Returns the shared buffer, for callers building sibling faces
    /// out of the same file.
    #[must_use]
    pub fn shared_data(&self) -> Arc<Vec<u8>> {
        Arc::clone(self.full().0)
    }

    /// Face index passed to [`Self::from_bytes`].
    #[must_use]
    pub fn face_index(&self) -> u32 {
        self.face_index
    }

    /// Whether `other` draws exactly what this face draws: the same
    /// buffer, the same face of it and the same pinned axes.
    ///
    /// Two copies of one file are two faces here, since telling them
    /// apart would mean comparing the bytes; a list that holds both only
    /// asks the second one question it already had answered.
    #[must_use]
    pub fn same_face(&self, other: &FontFace) -> bool {
        let same_source = match (&self.source, &other.source) {
            (FaceSource::Bytes(a), FaceSource::Bytes(b)) => Arc::ptr_eq(a, b),
            (FaceSource::File(a), FaceSource::File(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        same_source && self.face_index == other.face_index && self.variations == other.variations
    }

    /// Re-parses and returns a [`Face`] borrowing from `self.data`.
    ///
    /// When variation axes have been registered via [`Self::set_variation`],
    /// each axis is applied to the returned face so metric queries reflect
    /// the requested instance (e.g. a bold weight axis rather than a
    /// synthetic `BOLD_FACTOR` heuristic).
    ///
    /// The face is parsed once and kept (the `shaper` module); each call
    /// hands back a copy of it.
    pub fn face(&self) -> Face<'_> {
        let (data, index) = self.full();
        if let Some(kept) = self.shaper.parsed(data, index, &self.variations) {
            return kept.clone();
        }
        // Safe to unwrap: `from_bytes` already validated parsing succeeds,
        // and the bytes are immutable. A panic here would indicate the
        // bytes were corrupted in place, which our API does not allow.
        let mut face =
            Face::parse(data, index).expect("FontFace bytes already validated by from_bytes");
        for &(tag, value) in &self.variations {
            face.set_variation(tag, value);
        }
        face
    }

    /// The face's shaper, made on the first call and kept
    /// ([`crate::shaper`]); `None` only where the bytes stopped parsing,
    /// which [`Self::from_shared`] rules out.
    pub(crate) fn shaper(&self) -> Option<&rustybuzz::Face<'_>> {
        let (data, index) = self.full();
        self.shaper.shaper(data, index, &self.variations)
    }

    /// The shaping plan for `key` on this face's `shaper`, made from
    /// `features` on the first call for that key and kept.
    pub(crate) fn shape_plan(
        &self,
        shaper: &rustybuzz::Face<'_>,
        key: PlanKey,
        features: &[rustybuzz::Feature],
    ) -> Arc<rustybuzz::ShapePlan> {
        self.shaper.plan(shaper, key, features)
    }

    /// Returns `true` when the font contains the `fvar` table
    /// (OpenType Font Variations).
    ///
    /// Variable fonts expose continuous axes (`wght`, `wdth`, …) that
    /// let callers request an exact weight or width instance without
    /// needing a separate font file per style.
    #[must_use]
    pub fn is_variable(&self) -> bool {
        self.variable
    }

    /// Registers or updates a variation axis value.
    ///
    /// `tag` is the 4-byte OpenType axis tag (e.g. `Tag::from_bytes(b"wght")`).
    /// `value` is the axis value in the axis's design space (e.g. `700.0`
    /// for bold weight).
    ///
    /// The value is stored and applied inside [`Self::face`] on every
    /// re-parse. Calling with the same tag twice replaces the first entry.
    ///
    /// Has no visible effect on non-variable faces - `ttf-parser`
    /// silently ignores `set_variation` calls when no `fvar` table is
    /// present.
    pub fn set_variation(&mut self, tag: Tag, value: f32) {
        // The face and the shaper were made with the axes before this one.
        self.shaper = Arc::default();
        if let Some(existing) = self.variations.iter_mut().find(|(t, _)| *t == tag) {
            existing.1 = value;
        } else {
            self.variations.push((tag, value));
        }
    }

    /// Returns an owned clone with `(tag, value)` set as a variation
    /// axis. Convenience wrapper for callers holding `Arc<FontFace>`
    /// who need to apply a single axis without mutating the shared face.
    ///
    /// Has no effect on non-variable fonts (the variation is stored but
    /// `ttf-parser` ignores axes when no `fvar` table is present).
    #[must_use]
    pub fn with_variation(&self, tag: Tag, value: f32) -> Self {
        let mut clone = self.clone();
        clone.set_variation(tag, value);
        clone
    }

    /// `head.unitsPerEm` - the font's design grid resolution.
    #[must_use]
    pub fn units_per_em(&self) -> u16 {
        self.units_per_em
    }

    /// `hhea.ascender` (or `OS/2.sTypoAscender` per the face).
    #[must_use]
    pub fn ascender(&self) -> i16 {
        self.face().ascender()
    }

    /// `hhea.descender` - negative.
    #[must_use]
    pub fn descender(&self) -> i16 {
        self.face().descender()
    }

    /// `OS/2.usWinAscent` and `usWinDescent`, both positive, when the
    /// face carries an `OS/2` table; `None` when it does not. The pair
    /// is the vertical extent Windows and `LibreOffice` lay a line out
    /// by, which differs from `hhea` on a face with a line gap.
    #[must_use]
    pub fn windows_metrics(&self) -> Option<(i16, i16)> {
        let os2 = self.face().tables().os2?;
        Some((os2.windows_ascender(), -os2.windows_descender()))
    }

    /// `OS/2.sCapHeight` if the table is present, else `None`.
    #[must_use]
    pub fn cap_height(&self) -> Option<i16> {
        self.face().capital_height()
    }

    /// `OS/2.sxHeight` if present, else `None`.
    #[must_use]
    pub fn x_height(&self) -> Option<i16> {
        self.face().x_height()
    }

    /// `OS/2.usWeightClass` (CSS weights: 400 regular, 700 bold) when
    /// the OS/2 table is present.
    #[must_use]
    pub fn weight(&self) -> u16 {
        self.header_face().weight().to_number()
    }

    /// The value pinned on variation axis `tag`, if one is.
    #[must_use]
    pub fn variation(&self, tag: Tag) -> Option<f32> {
        self.variations
            .iter()
            .find(|(t, _)| *t == tag)
            .map(|(_, v)| *v)
    }

    /// The weight this face draws at: the `wght` axis where one is
    /// pinned on a variable face, else `OS/2.usWeightClass`. A variable
    /// face pinned to 700 is bold, whatever its static table says of the
    /// default instance.
    #[must_use]
    pub fn effective_weight(&self) -> u16 {
        match self.variation(Tag::from_bytes(b"wght")) {
            Some(w) if self.is_variable() => w.round().clamp(1.0, 1000.0) as u16,
            _ => self.weight(),
        }
    }

    /// Whether this face draws italic: `OS/2` says so, or the `ital`
    /// axis is pinned on, or the `slnt` axis is pinned to a slant.
    #[must_use]
    pub fn draws_italic(&self) -> bool {
        if self.face().is_italic() {
            return true;
        }
        if !self.is_variable() {
            return false;
        }
        self.variation(Tag::from_bytes(b"ital"))
            .is_some_and(|v| v >= 1.0)
            || self
                .variation(Tag::from_bytes(b"slnt"))
                .is_some_and(|v| v != 0.0)
    }

    /// Whether the variable face carries axis `tag`.
    #[must_use]
    pub fn has_axis(&self, tag: Tag) -> bool {
        self.face()
            .variation_axes()
            .into_iter()
            .any(|a| a.tag == tag)
    }

    /// `cmap` lookup. Returns `None` for codepoints with no glyph
    /// (renderer falls back to fallback metrics / heuristic).
    #[must_use]
    pub fn glyph_index(&self, c: char) -> Option<GlyphId> {
        self.face().glyph_index(c)
    }

    /// `hmtx` horizontal advance in font units. `None` if the glyph id
    /// is out of range.
    #[must_use]
    pub fn glyph_hor_advance(&self, glyph: GlyphId) -> Option<u16> {
        self.face().glyph_hor_advance(glyph)
    }

    /// The advance, in font units, a character this face carries no
    /// glyph for takes.
    ///
    /// It is the `hmtx` advance of glyph 0, because that is the glyph
    /// drawn in its place: a step of any other width puts the box and
    /// the characters after it somewhere the line was not measured
    /// for, and a box wider than its step runs into the next one. A
    /// face whose `hmtx` has no entry for glyph 0 falls back to
    /// [`MISSING_GLYPH_ADVANCE_EM`] of its em.
    #[must_use]
    pub fn missing_glyph_advance(&self) -> f64 {
        self.missing_glyph_advance_by(MissingGlyphAdvance::Face)
    }

    /// [`Self::missing_glyph_advance`] as `policy` says: the face's own
    /// for [`MissingGlyphAdvance::Face`], the fixed share of the em for
    /// [`MissingGlyphAdvance::Constant`].
    #[must_use]
    pub fn missing_glyph_advance_by(&self, policy: MissingGlyphAdvance) -> f64 {
        let constant = f64::from(self.units_per_em()) * MISSING_GLYPH_ADVANCE_EM;
        match policy {
            MissingGlyphAdvance::Face => self
                .glyph_hor_advance(GlyphId(0))
                .map_or(constant, f64::from),
            MissingGlyphAdvance::Constant => constant,
        }
    }

    /// Convenience: cmap → hmtx, returning the advance in font units
    /// for a single character.
    ///
    /// Returns `None` if the glyph is missing (`.notdef`).
    #[must_use]
    pub fn char_hor_advance(&self, c: char) -> Option<u16> {
        let face = self.face();
        let gid = face.glyph_index(c)?;
        face.glyph_hor_advance(gid)
    }

    /// Sum of horizontal advances for every char in `text` (font units).
    ///
    /// Missing glyphs contribute `0` - callers that care about missing
    /// glyph contribution should fall back to fallback metrics or use a
    /// per-char approach.
    #[must_use]
    pub fn measure_text_units(&self, text: &str) -> u32 {
        let face = self.face();
        let mut sum = 0_u32;
        for ch in text.chars() {
            if let Some(gid) = face.glyph_index(ch)
                && let Some(adv) = face.glyph_hor_advance(gid)
            {
                sum = sum.saturating_add(u32::from(adv));
            }
        }
        sum
    }

    /// Pixel width of `text` at `font_size_pt`. Convenience over
    /// [`Self::measure_text_units`] using the `96 / 72` CSS ratio.
    ///
    /// Note this returns *advance sum* - bold widening (e.g. via
    /// synthetic bold) is **not** applied here; callers handle that.
    #[must_use]
    pub fn measure_text_pixels(&self, text: &str, font_size_pt: f64) -> f64 {
        let units = f64::from(self.measure_text_units(text));
        let upem = f64::from(self.units_per_em());
        if upem == 0.0 {
            return 0.0;
        }
        let base_size_px = font_size_pt * (96.0 / 72.0);
        units / upem * base_size_px
    }

    /// Reads the `name` table family name (preferred-family id 16,
    /// fallback id 1), Windows English first, then Mac English; a
    /// Macintosh Roman record is decoded, so a face Apple names through
    /// that platform alone is named here too.
    ///
    /// Used by the system font scanner to index loaded faces by
    /// family name.
    #[must_use]
    pub fn family_name(&self) -> Option<String> {
        preferred_family_name(&self.header_face())
    }

    /// True if the font contains the named OpenType layout table (e.g.
    /// `Tag::from_bytes(b"GSUB")`). Useful for shaping decisions.
    #[must_use]
    pub fn has_table(&self, tag: Tag) -> bool {
        if let FaceSource::File(file) = &self.source
            && !file.is_loaded()
        {
            return file.face_has_table(self.face_index, tag);
        }
        self.face().raw_face().table(tag).is_some()
    }

    /// Returns the kern pair adjustment (in font units) for a pair of glyphs
    /// from the TrueType `kern` table, or `0` when the pair has no entry or
    /// the face has no `kern` table.
    ///
    /// Only Format 0 (horizontal, un-crossed) subtables are queried - this
    /// covers the vast majority of Latin fonts. GPOS kerning (Calibri, Noto
    /// Sans, etc.) requires a shaping pass and is handled in the DD-2
    /// (rustybuzz) work item.
    #[must_use]
    pub fn kern_pair_adjustment(&self, left: GlyphId, right: GlyphId) -> i16 {
        let face = self.face();
        let Some(kern) = face.tables().kern else {
            return 0;
        };
        for subtable in kern.subtables {
            if subtable.horizontal
                && !subtable.variable
                && !subtable.has_cross_stream
                && let Some(adj) = subtable.glyphs_kerning(left, right)
            {
                return adj;
            }
        }
        0
    }

    /// All distinct family names this face exposes through its `name`
    /// table - every platform / encoding / language record for
    /// `name_id` 1 (Family), 4 (Full name), and 16 (Typographic
    /// family). De-duplicated, original-case preserved.
    ///
    /// PPTX `<a:latin typeface="…"/>` carries whatever string the
    /// authoring app showed at write time; that may be the English
    /// `Family` (id 1, lang 0x0409), the localized id 1 (e.g. Korean
    /// 0x0412 → "프리젠테이션 7 Bold"), the typographic id 16, or the
    /// PostScript id 6. Returning every variant lets the caller wire
    /// the font into `fontdb` / browser font lookup under each label
    /// without baking a per-font alias table into source.
    #[must_use]
    pub fn all_family_names(&self) -> Vec<String> {
        family_names_of(&self.header_face())
    }
}

/// The family-bearing names `face` carries, as
/// [`FontFace::all_family_names`] answers them.
fn family_names_of(face: &Face<'_>) -> Vec<String> {
    let names = face.names();
    let mut out: Vec<String> = Vec::new();
    for i in 0..names.len() {
        let Some(rec) = names.get(i) else { continue };
        // Family-bearing IDs only - skip subfamily / version / etc.
        if !matches!(rec.name_id, 1 | 4 | 6 | 16 | 21) {
            continue;
        }
        let Some(s) = name_record_text(&rec) else {
            continue;
        };
        let s = s.trim();
        if s.is_empty() {
            continue;
        }
        if !out.iter().any(|x| x == s) {
            out.push(s.to_string());
        }
    }
    out
}

/// Every name `face` is registered under, as
/// [`FontFace::registered_names`] answers them.
fn registered_names_of(face: &Face<'_>) -> Vec<String> {
    let mut names = family_names_of(face);
    if let Some(primary) = preferred_family_name(face)
        && !primary.is_empty()
        && !names.contains(&primary)
    {
        names.push(primary);
    }
    names
}

impl FontFace {
    /// Every name this face is registered under by a host that reads a
    /// font file: each family-bearing name it carries
    /// ([`Self::all_family_names`]), and its family ([`Self::family_name`])
    /// where that is not already one of them, each once, none empty.
    ///
    /// The one statement of that rule: a resolver registering a file, a
    /// font set keying its faces, and anything asking which families a
    /// file answers to ([`all_face_family_names`]) read it here, so a face
    /// one of them registers is a face the others find.
    #[must_use]
    pub fn registered_names(&self) -> Vec<String> {
        registered_names_of(&self.header_face())
    }

    /// Every spelling of the family this face shares with the other
    /// weights of its family, in every language the `name` table holds:
    /// the typographic family (`name` id 16) where the face has one,
    /// else the family (id 1).
    ///
    /// `malgunsl.ttf` names its typographic family `Malgun Gothic` in
    /// English and `맑은 고딕` in Korean, and a deck writes either. Both
    /// are the bare family, so neither may go to the Semilight face
    /// while the regular one is in the set.
    #[must_use]
    pub fn bare_family_names(&self) -> Vec<String> {
        let face = self.header_face();
        let names = face.names();
        let collect = |id: u16| -> Vec<String> {
            let mut out: Vec<String> = Vec::new();
            for i in 0..names.len() {
                let Some(rec) = names.get(i) else { continue };
                if rec.name_id != id {
                    continue;
                }
                let Some(text) = name_record_text(&rec) else {
                    continue;
                };
                let text = text.trim();
                if !text.is_empty() && !out.iter().any(|held| held == text) {
                    out.push(text.to_string());
                }
            }
            out
        };
        let typographic = collect(16);
        if typographic.is_empty() {
            collect(1)
        } else {
            typographic
        }
    }
}

/// The family a person picks each face of `data` by, each once, in the
/// file's order: the preferred family (`name` id 16) where the face has
/// one, else the family (id 1), in English where the table has it. A
/// collection answers for every face it holds. The bytes are borrowed,
/// never copied, so a collection of a hundred megabytes costs a parse of
/// its tables and nothing more; bytes that do not read answer nothing.
#[must_use]
pub fn display_family_names(data: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let face_count = ttf_parser::fonts_in_collection(data).unwrap_or(1);
    for index in 0..face_count {
        let Ok(face) = Face::parse(data, index) else {
            continue;
        };
        if let Some(name) = preferred_family_name(&face)
            && !out.contains(&name)
        {
            out.push(name);
        }
    }
    out
}

/// The `OS/2` `fsType` of every face of `data`, in the file's order, as
/// the table stores it; a face with no `OS/2` table answers `0`, which is
/// the installable licence the specification reads an absent table as.
/// What a value permits is the writer's to say
/// (`slideglance_writer::fonts::sfnt::fs_type_permits_embedding`); this
/// only reads it. Bytes that do not read answer nothing.
#[must_use]
pub fn face_fs_types(data: &[u8]) -> Vec<u16> {
    let face_count = ttf_parser::fonts_in_collection(data).unwrap_or(1);
    (0..face_count)
        .filter_map(|index| Face::parse(data, index).ok())
        .map(|face| {
            face.raw_face()
                .table(Tag::from_bytes(b"OS/2"))
                .and_then(|os2| os2.get(8..10))
                .map_or(0, |bytes| u16::from_be_bytes([bytes[0], bytes[1]]))
        })
        .collect()
}

/// The preferred family of `face`: `name` id 16 over id 1, Windows
/// English over Mac English over any other record of the same id.
pub(crate) fn preferred_family_name(face: &Face<'_>) -> Option<String> {
    let names = face.names();
    // Preferred family (id 16) wins when available; otherwise plain
    // family (id 1). Walk records in order, prefer Windows English
    // (platform 3, language 0x0409), fall back to Mac English
    // (platform 1, language 0).
    let mut best: Option<(u8, String)> = None;
    for i in 0..names.len() {
        let Some(rec) = names.get(i) else { continue };
        if rec.name_id != 16 && rec.name_id != 1 {
            continue;
        }
        let Some(text) = name_record_text(&rec) else {
            continue;
        };
        // Score: prefer name_id 16 (preferred family) over 1; within the
        // same id, prefer Windows English (platform 3, language 0x0409)
        // over Mac English. Higher score wins.
        let score: u8 = match (rec.name_id, rec.platform_id, rec.language_id) {
            (16, ttf_parser::PlatformId::Windows, 0x0409) => 8,
            (16, ttf_parser::PlatformId::Macintosh, 0) => 7,
            (16, _, _) => 6,
            (1, ttf_parser::PlatformId::Windows, 0x0409) => 4,
            (1, ttf_parser::PlatformId::Macintosh, 0) => 3,
            (1, _, _) => 2,
            _ => 0,
        };
        match &best {
            Some((cur_score, _)) if *cur_score >= score => {}
            _ => best = Some((score, text)),
        }
    }
    best.map(|(_, name)| name)
}

/// Convenience: walk every TTC sub-face in `data` and return the
/// union of [`FontFace::registered_names`] across all faces. Handy for
/// system-font scanners that want a flat alias list per file. The bytes
/// are borrowed, never copied: a session reads the names of every face a
/// package carries when it opens, and a copy of each file per face read
/// was freed at once and left the process's footprint that much larger.
#[must_use]
pub fn all_face_family_names(data: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let face_count = ttf_parser::fonts_in_collection(data).unwrap_or(1);
    for idx in 0..face_count {
        let Ok(face) = Face::parse(data, idx) else {
            continue;
        };
        for n in registered_names_of(&face) {
            if !out.iter().any(|x| x == &n) {
                out.push(n);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    // Smoke / error-path tests only here. Real-font integration tests
    // live in `tests/opentype_integration.rs` once the embedded-font
    // fixture extraction path lands.

    fn fixture(name: &str) -> Vec<u8> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testing/fixtures/fonts/");
        std::fs::read(format!("{path}{name}")).expect("font fixture")
    }

    /// A cloned face must point at the same buffer, never a copy.
    ///
    /// Callers register one face under every family-name alias it
    /// exposes, so a deep clone multiplies a font file by its alias
    /// count. On a host walk that reaches `NotoSerifCJK.ttc` (162 MB,
    /// 35 faces, several aliases each) the copies reach tens of
    /// gigabytes and the process is killed before it draws a slide.
    #[test]
    fn clone_shares_the_buffer() {
        let face = FontFace::from_bytes(fixture("SlideglanceTest-Regular.ttf"), 0).unwrap();
        let twin = face.clone();
        assert_eq!(
            face.data().as_ptr(),
            twin.data().as_ptr(),
            "clone copied the font bytes instead of sharing them"
        );
    }

    /// Every face of one collection must share the collection's bytes.
    ///
    /// `ttf-parser` indexes a TTC natively, so all faces read from the
    /// same buffer; handing each one its own copy multiplies the file
    /// by its face count.
    #[test]
    fn collection_faces_share_one_buffer() {
        let shared = Arc::new(fixture("SlideglanceTest.ttc"));
        let first = FontFace::from_shared(Arc::clone(&shared), 0).unwrap();
        let last = FontFace::from_shared(Arc::clone(&shared), 3).unwrap();
        assert_eq!(
            first.data().as_ptr(),
            last.data().as_ptr(),
            "two faces of one collection hold separate copies"
        );
        assert_ne!(
            first.face_index(),
            last.face_index(),
            "fixture should expose distinct faces"
        );
    }

    #[test]
    fn invalid_bytes_fail_to_parse() {
        let result = FontFace::from_bytes(b"not a font".to_vec(), 0);
        assert!(matches!(result, Err(FontError::Parse(_))));
    }

    #[test]
    fn empty_bytes_fail_to_parse() {
        let result = FontFace::from_bytes(Vec::new(), 0);
        assert!(matches!(result, Err(FontError::Parse(_))));
    }

    #[test]
    fn font_error_display() {
        let err = FontFace::from_bytes(b"not a font".to_vec(), 0).unwrap_err();
        let s = format!("{err}");
        assert!(s.contains("failed to parse font"), "{s}");
    }

    // T3 (KDD-13): variable font axis API surface tests.
    // These tests use DejaVuSans.ttf (non-variable) to verify the API
    // compiles and behaves correctly on static faces. Variable font
    // axis application tests require a real variable font binary.

    #[test]
    fn set_variation_stores_tag_and_value() {
        let data = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("DejaVuSans.ttf");
        let mut face = FontFace::from_bytes(data, 0).unwrap();
        let wght = Tag::from_bytes(b"wght");
        face.set_variation(wght, 700.0);
        // Variations stored: one entry.
        assert_eq!(face.variations.len(), 1);
        assert_eq!(face.variations[0].0, wght);
        assert!((face.variations[0].1 - 700.0).abs() < 1e-6);
    }

    #[test]
    fn set_variation_replaces_existing_tag() {
        let data = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("DejaVuSans.ttf");
        let mut face = FontFace::from_bytes(data, 0).unwrap();
        let wght = Tag::from_bytes(b"wght");
        face.set_variation(wght, 400.0);
        face.set_variation(wght, 700.0);
        // Still only one entry for the same tag.
        assert_eq!(face.variations.len(), 1);
        assert!((face.variations[0].1 - 700.0).abs() < 1e-6);
    }

    /// A face's clones share the shaper it made, and a face given an axis
    /// holds another: the shaper kept for the axes before shapes a
    /// different instance. No face in the repository is variable, so this
    /// holds the reset rather than a shaped difference.
    #[test]
    fn an_axis_set_after_shaping_starts_another_shaper() {
        let data = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("DejaVuSans.ttf");
        let mut face = FontFace::from_bytes(data, 0).unwrap();
        assert!(face.shaper().is_some());
        let clone = face.clone();
        assert!(
            Arc::ptr_eq(&face.shaper, &clone.shaper),
            "a clone shares it"
        );
        face.set_variation(Tag::from_bytes(b"wght"), 700.0);
        assert!(
            !Arc::ptr_eq(&face.shaper, &clone.shaper),
            "an axis starts another"
        );
        let bolder = clone.with_variation(Tag::from_bytes(b"wght"), 700.0);
        assert!(!Arc::ptr_eq(&bolder.shaper, &clone.shaper));
    }

    #[test]
    fn set_variation_multiple_distinct_tags() {
        let data = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("DejaVuSans.ttf");
        let mut face = FontFace::from_bytes(data, 0).unwrap();
        face.set_variation(Tag::from_bytes(b"wght"), 700.0);
        face.set_variation(Tag::from_bytes(b"wdth"), 75.0);
        assert_eq!(face.variations.len(), 2);
    }

    /// The em and the variable flag are read when the face is made and
    /// answered from there: each is what the parsed face says, on a face
    /// whose em is 2048 and one whose em is 1000.
    #[test]
    fn a_face_answers_its_em_as_parsed() {
        for (name, em) in [
            ("DejaVuSans.ttf", 2048),
            ("NotoSansCJKkr-Regular.otf", 1000),
        ] {
            let face = FontFace::from_bytes(crate::test_fonts::read(name).unwrap(), 0).unwrap();
            assert_eq!(face.units_per_em(), em, "{name}");
            assert_eq!(face.units_per_em(), face.face().units_per_em(), "{name}");
            assert_eq!(
                face.is_variable(),
                face.face()
                    .raw_face()
                    .table(Tag::from_bytes(b"fvar"))
                    .is_some(),
                "{name}"
            );
        }
    }

    /// `data`, a TrueType face, with an `fvar` table added: one `wght`
    /// axis from 100 to 900 and no named instance. The face is otherwise
    /// the static one, which is enough for a question that reads whether
    /// the table is there.
    fn with_fvar(data: &[u8]) -> Vec<u8> {
        let read_u16 = |at: usize| u16::from_be_bytes([data[at], data[at + 1]]);
        let read_u32 =
            |at: usize| u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
        let tables = usize::from(read_u16(4));
        let mut records: Vec<([u8; 4], u32, u32, u32)> = (0..tables)
            .map(|i| {
                let at = 12 + 16 * i;
                let tag = [data[at], data[at + 1], data[at + 2], data[at + 3]];
                (tag, read_u32(at + 4), read_u32(at + 8), read_u32(at + 12))
            })
            .collect();
        // Every table moves down by the one record the directory gains.
        for record in &mut records {
            record.2 += 16;
        }
        let mut fvar = Vec::new();
        for field in [1u16, 0, 16, 2, 1, 20, 0, 8] {
            fvar.extend_from_slice(&field.to_be_bytes());
        }
        fvar.extend_from_slice(b"wght");
        for fixed in [100u32 << 16, 400 << 16, 900 << 16] {
            fvar.extend_from_slice(&fixed.to_be_bytes());
        }
        fvar.extend_from_slice(&[0, 0, 1, 0]);
        let mut body = data[12 + 16 * tables..].to_vec();
        while !body.len().is_multiple_of(4) {
            body.push(0);
        }
        let fvar_at = u32::try_from(12 + 16 * (tables + 1) + body.len()).unwrap();
        let fvar_len = u32::try_from(fvar.len()).unwrap();
        records.push((*b"fvar", 0, fvar_at, fvar_len));
        records.sort_by_key(|record| record.0);
        let mut out = data[..4].to_vec();
        let count = u16::try_from(tables + 1).unwrap();
        out.extend_from_slice(&count.to_be_bytes());
        out.extend_from_slice(&data[6..12]);
        for (tag, sum, offset, length) in records {
            out.extend_from_slice(&tag);
            out.extend_from_slice(&sum.to_be_bytes());
            out.extend_from_slice(&offset.to_be_bytes());
            out.extend_from_slice(&length.to_be_bytes());
        }
        out.extend_from_slice(&body);
        out.extend_from_slice(&fvar);
        out
    }

    /// Whether a face is variable is read when it is made and answered
    /// from there: what the parsed face says, on a face with an `fvar`
    /// table as on one without.
    #[test]
    fn a_face_answers_whether_it_is_variable_as_parsed() {
        let data = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("DejaVuSans.ttf");
        let variable = FontFace::from_bytes(with_fvar(&data), 0).expect("the face parses");
        let fvar = Tag::from_bytes(b"fvar");
        assert!(
            variable.face().raw_face().table(fvar).is_some(),
            "the parsed face carries the table"
        );
        assert!(
            variable.is_variable(),
            "a face with an fvar table is variable"
        );
        let fixed = FontFace::from_bytes(data, 0).expect("the face parses");
        assert!(!fixed.is_variable(), "a face without one is not");
    }

    #[test]
    fn is_variable_false_for_static_font() {
        let data = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("DejaVuSans.ttf");
        let face = FontFace::from_bytes(data, 0).unwrap();
        assert!(!face.is_variable(), "DejaVuSans is a static font");
    }

    #[test]
    fn face_applies_stored_variations() {
        let data = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("DejaVuSans.ttf");
        let mut ff = FontFace::from_bytes(data, 0).unwrap();
        // set_variation on a non-variable face is a no-op in ttf-parser
        // but must not panic or corrupt the face.
        ff.set_variation(Tag::from_bytes(b"wght"), 700.0);
        let _face = ff.face(); // must not panic
    }

    // T10 (IP-1): kern_pair_adjustment API surface
    #[test]
    fn kern_pair_adjustment_av_is_negative_in_dejavu() {
        // DejaVuSans has a kern table - A-V should be a negative kern
        // (tighten spacing). The exact value is -131 font units (verified
        // empirically), but the test only asserts it is non-zero and negative
        // so it stays valid if the font is regenerated.
        let data = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("DejaVuSans.ttf");
        let face = FontFace::from_bytes(data, 0).unwrap();
        let a = face.glyph_index('A');
        let v = face.glyph_index('V');
        if let (Some(ga), Some(gv)) = (a, v) {
            let adj = face.kern_pair_adjustment(ga, gv);
            assert!(adj < 0, "A-V kern should be negative (tighten), got {adj}");
        }
    }

    #[test]
    fn kern_pair_adjustment_returns_zero_for_unknown_pair() {
        // Two glyphs that are unlikely to have a kern pair.
        let data = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("DejaVuSans.ttf");
        let face = FontFace::from_bytes(data, 0).unwrap();
        // GlyphId 0 is the .notdef glyph - it should have no kern pair.
        let adj = face.kern_pair_adjustment(GlyphId(0), GlyphId(0));
        assert_eq!(adj, 0, ".notdef/.notdef pair should have no kern");
    }
}
