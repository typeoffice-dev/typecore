//! The resolver that answers when every other one has not.

use super::*;
use crate::drawn_fonts::Walk;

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
    /// The chain-end files that have not arrived, in chain order ([`Self::waiting_for`]).
    waiting: Vec<WaitingFace>,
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
            waiting: Vec::new(),
            report,
        }
    }

    /// Ends the chain also in the files of `waiting`, which have not arrived: a character
    /// none of the faces carries waits for the first of them ([`FontResolver::chain_end_waiting`]).
    #[must_use]
    pub fn waiting_for(mut self, waiting: Vec<WaitingFace>) -> Self {
        self.waiting = waiting;
        self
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
        let face = {
            let _walk = Walk::start();
            self.inner.resolve(theme_family)
        }?;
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

    fn resolve_added(&self, name: &str) -> Option<Arc<FontFace>> {
        let face = self.inner.resolve_added(name);
        if face.is_none() && self.last_resort.is_empty() {
            self.report.record(name, FontStep::Unresolved, None);
        }
        face
    }

    fn resolve_added_answered(&self, name: &str) -> Option<Answer> {
        let answer = self.inner.resolve_added_answered(name);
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
        // A candidate the chain added in place of the deck's own families
        // is asked as one, so the machine's faces do not answer it.
        let answer = {
            let _walk = Walk::start();
            if names_own_family(step) {
                self.inner.resolve_answered(candidate)
            } else {
                self.inner.resolve_added_answered(candidate)
            }
        }?;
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

    fn resolve_variant_face_added(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.inner.resolve_variant_face_added(name, style)
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        self.inner.declared_faces()
    }

    fn chain_end_waiting(&self) -> Option<WaitingFace> {
        self.waiting
            .first()
            .cloned()
            .or_else(|| self.inner.chain_end_waiting())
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

    fn resolve_variant_added(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.inner.resolve_variant_added(name, style)
    }
}
