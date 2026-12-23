//! The CJK fallback resolver and the standard resolver chain.

use super::*;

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

impl<R: FontResolver> CjkFallbackResolver<R> {
    /// The face of the first of `name`'s platform fallbacks that answers,
    /// each one a name the chain added, recorded as the fallback.
    fn fallback(&self, name: &str) -> Option<Arc<FontFace>> {
        for fallback in get_cjk_fallback_fonts(self.platform, name) {
            if let Some(face) = self.inner.resolve_added(fallback) {
                if let Some(report) = &self.report {
                    report.record(name, FontStep::CjkFallback, Some(fallback));
                }
                return Some(face);
            }
        }
        None
    }

    /// [`Self::fallback`], saying what answered and recording nothing.
    fn fallback_answered(&self, name: &str) -> Option<Answer> {
        get_cjk_fallback_fonts(self.platform, name)
            .iter()
            .find_map(|fallback| {
                self.inner
                    .resolve_added_answered(fallback)
                    .map(|answer| answer.through(FontStep::CjkFallback, fallback))
            })
    }
}

impl<R: FontResolver> FontResolver for CjkFallbackResolver<R> {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        if let Some(face) = self.inner.resolve(name) {
            // Whatever answered inside recorded itself, so this step
            // stays quiet rather than overwriting a finer label.
            return Some(face);
        }
        self.fallback(name)
    }

    fn resolve_added(&self, name: &str) -> Option<Arc<FontFace>> {
        if let Some(face) = self.inner.resolve_added(name) {
            return Some(face);
        }
        self.fallback(name)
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
        self.fallback_answered(name)
    }

    fn resolve_added_answered(&self, name: &str) -> Option<Answer> {
        if let Some(answer) = self.inner.resolve_added_answered(name) {
            return Some(answer);
        }
        self.fallback_answered(name)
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

    /// The platform's list, then an inner link's own names, each once.
    fn linked_names(&self, style: GlyphLinkStyle, script: Script) -> Vec<&'static str> {
        let mut out: Vec<&'static str> =
            get_glyph_link_fonts(self.platform, style, script).to_vec();
        for name in self.inner.linked_names(style, script) {
            if !out.contains(&name) {
                out.push(name);
            }
        }
        out
    }

    /// A name of the list looked up through the links inside this one, so a name the machine
    /// holds under a mapped name is found as the run's own families are.
    fn resolve_linked(&self, name: &str) -> Option<Arc<FontFace>> {
        self.inner
            .resolve_added_answered(name)
            .map(|answer| answer.face)
            .or_else(|| self.inner.resolve_linked(name))
    }
}

impl<R: FontVariantResolver> FontVariantResolver for CjkFallbackResolver<R> {
    fn resolve_variant(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        if let Some(face) = self.inner.resolve_variant(name, style) {
            return Some(face);
        }
        self.fallback_variant(name, style)
    }

    fn resolve_variant_added(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        if let Some(face) = self.inner.resolve_variant_added(name, style) {
            return Some(face);
        }
        self.fallback_variant(name, style)
    }
}

impl<R: FontVariantResolver> CjkFallbackResolver<R> {
    /// The `style` variant of the first of `name`'s platform fallbacks that
    /// has one.
    fn fallback_variant(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        get_cjk_fallback_fonts(self.platform, name)
            .iter()
            .find_map(|fallback| self.inner.resolve_variant_added(fallback, style))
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
/// ordering used by the CLI (`typeslides` binary) and the WASM bridge.
pub fn standard_resolver_chain<R: FontVariantResolver + Send + Sync + 'static>(
    inner: R,
    mapping: FontMapping,
    platform: CjkPlatform,
) -> impl FontVariantResolver + Send + Sync + 'static {
    let mapped = MappedFontResolver::new(inner, Cow::Owned(mapping));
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
///
/// `mapping` is read and never changed: a chain made again for each build of a deck borrows the
/// one default table ([`crate::mapping::shared_font_mapping`]).
pub fn standard_resolver_chain_reporting<R: FontVariantResolver + Send + Sync + 'static>(
    inner: R,
    mapping: Cow<'static, FontMapping>,
    platform: CjkPlatform,
    report: Arc<FontReport>,
) -> impl FontVariantResolver + Send + Sync + 'static {
    let mapped = MappedFontResolver::new(inner, mapping).with_report(Arc::clone(&report));
    CjkFallbackResolver::new(mapped, platform).with_report(report)
}
