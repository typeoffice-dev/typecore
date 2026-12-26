//! What `a:bodyPr` does to the frame the words are drawn in: the turn, the
//! columns and the overflow (SlideGlance 1's `text/body/frame.rs` tests).

use typecore_draw::{Affine, Point};
use typecore_font::text_model::{
    BodyProperties, HorizontalOverflow, ParagraphAlignment, ParagraphProperties, TextVerticalType,
    VerticalAnchor, VerticalOverflow,
};

use super::*;
use crate::drawn::frame::{BodyFrame, ShapeBox, vertical_turn};

const LONG: &str = "a paragraph long enough to run well past the bottom of a short \
                    frame at full size and carry on for several more lines after it";

/// A body of `text` at 24 pt with ECMA-376's default insets, edited by
/// `edit`.
fn body_of(text: &str, edit: impl FnOnce(&mut BodyProperties)) -> TextBody {
    let mut b = body(vec![paragraph(
        ParagraphProperties::default(),
        vec![run(text, 24.0)],
    )]);
    b.body_properties = BodyProperties::default();
    edit(&mut b.body_properties);
    b
}

fn shape(width: f64, height: f64, rotation: f64) -> ShapeBox {
    ShapeBox {
        width,
        height,
        rotation,
        flip_v: false,
    }
}

fn close(a: Point, (x, y): (f64, f64)) -> bool {
    (a.x - x).abs() < 1e-9 && (a.y - y).abs() < 1e-9
}

/// The angle `map` turns the x axis by, in degrees.
fn turn_of(map: Affine) -> f64 {
    let (a, b) = (
        map.apply(Point::new(0.0, 0.0)),
        map.apply(Point::new(1.0, 0.0)),
    );
    libm::atan2(b.y - a.y, b.x - a.x)
        .to_degrees()
        .rem_euclid(360.0)
}

#[test]
fn body_rot_turns_the_words_about_the_frame_centre() {
    let bp = BodyProperties {
        rotation: 30.0,
        ..BodyProperties::default()
    };
    let f = BodyFrame::of(&bp, shape(600.0, 300.0, 0.0), (1.0, 1.0), 1.0);
    assert_eq!((f.width, f.height), (600.0, 300.0));
    assert_eq!(f.to_shape, Affine::rotate(30.0, 300.0, 150.0));
}

/// The eight slides of SlideGlance 1's `text-flip.pptx`: a vertical flip
/// adds half a turn, a horizontal one none.
#[test]
fn a_vertical_flip_adds_half_a_turn_and_a_horizontal_one_none() {
    for (flip_v, rot, own, degrees) in [
        (false, 0.0, 0.0, 0.0),
        (true, 0.0, 0.0, 180.0),
        (true, 180.0, 0.0, 0.0),
        (true, 90.0, 0.0, 270.0),
        (false, 90.0, 0.0, 90.0),
        (true, 0.0, 30.0, 180.0),
    ] {
        let bp = BodyProperties {
            rotation: rot,
            ..BodyProperties::default()
        };
        let f = BodyFrame::of(
            &bp,
            ShapeBox {
                flip_v,
                ..shape(600.0, 300.0, own)
            },
            (1.0, 1.0),
            1.0,
        );
        let off = (turn_of(f.to_shape) - degrees).rem_euclid(360.0);
        assert!(off < 1e-6 || 360.0 - off < 1e-6, "{flip_v} {rot} {own}");
        assert!(close(
            f.to_shape.apply(Point::new(300.0, 150.0)),
            (300.0, 150.0)
        ));
    }
}

#[test]
fn upright_turns_back_by_the_shape_and_stands_the_frame_up_near_a_quarter_turn() {
    let bp = BodyProperties {
        upright: true,
        ..BodyProperties::default()
    };
    for (rotation, degrees, swapped) in [
        (30.0, 330.0, false),
        (90.0, 270.0, true),
        (134.0, 226.0, true),
        (135.0, 225.0, false),
        (270.0, 90.0, true),
    ] {
        let f = BodyFrame::of(&bp, shape(600.0, 300.0, rotation), (1.0, 1.0), 1.0);
        let (w, h) = if swapped {
            (300.0, 600.0)
        } else {
            (600.0, 300.0)
        };
        assert_eq!((f.width, f.height), (w, h), "{rotation}");
        assert!(close(
            f.to_shape.apply(Point::new(w / 2.0, h / 2.0)),
            (300.0, 150.0)
        ));
        assert!((turn_of(f.to_shape) - degrees).abs() < 1e-6, "{rotation}");
    }
}

/// PowerPoint 16.114 set an upright body level in a right triangle turned by a quarter, mirrored down
/// or not (`testing/powerpoint-probes/mirrored-text`).
#[test]
fn a_vertical_flip_does_not_turn_an_upright_body() {
    let bp = BodyProperties {
        upright: true,
        ..BodyProperties::default()
    };
    for rotation in [0.0, 90.0] {
        let flipped = ShapeBox {
            flip_v: true,
            ..shape(600.0, 300.0, rotation)
        };
        let as_it_is = BodyFrame::of(&bp, shape(600.0, 300.0, rotation), (1.0, 1.0), 1.0);
        assert_eq!(BodyFrame::of(&bp, flipped, (1.0, 1.0), 1.0), as_it_is);
    }
}

#[test]
fn a_body_without_rot_or_upright_is_not_turned() {
    let f = BodyFrame::of(
        &BodyProperties::default(),
        shape(600.0, 300.0, 45.0),
        (1.0, 1.0),
        1.0,
    );
    assert_eq!(f.to_shape, Affine::IDENTITY);
}

/// A group scaling its children unevenly does not stretch their words: the
/// body is laid out in its frame as drawn, at the sizes it states.
#[test]
fn an_unevenly_scaled_group_lays_the_words_out_in_the_frame_as_drawn() {
    let bp = BodyProperties::default();
    let f = BodyFrame::of(&bp, shape(1200.0, 300.0, 0.0), (0.5, 1.0), 0.7);
    assert_eq!((f.width, f.height, f.correction), (600.0, 300.0, 1.0));
    assert_eq!(f.to_shape, Affine::scale(2.0, 1.0));
    let even = BodyFrame::of(&bp, shape(1200.0, 300.0, 0.0), (0.5, 0.5), 2.0);
    assert_eq!((even.correction, even.to_shape), (2.0, Affine::IDENTITY));
}

/// `vert` turns the layout a quarter clockwise about the frame's right
/// edge, `vert270` a quarter back about its bottom; nothing else turns.
#[test]
fn a_vertical_body_turns_its_layout_into_the_frame() {
    let vert = vertical_turn(TextVerticalType::Vert, 100.0, 200.0);
    assert!(close(vert.apply(Point::new(0.0, 0.0)), (100.0, 0.0)));
    assert!(close(vert.apply(Point::new(200.0, 100.0)), (0.0, 200.0)));
    let back = vertical_turn(TextVerticalType::Vert270, 100.0, 200.0);
    assert!(close(back.apply(Point::new(0.0, 0.0)), (0.0, 200.0)));
    assert!(close(back.apply(Point::new(200.0, 100.0)), (100.0, 0.0)));
    assert_eq!(
        vertical_turn(TextVerticalType::Horz, 1.0, 1.0),
        Affine::IDENTITY
    );
    assert_eq!(
        vertical_turn(TextVerticalType::WordArtVert, 1.0, 1.0),
        Affine::IDENTITY
    );
    let drawn = estimate(&body_of("Hi", |bp| bp.vert = TextVerticalType::Vert));
    assert_eq!(
        drawn.turn,
        vertical_turn(TextVerticalType::Vert, 960.0, 540.0)
    );
}

/// The text of every piece of `drawn`, joined.
fn drawn_text(drawn: &DrawnBody) -> String {
    pieces(drawn).iter().map(|p| p.text.as_str()).collect()
}

#[test]
fn vert_overflow_clip_keeps_only_whole_lines_that_fit() {
    let b = body_of(LONG, |bp| bp.vertical_overflow = VerticalOverflow::Clip);
    let whole = drawn_text(&draw_in(
        &body_of(LONG, |_| {}),
        (600.0, 150.0),
        &HeuristicTextMeasurer,
    ));
    let drawn = draw_in(&b, (600.0, 150.0), &HeuristicTextMeasurer);
    let kept = drawn_text(&drawn);
    assert!(!kept.is_empty() && kept.len() < whole.len(), "{kept}");
    assert!(whole.starts_with(&kept), "{kept}");
    // What is kept fits the frame's insets.
    let last = drawn.lines.last().expect("a line");
    assert!(last.baseline < 150.0 - 3.6 * PX_PER_PT, "{}", last.baseline);
}

#[test]
fn vert_overflow_ellipsis_ends_the_last_kept_line_with_an_ellipsis() {
    let b = body_of(LONG, |bp| bp.vertical_overflow = VerticalOverflow::Ellipsis);
    let kept = drawn_text(&draw_in(&b, (600.0, 150.0), &HeuristicTextMeasurer));
    assert!(
        kept.ends_with('\u{2026}') && !kept.ends_with(" \u{2026}"),
        "{kept}"
    );
}

#[test]
fn overflowing_or_fitting_words_are_not_cut() {
    // `overflow` draws every line, past the frame's bottom.
    let drawn = draw_in(
        &body_of(LONG, |_| {}),
        (600.0, 150.0),
        &HeuristicTextMeasurer,
    );
    assert!(drawn.lines.last().expect("a line").baseline > 150.0);
    let short = body_of("short", |bp| bp.vertical_overflow = VerticalOverflow::Clip);
    assert_eq!(
        drawn_text(&draw_in(&short, (600.0, 150.0), &HeuristicTextMeasurer)),
        "short"
    );
}

/// A body of `count` one-line paragraphs at 24 pt with no insets, `edit`ed.
fn one_liners(count: usize, edit: impl FnOnce(&mut BodyProperties)) -> TextBody {
    let paragraphs = (1..=count)
        .map(|i| {
            paragraph(
                ParagraphProperties::default(),
                vec![run(&format!("line {i}"), 24.0)],
            )
        })
        .collect();
    let mut b = body(paragraphs);
    edit(&mut b.body_properties);
    b
}

/// Each line drawn as its paragraph and its baseline.
fn line_places(drawn: &DrawnBody) -> Vec<(usize, f64)> {
    drawn
        .lines
        .iter()
        .map(|l| (l.paragraph, l.baseline))
        .collect()
}

/// PowerPoint 16.114 keeps the first lines that fit the frame counted from
/// the block's top and then anchors those: four paragraphs in a frame of two
/// lines, anchored at the bottom or the middle, draw the first two where a
/// body of just those two stands
/// (`testing/powerpoint-probes/bottom-clip`, the `b`, `e`, `f`, `j`, `q` and
/// `u` boxes).
#[test]
fn a_clipped_body_keeps_its_first_lines_and_anchors_them() {
    let frame = (300.0, 100.0);
    for anchor in [VerticalAnchor::B, VerticalAnchor::Ctr] {
        for overflow in [VerticalOverflow::Clip, VerticalOverflow::Ellipsis] {
            let cut = one_liners(4, |bp| {
                bp.vertical_overflow = overflow;
                bp.anchor = anchor;
            });
            let kept = one_liners(2, |bp| bp.anchor = anchor);
            let drawn = draw_in(&cut, frame, &HeuristicTextMeasurer);
            let expected = draw_in(&kept, frame, &HeuristicTextMeasurer);
            let paragraphs: Vec<usize> = drawn.lines.iter().map(|l| l.paragraph).collect();
            assert_eq!(paragraphs, vec![0, 1], "{anchor:?} {overflow:?}");
            let (got, want) = (line_places(&drawn), line_places(&expected));
            for (g, w) in got.iter().zip(&want) {
                assert!(
                    (g.1 - w.1).abs() < 1e-6,
                    "{anchor:?} {overflow:?}: {got:?} against {want:?}"
                );
            }
        }
    }
}

#[test]
fn a_bottom_anchored_body_that_fits_is_not_cut() {
    let frame = (300.0, 100.0);
    let fits = one_liners(2, |bp| {
        bp.vertical_overflow = VerticalOverflow::Clip;
        bp.anchor = VerticalAnchor::B;
    });
    let drawn = draw_in(&fits, frame, &HeuristicTextMeasurer);
    assert_eq!(drawn_text(&drawn), "line 1line 2");
}

#[test]
fn a_turned_body_keeps_its_first_columns_and_anchors_them() {
    for vert in [TextVerticalType::Vert, TextVerticalType::Vert270] {
        let frame = (100.0, 300.0);
        let cut = one_liners(4, |bp| {
            bp.vertical_overflow = VerticalOverflow::Clip;
            bp.anchor = VerticalAnchor::B;
            bp.vert = vert;
        });
        let kept = one_liners(2, |bp| {
            bp.anchor = VerticalAnchor::B;
            bp.vert = vert;
        });
        let drawn = draw_in(&cut, frame, &HeuristicTextMeasurer);
        let expected = draw_in(&kept, frame, &HeuristicTextMeasurer);
        assert_eq!(drawn.lines.len(), 2, "{vert:?}");
        for (g, w) in drawn.lines.iter().zip(&expected.lines) {
            assert!(
                (g.baseline - w.baseline).abs() < 1e-6,
                "{vert:?}: {} against {}",
                g.baseline,
                w.baseline
            );
        }
    }
}

/// Two columns: the lines the first column cannot hold start again at its
/// top, one column and one gap to the right (`text-body` probes 22 and 23).
#[test]
fn a_second_column_takes_the_lines_the_first_cannot_hold() {
    let b = body_of(&format!("{LONG} {LONG}"), |bp| {
        bp.num_col = 2;
        bp.column_spacing = Emu::new(182_880);
    });
    let drawn = draw_in(&b, (600.0, 150.0), &HeuristicTextMeasurer);
    let first = &drawn.lines[0];
    let second: Vec<_> = drawn
        .lines
        .iter()
        .filter(|l| l.pieces[0].x > 300.0)
        .collect();
    assert!(!second.is_empty(), "the words reach the second column");
    assert!((second[0].baseline - first.baseline).abs() < 1.0);
    let width = (580.8 - 19.2) / 2.0;
    assert!((second[0].pieces[0].x - (first.pieces[0].x + width + 19.2)).abs() < 1.0);
}

/// A right-aligned line in a two-column `rtlCol` body ends at its column's
/// right edge, the frame's for the first column.
#[test]
fn a_right_aligned_line_ends_at_its_columns_right_edge() {
    let mut b = body_of("short line", |bp| {
        bp.num_col = 2;
        bp.column_spacing = Emu::new(182_880);
        bp.rtl_columns = true;
    });
    b.paragraphs[0].properties.alignment = Some(ParagraphAlignment::R);
    let drawn = draw_in(&b, (600.0, 150.0), &HeuristicTextMeasurer);
    let piece = &drawn.lines[0].pieces[0];
    assert!((piece.x + piece.width - (600.0 - 9.6)).abs() < 1.0);
}

#[test]
fn horz_overflow_clip_cuts_at_the_frame_edges_only() {
    let clipped = body_of("x", |bp| bp.horizontal_overflow = HorizontalOverflow::Clip);
    assert_eq!(
        draw_in(&clipped, (600.0, 150.0), &HeuristicTextMeasurer).clip_width,
        Some(600.0)
    );
    assert_eq!(
        draw_in(
            &body_of("x", |_| {}),
            (600.0, 150.0),
            &HeuristicTextMeasurer
        )
        .clip_width,
        None
    );
}

/// A highlight moves with its line into the second column: every line of a
/// highlighted run has a band, the lines in column two among them.
#[test]
fn a_highlight_moves_with_its_line_into_the_second_column() {
    let b = body_of(&format!("{LONG} {LONG}"), |bp| {
        bp.num_col = 2;
        bp.column_spacing = Emu::new(182_880);
    });
    let all = |_: usize, _: usize| true;
    let drawn = draw_body(
        &DrawRequest {
            body: &b,
            width: 600.0,
            height: 150.0,
            correction: 1.0,
            is_table_cell: false,
            kinsoku: &Kinsoku::default(),
            equations: None,
            highlighted: &all,
        },
        &HeuristicTextMeasurer,
    );
    let second: Vec<_> = drawn
        .lines
        .iter()
        .filter(|l| l.pieces.first().is_some_and(|p| p.x > 300.0))
        .collect();
    assert!(!second.is_empty(), "the words reach column two");
    assert!(drawn.lines.iter().all(|l| l.highlight_band.is_some()));
}

/// `eaVert` and `mongolianVert` stand East Asian characters upright and are
/// both vertical; no other kind stands them upright.
#[test]
fn mongolian_vert_stands_east_asian_characters_upright_like_ea_vert() {
    use crate::drawn::layout::{is_vertical, stands_east_asian_upright};
    for vert in [TextVerticalType::EaVert, TextVerticalType::MongolianVert] {
        assert!(stands_east_asian_upright(vert), "{vert:?}");
        assert!(is_vertical(vert), "{vert:?}");
    }
    for vert in [
        TextVerticalType::Horz,
        TextVerticalType::Vert,
        TextVerticalType::Vert270,
        TextVerticalType::WordArtVert,
    ] {
        assert!(!stands_east_asian_upright(vert), "{vert:?}");
    }
}
