//! A view of a resolver in which the families the renderer chose itself are looked up as
//! names the chain added.

use super::*;

/// How the style suffixes [`crate::variants::resolve_styled`] asks for are spelled once
/// [`normalize_font_name`] has read them.
const STYLE_SUFFIXES: [&str; 4] = ["bolditalic", "italicbold", "bold", "italic"];

/// `inner` with the families the renderer picks itself, not the deck, looked up through
/// [`FontResolver::resolve_added`]: the face a picture's generic `sans-serif` stands for, the
/// face a chart's unstated text is set in, the face every equation is set in. A face installed
/// on the machine never answers them, so what they draw is the same on every machine; every
/// other name is asked as `inner` asks it.
///
/// With the installed faces off the two lookups answer alike, so wrapping a resolver in this
/// changes nothing a build without them draws.
pub struct ChosenFaces<'a> {
    inner: &'a dyn FontResolver,
    /// The chosen families as [`normalize_font_name`] spells them; `None` holds every name.
    names: Option<BTreeSet<String>>,
}

impl<'a> ChosenFaces<'a> {
    /// `inner` with `names` (and their style-suffixed spellings) looked up as chosen.
    #[must_use]
    pub fn of<'n>(inner: &'a dyn FontResolver, names: impl IntoIterator<Item = &'n str>) -> Self {
        Self {
            inner,
            names: Some(names.into_iter().map(normalize_font_name).collect()),
        }
    }

    /// `inner` with every name looked up as chosen.
    #[must_use]
    pub fn all(inner: &'a dyn FontResolver) -> Self {
        Self { inner, names: None }
    }

    /// Whether `name` is one of the chosen families, or one of them with a style suffix.
    fn chosen(&self, name: &str) -> bool {
        let Some(names) = &self.names else {
            return true;
        };
        let key = normalize_font_name(name);
        names.contains(&key)
            || STYLE_SUFFIXES.iter().any(|suffix| {
                key.strip_suffix(suffix)
                    .is_some_and(|family| names.contains(family))
            })
    }
}

impl FontResolver for ChosenFaces<'_> {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        if self.chosen(name) {
            self.inner.resolve_added(name)
        } else {
            self.inner.resolve(name)
        }
    }

    fn resolve_answered(&self, name: &str) -> Option<Answer> {
        if self.chosen(name) {
            self.inner.resolve_added_answered(name)
        } else {
            self.inner.resolve_answered(name)
        }
    }

    fn resolve_added(&self, name: &str) -> Option<Arc<FontFace>> {
        self.inner.resolve_added(name)
    }

    fn resolve_added_answered(&self, name: &str) -> Option<Answer> {
        self.inner.resolve_added_answered(name)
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
        // A chosen family in a run's own place is asked as a substitute is: the step only
        // decides how the name is looked up, and the row it leaves names the step that
        // answered.
        let step = if names_own_family(step) && self.chosen(candidate) {
            FontStep::System
        } else {
            step
        };
        self.inner.resolve_candidate(requested, candidate, step)
    }

    fn resolve_variant_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        if self.chosen(name) {
            self.inner.resolve_variant_face_added(name, style)
        } else {
            self.inner.resolve_variant_face(name, style)
        }
    }

    fn resolve_variant_face_added(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.inner.resolve_variant_face_added(name, style)
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        self.inner.declared_faces()
    }

    fn chain_end(&self) -> Option<&FaceList> {
        self.inner.chain_end()
    }

    fn chain_end_waiting(&self, text: &str) -> Option<WaitingFace> {
        self.inner.chain_end_waiting(text)
    }

    fn linked_names(&self, style: GlyphLinkStyle, script: Script) -> Vec<&'static str> {
        self.inner.linked_names(style, script)
    }

    fn resolve_linked(&self, name: &str) -> Option<Arc<FontFace>> {
        self.inner.resolve_linked(name)
    }
}
