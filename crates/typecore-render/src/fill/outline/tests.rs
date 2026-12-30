use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Affine, LineCap, LineJoin, Paint, Path, PathEl, Point, Rect};

use super::*;
use crate::fill::pattern::pattern_paint;
use crate::fill::tests::{ROUND_JOINS, gradient_of, opaque, translucent};
use crate::spec::PatternSpec;
use crate::spec::line::{Compound, LineFill};

fn solid_outline() -> OutlineSpec {
    OutlineSpec {
        width: 4.0 / 3.0,
        fill: LineFill::Solid(opaque("000000")),
        dash: DashStyle::Solid,
        custom_dash: None,
        cap: None,
        join: None,
        miter_limit: None,
        compound: Compound::Single,
        inset: false,
        head: None,
        tail: None,
    }
}

fn square() -> Path {
    Path::rect(Rect::new(0.0, 0.0, 10.0, 10.0)).expect("a square")
}

fn drawn(o: &OutlineSpec, drawn_scale: f64) -> Stroke {
    stroke(o, &square(), 1.0, drawn_scale, None, &ROUND_JOINS)
        .expect("valid")
        .expect("a stroke")
}

#[test]
fn solid_outline_has_width_and_color() {
    // 12,700 EMU = 1 pt = 1.333... px at 96 DPI.
    let s = drawn(&solid_outline(), 1.0);
    assert_eq!(s.width(), 4.0 / 3.0);
    assert_eq!(
        s.paint,
        Paint::Solid(ResolvedColor::new(Rgb::new(0, 0, 0), 1.0))
    );
}

#[test]
fn outline_with_alpha_keeps_its_alpha() {
    let mut o = solid_outline();
    o.fill = LineFill::Solid(translucent("FF0000", 0.5));
    assert!(matches!(drawn(&o, 1.0).paint, Paint::Solid(c) if c.alpha == 0.5));
}

#[test]
fn outline_dash_is_a_dash_pattern() {
    let mut o = solid_outline();
    o.dash = DashStyle::Dash;
    assert!(drawn(&o, 1.0).dash.is_some());
}

#[test]
fn outline_custom_dash_overrides_preset() {
    let mut o = solid_outline();
    o.width = 1.0;
    o.custom_dash = Some(vec![2.0, 1.5]);
    let s = drawn(&o, 1.0);
    assert_eq!(
        s.dash.as_ref().map(|d| d.lengths().to_vec()),
        Some(vec![2.0, 1.5])
    );
}

/// An inset stroke goes out twice as wide for the clip to halve, and its
/// dashes keep the stated width's proportions.
#[test]
fn an_inset_stroke_is_drawn_twice_as_wide_with_its_dashes_unchanged() {
    let mut o = solid_outline();
    o.width = 2.0;
    o.inset = true;
    o.custom_dash = Some(vec![2.0, 1.5]);
    let s = drawn(&o, 2.0);
    assert_eq!(s.width(), 4.0);
    assert_eq!(
        s.dash.as_ref().map(|d| d.lengths().to_vec()),
        Some(vec![4.0, 3.0])
    );
    assert_eq!(drawn(&o, 1.0).width(), 2.0);
}

#[test]
fn custom_dash_scales_with_the_stroke_width_and_wins_over_a_preset() {
    // `a:custDash` lengths are multiples of the line width: at a 2 px stroke
    // a `[2, 1.5]` pattern is drawn as `4 3`, and the preset dash the line
    // also names is not consulted.
    let mut o = solid_outline();
    o.width = 2.0;
    o.dash = DashStyle::Dot;
    o.custom_dash = Some(vec![2.0, 1.5]);
    assert_eq!(
        drawn(&o, 1.0).dash.as_ref().map(|d| d.lengths().to_vec()),
        Some(vec![4.0, 3.0])
    );
}

#[test]
fn outline_line_cap_and_join_are_kept() {
    let mut o = solid_outline();
    o.cap = Some(Cap::Round);
    o.join = Some(Join::Bevel);
    let s = drawn(&o, 1.0);
    assert_eq!(s.cap, LineCap::Round);
    assert_eq!(s.join, LineJoin::Bevel);
}

#[test]
fn outline_gradient_is_laid_over_the_paths_box() {
    let mut o = solid_outline();
    o.fill = LineFill::Gradient(gradient_of(&[
        (0.0, opaque("FF0000")),
        (1.0, opaque("0000FF")),
    ]));
    assert!(matches!(drawn(&o, 1.0).paint, Paint::Linear(_)));
    // A level line bounds nothing: its gradient is laid over the box of the line itself, a pixel
    // wide where it states no width.
    let level = Path::new(vec![
        PathEl::MoveTo(Point::new(2.0, 5.0)),
        PathEl::LineTo(Point::new(12.0, 5.0)),
    ])
    .expect("a line");
    for (width, half) in [(o.width, o.width / 2.0), (0.0, 0.5)] {
        o.width = width;
        let drawn = stroke(&o, &level, 1.0, 1.0, None, &ROUND_JOINS)
            .expect("valid")
            .expect("a stroke");
        let Paint::Linear(gradient) = &drawn.paint else {
            panic!("a gradient: {:?}", drawn.paint);
        };
        for (corner, want) in [
            ((0.0, 0.0), (2.0, 5.0 - half)),
            ((1.0, 1.0), (12.0, 5.0 + half)),
        ] {
            let at = gradient.transform.apply(Point::new(corner.0, corner.1));
            assert!(
                (at.x - want.0).abs() < 1e-9 && (at.y - want.1).abs() < 1e-9,
                "{at:?} for {want:?}"
            );
        }
    }
}

#[test]
fn a_stroke_scale_cancels_a_groups_scale() {
    let s = stroke(&solid_outline(), &square(), 0.5, 1.0, None, &ROUND_JOINS)
        .expect("valid")
        .expect("a stroke");
    assert_eq!(s.width(), 2.0 / 3.0);
}

/// `lines` slide 16: a round cap is drawn inside its dash, so the dash gives
/// a stroke width to its caps and the space takes it; a flat and a square
/// cap keep the pattern as stated.
#[test]
fn a_capped_dash_keeps_its_caps_inside_its_length() {
    let mut o = solid_outline();
    o.dash = DashStyle::Dash;
    let w = o.width;
    for (cap, expected, drawn_cap) in [
        (Cap::Butt, vec![4.0 * w, 3.0 * w], LineCap::Butt),
        (Cap::Round, vec![3.0 * w, 4.0 * w], LineCap::Round),
        // A square cap does not lengthen PowerPoint's dashes.
        (Cap::Square, vec![4.0 * w, 3.0 * w], LineCap::Butt),
    ] {
        o.cap = Some(cap);
        let s = drawn(&o, 1.0);
        let lengths = s
            .dash
            .as_ref()
            .map(|d| d.lengths().to_vec())
            .expect("dashes");
        assert!(
            lengths
                .iter()
                .zip(&expected)
                .all(|(a, b)| (a - b).abs() < 1e-9),
            "{cap:?}: {lengths:?}"
        );
        assert_eq!(s.cap, drawn_cap);
    }
    // A dot shorter than the stroke is its caps alone.
    o.dash = DashStyle::SysDot;
    o.cap = Some(Cap::Round);
    let lengths = drawn(&o, 1.0)
        .dash
        .map(|d| d.lengths().to_vec())
        .expect("dashes");
    assert!(
        (lengths[0]).abs() < 1e-9 && (lengths[1] - 2.0 * w).abs() < 1e-9,
        "{lengths:?}"
    );
}

/// `lines` slide 1: a line stating no join is drawn round.
#[test]
fn an_unstated_join_is_round() {
    assert_eq!(drawn(&solid_outline(), 1.0).join, LineJoin::Round);
}

#[test]
fn a_line_whose_width_is_no_length_draws_nothing() {
    let mut o = solid_outline();
    for width in [-1.0, f64::NAN, f64::INFINITY] {
        o.width = width;
        assert_eq!(
            stroke(&o, &square(), 1.0, 1.0, None, &ROUND_JOINS),
            Ok(None),
            "{width}"
        );
    }
}

/// `w="0"` is the thinnest line there is, not none, and has no length to cut
/// its dashes from (`testing/powerpoint-probes/text-outline-width`).
#[test]
fn a_line_of_width_0_is_kept_and_solid() {
    let mut o = solid_outline();
    o.width = 0.0;
    o.dash = DashStyle::Dash;
    let s = drawn(&o, 1.0);
    assert_eq!(s.width(), 0.0);
    assert_eq!(s.dash, None);
}

#[test]
fn a_miter_takes_its_stated_limit_and_another_join_ignores_it() {
    let mut o = solid_outline();
    o.join = Some(Join::Miter);
    assert_eq!(drawn(&o, 1.0).miter_limit(), 4.0);
    o.miter_limit = Some(8.0);
    let s = drawn(&o, 1.0);
    assert_eq!((s.join, s.miter_limit()), (LineJoin::Miter, 8.0));
    o.join = Some(Join::Bevel);
    assert_eq!(drawn(&o, 1.0).miter_limit(), 4.0);
}

/// PowerPoint 16.114 for Mac tiled a patterned outline from the page's grid, the cells at
/// the same page places under rectangles at 36 pt and 400.75 pt
/// (`testing/powerpoint-probes/unprobed-rows`, `effects` slide 15): the stroke's tiles are
/// laid through the map to the page, as a pattern fill's are.
#[test]
fn a_patterned_outline_tiles_from_the_slides_grid() {
    let pattern = PatternSpec {
        preset: "lgCheck".to_owned(),
        foreground: opaque("000000"),
        background: opaque("FFFFFF"),
    };
    let o = OutlineSpec {
        fill: LineFill::Pattern(pattern.clone()),
        ..solid_outline()
    };
    let moved = Affine::translate(534.33, 106.67);
    let on_slide = stroke(&o, &square(), 1.0, 1.0, Some(moved), &ROUND_JOINS)
        .expect("drawn")
        .expect("a stroke");
    assert_eq!(
        on_slide.paint,
        pattern_paint(&pattern, Some(moved)).expect("a paint")
    );
    assert_ne!(
        on_slide.paint,
        pattern_paint(&pattern, None).expect("a paint")
    );
}
