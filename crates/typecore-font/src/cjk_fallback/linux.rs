//! The Linux CJK fallback tables.

// ---------------------------------------------------------------------------
// Linux fallbacks
// ---------------------------------------------------------------------------

// Order: OS-preinstalled (rare on Linux - most distros ship Noto via
// fontconfig defaults), then community OSS (Source Han, IPA,
// `WenQuanYi`, Nanum), then pan-CJK Noto alias.
pub(super) const LINUX_FALLBACKS: &[(&str, &[&str])] = &[
    // ── The Indic and Thai families a theme declares map to the Noto and
    // Lohit faces distributions ship.
    (
        "Mangal",
        &["Noto Sans Devanagari", "Lohit Devanagari", "Gargi"],
    ),
    (
        "Nirmala UI",
        &["Noto Sans Devanagari", "Lohit Devanagari", "Gargi"],
    ),
    (
        "Angsana New",
        &["Noto Sans Thai", "Garuda", "Loma", "Waree"],
    ),
    (
        "Leelawadee UI",
        &["Noto Sans Thai", "Garuda", "Loma", "Waree"],
    ),
    ("Leelawadee", &["Noto Sans Thai", "Garuda", "Loma", "Waree"]),
    ("Vrinda", &["Noto Sans Bengali", "Lohit Bengali"]),
    ("Shruti", &["Noto Sans Gujarati", "Lohit Gujarati"]),
    ("Latha", &["Noto Sans Tamil", "Lohit Tamil"]),
    ("Gautami", &["Noto Sans Telugu", "Lohit Telugu"]),
    ("Tunga", &["Noto Sans Kannada", "Lohit Kannada"]),
    ("Kartika", &["Noto Sans Malayalam", "Lohit Malayalam"]),
    ("Raavi", &["Noto Sans Gurmukhi", "Lohit Gurmukhi"]),
    // ── PPTX-authored CJK typefaces map to Noto / Source Han / IPA on
    // Linux - the families most distros ship out of the box. Listing
    // PPTX names here lets a Linux viewer fall through to whichever
    // pan-CJK family the user has installed without rewriting the SVG.
    (
        "Yu Gothic",
        &["Noto Sans CJK JP", "Source Han Sans JP", "IPAGothic"],
    ),
    ("Yu Gothic UI", &["Noto Sans CJK JP", "Source Han Sans JP"]),
    (
        "Yu Mincho",
        &["Noto Serif CJK JP", "Source Han Serif JP", "IPAMincho"],
    ),
    (
        "Meiryo",
        &["Noto Sans CJK JP", "Source Han Sans JP", "IPAGothic"],
    ),
    (
        "MS Gothic",
        &["Noto Sans CJK JP", "Source Han Sans JP", "IPAGothic"],
    ),
    (
        "MS Mincho",
        &["Noto Serif CJK JP", "Source Han Serif JP", "IPAMincho"],
    ),
    // Fullwidth Japanese forms - same fallback chain.
    (
        "ＭＳ Ｐゴシック",
        &["Noto Sans CJK JP", "Source Han Sans JP", "IPAGothic"],
    ),
    (
        "ＭＳ ゴシック",
        &["Noto Sans CJK JP", "Source Han Sans JP", "IPAGothic"],
    ),
    (
        "ＭＳ Ｐ明朝",
        &["Noto Serif CJK JP", "Source Han Serif JP", "IPAMincho"],
    ),
    (
        "ＭＳ 明朝",
        &["Noto Serif CJK JP", "Source Han Serif JP", "IPAMincho"],
    ),
    (
        "游ゴシック",
        &["Noto Sans CJK JP", "Source Han Sans JP", "IPAGothic"],
    ),
    (
        "游明朝",
        &["Noto Serif CJK JP", "Source Han Serif JP", "IPAMincho"],
    ),
    (
        "メイリオ",
        &["Noto Sans CJK JP", "Source Han Sans JP", "IPAGothic"],
    ),
    (
        "Malgun Gothic",
        &["Noto Sans CJK KR", "Source Han Sans KR", "NanumGothic"],
    ),
    (
        "맑은 고딕",
        &["Noto Sans CJK KR", "Source Han Sans KR", "NanumGothic"],
    ),
    (
        "Batang",
        &["Noto Serif CJK KR", "Source Han Serif KR", "NanumMyeongjo"],
    ),
    (
        "Microsoft YaHei",
        &[
            "Noto Sans CJK SC",
            "Source Han Sans SC",
            "WenQuanYi Micro Hei",
        ],
    ),
    ("微软雅黑", &["Noto Sans CJK SC", "Source Han Sans SC"]),
    ("SimSun", &["Noto Serif CJK SC", "Source Han Serif SC"]),
    ("SimHei", &["Noto Sans CJK SC", "Source Han Sans SC"]),
    (
        "Microsoft JhengHei",
        &["Noto Sans CJK TC", "Source Han Sans TC"],
    ),
    ("微軟正黑體", &["Noto Sans CJK TC", "Source Han Sans TC"]),
    ("PMingLiU", &["Noto Serif CJK TC", "Source Han Serif TC"]),
    ("MingLiU", &["Noto Serif CJK TC", "Source Han Serif TC"]),
    // Japanese sans - added per CJK Script Equality (Rust port omitted
    // these). Adobe Source Han / IPA are the typical community OSS
    // packages; pan-CJK Noto is the last-resort alias.
    (
        "Noto Sans JP",
        &[
            "Source Han Sans JP",
            "IPAGothic",
            "IPAexGothic",
            "Noto Sans CJK JP",
        ],
    ),
    (
        "Noto Sans CJK JP",
        &["Source Han Sans JP", "IPAGothic", "IPAexGothic"],
    ),
    // Japanese serif
    (
        "Noto Serif JP",
        &[
            "Source Han Serif JP",
            "IPAMincho",
            "IPAexMincho",
            "Noto Serif CJK JP",
        ],
    ),
    (
        "Noto Serif CJK JP",
        &["Source Han Serif JP", "IPAMincho", "IPAexMincho"],
    ),
    // Korean sans-serif
    (
        "Noto Sans KR",
        &[
            "Source Han Sans KR",
            "Pretendard",
            "NanumGothic",
            "NanumBarunGothic",
            "Noto Sans CJK KR",
        ],
    ),
    (
        "Noto Sans CJK KR",
        &[
            "Source Han Sans KR",
            "Pretendard",
            "NanumGothic",
            "NanumBarunGothic",
        ],
    ),
    // Korean serif
    (
        "Noto Serif KR",
        &["Source Han Serif KR", "NanumMyeongjo", "Noto Serif CJK KR"],
    ),
    (
        "Noto Serif CJK KR",
        &["Source Han Serif KR", "NanumMyeongjo"],
    ),
    // Chinese Simplified - added per CJK Script Equality.
    (
        "Noto Sans SC",
        &[
            "Source Han Sans SC",
            "WenQuanYi Zen Hei",
            "WenQuanYi Micro Hei",
            "Noto Sans CJK SC",
        ],
    ),
    (
        "Noto Sans CJK SC",
        &[
            "Source Han Sans SC",
            "WenQuanYi Zen Hei",
            "WenQuanYi Micro Hei",
        ],
    ),
    (
        "Noto Serif SC",
        &["Source Han Serif SC", "Noto Serif CJK SC"],
    ),
    ("Noto Serif CJK SC", &["Source Han Serif SC"]),
    // Chinese Traditional - added per CJK Script Equality.
    (
        "Noto Sans TC",
        &[
            "Source Han Sans TC",
            "WenQuanYi Zen Hei",
            "WenQuanYi Micro Hei",
            "Noto Sans CJK TC",
        ],
    ),
    (
        "Noto Sans CJK TC",
        &[
            "Source Han Sans TC",
            "WenQuanYi Zen Hei",
            "WenQuanYi Micro Hei",
        ],
    ),
    (
        "Noto Serif TC",
        &["Source Han Serif TC", "Noto Serif CJK TC"],
    ),
    ("Noto Serif CJK TC", &["Source Han Serif TC"]),
];
