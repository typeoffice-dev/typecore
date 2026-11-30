//! Catalogue rows of the remaining Google Fonts: display, sans, serif, monospace and script faces.

use super::*;

#[allow(clippy::approx_constant)]
pub(super) const ROWS: &[StaticMetric] = &[
    // ── Google Fonts: condensed / display ──
    //
    // PPTX decks frequently embed these tall narrow display faces (Google
    // Slides templates love them). Without metric entries the renderer
    // falls back to Helvetica / Arial - `avg_advance_ratio ≈ 0.55` - // which is ~25% wider than the authored font, blowing through wrap
    // boundaries and turning single-line headings into two-line wraps.
    // Metrics are read from each font's OS/2 + hhea tables on
    // upstream Google Fonts binaries (UnitsPerEm-normalized).
    StaticMetric {
        family: "Anton",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 9, 5, 2, 2, 2, 2, 4, 4]),
            400,
            0.0,
            1.176,
            0.329,
            0.733,
            0.859,
            0.455,
        ),
    },
    StaticMetric {
        family: "Bebas Neue",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.9, 0.3, 0.7, 0.7, 0.385),
    },
    StaticMetric {
        family: "Oswald",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 8, 6, 2, 2, 2, 4, 2, 4]),
            400,
            0.0,
            1.193,
            0.289,
            0.578,
            0.81,
            0.414,
        ),
    },
    StaticMetric {
        family: "Roboto Condensed",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 6, 2, 2, 2, 4, 2, 4]),
            400,
            0.0,
            0.927,
            0.244,
            0.528,
            0.711,
            0.449,
        ),
    },
    // ── Google Fonts: geometric / humanist sans (modern web body) ──
    StaticMetric {
        family: "Alata",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.1, 0.28, 0.459, 0.735, 0.53),
    },
    StaticMetric {
        family: "Poppins",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 3, 4, 2, 2, 2, 2, 4]),
            400,
            0.0,
            1.05,
            0.35,
            0.548,
            0.7,
            0.56,
        ),
    },
    StaticMetric {
        family: "Nunito",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 3, 3, 4, 6, 2, 2, 4]),
            400,
            0.0,
            1.01,
            0.353,
            0.493,
            0.712,
            0.525,
        ),
    },
    StaticMetric {
        family: "Nunito Sans",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.011, 0.353, 0.486, 0.7, 0.525),
    },
    StaticMetric {
        family: "Work Sans",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 3, 3, 4, 2, 2, 2, 4]),
            400,
            0.0,
            0.93,
            0.243,
            0.5,
            0.66,
            0.55,
        ),
    },
    StaticMetric {
        family: "Quicksand",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.0, 0.25, 0.516, 0.7, 0.516),
    },
    StaticMetric {
        family: "Mulish",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.005, 0.25, 0.502, 0.7, 0.536),
    },
    StaticMetric {
        family: "Karla",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.917, 0.252, 0.479, 0.628, 0.519),
    },
    StaticMetric {
        family: "DM Sans",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.992, 0.31, 0.526, 0.7, 0.53),
    },
    StaticMetric {
        family: "Rubik",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.935, 0.25, 0.52, 0.7, 0.536),
    },
    StaticMetric {
        family: "Outfit",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.0, 0.26, 0.475, 0.694, 0.505),
    },
    StaticMetric {
        family: "Manrope",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.066, 0.3, 0.54, 0.72, 0.524),
    },
    // ── Google Fonts: serif (classical / editorial) ──
    StaticMetric {
        family: "Playfair Display",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 4, 5, 5, 6, 5, 5, 2, 2, 4]),
            400,
            0.0,
            1.082,
            0.25,
            0.515,
            0.708,
            0.493,
        ),
    },
    StaticMetric {
        family: "Merriweather",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 4, 5, 3, 5, 4, 6, 2, 2, 4]),
            400,
            0.0,
            0.98,
            0.27,
            0.555,
            0.743,
            0.56,
        ),
    },
    StaticMetric {
        family: "Lora",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.006, 0.274, 0.5, 0.7, 0.519),
    },
    StaticMetric {
        family: "PT Serif",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.039, 0.286, 0.5, 0.7, 0.503),
    },
    StaticMetric {
        family: "Crimson Text",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.949, 0.351, 0.424, 0.646, 0.443),
    },
    StaticMetric {
        family: "EB Garamond",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.007, 0.298, 0.405, 0.653, 0.442),
    },
    // ── Google Fonts: monospace / dev ──
    StaticMetric {
        family: "Roboto Mono",
        script: FaceScript::Latin,
        form: Letterform::Mono,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.048, 0.271, 0.528, 0.711, 0.601),
    },
    StaticMetric {
        family: "Source Code Pro",
        script: FaceScript::Latin,
        form: Letterform::Mono,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.984, 0.273, 0.486, 0.66, 0.6),
    },
    StaticMetric {
        family: "Fira Code",
        script: FaceScript::Latin,
        form: Letterform::Mono,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.99, 0.322, 0.526, 0.689, 0.6),
    },
    StaticMetric {
        family: "JetBrains Mono",
        script: FaceScript::Latin,
        form: Letterform::Mono,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.02, 0.3, 0.55, 0.73, 0.6),
    },
    // ── Google Fonts: PT family (pan-Cyrillic + Latin) ──
    StaticMetric {
        family: "PT Sans",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.018, 0.276, 0.5, 0.7, 0.492),
    },
    StaticMetric {
        family: "PT Sans Narrow",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.018, 0.276, 0.5, 0.7, 0.399),
    },
    // ── Google Fonts: brand / blackletter ──
    StaticMetric {
        family: "Bebas",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.950, 0.200, 0.500, 0.690, 0.430),
    },
    StaticMetric {
        family: "Archivo Black",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 900, 0.0, 0.878, 0.21, 0.528, 0.688, 0.62),
    },
    StaticMetric {
        family: "Archivo Narrow",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.035, 0.312, 0.526, 0.686, 0.412),
    },
    // ── Google Fonts: handwriting / script ──
    StaticMetric {
        family: "Dancing Script",
        script: FaceScript::Latin,
        form: Letterform::Script,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.92, 0.28, 0.332, 0.72, 0.417),
    },
    StaticMetric {
        family: "Pacifico",
        script: FaceScript::Latin,
        form: Letterform::Script,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.303, 0.45, 0.47, 0.877, 0.469),
    },
    StaticMetric {
        family: "Caveat",
        script: FaceScript::Latin,
        form: Letterform::Script,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.96, 0.3, 0.355, 0.7, 0.38),
    },
    // ── Google Fonts: special-purpose CJK gateways ──
    // (Anton/Alata-equivalents in CJK already covered by Source Han / Noto.)
];
