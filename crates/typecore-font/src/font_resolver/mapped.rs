//! The resolver that maps a requested name before looking it up.

use super::*;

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
    mapping: Cow<'static, FontMapping>,
    report: Option<Arc<FontReport>>,
}

impl<R: FontResolver> MappedFontResolver<R> {
    /// Wraps `inner` with `mapping`. Pass
    /// [`crate::mapping::default_font_mapping`] for the standard PPTX
    /// → OSS replacement table.
    pub(crate) fn new(inner: R, mapping: Cow<'static, FontMapping>) -> Self {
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

impl<R: FontResolver> MappedFontResolver<R> {
    /// The face of `name`'s mapping target, which the chain added in its
    /// place, recorded as the mapping.
    fn mapped(&self, name: &str) -> Option<Arc<FontFace>> {
        let mapped = get_mapped_font(name, &self.mapping)?;
        let face = self.inner.resolve_added(&mapped)?;
        if let Some(report) = &self.report {
            report.record(name, FontStep::Mapped, Some(&mapped));
        }
        Some(face)
    }

    /// [`Self::mapped`], saying what answered and recording nothing.
    fn mapped_answered(&self, name: &str) -> Option<Answer> {
        let mapped = get_mapped_font(name, &self.mapping)?;
        self.inner
            .resolve_added_answered(&mapped)
            .map(|answer| answer.through(FontStep::Mapped, &mapped))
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
        self.mapped(name)
    }

    fn resolve_added(&self, name: &str) -> Option<Arc<FontFace>> {
        if let Some(face) = self.inner.resolve_added(name) {
            if let Some(report) = &self.report {
                report.record(name, FontStep::Supplied, Some(name));
            }
            return Some(face);
        }
        self.mapped(name)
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
        self.mapped_answered(name)
    }

    fn resolve_added_answered(&self, name: &str) -> Option<Answer> {
        if let Some(answer) = self.inner.resolve_added_answered(name) {
            return Some(answer);
        }
        self.mapped_answered(name)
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
        self.inner.resolve_variant_added(&mapped, style)
    }

    fn resolve_variant_added(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        if let Some(face) = self.inner.resolve_variant_added(name, style) {
            return Some(face);
        }
        let mapped = get_mapped_font(name, &self.mapping)?;
        self.inner.resolve_variant_added(&mapped, style)
    }
}
