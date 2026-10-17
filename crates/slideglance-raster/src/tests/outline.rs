//! Lines drawn as PowerPoint draws them: a connector's moved whole, a
//! picture's outside its frame, and the width and dashes every such line
//! keeps (`testing/powerpoint-probes/axis-edges`, `outlines`).

use slideglance_draw::{EdgeMode, PathBuilder, Stroke};
use vello_cpu::kurbo::{self, Shape};

use super::*;
use crate::outline::snapped_stroke;

/// `path` stroked black `width` wide with `edges`, drawn on a 40 by 40
/// target.
fn line(path: Path, width: f64, edges: EdgeMode) -> Raster {
    let stroke = Stroke::new(Paint::Solid(color("000000", 1.0)), width).expect("a stroke");
    let mut l = DisplayList::new(40.0, 40.0).expect("a list");
    l.items = vec![Item::Path(PathItem {
        edges,
        ..PathItem::stroked(path, stroke)
    })];
    drawn(&l)
}

/// Asserts that the pixels from `from` along a row (`across` the
/// columns) or a column cover what `expected` states, out of 255, within
/// a level of anti-aliasing noise.
fn covers(raster: &Raster, at: u32, from: u32, expected: &[u8], row: bool, what: &str) {
    for (i, want) in expected.iter().enumerate() {
        let i = u32::try_from(i).expect("a short run");
        let a = if row {
            px(raster, from + i, at)[3]
        } else {
            px(raster, at, from + i)[3]
        };
        assert!(
            a.abs_diff(*want) <= 3,
            "{what}: pixel {} covers {a}, not {want}",
            from + i
        );
    }
}

#[test]
fn an_anchored_line_moves_whole_onto_the_band_of_its_corner() {
    // A bent connector 2.55 px wide (3 whole pixels) whose box starts at
    // 10.3: the corner moves to the band centre 10.5, 0.2 on each axis,
    // so the first segment is crisp and the others, a fractional number of
    // pixels from it, are not.
    let mut b = PathBuilder::new();
    b.move_to(10.3, 10.3)
        .line_to(17.175, 10.3)
        .line_to(17.175, 18.55)
        .line_to(24.0, 18.55);
    let raster = line(b.finish().expect("a path"), 2.55, EdgeMode::Anchored);
    // The first segment at 10.5: rows 9 to 11 whole.
    covers(
        &raster,
        13,
        8,
        &[0, 255, 255, 255, 0],
        false,
        "first segment",
    );
    // The middle at 17.375: 15.875 to 18.875.
    covers(
        &raster,
        14,
        15,
        &[32, 255, 255, 223, 0],
        true,
        "middle segment",
    );
    // The last at 18.75: 17.25 to 20.25.
    covers(&raster, 21, 17, &[191, 255, 255, 64], false, "last segment");
}

#[test]
fn an_anchored_straight_line_draws_the_band_of_a_crisp_one() {
    for (width, at) in [(1.146, 20.3), (2.55, 20.3), (4.583, 20.75), (2.0, 20.5)] {
        let mut b = PathBuilder::new();
        b.move_to(5.0, at).line_to(35.0, at);
        let path = b.finish().expect("a line");
        let anchored = line(path.clone(), width, EdgeMode::Anchored);
        let crisp = line(path, width, EdgeMode::Crisp);
        for y in 10..30 {
            assert_eq!(
                px(&anchored, 20, y),
                px(&crisp, 20, y),
                "width {width} at {at}, row {y}"
            );
        }
    }
}

#[test]
fn a_picture_line_lies_outside_its_frame_on_a_quarter_pixel() {
    // A frame from 10.3 to 26.3, its line drawn on the frame grown by half
    // the width: each side centred on the edge rounded to a whole pixel and
    // moved out by half the stated width, rounded to a quarter pixel.
    let outside = |width: f64| {
        let out = width / 2.0;
        line(
            rect(10.3 - out, 10.3 - out, 16.0 + width, 16.0 + width),
            width,
            EdgeMode::Outside,
        )
    };
    // 2.45 px (2 whole pixels): left centre 10 - 1.225 on 8.75, right
    // 26 + 1.225 on 27.25.
    let raster = outside(2.45);
    covers(&raster, 18, 6, &[0, 64, 255, 191, 0], true, "left side");
    covers(&raster, 18, 25, &[0, 191, 255, 64, 0], true, "right side");
    covers(&raster, 18, 6, &[0, 64, 255, 191, 0], false, "top side");
    // 4 px: the band 6 to 10 whole.
    let raster = outside(4.0);
    covers(
        &raster,
        18,
        5,
        &[0, 255, 255, 255, 255, 0],
        true,
        "left side",
    );
    covers(
        &raster,
        18,
        25,
        &[0, 255, 255, 255, 255, 0],
        true,
        "right side",
    );
}

#[test]
fn a_crisp_outline_keeps_the_dash_lengths_of_its_stated_width() {
    // A dashed line 2.55 px wide is drawn 3 pixels wide and repeats every
    // 17.85 pixels, as the stated width's dashes do, not every 21.
    let style = kurbo::Stroke::new(2.55).with_dashes(0.0, [10.2, 7.65]);
    let path = kurbo::BezPath::from_vec(vec![
        kurbo::PathEl::MoveTo(kurbo::Point::new(0.0, 10.3)),
        kurbo::PathEl::LineTo(kurbo::Point::new(40.0, 10.3)),
    ]);
    for scale in [1.0, 2.0] {
        let (_, target) =
            snapped_stroke(&path, &style, kurbo::Affine::scale(scale)).expect("a uniform scale");
        assert_eq!(target.width, (2.55 * scale).round());
        assert_eq!(
            target.dash_pattern.as_slice(),
            &[10.2 * scale, 7.65 * scale],
            "scale {scale}"
        );
    }
}

#[test]
fn a_crisp_outline_rounds_the_width_of_its_curves() {
    // An ellipse or a rounded rectangle's arcs are drawn at the rounded
    // width: 2.45 draws 2, 2.55 draws 3.
    let circle = kurbo::Circle::new((20.0, 20.0), 12.0).to_path(0.01);
    for (width, n) in [(1.2, 1.0), (2.45, 2.0), (2.55, 3.0), (3.3, 3.0)] {
        let style = kurbo::Stroke::new(width);
        let (_, target) =
            snapped_stroke(&circle, &style, kurbo::Affine::IDENTITY).expect("a uniform scale");
        assert_eq!(target.width, n, "width {width}");
    }
}
