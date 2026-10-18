//! Lines drawn as PowerPoint draws them: a connector's moved whole, a
//! picture's outside its frame, and the width and dashes every such line
//! keeps (`testing/powerpoint-probes/axis-edges`, `outlines`).

use slideglance_draw::{EdgeMode, PathBuilder, Stroke};
use vello_cpu::kurbo::{self, Shape};

use super::*;
use crate::outline::line_fit;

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
        let at = kurbo::Affine::scale(scale);
        let (_, target) = line_fit(EdgeMode::Crisp, &path, style.width, at, None)
            .expect("a uniform scale")
            .stroke(&path, &style, at);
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
        let at = kurbo::Affine::IDENTITY;
        let (_, target) = line_fit(EdgeMode::Crisp, &circle, width, at, None)
            .expect("a uniform scale")
            .stroke(&circle, &style, at);
        assert_eq!(target.width, n, "width {width}");
    }
}

/// `path` stroked black `width` wide with `edges` against `frame`, drawn
/// on a 40 by 40 target.
fn framed(path: Path, width: f64, edges: EdgeMode, frame: Rect) -> Raster {
    let stroke = Stroke::new(Paint::Solid(color("000000", 1.0)), width).expect("a stroke");
    let mut l = DisplayList::new(40.0, 40.0).expect("a list");
    l.items = vec![Item::Path(PathItem {
        edges,
        frame: Some(frame),
        ..PathItem::stroked(path, stroke)
    })];
    drawn(&l)
}

#[test]
fn a_crisp_outline_fits_its_geometry_to_the_box_on_the_grid() {
    // A box from 10.3 to 30.3 across and 10.3 to 20.0 down, its line 2.55
    // px wide (3 whole pixels): the top edge's band centres on 10.5, the
    // bottom's on 20.5, so the box grows from 9.7 to 10 px. A side inside it
    // at 14.55 lands where the fitted box puts it, on 10.5 + 4.25 * 10 / 9.7
    // = 14.881, its band 13.381 to 16.381 with a partly painted pixel at
    // each end: not crisp on 15.5 as a side moved on its own would be, nor
    // on 14.75 where moving the box without fitting it would put it
    // (`remaining`: an unfilled arrow's shaft).
    let frame = Rect::new(10.3, 10.3, 20.0, 9.7);
    let mut b = PathBuilder::new();
    b.move_to(10.3, 10.3)
        .line_to(30.3, 10.3)
        .line_to(30.3, 20.0)
        .line_to(10.3, 20.0)
        .close()
        .move_to(10.3, 14.55)
        .line_to(25.0, 14.55);
    let raster = framed(b.finish().expect("a path"), 2.55, EdgeMode::Crisp, frame);
    covers(&raster, 20, 8, &[0, 255, 255, 255, 0], false, "top side");
    covers(
        &raster,
        20,
        12,
        &[0, 158, 255, 255, 97, 0],
        false,
        "inner side",
    );
    covers(
        &raster,
        20,
        18,
        &[0, 255, 255, 255, 0],
        false,
        "bottom side",
    );
}

#[test]
fn an_inset_line_lies_on_whole_pixels_inside_its_frame() {
    // A frame from 10.3 to 30.3, its inset line 2.55 px wide (3 whole
    // pixels) given on the path PowerPoint's PDF strokes: the left side
    // centres on the whole pixel 10 + 1, its band 9.5 to 12.5, the right on
    // 30 + 1 - 1, its band 28.5 to 31.5 (`outlines`).
    let frame = Rect::new(10.3, 10.3, 20.0, 20.0);
    let by = 2.55 / 2.0 - 3048.0 / 9525.0;
    let path = rect(10.3 + by, 10.3 + by, 20.0 - 2.0 * by, 20.0 - 2.0 * by);
    let raster = framed(path, 2.55, EdgeMode::Inset, frame);
    covers(
        &raster,
        20,
        8,
        &[0, 127, 255, 255, 127, 0],
        true,
        "left side",
    );
    covers(
        &raster,
        20,
        27,
        &[0, 127, 255, 255, 127, 0],
        true,
        "right side",
    );
    covers(
        &raster,
        20,
        8,
        &[0, 127, 255, 255, 127, 0],
        false,
        "top side",
    );
}

#[test]
fn a_picture_line_on_other_geometry_fits_the_box_of_the_rectangle_rule() {
    // A circle picture over a frame from 10.3 to 26.3, its line 2.45 px wide
    // (2 whole pixels) on the circle moved out by half the width, from 9.075
    // to 27.525: the line's box takes the edges a rectangle's line would,
    // 10 - 1.225 and 26 + 1.225 on quarter pixels, 8.75 and 27.25
    // (`remaining`: a picture's ellipse).
    let width = 2.45;
    let circle = kurbo::Circle::new((18.3, 18.3), 8.0 + width / 2.0).to_path(0.001);
    let style = kurbo::Stroke::new(width);
    let at = kurbo::Affine::IDENTITY;
    let (moved, target) = line_fit(EdgeMode::Outside, &circle, width, at, None)
        .expect("a uniform scale")
        .stroke(&circle, &style, at);
    let b = moved.bounding_box();
    for (got, want) in [(b.x0, 8.75), (b.y0, 8.75), (b.x1, 27.25), (b.y1, 27.25)] {
        assert!((got - want).abs() < 1e-6, "{b:?}");
    }
    assert_eq!(target.width, 2.0);
}
