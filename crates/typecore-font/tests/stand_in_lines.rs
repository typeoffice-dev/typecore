//! Where the lines of a run lie when a free face stands in for the face the deck names.

use crate::common;

use typecore_font::FontFace;
use typecore_font::decoration::{DecorationMetrics, UnderlineEdge};

fn metrics(file: &str) -> DecorationMetrics {
    let face = FontFace::from_bytes(common::font(file), 0).expect("the face parses");
    DecorationMetrics::of_face(&face)
}

/// PowerPoint 16.114 for Mac draws a line where the face the deck names states it (the underline
/// of 60 pt Arial Bold from 6 to 12 pt under the baseline,
/// `testing/powerpoint-probes/effects-and-words`), and the free faces state others: each takes the
/// `post` and `OS/2` figures of the face PowerPoint draws in.
#[test]
fn a_free_face_draws_the_lines_of_the_face_it_stands_in_for() {
    for (file, underline, strike) in [
        ("Carlito-Regular.ttf", (232.0, 134.0), (512.0, 134.0)),
        ("Carlito-Bold.ttf", (232.0, 134.0), (512.0, 186.0)),
        ("Caladea-Regular.ttf", (125.0, 116.0), (510.0, 102.0)),
        ("Caladea-Bold.ttf", (105.0, 156.0), (510.0, 102.0)),
        ("LiberationSans-Italic.ttf", (217.0, 150.0), (530.0, 102.0)),
        ("LiberationSans-Bold.ttf", (217.0, 215.0), (530.0, 102.0)),
        (
            "LiberationSerif-Regular.ttf",
            (223.0, 100.0),
            (530.0, 102.0),
        ),
        ("LiberationSerif-Bold.ttf", (223.0, 195.0), (530.0, 102.0)),
        ("LiberationMono-Regular.ttf", (477.0, 84.0), (530.0, 102.0)),
        ("LiberationMono-Bold.ttf", (477.0, 205.0), (530.0, 102.0)),
    ] {
        let drawn = metrics(file);
        let UnderlineEdge::Top(top) = drawn.underline_edge else {
            panic!("{file}: {drawn:?}");
        };
        let lines = [
            top,
            drawn.underline_thickness,
            drawn.strike_top,
            drawn.strike_thickness,
        ];
        let stated = [underline.0, underline.1, strike.0, strike.1];
        for (line, units) in lines.into_iter().zip(stated) {
            assert!((line * 2048.0 - units).abs() < 1e-6, "{file}: {drawn:?}");
        }
    }
}
