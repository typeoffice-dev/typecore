use super::*;

/// The day `PowerPoint` exported the fields probe on: Saturday,
/// 10 October 2026.
fn export_day() -> Timestamp {
    Timestamp {
        year: 2026,
        month: 10,
        day: 10,
        hour: 0,
        minute: 0,
        second: 0,
        weekday: 5,
    }
}

/// What `PowerPoint` printed for each date variant on each slide of
/// `fields.pptx`, language by language.
const REFERENCE: [(&str, [&str; 9]); 6] = [
    (
        "en-US",
        [
            "10/10/26",
            "10/10/26",
            "10/10/26",
            "Saturday, October 10, 2026",
            "10 October 2026",
            "October 10, 2026",
            "10-Oct-26",
            "October 26",
            "Oct-26",
        ],
    ),
    (
        "de-DE",
        [
            "10.10.26",
            "10.10.26",
            "10.10.26",
            "Samstag, 10. Oktober 2026",
            "10/10/2026",
            "10. Oktober 2026",
            "26-10-10",
            "Oktober 26",
            "Okt-26",
        ],
    ),
    (
        "ko-KR",
        [
            "10/10/26",
            "10/10/26",
            "10/10/26",
            "2026년 October 10일 토요일",
            "단기 4359년 10월 10일",
            "2026년 10월 10일",
            "10-Oct-26",
            "2026년 10월",
            "단기 4359년 10월",
        ],
    ),
    (
        "ja-JP",
        [
            "10/10/26",
            "10/10/26",
            "10/10/26",
            "Saturday, October 10, 2026",
            "令和8年10月10日",
            "2026年10月10日",
            "10-Oct-26",
            "令和8年10月",
            "令和八年十月十日",
        ],
    ),
    (
        "zh-CN",
        [
            "10/10/26",
            "10/10/26",
            "10/10/26",
            "Saturday, October 10, 2026",
            "2026年10月10日星期六",
            "2026年10月10日星期六",
            "10-Oct-26",
            "2026年10月",
            "Oct-26",
        ],
    ),
    (
        "zh-TW",
        [
            "10/10/26",
            "10/10/26",
            "10/10/26",
            "Saturday, October 10, 2026",
            "2026年10月10日",
            "2026年10月10日星期六",
            "10-Oct-26",
            "二○二六年十月十日星期六",
            "二○二六年十月十日星期六",
        ],
    ),
];

/// Every date variant prints what `PowerPoint` printed on each slide
/// of `fields.pptx`, language by language.
#[test]
fn every_language_prints_the_reference() {
    let ts = export_day();
    let variants = [
        "datetime",
        "datetimeFigureOut",
        "datetime1",
        "datetime2",
        "datetime3",
        "datetime4",
        "datetime5",
        "datetime6",
        "datetime7",
    ];
    for (lang, expected) in REFERENCE {
        for (variant, want) in variants.iter().zip(expected) {
            assert_eq!(
                format_datetime(variant, Some(lang), &ts).as_deref(),
                Some(want),
                "{lang} {variant}"
            );
        }
    }
}

/// The two cells the export of 9 October 2026 fixes: the short date is
/// month-first and unpadded under ko-KR, day-first and padded under
/// de-DE.
#[test]
fn the_short_date_order_and_padding() {
    let ts = Timestamp {
        day: 9,
        weekday: 4,
        ..export_day()
    };
    assert_eq!(
        format_datetime("datetime1", Some("ko-KR"), &ts).as_deref(),
        Some("10/9/26")
    );
    assert_eq!(
        format_datetime("datetime1", Some("de-DE"), &ts).as_deref(),
        Some("09.10.26")
    );
    assert_eq!(
        format_datetime("datetime1", None, &ts).as_deref(),
        Some("10/9/26")
    );
}

/// A language with no table, or none at all, prints the English one;
/// Chinese is told apart by region and script.
#[test]
fn a_language_without_a_table_prints_english() {
    let ts = export_day();
    for lang in [None, Some("fr-FR"), Some("en-GB"), Some("")] {
        assert_eq!(
            format_datetime("datetime2", lang, &ts).as_deref(),
            Some("Saturday, October 10, 2026"),
            "{lang:?}"
        );
    }
    for (lang, want) in [
        ("zh-HK", "二○二六年十月十日星期六"),
        ("zh-Hant", "二○二六年十月十日星期六"),
        ("zh-SG", "2026年10月"),
        ("zh", "2026年10月"),
    ] {
        assert_eq!(
            format_datetime("datetime6", Some(lang), &ts).as_deref(),
            Some(want),
            "{lang}"
        );
    }
}

/// The Japanese era turns on its first day, and its year and the month
/// and day are written in kanji by `datetime7`.
#[test]
fn the_japanese_era_and_kanji_numerals() {
    let day = |year, month, day| Timestamp {
        year,
        month,
        day,
        ..export_day()
    };
    assert_eq!(
        format_datetime("datetime6", Some("ja-JP"), &day(2019, 4, 30)).as_deref(),
        Some("平成31年4月")
    );
    assert_eq!(
        format_datetime("datetime6", Some("ja-JP"), &day(2019, 5, 1)).as_deref(),
        Some("令和1年5月")
    );
    assert_eq!(
        format_datetime("datetime7", Some("ja-JP"), &day(2032, 12, 23)).as_deref(),
        Some("令和十四年十二月二十三日")
    );
    assert_eq!(
        format_datetime("datetime6", Some("ja-JP"), &day(1900, 1, 1)),
        None
    );
    assert_eq!(kanji_number(20).as_deref(), Some("二十"));
    assert_eq!(kanji_number(0), None);
}
