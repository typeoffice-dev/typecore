//! A resolver that tries a list of resolvers in order.

use super::*;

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

    fn resolve_added(&self, name: &str) -> Option<Arc<FontFace>> {
        self.resolvers
            .iter()
            .find_map(|resolver| resolver.resolve_added(name))
    }

    fn resolve_added_answered(&self, name: &str) -> Option<Answer> {
        self.resolvers
            .iter()
            .find_map(|resolver| resolver.resolve_added_answered(name))
    }

    fn resolve_variant_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.resolvers
            .iter()
            .find_map(|resolver| resolver.resolve_variant_face(name, style))
    }

    fn resolve_variant_face_added(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.resolvers
            .iter()
            .find_map(|resolver| resolver.resolve_variant_face_added(name, style))
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        // Each link's faces in the order the links are asked, so a face
        // of an earlier link is tried before a later one's.
        self.resolvers
            .iter()
            .flat_map(FontResolver::declared_faces)
            .collect()
    }

    fn chain_end_waiting(&self, text: &str) -> Option<WaitingFace> {
        self.resolvers
            .iter()
            .find_map(|r| r.chain_end_waiting(text))
    }

    fn chain_end(&self) -> Option<&FaceList> {
        self.resolvers.iter().find_map(|r| r.chain_end())
    }

    fn linked_names(&self, style: GlyphLinkStyle, script: Script) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for name in self
            .resolvers
            .iter()
            .flat_map(|r| r.linked_names(style, script))
        {
            if !out.contains(&name) {
                out.push(name);
            }
        }
        out
    }

    fn resolve_linked(&self, name: &str) -> Option<Arc<FontFace>> {
        self.resolvers.iter().find_map(|r| r.resolve_linked(name))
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
