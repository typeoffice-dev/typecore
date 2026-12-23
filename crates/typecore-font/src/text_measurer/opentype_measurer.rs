//! The measurer backed by parsed OpenType faces: its state and face lookup.

use std::borrow::Cow;

use super::*;

/// Opentype-backed measurer. Holds a [`FontResolver`] and a per-call
/// fallback face.
///
/// All name resolution (direct lookup, mapping, CJK fallback) is the
/// resolver's concern; the measurer just asks
/// `resolver.resolve(name)` and arithmetic-uses the returned face.
/// When **no** face resolves for either the latin or EA font, the
/// measurer falls back to [`HeuristicTextMeasurer`] so callers always
/// get a usable width / ratio.
#[derive(Clone)]
pub struct OpentypeTextMeasurer {
    pub(super) resolver: Arc<dyn FontVariantResolver + Send + Sync>,
    /// The faces a run falls back to when neither its latin nor its EA
    /// family resolves, in the order the **drawing** chain tries them.
    ///
    /// A measurement is paired to what the drawing chain ends in, so
    /// this is that chain's end and not whichever file the caller
    /// happened to list first. It is a list rather than one face for the
    /// same reason the chain end is: a face carrying Latin and a face
    /// carrying Hangul are different faces, and measuring both through
    /// the first is how a Hangul line is laid out at one width and drawn
    /// at another. [`crate::last_resort::face_for_text`] is what picks
    /// from it, the same function the resolver picks with.
    pub(super) default_fonts: Vec<Arc<FontFace>>,
    /// Where a line height is read from; [`LineHeightSource::PowerPoint`]
    /// unless [`Self::with_line_height_source`] said otherwise.
    pub(super) line_height_source: LineHeightSource,
    /// How far a character the face lacks steps;
    /// [`MissingGlyphAdvance::Face`] unless
    /// [`Self::with_missing_glyph`] said otherwise.
    pub(super) missing_glyph: MissingGlyphAdvance,
    /// The other faces of a family that ships as several files, keyed by
    /// the family name in lower case; see [`Self::with_family_siblings`].
    siblings: Arc<BTreeMap<String, FamilySiblings>>,
    /// The names a face was registered under by [`Self::from_fonts`], in
    /// lower case; see [`Self::registers`].
    registered: Arc<BTreeSet<String>>,
    /// The fallback files a host fetched in place of a family only the
    /// machine has; see [`Self::with_handed_faces`].
    handed: Arc<Vec<HandedFace>>,
}

/// A fallback file a host fetched and handed to the measurer: the buffer
/// it was registered from and the family the page registers it under.
#[derive(Clone, Debug)]
pub struct HandedFace {
    /// The file's bytes, the same buffer the measurer's face reads.
    pub bytes: Arc<Vec<u8>>,
    /// The family the page registers the file under.
    pub family: String,
    /// Whether the family is a script fallback, which carries the
    /// characters of one script whatever family their run names.
    pub script_fallback: bool,
}

impl std::fmt::Debug for OpentypeTextMeasurer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpentypeTextMeasurer")
            .field("registered", &self.registered.len())
            .field("handed", &self.handed.len())
            .finish_non_exhaustive()
    }
}

/// One family's files in the two orders a run looks them up in: nearest
/// the regular weight first, and nearest the bold weight first.
#[derive(Clone, Default)]
struct FamilySiblings {
    regular: Vec<Arc<FontFace>>,
    bold: Vec<Arc<FontFace>>,
}

impl OpentypeTextMeasurer {
    /// The same measurer reading its line heights from `source`.
    #[must_use]
    pub fn with_line_height_source(mut self, source: LineHeightSource) -> Self {
        self.line_height_source = source;
        self
    }

    /// The same measurer stepping a missing character by
    /// `missing_glyph`, which is what the drawer it is paired to steps.
    #[must_use]
    pub fn with_missing_glyph(mut self, missing_glyph: MissingGlyphAdvance) -> Self {
        self.missing_glyph = missing_glyph;
        self
    }

    /// Builds the measurer with the standard
    /// `Mapped(CjkFallback(Buffer))` resolver chain wrapped around the
    /// supplied font map.
    ///
    /// `font_mapping` is the `FontMapping` to apply (pass
    /// [`crate::mapping::default_font_mapping`] for the standard PPTX
    /// → OSS mapping, or [`FontMapping::new`] for empty). `cjk_platform`
    /// selects the CJK fallback chain; the reference is
    /// [`CjkPlatform::MacOs`], where PowerPoint was measured.
    #[must_use]
    pub fn from_fonts(
        fonts: BTreeMap<String, FontFace>,
        default_fonts: Vec<Arc<FontFace>>,
        font_mapping: FontMapping,
        cjk_platform: CjkPlatform,
    ) -> Self {
        let mut buffer = BufferFontResolver::new();
        // The renderer's `resolve_face` draws a bold run with `"{family}
        // Bold"` when that name resolves. Register the same face as the
        // family's bold variant so the run is measured in the face it will
        // be drawn in. Without this the run is measured in the regular
        // weight, drawn wider than its measurement, and the run after it
        // starts on top of it - the collision shows at every boundary
        // between a bold span and the text around it.
        for name in fonts.keys() {
            if let Some(bold) = fonts.get(&format!("{name} Bold")) {
                buffer.insert_bold_variant(name.clone(), bold.clone());
            }
        }
        let registered = fonts.keys().map(|name| name.to_lowercase()).collect();
        for (name, face) in fonts {
            buffer.insert(name, face);
        }
        let cjk = CjkFallbackResolver::new(buffer, cjk_platform);
        let mapped = MappedFontResolver::new(cjk, Cow::Owned(font_mapping));
        Self {
            resolver: Arc::new(mapped),
            default_fonts,
            line_height_source: LineHeightSource::default(),
            missing_glyph: MissingGlyphAdvance::default(),
            siblings: Arc::new(BTreeMap::new()),
            registered: Arc::new(registered),
            handed: Arc::new(Vec::new()),
        }
    }

    /// Whether a face was registered under `name` itself, ignoring case,
    /// rather than reached through the chain: a file registered under a
    /// family its own `name` table does not give is found here and not by
    /// [`Self::resolved_family`], which reads the face's own names.
    #[must_use]
    pub fn registers(&self, name: &str) -> bool {
        self.registered.contains(&name.to_lowercase())
    }

    /// The faces this measurer's chain ends in, in the order it tries
    /// them ([`Self::with_default_fonts`]): what a run is measured in when
    /// none of its families resolves, and where a character no other face
    /// carries is looked for last. A host that draws what was measured
    /// installs those of them a run reached, under
    /// [`Self::family_written_for`]. The list names no script: the
    /// bundled Latin face and the bundled pan-CJK face (Hangul, Japanese,
    /// simplified and traditional Chinese alike) are answered the same way.
    #[must_use]
    pub fn chain_end(&self) -> &[Arc<FontFace>] {
        &self.default_fonts
    }

    /// The same measurer knowing which of its files were handed to it as
    /// fallback faces. [`Self::handed_family`] and
    /// [`Self::script_fallback_families`] read it.
    #[must_use]
    pub fn with_handed_faces(mut self, faces: impl IntoIterator<Item = HandedFace>) -> Self {
        self.handed = Arc::new(faces.into_iter().collect());
        self
    }

    /// The family of the handed fallback face a run whose families are
    /// `slots`, in the order a `font-family` chain lists them, is
    /// measured in; `None` when the first slot that resolves resolves to
    /// a face the host did not hand over as a fallback, or none does.
    ///
    /// This is the one statement of which face measured a run that both
    /// halves read: the measurer resolves each slot through
    /// [`Self::resolved_family`]'s resolver, and
    /// [`crate::build_font_family_candidates_with`] puts the answer first
    /// in the chain the SVG gives the run, so a page that has another
    /// face under an earlier name (Apple SD Gothic Neo for 맑은 고딕 on
    /// macOS) still paints in the face the line was measured in.
    #[must_use]
    pub fn handed_family(&self, slots: &[Option<&str>]) -> Option<String> {
        if self.handed.is_empty() {
            return None;
        }
        let face = slots
            .iter()
            .flatten()
            .find_map(|name| self.resolve_font(Some(name)))?;
        let data = face.shared_data();
        self.handed
            .iter()
            .find(|handed| Arc::ptr_eq(&handed.bytes, &data))
            .map(|handed| handed.family.clone())
    }

    /// The handed script fallback families, each once, in the order they
    /// were handed: a character the run's own face lacks is measured in
    /// the one that carries it, so a chain names them for the page too.
    #[must_use]
    pub fn script_fallback_families(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for handed in self.handed.iter().filter(|h| h.script_fallback) {
            if !out.contains(&handed.family) {
                out.push(handed.family.clone());
            }
        }
        out
    }

    /// The families of the faces this measurer takes a character of
    /// `text`, in a run whose `lang` is `lang`, from because the face its
    /// run was given lacks it (or the run's family resolves to no face at
    /// all), each once, in the order the measurer looks for such a character
    /// ([`crate::fallback::FallbackFaces`]); empty when every character
    /// is carried by the run's own face or nothing resolves.
    ///
    /// The question is the one the line was measured with
    /// ([`Self::faced_segments`] over the run's two families), so a
    /// `font-family` chain that names these right after the run's own
    /// face is drawn by a browser in the faces the line was measured in.
    /// Nothing here names a script: a Hangul, Japanese, simplified or
    /// traditional Chinese character the run's face lacks is answered
    /// alike (CJK equality).
    #[must_use]
    pub fn measured_fallback_families(
        &self,
        text: &str,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
        lang: Option<&str>,
    ) -> Vec<String> {
        let Some(faces) = self.run_faces(text, style, font_family, font_family_ea) else {
            return Vec::new();
        };
        // A run whose own faces map every character it draws is shaped in
        // them alone (`faced_segment` falls back only where shaping in the
        // slot's face gives `.notdef`), so no face is taken from elsewhere
        // and the answer is known without shaping the run a second time.
        if faces.carry(text, lang) {
            return Vec::new();
        }
        let options = ShapeOptions {
            missing_glyph: self.missing_glyph,
            ..ShapeOptions::default()
        };
        let segments = self.segments_in(&faces, text, style, lang, options);
        let order = crate::fallback::FallbackFaces::from_faces(
            faces.own.clone(),
            // The run's East Asian face draws the clusters the linked faces
            // are asked for, so its letterform picks the lists.
            crate::fallback::LinkedFaces::new(
                &*self.resolver,
                crate::fallback::link_style_of(Some(&faces.ea)),
                text,
                lang,
            ),
            self.resolver.declared_faces(),
            self.default_fonts.clone(),
            style,
            lang,
        );
        let mut picked: Vec<(usize, Arc<FontFace>)> = Vec::new();
        for segment in &segments {
            // A piece the run's own face lacks, or one shaped in the face a
            // slot whose family resolves to nothing falls back to.
            for piece in segment
                .pieces_in_text_order()
                .filter(|p| p.fallback || !faces.is_own(p.face))
            {
                let data = piece.face.shared_data();
                let held = picked.iter().any(|(_, held)| {
                    held.face_index() == piece.face.face_index()
                        && Arc::ptr_eq(&held.shared_data(), &data)
                });
                if !held {
                    let rank = order
                        .rank_of(&*self.resolver, piece.face)
                        .unwrap_or(usize::MAX);
                    picked.push((rank, Arc::clone(piece.face)));
                }
            }
        }
        picked.sort_by_key(|(rank, _)| *rank);
        let mut out: Vec<String> = Vec::new();
        for (_, face) in picked {
            if let Some(name) = self.family_written_for(&face)
                && !out.contains(&name)
            {
                out.push(name);
            }
        }
        out
    }

    /// The family a page registers `face` under: the family a host
    /// handed it as, else the first of its own family names a face was
    /// registered under here, else its preferred family name. A
    /// `font-family` chain names a fallback face by this, so a host
    /// installing the face registers it under this too.
    #[must_use]
    pub fn family_written_for(&self, face: &FontFace) -> Option<String> {
        let data = face.shared_data();
        if let Some(handed) = self.handed.iter().find(|h| Arc::ptr_eq(&h.bytes, &data)) {
            return Some(handed.family.clone());
        }
        let names = face.all_family_names();
        names
            .iter()
            .find(|name| self.registers(name))
            .cloned()
            .or_else(|| face.family_name())
            .or_else(|| names.into_iter().next())
    }

    /// The same measurer looking a character a run's face lacks up in
    /// the other files of the run's family first.
    ///
    /// A web page ships one family as several files, each carrying one
    /// `unicode-range` (Latin, Latin Extended, Cyrillic, Arabic, ...), and
    /// the browser draws each character from the file whose range holds
    /// it. The resolver answers a family with one face, so without this a
    /// Latin run could be measured in the family's Cyrillic file and every
    /// letter it lacks in some other family's face. `siblings` maps a
    /// family name to every face that reports it; a run naming the family
    /// looks a missing character up in them, the ones nearest the run's
    /// weight first, before any other face.
    #[must_use]
    pub fn with_family_siblings(mut self, siblings: BTreeMap<String, Vec<Arc<FontFace>>>) -> Self {
        let by_weight = |faces: &[Arc<FontFace>], target: i32| {
            let mut faces = faces.to_vec();
            faces.sort_by_key(|face| (i32::from(face.weight()) - target).abs());
            faces
        };
        self.siblings = Arc::new(
            siblings
                .into_iter()
                .map(|(name, faces)| {
                    let ordered = FamilySiblings {
                        regular: by_weight(&faces, 400),
                        bold: by_weight(&faces, 700),
                    };
                    (name.to_lowercase(), ordered)
                })
                .collect(),
        );
        self
    }

    /// The other faces of `family`'s files, nearest `style`'s weight
    /// first; empty for a family that ships as one file.
    pub(super) fn family_siblings(
        &self,
        family: Option<&str>,
        style: FontStyle,
    ) -> &[Arc<FontFace>] {
        match family.and_then(|name| self.siblings.get(&name.to_lowercase())) {
            Some(faces) if style.bold => &faces.bold,
            Some(faces) => &faces.regular,
            None => &[],
        }
    }

    /// The same measurer ending its chain in `faces`: what a run whose
    /// own family the resolver does not answer for is measured in.
    ///
    /// [`font_set_measurer`](crate::font_set_measurer) builds a measurer
    /// that ends in nothing, so a family missing from its set measures
    /// by ratio. A caller that draws what it measures needs the other
    /// behaviour: the render chain ends in
    /// [`AppFonts::last_resort_faces`](crate::AppFonts::last_resort_faces)
    /// ([`LastResortResolver`](crate::LastResortResolver) wraps every
    /// renderer chain), so a measurer ending in nothing measures a
    /// missing family by ratio while the page draws it in a real face,
    /// and the boxes come out the wrong size. Passing the same faces
    /// here is what makes the two agree.
    #[must_use]
    pub fn with_default_fonts(mut self, faces: Vec<Arc<FontFace>>) -> Self {
        self.default_fonts = faces;
        self
    }

    /// Builds the measurer with a caller-supplied resolver. Use this
    /// when you want a custom chain (e.g. inserting a system-font
    /// scanner between Buffer and the pan-CJK alias resolver).
    #[must_use]
    pub fn with_resolver(
        resolver: impl FontVariantResolver + Send + Sync + 'static,
        default_fonts: Vec<Arc<FontFace>>,
    ) -> Self {
        Self {
            resolver: Arc::new(resolver),
            default_fonts,
            line_height_source: LineHeightSource::default(),
            missing_glyph: MissingGlyphAdvance::default(),
            siblings: Arc::new(BTreeMap::new()),
            registered: Arc::new(BTreeSet::new()),
            handed: Arc::new(Vec::new()),
        }
    }

    /// The family of the face `name` measures with: `name` itself when a
    /// face of that family is registered, the family of the face the
    /// resolver chain falls back to otherwise, `None` when nothing
    /// resolves and the heuristic measures.
    #[must_use]
    pub fn resolved_family(&self, name: &str) -> Option<String> {
        let face = self.resolve_font(Some(name))?;
        let names = face.all_family_names();
        if names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
            return Some(name.to_string());
        }
        face.family_name().or_else(|| names.into_iter().next())
    }

    pub(super) fn resolve_font(&self, name: Option<&str>) -> Option<Arc<FontFace>> {
        let name = name?;
        if name.is_empty() {
            return None;
        }
        self.resolver.resolve(name)
    }

    /// The face a run is measured in: its own latin face, then its EA
    /// face, then the chain end.
    ///
    /// `text` is what the chain end is picked for. `None` means the
    /// caller has no text to pick on, which is the case for a ratio
    /// asked about a family rather than about a string; the first face
    /// of the list answers then, exactly as the single slot did before
    /// the list had a second entry.
    pub(super) fn fallback_face<'a>(
        &'a self,
        latin: Option<&'a Arc<FontFace>>,
        ea: Option<&'a Arc<FontFace>>,
        text: Option<&str>,
    ) -> Option<&'a FontFace> {
        latin
            .map(AsRef::as_ref)
            .or(ea.map(AsRef::as_ref))
            .or_else(|| {
                match text {
                    Some(text) => crate::last_resort::face_for_text(&self.default_fonts, text),
                    None => self.default_fonts.first(),
                }
                .map(AsRef::as_ref)
            })
    }
}
