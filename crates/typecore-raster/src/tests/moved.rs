//! What moves with a line drawn on the pixels: its arrowheads and the mask
//! splitting it into compound lines, a compound inset line's place, a line
//! in a 3D scene, and a geometry laid out again in the moved box
//! (`testing/powerpoint-probes/axis-edges`, `remaining` and `residue`).

use typecore_draw::{EdgeMode, Group, Growth, Mask, MaskKind, PathBuilder, Snap, Stroke};
use vello_cpu::kurbo;

use super::*;

fn black() -> Paint {
    Paint::Solid(color("000000", 1.0))
}

fn grey(level: &str) -> Paint {
    Paint::Solid(color(level, 1.0))
}

/// A 40 by 40 list of `items` drawn at scale 1.
fn drawn40(items: Vec<Item>) -> Raster {
    let mut l = DisplayList::new(40.0, 40.0).expect("a list");
    l.items = items;
    drawn(&l)
}

/// The coverage of each pixel from `from` along row `y`, or column `x`
/// when `row` is false.
fn run(raster: &Raster, at: u32, from: u32, len: u32, row: bool) -> Vec<u8> {
    (from..from + len)
        .map(|i| {
            if row {
                px(raster, i, at)[3]
            } else {
                px(raster, at, i)[3]
            }
        })
        .collect()
}

fn assert_run(got: &[u8], want: &[u8], what: &str) {
    assert!(
        got.iter().zip(want).all(|(g, w)| g.abs_diff(*w) <= 3),
        "{what}: {got:?}, not {want:?}"
    );
}

fn flat_line(x0: f64, x1: f64, y: f64) -> Path {
    let mut b = PathBuilder::new();
    b.move_to(x0, y).line_to(x1, y);
    b.finish().expect("a path")
}

fn line_item(path: Path, width: f64, edges: EdgeMode, frame: Option<Rect>) -> PathItem {
    PathItem {
        edges,
        frame,
        ..PathItem::stroked(path, Stroke::new(black(), width).expect("a stroke"))
    }
}

#[test]
fn an_arrowhead_moves_with_its_connector() {
    // A connector at 10.3, 2.55 px wide (3 whole pixels), moved 0.2 on each
    // axis so its corner lands on the band centre 10.5: a head filled from
    // 28.3 to 32.3 across and 8.3 to 12.3 down moves with it, to 28.5 and
    // 32.5, half a pixel at each side (`remaining`: straight connectors with
    // a tail, the head's centre on the moved line in every phase).
    let path = flat_line(10.3, 30.3, 10.3);
    let mut heads = Group::new(vec![filled(rect(28.3, 8.3, 4.0, 4.0), "000000")]);
    heads.snap = Some(Box::new(Snap {
        edges: EdgeMode::Anchored,
        path: path.clone(),
        width: 2.55,
        frame: None,
    }));
    let raster = drawn40(vec![
        Item::Path(line_item(path, 2.55, EdgeMode::Anchored, None)),
        Item::Group(heads),
    ]);
    assert_run(
        &run(&raster, 30, 8, 5, false),
        &[127, 255, 255, 255, 127],
        "head down",
    );
    assert_run(
        &run(&raster, 10, 32, 2, true),
        &[127, 0],
        "head's right edge",
    );
}

#[test]
fn a_compound_lines_gaps_lie_at_their_fractions_of_the_whole_width() {
    // A connector 5.6 px wide on 10.0 is drawn 6 whole pixels wide, from 7
    // to 13; its `dbl` gap, a third of the width about the centre, is cut at
    // a third of the 6 pixels, 9 to 11, as PowerPoint 16.114 cuts it
    // (`residue`: compound lines at 9.167 device pixels), not at a third of
    // 5.6, which leaves a fifteenth of a pixel of line at each side of it.
    let path = flat_line(5.0, 35.0, 10.0);
    let mut gap = Stroke::new(grey("000000"), 5.6 / 3.0).expect("a stroke");
    gap.cap = typecore_draw::LineCap::Butt;
    let mut group = Group::new(vec![Item::Path(line_item(
        path.clone(),
        5.6,
        EdgeMode::Anchored,
        None,
    ))]);
    group.mask = Some(Box::new(Mask {
        kind: MaskKind::Luminance,
        items: vec![
            filled(rect(-10.0, -10.0, 60.0, 60.0), "FFFFFF"),
            Item::Path(PathItem::stroked(path.clone(), gap)),
        ],
    }));
    group.snap = Some(Box::new(Snap {
        edges: EdgeMode::Anchored,
        path,
        width: 5.6,
        frame: None,
    }));
    let raster = drawn40(vec![Item::Group(group)]);
    assert_run(
        &run(&raster, 20, 6, 8, false),
        &[0, 255, 255, 0, 0, 255, 255, 0],
        "across the line",
    );
}

#[test]
fn a_compound_inset_line_lies_a_pixel_further_in() {
    // The inset line of `an_inset_line_lies_on_whole_pixels_inside_its_frame`
    // made compound: its left band 10.5 to 13.5, its right 27.5 to 30.5, a
    // whole pixel further in than one line's (`remaining`: compound inset
    // lines at 6 and 7 device pixels, every side and phase).
    let frame = Rect::new(10.3, 10.3, 20.0, 20.0);
    let by = 2.55 / 2.0 - 3048.0 / 9525.0;
    let path = rect(10.3 + by, 10.3 + by, 20.0 - 2.0 * by, 20.0 - 2.0 * by);
    let raster = drawn40(vec![Item::Path(line_item(
        path,
        2.55,
        EdgeMode::InsetCompound,
        Some(frame),
    ))]);
    let band = [0, 127, 255, 255, 127, 0];
    assert_run(&run(&raster, 20, 9, 6, true), &band, "left side");
    assert_run(&run(&raster, 20, 26, 6, true), &band, "right side");
    assert_run(&run(&raster, 20, 9, 6, false), &band, "top side");
}

#[test]
fn a_line_in_a_3d_scene_fills_its_box_rounded_out() {
    // A rectangle from 10.3 to 30.3 with a 3 px line in a 3D scene: its
    // outer box, 8.8 to 31.8, is fitted to 8 to 32, so the outer edge lies
    // on the whole pixel 8 and the line, 3 px wide and anti-aliased, ends
    // at 8 + 3 * 24 / 23 = 11.13 inside (`residue`: centred lines on
    // rectangles with a 3D scene, the outer edge on whole pixels at every
    // phase, the inner one anti-aliased).
    let frame = Rect::new(10.3, 10.3, 20.0, 20.0);
    let path = rect(10.3, 10.3, 20.0, 20.0);
    let raster = drawn40(vec![Item::Path(line_item(
        path,
        3.0,
        EdgeMode::Scene,
        Some(frame),
    ))]);
    assert_run(
        &run(&raster, 20, 7, 6, true),
        &[0, 255, 255, 255, 33, 0],
        "left side",
    );
    assert_run(
        &run(&raster, 20, 27, 6, true),
        &[0, 33, 255, 255, 255, 0],
        "right side",
    );
}

#[test]
fn a_line_of_no_width_in_a_3d_scene_is_a_pixel_wide() {
    // The box of a line a pixel wide, 9.8 to 30.8, is fitted to 9 to 31.
    let frame = Rect::new(10.3, 10.3, 20.0, 20.0);
    let path = rect(10.3, 10.3, 20.0, 20.0);
    let raster = drawn40(vec![Item::Path(line_item(
        path,
        0.0,
        EdgeMode::Scene,
        Some(frame),
    ))]);
    assert_run(&run(&raster, 20, 8, 4, true), &[0, 255, 12, 0], "left side");
    let right = &[0, 12, 255, 0];
    assert_run(&run(&raster, 20, 28, 4, true), right, "right side");
}

#[test]
fn a_geometry_is_laid_out_again_in_the_moved_box() {
    // A box 20 by 9.7 at 10, its line 2.55 px wide (3 whole pixels), moved
    // to 10.5 to 30.5 across and 10.5 to 20.5 down, and a side inside it at
    // half the box's shorter side, 14.85. Laid out again in the moved box,
    // 20 by 10, the side lies at 10.5 + 5 = 15.5, crisp; stretching each
    // axis would put it at 15.35, off the grid (`remaining`: a cube's front
    // face, up to 0.126 px apart).
    let shape = |w: f64, h: f64| {
        let side = 10.0 + w.min(h) / 2.0;
        let mut b = PathBuilder::new();
        b.move_to(10.0, 10.0)
            .line_to(10.0 + w, 10.0)
            .line_to(10.0 + w, 10.0 + h)
            .line_to(10.0, 10.0 + h)
            .close()
            .move_to(side, 10.0)
            .line_to(side, 10.0 + h);
        b.finish().expect("a path")
    };
    let frame = Rect::new(10.0, 10.0, 20.0, 9.7);
    let item = PathItem {
        growth: Some(Box::new(Growth {
            wider: shape(21.0, 9.7),
            taller: shape(20.0, 10.7),
        })),
        ..line_item(shape(20.0, 9.7), 2.55, EdgeMode::Crisp, Some(frame))
    };
    let raster = drawn40(vec![Item::Path(item)]);
    assert_run(
        &run(&raster, 15, 13, 5, true),
        &[0, 255, 255, 255, 0],
        "inner side",
    );
}

fn sampled(mut item: PathItem) -> PathItem {
    if let Some(stroke) = item.stroke.as_mut() {
        stroke.coverage = typecore_draw::Coverage::Eighths;
    }
    item
}

fn vertical(x: f64) -> Path {
    let mut b = PathBuilder::new();
    b.move_to(x, 5.0).line_to(x, 30.0);
    b.finish().expect("a path")
}

#[test]
fn a_sampled_line_counts_eight_samples_a_pixel() {
    // A smooth line 4 px wide about 12.3, from 10.3 to 14.3: pixel 10 holds
    // the six samples right of 0.3 (192), pixel 14 the two left of it (64),
    // where the area would paint 178 and 77 (`coverage`: 99.4 % of the
    // pixels a slanted line's edge crosses).
    let raster = drawn40(vec![Item::Path(sampled(line_item(
        vertical(12.3),
        4.0,
        EdgeMode::Smooth,
        None,
    )))]);
    assert_run(
        &run(&raster, 20, 9, 7, true),
        &[0, 192, 255, 255, 255, 64, 0],
        "across",
    );
}

#[test]
fn a_sampled_line_halfway_between_two_widths_takes_the_lower() {
    // A crisp line 2.5 px wide about 10.3: its band is placed as one 3 px
    // wide, about 10.5, and drawn 2 px wide, from 9.5 to 11.5, as PowerPoint
    // draws a 6 pt line at 330 dpi 27 px wide (`residue2`).
    let raster = drawn40(vec![Item::Path(sampled(line_item(
        vertical(10.3),
        2.5,
        EdgeMode::Anchored,
        None,
    )))]);
    assert_run(
        &run(&raster, 20, 8, 5, true),
        &[0, 128, 255, 128, 0],
        "across",
    );
}

#[test]
fn an_open_arrowhead_widens_with_its_line_and_keeps_its_tip() {
    // A connector at 10.0 from 5.0 to 29.5, 2.6 px wide (3 whole pixels),
    // moved 0.5 on each axis to the band centres, with an open head whose
    // arms meet at 45 degrees, mitred, so the miter's outer point is the
    // line's end. Moved and widened to 3 px with the line, the arms cross a
    // row 3 * sqrt 2 px wide, not 2.6 * sqrt 2, and move back so the outer
    // point stays on the moved end, 30.0: the column right of it stays
    // empty (`residue2`: open arrowheads' arms the whole width wide, the tip
    // on the line's end).
    let path = flat_line(5.0, 29.5, 10.0);
    let tip = 29.5 - 1.3 / std::f64::consts::FRAC_1_SQRT_2;
    let mut arms = PathBuilder::new();
    arms.move_to(tip - 6.0, 4.0)
        .line_to(tip, 10.0)
        .line_to(tip - 6.0, 16.0);
    let mut stroke = Stroke::new(black(), 2.6)
        .expect("a stroke")
        .with_miter_limit(10.0)
        .expect("a limit");
    stroke.join = typecore_draw::LineJoin::Miter;
    let mut head = Group::new(vec![Item::Path(PathItem::stroked(
        arms.finish().expect("a path"),
        stroke,
    ))]);
    head.snap = Some(Box::new(Snap {
        edges: EdgeMode::Anchored,
        path,
        width: 2.6,
        frame: None,
    }));
    let raster = drawn40(vec![Item::Group(head)]);
    let arm: u32 = run(&raster, 6, 15, 12, true)
        .iter()
        .map(|&v| u32::from(v))
        .sum();
    let want = 3.0 * std::f64::consts::SQRT_2 * 255.0;
    assert!(
        (f64::from(arm) - want).abs() < 0.15 * 255.0,
        "arm {arm}, not {want}"
    );
    let row = run(&raster, 10, 28, 3, true);
    assert!(row[1] > 150 && row[2] < 8, "around the tip: {row:?}");
}

#[test]
fn an_inset_line_in_a_3d_scene_takes_the_nearest_whole_pixels() {
    // A rectangle from 10.3 to 30.3, its inset line 3 px wide on the path
    // PowerPoint's PDF strokes: the line's outer box, 10.3 - 3048 EMU, 9.98,
    // lands on the nearest whole pixel, 10, and the line, 3 px wide and
    // stretched with the box from 20.64 to 21 px, ends at 13.05 (`residue2`:
    // inset lines in a 3D scene, the same at every phase).
    let frame = Rect::new(10.3, 10.3, 20.0, 20.0);
    let by = 1.5 - 3048.0 / 9525.0;
    let path = rect(10.3 + by, 10.3 + by, 20.0 - 2.0 * by, 20.0 - 2.0 * by);
    let raster = drawn40(vec![Item::Path(line_item(
        path,
        3.0,
        EdgeMode::SceneInset,
        Some(frame),
    ))]);
    let left = run(&raster, 20, 9, 5, true);
    assert!(
        left[0] < 3
            && left[1] > 250
            && left[2] > 250
            && left[3] > 250
            && (5..25).contains(&left[4]),
        "{left:?}"
    );
}

#[test]
fn a_sampled_outline_of_many_segments_is_scanned_by_its_active_ones() {
    // A tall outline whose right side zigzags through 150 000 segments over
    // 4000 px: each sample row meets the two or three segments spanning
    // it, so the scan finishes in moments where meeting every segment on
    // each of the 32 000 sample rows would not.
    let (segments, height) = (150_000_u32, 4000.0);
    let mut b = kurbo::BezPath::new();
    b.move_to((0.0, 0.0));
    for i in 0..segments {
        let x = if i % 2 == 0 { 10.0 } else { 30.0 };
        b.line_to((x, f64::from(i) * height / f64::from(segments)));
    }
    b.line_to((0.0, height));
    b.close_path();
    let started = std::time::Instant::now();
    let runs = crate::sampled::runs(&b, 40, 4000).expect("within the segment bound");
    assert!(!runs.is_empty());
    assert!(
        started.elapsed() < std::time::Duration::from_secs(5),
        "took {:?}",
        started.elapsed()
    );
}

#[test]
fn a_sampled_line_with_too_many_dashes_is_covered_by_area() {
    // A line 10^6 px long dashed every 0.002 px would be stroked into 10^9
    // dashes before its outline could be scanned; past the bound it is
    // covered by area, and an ordinary dashed line is still sampled.
    let line = kurbo::BezPath::from_vec(vec![
        kurbo::PathEl::MoveTo(kurbo::Point::new(0.0, 10.0)),
        kurbo::PathEl::LineTo(kurbo::Point::new(1.0e6, 10.0)),
    ]);
    let dense = kurbo::Stroke::new(1.0).with_dashes(0.0, [0.001, 0.001]);
    assert!(!crate::sampled::dashes_bounded(&line, &dense));
    let short = kurbo::BezPath::from_vec(vec![
        kurbo::PathEl::MoveTo(kurbo::Point::new(0.0, 10.0)),
        kurbo::PathEl::LineTo(kurbo::Point::new(40.0, 10.0)),
    ]);
    let ordinary = kurbo::Stroke::new(1.0).with_dashes(0.0, [4.0, 2.0]);
    assert!(crate::sampled::dashes_bounded(&short, &ordinary));
}

#[test]
fn an_inset_line_placed_by_the_frame_lies_where_a_compound_one_would() {
    // A shape's inset line 2.55 px wide (3 whole pixels) on its geometry
    // moved in by 1.275 inside a frame from 10.3 to 30.3: the frame moved in,
    // 11.575 to 29.025, is fitted to the compound rule's band centres, 12
    // and 28, so the left side's band runs 10.5 to 13.5, as a rectangle's
    // compound line does (`residue3`: a right arrow's, a star's and a
    // chevron's single inset lines, a pixel further in than a rectangle's).
    let frame = Rect::new(10.3, 10.3, 20.0, 20.0);
    let half = 1.275;
    let path = rect(
        10.3 + half,
        10.3 + half,
        20.0 - 2.0 * half,
        20.0 - 2.0 * half,
    );
    let raster = drawn40(vec![Item::Path(line_item(
        path,
        2.55,
        EdgeMode::InsetShape,
        Some(frame),
    ))]);
    let band = [0, 127, 255, 255, 127, 0];
    assert_run(&run(&raster, 20, 9, 6, true), &band, "left side");
    assert_run(&run(&raster, 20, 26, 6, true), &band, "right side");
}

#[test]
fn an_over_dense_dash_is_drawn_as_its_line_at_the_dashes_share() {
    // A line 10^6 px long dashed every 0.002 px, half on: no stroker is
    // handed its 5 x 10^8 dashes; the solid line is drawn at half its
    // opacity, as PowerPoint draws a pattern far finer than a pixel
    // (`dense`), by area and by samples alike.
    for coverage in [
        typecore_draw::Coverage::Area,
        typecore_draw::Coverage::Eighths,
    ] {
        let mut stroke = Stroke::new(black(), 4.0).expect("a stroke");
        stroke.dash = Some(typecore_draw::Dash::new(vec![0.001, 0.001], 0.0).expect("a dash"));
        stroke.coverage = coverage;
        let started = std::time::Instant::now();
        let raster = drawn40(vec![Item::Path(PathItem::stroked(
            flat_line(0.0, 1.0e6, 20.0),
            stroke,
        ))]);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "took {:?}",
            started.elapsed()
        );
        assert_run(&run(&raster, 20, 10, 1, true), &[128], "the line's middle");
    }
}
