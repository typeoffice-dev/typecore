//! The camera against the tick marks PowerPoint 16.114 for Mac drew over its pictures of
//! `testing/powerpoint-probes/chart-3d`.

use super::{DRAWN_ROOM_PT, MAX_PERSPECTIVE, Space, View};

/// The view tilted by `rot_x` and turned by `rot_y`, its axes turned with the box and without
/// perspective.
pub(in crate::chart::solid) fn turned(rot_x: f64, rot_y: f64) -> View {
    View {
        rot_x,
        rot_y,
        right_angle: false,
        perspective: 0.0,
        depth_percent: 100.0,
        height_percent: None,
    }
}

/// Where a turned box stands on the page: PowerPoint 16.114's tick marks at the value axis's foot
/// and head and at the far end of the category axis, on each slide within 0.3 pt. The column
/// charts of `view`, `light` and `walls`, whose boxes are as deep as a row of columns.
#[test]
fn a_turned_box_stands_where_the_marks_of_its_axes_do() {
    struct Case {
        slide: &'static str,
        /// `c:rotX`, `c:rotY` and `c:perspective`.
        view: (f64, f64, f64),
        /// The plot's left, top, right and bottom, pt.
        plot: (f64, f64, f64, f64),
        /// How thick the walls and the floor are, in the box's height.
        thick: f64,
        /// Whether the value axis and the near edge of the floor stand at the box's back.
        value_back: bool,
        near_back: bool,
        foot: (f64, f64),
        head: (f64, f64),
        end: (f64, f64),
    }
    const WIDE: (f64, f64, f64, f64) = (61.68, 47.04, 673.2, 344.16);
    let case = |slide, view, plot, marks: [(f64, f64); 3]| Case {
        slide,
        view,
        plot,
        thick: 0.0,
        value_back: false,
        near_back: false,
        foot: marks[0],
        head: marks[1],
        end: marks[2],
    };
    let cases = [
        case(
            "view 7",
            (15.0, 20.0, 30.0),
            WIDE,
            [(131.05, 280.43), (118.56, 61.63), (584.44, 339.6)],
        ),
        case(
            "view 9",
            (15.0, 20.0, 100.0),
            WIDE,
            [(149.46, 256.36), (114.96, 77.38), (536.23, 338.64)],
        ),
        case(
            "view 10",
            (40.0, 60.0, 30.0),
            (64.8, 47.04, 673.2, 358.08),
            [(260.29, 180.87), (251.52, 65.29), (399.37, 353.44)],
        ),
        Case {
            near_back: true,
            ..case(
                "light 15",
                (20.0, 200.0, 0.0),
                (46.8, 47.04, 673.2, 344.16),
                [(592.96, 313.04), (593.04, 105.52), (127.06, 285.33)],
            )
        },
        Case {
            value_back: true,
            ..case(
                "light 30",
                (0.0, 340.0, 100.0),
                WIDE,
                [(203.15, 304.3), (203.15, 86.69), (595.53, 282.93)],
            )
        },
        case(
            "light 31",
            (0.0, 0.0, 30.0),
            WIDE,
            [(70.76, 339.63), (70.76, 51.34), (664.24, 339.72)],
        ),
        Case {
            thick: 0.1,
            ..case(
                "walls 4",
                (15.0, 20.0, 30.0),
                WIDE,
                [(156.87, 266.18), (146.64, 64.36), (572.99, 339.6)],
            )
        },
    ];
    for c in cases {
        let (left, top, right, bottom) = c.plot;
        let (w, h) = (right - left, bottom - top);
        // Four categories of two columns 150 percent of a column apart, and as much in depth.
        let d = w / 4.0 / 3.5 * 2.5;
        let t = c.thick * h;
        let px = 4.0 / 3.0;
        let (rot_x, rot_y, perspective) = c.view;
        let space = Space::fit(
            &View {
                perspective,
                ..turned(rot_x, rot_y)
            },
            (left * px, top * px, w * px, h * px),
            (w, h, d),
            ([-t, -t, 0.0], [w, h, d + t]),
            0.0,
        );
        let deep = |back: bool| if back { d } else { 0.0 };
        for (point, mark) in [
            ([0.0, 0.0, deep(c.value_back)], c.foot),
            ([0.0, h, deep(c.value_back)], c.head),
            ([w, -t, deep(c.near_back)], c.end),
        ] {
            let at = space.page(point);
            let off = libm::hypot(at.x / px - mark.0, at.y / px - mark.1);
            assert!(off < 0.3, "{} {point:?}: {off:.2} pt off", c.slide);
        }
    }
}

/// A `c:perspective` past the format's 240, which only a damaged file states, is seen as 240 is:
/// a field of view of 180 degrees and more would hold no picture.
#[test]
fn a_perspective_past_the_format_is_seen_as_its_largest() {
    let corner = |perspective: f64| {
        let view = View {
            perspective,
            ..turned(15.0, 20.0)
        };
        let size = (400.0, 300.0, 100.0);
        let solid = ([0.0; 3], [size.0, size.1, size.2]);
        Space::fit(&view, (0.0, 0.0, 600.0, 400.0), size, solid, 0.0).page([size.0, size.1, 0.0])
    };
    for past in [241.0, 360.0, 400.0, f64::from(u32::MAX)] {
        assert_eq!(corner(past), corner(MAX_PERSPECTIVE), "perspective {past}");
    }
}

/// How wide the gridlines of a box are on the page: the mean over the length of the one along the
/// top of the back wall, or the middle of it, in PowerPoint 16.114's pictures of
/// `testing/powerpoint-probes/text-outline-width`, `solid-sizes`, within 5 percent. Up to 1 pt they
/// are one width (`solid-outlines`), 0 among them.
#[test]
fn a_line_of_the_box_is_as_wide_as_it_is_seen() {
    let view = |rot: (f64, f64), right_angle, perspective| View {
        right_angle,
        perspective,
        ..turned(rot.0, rot.1)
    };
    let front = view((15.0, 20.0), true, 30.0);
    let near = view((15.0, 20.0), false, 30.0);
    let far = view((15.0, 20.0), false, 0.0);
    let above = view((60.0, 45.0), false, 100.0);
    const PT: f64 = 96.0 / 72.0;
    // The plot and the depth of the box, px, how far up the wall the line runs, and its widths on
    // the page, pt, where it states 1 pt and 2 pt.
    let cases = [
        (
            "front, 380 x 240",
            front,
            (477.33, 290.67, 198.89),
            0.5,
            (0.846, 1.664),
        ),
        (
            "front, 180 x 150",
            front,
            (210.67, 170.67, 87.78),
            0.5,
            (0.846, 1.718),
        ),
        (
            "near, 120 x 80",
            near,
            (130.67, 77.33, 54.44),
            1.0,
            (0.735, 1.463),
        ),
        (
            "near, 325 x 260",
            near,
            (404.0, 317.33, 168.33),
            1.0,
            (0.783, 1.569),
        ),
        (
            "near, 325 x 260, half way",
            near,
            (404.0, 317.33, 168.33),
            0.5,
            (0.735, 1.475),
        ),
        (
            "near, 195 x 60",
            near,
            (230.67, 50.67, 96.11),
            1.0,
            (0.486, 0.96),
        ),
        (
            "far, 380 x 240",
            far,
            (477.33, 290.67, 198.89),
            1.0,
            (0.735, 1.464),
        ),
        (
            "far, 195 x 60",
            far,
            (230.67, 50.67, 96.11),
            1.0,
            (0.513, 1.027),
        ),
        (
            "above, 200 x 130",
            above,
            (237.33, 144.0, 98.89),
            1.0,
            (0.612, 1.229),
        ),
        (
            "above, 325 x 260",
            above,
            (404.0, 317.33, 168.33),
            1.0,
            (0.776, 1.551),
        ),
        (
            "above, 325 x 260, half way",
            above,
            (404.0, 317.33, 168.33),
            0.5,
            (0.594, 1.2),
        ),
    ];
    for (name, view, (w, h, d), up, (one, two)) in cases {
        let plot = (0.0, 0.0, w, h);
        let solid = ([0.0; 3], [w, h, d]);
        let space = Space::fit(&view, plot, (w, h, d), solid, DRAWN_ROOM_PT * PT);
        let line = [[0.0, up * h, d], [w, up * h, d]];
        let wide = |stated: f64| space.line_width(stated * PT, &line) / PT;
        for (stated, read) in [(1.0, one), (2.0, two)] {
            let got = wide(stated);
            assert!(
                (got / read - 1.0).abs() < 0.05,
                "{name}: {got} against {read}"
            );
        }
        assert_eq!(wide(0.0), wide(1.0), "{name}");
        assert_eq!(wide(0.25), wide(1.0), "{name}");
    }
}
