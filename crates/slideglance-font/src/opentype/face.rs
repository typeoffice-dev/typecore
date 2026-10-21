//! The methods of a parsed OpenType face.

use super::*;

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
    pub(super) fn header_face(&self) -> Face<'_> {
        if let FaceSource::File(file) = &self.source
            && !file.is_loaded()
        {
            let (data, index) = self.header();
            // The header sfnt parsed in `from_file`.
            return Face::parse(data, index).expect("the header sfnt parsed when made");
        }
        self.face()
    }

    /// The file a face made by [`Self::from_file`] reads; `None` for a face
    /// made from bytes.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn source_file(&self) -> Option<&Arc<FontFile>> {
        match &self.source {
            FaceSource::File(file) => Some(file),
            FaceSource::Bytes(_) => None,
        }
    }

    /// Whether `OS/2` marks the face italic, read from its header tables
    /// so a face made from a file is not read whole to answer it.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn header_is_italic(&self) -> bool {
        self.header_face().is_italic()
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

    /// Whether PowerPoint kerns a run set in this face once the run asks
    /// for kerning (`<a:rPr @kern>`, [`crate::KernThreshold`]): always for
    /// a face with a TrueType `kern` table, and for a face without one
    /// only when it is not East Asian ([`Self::is_east_asian`]), so an
    /// East Asian face whose kerning is in its `GPOS` `kern` feature alone
    /// is set unkerned.
    ///
    /// Measured in PowerPoint 16.113 for Mac on the text-metrics probe
    /// (`testing/powerpoint-probes/text-metrics`): at 28 pt with
    /// `kern="1200"`, Arial and Meiryo (both tables), Malgun Gothic and
    /// Verdana (the table alone) and Noto Sans (`GPOS` alone, no CJK code
    /// page) drew their face's kerning, and Yu Gothic, Noto Sans CJK KR
    /// and Noto Serif CJK KR (`GPOS` alone, East Asian) drew none, in
    /// Latin, kana and punctuation alike and in every language the run
    /// named. A face holding both tables is shaped as it is, which
    /// positions by `GPOS`: Meiryo's `GPOS` and table give the measured
    /// pairs the same values, so the probe cannot tell which one
    /// PowerPoint read there and nothing asks for the table alone. CJK
    /// equality: the rule reads the face's tables, whatever the script.
    #[must_use]
    pub fn kerns(&self) -> bool {
        self.shaper.kerns(|| {
            let has_kern_table = self.has_table(Tag::from_bytes(b"kern"));
            has_kern_table || !self.is_east_asian()
        })
    }

    /// Whether the face is set for Chinese, Japanese or Korean text: its
    /// `OS/2` table names a CJK code page (`ulCodePageRange1` bits 17 to
    /// 21), or its `GPOS` table holds a script of Han (`hani`), kana
    /// (`kana`) or Hangul (`hang`). Every East Asian face the kerning
    /// probe read answers both alike; the `hang` script stands beside the
    /// two the probe saw so that a Korean face is read as a Japanese or
    /// Chinese one is (CJK equality).
    #[must_use]
    pub fn is_east_asian(&self) -> bool {
        // The whole face: `GPOS` is not among the header's tables.
        let face = self.face();
        let code_pages = face
            .raw_face()
            .table(Tag::from_bytes(b"OS/2"))
            .and_then(crate::decoration::code_page_range)
            .is_some_and(crate::decoration::east_asian_code_page);
        let scripts = face.tables().gpos.is_some_and(|gpos| {
            gpos.scripts.into_iter().any(|script| {
                [b"hani", b"kana", b"hang"]
                    .iter()
                    .any(|tag| script.tag == Tag::from_bytes(tag))
            })
        });
        code_pages || scripts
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
