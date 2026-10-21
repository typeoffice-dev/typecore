//! The first link of the chain a deck is measured and drawn with, and what a build read of
//! the faces installed on the machine.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use super::{AppFonts, AppLookup};
use crate::font_report::{FontReport, FontStep};
#[cfg(not(target_arch = "wasm32"))]
use crate::font_resolver::normalize_font_name;
use crate::font_resolver::{
    Answer, BufferFontResolver, FontResolver, FontVariantResolver, names_own_family,
};
#[cfg(not(target_arch = "wasm32"))]
use crate::installed::InstalledIndex;
use crate::opentype::FontFace;
use crate::text_measurer::FontStyle;

/// The installed faces a build read ([`AppFonts::installed_seen`]), for a later build to
/// tell which families an installed font change touched. A set without installed faces,
/// and every set in the wasm build, sees none.
#[derive(Clone, Default)]
pub struct InstalledSeen {
    #[cfg(not(target_arch = "wasm32"))]
    index: Option<Arc<InstalledIndex>>,
}

impl fmt::Debug for InstalledSeen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = f.debug_struct("InstalledSeen");
        #[cfg(not(target_arch = "wasm32"))]
        out.field("generation", &self.index.as_ref().map(|i| i.generation()));
        out.finish()
    }
}

impl InstalledSeen {
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn of(index: Option<Arc<InstalledIndex>>) -> Self {
        Self { index }
    }

    /// Whether `now` is the same reading of the installed faces as this one: every family
    /// answers as it did.
    #[must_use]
    pub fn is(&self, now: &Self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            match (&self.index, &now.index) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = now;
            true
        }
    }

    /// The family names whose answer may differ between this reading and `now`, spelled as
    /// [`crate::font_resolver::normalize_font_name`] spells them; `None` when the two do not
    /// both read installed faces, so every family may answer differently.
    #[must_use]
    pub fn changed_families(&self, now: &Self) -> Option<BTreeSet<String>> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            match (&self.index, &now.index) {
                (Some(a), Some(b)) if Arc::ptr_eq(a, b) => Some(BTreeSet::new()),
                (Some(a), Some(b)) => Some(a.changed_families(b)),
                (None, None) => Some(BTreeSet::new()),
                _ => None,
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = now;
            Some(BTreeSet::new())
        }
    }
}

/// The deck's own faces, the faces installed on the machine where the set reads them, then
/// the app set: the first link of every chain a deck is measured and drawn with.
///
/// The deck's faces (embedded and from its `fonts/` folder) answer first, by every name they
/// report. A family they do not carry is looked up among the installed faces when the app
/// set reads them ([`AppFonts::with_installed`]) and the name is one the deck names, then
/// read from the app set. A name the chain adds in place of an absent family
/// ([`FontResolver::resolve_added`]) skips the installed faces. The substitution table, the
/// glyph-link lists and the last resort wrap this from outside
/// ([`crate::font_resolver::standard_resolver_chain`]).
///
/// With a report ([`Self::with_report`]), every lookup that reaches the installed faces is
/// noted and every face they answer with is recorded with the SHA-256 of its file, and every
/// app-set face asked for whose file has not arrived is recorded
/// ([`FontReport::record_waiting`]).
pub struct DeckFontResolver {
    deck: BufferFontResolver,
    app: Arc<AppFonts>,
    /// The reading of the installed faces this chain resolves through, taken when it is made
    /// so one build reads one index.
    #[cfg(not(target_arch = "wasm32"))]
    installed: Option<Arc<InstalledIndex>>,
    report: Option<Arc<FontReport>>,
}

impl DeckFontResolver {
    /// `deck`'s faces ahead of `app`'s, with the installed faces `app` reads between them.
    #[must_use]
    pub fn new(deck: BufferFontResolver, app: Arc<AppFonts>) -> Self {
        Self {
            deck,
            #[cfg(not(target_arch = "wasm32"))]
            installed: app.installed().map(|i| i.index()),
            app,
            report: None,
        }
    }

    /// Records into `report` what the installed faces were asked and answered, and the app-set
    /// faces asked for whose files have not arrived.
    #[must_use]
    pub fn with_report(mut self, report: &Arc<FontReport>) -> Self {
        self.report = Some(Arc::clone(report));
        self
    }

    /// The installed face of `name` in its regular style, noting the lookup and recording
    /// the answer. A face whose file can no longer be read answers nothing, so the name goes
    /// on to the app set rather than drawing no glyph.
    #[cfg(not(target_arch = "wasm32"))]
    fn installed_face(&self, name: &str) -> Option<Arc<FontFace>> {
        let index = self.installed.as_ref()?;
        self.note(name);
        let face = index.face(name)?;
        self.answered(name, face)
    }

    /// The installed face of `name` drawing `style` itself, noted and recorded as
    /// [`Self::installed_face`]; `None` where the family has no such face.
    #[cfg(not(target_arch = "wasm32"))]
    fn installed_styled(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        let face = self.installed.as_ref()?.styled_face(name, style)?;
        self.answered(name, face)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn note(&self, name: &str) {
        if let Some(report) = &self.report {
            report.note_installed_ask(&normalize_font_name(name));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn answered(&self, name: &str, face: Arc<FontFace>) -> Option<Arc<FontFace>> {
        let file = face.source_file()?.sha256()?;
        if let Some(report) = &self.report {
            let used = face.family_name().unwrap_or_else(|| name.to_string());
            report.record_installed(name, &used, file);
        }
        Some(face)
    }

    #[cfg(target_arch = "wasm32")]
    fn installed_face(&self, _name: &str) -> Option<Arc<FontFace>> {
        None
    }

    #[cfg(target_arch = "wasm32")]
    fn installed_styled(&self, _name: &str, _style: FontStyle) -> Option<Arc<FontFace>> {
        None
    }

    /// The deck's face of `name`, then the app set's, the installed faces left out.
    fn deck_or_app(&self, name: &str) -> Option<Arc<FontFace>> {
        self.deck
            .resolve(name)
            .or_else(|| self.app_face(name, FontStyle::default()))
    }

    /// The app set's face of `family` in `style`, recording a file that has not arrived.
    fn app_face(&self, family: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        match self.app.lookup(family, style) {
            AppLookup::Face(face) => Some(face),
            AppLookup::Waiting(waiting) => {
                if let Some(report) = &self.report {
                    report.record_waiting(waiting);
                }
                None
            }
            AppLookup::Absent => None,
        }
    }
}

impl FontResolver for DeckFontResolver {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        self.resolve_answered(name).map(|answer| answer.face)
    }

    fn resolve_answered(&self, name: &str) -> Option<Answer> {
        if let Some(face) = self.deck.resolve(name) {
            return Some(Answer::supplied(face, name));
        }
        if let Some(face) = self.installed_face(name) {
            return Some(Answer::installed(face, name));
        }
        self.app_face(name, FontStyle::default())
            .map(|face| Answer::supplied(face, name))
    }

    fn resolve_added(&self, name: &str) -> Option<Arc<FontFace>> {
        self.deck_or_app(name)
    }

    fn resolve_added_answered(&self, name: &str) -> Option<Answer> {
        self.deck_or_app(name)
            .map(|face| Answer::supplied(face, name))
    }

    fn resolve_candidate(
        &self,
        _requested: &str,
        candidate: &str,
        step: FontStep,
    ) -> Option<Arc<FontFace>> {
        if names_own_family(step) {
            self.resolve(candidate)
        } else {
            self.resolve_added(candidate)
        }
    }

    fn resolve_variant_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.resolve_variant(name, style)
    }

    fn resolve_variant_face_added(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.resolve_variant_added(name, style)
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        self.deck.declared_faces()
    }
}

impl FontVariantResolver for DeckFontResolver {
    fn resolve_variant(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        // A deck that carries the family answers for all of its styles, so a bold run of a
        // deck face is never drawn in the app set's bold of a same-named family.
        if self.deck.resolve(name).is_some() {
            return self.deck.resolve_variant(name, style);
        }
        if !style.bold && !style.italic {
            return None;
        }
        // An installed family answers for all of its styles the same way.
        if self.installed_face(name).is_some() {
            return self.installed_styled(name, style);
        }
        self.app_face(name, style)
    }

    fn resolve_variant_added(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        if self.deck.resolve(name).is_some() {
            return self.deck.resolve_variant(name, style);
        }
        if !style.bold && !style.italic {
            return None;
        }
        self.app_face(name, style)
    }
}
