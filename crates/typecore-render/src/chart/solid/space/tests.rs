//! The camera against the tick marks PowerPoint 16.114 for Mac drew over its pictures of
//! `testing/powerpoint-probes/chart-3d`.

use super::{MAX_PERSPECTIVE, Space, View};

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
