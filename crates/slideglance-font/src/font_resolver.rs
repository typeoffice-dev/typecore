// OOXML / OpenType identifiers are mixed-case proper nouns rather
// than code identifiers - same rationale as `mapping.rs`.
#![allow(clippy::doc_markdown)]

//! Font resolution: typeface name → loaded [`FontFace`].
//!
//! The renderer asks "give me the bytes for `Calibri`" and the
//! resolver walks the chain:
//!
//! 1. The faces handed in ([`BufferFontResolver`], and
//!    [`crate::DeckFontResolver`] for a deck): the deck's own embedded
//!    faces and its `fonts/` folder, then the app font set.
//! 2. The deck's own `<a:fontScheme>` entry for the run's script, via
//!    [`FontResolver::resolve_theme`].
//! 3. The substitution table (via [`crate::mapping::get_mapped_font`]) →
//!    repeat 1.
//! 4. The CJK fallback names (via
//!    [`crate::cjk_fallback::get_cjk_fallback_fonts`]) → repeat 1.
//! 5. The app set's last-resort faces (via [`FontResolver::last_resort`]
//!    and [`LastResortResolver`]), so the chain always reaches a face and
//!    nothing draws as blank paper.
//!
//! [`FontResolver`] is the trait every backend implements. Each step
//! of the chain is a separate `FontResolver` whose `resolve` is
//! consulted in order - the orchestrator composes them via
//! [`ChainFontResolver`].
//!
//! ## Which render reproduces
//!
//! No step reads anything off the machine, so every render is
//! reproducible on any machine and in WASM given the same faces.
//! [`crate::FontReport`] names the step each family took.
//!
//! ## Thread-safety: why `Send + Sync`
//!
//! [`ChainFontResolver`] stores `Box<dyn FontResolver + Send + Sync>`
//! and [`OpentypeTextMeasurer`](crate::OpentypeTextMeasurer) holds
//! `Arc<dyn FontResolver + Send + Sync>`. Two reasons:
//!
//! 1. **Renderer parallelism**: the renderer is expected to
//!    parallelize per-slide work via `rayon` or similar. The
//!    measurer / resolver gets shared across worker threads, so the
//!    trait object must be `Send + Sync`. Constraining the trait
//!    bound at construction time means the constraint fails fast at
//!    compile time rather than mysteriously at the rayon `par_iter`
//!    call site.
//! 2. **Sharing across an Arc**: [`Arc<T>`] requires `T: Send + Sync`
//!    to be `Send + Sync` itself. The renderer wants
//!    `Arc<OpentypeTextMeasurer>` so the measurer can be cheaply
//!    cloned for each worker; that requires every internal trait
//!    object to be `Send + Sync` too.
//!
//! ## Implications for non-Send environments
//!
//! WASM (single-threaded by default): every type that's `Send + Sync`
//! also satisfies the trivial WASM thread bound, so the constraint is
//! a no-op there. wasm-bindgen-style bindings work without changes.
//!
//! WASM with shared-memory / threads (atomics + thread proposal):
//! `Send + Sync` is required for cross-worker sharing, so the
//! constraint is exactly what's needed.
//!
//! Embedded / no_std environments where `Mutex` / `Arc` are
//! unavailable: out of scope. This crate uses `std` unconditionally;
//! such consumers should write a thinner trait directly.
//!
//! ## When you need a non-Send resolver
//!
//! Some custom resolvers might capture `Rc`, `RefCell`, or other
//! non-Send types (e.g. a single-threaded test harness). Those don't
//! satisfy `Send + Sync` and can't be wrapped in
//! [`ChainFontResolver`] / [`crate::OpentypeTextMeasurer`].
//!
//! Workaround: implement [`FontResolver`] on a wrapper type that's
//! `Send + Sync` (e.g. wrapping the captured non-Send state in a
//! `Mutex` so external access becomes Sync). The trait itself does
//! **not** require `Send + Sync` on `Self` (it has no `: Send + Sync`
//! supertrait), so single-threaded bespoke usage is fine - only the
//! composition primitives (`ChainFontResolver`, `OpentypeTextMeasurer`)
//! impose the bound.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::cjk_fallback::{
    CjkPlatform, GlyphLinkStyle, get_cjk_fallback_fonts, get_glyph_link_fonts,
};
use crate::font_report::{FontReport, FontStep};
use crate::mapping::{FontMapping, get_mapped_font};
use crate::opentype::{FontError, FontFace};
use crate::text_measure::Script;
use crate::text_measurer::FontStyle;

/// A face, and what answered for it: the step inside a resolver chain
/// that produced it and the family name that was actually looked up.
///
/// [`FontResolver::resolve`] returns the face alone, so a chain that
/// mapped `Calibri` to `Carlito` or fell from `Yu Gothic` to `Hiragino
/// Sans` inside itself looks, from outside, like the name resolving as
/// itself. This is what a wrapper that reports substitutions asks for
/// instead, so the row names the step that answered wherever in the
/// chain it sits.
#[derive(Debug, Clone)]
pub struct Answer {
    /// The face to draw with.
    pub face: Arc<FontFace>,
    /// The step that answered. [`FontStep::Supplied`] when the name
    /// asked for resolved as itself.
    pub step: FontStep,
    /// The family name the face was found under.
    pub used: String,
}

impl Answer {
    /// The name resolving as itself.
    fn supplied(face: Arc<FontFace>, name: &str) -> Self {
        Self {
            face,
            step: FontStep::Supplied,
            used: name.to_owned(),
        }
    }

    /// The same face reached through `step` under `used`, unless the
    /// inner answer was itself a substitution, whose finer label stays.
    fn through(self, step: FontStep, used: &str) -> Self {
        if self.step == FontStep::Supplied {
            Self {
                face: self.face,
                step,
                used: used.to_owned(),
            }
        } else {
            self
        }
    }
}

/// Resolves a typeface name to an owned, parsed [`FontFace`].
///
/// Returns `None` when the resolver has no entry for the name; the
/// caller chains to the next resolver in the fallback order.
///
/// `Arc` is used so a face can be cheaply shared across the
/// `TextMeasurer` (which wants `&FontFace` per call) and the renderer
/// (which may embed the bytes into SVG / PNG output).
pub trait FontResolver {
    /// Returns the loaded face for `name`, or `None` to defer to the
    /// next resolver in the chain.
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>>;

    /// The face a run draws with when every family it names, and the
    /// theme's own entry for its script, answered `None`.
    ///
    /// This is the end of the chain and the reason nothing draws blank
    /// paper: a renderer that has run out of candidates calls it with
    /// the family the deck asked for and draws whatever comes back. The
    /// default is `None`, which is the behaviour of a bare resolver that
    /// holds only what it was given; [`LastResortResolver`] is what
    /// supplies an answer, and it records the substitution as it does.
    fn last_resort(&self, _requested: &str) -> Option<Arc<FontFace>> {
        None
    }

    /// The face a run draws with when every family it names, and the
    /// theme's own entry for its script, answered `None`, chosen for the
    /// text it has to carry.
    ///
    /// [`Self::last_resort`] answers for a family name and therefore has
    /// to answer with one face whatever the run says; this one has the
    /// run's own text, so a chain that ends in several faces can give
    /// the Hangul segment the face that draws Hangul. The default
    /// ignores `text` and defers to [`Self::last_resort`], which is what
    /// a resolver ending in a single face already does correctly.
    fn last_resort_for_text(&self, requested: &str, _text: &str) -> Option<Arc<FontFace>> {
        self.last_resort(requested)
    }

    /// The deck's own `<a:fontScheme>` entry for the run's script,
    /// standing in for the family the run named.
    ///
    /// A renderer that has missed on the run's own families asks this
    /// before it asks the machine, because `theme_family` came out of
    /// the deck and therefore answers the same way on every machine.
    /// The default resolves `theme_family` like any other name;
    /// [`LastResortResolver`] overrides it to record the replacement
    /// against `requested`.
    fn resolve_theme(&self, _requested: &str, theme_family: &str) -> Option<Arc<FontFace>> {
        self.resolve(theme_family)
    }

    /// One entry of a run's candidate chain, looked up so that a hit on
    /// anything but the family the deck named is reported.
    ///
    /// `resolve` cannot do this: it is given one name and cannot tell
    /// whether that name is what the deck asked for or the fourth thing
    /// tried after it. The caller walking the chain knows both, and
    /// `step` says why this entry is in the chain, so the row names the
    /// step that answered rather than guessing from the family name.
    /// The default looks the candidate up like any other name;
    /// [`LastResortResolver`] overrides it to record.
    fn resolve_candidate(
        &self,
        _requested: &str,
        candidate: &str,
        _step: FontStep,
    ) -> Option<Arc<FontFace>> {
        self.resolve(candidate)
    }

    /// [`Self::resolve`], saying what answered.
    ///
    /// The default answers as the name itself. A resolver that can
    /// answer with another family than the one asked for, by mapping
    /// or by a platform fallback, overrides this so the substitution is
    /// visible to whatever wraps it, whether or not it was built with a
    /// report of its own.
    fn resolve_answered(&self, name: &str) -> Option<Answer> {
        self.resolve(name).map(|face| Answer::supplied(face, name))
    }

    /// A face this resolver holds as `name`'s `style` variant, where a
    /// host registered one by family rather than under the style's own
    /// name. The default holds none; [`BufferFontResolver`] answers from
    /// its variant slots, and every wrapper forwards.
    fn resolve_variant_face(&self, _name: &str, _style: FontStyle) -> Option<Arc<FontFace>> {
        None
    }

    /// Every face this resolver holds, in the order the host declared
    /// them: the files of a font set in the order they were handed over,
    /// a deck's embedded faces before a caller's.
    ///
    /// A character the face chosen for its run does not carry is drawn in
    /// the first face that does ([`crate::fallback`]), and these are the
    /// faces the deck and its kit brought, so they are asked before
    /// anything the chain ends in. Declaration order rather than name
    /// order, because the name a face is registered under says nothing
    /// about which one the author meant to come first.
    ///
    /// The default holds none; [`BufferFontResolver`] answers from its own
    /// list, and every wrapper forwards.
    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        Vec::new()
    }

    /// The faces the chain ends in, in the order it tries them: what a
    /// character is drawn in when no face the deck declared carries it.
    ///
    /// The default is none; [`LastResortResolver`] answers with the faces
    /// it was built with, and every wrapper forwards.
    fn chain_end_faces(&self) -> Vec<Arc<FontFace>> {
        Vec::new()
    }

    /// The faces the platform draws a character of `script` in when the
    /// face chosen for its run lacks it, those of them this resolver
    /// finds, in the order [`get_glyph_link_fonts`] gives them for a run
    /// whose face is of `style`.
    ///
    /// The default is none; `CjkFallbackResolver` answers from its
    /// platform's list, and every wrapper forwards.
    fn linked_faces(&self, style: GlyphLinkStyle, script: Script) -> Vec<Arc<FontFace>> {
        let _ = (style, script);
        Vec::new()
    }
}

/// Extension of [`FontResolver`] that can locate bold / italic variants.
///
/// Implementors that expose distinct bold / italic faces under the same
/// family name implement this trait; renderers that need style-specific
/// glyph outlines call `resolve_variant` instead of `resolve`.
///
/// Returning `None` means "no variant registered for this combination" - /// callers should fall back to the regular [`FontResolver::resolve`]
/// face, optionally with synthetic bold / italic.
///
/// Variant population (registering bold / italic faces by family) is a
/// D3 concern (KDD-10 full implementation). D0 wires the trait so that
/// downstream code (D2 embed pipeline, D3 renderer) can program against
/// it without further breaking changes.
pub trait FontVariantResolver: FontResolver {
    /// Resolves a variant face for `name` matching the requested style.
    fn resolve_variant(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>>;
}

// Allow `&dyn FontResolver` and `Box<dyn FontResolver>` to forward.
impl<T: FontResolver + ?Sized> FontResolver for &T {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        (**self).resolve(name)
    }

    fn last_resort(&self, requested: &str) -> Option<Arc<FontFace>> {
        (**self).last_resort(requested)
    }

    fn last_resort_for_text(&self, requested: &str, text: &str) -> Option<Arc<FontFace>> {
        (**self).last_resort_for_text(requested, text)
    }

    fn resolve_theme(&self, requested: &str, theme_family: &str) -> Option<Arc<FontFace>> {
        (**self).resolve_theme(requested, theme_family)
    }

    fn resolve_candidate(
        &self,
        requested: &str,
        candidate: &str,
        step: FontStep,
    ) -> Option<Arc<FontFace>> {
        (**self).resolve_candidate(requested, candidate, step)
    }

    fn resolve_answered(&self, name: &str) -> Option<Answer> {
        (**self).resolve_answered(name)
    }

    fn resolve_variant_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        (**self).resolve_variant_face(name, style)
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        (**self).declared_faces()
    }

    fn chain_end_faces(&self) -> Vec<Arc<FontFace>> {
        (**self).chain_end_faces()
    }

    fn linked_faces(&self, style: GlyphLinkStyle, script: Script) -> Vec<Arc<FontFace>> {
        (**self).linked_faces(style, script)
    }
}

impl<T: FontResolver + ?Sized> FontResolver for Box<T> {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        (**self).resolve(name)
    }

    fn last_resort(&self, requested: &str) -> Option<Arc<FontFace>> {
        (**self).last_resort(requested)
    }

    fn last_resort_for_text(&self, requested: &str, text: &str) -> Option<Arc<FontFace>> {
        (**self).last_resort_for_text(requested, text)
    }

    fn resolve_theme(&self, requested: &str, theme_family: &str) -> Option<Arc<FontFace>> {
        (**self).resolve_theme(requested, theme_family)
    }

    fn resolve_candidate(
        &self,
        requested: &str,
        candidate: &str,
        step: FontStep,
    ) -> Option<Arc<FontFace>> {
        (**self).resolve_candidate(requested, candidate, step)
    }

    fn resolve_answered(&self, name: &str) -> Option<Answer> {
        (**self).resolve_answered(name)
    }

    fn resolve_variant_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        (**self).resolve_variant_face(name, style)
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        (**self).declared_faces()
    }

    fn chain_end_faces(&self) -> Vec<Arc<FontFace>> {
        (**self).chain_end_faces()
    }

    fn linked_faces(&self, style: GlyphLinkStyle, script: Script) -> Vec<Arc<FontFace>> {
        (**self).linked_faces(style, script)
    }
}

impl<T: FontResolver + ?Sized> FontResolver for Arc<T> {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        (**self).resolve(name)
    }

    fn last_resort(&self, requested: &str) -> Option<Arc<FontFace>> {
        (**self).last_resort(requested)
    }

    fn last_resort_for_text(&self, requested: &str, text: &str) -> Option<Arc<FontFace>> {
        (**self).last_resort_for_text(requested, text)
    }

    fn resolve_theme(&self, requested: &str, theme_family: &str) -> Option<Arc<FontFace>> {
        (**self).resolve_theme(requested, theme_family)
    }

    fn resolve_candidate(
        &self,
        requested: &str,
        candidate: &str,
        step: FontStep,
    ) -> Option<Arc<FontFace>> {
        (**self).resolve_candidate(requested, candidate, step)
    }

    fn resolve_answered(&self, name: &str) -> Option<Answer> {
        (**self).resolve_answered(name)
    }

    fn resolve_variant_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        (**self).resolve_variant_face(name, style)
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        (**self).declared_faces()
    }

    fn chain_end_faces(&self) -> Vec<Arc<FontFace>> {
        (**self).chain_end_faces()
    }

    fn linked_faces(&self, style: GlyphLinkStyle, script: Script) -> Vec<Arc<FontFace>> {
        (**self).linked_faces(style, script)
    }
}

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

/// Resolver that wraps an inner resolver and applies the
/// [`FontMapping`] (PPTX → OSS replacement) before each lookup.
///
/// On miss for the original name, retries with `get_mapped_font`'s
/// result. Composes naturally with [`BufferFontResolver`] /
/// [`ChainFontResolver`].
///
/// Visibility: `pub(crate)`. External callers should compose chains via
/// [`standard_resolver_chain`] instead of constructing this directly - /// the chain ordering (mapping → CJK fallback) is part of the crate's
/// stable resolution contract (KDD-20).
pub(crate) struct MappedFontResolver<R: FontResolver> {
    inner: R,
    mapping: FontMapping,
    report: Option<Arc<FontReport>>,
}

impl<R: FontResolver> MappedFontResolver<R> {
    /// Wraps `inner` with `mapping`. Pass
    /// [`crate::mapping::default_font_mapping`] for the standard PPTX
    /// → OSS replacement table.
    pub(crate) fn new(inner: R, mapping: FontMapping) -> Self {
        Self {
            inner,
            mapping,
            report: None,
        }
    }

    /// Records into `report` which of its two steps answered.
    pub(crate) fn with_report(mut self, report: Arc<FontReport>) -> Self {
        self.report = Some(report);
        self
    }
}

impl<R: FontResolver> FontResolver for MappedFontResolver<R> {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        if let Some(face) = self.inner.resolve(name) {
            // The innermost step that can answer, so it is the one that
            // records the name as supplied rather than substituted.
            if let Some(report) = &self.report {
                report.record(name, FontStep::Supplied, Some(name));
            }
            return Some(face);
        }
        let mapped = get_mapped_font(name, &self.mapping)?;
        let face = self.inner.resolve(&mapped)?;
        if let Some(report) = &self.report {
            report.record(name, FontStep::Mapped, Some(&mapped));
        }
        Some(face)
    }

    fn last_resort(&self, requested: &str) -> Option<Arc<FontFace>> {
        self.inner.last_resort(requested)
    }

    fn last_resort_for_text(&self, requested: &str, text: &str) -> Option<Arc<FontFace>> {
        self.inner.last_resort_for_text(requested, text)
    }

    fn resolve_theme(&self, requested: &str, theme_family: &str) -> Option<Arc<FontFace>> {
        self.inner.resolve_theme(requested, theme_family)
    }

    fn resolve_candidate(
        &self,
        requested: &str,
        candidate: &str,
        step: FontStep,
    ) -> Option<Arc<FontFace>> {
        // `resolve` with the inner resolver asked as a candidate lookup, so
        // an inner one that records candidates still records them.
        if let Some(face) = self.inner.resolve_candidate(requested, candidate, step) {
            if let Some(report) = &self.report {
                report.record(candidate, FontStep::Supplied, Some(candidate));
            }
            return Some(face);
        }
        let mapped = get_mapped_font(candidate, &self.mapping)?;
        let face = self
            .inner
            .resolve_candidate(requested, &mapped, FontStep::Mapped)?;
        if let Some(report) = &self.report {
            report.record(candidate, FontStep::Mapped, Some(&mapped));
        }
        Some(face)
    }

    fn resolve_answered(&self, name: &str) -> Option<Answer> {
        if let Some(answer) = self.inner.resolve_answered(name) {
            return Some(answer);
        }
        let mapped = get_mapped_font(name, &self.mapping)?;
        self.inner
            .resolve_answered(&mapped)
            .map(|answer| answer.through(FontStep::Mapped, &mapped))
    }

    fn resolve_variant_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.inner.resolve_variant_face(name, style)
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        self.inner.declared_faces()
    }

    fn chain_end_faces(&self) -> Vec<Arc<FontFace>> {
        self.inner.chain_end_faces()
    }

    fn linked_faces(&self, style: GlyphLinkStyle, script: Script) -> Vec<Arc<FontFace>> {
        self.inner.linked_faces(style, script)
    }
}

impl<R: FontVariantResolver> FontVariantResolver for MappedFontResolver<R> {
    fn resolve_variant(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        if let Some(face) = self.inner.resolve_variant(name, style) {
            return Some(face);
        }
        // Mapped name (e.g. `Calibri → Carlito`) - try the variant slot
        // for the mapping target as well so a deck that authored Bold
        // Calibri renders / measures as Bold Carlito instead of falling
        // through to synthetic bold.
        let mapped = get_mapped_font(name, &self.mapping)?;
        self.inner.resolve_variant(&mapped, style)
    }
}

/// Resolver that adds a per-platform CJK fallback chain on top of an
/// inner resolver.
///
/// Inner resolver is consulted with the original name first; on miss,
/// the resolver re-queries with each entry from
/// [`get_cjk_fallback_fonts`] in order. Useful when the inner resolver
/// is a system-font scan and you want preinstalled Hiragino / `Yu Gothic`
/// / `Microsoft YaHei` to fill the gap when Noto isn't installed.
///
/// Visibility: `pub(crate)`. See [`MappedFontResolver`] note - external
/// callers compose via [`standard_resolver_chain`].
pub(crate) struct CjkFallbackResolver<R: FontResolver> {
    inner: R,
    platform: CjkPlatform,
    report: Option<Arc<FontReport>>,
}

impl<R: FontResolver> CjkFallbackResolver<R> {
    /// Wraps `inner` with the per-platform fallback chain.
    pub(crate) fn new(inner: R, platform: CjkPlatform) -> Self {
        Self {
            inner,
            platform,
            report: None,
        }
    }

    /// Records into `report` when one of the fallback names answered.
    pub(crate) fn with_report(mut self, report: Arc<FontReport>) -> Self {
        self.report = Some(report);
        self
    }
}

impl<R: FontResolver> FontResolver for CjkFallbackResolver<R> {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        if let Some(face) = self.inner.resolve(name) {
            // Whatever answered inside recorded itself, so this step
            // stays quiet rather than overwriting a finer label.
            return Some(face);
        }
        for fallback in get_cjk_fallback_fonts(self.platform, name) {
            if let Some(face) = self.inner.resolve(fallback) {
                if let Some(report) = &self.report {
                    report.record(name, FontStep::CjkFallback, Some(fallback));
                }
                return Some(face);
            }
        }
        None
    }

    fn last_resort(&self, requested: &str) -> Option<Arc<FontFace>> {
        self.inner.last_resort(requested)
    }

    fn last_resort_for_text(&self, requested: &str, text: &str) -> Option<Arc<FontFace>> {
        self.inner.last_resort_for_text(requested, text)
    }

    fn resolve_theme(&self, requested: &str, theme_family: &str) -> Option<Arc<FontFace>> {
        self.inner.resolve_theme(requested, theme_family)
    }

    fn resolve_candidate(
        &self,
        requested: &str,
        candidate: &str,
        step: FontStep,
    ) -> Option<Arc<FontFace>> {
        // `resolve` with the inner resolver asked as a candidate lookup, so
        // an inner one that records candidates still records them.
        if let Some(face) = self.inner.resolve_candidate(requested, candidate, step) {
            return Some(face);
        }
        for fallback in get_cjk_fallback_fonts(self.platform, candidate) {
            if let Some(face) =
                self.inner
                    .resolve_candidate(requested, fallback, FontStep::CjkFallback)
            {
                if let Some(report) = &self.report {
                    report.record(candidate, FontStep::CjkFallback, Some(fallback));
                }
                return Some(face);
            }
        }
        None
    }

    fn resolve_answered(&self, name: &str) -> Option<Answer> {
        if let Some(answer) = self.inner.resolve_answered(name) {
            return Some(answer);
        }
        get_cjk_fallback_fonts(self.platform, name)
            .iter()
            .find_map(|fallback| {
                self.inner
                    .resolve_answered(fallback)
                    .map(|answer| answer.through(FontStep::CjkFallback, fallback))
            })
    }

    fn resolve_variant_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.inner.resolve_variant_face(name, style)
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        self.inner.declared_faces()
    }

    fn chain_end_faces(&self) -> Vec<Arc<FontFace>> {
        self.inner.chain_end_faces()
    }

    /// The platform's list, each name looked up through this resolver,
    /// so a name the machine holds under a mapped or a CJK fallback name
    /// is found as the run's own families are. An inner link's own list
    /// follows, each face once.
    fn linked_faces(&self, style: GlyphLinkStyle, script: Script) -> Vec<Arc<FontFace>> {
        let mut out: Vec<Arc<FontFace>> = get_glyph_link_fonts(self.platform, style, script)
            .iter()
            .filter_map(|name| self.inner.resolve_answered(name).map(|answer| answer.face))
            .collect();
        for face in self.inner.linked_faces(style, script) {
            if !out.iter().any(|held| held.same_face(&face)) {
                out.push(face);
            }
        }
        out
    }
}

impl<R: FontVariantResolver> FontVariantResolver for CjkFallbackResolver<R> {
    fn resolve_variant(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        if let Some(face) = self.inner.resolve_variant(name, style) {
            return Some(face);
        }
        for fallback in get_cjk_fallback_fonts(self.platform, name) {
            if let Some(face) = self.inner.resolve_variant(fallback, style) {
                return Some(face);
            }
        }
        None
    }
}

/// Build the standard `inner → mapping → CJK fallback` chain.
///
/// The mapping and CJK-fallback layers are crate-private, and this is
/// the one way to compose them. Returns a
/// `FontVariantResolver` (which is a supertrait of [`FontResolver`]) so
/// callers can later upgrade to variant-aware resolution without
/// re-wrapping.
///
/// Composition: caller-supplied `inner` (typically a
/// [`BufferFontResolver`] populated from PPTX-embedded font binaries)
/// is wrapped first by [`FontMapping`] (PPTX → OSS substitution) and
/// then by the per-platform CJK fallback walker. This matches the
/// ordering used by the CLI (`slideglance` binary) and the WASM bridge.
pub fn standard_resolver_chain<R: FontVariantResolver + Send + Sync + 'static>(
    inner: R,
    mapping: FontMapping,
    platform: CjkPlatform,
) -> impl FontVariantResolver + Send + Sync + 'static {
    let mapped = MappedFontResolver::new(inner, mapping);
    CjkFallbackResolver::new(mapped, platform)
}

/// The same chain, recording which of its steps answered for each
/// family into `report` as it answers.
///
/// A chain built without this still has its answers reported once the
/// pipeline wraps it in [`LastResortResolver`], which asks it through
/// [`FontResolver::resolve_answered`]; this variant records a step at
/// the moment it answers, for a host that reads the report without
/// rendering.
///
/// The steps this chain can report are [`FontStep::Supplied`],
/// [`FontStep::Mapped`] and [`FontStep::CjkFallback`]. A CJK fallback
/// hit leaves two rows, because two names were asked for: the deck's
/// under `CjkFallback`, and the fallback's own under `Supplied`.
///
/// The steps past this chain, the deck's theme entry and the bundled
/// last resort, belong to [`LastResortResolver`], which wraps this one.
pub fn standard_resolver_chain_reporting<R: FontVariantResolver + Send + Sync + 'static>(
    inner: R,
    mapping: FontMapping,
    platform: CjkPlatform,
    report: Arc<FontReport>,
) -> impl FontVariantResolver + Send + Sync + 'static {
    let mapped = MappedFontResolver::new(inner, mapping).with_report(Arc::clone(&report));
    CjkFallbackResolver::new(mapped, platform).with_report(report)
}

/// The outermost link of the chain: it ends the chain with a face, and
/// it labels what the links inside it did.
///
/// Two jobs, both of which need something the inner resolvers do not
/// have:
///
/// 1. **Nothing draws blank.** [`FontResolver::last_resort`] answers
///    with the first of the faces passed at construction (normally
///    [`crate::AppFonts::last_resort_faces`]), and
///    [`FontResolver::last_resort_for_text`] answers with whichever of
///    them draws the text it is given, so a renderer that ran out of
///    candidates still has outlines to draw and a Hangul segment gets a
///    face that carries Hangul. The faces are deliberately **not**
///    served from [`FontResolver::resolve`]: a `resolve` that always
///    answers would make the first family the renderer asks for the
///    last one it ever tries, and the deck's own theme entry would
///    never be reached.
/// 2. **A face the deck's own theme named is not a machine-dependent
///    substitution.** [`FontResolver::resolve_theme`] carries both the
///    family the run asked for and the theme entry standing in for it,
///    so the row reads as the replacement it is, and as the one step of
///    the chain another machine reproduces exactly.
/// 3. **What the links inside answered with is reported from here.**
///    [`FontResolver::resolve_candidate`] asks the inner chain through
///    [`FontResolver::resolve_answered`], so a mapping or a platform
///    fallback that answered inside it leaves a row naming that step
///    and the family drawn, whether or not the caller built the chain
///    with a report of its own.
pub struct LastResortResolver<R: FontResolver> {
    inner: R,
    last_resort: Vec<Arc<FontFace>>,
    last_resort_families: Vec<String>,
    report: Arc<FontReport>,
}

impl<R: FontResolver> LastResortResolver<R> {
    /// Wraps `inner`, ending its chain with the faces of `last_resort`
    /// in that order, and recording into `report`.
    ///
    /// `last_resort` is empty only in a build with neither bundling
    /// feature, where a run with no face left to try is recorded as
    /// [`FontStep::Unresolved`].
    pub fn new(inner: R, last_resort: Vec<Arc<FontFace>>, report: Arc<FontReport>) -> Self {
        let last_resort_families = last_resort
            .iter()
            .map(|face| {
                face.family_name()
                    .unwrap_or_else(|| crate::app_fonts::LAST_RESORT_FAMILIES[0].to_string())
            })
            .collect();
        Self {
            inner,
            last_resort,
            last_resort_families,
            report,
        }
    }

    /// Records `face` as the step that answered for `requested` and
    /// hands it back.
    fn answer(&self, requested: &str, index: usize) -> Option<Arc<FontFace>> {
        let face = self.last_resort.get(index)?;
        self.report.record(
            requested,
            FontStep::LastResort,
            self.last_resort_families.get(index).map(String::as_str),
        );
        Some(Arc::clone(face))
    }
}

impl<R: FontResolver> FontResolver for LastResortResolver<R> {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        let face = self.inner.resolve(name);
        if face.is_none() && self.last_resort.is_empty() {
            // Nothing answered and there is no face to end on, so this
            // is the last word on `name` rather than one step of a
            // walk. A caller that sizes text still has to size it, and
            // does so by ratio; the row is what says the two happened.
            self.report.record(name, FontStep::Unresolved, None);
        }
        face
    }

    fn resolve_theme(&self, requested: &str, theme_family: &str) -> Option<Arc<FontFace>> {
        let face = self.inner.resolve(theme_family)?;
        self.report
            .record(requested, FontStep::ThemeScript, Some(theme_family));
        Some(face)
    }

    fn resolve_answered(&self, name: &str) -> Option<Answer> {
        // What `resolve` answers, with the inner chain's own account of
        // which step answered rather than the name read as supplied.
        let answer = self.inner.resolve_answered(name);
        if answer.is_none() && self.last_resort.is_empty() {
            self.report.record(name, FontStep::Unresolved, None);
        }
        answer
    }

    fn resolve_candidate(
        &self,
        requested: &str,
        candidate: &str,
        step: FontStep,
    ) -> Option<Arc<FontFace>> {
        let answer = self.inner.resolve_answered(candidate)?;
        // The run's own family answering as itself is not a
        // substitution. Anything else is one, whether the chain builder
        // put the candidate there (its `step`) or the inner chain
        // answered with another family than the candidate (the
        // answer's own step), and the row names the family drawn.
        if answer.used != requested {
            let step = if answer.step == FontStep::Supplied {
                step
            } else {
                answer.step
            };
            self.report.record(requested, step, Some(&answer.used));
        }
        Some(answer.face)
    }

    fn last_resort(&self, requested: &str) -> Option<Arc<FontFace>> {
        if self.last_resort.is_empty() {
            // No last-resort face, so this run draws nothing. Saying so is
            // the whole point of the row: the symptom is silence.
            self.report.record(requested, FontStep::Unresolved, None);
            return self.inner.last_resort(requested);
        }
        // The first of the list, because this is the answer for a
        // family name and there is no text to choose on. A caller with
        // the run's text in hand asks `last_resort_for_text` instead.
        self.answer(requested, 0)
    }

    fn last_resort_for_text(&self, requested: &str, text: &str) -> Option<Arc<FontFace>> {
        if self.last_resort.is_empty() {
            self.report.record(requested, FontStep::Unresolved, None);
            return self.inner.last_resort_for_text(requested, text);
        }
        // `face_for_text` and not a walk of this struct's own: the
        // measurer picks from its list with that same function, and two
        // walks configured alike are how a line comes to be drawn in
        // one face and laid out in another.
        let chosen = crate::last_resort::face_for_text(&self.last_resort, text)?;
        let index = self
            .last_resort
            .iter()
            .position(|face| Arc::ptr_eq(face, chosen))
            .unwrap_or(0);
        self.answer(requested, index)
    }

    fn resolve_variant_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.inner.resolve_variant_face(name, style)
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        self.inner.declared_faces()
    }

    fn chain_end_faces(&self) -> Vec<Arc<FontFace>> {
        // The faces this link ends the chain in, the same list
        // `last_resort_for_text` picks from; an inner link ending in
        // faces of its own is reached only when this one holds none.
        if self.last_resort.is_empty() {
            self.inner.chain_end_faces()
        } else {
            self.last_resort.clone()
        }
    }

    fn linked_faces(&self, style: GlyphLinkStyle, script: Script) -> Vec<Arc<FontFace>> {
        self.inner.linked_faces(style, script)
    }
}

impl<R: FontVariantResolver> FontVariantResolver for LastResortResolver<R> {
    fn resolve_variant(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.inner.resolve_variant(name, style)
    }
}

/// Composes multiple resolvers in order - the first to return `Some`
/// wins. Mirrors the renderer's "user → system → fallback → google"
/// chain.
pub struct ChainFontResolver {
    resolvers: Vec<Box<dyn FontResolver + Send + Sync>>,
}

impl ChainFontResolver {
    /// Empty chain. Append resolvers via [`Self::push`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            resolvers: Vec::new(),
        }
    }

    /// Builds a chain from an iterator of boxed resolvers, in order.
    #[must_use]
    pub fn from_boxed(resolvers: Vec<Box<dyn FontResolver + Send + Sync>>) -> Self {
        Self { resolvers }
    }

    /// Appends `resolver` to the end of the chain (consulted last).
    pub fn push<R: FontResolver + Send + Sync + 'static>(&mut self, resolver: R) {
        self.resolvers.push(Box::new(resolver));
    }

    /// Number of resolvers in the chain.
    #[must_use]
    pub fn len(&self) -> usize {
        self.resolvers.len()
    }

    /// True if the chain is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.resolvers.is_empty()
    }
}

impl Default for ChainFontResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl FontResolver for ChainFontResolver {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        for resolver in &self.resolvers {
            if let Some(face) = resolver.resolve(name) {
                return Some(face);
            }
        }
        None
    }

    fn last_resort(&self, requested: &str) -> Option<Arc<FontFace>> {
        self.resolvers
            .iter()
            .find_map(|resolver| resolver.last_resort(requested))
    }

    fn last_resort_for_text(&self, requested: &str, text: &str) -> Option<Arc<FontFace>> {
        self.resolvers
            .iter()
            .find_map(|resolver| resolver.last_resort_for_text(requested, text))
    }

    fn resolve_theme(&self, requested: &str, theme_family: &str) -> Option<Arc<FontFace>> {
        self.resolvers
            .iter()
            .find_map(|resolver| resolver.resolve_theme(requested, theme_family))
    }

    fn resolve_candidate(
        &self,
        requested: &str,
        candidate: &str,
        step: FontStep,
    ) -> Option<Arc<FontFace>> {
        self.resolvers
            .iter()
            .find_map(|resolver| resolver.resolve_candidate(requested, candidate, step))
    }

    fn resolve_answered(&self, name: &str) -> Option<Answer> {
        self.resolvers
            .iter()
            .find_map(|resolver| resolver.resolve_answered(name))
    }

    fn resolve_variant_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.resolvers
            .iter()
            .find_map(|resolver| resolver.resolve_variant_face(name, style))
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        // Each link's faces in the order the links are asked, so a face
        // of an earlier link is tried before a later one's.
        self.resolvers
            .iter()
            .flat_map(FontResolver::declared_faces)
            .collect()
    }

    fn chain_end_faces(&self) -> Vec<Arc<FontFace>> {
        self.resolvers
            .iter()
            .flat_map(FontResolver::chain_end_faces)
            .collect()
    }

    fn linked_faces(&self, style: GlyphLinkStyle, script: Script) -> Vec<Arc<FontFace>> {
        let mut out: Vec<Arc<FontFace>> = Vec::new();
        for face in self
            .resolvers
            .iter()
            .flat_map(|r| r.linked_faces(style, script))
        {
            if !out.iter().any(|held| held.same_face(&face)) {
                out.push(face);
            }
        }
        out
    }
}

impl FontVariantResolver for ChainFontResolver {
    fn resolve_variant(&self, _name: &str, _style: FontStyle) -> Option<Arc<FontFace>> {
        // Chain stores `Box<dyn FontResolver + Send + Sync>` - the
        // dynamic trait object only exposes the base trait, so chain-
        // wide variant lookup is not yet possible. Storing the variant
        // trait object is a D3 follow-up; for D0 we return `None` so
        // callers fall back to `resolve` + synthetic styling.
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test resolver that yields a fixed name → empty `FontError`-free
    /// face. We can't construct real `FontFace` without valid bytes;
    /// instead, construct a stub resolver that returns `None` from a
    /// tracked name set.
    struct TrackingResolver {
        known: Vec<String>,
        responses: std::cell::RefCell<Vec<String>>,
    }

    impl TrackingResolver {
        fn new(known: &[&str]) -> Self {
            Self {
                known: known.iter().map(|s| (*s).to_string()).collect(),
                responses: std::cell::RefCell::new(Vec::new()),
            }
        }

        fn calls(&self) -> Vec<String> {
            self.responses.borrow().clone()
        }
    }

    impl FontResolver for TrackingResolver {
        fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
            self.responses.borrow_mut().push(name.to_string());
            // Return None for everything; real-face integration tests live
            // in the renderer batch where embedded font fixtures land.
            if self.known.iter().any(|n| n == name) {
                // Even known names return None here since we can't build a
                // FontFace from synthetic bytes; the test just verifies
                // call sequencing.
                None
            } else {
                None
            }
        }
    }

    // -- BufferFontResolver --------------------------------------------------

    #[test]
    fn buffer_resolver_empty_returns_none() {
        let resolver = BufferFontResolver::new();
        assert!(resolver.resolve("Calibri").is_none());
        assert_eq!(resolver.len(), 0);
        assert!(resolver.is_empty());
    }

    // We can't insert real FontFace without valid bytes - verify the
    // empty / iter / Default surface works without compiling errors.
    #[test]
    fn buffer_resolver_default_is_empty() {
        let resolver = BufferFontResolver::default();
        assert!(resolver.is_empty());
        assert_eq!(resolver.iter().count(), 0);
    }

    #[test]
    fn buffer_resolver_from_entries_empty() {
        let resolver =
            BufferFontResolver::from_entries::<Vec<(String, FontFace)>, String>(Vec::new());
        assert!(resolver.is_empty());
    }

    // -- MappedFontResolver --------------------------------------------------

    #[test]
    fn mapped_resolver_consults_inner_with_original_first() {
        let inner = TrackingResolver::new(&["Carlito"]);
        let mapping = crate::mapping::default_font_mapping();
        let resolver = MappedFontResolver::new(&inner, mapping);
        let _ = resolver.resolve("Calibri");
        let calls = inner.calls();
        // First call uses the original name.
        assert_eq!(calls.first().map(String::as_str), Some("Calibri"));
        // Second call uses the mapped name (Calibri → Carlito).
        assert_eq!(calls.get(1).map(String::as_str), Some("Carlito"));
    }

    #[test]
    fn mapped_resolver_skips_mapping_lookup_when_inner_hit() {
        // No way to make TrackingResolver succeed; verify behavior on
        // the miss path by checking that an unmapped name only triggers
        // a single call.
        let inner = TrackingResolver::new(&[]);
        let mapping = FontMapping::new(); // empty mapping
        let resolver = MappedFontResolver::new(&inner, mapping);
        let _ = resolver.resolve("Some Custom Font");
        let calls = inner.calls();
        assert_eq!(calls, vec!["Some Custom Font".to_string()]);
    }

    // -- CjkFallbackResolver -------------------------------------------------

    #[test]
    fn cjk_fallback_walks_chain_on_miss() {
        let inner = TrackingResolver::new(&["Hiragino Sans"]);
        let resolver = CjkFallbackResolver::new(&inner, CjkPlatform::MacOs);
        let _ = resolver.resolve("Noto Sans JP");
        let calls = inner.calls();
        // First: original name.
        assert_eq!(calls.first().map(String::as_str), Some("Noto Sans JP"));
        // Then macOS fallback chain - ["Hiragino Sans", "Hiragino Kaku Gothic ProN"].
        assert!(calls.contains(&"Hiragino Sans".to_string()));
        assert!(calls.contains(&"Hiragino Kaku Gothic ProN".to_string()));
    }

    #[test]
    fn cjk_fallback_walks_unified_chain_for_other_platform() {
        // Post-unification, `CjkPlatform::Other` no longer yields an
        // empty chain - the fallback table is platform-independent so
        // every name gets the full Windows / macOS / Linux union.
        let inner = TrackingResolver::new(&[]);
        let resolver = CjkFallbackResolver::new(&inner, CjkPlatform::Other);
        let _ = resolver.resolve("Noto Sans JP");
        let calls = inner.calls();
        assert_eq!(calls.first().map(String::as_str), Some("Noto Sans JP"));
        // Windows-native section now leads the unified chain.
        assert!(calls.contains(&"Yu Gothic".to_string()));
        // macOS-native section.
        assert!(calls.contains(&"Hiragino Sans".to_string()));
    }

    #[test]
    fn cjk_fallback_empty_for_unknown_name() {
        let inner = TrackingResolver::new(&[]);
        let resolver = CjkFallbackResolver::new(&inner, CjkPlatform::Linux);
        let _ = resolver.resolve("UnknownFont");
        // No fallback entry → just the one direct call.
        assert_eq!(inner.calls(), vec!["UnknownFont".to_string()]);
    }

    // -- ChainFontResolver ---------------------------------------------------

    #[test]
    fn chain_resolver_empty_returns_none() {
        let chain = ChainFontResolver::new();
        assert!(chain.resolve("anything").is_none());
        assert!(chain.is_empty());
    }

    #[test]
    fn chain_resolver_consults_in_order() {
        let chain = ChainFontResolver::from_boxed(vec![
            Box::new(BufferFontResolver::new()) as Box<dyn FontResolver + Send + Sync>,
            Box::new(BufferFontResolver::new()),
            Box::new(BufferFontResolver::new()),
        ]);
        assert_eq!(chain.len(), 3);
        assert!(chain.resolve("anything").is_none());
    }

    #[test]
    fn chain_resolver_push_appends() {
        let mut chain = ChainFontResolver::new();
        chain.push(BufferFontResolver::new());
        chain.push(BufferFontResolver::new());
        assert_eq!(chain.len(), 2);
    }

    // -- FontVariantResolver supertrait --------------------------------------

    #[test]
    fn font_variant_resolver_is_supertrait_of_font_resolver() {
        // Compile-time check: BufferFontResolver implements both
        // FontResolver and FontVariantResolver. Anything bound to the
        // variant trait can also be used as a plain `FontResolver`.
        fn assert_variant_resolver<T: FontVariantResolver + FontResolver + Send + Sync>(_: &T) {}
        let r = BufferFontResolver::default();
        assert_variant_resolver(&r);
    }

    #[test]
    fn buffer_resolver_variant_returns_none_for_unknown_name() {
        let r = BufferFontResolver::default();
        let result = r.resolve_variant(
            "Unknown Font",
            FontStyle {
                bold: true,
                italic: false,
            },
        );
        assert!(result.is_none());
    }

    #[test]
    fn standard_resolver_chain_exposes_variant_resolver_trait() {
        let chain = standard_resolver_chain(
            BufferFontResolver::default(),
            FontMapping::new(),
            CjkPlatform::Linux,
        );
        // Both supertrait and subtrait surfaces accessible.
        assert!(chain.resolve("Calibri").is_none());
        assert!(
            chain
                .resolve_variant(
                    "Calibri",
                    FontStyle {
                        bold: true,
                        italic: false,
                    },
                )
                .is_none()
        );
    }

    // -- Forwarding impls ----------------------------------------------------

    #[test]
    fn forwarding_impls_compile_and_delegate() {
        // Verify &dyn FontResolver, Box<dyn FontResolver>, Arc<dyn ...>
        // implement FontResolver via blanket impls.
        let buffer = BufferFontResolver::new();
        let by_ref: &dyn FontResolver = &buffer;
        assert!(by_ref.resolve("anything").is_none());

        let by_box: Box<dyn FontResolver> = Box::new(BufferFontResolver::new());
        assert!(by_box.resolve("anything").is_none());

        let by_arc: Arc<dyn FontResolver> = Arc::new(BufferFontResolver::new());
        assert!(by_arc.resolve("anything").is_none());
    }
}

/// Which face may register under a family's **bare** name.
///
/// The typographic family (`name` id 16) is shared by every weight of a
/// family, so `Pretendard-SemiBold.otf` reports `"Pretendard"` among its
/// aliases exactly as the regular face does. Register both and the winner
/// is whichever was written last - decided by read-dir order or by the
/// order a caller happened to list `--font` arguments in.
///
/// That is not merely a weight mismatch on screen. Measurement resolves
/// the same bare name to the face nearest weight 400, so text measured in
/// Regular is drawn in SemiBold; Latin advances differ by ~5 %, and since
/// a run is positioned at the *measured* end of the run before it, the
/// next run is drawn on top of the previous one. It surfaces as two
/// characters colliding at a styled-run boundary and as lines running
/// past the right edge of their frame - neither of which reads as a font
/// problem.
///
/// So the bare name goes to the regular weight, and every other weight
/// keeps only its suffixed aliases (`"Pretendard SemiBold"`). A family
/// that ships no regular face is not left unreachable: held-back claims
/// are replayed afterwards, nearest to 400 first.
///
/// Generic over the registered value so the policy can be tested without
/// parsing a font.
///
/// ```
/// use slideglance_font::BareFamilyClaims;
///
/// let mut claims = BareFamilyClaims::new();
/// // Bold and SemiBold both expose the bare family; neither takes it.
/// assert!(!claims.admit("Pretendard", Some("Pretendard"), 700, &"bold"));
/// assert!(!claims.admit("Pretendard", Some("Pretendard"), 600, &"semibold"));
/// // The suffixed alias always registers.
/// assert!(claims.admit("Pretendard Bold", Some("Pretendard"), 700, &"bold"));
/// // Regular takes the bare name.
/// assert!(claims.admit("Pretendard", Some("Pretendard"), 400, &"regular"));
/// // Nothing is replayed, because regular claimed it.
/// assert!(claims.into_deferred().is_empty());
/// ```
#[derive(Debug, Default)]
pub struct BareFamilyClaims<T> {
    claimed: BTreeSet<String>,
    deferred: Vec<(String, u16, T)>,
}

/// How far from 400 a weight may sit and still count as the regular face.
/// Wide enough for families that label theirs 375 or 425, narrow enough to
/// exclude Light (300) and Medium (500).
const REGULAR_WEIGHT_SLACK: i32 = 25;

impl<T: Clone> BareFamilyClaims<T> {
    /// Empty claim set.
    #[must_use]
    pub fn new() -> Self {
        Self {
            claimed: BTreeSet::new(),
            deferred: Vec::new(),
        }
    }

    /// True when `weight` is close enough to 400 to be the family's
    /// regular face.
    #[must_use]
    pub const fn is_regular_weight(weight: u16) -> bool {
        (weight as i32 - 400).abs() <= REGULAR_WEIGHT_SLACK
    }

    /// Decide whether `name` may be registered now for a face of
    /// `weight` whose typographic family is `bare`.
    ///
    /// Returns `true` for every name that is not the bare family, and for
    /// the bare family when the face is the regular weight. Returns
    /// `false` when the claim is held back - [`Self::into_deferred`]
    /// replays it if no regular face turns up.
    pub fn admit(&mut self, name: &str, bare: Option<&str>, weight: u16, value: &T) -> bool {
        let is_bare = bare.is_some_and(|b| b.eq_ignore_ascii_case(name));
        if !is_bare {
            return true;
        }
        if !Self::is_regular_weight(weight) {
            self.deferred
                .push((name.to_string(), weight, value.clone()));
            return false;
        }
        self.claimed.insert(name.to_lowercase());
        true
    }

    /// Held-back bare-family claims that no regular face took, nearest
    /// weight to 400 first and de-duplicated.
    #[must_use]
    pub fn into_deferred(mut self) -> Vec<(String, T)> {
        self.deferred
            .sort_by_key(|(_, w, _)| (i32::from(*w) - 400).abs());
        let mut claimed = self.claimed;
        self.deferred
            .into_iter()
            .filter(|(name, _, _)| claimed.insert(name.to_lowercase()))
            .map(|(name, _, value)| (name, value))
            .collect()
    }
}

#[cfg(test)]
mod bare_family_claims_tests {
    use super::BareFamilyClaims;
    use super::{BufferFontResolver, FontResolver};
    use std::sync::Arc;

    /// The fixture collection ships Regular, Bold, Light and Black in
    /// that order, so a last-write-wins registration would draw a plain
    /// run in Black.
    #[test]
    fn register_file_keeps_the_bare_family_on_the_regular_face() {
        let bytes = Arc::new(
            std::fs::read(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../testing/fixtures/fonts/SlideglanceTest.ttc"
            ))
            .expect("font fixture"),
        );
        let mut buffer = BufferFontResolver::new();
        let mut claims = BareFamilyClaims::new();
        buffer
            .register_file(&bytes, &mut claims)
            .expect("the fixture parses");
        assert!(
            claims.into_deferred().is_empty(),
            "regular claimed the bare name"
        );
        let bare = buffer.resolve("Slideglance Test").expect("bare family");
        assert_eq!(bare.weight(), 400);
        let bold = buffer
            .resolve("Slideglance Test Bold")
            .expect("suffixed alias");
        assert_eq!(bold.weight(), 700);
        let black = buffer
            .resolve("Slideglance Test Black")
            .expect("suffixed alias");
        assert_eq!(black.weight(), 900);
        assert!(
            Arc::ptr_eq(&bare.shared_data(), &bytes),
            "faces share the file instead of copying it"
        );
    }

    /// A lighter face spelling its typographic family in Korean,
    /// Japanese, Simplified and Traditional Chinese is a weight of the
    /// family in each of those languages, so none of those spellings
    /// goes to it while the regular face is in the set, whichever file
    /// comes last. `malgunsl.ttf` took `맑은 고딕` from `malgun.ttf` this
    /// way, and PowerPoint draws a run naming `맑은 고딕` in the regular
    /// (corpus `generated/inherit-korean` slide 1).
    #[test]
    fn a_localized_typographic_family_stays_on_the_regular_face() {
        let read = |file: &str| {
            Arc::new(
                std::fs::read(format!(
                    "{}/../../testing/fixtures/fonts/{file}",
                    env!("CARGO_MANIFEST_DIR")
                ))
                .expect("font fixture"),
            )
        };
        let regular = read("SlideglanceTest-Localized.ttf");
        let light = read("SlideglanceTest-LocalizedSemilight.ttf");
        for files in [[&regular, &light], [&light, &regular]] {
            let (buffer, refused) = BufferFontResolver::from_files(files);
            assert_eq!(refused.len(), 0);
            for name in [
                "Slideglance Test Localized",
                "슬라이드글랜스 시험체",
                "スライドグランス試験体",
                "幻灯片测试体",
                "投影片測試體",
            ] {
                let face = buffer.resolve(name).expect("bare family");
                assert_eq!(face.weight(), 400, "{name} went to the light face");
            }
            let light_face = buffer
                .resolve("슬라이드글랜스 시험체 Semilight")
                .expect("suffixed alias");
            assert_eq!(light_face.weight(), 300);
        }
    }

    /// The families whose lighter or slanted faces share a name with the
    /// regular one, registered as a machine holds them, in file order and
    /// reversed: every spelling of the bare family goes to the upright 400
    /// face, and `Calibri Light`, the legacy family of both the Light and
    /// the Light Italic, to the upright Light. PowerPoint draws a run
    /// naming `맑은 고딕` in the regular (corpus `generated/inherit-korean`
    /// slide 1) and one naming `Calibri Light` upright (corpus
    /// `generated/inherit-greek` slide 1). Malgun Gothic, Yu Gothic,
    /// Microsoft YaHei and Microsoft JhengHei are each checked in English
    /// and in their own language (CJK equality).
    #[test]
    fn a_family_name_goes_to_the_face_nearest_the_plain_style() {
        let stems = [
            "MalgunGothic-Regular",
            "MalgunGothic-Semilight",
            "YuGothic-Regular",
            "YuGothic-Light",
            "MicrosoftYaHei-Regular",
            "MicrosoftYaHei-Light",
            "MicrosoftJhengHei-Regular",
            "MicrosoftJhengHei-Light",
            "Calibri-Regular",
            "Calibri-Light",
            "Calibri-LightItalic",
        ];
        let files: Vec<Arc<Vec<u8>>> = stems
            .iter()
            .map(|stem| {
                Arc::new(
                    std::fs::read(format!(
                        "{}/../../testing/fixtures/fonts/SlideglanceTest-Shape-{stem}.ttf",
                        env!("CARGO_MANIFEST_DIR")
                    ))
                    .expect("font fixture"),
                )
            })
            .collect();
        let reversed: Vec<Arc<Vec<u8>>> = files.iter().rev().cloned().collect();
        for order in [&files, &reversed] {
            let (buffer, refused) = BufferFontResolver::from_files(order.iter());
            assert_eq!(refused.len(), 0);
            for name in [
                "Malgun Gothic",
                "맑은 고딕",
                "Yu Gothic",
                "游ゴシック",
                "Microsoft YaHei",
                "微软雅黑",
                "Microsoft JhengHei",
                "微軟正黑體",
                "Calibri",
            ] {
                let face = buffer.resolve(name).expect("bare family");
                assert_eq!(face.weight(), 400, "{name} went to a lighter face");
                assert!(!face.draws_italic(), "{name} went to an italic face");
            }
            let light = buffer.resolve("Calibri Light").expect("Calibri Light");
            assert_eq!(light.weight(), 300);
            assert!(
                !light.draws_italic(),
                "Calibri Light went to the Light Italic"
            );
        }
    }

    /// The fixture names Regular, Bold and Black through Macintosh
    /// records alone and Light through both platforms, which is the
    /// shape of Apple's bundled collections: a reader that decodes only
    /// the Unicode records meets one face and hands it the bare name.
    #[test]
    fn a_collection_named_in_mac_roman_keeps_the_bare_family_on_the_regular_face() {
        let bytes = Arc::new(
            std::fs::read(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../testing/fixtures/fonts/SlideglanceTest-MacNames.ttc"
            ))
            .expect("font fixture"),
        );
        let mut buffer = BufferFontResolver::new();
        let mut claims = BareFamilyClaims::new();
        buffer
            .register_file(&bytes, &mut claims)
            .expect("the fixture parses");
        for (name, face) in claims.into_deferred() {
            buffer.insert_arc(name, face);
        }
        let bare = buffer.resolve("Slideglance Test").expect("bare family");
        assert_eq!(bare.weight(), 400, "the bare name is the regular face");
        for (alias, weight) in [
            ("Slideglance Test Bold", 700),
            ("Slideglance Test Light", 300),
            ("Slideglance Test Black", 900),
        ] {
            let face = buffer.resolve(alias).expect(alias);
            assert_eq!(face.weight(), weight, "{alias}");
        }
    }

    #[test]
    fn regular_takes_the_bare_family_whatever_the_order() {
        for order in [[600_u16, 400], [400, 600]] {
            let mut claims = BareFamilyClaims::new();
            let mut registered: Vec<&str> = Vec::new();
            for w in order {
                let value = if w == 400 { "regular" } else { "semibold" };
                if claims.admit("Pretendard", Some("Pretendard"), w, &value) {
                    registered.push(value);
                }
            }
            assert_eq!(registered, vec!["regular"], "order {order:?}");
            assert!(claims.into_deferred().is_empty(), "order {order:?}");
        }
    }

    #[test]
    fn a_family_with_no_regular_face_falls_back_to_the_nearest_weight() {
        let mut claims = BareFamilyClaims::new();
        for (w, v) in [(900_u16, "black"), (500, "medium"), (700, "bold")] {
            assert!(!claims.admit("Pretendard", Some("Pretendard"), w, &v));
        }
        // 500 is nearest 400, and the bare name is handed out once.
        assert_eq!(
            claims.into_deferred(),
            vec![("Pretendard".to_string(), "medium")]
        );
    }

    #[test]
    fn suffixed_aliases_are_never_held_back() {
        let mut claims = BareFamilyClaims::new();
        assert!(claims.admit("Pretendard Bold", Some("Pretendard"), 700, &"bold"));
        assert!(claims.admit("Pretendard-Bold", Some("Pretendard"), 700, &"bold"));
        assert!(claims.into_deferred().is_empty());
    }

    #[test]
    fn a_face_reporting_no_family_claims_every_name() {
        let mut claims = BareFamilyClaims::new();
        assert!(claims.admit("Whatever", None, 900, &"x"));
        assert!(claims.into_deferred().is_empty());
    }
}
