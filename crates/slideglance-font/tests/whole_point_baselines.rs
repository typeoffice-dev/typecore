//! Every baseline lies a whole number of points below the top of its
//! block, as PowerPoint draws it.
//!
//! The readings are PowerPoint 16.113 for Mac's own PDF of three one-line
//! paragraphs per box, each box's top carrying a fraction of a point:
//! the three baselines of each box, in whole points below the block's top
//! (every reading lay within the 0.12 pt the PDF rounds to of a whole
//! point). CJK equality: Korean (`Hang`, Malgun Gothic), Japanese
//! (`Jpan`, Yu Gothic), Simplified Chinese (`Hans`, Microsoft YaHei) and
//! Traditional Chinese (`Hant`, Microsoft JhengHei) are held to the same
//! table beside Latin (Calibri), at the same sizes and spacings.

use slideglance_font::text_block::{
    PX_PER_PT, SINGLE_LINE_PITCH_EM, baseline_on_whole_point_pt, first_baseline_offset_pt,
};
use slideglance_font::text_model::{Paragraph, ParagraphProperties, RunProperties, TextRun};
use slideglance_font::{BlockAnchor, BlockBox, HeuristicTextMeasurer, Kinsoku, place_paragraphs};
use slideglance_units::Pt;

const SIZES: [f64; 14] = [
    10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 18.0, 20.0, 24.0, 28.0, 32.0, 40.0, 54.0,
];

/// One face's readings: its `usWinAscent` and `usWinDescent`, then the
/// three baselines at every size in `SIZES`, at 100 % and at 90 %.
struct Face {
    name: &'static str,
    win: (f64, f64),
    single: [[i32; 3]; 14],
    ninety: [[i32; 3]; 14],
}

const FACES: [Face; 5] = [
    Face {
        name: "Calibri (Latn)",
        win: (1950.0, 550.0),
        single: [
            [9, 21, 33],
            [10, 24, 37],
            [11, 26, 40],
            [12, 28, 43],
            [13, 30, 47],
            [14, 32, 50],
            [15, 34, 53],
            [17, 38, 60],
            [19, 43, 67],
            [22, 51, 80],
            [26, 60, 93],
            [30, 68, 107],
            [37, 85, 133],
            [51, 115, 180],
        ],
        ninety: [
            [8, 19, 30],
            [9, 21, 33],
            [10, 23, 36],
            [11, 25, 39],
            [11, 27, 42],
            [12, 28, 45],
            [13, 30, 48],
            [15, 34, 54],
            [16, 38, 60],
            [20, 46, 71],
            [23, 53, 83],
            [26, 61, 95],
            [33, 76, 119],
            [44, 102, 161],
        ],
    },
    Face {
        name: "Malgun Gothic (Hang)",
        win: (2229.0, 495.0),
        single: [
            [10, 22, 34],
            [11, 24, 37],
            [12, 26, 41],
            [13, 28, 44],
            [14, 31, 47],
            [15, 33, 51],
            [16, 35, 54],
            [18, 39, 61],
            [20, 44, 68],
            [24, 52, 81],
            [27, 61, 95],
            [31, 70, 108],
            [39, 87, 135],
            [53, 118, 183],
        ],
        ninety: [
            [9, 19, 30],
            [9, 21, 33],
            [10, 23, 36],
            [11, 25, 39],
            [12, 27, 42],
            [13, 29, 45],
            [14, 31, 48],
            [16, 35, 54],
            [17, 39, 60],
            [21, 47, 73],
            [24, 54, 85],
            [28, 62, 97],
            [34, 78, 121],
            [47, 105, 163],
        ],
    },
    Face {
        name: "Yu Gothic (Jpan)",
        win: (2017.0, 619.0),
        single: [
            [9, 21, 33],
            [10, 23, 37],
            [11, 25, 40],
            [12, 28, 43],
            [13, 30, 46],
            [14, 32, 50],
            [15, 34, 53],
            [17, 38, 60],
            [18, 42, 66],
            [22, 51, 80],
            [26, 59, 93],
            [29, 68, 106],
            [37, 85, 133],
            [50, 114, 179],
        ],
        ninety: [
            [8, 19, 30],
            [9, 21, 33],
            [10, 23, 36],
            [11, 25, 39],
            [11, 26, 42],
            [12, 28, 45],
            [13, 30, 48],
            [15, 34, 53],
            [16, 38, 59],
            [19, 45, 71],
            [23, 53, 83],
            [26, 60, 95],
            [32, 76, 119],
            [44, 102, 160],
        ],
    },
    Face {
        name: "Microsoft YaHei (Hans)",
        win: (2167.0, 536.0),
        single: [
            [10, 22, 34],
            [11, 24, 37],
            [12, 26, 40],
            [13, 28, 44],
            [13, 30, 47],
            [14, 32, 50],
            [15, 35, 54],
            [17, 39, 61],
            [19, 43, 67],
            [23, 52, 81],
            [27, 61, 94],
            [31, 69, 108],
            [38, 86, 134],
            [52, 117, 182],
        ],
        ninety: [
            [8, 19, 30],
            [9, 21, 33],
            [10, 23, 36],
            [11, 25, 39],
            [12, 27, 42],
            [13, 29, 45],
            [13, 31, 48],
            [15, 35, 54],
            [17, 38, 60],
            [20, 46, 72],
            [24, 54, 84],
            [27, 62, 96],
            [34, 77, 120],
            [45, 104, 162],
        ],
    },
    Face {
        name: "Microsoft JhengHei (Hant)",
        win: (2203.0, 521.0),
        single: [
            [10, 22, 34],
            [11, 24, 37],
            [12, 26, 40],
            [13, 28, 44],
            [14, 30, 47],
            [15, 33, 51],
            [16, 35, 54],
            [17, 39, 61],
            [19, 43, 67],
            [23, 52, 81],
            [27, 61, 94],
            [31, 69, 108],
            [39, 87, 135],
            [52, 117, 182],
        ],
        ninety: [
            [9, 19, 30],
            [9, 21, 33],
            [10, 23, 36],
            [11, 25, 39],
            [12, 27, 42],
            [13, 29, 45],
            [14, 31, 48],
            [15, 35, 54],
            [17, 39, 60],
            [20, 46, 72],
            [24, 54, 84],
            [27, 62, 96],
            [34, 77, 120],
            [46, 104, 163],
        ],
    },
];

/// At 150 % the first baseline sits a quarter of the box above the
/// bottom whatever the face, so every face read the same.
const ONE_AND_A_HALF: [[i32; 3]; 14] = [
    [14, 32, 50],
    [15, 35, 54],
    [16, 38, 59],
    [18, 41, 64],
    [19, 44, 69],
    [20, 47, 74],
    [22, 50, 79],
    [24, 57, 89],
    [27, 63, 99],
    [32, 76, 119],
    [38, 88, 139],
    [43, 101, 158],
    [54, 126, 198],
    [73, 170, 267],
];

/// The three baselines the line boxes and the whole-point rule give for
/// a top-held box of three lines of one size.
fn baselines(ratio: f64, size: f64, spacing: f64) -> [i32; 3] {
    let first = first_baseline_offset_pt(size, ratio, spacing, false, true);
    let pitch = spacing * size * SINGLE_LINE_PITCH_EM;
    [0.0, 1.0, 2.0].map(|k| {
        let pt = baseline_on_whole_point_pt(first + k * pitch);
        assert!(pt.fract() == 0.0, "{pt} is not a whole point");
        #[allow(clippy::cast_possible_truncation)]
        let whole = pt as i32;
        whole
    })
}

#[test]
fn every_baseline_lies_on_the_whole_point_powerpoint_draws_it_on() {
    let mut wrong = Vec::new();
    let mut read = 0;
    for face in &FACES {
        let ratio = SINGLE_LINE_PITCH_EM * face.win.0 / (face.win.0 + face.win.1);
        for (spacing, table) in [
            (1.0, &face.single),
            (0.9, &face.ninety),
            (1.5, &ONE_AND_A_HALF),
        ] {
            for (size, want) in SIZES.iter().zip(table) {
                read += 3;
                let ours = baselines(ratio, *size, spacing);
                if ours != *want {
                    wrong.push(format!(
                        "{} at {size} pt, spacing {spacing}: ours {ours:?}, PowerPoint {want:?}",
                        face.name
                    ));
                }
            }
        }
    }
    assert_eq!(read, 630);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The offset is held to the hundredth of a point before it is rounded:
/// Calibri's second line at 11 pt falls 23.496 pt down and is drawn at
/// 24, and a half goes down the block.
#[test]
fn a_baseline_is_held_to_the_hundredth_before_it_is_rounded() {
    assert_eq!(baseline_on_whole_point_pt(23.496), 24.0);
    assert_eq!(baseline_on_whole_point_pt(23.494), 23.0);
    assert_eq!(baseline_on_whole_point_pt(13.5), 14.0);
    assert_eq!(baseline_on_whole_point_pt(27.4943), 27.0);
    assert_eq!(baseline_on_whole_point_pt(16.848), 17.0);
}

fn paragraph(text: &str, size: f64) -> Paragraph {
    Paragraph {
        runs: vec![TextRun {
            text: text.to_owned(),
            properties: RunProperties {
                font_size: Some(Pt::new(size)),
                ..RunProperties::default()
            },
            field_type: None,
        }],
        properties: ParagraphProperties::default(),
        end_para_run_properties: None,
    }
}

/// The placement draws every line on a whole point below its block's
/// top, where the anchor put the block, fraction and all: held at the
/// top, in the middle and at the bottom of a box whose inset carries a
/// fraction of a point.
#[test]
fn placed_baselines_lie_whole_points_below_the_blocks_top() {
    let paragraphs = [
        paragraph("one", 11.0),
        paragraph("two", 11.0),
        paragraph("three", 13.0),
    ];
    for anchor in [BlockAnchor::Top, BlockAnchor::Centre, BlockAnchor::Bottom] {
        let placed = place_paragraphs(
            &paragraphs,
            BlockBox {
                width: 400.0,
                height: 300.37,
                margin_left: 0.0,
                margin_right: 0.0,
                margin_top: 4.77,
                margin_bottom: 4.77,
                anchor,
                is_table_cell: false,
            },
            18.0,
            true,
            0.0,
            1.0,
            false,
            &Kinsoku::default(),
            &HeuristicTextMeasurer,
        );
        assert_eq!(placed.len(), 3);
        let block_top = placed[0].top;
        for line in &placed {
            let below = (line.baseline - block_top) / PX_PER_PT;
            assert!(
                (below - below.round()).abs() < 1e-9,
                "{anchor:?}: a baseline {below} pt below the block's top"
            );
        }
        // Held away from the top, the block's top keeps its fraction.
        if anchor != BlockAnchor::Top {
            let top_pt = block_top / PX_PER_PT;
            assert!(
                (top_pt - top_pt.round()).abs() > 0.01,
                "{anchor:?}: {top_pt}"
            );
        }
    }
}

/// The first baselines of three paragraphs in `family` at `size`, in pt
/// below the block's top, as a render with no faces places them.
fn placed_without_faces(family: &str, size: f64) -> Vec<f64> {
    let paragraphs: Vec<Paragraph> = (0..3)
        .map(|_| {
            let mut para = paragraph("Hx", size);
            para.runs[0].properties.font_family = Some(family.to_owned());
            para.runs[0].properties.font_family_ea = Some(family.to_owned());
            para
        })
        .collect();
    let placed = place_paragraphs(
        &paragraphs,
        BlockBox {
            width: 2000.0,
            height: 2000.0,
            margin_left: 0.0,
            margin_right: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            anchor: BlockAnchor::Top,
            is_table_cell: false,
        },
        18.0,
        true,
        0.0,
        1.0,
        false,
        &Kinsoku::default(),
        &HeuristicTextMeasurer,
    );
    placed
        .iter()
        .map(|line| ((line.baseline - placed[0].top) / PX_PER_PT * 1e6).round() / 1e6)
        .collect()
}

/// A render with no faces (the metrics table) places Calibri's lines on
/// the points PowerPoint draws them on, at every size of the table
/// above: the table divides the single line by the face's Windows
/// metrics, as the measurer holding the face does. Where it took the
/// table's ascender over the em (0.952) instead, 9 of the 14 sizes put a
/// line a point low: 10 pt's first on 10 and 28 pt's on 27.
#[test]
fn a_render_without_faces_places_calibris_lines_where_powerpoint_does() {
    let calibri = &FACES[0];
    let mut wrong = Vec::new();
    for (size, want) in SIZES.iter().zip(&calibri.single) {
        let ours = placed_without_faces("Calibri", *size);
        let want: Vec<f64> = want.iter().map(|&pt| f64::from(pt)).collect();
        if ours != want {
            wrong.push(format!("{size} pt: ours {ours:?}, PowerPoint {want:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The underlines fixture in PowerPoint 16.113 for Mac: Noto Sans CJK KR
/// at 36 pt, in Korean, Japanese, Simplified and Traditional Chinese
/// runs, drawn 34.92 to 35.04 pt below its block's top, and Calibri at
/// 28 pt drawn 26.04 below. A render with no faces puts each on the same
/// whole point. CJK equality: the table's Noto CJK face of each of the
/// four scripts (Jpan, Hang, Hans, Hant) is held to the one reading.
#[test]
fn a_render_without_faces_places_the_underline_fixtures_lines_where_powerpoint_does() {
    for family in [
        "Noto Sans CJK JP",
        "Noto Sans CJK KR",
        "Noto Sans CJK SC",
        "Noto Sans CJK TC",
    ] {
        assert_eq!(placed_without_faces(family, 36.0)[0], 35.0, "{family}");
    }
    assert_eq!(placed_without_faces("Calibri", 28.0)[0], 26.0);
}
