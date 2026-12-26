//! The names up the side of a bar chart.

use super::{Slide, THREE, WITHIN, check, columns};

/// Names of bars: never turned, broken in at most half of the chart, a longer word within itself.
#[test]
fn names_of_bars_break_in_half_of_the_chart() {
    const EIGHT: &str = "Sentence Sentence Sentence Sentence Sentence Sentence Sentence Sentence";
    const NINE: &str =
        "Sentence Sentence Sentence Sentence Sentence Sentence Sentence Sentence Sentence";
    const TWICE: &str = "InternationalizationInternationalization";
    const PAIR: &str =
        "The first long name of category and The first long name of category and more of it";
    let bars = |at, name, count| Slide {
        bars: true,
        ..columns(at, name, count)
    };
    check(&[
        bars("turns 51", EIGHT, 4).read(
            [328.61, 47.0, 667.93, 343.95],
            0.0,
            1,
            &[
                "Sentence Sentence Sentence Sentence Sentence Sentence Sentence",
                "Sentence",
            ],
        ),
        bars("low 50", TWICE, 4).framed(220.0, 333.0).read(
            [143.0, 47.0, 239.93, 343.95],
            0.0,
            1,
            &["InternationalizationInt", "ernationalization"],
        ),
        bars("low 54", TWICE, 4)
            .sized(20)
            .framed(300.0, 333.0)
            .read(
                [188.9, 47.0, 314.86, 325.4],
                0.0,
                1,
                &["Internationaliza", "tionInternatio…"],
            ),
        bars("low 57", NINE, 16).framed(300.0, 333.0).read(
            [169.13, 47.0, 319.93, 343.95],
            0.0,
            1,
            &["Sentence Sentence Sentence…"],
        ),
        bars("stated-turns 23", THREE, 4).stated(2_700_000).read(
            [115.73, 61.95, 667.93, 343.95],
            45.0,
            1,
            &["Category number 1"],
        ),
        bars("stated-turns 26", THREE, 30).stated(-2_700_000).read(
            [119.32, 50.25, 667.93, 308.06],
            -45.0,
            2,
            &["Category number 1"],
        ),
        bars("stated-turns 21", THREE, 4).stated(-5_400_000).read(
            [76.19, 47.0, 667.93, 343.95],
            -90.0,
            1,
            &["Category number", "1"],
        ),
    ]);
    let (plot, names) = bars("turns 59", PAIR, 30).laid_out();
    assert_eq!(
        names.lines[0],
        ["The first long name of category and The first long name of category and…"]
    );
    assert!(names.lines[1].is_empty() && !names.lines[2].is_empty());
    assert!((plot[0] - 342.55).abs() <= WITHIN, "{plot:.2?}");
}
