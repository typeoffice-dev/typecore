use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Paint, Path, PathEl, Point};

use super::*;

fn end(ty: ArrowType, width: ArrowSize, length: ArrowSize) -> ArrowEnd {
    ArrowEnd { ty, width, length }
}

fn black() -> Paint {
    Paint::Solid(ResolvedColor::new(Rgb::new(0, 0, 0), 1.0))
}

/// 3 pt, as `lines` slides 19 to 23 draw their heads.
const THREE_PT: f64 = 4.0;

fn points(item: &PathItem) -> Vec<(f64, f64)> {
    item.path
        .elements()
        .iter()
        .filter_map(|el| match el {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => Some((p.x, p.y)),
            _ => None,
        })
        .collect()
}

fn head(ty: ArrowType, width: ArrowSize, length: ArrowSize, width_px: f64) -> PathItem {
    head_shape(end(ty, width, length), &black(), width_px)
        .expect("valid")
        .expect("a head")
}

/// Slide 19: a triangle is 2, 3 or 5 stroke widths long and wide, and a
/// size of width and one of length are independent.
#[test]
fn a_triangle_is_sized_in_stroke_widths() {
    let h = head(ArrowType::Triangle, ArrowSize::Sm, ArrowSize::Lg, THREE_PT);
    assert_eq!(points(&h), [(0.0, 0.0), (-20.0, -4.0), (-20.0, 4.0)]);
}

/// Slide 24: a stroke under 2 pt sizes its head as a 2 pt one does, and so
/// does one of width 0 (`testing/powerpoint-probes/text-outline-width`).
#[test]
fn a_thin_stroke_sizes_its_head_as_two_points() {
    for width_px in [0.0, 0.25 * 4.0 / 3.0, 1.0, 2.0 * 4.0 / 3.0] {
        let h = head(
            ArrowType::Triangle,
            ArrowSize::Med,
            ArrowSize::Med,
            width_px,
        );
        let p = points(&h);
        assert!(
            (p[1].0 + 8.0).abs() < 1e-9 && (p[1].1 + 4.0).abs() < 1e-9,
            "{width_px}: {p:?}"
        );
    }
}

/// Slides 20 to 22: a stealth head's notch, and a diamond and an oval
/// centred on the line's end.
#[test]
fn stealth_diamond_and_oval_take_their_measured_shapes() {
    let stealth = head(ArrowType::Stealth, ArrowSize::Med, ArrowSize::Lg, THREE_PT);
    assert!(
        points(&stealth).contains(&(-12.0, 0.0)),
        "{:?}",
        points(&stealth)
    );
    let diamond = head(ArrowType::Diamond, ArrowSize::Sm, ArrowSize::Med, THREE_PT);
    assert_eq!(
        points(&diamond),
        [(6.0, 0.0), (0.0, -4.0), (-6.0, 0.0), (0.0, 4.0)]
    );
    let oval = head(ArrowType::Oval, ArrowSize::Lg, ArrowSize::Sm, THREE_PT);
    let b = oval.path.control_bounds();
    assert!(
        (b.width - 8.0).abs() < 1e-6 && (b.height - 20.0).abs() < 1e-6,
        "{b:?}"
    );
}

/// Slide 23: an open arrow is two arms stroked at the line's width.
#[test]
fn an_open_arrow_is_stroked_at_the_lines_width() {
    let arrow = head(ArrowType::Arrow, ArrowSize::Med, ArrowSize::Med, THREE_PT);
    assert!(arrow.fill.is_none());
    let stroke = arrow.stroke.expect("a stroke");
    assert_eq!(stroke.width(), THREE_PT);
    assert_eq!(stroke.cap, LineCap::Round);
}

/// Slides 19 to 23: where the line stops under each head, at 3 pt.
#[test]
fn the_line_stops_where_powerpoint_stops_it() {
    let cut = |ty, w, l| line_cut_px(end(ty, w, l), THREE_PT);
    assert!((cut(ArrowType::Triangle, ArrowSize::Med, ArrowSize::Med) - 10.0).abs() < 1e-9);
    assert!((cut(ArrowType::Stealth, ArrowSize::Sm, ArrowSize::Med) - 8.0).abs() < 1e-9);
    assert!(cut(ArrowType::Diamond, ArrowSize::Lg, ArrowSize::Lg).abs() < 1e-9);
    assert!(cut(ArrowType::Oval, ArrowSize::Lg, ArrowSize::Lg).abs() < 1e-9);
    // An open arrow's tip centre: 2.97 pt behind the end at medium size.
    let open = cut(ArrowType::Arrow, ArrowSize::Med, ArrowSize::Med) * 0.75;
    assert!((open - 2.97).abs() < 0.01, "{open}");
}

fn line(points: &[(f64, f64)]) -> Path {
    Path::new(
        points
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| {
                let p = Point::new(x, y);
                if i == 0 {
                    PathEl::MoveTo(p)
                } else {
                    PathEl::LineTo(p)
                }
            })
            .collect(),
    )
    .expect("a line")
}

/// A head at the start points away from the line, as SVG's
/// `auto-start-reverse` turned SlideGlance 1's marker; one at the end points
/// along the line's last direction.
#[test]
fn a_head_points_out_of_the_line_at_either_end() {
    let path = line(&[(0.0, 0.0), (100.0, 0.0), (100.0, 50.0)]);
    let triangle = end(ArrowType::Triangle, ArrowSize::Med, ArrowSize::Med);
    let at = |start: bool| match placed_head(triangle, &black(), 4.0, &path, start, None) {
        Ok(Some(Item::Group(g))) => g.transform,
        other => panic!("a placed head, not {other:?}"),
    };
    // The start head turns half way round: its body runs along +x.
    let start = at(true);
    let body = start.apply(Point::new(-12.0, 0.0));
    assert!(
        (body.x - 12.0).abs() < 1e-9 && body.y.abs() < 1e-9,
        "{body:?}"
    );
    // The end head points down: its body lies above the end.
    let finish = at(false);
    let body = finish.apply(Point::new(-12.0, 0.0));
    assert!(
        (body.x - 100.0).abs() < 1e-9 && (body.y - 38.0).abs() < 1e-9,
        "{body:?}"
    );
}

#[test]
fn a_measured_axis_wins_over_the_tangent() {
    let path = line(&[(0.0, 0.0), (100.0, 0.0)]);
    let triangle = end(ArrowType::Triangle, ArrowSize::Med, ArrowSize::Med);
    let Ok(Some(Item::Group(g))) = placed_head(triangle, &black(), 4.0, &path, false, Some(90.0))
    else {
        panic!("a placed head");
    };
    let body = g.transform.apply(Point::new(-12.0, 0.0));
    assert!(
        (body.x - 100.0).abs() < 1e-9 && (body.y + 12.0).abs() < 1e-9,
        "{body:?}"
    );
}

#[test]
fn a_curve_leaves_its_start_towards_its_first_control_point() {
    let path = Path::new(vec![
        PathEl::MoveTo(Point::new(0.0, 0.0)),
        PathEl::CubicTo(
            Point::new(0.0, 10.0),
            Point::new(10.0, 10.0),
            Point::new(10.0, 0.0),
        ),
    ])
    .expect("a curve");
    assert_eq!(start_direction(&path).map(|(_, a)| a), Some(90.0));
    assert_eq!(end_direction(&path).map(|(_, a)| a), Some(-90.0));
}
