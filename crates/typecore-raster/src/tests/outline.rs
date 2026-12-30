//! Lines drawn as PowerPoint draws them: a connector's moved whole, a
//! picture's outside its frame, and the width and dashes every such line
//! keeps (`testing/powerpoint-probes/axis-edges`, `outlines`); and how thin a
//! line may be (`testing/powerpoint-probes/text-outline-width`).

use typecore_draw::{
    Affine, Coverage, EdgeMode, FaceRef, Glyph, GlyphRun, Group, PathBuilder, Point, Stroke,
};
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

/// A line from `from` to `to`, `width` wide, drawn on a 40 by 40 target
/// scaled by `scale`.
fn straight(
    (from, to): ((f64, f64), (f64, f64)),
    (width, coverage): (f64, Coverage),
    edges: EdgeMode,
    scale: f64,
) -> Raster {
    let mut b = PathBuilder::new();
    b.move_to(from.0, from.1).line_to(to.0, to.1);
    let mut stroke = Stroke::new(Paint::Solid(color("000000", 1.0)), width).expect("a stroke");
    stroke.coverage = coverage;
    let mut l = DisplayList::new(40.0 / scale, 40.0 / scale).expect("a list");
    l.items = vec![Item::Path(PathItem {
        edges,
        ..PathItem::stroked(b.finish().expect("a line"), stroke)
    })];
    render(&l, &[], scale).expect("drawn")
}

/// How many pixels wide a line crossing the row `y` of `raster` is: what its
/// pixels cover, added up.
fn across(raster: &Raster, y: u32) -> f64 {
    (0..raster.width())
        .map(|x| f64::from(px(raster, x, y)[3]) / 255.0)
        .sum()
}

#[test]
fn a_whole_line_stays_where_its_path_puts_it() {
    // The chart's gridline a pixel wide about 20.3: rows 19 and 20 cover two
    // and six samples of eight of it.
    let level = ((5.0, 20.3), (35.0, 20.3));
    for width in [0.0, 0.05, 1.2] {
        let raster = straight(level, (width, Coverage::Eighths), EdgeMode::Whole, 1.0);
        covers(&raster, 20, 18, &[0, 64, 191, 0], false, "a pixel");
    }
    let raster = straight(level, (2.6, Coverage::Eighths), EdgeMode::Whole, 1.0);
    covers(&raster, 20, 17, &[0, 64, 255, 255, 191, 0], false, "three");
}

#[test]
fn a_line_counted_by_samples_is_at_least_a_pixel_wide() {
    // An upright line that keeps its place, on a target of four pixels to a
    // unit: as wide as it states from a quarter of a unit up, and a pixel
    // under that, where one counted by area fades.
    let upright = ((5.0, 1.0), (5.0, 9.0));
    let wide = |width: f64, coverage: Coverage| {
        across(
            &straight(upright, (width, coverage), EdgeMode::Smooth, 4.0),
            20,
        )
    };
    for (width, pixels) in [
        (0.0, 1.0),
        (0.01, 1.0),
        (0.25, 1.0),
        (0.5, 2.0),
        (0.75, 3.0),
    ] {
        let drawn = wide(width, Coverage::Eighths);
        assert!((drawn - pixels).abs() < 0.02, "{width}: {drawn} pixels");
    }
    assert_eq!(wide(0.0, Coverage::Area), 0.0);
    let faded = wide(0.05, Coverage::Area);
    assert!((faded - 0.2).abs() < 0.03, "{faded} pixels");
}

#[test]
fn a_line_of_no_width_is_a_pixel_of_the_target_it_is_fitted_to() {
    let mut l = DisplayList::new(40.0, 40.0).expect("a list");
    let mut stroke = Stroke::new(Paint::Solid(color("000000", 1.0)), 0.0).expect("a stroke");
    stroke.coverage = Coverage::Eighths;
    l.items = vec![Item::Path(PathItem {
        edges: EdgeMode::Crisp,
        frame: Some(Rect::new(10.0, 10.0, 20.0, 20.0)),
        ..PathItem::stroked(rect(10.0, 10.0, 20.0, 20.0), stroke)
    })];
    covers(&drawn(&l), 20, 8, &[0, 0, 255, 0], true, "left side");
}

/// An `H` of 32 px outlined `width` wide and not filled, drawn through `at`
/// with `coverage`.
fn outlined_letter((width, coverage): (f64, Coverage), at: Affine) -> Raster {
    let faces = faces();
    let mut l = DisplayList::new(40.0, 40.0).expect("a list");
    let face = l
        .add_face(FaceRef {
            family: "DejaVu Sans".to_owned(),
            weight: 400,
            italic: false,
        })
        .expect("a face");
    let glyph = Glyph {
        id: faces[0].glyph_index('H').expect("an H").0,
        cluster: 0,
        x: 0.0,
        y: 0.0,
        advance: 24.0,
        rotate: 0.0,
    };
    let mut run = GlyphRun::new(
        face,
        32.0,
        Point::new(6.0, 32.0),
        "H".to_owned(),
        vec![glyph],
    )
    .expect("a run");
    let mut stroke = Stroke::new(Paint::Solid(color("000000", 1.0)), width).expect("a stroke");
    stroke.coverage = coverage;
    run.stroke = Some(stroke);
    let mut group = Group::new(vec![Item::Glyphs(run)]);
    group.transform = at;
    l.items = vec![Item::Group(group)];
    render(&l, &faces, 1.0).expect("drawn")
}

#[test]
fn a_line_round_letters_is_whole_pixels_wide_and_at_least_one() {
    // The row through the upper half of the H's two stems crosses the line
    // four times.
    for (width, pixels) in [(0.0, 1.0), (0.05, 1.0), (1.4, 1.0), (1.5, 2.0), (2.4, 2.0)] {
        let raster = outlined_letter((width, Coverage::Eighths), Affine::IDENTITY);
        let ink = across(&raster, 13) / 4.0;
        assert!((ink - pixels).abs() < 0.03, "{width}: {ink} pixels");
    }
    // Slanted letters keep the area their line covers: the slant gives a
    // pixel as much as an upright letter's.
    let slanted = Affine::translate(8.0, 0.0).then(Affine::skew_x(-12.0));
    let ink = across(&outlined_letter((0.05, Coverage::Eighths), slanted), 13) / 4.0;
    assert!((0.95..1.1).contains(&ink), "slanted: {ink} pixels");
    // The stroke that emboldens a face is as wide as it states.
    let ink = across(
        &outlined_letter((0.5, Coverage::Area), Affine::IDENTITY),
        13,
    ) / 4.0;
    assert!((ink - 0.5).abs() < 0.03, "{ink} pixels");
}
