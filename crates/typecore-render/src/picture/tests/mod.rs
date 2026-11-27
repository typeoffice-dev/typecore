//! Pictures drawn from slides written as XML (SlideGlance 1's `image.rs`
//! tests, asserting items where SlideGlance 1 asserted SVG text).

use super::*;

#[test]
fn a_grown_outline_closing_a_rounding_error_from_its_start_keeps_its_offset() {
    // An ellipse preset's path ends a rounding error short of its start, so
    // its close is a line of no direction; the line moved out by 2/3 px stays
    // 2/3 px out all round, with no join biting in at the start.
    // The path `prst="ellipse"` gives in a 40 px square, as it computes it.
    let pt = kurbo::Point::new;
    let c = |a: (f64, f64), b: (f64, f64), e: (f64, f64)| {
        kurbo::PathEl::CurveTo(pt(a.0, a.1), pt(b.0, b.1), pt(e.0, e.1))
    };
    let els = vec![
        kurbo::PathEl::MoveTo(pt(0.0, 20.0)),
        c(
            (0.0, 14.695670203209119),
            (2.107136807308354, 9.60859194522974),
            (5.857864376269045, 5.857864376269047),
        ),
        c(
            (9.608591945229737, 2.107136807308354),
            (14.695670203209117, -3.552713678800501e-15),
            (19.999999999999996, -3.552713678800501e-15),
        ),
        c(
            (25.304329796790874, -7.105427357601002e-15),
            (30.39140805477025, 2.1071368073083505),
            (34.142135623730944, 5.857864376269042),
        ),
        c(
            (37.892863192691635, 9.608591945229733),
            (40.0, 14.695670203209112),
            (40.0, 19.999999999999993),
        ),
        c(
            (40.0, 25.30432979679087),
            (37.89286319269164, 30.391408054770245),
            (34.14213562373095, 34.14213562373094),
        ),
        c(
            (30.39140805477026, 37.89286319269163),
            (25.30432979679088, 39.999999999999986),
            (20.0, 39.999999999999986),
        ),
        c(
            (14.695670203209122, 39.999999999999986),
            (9.608591945229744, 37.89286319269163),
            (5.857864376269051, 34.14213562373094),
        ),
        c(
            (2.1071368073083576, 30.391408054770245),
            (0.0, 25.304329796790867),
            (0.0, 19.99999999999999),
        ),
        kurbo::PathEl::ClosePath,
    ];
    let path = Path::from_kurbo(&BezPath::from_vec(els)).expect("a path");
    let out = grown(&path, 2.0 / 3.0).expect("a path").expect("grown");
    for el in out.to_kurbo().elements() {
        if let Some(p) = el.end_point() {
            let r = (p - kurbo::Point::new(20.0, 20.0)).hypot();
            assert!((r - (20.0 + 2.0 / 3.0)).abs() < 0.01, "{p:?} at {r}");
        }
    }
}
