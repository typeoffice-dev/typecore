//! The macOS CJK fallback tables.

// ---------------------------------------------------------------------------
// macOS fallbacks
// ---------------------------------------------------------------------------

// Order in every chain: OS-preinstalled → community OSS → pan-CJK
// Noto alias.
pub(super) const MACOS_FALLBACKS: &[(&str, &[&str])] = &[
    // ── The Indic and Thai families a PowerPoint theme declares
    // (`<a:font script="Deva" typeface="Mangal"/>` and the rest) are
    // Windows faces. macOS ships a face per script under its own names,
    // so a run reaching the theme's entry lands on one rather than on a
    // Latin default that draws every character as a box.
    (
        "Mangal",
        &[
            "Devanagari Sangam MN",
            "Kohinoor Devanagari",
            "ITF Devanagari",
            "Devanagari MT",
        ],
    ),
    (
        "Nirmala UI",
        &[
            "Devanagari Sangam MN",
            "Kohinoor Devanagari",
            "ITF Devanagari",
            "Devanagari MT",
        ],
    ),
    ("Angsana New", &["Thonburi", "Ayuthaya"]),
    ("Leelawadee UI", &["Thonburi", "Ayuthaya"]),
    ("Leelawadee", &["Thonburi", "Ayuthaya"]),
    (
        "Vrinda",
        &["Bangla Sangam MN", "Kohinoor Bangla", "Bangla MN"],
    ),
    (
        "Shruti",
        &["Gujarati Sangam MN", "Kohinoor Gujarati", "Gujarati MT"],
    ),
    ("Latha", &["Tamil Sangam MN", "InaiMathi", "Tamil MN"]),
    (
        "Gautami",
        &["Telugu Sangam MN", "Kohinoor Telugu", "Telugu MN"],
    ),
    ("Tunga", &["Kannada Sangam MN", "Kannada MN"]),
    ("Kartika", &["Malayalam Sangam MN", "Malayalam MN"]),
    (
        "Raavi",
        &["Gurmukhi Sangam MN", "Gurmukhi MN", "Gurmukhi MT"],
    ),
    // ── PPTX-authored CJK typefaces map to the local macOS prerequisites.
    // PowerPoint decks frequently declare "Yu Gothic" / "Meiryo" / "MS
    // Gothic" / "맑은 고딕" / "微软雅黑" directly in `<a:latin>` or
    // `<a:ea typeface="…">`. Listing those names here lets the
    // font-family chain emit the macOS-installed equivalent first, so
    // the SVG renders with the deck's intended visual weight without
    // forcing a font swap on the user's machine.
    (
        "Yu Gothic",
        &[
            "Hiragino Sans",
            "Hiragino Kaku Gothic ProN",
            "Hiragino Kaku Gothic Pro",
        ],
    ),
    (
        "Yu Gothic UI",
        &["Hiragino Sans", "Hiragino Kaku Gothic ProN"],
    ),
    (
        "Yu Gothic Medium",
        &["Hiragino Sans", "Hiragino Kaku Gothic ProN"],
    ),
    (
        "Yu Gothic Light",
        &["Hiragino Sans", "Hiragino Kaku Gothic ProN"],
    ),
    (
        "Yu Gothic Bold",
        &["Hiragino Sans", "Hiragino Kaku Gothic ProN"],
    ),
    (
        "Yu Mincho",
        &["Hiragino Mincho ProN", "Hiragino Mincho Pro"],
    ),
    ("Meiryo", &["Hiragino Sans", "Hiragino Kaku Gothic ProN"]),
    ("Meiryo UI", &["Hiragino Sans", "Hiragino Kaku Gothic ProN"]),
    ("MS Gothic", &["Hiragino Sans", "Hiragino Kaku Gothic ProN"]),
    (
        "MS PGothic",
        &["Hiragino Sans", "Hiragino Kaku Gothic ProN"],
    ),
    (
        "MS UI Gothic",
        &["Hiragino Sans", "Hiragino Kaku Gothic ProN"],
    ),
    (
        "MS Mincho",
        &["Hiragino Mincho ProN", "Hiragino Mincho Pro"],
    ),
    (
        "MS PMincho",
        &["Hiragino Mincho ProN", "Hiragino Mincho Pro"],
    ),
    // Fullwidth forms - PowerPoint themes authored in Japanese locales
    // emit the typeface name with fullwidth Latin characters (U+FF21
    // FULLWIDTH LATIN CAPITAL LETTER A etc.). Cover both spellings so
    // the lookup hits regardless of which form the deck stores.
    (
        "ＭＳ Ｐゴシック",
        &["Hiragino Sans", "Hiragino Kaku Gothic ProN"],
    ),
    (
        "ＭＳ ゴシック",
        &["Hiragino Sans", "Hiragino Kaku Gothic ProN"],
    ),
    (
        "ＭＳ Ｐ明朝",
        &["Hiragino Mincho ProN", "Hiragino Mincho Pro"],
    ),
    (
        "ＭＳ 明朝",
        &["Hiragino Mincho ProN", "Hiragino Mincho Pro"],
    ),
    (
        "游ゴシック",
        &[
            "Hiragino Sans",
            "Hiragino Kaku Gothic ProN",
            "Hiragino Kaku Gothic Pro",
        ],
    ),
    ("游明朝", &["Hiragino Mincho ProN", "Hiragino Mincho Pro"]),
    ("メイリオ", &["Hiragino Sans", "Hiragino Kaku Gothic ProN"]),
    (
        "Malgun Gothic",
        &["Apple SD Gothic Neo", "AppleSDGothicNeo", "AppleGothic"],
    ),
    ("MalgunGothic", &["Apple SD Gothic Neo", "AppleSDGothicNeo"]),
    (
        "맑은 고딕",
        &["Apple SD Gothic Neo", "AppleSDGothicNeo", "AppleGothic"],
    ),
    ("Batang", &["AppleMyungjo", "Apple Myungjo"]),
    ("바탕", &["AppleMyungjo", "Apple Myungjo"]),
    ("Gulim", &["Apple SD Gothic Neo", "AppleGothic"]),
    ("굴림", &["Apple SD Gothic Neo", "AppleGothic"]),
    ("Dotum", &["Apple SD Gothic Neo", "AppleGothic"]),
    ("돋움", &["Apple SD Gothic Neo", "AppleGothic"]),
    // ── HY (한양정보통신) commercial fonts shipped with HWP / Office on
    // Windows. Not redistributable; map onto the closest macOS prereq
    // by glyph weight. HY신명조 = serif, HY헤드라인M = display gothic.
    (
        "HY신명조",
        &["AppleMyungjo", "Apple Myungjo", "Nanum Myeongjo"],
    ),
    (
        "HY헤드라인M",
        &[
            "Apple SD Gothic Neo",
            "Pretendard Black",
            "Pretendard ExtraBold",
            "AppleGothic",
        ],
    ),
    (
        "HY그래픽M",
        &["Apple SD Gothic Neo", "Pretendard Bold", "AppleGothic"],
    ),
    (
        "HY견고딕",
        &["Apple SD Gothic Neo", "Pretendard Black", "AppleGothic"],
    ),
    // ── KoPub (한국출판인회의) free family. Dotum (sans / 돋움) variant
    // isn't on Google Fonts; route to Apple SD Gothic Neo at matching
    // weight. KoPub Batang (서체) the install script does pull when
    // available, so the inner BufferFontResolver should hit before us
    // for the Batang ones.
    (
        "KoPub돋움체 Bold",
        &[
            "Apple SD Gothic Neo Bold",
            "Apple SD Gothic Neo",
            "Pretendard Bold",
        ],
    ),
    (
        "KoPub돋움체 Medium",
        &["Apple SD Gothic Neo", "Pretendard Medium"],
    ),
    (
        "KoPub돋움체 Light",
        &[
            "Apple SD Gothic Neo Light",
            "Apple SD Gothic Neo",
            "Pretendard Light",
        ],
    ),
    (
        "KoPubWorld돋움체 Bold",
        &[
            "Apple SD Gothic Neo Bold",
            "Apple SD Gothic Neo",
            "Pretendard Bold",
        ],
    ),
    (
        "KoPubWorld돋움체 Medium",
        &["Apple SD Gothic Neo", "Pretendard Medium"],
    ),
    (
        "KoPubWorld돋움체 Light",
        &[
            "Apple SD Gothic Neo Light",
            "Apple SD Gothic Neo",
            "Pretendard Light",
        ],
    ),
    // ── Adobe Source Han Sans / 본고딕 - installed locally as the VF
    // collection ("Source Han Sans K VF" / "본고딕 VF"). Bridge the
    // bare-name spellings the deck uses to the actual face name.
    (
        "Source Han Sans KR",
        &[
            "Source Han Sans K VF",
            "Source Han Sans K",
            "본고딕 VF",
            "본고딕",
        ],
    ),
    ("Source Han Sans K", &["Source Han Sans K VF", "본고딕 VF"]),
    ("본고딕", &["본고딕 VF", "Source Han Sans K VF"]),
    // ── Yoondesign / Rix / Monotype - paid; route to closest free.
    (
        "-윤고딕340",
        &[
            "Apple SD Gothic Neo",
            "Pretendard",
            "Spoqa Han Sans Neo Medium",
        ],
    ),
    (
        "Rix모던고딕 B",
        &[
            "Apple SD Gothic Neo Bold",
            "Pretendard Bold",
            "Spoqa Han Sans Neo Bold",
        ],
    ),
    (
        "Monotype Sorts",
        &["Wingdings", "Wingdings 2", "Apple Symbols"],
    ),
    ("Microsoft YaHei", &["PingFang SC", "Heiti SC", "STHeiti"]),
    ("Microsoft YaHei UI", &["PingFang SC", "Heiti SC"]),
    ("微软雅黑", &["PingFang SC", "Heiti SC", "STHeiti"]),
    ("SimSun", &["Songti SC", "STSong"]),
    ("宋体", &["Songti SC", "STSong"]),
    ("SimHei", &["PingFang SC", "Heiti SC", "STHeiti"]),
    ("黑体", &["PingFang SC", "Heiti SC"]),
    (
        "Microsoft JhengHei",
        &["PingFang TC", "PingFang HK", "Heiti TC"],
    ),
    ("Microsoft JhengHei UI", &["PingFang TC", "Heiti TC"]),
    ("微軟正黑體", &["PingFang TC", "PingFang HK", "Heiti TC"]),
    ("PMingLiU", &["Songti TC", "LiSong Pro", "BiauKai"]),
    ("新細明體", &["Songti TC", "LiSong Pro"]),
    ("MingLiU", &["Songti TC", "LiSong Pro"]),
    ("細明體", &["Songti TC", "LiSong Pro"]),
    // Japanese gothic - Hiragino is preinstalled since macOS 10.4.
    (
        "Noto Sans JP",
        &[
            // OS-preinstalled
            "Hiragino Sans",
            "Hiragino Kaku Gothic ProN",
            "Hiragino Kaku Gothic Pro",
            // Community OSS
            "Source Han Sans JP",
            // Pan-CJK
            "Noto Sans CJK JP",
        ],
    ),
    (
        "Noto Sans CJK JP",
        &[
            "Hiragino Sans",
            "Hiragino Kaku Gothic ProN",
            "Hiragino Kaku Gothic Pro",
            "Source Han Sans JP",
        ],
    ),
    // Japanese mincho - Hiragino Mincho preinstalled.
    (
        "Noto Serif JP",
        &[
            "Hiragino Mincho ProN",
            "Hiragino Mincho Pro",
            "Source Han Serif JP",
            "Noto Serif CJK JP",
        ],
    ),
    (
        "Noto Serif CJK JP",
        &[
            "Hiragino Mincho ProN",
            "Hiragino Mincho Pro",
            "Source Han Serif JP",
        ],
    ),
    // Korean sans-serif - Apple SD Gothic Neo preinstalled since
    // macOS 10.10. Pretendard / Nanum are community OSS.
    (
        "Noto Sans KR",
        &[
            // OS-preinstalled
            "Apple SD Gothic Neo",
            "AppleSDGothicNeo",
            "AppleGothic",
            // Community OSS
            "Pretendard",
            "Pretendard Variable",
            "NanumGothic",
            "NanumBarunGothic",
            "Source Han Sans KR",
            // Pan-CJK
            "Noto Sans CJK KR",
        ],
    ),
    (
        "Noto Sans CJK KR",
        &[
            "Apple SD Gothic Neo",
            "AppleSDGothicNeo",
            "AppleGothic",
            "Pretendard",
            "Pretendard Variable",
            "NanumGothic",
            "NanumBarunGothic",
            "Source Han Sans KR",
        ],
    ),
    // Korean serif - AppleMyungjo preinstalled.
    (
        "Noto Serif KR",
        &[
            "AppleMyungjo",
            "Apple Myungjo",
            "NanumMyeongjo",
            "Nanum Myeongjo",
            "Source Han Serif KR",
            "Noto Serif CJK KR",
        ],
    ),
    (
        "Noto Serif CJK KR",
        &[
            "AppleMyungjo",
            "Apple Myungjo",
            "NanumMyeongjo",
            "Nanum Myeongjo",
            "Source Han Serif KR",
        ],
    ),
    // Chinese Simplified - PingFang SC preinstalled since macOS 10.11.
    (
        "Noto Sans SC",
        &[
            "PingFang SC",
            "Heiti SC",
            "STHeiti",
            "Source Han Sans SC",
            "Noto Sans CJK SC",
        ],
    ),
    (
        "Noto Sans CJK SC",
        &["PingFang SC", "Heiti SC", "STHeiti", "Source Han Sans SC"],
    ),
    // Chinese Simplified serif - Songti SC / STSong preinstalled.
    (
        "Noto Serif SC",
        &[
            "Songti SC",
            "STSong",
            "Source Han Serif SC",
            "Noto Serif CJK SC",
        ],
    ),
    (
        "Noto Serif CJK SC",
        &["Songti SC", "STSong", "Source Han Serif SC"],
    ),
    // Chinese Traditional - PingFang TC preinstalled since macOS 10.11.
    (
        "Noto Sans TC",
        &[
            "PingFang TC",
            "PingFang HK",
            "Heiti TC",
            "Source Han Sans TC",
            "Noto Sans CJK TC",
        ],
    ),
    (
        "Noto Sans CJK TC",
        &[
            "PingFang TC",
            "PingFang HK",
            "Heiti TC",
            "Source Han Sans TC",
        ],
    ),
    // Chinese Traditional serif - Songti TC / LiSong preinstalled.
    (
        "Noto Serif TC",
        &[
            "Songti TC",
            "LiSong Pro",
            "BiauKai",
            "Source Han Serif TC",
            "Noto Serif CJK TC",
        ],
    ),
    (
        "Noto Serif CJK TC",
        &["Songti TC", "LiSong Pro", "BiauKai", "Source Han Serif TC"],
    ),
];
