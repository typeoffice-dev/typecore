//! The first link of the chain a deck is measured and drawn with, and what a build read of
//! the faces installed on the machine and of the faces the host supplies.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use super::{AppFonts, AppLookup};
use crate::font_report::{DECK_GLYPH_LOOKUP, FontReport, FontStep};
use crate::font_resolver::{
    Answer, BufferFontResolver, FontResolver, FontVariantResolver, names_own_family,
    normalize_font_name,
};
use crate::hold;
use crate::hosted::{HostedIndex, HostedLookup};
#[cfg(not(target_arch = "wasm32"))]
use crate::installed::InstalledIndex;
use crate::opentype::FontFace;
use crate::text_measurer::FontStyle;

/// The installed faces and the hosted faces a build read ([`AppFonts::installed_seen`]), for
/// a later build to tell which families a font change touched. A set that reads neither, and
/// a set in the wasm build that reads no hosted faces, sees none.
#[derive(Clone, Default)]
pub struct InstalledSeen {
    #[cfg(not(target_arch = "wasm32"))]
    index: Option<Arc<InstalledIndex>>,
    hosted: Option<Arc<HostedIndex>>,
}

impl fmt::Debug for InstalledSeen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = f.debug_struct("InstalledSeen");
        #[cfg(not(target_arch = "wasm32"))]
        out.field("generation", &self.index.as_ref().map(|i| i.generation()));
        out.field("hosted", &self.hosted.as_ref().map(|h| h.generation()));
        out.finish()
    }
}

/// How two readings of one kind of face source relate.
enum Reading<T> {
    /// The very same reading, or neither reads the source.
    Same,
    /// Both read it, in readings that may answer families differently.
    Changed(T),
    /// One reads the source and the other does not.
    Unrelated,
}

fn compare<T, C>(
    before: &Option<Arc<T>>,
    now: &Option<Arc<T>>,
    changed: impl FnOnce(&T, &T) -> C,
) -> Reading<C> {
    match (before, now) {
        (Some(a), Some(b)) if Arc::ptr_eq(a, b) => Reading::Same,
        (Some(a), Some(b)) => Reading::Changed(changed(a, b)),
        (None, None) => Reading::Same,
        _ => Reading::Unrelated,
    }
}

impl InstalledSeen {
    pub(super) fn of(app: &AppFonts) -> Self {
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            index: app.installed().map(|i| i.index()),
            hosted: app.hosted().map(|h| h.index()),
        }
    }

    /// Whether `now` is the same reading of the installed and hosted faces as this one:
    /// every family answers as it did.
    #[must_use]
    pub fn is(&self, now: &Self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if !matches!(compare(&self.index, &now.index, |_, _| ()), Reading::Same) {
            return false;
        }
        matches!(compare(&self.hosted, &now.hosted, |_, _| ()), Reading::Same)
    }

    /// The family names whose answer may differ between this reading and `now`, spelled as
    /// [`crate::font_resolver::normalize_font_name`] spells them; `None` when the two do not
    /// both read installed faces, or do not both read hosted faces, so every family may
    /// answer differently.
    #[must_use]
    pub fn changed_families(&self, now: &Self) -> Option<BTreeSet<String>> {
        let mut out = BTreeSet::new();
        #[cfg(not(target_arch = "wasm32"))]
        match compare(&self.index, &now.index, |a, b| a.changed_families(b)) {
            Reading::Same => {}
            Reading::Changed(names) => out.extend(names),
            Reading::Unrelated => return None,
        }
        match compare(&self.hosted, &now.hosted, |a, b| a.changed_families(b)) {
            Reading::Same => {}
            Reading::Changed(names) => out.extend(names),
            Reading::Unrelated => return None,
        }
        Some(out)
    }
}

/// The deck's own faces, the faces installed on the machine where the set reads them, the
/// faces the host supplied, then the app set: the first link of every chain a deck is
/// measured and drawn with.
///
/// The deck's faces (embedded and from its `fonts/` folder) answer first, by every name they
/// report. A family they do not carry is looked up among the installed faces when the app
/// set reads them ([`AppFonts::with_installed`]) and the name is one the deck names, then
/// among the hosted faces ([`AppFonts::with_hosted`]), then read from the app set. A hosted
/// face whose file has not arrived answers nothing and the family goes on to the app set. A
/// name the chain adds in place of an absent family ([`FontResolver::resolve_added`]) skips
/// the installed and hosted faces. The substitution table, the glyph-link lists and the last
/// resort wrap this from outside ([`crate::font_resolver::standard_resolver_chain`]).
///
/// With a report ([`Self::with_report`]), every lookup that reaches the installed or hosted
/// faces is noted and every face they answer with is recorded with the SHA-256 of its file,
/// and every app-set or hosted face asked for whose file has not arrived is recorded
/// ([`FontReport::record_waiting`]).
pub struct DocumentFontResolver {
    deck: BufferFontResolver,
    app: Arc<AppFonts>,
    /// The reading of the installed faces this chain resolves through, taken when it is made
    /// so one build reads one index.
    #[cfg(not(target_arch = "wasm32"))]
    installed: Option<Arc<InstalledIndex>>,
    /// The reading of the hosted faces this chain resolves through, taken with the installed
    /// one.
    hosted: Option<Arc<HostedIndex>>,
    report: Option<Arc<FontReport>>,
}

impl DocumentFontResolver {
    /// `deck`'s faces ahead of `app`'s, with the installed faces `app` reads between them.
    #[must_use]
    pub fn new(deck: BufferFontResolver, app: Arc<AppFonts>) -> Self {
        Self {
            deck,
            #[cfg(not(target_arch = "wasm32"))]
            installed: app.installed().map(|i| i.index()),
            hosted: app.hosted().map(|h| h.index()),
            app,
            report: None,
        }
    }

    /// Records into `report` what the installed and hosted faces were asked and answered, and
    /// the app-set and hosted faces asked for whose files have not arrived.
    #[must_use]
    pub fn with_report(mut self, report: &Arc<FontReport>) -> Self {
        self.report = Some(Arc::clone(report));
        self
    }

    /// The installed face of `name` in its regular style, else the hosted one, noting the
    /// lookup and recording the answer. A face whose file can no longer be read, or has not
    /// arrived, answers nothing, so the name goes on to the app set rather than drawing no
    /// glyph.
    fn installed_face(&self, name: &str) -> Option<Arc<FontFace>> {
        self.native_face(name).or_else(|| self.hosted_face(name))
    }

    /// For a family an installed or hosted face answers ([`Self::installed_face`]): the face
    /// that draws `style` itself, `None` where the family has none and the regular face is
    /// drawn in the style. `None` outside for a family neither answers.
    fn family_variant(&self, name: &str, style: FontStyle) -> Option<Option<Arc<FontFace>>> {
        #[cfg(not(target_arch = "wasm32"))]
        if self.native_face(name).is_some() {
            return Some(self.native_styled(name, style));
        }
        if self.hosted_face(name).is_some() {
            return Some(self.hosted_styled(name, style));
        }
        None
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn native_face(&self, name: &str) -> Option<Arc<FontFace>> {
        let index = self.installed.as_ref()?;
        self.note(name);
        let face = index.face(name)?;
        self.answered(name, face)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn native_styled(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        let face = self.installed.as_ref()?.styled_face(name, style)?;
        self.answered(name, face)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn answered(&self, name: &str, face: Arc<FontFace>) -> Option<Arc<FontFace>> {
        let file = face.source_file()?.sha256()?;
        self.record_answer(name, &face, file);
        Some(face)
    }

    #[cfg(target_arch = "wasm32")]
    fn native_face(&self, _name: &str) -> Option<Arc<FontFace>> {
        None
    }

    fn hosted_face(&self, name: &str) -> Option<Arc<FontFace>> {
        let index = self.hosted.as_ref()?;
        self.note(name);
        self.hosted_answer(name, index.lookup(name))
    }

    fn hosted_styled(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        let index = self.hosted.as_ref()?;
        self.hosted_answer(name, index.lookup_styled(name, style))
    }

    fn hosted_answer(&self, name: &str, lookup: HostedLookup) -> Option<Arc<FontFace>> {
        match lookup {
            HostedLookup::Face { face, file } => {
                self.record_answer(name, &face, file.sha256());
                Some(face)
            }
            HostedLookup::Waiting(waiting) => {
                hold::hold_run();
                crate::lazy::note_wait(&waiting);
                if let Some(report) = &self.report {
                    report.record_waiting(waiting);
                }
                None
            }
            HostedLookup::Absent => None,
        }
    }

    /// Notes that the deck's own faces were asked for `name`, whether they carry it or not.
    fn named(&self, name: &str) {
        if let Some(report) = &self.report {
            report.note_named(&normalize_font_name(name));
        }
    }

    fn note(&self, name: &str) {
        if let Some(report) = &self.report {
            report.note_installed_ask(&normalize_font_name(name));
        }
    }

    fn record_answer(&self, name: &str, face: &FontFace, file: [u8; 32]) {
        if let Some(report) = &self.report {
            let used = face.family_name().unwrap_or_else(|| name.to_string());
            report.record_installed(name, &used, file);
        }
    }

    /// The deck's face of `name`, then the app set's, the installed faces left out.
    fn deck_or_app(&self, name: &str) -> Option<Arc<FontFace>> {
        self.named(name);
        self.deck
            .resolve(name)
            .or_else(|| self.app_face(name, FontStyle::default()))
    }

    /// The app set's face of `family` in `style`, recording a file that has not arrived. A
    /// run that waits for a hosted file is answered with the faces the set holds and asks
    /// for no other ([`crate::hold`]).
    fn app_face(&self, family: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        if hold::run_is_held() {
            return self.app.held_face(family, style);
        }
        match self.app.lookup(family, style) {
            AppLookup::Face(face) => Some(face),
            AppLookup::Waiting(waiting) => {
                crate::lazy::note_wait(&waiting);
                if let Some(report) = &self.report {
                    report.record_waiting(waiting);
                }
                None
            }
            AppLookup::Absent => None,
        }
    }
}

impl FontResolver for DocumentFontResolver {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        self.resolve_answered(name).map(|answer| answer.face)
    }

    fn resolve_answered(&self, name: &str) -> Option<Answer> {
        self.named(name);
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
        if let Some(report) = &self.report {
            report.note_named(DECK_GLYPH_LOOKUP);
        }
        self.deck.declared_faces()
    }
}

impl FontVariantResolver for DocumentFontResolver {
    fn resolve_variant(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        // A deck that carries the family answers for all of its styles, so a bold run of a
        // deck face is never drawn in the app set's bold of a same-named family.
        self.named(name);
        if self.deck.resolve(name).is_some() {
            return self.deck.resolve_variant(name, style);
        }
        if !style.bold && !style.italic {
            return None;
        }
        // An installed or hosted family answers for all of its styles the same way.
        if let Some(styled) = self.family_variant(name, style) {
            return styled;
        }
        self.app_face(name, style)
    }

    fn resolve_variant_added(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.named(name);
        if self.deck.resolve(name).is_some() {
            return self.deck.resolve_variant(name, style);
        }
        if !style.bold && !style.italic {
            return None;
        }
        self.app_face(name, style)
    }
}
