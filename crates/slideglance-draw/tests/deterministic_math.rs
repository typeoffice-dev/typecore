//! The display list's transcendental results pinned to the bits `libm`
//! gives, at angles where macOS's own math library gives others (sine of
//! 26 degrees, cosine of 33.1, tangent of 1.1). A rotation, a skew, an arc
//! and a round-joined stroke outline (both through the vendored kurbo) are
//! computed here; a call that went back to std's float methods changes them
//! on this platform and fails the pin. The proof that every target computes
//! the same bits is the consistency run (`testing/consistency`).

use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::{Affine, LineJoin, Paint, PathBuilder, PathEl, Point, Stroke};

/// FNV-1a over the bits of `values`.
fn fnv(values: impl IntoIterator<Item = f64>) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for v in values {
        for byte in v.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

fn coordinates(els: &[PathEl]) -> Vec<f64> {
    let mut out = Vec::new();
    for el in els {
        match *el {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => out.extend([p.x, p.y]),
            PathEl::QuadTo(a, b) => out.extend([a.x, a.y, b.x, b.y]),
            PathEl::CubicTo(a, b, c) => out.extend([a.x, a.y, b.x, b.y, c.x, c.y]),
            PathEl::Close => {}
        }
    }
    out
}

#[test]
fn rotations_and_skews_take_libms_bits() {
    let mut values = Vec::new();
    for degrees in [26.0, 33.1, 19.2, 1.1] {
        values.extend(Affine::rotate(degrees, 3.0, 5.0).matrix());
        values.extend(Affine::skew_x(degrees).matrix());
        values.extend(Affine::skew_y(degrees).matrix());
        let (sx, sy) = Affine::rotate(degrees, 0.0, 0.0).axis_scales();
        values.extend([sx, sy]);
    }
    assert_eq!(
        fnv(values),
        0xaecc7ed8a6db9958,
        "the transforms' bits moved"
    );
}

#[test]
fn an_arc_and_a_round_stroke_outline_take_libms_bits() {
    let mut builder = PathBuilder::new();
    builder
        .move_to(10.0, 20.0)
        .arc_to((40.0, 25.0), 26.0, false, true, Point::new(70.0, 45.0))
        .arc_to((15.0, 15.0), 0.0, true, false, Point::new(30.0, 80.0));
    let arc = builder.finish().expect("a path");
    let mut stroke =
        Stroke::new(Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0))), 7.3).expect("a stroke");
    stroke.join = LineJoin::Round;
    let outline = arc.stroke_outline(&stroke, 0.01).expect("an outline");
    let mut values = coordinates(arc.elements());
    values.extend(coordinates(outline.elements()));
    assert_eq!(
        fnv(values),
        0x1077dcc2bde9b46,
        "the arc's or the outline's bits moved"
    );
}
