//! Pictures drawn from pages written as XML (SlideGlance 1's `image.rs`
//! tests, asserting items where SlideGlance 1 asserted SVG text).

use std::sync::Arc;

use typecore_draw::{ImageData, PathEl as DrawnEl, Point};

use super::*;
use crate::fill::tests::ROUND_JOINS;
use crate::picture_data::PictureData;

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

/// A picture of 100 by 50 pixels cropped by `src`, stretched into its frame.
fn cropped(src: RelRect) -> PictureSpec {
    PictureSpec {
        data: PictureData {
            image: ImageData {
                format: ImageFormat::Png,
                bytes: Arc::from(&b"p"[..]),
                width: 100,
                height: 50,
            },
            dpi: None,
        },
        tile: None,
        src_rect: Some(src),
        stretch: Some(RelRect::default()),
        alpha: 1.0,
        rotate_with_shape: true,
        effects: None,
    }
}

/// The parts [`cut_off`] draws of `pic` in a frame of 200 by 100 px.
fn cut_parts(pic: PictureSpec) -> Option<Group> {
    let spec = FillSpec::Picture(Box::new(pic.clone()));
    let input = Body {
        frame: Frame {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 100.0,
            rotation: 0.0,
            flip_h: false,
            flip_v: false,
        },
        spec: &spec,
        geometry: None,
        outline: None,
        to_page: Affine::IDENTITY,
        stroke_scale: 1.0,
        drawing_defaults: ROUND_JOINS,
    };
    let mut list = DisplayList::new(400.0, 400.0).expect("a list");
    match cut_off(&pic, &input, &mut list).expect("drawn")? {
        Item::Group(group) => Some(group),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_parts_a_crop_cuts_off_are_the_whole_picture_less_the_frame() {
    // A quarter cut from the left and the right: the whole picture is 400 px wide about the
    // frame.
    let group = cut_parts(cropped(RelRect {
        left: 0.25,
        top: 0.0,
        right: 0.25,
        bottom: 0.0,
    }))
    .expect("parts");
    let whole = Rect::new(-100.0, 0.0, 400.0, 100.0);
    match group.items.as_slice() {
        [Item::Picture(p)] => {
            assert_eq!(p.dest(), whole);
            assert_eq!(p.source(), None);
        }
        other => panic!("{other:?}"),
    }
    let clip = group.clip.expect("a clip");
    assert_eq!(clip.rule, FillRule::EvenOdd);
    let moves: Vec<Point> = clip
        .path
        .elements()
        .iter()
        .filter_map(|el| match el {
            DrawnEl::MoveTo(p) => Some(*p),
            _ => None,
        })
        .collect();
    assert_eq!(moves, [Point::new(-100.0, 0.0), Point::new(0.0, 0.0)]);
}

#[test]
fn an_unread_picture_shows_no_part_cut_off() {
    let mut pic = cropped(RelRect::default());
    pic.data.image.format = ImageFormat::Unread;
    assert!(cut_parts(pic).is_none());
}

#[test]
fn the_parts_cut_off_stand_between_two_greys() {
    let filter = greyed(Rect::new(0.0, 0.0, 10.0, 10.0)).expect("a filter");
    let [
        Primitive::ColorMatrix {
            matrix: ColorMatrix::Matrix(m),
            ..
        },
    ] = filter.primitives()
    else {
        panic!("{filter:?}");
    };
    let drawn = |rgba: [f64; 4]| -> [f64; 4] {
        [0, 1, 2, 3].map(|row: usize| {
            let at = row * 5;
            let sum: f64 = (0..4).map(|c| m[at + c] * rgba[c]).sum();
            ((sum + m[at + 4]) * 255.0).round()
        })
    };
    assert_eq!(drawn([0.0, 0.0, 0.0, 1.0]), [70.0, 70.0, 70.0, 255.0]);
    assert_eq!(drawn([1.0, 1.0, 1.0, 1.0]), [117.0, 117.0, 117.0, 255.0]);
    assert_eq!(drawn([1.0, 0.0, 0.0, 0.5]), [80.0, 80.0, 80.0, 128.0]);
}
