use typecore_draw::{PathEl as El, Point as P};

use typecore_draw::kurbo::{BezPath, PathEl as KurboEl, Point as KurboPoint, Shape};

use super::*;
use crate::fill::tests::{ROUND_JOINS, opaque};
use crate::polygons::Cutting;
use crate::spec::line::{ArrowSize, ArrowType, DashStyle, LineFill};

fn outline(compound: Compound) -> OutlineSpec {
    OutlineSpec {
        width: 16.0,
        fill: LineFill::Solid(opaque("000000")),
        dash: DashStyle::Solid,
        custom_dash: None,
        cap: None,
        join: None,
        miter_limit: None,
        compound,
        inset: false,
        head: None,
        tail: None,
    }
}

fn path(points: &[(f64, f64)], closed: bool) -> Path {
    let mut els: Vec<El> = points
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| {
            let p = P::new(x, y);
            if i == 0 { El::MoveTo(p) } else { El::LineTo(p) }
        })
        .collect();
    if closed {
        els.push(El::Close);
    }
    Path::new(els).expect("a path")
}

fn line() -> Path {
    path(&[(0.0, 0.0), (200.0, 0.0)], false)
}

fn rect() -> Path {
    path(
        &[(0.0, 0.0), (200.0, 0.0), (200.0, 100.0), (0.0, 100.0)],
        true,
    )
}

fn mask(compound: Compound, geometry: &Path) -> Option<Mask> {
    stroke_mask(
        &outline(compound),
        &[geometry],
        16.0,
        200.0,
        100.0,
        &ROUND_JOINS,
    )
    .expect("valid")
}

/// The widths of the strokes of `level` the mask draws, at any depth.
fn stroke_widths(mask: &Mask, level: u8) -> Vec<f64> {
    let mut out = Vec::new();
    for item in &mask.items {
        let _ = item.visit(&mut |i| {
            if let Item::Path(p) = i
                && let Some(s) = &p.stroke
                && s.paint == grey(level)
            {
                out.push(s.width());
            }
            Ok(())
        });
    }
    out
}

fn clips(mask: &Mask) -> Vec<Clip> {
    mask.items
        .iter()
        .filter_map(|i| match i {
            Item::Group(g) => g.clip.clone(),
            _ => None,
        })
        .collect()
}

/// Slide 2: a double line is the outer thirds of the width, so a third is
/// cut from the middle on both sides alike, with no side region.
#[test]
fn a_double_line_cuts_its_middle_third() {
    let m = mask(Compound::Double, &line()).expect("a mask");
    assert_eq!(stroke_widths(&m, 0), [5.333333333333333]);
    assert!(stroke_widths(&m, 255).is_empty());
    assert!(clips(&m).is_empty());
}

/// Slide 5: a triple line keeps its outer sixths and its middle third.
#[test]
fn a_triple_line_keeps_its_middle_third() {
    let m = mask(Compound::Triple, &rect()).expect("a mask");
    assert_eq!(stroke_widths(&m, 0), [10.666666666666666]);
    assert_eq!(stroke_widths(&m, 255), [5.333333333333333]);
}

/// Slides 3 and 4: the one gap of thickThin lies right of the path and that
/// of thinThick left of it, from 1/10 to 3/10 of the width.
#[test]
fn an_unequal_line_cuts_one_side_only() {
    for compound in [Compound::ThickThin, Compound::ThinThick] {
        let m = mask(compound, &line()).expect("a mask");
        assert_eq!(clips(&m).len(), 1, "{compound:?}");
        assert_eq!(stroke_widths(&m, 0), [9.6]);
        let white = stroke_widths(&m, 255);
        assert_eq!(white.len(), 1);
        assert!((white[0] - 3.2).abs() < 1e-12, "{white:?}");
    }
}

fn region_points(clip: &Clip) -> Vec<(f64, f64)> {
    clip.path
        .elements()
        .iter()
        .filter_map(|e| match e {
            El::MoveTo(p) | El::LineTo(p) => Some((p.x, p.y)),
            _ => None,
        })
        .collect()
}

/// Slide 3: a horizontal line drawn left to right has its right side below
/// it on the page, so thickThin's gap is cut there and thinThick's above.
#[test]
fn an_open_lines_right_side_is_below_a_rightward_line() {
    let below = mask(Compound::ThickThin, &line()).expect("a mask");
    let pts = region_points(&clips(&below)[0]);
    assert!(
        pts.contains(&(200.0, 16.0)) && pts.contains(&(0.0, 16.0)),
        "{pts:?}"
    );
    let above = mask(Compound::ThinThick, &line()).expect("a mask");
    let pts = region_points(&clips(&above)[0]);
    assert!(
        pts.contains(&(200.0, -16.0)) && pts.contains(&(0.0, -16.0)),
        "{pts:?}"
    );
}

/// Slides 3 and 4: a rectangle runs clockwise on the page, so thickThin cuts
/// its gap inside it (its thick line outside) and thinThick outside it,
/// through an even-odd region around the shape.
#[test]
fn a_clockwise_outline_has_its_right_side_inside() {
    let inside = mask(Compound::ThickThin, &rect()).expect("a mask");
    assert_eq!(clips(&inside)[0].rule, FillRule::NonZero);
    let outside = mask(Compound::ThinThick, &rect()).expect("a mask");
    assert_eq!(clips(&outside)[0].rule, FillRule::EvenOdd);
    // The same rectangle traced the other way turns both round.
    let ccw = path(
        &[(0.0, 0.0), (0.0, 100.0), (200.0, 100.0), (200.0, 0.0)],
        true,
    );
    let flipped = mask(Compound::ThickThin, &ccw).expect("a mask");
    assert_eq!(clips(&flipped)[0].rule, FillRule::EvenOdd);
}

#[test]
fn a_single_line_has_no_mask() {
    assert_eq!(mask(Compound::Single, &line()), None);
}

fn triangle_tail() -> OutlineSpec {
    let mut o = outline(Compound::ThickThin);
    o.tail = Some(ArrowEnd {
        ty: ArrowType::Triangle,
        width: ArrowSize::Lg,
        length: ArrowSize::Lg,
    });
    o
}

/// The figures a document can choose stay bounded: a mask's items never exceed a
/// fixed budget, whatever the width, the coordinates or the number of
/// segments.
#[test]
fn hostile_geometry_keeps_the_mask_bounded() {
    let o = triangle_tail();
    // A width of i32::MAX EMU draws, with finite figures.
    let wide = stroke_mask(
        &o,
        &[&line()],
        i32::MAX as f64 / 9525.0,
        200.0,
        100.0,
        &ROUND_JOINS,
    )
    .expect("valid")
    .expect("a mask");
    assert!(!wide.items.is_empty());
    // A width that is no length draws nothing.
    for width in [-1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            stroke_mask(&o, &[&line()], width, 200.0, 100.0, &ROUND_JOINS),
            Ok(None),
            "{width}"
        );
    }
    // A curve reaching 1e11 px is dropped from the side regions.
    let far = Path::new(vec![
        El::MoveTo(P::new(0.0, 0.0)),
        El::CubicTo(P::new(0.0, 1e11), P::new(1e11, 1e11), P::new(1e11, 0.0)),
    ])
    .expect("a curve");
    let far_mask = stroke_mask(&o, &[&far], 4.0 / 3.0, 200.0, 100.0, &ROUND_JOINS)
        .expect("valid")
        .expect("a mask");
    assert!(far_mask.items.len() < 16, "{} items", far_mask.items.len());
    // A million segments are not each turned into a region point.
    let many: Vec<(f64, f64)> = (0..=1_000_000)
        .map(|i| (f64::from(i), f64::from(i % 2)))
        .collect();
    let many = path(&many, false);
    let many_mask = stroke_mask(&o, &[&many], 4.0 / 3.0, 200.0, 100.0, &ROUND_JOINS)
        .expect("valid")
        .expect("a mask");
    assert!(
        many_mask.items.len() < 16,
        "{} items",
        many_mask.items.len()
    );
}

/// The `connectors` probe, slide 6: PowerPoint aims a head along the chord
/// to the point one head length back on the line, not along the tangent at
/// the tip. A line that turns down 3 px before its end keeps its 12 px
/// medium triangle (3 pt line) aimed nearly along the long run, and the
/// tangent is kept for a diamond.
#[test]
fn a_head_is_aimed_along_its_chord() {
    let mut o = outline(Compound::Single);
    o.width = 4.0;
    o.tail = Some(ArrowEnd {
        ty: ArrowType::Triangle,
        width: ArrowSize::Med,
        length: ArrowSize::Med,
    });
    let bent = path(&[(0.0, 0.0), (100.0, 0.0), (100.0, 3.0)], false);
    let [head, tail] = head_axes(&o, &[&bent], 4.0);
    assert_eq!(head, None);
    // The chord's base is where the circle of 12 px round the tip (100, 3)
    // meets the long run: (100 - sqrt(144 - 9), 0).
    let expected = libm::atan2(3.0_f64, (144.0_f64 - 9.0).sqrt()).to_degrees();
    let tail = tail.expect("an axis");
    assert!((tail - expected).abs() < 1e-6, "{tail} vs {expected}");
    o.tail = Some(ArrowEnd {
        ty: ArrowType::Diamond,
        width: ArrowSize::Med,
        length: ArrowSize::Med,
    });
    assert_eq!(head_axes(&o, &[&bent], 4.0), [None, None]);
}

/// The line stops under its arrowhead: a black box over its last stretch.
#[test]
fn the_line_is_cut_under_its_head() {
    let mut o = outline(Compound::Single);
    o.width = 4.0;
    o.tail = Some(ArrowEnd {
        ty: ArrowType::Triangle,
        width: ArrowSize::Med,
        length: ArrowSize::Med,
    });
    let m = stroke_mask(&o, &[&line()], 4.0, 200.0, 100.0, &ROUND_JOINS)
        .expect("valid")
        .expect("a mask");
    let black_fills = m
        .items
        .iter()
        .filter(
            |i| matches!(i, Item::Path(p) if p.fill.as_ref().map(|f| &f.paint) == Some(&grey(0))),
        )
        .count();
    assert_eq!(black_fills, 1);
}

/// A line of width 0 has no gap to cut in it and stops under its head, the
/// box cutting it as wide as the pixel it is drawn in.
#[test]
fn a_line_of_width_0_only_stops_under_its_head() {
    let m = stroke_mask(
        &triangle_tail(),
        &[&line()],
        0.0,
        200.0,
        100.0,
        &ROUND_JOINS,
    )
    .expect("valid")
    .expect("a mask");
    assert_eq!(m.items.len(), 2, "the line kept, but for its end");
    let cut = m
        .items
        .iter()
        .find_map(|i| match i {
            Item::Path(p) if p.fill.as_ref().map(|f| &f.paint) == Some(&grey(0)) => {
                Some(p.path.to_kurbo().bounding_box())
            }
            _ => None,
        })
        .expect("a cut");
    assert!(cut.y0 <= -1.0 && cut.y1 >= 1.0, "{cut:?}");
}

/// The outline of what the line of `outline` covers along `path`, 16 px wide, as a curve to look
/// places up in.
fn covered(outline: &OutlineSpec, path: &Path) -> BezPath {
    line_area(
        outline,
        &[path],
        16.0,
        &ROUND_JOINS,
        &mut Cutting::new(1 << 24),
    )
    .expect("valid")
    .expect("an area")
    .to_kurbo()
}

fn within(area: &BezPath, (x, y): (f64, f64)) -> bool {
    area.winding(KurboPoint::new(x, y)) != 0
}

#[test]
fn a_line_covers_what_its_caps_do_and_no_less_for_its_dashes() {
    let mut o = outline(Compound::Single);
    o.dash = DashStyle::Dash;
    let area = |cap| {
        let line_of = OutlineSpec { cap, ..o.clone() };
        covered(&line_of, &line()).area().abs()
    };
    assert!((area(None) - 3200.0).abs() < 1.0);
    assert!((area(Some(Cap::Square)) - 3456.0).abs() < 1.0);
    let round = 3200.0 + std::f64::consts::PI * 64.0;
    assert!((area(Some(Cap::Round)) - round).abs() < 1.0);
}

#[test]
fn the_stripes_of_a_compound_line_are_apart_to_their_very_ends() {
    let double = outline(Compound::Double);
    let area = covered(&double, &line());
    for x in [0.01, 100.0, 199.99] {
        assert!(!within(&area, (x, 0.0)), "the gap at {x}");
        assert!(within(&area, (x, -6.0)) && within(&area, (x, 6.0)), "{x}");
    }
    // Along a path that closes it is one band.
    let square = path(&[(0.0, 0.0), (90.0, 0.0), (90.0, 90.0), (0.0, 90.0)], true);
    let area = covered(&double, &square);
    assert!(within(&area, (45.0, 0.0)) && !within(&area, (45.0, 45.0)));
}

#[test]
fn a_line_and_its_head_share_one_outline() {
    let mut o = triangle_tail();
    o.compound = Compound::Single;
    let area = covered(&o, &line());
    let outlines = area
        .elements()
        .iter()
        .filter(|el| matches!(el, KurboEl::MoveTo(_)))
        .count();
    assert_eq!(outlines, 1);
    // A large head is five lines long and wide, and ends where the line does.
    assert!(within(&area, (122.0, 38.0)) && !within(&area, (118.0, 38.0)));
    let bounds = area.bounding_box();
    assert!((bounds.x1 - 200.0).abs() < 0.1 && (bounds.height() - 80.0).abs() < 0.1);
}

#[test]
fn an_area_past_what_the_cutting_has_left_is_none() {
    let double = outline(Compound::Double);
    let left = &mut Cutting::new(4);
    let area = line_area(&double, &[&line()], 16.0, &ROUND_JOINS, left);
    assert_eq!(area, Ok(None));
    assert_eq!(left.left(), 0);
}

#[test]
fn the_box_of_a_line_holds_its_corners_its_ends_and_its_heads() {
    let bend = path(&[(0.0, 0.0), (100.0, 0.0), (100.0, 80.0)], false);
    let boxed = |o: &OutlineSpec| {
        let found = line_box(o, &[&bend], 16.0, &ROUND_JOINS);
        let found = found.expect("valid").expect("a box");
        [found.x, found.y, found.right(), found.bottom()].map(f64::round)
    };
    assert_eq!(boxed(&outline(Compound::Single)), [0.0, -8.0, 108.0, 80.0]);
    // The head points down, 40 px to either side of the line.
    assert_eq!(boxed(&triangle_tail()), [0.0, -8.0, 140.0, 80.0]);
}
