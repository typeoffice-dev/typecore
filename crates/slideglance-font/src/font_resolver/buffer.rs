//! The resolver over faces held in memory.

use super::*;

/// Resolver that holds a curated set of host-supplied font buffers.
///
/// Typical usage: the host loads embedded fonts from the PPTX archive
/// (`ppt/fonts/font*.fntdata`) plus any user-attached fonts, parses
/// them via [`FontFace::from_bytes`], and registers each by family
/// name. Each entry is also indexed under a normalized key (NFKC +
/// case-folded + whitespace / hyphen / dot stripped) so deck-side
/// spellings like `"Apple SD Gothic Neo"` / `"AppleSDGothicNeo"` /
/// `"apple-sd-gothic-neo"` all hit the same face. Korean / CJK
/// localized aliases are matched verbatim through the normalized
/// key path as well - full-width digits collapse to ASCII via NFKC.
/// For deeper substitution (PPTX → OSS swap tables) wrap it in
/// [`standard_resolver_chain`], which adds the mapping step.
#[derive(Debug, Default, Clone)]
pub struct BufferFontResolver {
    fonts: BTreeMap<String, Arc<FontFace>>,
    /// Secondary index keyed by [`normalize_font_name`] - populated in
    /// lock-step with `fonts` and consulted on miss. Multiple original
    /// keys can collide on one normalized form (rare, but possible - /// last-insert wins, matching the existing `insert` overwrite
    /// semantics on the primary map).
    normalized: BTreeMap<String, Arc<FontFace>>,
    /// Bold-variant slot. A static Bold face (e.g. `Pretendard-Bold.ttf`)
    /// usually shares its `family_name()` with the Regular face, so
    /// inserting both into `fonts` would silently overwrite. Hosts that
    /// care about weight-accurate measurement / rendering register Bold
    /// faces here via [`Self::insert_bold_variant`]; lookups happen
    /// through [`FontVariantResolver::resolve_variant`] when a run
    /// requests `style.bold == true`. When no Bold variant is registered
    /// for a name, [`FontVariantResolver::resolve_variant`] returns
    /// `None` and callers fall back to the Regular face plus
    /// synthetic-bold.
    bold_variants: BTreeMap<String, Arc<FontFace>>,
    /// Normalized index for `bold_variants`, mirroring the role of
    /// [`Self::normalized`] for the regular slot.
    bold_normalized: BTreeMap<String, Arc<FontFace>>,
    /// Every face registered, once each, in the order it was first
    /// registered or declared: what [`FontResolver::declared_faces`]
    /// answers. The name maps above are ordered by name, which is not
    /// an order anybody chose.
    declared: Vec<Arc<FontFace>>,
}

impl BufferFontResolver {
    /// Empty resolver. Use [`Self::insert`] to register faces.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a resolver from an iterator of `(name, face)` pairs.
    ///
    /// Named `from_entries` rather than `from_iter` to avoid collision
    /// with [`FromIterator::from_iter`] which would require taking
    /// `IntoIterator` with a single `Self` item type.
    pub fn from_entries<I, S>(entries: I) -> Self
    where
        I: IntoIterator<Item = (S, FontFace)>,
        S: Into<String>,
    {
        let mut me = Self::new();
        for (name, face) in entries {
            me.insert(name, face);
        }
        me
    }

    /// Registers `face` under `name`. A subsequent call with the same
    /// name overrides the previous face.
    pub fn insert<S: Into<String>>(&mut self, name: S, face: FontFace) {
        self.insert_arc(name, Arc::new(face));
    }

    /// Registers a pre-shared `Arc<FontFace>` (cheaper when the same
    /// face is also held by another resolver).
    pub fn insert_arc<S: Into<String>>(&mut self, name: S, face: Arc<FontFace>) {
        let s = name.into();
        self.declare(Arc::clone(&face));
        self.normalized
            .insert(normalize_font_name(&s), Arc::clone(&face));
        self.fonts.insert(s, face);
    }

    /// Puts `face` in [`FontResolver::declared_faces`] at the end, unless
    /// it is there already, without registering it under a name.
    ///
    /// A host that registers a file's faces by a rule of its own (the
    /// nearest weight takes the bare family, say) calls this for every
    /// face in file order first, so the order the faces are asked in
    /// for a character the run's own face lacks is the order the files
    /// were handed over rather than the order the names sort in.
    pub fn declare(&mut self, face: Arc<FontFace>) {
        if !self.declared.iter().any(|held| held.same_face(&face)) {
            self.declared.push(face);
        }
    }

    /// Registers `face` as the Bold variant for `name`. Looked up by
    /// [`FontVariantResolver::resolve_variant`] when a run requests
    /// `style.bold == true`. The variant slot is independent of the
    /// regular slot - registering a Bold face here does not populate
    /// the regular slot, and registering the same name through
    /// [`Self::insert`] does not overwrite the Bold slot.
    pub fn insert_bold_variant<S: Into<String>>(&mut self, name: S, face: FontFace) {
        self.insert_bold_variant_arc(name, Arc::new(face));
    }

    /// `Arc`-sharing variant of [`Self::insert_bold_variant`].
    pub fn insert_bold_variant_arc<S: Into<String>>(&mut self, name: S, face: Arc<FontFace>) {
        let s = name.into();
        self.declare(Arc::clone(&face));
        self.bold_normalized
            .insert(normalize_font_name(&s), Arc::clone(&face));
        self.bold_variants.insert(s, face);
    }

    /// Number of registered faces.
    #[must_use]
    pub fn len(&self) -> usize {
        self.fonts.len()
    }

    /// True if no faces are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fonts.is_empty()
    }

    /// Register every face of a font file under every family name it
    /// reports, with the bare family reserved for the regular weight.
    ///
    /// The typographic family (`name` id 16) is shared across every
    /// weight of a family, so Thin, Light, SemiBold, Bold and Black all
    /// expose `"Pretendard"` as an alias. Registering them all under the
    /// bare name is a collision where the last write wins, and the file
    /// order then decides which weight a plain
    /// `<a:latin typeface="Pretendard"/>` run gets drawn in. The measurer
    /// picks the weight nearest 400 regardless, so body text is measured
    /// in Regular and drawn in whatever came last: advances differ by
    /// about 5 % on Latin glyphs, runs collide at every span boundary,
    /// and lines run past the right edge of their frame.
    ///
    /// So `claims` hands the bare name to the regular weight only. Every
    /// other weight keeps its suffixed aliases (`"Pretendard Bold"`),
    /// which `resolve_face` tries first when the run asks for the style,
    /// and an italic face never takes the bare name either. A family
    /// that ships no regular face is restored by the caller replaying
    /// [`BareFamilyClaims::into_deferred`] once every file is in;
    /// [`Self::from_files`] does both for a set of files.
    ///
    /// Faces of a collection share `bytes`; `AppleSDGothicNeo.ttc` holds
    /// 18 of them and a copy each is what pushed one render past 40 GB.
    ///
    /// # Errors
    ///
    /// [`FontError`] when a face in the file does not parse.
    pub fn register_file(
        &mut self,
        bytes: &Arc<Vec<u8>>,
        claims: &mut BareFamilyClaims<Arc<FontFace>>,
    ) -> Result<(), FontError> {
        let face_count = ttf_parser::fonts_in_collection(bytes).unwrap_or(1);
        for idx in 0..face_count {
            let face = FontFace::from_shared(Arc::clone(bytes), idx)?;
            let parsed = ttf_parser::Face::parse(bytes, idx)?;
            // An italic face never holds the bare family name either, so
            // it is pushed away from 400 rather than tested separately.
            let weight = if parsed.is_italic() {
                u16::MAX
            } else {
                face.weight()
            };
            let primary = face.family_name();
            // The family in every language it is spelled in: a localized
            // spelling (`맑은 고딕`) is as much the bare family as the
            // English one, and is held back from a non-regular face alike.
            let bare_names = face.bare_family_names();
            let face_arc = Arc::new(face);
            // Declared in file order before any name is claimed, since a
            // claim held back until the last file would otherwise move
            // the face behind every file after it.
            self.declare(Arc::clone(&face_arc));
            for name in face_arc.registered_names() {
                let bare = if bare_names.iter().any(|b| b.eq_ignore_ascii_case(&name)) {
                    Some(name.as_str())
                } else {
                    primary.as_deref()
                };
                if !claims.admit(&name, bare, weight, &face_arc) {
                    continue;
                }
                // A name two faces of a family both carry goes to the one
                // nearest the plain style, whichever file came last:
                // `Calibri Light` is the legacy family of both
                // `calibril.ttf` and `calibrili.ttf`, and a run naming it
                // is upright (corpus `generated/inherit-greek` slide 1,
                // which PowerPoint draws in Calibri-Light).
                let held_nearer = self
                    .fonts
                    .get(&name)
                    .is_some_and(|held| style_distance(held) < style_distance(&face_arc));
                if !held_nearer {
                    self.insert_arc(name, Arc::clone(&face_arc));
                }
            }
        }
        Ok(())
    }

    /// A resolver over `files` by the rule [`Self::register_file`] states,
    /// with the held-back bare-family claims replayed after the last file,
    /// and the files that did not parse, by their position in `files`.
    ///
    /// This is how a host turns a set of font files into a resolver. The
    /// two steps belong together: registering without the replay leaves a
    /// family that ships no regular face unreachable by its bare name, and
    /// inserting each file under its own family name instead gives the
    /// bare name to whichever weight came last.
    ///
    /// A file that does not parse leaves whatever faces it did register
    /// (a collection can fail part way) and is reported rather than
    /// ending the walk, so a host decides for itself whether one bad
    /// file refuses the set or is skipped.
    #[must_use]
    pub fn from_files<'a>(
        files: impl IntoIterator<Item = &'a Arc<Vec<u8>>>,
    ) -> (Self, Vec<(usize, FontError)>) {
        let mut resolver = Self::new();
        let mut claims: BareFamilyClaims<Arc<FontFace>> = BareFamilyClaims::new();
        let mut refused = Vec::new();
        for (index, bytes) in files.into_iter().enumerate() {
            if let Err(error) = resolver.register_file(bytes, &mut claims) {
                refused.push((index, error));
            }
        }
        for (name, face) in claims.into_deferred() {
            resolver.insert_arc(name, face);
        }
        (resolver, refused)
    }

    /// Iterates registered `(name, face)` pairs in `BTreeMap` order.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Arc<FontFace>)> {
        self.fonts.iter()
    }
}

/// How far a face sits from the plain style of its family, for choosing
/// which of two faces carrying one name takes it: an italic face is
/// farther than any upright one, then the distance of its weight from 400.
/// Read from the face's own tables (`OS/2` weight, the italic bits).
fn style_distance(face: &FontFace) -> (bool, u16) {
    (face.draws_italic(), face.weight().abs_diff(400))
}

impl FontResolver for BufferFontResolver {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        if let Some(face) = self.fonts.get(name).cloned() {
            return Some(face);
        }
        // Fall back to the normalized index so deck-side spellings like
        // `"Apple SD Gothic Neo"` / `"AppleSDGothicNeo"` / mixed-case
        // / Unicode-fullwidth variants all resolve to the same face.
        if let Some(face) = self.normalized.get(&normalize_font_name(name)).cloned() {
            return Some(face);
        }
        // Last-resort fallback: when only a Bold variant has been
        // registered for this name (no Regular), use it as the regular
        // face. Without this, `resolve` would return `None` even though
        // a face for the family is available - leading the renderer to
        // emit `<text>` instead of glyph outlines.
        if let Some(face) = self.bold_variants.get(name).cloned() {
            return Some(face);
        }
        self.bold_normalized
            .get(&normalize_font_name(name))
            .cloned()
    }

    fn resolve_variant_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.resolve_variant(name, style)
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        self.declared.clone()
    }
}

impl FontVariantResolver for BufferFontResolver {
    fn resolve_variant(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        // Italic is plumbed but not yet stored - there is no italic
        // slot on this resolver. Return `None` for italic-only requests
        // so callers fall through to synthetic-italic; bold-with-italic
        // requests fall through to the bold-variant lookup below
        // (italic is treated as a no-op match for now).
        if !style.bold {
            return None;
        }
        if let Some(face) = self.bold_variants.get(name).cloned() {
            return Some(face);
        }
        self.bold_normalized
            .get(&normalize_font_name(name))
            .cloned()
    }
}

/// Normalizes a font family / face name for fuzzy lookup.
///
/// Steps:
/// 1. Unicode NFKC compatibility decomposition + recomposition - folds
///    full-width Latin (e.g. `"Ｐｒｉｎｔ"`) and CJK compatibility forms
///    onto their canonical ASCII / Hangul equivalents.
/// 2. ASCII case-fold (`to_ascii_lowercase`) - Korean / Han glyphs are
///    already case-less.
/// 3. Strip ASCII whitespace, hyphens, underscores, dots, plus signs.
///
/// PPTX `<a:latin typeface="…"/>` carries whatever string the authoring
/// app showed at write time, which historically varies across MS
/// Office releases (`"Apple SD Gothic Neo"` ↔ `"AppleSDGothicNeo"`),
/// platform converters (`"NanumGothic"` ↔ `"Nanum Gothic"`), and font
/// installer locales (`"プリンタフォント"` ↔ `"プリンタ-フォント"`).
/// Normalizing on both sides of the lookup catches all those without a
/// per-font alias table.
#[must_use]
pub fn normalize_font_name(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let mut out = String::with_capacity(s.len());
    for ch in s.nfkc() {
        if ch.is_whitespace() || matches!(ch, '-' | '_' | '.' | '+' | '\u{200B}' | '\u{FEFF}') {
            continue;
        }
        for lower in ch.to_lowercase() {
            out.push(lower);
        }
    }
    out
}
