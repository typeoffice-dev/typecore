//! How a body's line boxes step (SlideGlance 1's `text/layout.rs`
//! `LineBoxes` tests): a turned body's columns on the whole points its line
//! boxes step to, and an upright body's first column offset by its face's
//! centre, for Japanese, Korean, Simplified and Traditional Chinese alike.

use crate::drawn::line_boxes::LineBoxes;
use crate::text_block::PX_PER_PT;

/// The three columns of a turned (`vert`) box, in pt from its right edge,
/// as PowerPoint 16.113.4 for Mac drew them from 14 to 40 pt
/// (`testing/powerpoint-probes/vertical-text`, `turned`: each box wrapped
/// from one paragraph and in three paragraphs of one line read the same,
/// and `vert270` the same from its left edge): the face's first baseline,
/// 1.2 of the size split by its Windows ascent and descent, then the
/// exact steps, each drawn on the whole point nearest. CJK equality:
/// Korean (Noto Sans CJK KR, Malgun Gothic), Japanese (Yu Gothic),
/// Simplified (Microsoft YaHei) and Traditional Chinese (Microsoft
/// JhengHei) beside Latin (Calibri).
#[test]
fn turned_columns_stand_where_powerpoint_drew_them_for_every_script() {
    const SIZES: [f64; 7] = [14.0, 16.0, 18.0, 22.0, 24.0, 32.0, 40.0];
    /// A face, its Windows ascent and descent, and its columns at `SIZES`.
    type Readings = (&'static str, (f64, f64), [[f64; 3]; 7]);
    let faces: [Readings; 6] = [
        (
            "Noto Sans CJK KR",
            (1160.0, 288.0),
            [
                [13.0, 30.0, 47.0],
                [15.0, 35.0, 54.0],
                [17.0, 39.0, 61.0],
                [21.0, 48.0, 74.0],
                [23.0, 52.0, 81.0],
                [31.0, 69.0, 108.0],
                [38.0, 86.0, 134.0],
            ],
        ),
        (
            "Malgun Gothic",
            (2229.0, 495.0),
            [
                [14.0, 31.0, 47.0],
                [16.0, 35.0, 54.0],
                [18.0, 39.0, 61.0],
                [22.0, 48.0, 74.0],
                [24.0, 52.0, 81.0],
                [31.0, 70.0, 108.0],
                [39.0, 87.0, 135.0],
            ],
        ),
        (
            "Yu Gothic",
            (2017.0, 619.0),
            [
                [13.0, 30.0, 46.0],
                [15.0, 34.0, 53.0],
                [17.0, 38.0, 60.0],
                [20.0, 47.0, 73.0],
                [22.0, 51.0, 80.0],
                [29.0, 68.0, 106.0],
                [37.0, 85.0, 133.0],
            ],
        ),
        (
            "Microsoft YaHei",
            (2167.0, 536.0),
            [
                [13.0, 30.0, 47.0],
                [15.0, 35.0, 54.0],
                [17.0, 39.0, 61.0],
                [21.0, 48.0, 74.0],
                [23.0, 52.0, 81.0],
                [31.0, 69.0, 108.0],
                [38.0, 86.0, 134.0],
            ],
        ),
        (
            "Microsoft JhengHei",
            (2203.0, 521.0),
            [
                [14.0, 30.0, 47.0],
                [16.0, 35.0, 54.0],
                [17.0, 39.0, 61.0],
                [21.0, 48.0, 74.0],
                [23.0, 52.0, 81.0],
                [31.0, 69.0, 108.0],
                [39.0, 87.0, 135.0],
            ],
        ),
        (
            "Calibri",
            (1950.0, 550.0),
            [
                [13.0, 30.0, 47.0],
                [15.0, 34.0, 53.0],
                [17.0, 38.0, 60.0],
                [21.0, 47.0, 73.0],
                [22.0, 51.0, 80.0],
                [30.0, 68.0, 107.0],
                [37.0, 85.0, 133.0],
            ],
        ),
    ];
    let mut wrong = Vec::new();
    for (face, (ascent, descent), table) in faces {
        for (size, want) in SIZES.iter().zip(table) {
            let first = size * 1.2 * ascent / (ascent + descent);
            let mut boxes = LineBoxes::new(first, true);
            let mut at = boxes.first_offset_px() / PX_PER_PT;
            let mut got = vec![(at * 1e6).round() / 1e6];
            for _ in 0..2 {
                at += boxes.drawn_step_px(size * 1.2, 0.0) / PX_PER_PT;
                got.push((at * 1e6).round() / 1e6);
            }
            if got != want {
                wrong.push(format!(
                    "{face} {size} pt: ours {got:?}, PowerPoint {want:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The first column of an upright body stands `round(0.6 size) +
/// round(centre size)` points from the edge, for the centres of the four
/// scripts' faces (0.342 Yu Gothic, 0.424 Malgun Gothic, 0.400 Microsoft
/// YaHei, 0.410 Microsoft JhengHei), against the offsets PowerPoint drew
/// (`vertical.pptx`, slides 34 to 37).
#[test]
fn upright_columns_stand_where_powerpoint_drew_them_for_every_script() {
    let faces: [(&str, f64, [f64; 12]); 4] = [
        (
            "Jpan",
            0.3416,
            [
                11.0, 13.0, 15.0, 17.0, 19.0, 21.0, 22.0, 25.0, 27.0, 28.0, 30.0, 32.0,
            ],
        ),
        (
            "Hang",
            0.4233,
            [
                12.0, 14.0, 17.0, 19.0, 20.0, 22.0, 24.0, 27.0, 29.0, 31.0, 33.0, 34.0,
            ],
        ),
        (
            "Hans",
            0.3984,
            [
                12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 30.0, 32.0, 34.0,
            ],
        ),
        (
            "Hant",
            0.4106,
            [
                12.0, 14.0, 17.0, 18.0, 20.0, 22.0, 24.0, 27.0, 28.0, 30.0, 32.0, 34.0,
            ],
        ),
    ];
    for (script, centre, offsets) in faces {
        for (index, want) in offsets.iter().enumerate() {
            let size = 12.0 + 2.0 * index as f64;
            let boxes = LineBoxes::new(0.0, true).with_upright_columns(size, centre);
            let got = boxes.first_offset_px() / PX_PER_PT;
            assert!(
                (got - want).abs() < 1e-9,
                "{script} {size} pt: {got} != {want}"
            );
        }
    }
    let mut boxes = LineBoxes::new(0.0, true).with_upright_columns(18.0, 0.4233);
    for want in [21.0, 22.0] {
        let got = boxes.drawn_step_px(21.6, 0.0) / PX_PER_PT;
        assert!((got - want).abs() < 1e-9, "{got} != {want}");
    }
}
