//! Lazily built metric tables, one accessor per bundled face.

use super::*;

// ---------------------------------------------------------------------------
// Static instances - lazy-built once on first call.
// ---------------------------------------------------------------------------

static CARLITO: OnceLock<FontMetrics> = OnceLock::new();
static ARIMO: OnceLock<FontMetrics> = OnceLock::new();
static TINOS: OnceLock<FontMetrics> = OnceLock::new();
static COUSINE: OnceLock<FontMetrics> = OnceLock::new();
static CALADEA: OnceLock<FontMetrics> = OnceLock::new();
static NOTO_SANS_JP: OnceLock<FontMetrics> = OnceLock::new();
static NOTO_SERIF_JP: OnceLock<FontMetrics> = OnceLock::new();
static NOTO_SANS_KR: OnceLock<FontMetrics> = OnceLock::new();
static NOTO_SERIF_KR: OnceLock<FontMetrics> = OnceLock::new();
static NOTO_SANS_SC: OnceLock<FontMetrics> = OnceLock::new();
static NOTO_SERIF_SC: OnceLock<FontMetrics> = OnceLock::new();
static NOTO_SANS_TC: OnceLock<FontMetrics> = OnceLock::new();
static NOTO_SERIF_TC: OnceLock<FontMetrics> = OnceLock::new();

static CACHED_MAPPING: OnceLock<FontMapping> = OnceLock::new();

pub(super) fn cached_mapping() -> &'static FontMapping {
    CACHED_MAPPING.get_or_init(default_font_mapping)
}

pub(super) fn carlito() -> &'static FontMetrics {
    CARLITO.get_or_init(build_carlito)
}

pub(super) fn liberation_sans() -> &'static FontMetrics {
    ARIMO.get_or_init(build_liberation_sans)
}

pub(super) fn liberation_serif() -> &'static FontMetrics {
    TINOS.get_or_init(build_liberation_serif)
}

pub(super) fn liberation_mono() -> &'static FontMetrics {
    COUSINE.get_or_init(build_liberation_mono)
}

pub(super) fn caladea() -> &'static FontMetrics {
    CALADEA.get_or_init(build_caladea)
}

pub(super) fn noto_sans_jp() -> &'static FontMetrics {
    NOTO_SANS_JP.get_or_init(build_noto_sans_jp)
}

pub(super) fn noto_serif_jp() -> &'static FontMetrics {
    NOTO_SERIF_JP.get_or_init(|| build_noto_cjk_extracted("Noto Serif JP"))
}

pub(super) fn noto_sans_kr() -> &'static FontMetrics {
    NOTO_SANS_KR.get_or_init(|| build_noto_cjk_extracted("Noto Sans KR"))
}

pub(super) fn noto_serif_kr() -> &'static FontMetrics {
    NOTO_SERIF_KR.get_or_init(|| build_noto_cjk_extracted("Noto Serif KR"))
}

pub(super) fn noto_sans_sc() -> &'static FontMetrics {
    NOTO_SANS_SC.get_or_init(|| build_noto_cjk_extracted("Noto Sans SC"))
}

pub(super) fn noto_serif_sc() -> &'static FontMetrics {
    NOTO_SERIF_SC.get_or_init(|| build_noto_cjk_extracted("Noto Serif SC"))
}

pub(super) fn noto_sans_tc() -> &'static FontMetrics {
    NOTO_SANS_TC.get_or_init(|| build_noto_cjk_extracted("Noto Sans TC"))
}

pub(super) fn noto_serif_tc() -> &'static FontMetrics {
    NOTO_SERIF_TC.get_or_init(|| build_noto_cjk_extracted("Noto Serif TC"))
}
