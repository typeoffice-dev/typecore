//! The Windows CJK fallback tables.

// ---------------------------------------------------------------------------
// Windows fallbacks
// ---------------------------------------------------------------------------

pub(super) const WINDOWS_FALLBACKS: &[(&str, &[&str])] = &[
    // ── The Indic and Thai families a theme declares, with the Windows
    // siblings that carry the same script.
    ("Mangal", &["Nirmala UI", "Kokila", "Utsaah"]),
    ("Nirmala UI", &["Mangal", "Kokila", "Utsaah"]),
    (
        "Angsana New",
        &["Leelawadee UI", "Leelawadee", "Cordia New", "Tahoma"],
    ),
    (
        "Leelawadee UI",
        &["Leelawadee", "Angsana New", "Cordia New", "Tahoma"],
    ),
    (
        "Leelawadee",
        &["Leelawadee UI", "Angsana New", "Cordia New", "Tahoma"],
    ),
    ("Vrinda", &["Nirmala UI", "Shonar Bangla"]),
    ("Shruti", &["Nirmala UI"]),
    ("Latha", &["Nirmala UI", "Vijaya"]),
    ("Gautami", &["Nirmala UI", "Vani"]),
    ("Tunga", &["Nirmala UI"]),
    ("Kartika", &["Nirmala UI"]),
    ("Raavi", &["Nirmala UI"]),
    // ── PPTX-authored CJK typefaces map to local Windows variants of
    // the same family. PowerPoint authors freely between "Yu Gothic" /
    // "Yu Gothic UI" / "Yu Gothic Medium" / "Meiryo" - listing the
    // siblings here means the SVG renders with whichever variant the
    // host actually has installed.
    (
        "Yu Gothic",
        &["Yu Gothic UI", "Yu Gothic Medium", "Meiryo", "MS Gothic"],
    ),
    ("Yu Gothic UI", &["Yu Gothic", "Yu Gothic Medium", "Meiryo"]),
    ("Yu Gothic Medium", &["Yu Gothic", "Yu Gothic UI", "Meiryo"]),
    ("Yu Gothic Light", &["Yu Gothic", "Yu Gothic UI", "Meiryo"]),
    ("Yu Mincho", &["MS Mincho"]),
    ("Meiryo", &["Yu Gothic", "Yu Gothic UI", "MS Gothic"]),
    ("Meiryo UI", &["Meiryo", "Yu Gothic UI", "Yu Gothic"]),
    ("MS Gothic", &["Yu Gothic", "Yu Gothic UI", "Meiryo"]),
    ("MS PGothic", &["MS Gothic", "Yu Gothic", "Meiryo"]),
    ("MS UI Gothic", &["MS Gothic", "Yu Gothic UI", "Meiryo"]),
    ("MS Mincho", &["Yu Mincho", "MS PMincho"]),
    ("MS PMincho", &["MS Mincho", "Yu Mincho"]),
    // Fullwidth Japanese typeface names - PowerPoint themes authored
    // in Japanese locales sometimes store these forms.
    (
        "ＭＳ Ｐゴシック",
        &["MS PGothic", "MS Gothic", "Yu Gothic UI", "Meiryo"],
    ),
    (
        "ＭＳ ゴシック",
        &["MS Gothic", "MS PGothic", "Yu Gothic UI", "Meiryo"],
    ),
    ("ＭＳ Ｐ明朝", &["MS PMincho", "MS Mincho", "Yu Mincho"]),
    ("ＭＳ 明朝", &["MS Mincho", "MS PMincho", "Yu Mincho"]),
    (
        "游ゴシック",
        &["Yu Gothic", "Yu Gothic UI", "Yu Gothic Medium"],
    ),
    ("游明朝", &["Yu Mincho", "MS Mincho"]),
    (
        "メイリオ",
        &["Meiryo", "Meiryo UI", "Yu Gothic", "MS Gothic"],
    ),
    (
        "Malgun Gothic",
        &["MalgunGothic", "맑은 고딕", "Dotum", "Gulim"],
    ),
    (
        "MalgunGothic",
        &["Malgun Gothic", "맑은 고딕", "Dotum", "Gulim"],
    ),
    (
        "맑은 고딕",
        &["Malgun Gothic", "MalgunGothic", "Dotum", "Gulim"],
    ),
    ("Batang", &["바탕", "Gungsuh", "궁서"]),
    ("Gulim", &["굴림", "Dotum", "돋움"]),
    ("Dotum", &["돋움", "Gulim", "굴림"]),
    (
        "Microsoft YaHei",
        &["Microsoft YaHei UI", "微软雅黑", "SimHei", "黑体"],
    ),
    (
        "Microsoft YaHei UI",
        &["Microsoft YaHei", "微软雅黑", "SimHei"],
    ),
    (
        "微软雅黑",
        &["Microsoft YaHei", "Microsoft YaHei UI", "SimHei"],
    ),
    ("SimSun", &["宋体", "NSimSun", "FangSong"]),
    ("宋体", &["SimSun", "NSimSun"]),
    ("SimHei", &["Microsoft YaHei", "黑体"]),
    ("黑体", &["SimHei", "Microsoft YaHei"]),
    (
        "Microsoft JhengHei",
        &["Microsoft JhengHei UI", "微軟正黑體", "PMingLiU"],
    ),
    (
        "Microsoft JhengHei UI",
        &["Microsoft JhengHei", "微軟正黑體"],
    ),
    (
        "微軟正黑體",
        &["Microsoft JhengHei", "Microsoft JhengHei UI"],
    ),
    ("PMingLiU", &["新細明體", "MingLiU", "細明體"]),
    ("新細明體", &["PMingLiU", "MingLiU"]),
    ("MingLiU", &["細明體", "PMingLiU"]),
    ("細明體", &["MingLiU", "PMingLiU"]),
    // Japanese gothic - Yu Gothic preinstalled since Windows 8.1.
    ("Noto Sans JP", &["Yu Gothic", "Meiryo", "MS Gothic"]),
    ("Noto Sans CJK JP", &["Yu Gothic", "Meiryo", "MS Gothic"]),
    // Japanese mincho - Yu Mincho preinstalled.
    ("Noto Serif JP", &["Yu Mincho", "MS Mincho"]),
    ("Noto Serif CJK JP", &["Yu Mincho", "MS Mincho"]),
    // Korean sans-serif: Pretendard, then Windows preinstalled.
    (
        "Noto Sans KR",
        &[
            "Pretendard",
            "Malgun Gothic",
            "MalgunGothic",
            "맑은 고딕",
            "Dotum",
            "Gulim",
            "Noto Sans CJK KR",
        ],
    ),
    (
        "Noto Sans CJK KR",
        &[
            "Pretendard",
            "Malgun Gothic",
            "MalgunGothic",
            "맑은 고딕",
            "Dotum",
            "Gulim",
        ],
    ),
    // Korean serif
    (
        "Noto Serif KR",
        &["Batang", "바탕", "Gungsuh", "궁서", "Noto Serif CJK KR"],
    ),
    ("Noto Serif CJK KR", &["Batang", "바탕", "Gungsuh", "궁서"]),
    // Chinese Simplified - added per CJK Script Equality.
    // Microsoft YaHei has shipped with Windows since Vista as the default
    // Chinese sans; SimSun / SimHei are legacy preinstalls.
    (
        "Noto Sans SC",
        &[
            "Microsoft YaHei",
            "Microsoft YaHei UI",
            "微软雅黑",
            "SimHei",
            "黑体",
            "Source Han Sans SC",
            "Noto Sans CJK SC",
        ],
    ),
    (
        "Noto Sans CJK SC",
        &[
            "Microsoft YaHei",
            "Microsoft YaHei UI",
            "微软雅黑",
            "SimHei",
            "黑体",
            "Source Han Sans SC",
        ],
    ),
    (
        "Noto Serif SC",
        &[
            "SimSun",
            "宋体",
            "NSimSun",
            "FangSong",
            "Source Han Serif SC",
            "Noto Serif CJK SC",
        ],
    ),
    (
        "Noto Serif CJK SC",
        &["SimSun", "宋体", "NSimSun", "Source Han Serif SC"],
    ),
    // Chinese Traditional - added per CJK Script Equality.
    (
        "Noto Sans TC",
        &[
            "Microsoft JhengHei",
            "Microsoft JhengHei UI",
            "微軟正黑體",
            "Source Han Sans TC",
            "Noto Sans CJK TC",
        ],
    ),
    (
        "Noto Sans CJK TC",
        &[
            "Microsoft JhengHei",
            "Microsoft JhengHei UI",
            "微軟正黑體",
            "Source Han Sans TC",
        ],
    ),
    (
        "Noto Serif TC",
        &[
            "PMingLiU",
            "新細明體",
            "MingLiU",
            "細明體",
            "Source Han Serif TC",
            "Noto Serif CJK TC",
        ],
    ),
    (
        "Noto Serif CJK TC",
        &[
            "PMingLiU",
            "新細明體",
            "MingLiU",
            "細明體",
            "Source Han Serif TC",
        ],
    ),
];
