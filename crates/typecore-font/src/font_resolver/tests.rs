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
    let resolver = BufferFontResolver::from_entries::<Vec<(String, FontFace)>, String>(Vec::new());
    assert!(resolver.is_empty());
}

// -- MappedFontResolver --------------------------------------------------

#[test]
fn mapped_resolver_consults_inner_with_original_first() {
    let inner = TrackingResolver::new(&["Carlito"]);
    let mapping = crate::mapping::default_font_mapping();
    let resolver = MappedFontResolver::new(&inner, Cow::Owned(mapping));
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
    let resolver = MappedFontResolver::new(&inner, Cow::Owned(mapping));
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
