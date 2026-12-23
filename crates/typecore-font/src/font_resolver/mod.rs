// OOXML / OpenType identifiers are mixed-case proper nouns rather
// than code identifiers - same rationale as `mapping.rs`.
#![allow(clippy::doc_markdown)]

//! Font resolution: typeface name → loaded [`FontFace`].
//!
//! The renderer asks "give me the bytes for `Calibri`" and the
//! resolver walks the chain:
//!
//! 1. The faces handed in ([`BufferFontResolver`], and
//!    [`crate::DocumentFontResolver`] for a deck): the deck's own embedded
//!    faces and its `fonts/` folder, the faces installed on the machine
//!    where the host turns them on (for a family the deck names alone,
//!    [`FontResolver::resolve_added`]), then the app font set.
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
//! With the installed faces off, no step reads anything off the machine,
//! so every render is reproducible on any machine and in WASM given the
//! same faces. With them on, only the families the deck names may answer
//! differently on another machine, and [`crate::FontReport`] names each
//! one ([`FontStep::Installed`]) with its file, as it names the step every
//! other family took.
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

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::app_fonts::WaitingFace;
use crate::cjk_fallback::{
    CjkPlatform, GlyphLinkStyle, get_cjk_fallback_fonts, get_glyph_link_fonts,
};
use crate::font_report::{FontReport, FontStep};
use crate::lazy::FaceList;
use crate::mapping::{FontMapping, get_mapped_font};
use crate::opentype::{FontError, FontFace};
use crate::text_measure::Script;
use crate::text_measurer::FontStyle;

mod bare_family;
mod blanket;
mod buffer;
mod chain;
mod chosen;
mod cjk;
mod last_resort;
mod mapped;

pub use bare_family::*;
pub use buffer::*;
pub use chain::*;
pub use chosen::*;
pub use cjk::*;
pub use last_resort::*;
pub(crate) use mapped::*;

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
    pub(crate) fn supplied(face: Arc<FontFace>, name: &str) -> Self {
        Self {
            face,
            step: FontStep::Supplied,
            used: name.to_owned(),
        }
    }

    /// The name resolving as itself in a face installed on the machine.
    pub(crate) fn installed(face: Arc<FontFace>, name: &str) -> Self {
        Self {
            face,
            step: FontStep::Installed,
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

    /// [`Self::resolve`] for a name the chain put in place of the one the
    /// deck named: a mapping target, a platform fallback, one of
    /// PowerPoint's substitutes, a glyph-link entry.
    ///
    /// The faces installed on the machine answer only the families the
    /// deck names ([`crate::DocumentFontResolver`]); a substitute is taken
    /// from the deck's own faces and the app set, so what a family the
    /// deck's faces, the machine and the app set all lack is drawn in is
    /// the same on every machine. The default answers as [`Self::resolve`],
    /// and every wrapper forwards, recording what its `resolve` records.
    fn resolve_added(&self, name: &str) -> Option<Arc<FontFace>> {
        self.resolve(name)
    }

    /// [`Self::resolve_answered`] for a name the chain added, as
    /// [`Self::resolve_added`] is [`Self::resolve`] for one. The default
    /// answers as [`Self::resolve_answered`].
    fn resolve_added_answered(&self, name: &str) -> Option<Answer> {
        self.resolve_answered(name)
    }

    /// A face this resolver holds as `name`'s `style` variant, where a
    /// host registered one by family rather than under the style's own
    /// name. The default holds none; [`BufferFontResolver`] answers from
    /// its variant slots, and every wrapper forwards.
    fn resolve_variant_face(&self, _name: &str, _style: FontStyle) -> Option<Arc<FontFace>> {
        None
    }

    /// [`Self::resolve_variant_face`] for a name the chain or the renderer
    /// added ([`Self::resolve_added`]). The default answers as
    /// [`Self::resolve_variant_face`], and every wrapper forwards.
    fn resolve_variant_face_added(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.resolve_variant_face(name, style)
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

    /// The faces the chain ends in, in the order it tries them: what a character is drawn in
    /// when no face the deck declared carries it. A list that looks an entry up when a walk
    /// asks for it ([`FaceList`]), so the files after the face that carries the character are
    /// not read.
    ///
    /// The default is none; [`LastResortResolver`] answers with the list it was built with,
    /// and every wrapper forwards.
    fn chain_end(&self) -> Option<&FaceList> {
        None
    }

    /// The face the chain would end in for `text`, characters none of
    /// [`chain_end`](Self::chain_end) carries, when its file has not arrived: the
    /// chain-end face of the script of the text's first character, or the first chain-end face
    /// not arrived when no face is that script's. The text waits for it rather than drawing
    /// `.notdef` (viewer.md D11), and only that face's file is asked for.
    ///
    /// The default is none; [`LastResortResolver`] answers from the files it was told wait
    /// ([`LastResortResolver::waiting_for`]), and every wrapper forwards.
    fn chain_end_waiting(&self, _text: &str) -> Option<WaitingFace> {
        None
    }

    /// The names of the faces the platform draws a character of `script` in when the face
    /// chosen for its run lacks it, in the order [`get_glyph_link_fonts`] gives them for a run
    /// whose face is of `style`. Each name is looked up by [`Self::resolve_linked`] when a
    /// walk gets to it.
    ///
    /// The default is none; `CjkFallbackResolver` answers from its platform's list, and every
    /// wrapper forwards.
    fn linked_names(&self, style: GlyphLinkStyle, script: Script) -> Vec<&'static str> {
        let _ = (style, script);
        Vec::new()
    }

    /// The face of a name [`Self::linked_names`] gave, found as a name the chain added is
    /// ([`Self::resolve_added`]), so a name the machine holds under a mapped or a CJK fallback
    /// name is found as the run's own families are.
    fn resolve_linked(&self, name: &str) -> Option<Arc<FontFace>> {
        self.resolve_added(name)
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

    /// [`Self::resolve_variant`] for a name the chain added
    /// ([`FontResolver::resolve_added`]). The default answers as
    /// [`Self::resolve_variant`].
    fn resolve_variant_added(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.resolve_variant(name, style)
    }
}

/// Whether a candidate the chain builder put in a run's chain under `step`
/// is a family the deck itself names (the run's own typeface, the theme's
/// entry for its script, a later family of an SVG picture's own list)
/// rather than one the chain added in its place.
pub(crate) fn names_own_family(step: FontStep) -> bool {
    matches!(
        step,
        FontStep::Supplied | FontStep::Installed | FontStep::ThemeScript | FontStep::Listed
    )
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod bare_family_claims_tests;
