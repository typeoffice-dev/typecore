//! Double strikethrough, the underline rule of each code page and each script's single underline.

use super::*;

/// Calibri at 96 and 48 pt: single strikethrough 24.08 to 18.08 and
/// 11.96 to 8.96 pt above the baseline, double 30.08 to 24.08 with
/// 18.08 to 12.08, and 14.96 to 11.96 with 8.96 to 5.96.
#[test]
fn a_double_strikethrough_lies_either_side_of_the_single_line() {
    for (size, single, double) in [
        (96.0, (-24.08, -18.08), [(-30.08, -24.08), (-18.08, -12.08)]),
        (48.0, (-11.96, -8.96), [(-14.96, -11.96), (-8.96, -5.96)]),
    ] {
        assert_edges(
            &edges(&strike_lines(StrikeType::Single, &CALIBRI, size * PT)),
            &[single],
            "single",
        );
        assert_edges(
            &edges(&strike_lines(StrikeType::Double, &CALIBRI, size * PT)),
            &double,
            "double",
        );
    }
    assert!(strike_lines(StrikeType::None, &CALIBRI, 20.0).is_empty());
    assert!(underline_lines(UnderlineType::None, &CALIBRI, 20.0, None).is_empty());
}

#[test]
fn every_cjk_code_page_is_east_asian_and_a_latin_one_is_not() {
    let table = |version: u16, range: u32| {
        let mut t = vec![0u8; 86];
        t[0..2].copy_from_slice(&version.to_be_bytes());
        t[78..82].copy_from_slice(&range.to_be_bytes());
        t
    };
    // Japanese, Simplified Chinese, Korean Wansung, Traditional
    // Chinese and Korean Johab alike.
    for bit in 17..=21 {
        let range = code_page_range(&table(3, 1 << bit));
        assert!(range.is_some_and(east_asian_code_page), "bit {bit}");
    }
    assert!(!code_page_range(&table(3, 0x2000_01ff)).is_some_and(east_asian_code_page));
    assert_eq!(code_page_range(&table(0, 1 << 17)), None);
    assert_eq!(code_page_range(&[0, 1]), None);
}

/// CJK equality: each of the four scripts reaches the rule PowerPoint
/// drew for it, and a face naming several takes Japanese or Korean,
/// then Traditional Chinese, then Simplified Chinese.
#[test]
fn each_cjk_code_page_takes_its_own_underline_rule() {
    use UnderlineRule::{FaceMetrics, JapaneseKorean, TraditionalChinese};
    for (range, rule, face) in [
        (1 << 17, JapaneseKorean, "MS Gothic (Japanese)"),
        (1 << 19, JapaneseKorean, "Malgun Gothic (Korean Wansung)"),
        (1 << 21, JapaneseKorean, "Korean Johab"),
        (1 << 20, TraditionalChinese, "MingLiU (Traditional Chinese)"),
        (1 << 18, FaceMetrics, "SimSun (Simplified Chinese)"),
        (0x2000_01ff, FaceMetrics, "Calibri (Latin)"),
        (1 << 17 | 1 << 18, JapaneseKorean, "Hiragino Sans GB"),
        (1 << 17 | 1 << 20, JapaneseKorean, "Weibei TC"),
        (1 << 19 | 1 << 21, JapaneseKorean, "Apple SD Gothic Neo"),
        (1 << 18 | 1 << 20, TraditionalChinese, "Yuppy TC"),
        (0b1_1111 << 17, JapaneseKorean, "Arial Unicode MS"),
    ] {
        assert_eq!(UnderlineRule::of_code_pages(range), rule, "{face}");
    }
}

/// The repository's CJK face with its `OS/2.ulCodePageRange1` set to
/// `range`, so one face reaches every script's rule.
fn noto_with_code_pages(range: u32) -> FontFace {
    let mut data =
        crate::test_fonts::read("NotoSansCJKkr-Regular.otf").expect("the repository CJK face");
    let tables = usize::from(u16::from_be_bytes([data[4], data[5]]));
    let os2 = (0..tables)
        .map(|i| 12 + 16 * i)
        .find(|&record| &data[record..record + 4] == b"OS/2")
        .map(|record| {
            let b = &data[record + 8..record + 12];
            u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize
        })
        .expect("an OS/2 table");
    data[os2 + 78..os2 + 82].copy_from_slice(&range.to_be_bytes());
    FontFace::from_bytes(data, 0).expect("the patched face parses")
}

/// CJK equality, read from a face: the same face under the Japanese,
/// Korean, Simplified Chinese and Traditional Chinese code pages takes
/// each script's rule, and under a Latin one its `post` figures
/// (Noto Sans CJK KR: `post` 0.125 down, 0.05 thick).
#[test]
fn a_face_takes_the_underline_rule_of_its_code_page() {
    let ratio = face_ascender_ratio(&noto_with_code_pages(0), LineHeightSource::PowerPoint)
        .expect("the face's ascender share");
    for (range, edge, thickness, east_asian, script) in [
        (1 << 17, UnderlineEdge::Top(0.1), 0.05, true, "Japanese"),
        (1 << 19, UnderlineEdge::Top(0.1), 0.05, true, "Korean"),
        (
            1 << 18,
            UnderlineEdge::Top(0.125),
            0.05,
            true,
            "Simplified Chinese",
        ),
        (
            1 << 20,
            UnderlineEdge::Bottom(SINGLE_LINE_PITCH_EM - ratio),
            0.05,
            true,
            "Traditional Chinese",
        ),
        (1, UnderlineEdge::Top(0.125), 0.05, false, "Latin"),
    ] {
        let metrics = DecorationMetrics::of_face(&noto_with_code_pages(range));
        assert_eq!(metrics.east_asian, east_asian, "{script}");
        assert!(
            (metrics.underline_thickness - thickness).abs() < 1e-3,
            "{script}: {metrics:?}"
        );
        let close = match (metrics.underline_edge, edge) {
            (UnderlineEdge::Top(a), UnderlineEdge::Top(b))
            | (UnderlineEdge::Bottom(a), UnderlineEdge::Bottom(b)) => (a - b).abs() < 1e-3,
            _ => false,
        };
        assert!(close, "{script}: {metrics:?} against {edge:?}");
    }
}

fn metrics_under(rule: UnderlineRule, post: (f64, f64), ratio: f64) -> DecorationMetrics {
    let (underline_edge, underline_thickness) = rule.underline(post.0, post.1, Some(ratio));
    DecorationMetrics {
        underline_edge,
        underline_thickness,
        east_asian: true,
        ..DecorationMetrics::FALLBACK
    }
}

/// The single underline PowerPoint drew for one face of each script
/// (pt below the baseline, snapped to the point), against the rule its
/// code page reaches: MS Gothic (Japanese) and Malgun Gothic (Korean)
/// by the fixed tenth and twentieth of the em whatever their `post`
/// says, Microsoft JhengHei and MingLiU (Traditional Chinese) from the
/// bottom of the single line box, SimSun and Microsoft YaHei
/// (Simplified Chinese) by `post`.
#[test]
fn each_script_draws_its_single_underline_where_powerpoint_did() {
    use UnderlineRule::{FaceMetrics, JapaneseKorean, TraditionalChinese};
    /// A face, its rule, its `post` figures, its ascender share and
    /// the edges PowerPoint drew at each size.
    type Case<'a> = (
        &'a str,
        UnderlineRule,
        (f64, f64),
        f64,
        &'a [(f64, (f64, f64))],
    );
    let cases: [Case; 6] = [
        (
            "MS Gothic",
            JapaneseKorean,
            (17.0 / 256.0, 19.0 / 256.0),
            1.2 * 220.0 / 256.0,
            &[
                (96.0, (10.08, 15.08)),
                (200.0, (20.04, 30.04)),
                (48.0, (5.04, 7.04)),
            ],
        ),
        (
            "Malgun Gothic",
            JapaneseKorean,
            (400.0 / 2048.0, 119.0 / 2048.0),
            1.2 * 2229.0 / 2724.0,
            &[
                (96.0, (9.96, 14.96)),
                (300.0, (30.0, 45.0)),
                (24.0, (2.04, 3.04)),
            ],
        ),
        (
            "Microsoft JhengHei",
            TraditionalChinese,
            (178.0 / 2048.0, 119.0 / 2048.0),
            1.2 * 2203.0 / 2724.0,
            &[
                (96.0, (16.08, 22.08)),
                (300.0, (52.08, 69.08)),
                (400.0, (69.12, 92.12)),
            ],
        ),
        (
            "MingLiU",
            TraditionalChinese,
            (110.0 / 1024.0, 50.0 / 1024.0),
            1.2 * 820.0 / 1024.0,
            &[
                (96.0, (18.04, 23.04)),
                (300.0, (56.96, 71.96)),
                (400.0, (75.96, 95.96)),
            ],
        ),
        (
            "SimSun",
            FaceMetrics,
            (22.0 / 256.0, 12.0 / 256.0),
            1.2 * 220.0 / 256.0,
            &[(96.0, (8.08, 13.08)), (200.0, (17.04, 26.04))],
        ),
        (
            "Microsoft YaHei",
            FaceMetrics,
            (178.0 / 2048.0, 129.0 / 2048.0),
            1.2 * 2167.0 / 2703.0,
            &[(96.0, (8.04, 14.04)), (300.0, (26.0, 45.0))],
        ),
    ];
    for (face, rule, post, ratio, drawn) in cases {
        let metrics = metrics_under(rule, post, ratio);
        for &(size, edge) in drawn {
            assert_edges(
                &edges(&underline_lines(
                    UnderlineType::Single,
                    &metrics,
                    size * PT,
                    None,
                )),
                &[edge],
                &format!("{face} at {size} pt"),
            );
        }
    }
}
