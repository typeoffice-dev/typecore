//! The resolver that answers when every other one has not.

use super::*;
use crate::drawn_fonts::Walk;
use crate::lazy::Picked;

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
    last_resort: FaceList,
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
        Self::with_list(inner, FaceList::ready(last_resort), report)
    }

    /// Wraps `inner`, ending its chain with the entries of `last_resort`, each read when a
    /// walk asks for it ([`crate::AppFonts::last_resort_list`]).
    pub fn with_list(inner: R, last_resort: FaceList, report: Arc<FontReport>) -> Self {
        Self {
            inner,
            last_resort: last_resort.with_report(&report),
            report,
        }
    }

    /// Records `face` as the step that answered for `requested` and
    /// hands it back.
    fn answer(&self, requested: &str, face: Arc<FontFace>) -> Arc<FontFace> {
        let family = face
            .family_name()
            .unwrap_or_else(|| crate::app_fonts::LAST_RESORT_FAMILIES[0].to_string());
        self.report
            .record(requested, FontStep::LastResort, Some(&family));
        face
    }

    /// Whether the chain ends in a list at all. A list whose entries all prove unreadable
    /// answers nothing, which [`Self::end`] records as unresolved.
    fn ends_in_a_face(&self) -> bool {
        !self.last_resort.is_empty()
    }

    /// What the walk over the list ended on: its face, answered as the last resort for
    /// `requested`; a file that will give one, which the run waits for; or nothing, recorded
    /// as unresolved and left to the link inside.
    fn end(
        &self,
        requested: &str,
        picked: Picked,
        inner: impl FnOnce() -> Option<Arc<FontFace>>,
    ) -> Option<Arc<FontFace>> {
        Self::wait_for(picked.waiting.as_ref());
        match picked.face {
            Some(face) => Some(self.answer(requested, face)),
            None if picked.waiting.is_some() => None,
            None => {
                self.report.record(requested, FontStep::Unresolved, None);
                inner()
            }
        }
    }

    /// Notes a file the walk for a run's face stopped at, to the drawing under way: the run
    /// waits for it.
    fn wait_for(waiting: Option<&WaitingFace>) {
        if let Some(waiting) = waiting {
            let _walk = Walk::start();
            crate::drawn_fonts::note_waiting(waiting);
        }
    }
}

impl<R: FontResolver> FontResolver for LastResortResolver<R> {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        let face = self.inner.resolve(name);
        if face.is_none() && !self.ends_in_a_face() {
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
        if answer.is_none() && !self.ends_in_a_face() {
            self.report.record(name, FontStep::Unresolved, None);
        }
        answer
    }

    fn resolve_added(&self, name: &str) -> Option<Arc<FontFace>> {
        let face = self.inner.resolve_added(name);
        if face.is_none() && !self.ends_in_a_face() {
            self.report.record(name, FontStep::Unresolved, None);
        }
        face
    }

    fn resolve_added_answered(&self, name: &str) -> Option<Answer> {
        let answer = self.inner.resolve_added_answered(name);
        if answer.is_none() && !self.ends_in_a_face() {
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
        // One of the run's own families drew it, the deck's face or the app set's.
        if step == FontStep::Supplied && answer.step == FontStep::Supplied {
            crate::drawn_fonts::note_own(candidate);
        }
        Some(answer.face)
    }

    fn last_resort(&self, requested: &str) -> Option<Arc<FontFace>> {
        if !self.ends_in_a_face() {
            // No last-resort face, so this run draws nothing. Saying so is
            // the whole point of the row: the symptom is silence.
            self.report.record(requested, FontStep::Unresolved, None);
            return self.inner.last_resort(requested);
        }
        // The first of the list, because this is the answer for a
        // family name and there is no text to choose on. A caller with
        // the run's text in hand asks `last_resort_for_text` instead.
        let picked = self.last_resort.first();
        self.end(requested, picked, || self.inner.last_resort(requested))
    }

    fn last_resort_for_text(&self, requested: &str, text: &str) -> Option<Arc<FontFace>> {
        if !self.ends_in_a_face() {
            self.report.record(requested, FontStep::Unresolved, None);
            return self.inner.last_resort_for_text(requested, text);
        }
        // `FaceList::face_for_text` and not a walk of this struct's own:
        // the measurer picks from its list with the same rule, and two
        // walks configured alike are how a line comes to be drawn in
        // one face and laid out in another.
        let picked = self.last_resort.face_for_text(text);
        self.end(requested, picked, || {
            self.inner.last_resort_for_text(requested, text)
        })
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

    fn chain_end_waiting(&self, text: &str) -> Option<WaitingFace> {
        let family = text.chars().next().map(chain_end_family)?;
        self.last_resort
            .waiting_of(family)
            .or_else(|| self.inner.chain_end_waiting(text))
    }

    fn chain_end(&self) -> Option<&FaceList> {
        // The list this link ends the chain in, the same one
        // `last_resort_for_text` picks from; an inner link ending in a
        // list of its own is reached only when this one holds none.
        if self.last_resort.is_empty() {
            self.inner.chain_end()
        } else {
            Some(&self.last_resort)
        }
    }

    fn linked_names(&self, style: GlyphLinkStyle, script: Script) -> Vec<&'static str> {
        self.inner.linked_names(style, script)
    }

    fn resolve_linked(&self, name: &str) -> Option<Arc<FontFace>> {
        self.inner.resolve_linked(name)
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

/// The family of [`crate::app_fonts::LAST_RESORT_FAMILIES`] that carries the script of `c`: the
/// Korean CJK face for Han, Hangul, Kana, Bopomofo and the CJK symbols and full-width forms,
/// the Noto face of Arabic, Hebrew, Devanagari and Thai, the math face for the mathematical
/// operators, arrows and alphanumerics, and Liberation Sans for every other character.
fn chain_end_family(c: char) -> &'static str {
    match u32::from(c) {
        0x1100..=0x11FF
        | 0x2E80..=0x2FDF
        | 0x3000..=0x303F
        | 0x3040..=0x30FF
        | 0x3100..=0x312F
        | 0x3130..=0x318F
        | 0x31A0..=0x31FF
        | 0x3200..=0x9FFF
        | 0xA960..=0xA97F
        | 0xAC00..=0xD7FF
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFFEF
        | 0x20000..=0x3FFFF => "Noto Sans CJK KR",
        0x0600..=0x06FF | 0x0750..=0x077F | 0x0870..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => {
            "Noto Sans Arabic"
        }
        0x0590..=0x05FF | 0xFB1D..=0xFB4F => "Noto Sans Hebrew",
        0x0900..=0x097F | 0xA8E0..=0xA8FF => "Noto Sans Devanagari",
        0x0E00..=0x0E7F => "Noto Sans Thai",
        0x2190..=0x21FF
        | 0x2200..=0x22FF
        | 0x27C0..=0x27EF
        | 0x2980..=0x2AFF
        | 0x1D400..=0x1D7FF => "STIX Two Math",
        _ => "Liberation Sans",
    }
}
