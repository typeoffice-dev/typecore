//! Names the room under the plot is too small for: leaning ones cut short, and level ones over one
//! another.

use super::{SEVEN, WITHIN, check, columns};

/// A name whose words before one wider than its slot make up less than half of it leans however
/// little of it the room leaves; one whose words before it make up more does not.
#[test]
fn a_name_leans_cut_short_unless_most_of_it_would_stand_level() {
    const LAST_LONG: &str = "the whole of the one of Internationalization";
    const FIRST_LONG: &str = "Internationalization of the whole of the one";
    const MIDDLE_LONG: &str = "of Internationalization again";
    check(&[
        columns("kept 10", FIRST_LONG, 10)
            .framed(648.0, 110.0)
            .read([61.92, 47.1, 673.0, 95.85], -45.0, 1, &["Internatio…"]),
        columns("kept 13", LAST_LONG, 10).framed(648.0, 110.0).read(
            [104.06, 47.1, 615.94, 120.95],
            0.0,
            1,
            &[LAST_LONG],
        ),
        columns("kept 15", LAST_LONG, 10).framed(648.0, 190.0).read(
            [104.06, 47.1, 615.94, 200.95],
            0.0,
            1,
            &[LAST_LONG],
        ),
        columns("kept 18", MIDDLE_LONG, 10)
            .framed(648.0, 190.0)
            .read(
                [79.22, 47.1, 673.0, 140.4],
                -45.0,
                1,
                &["of Internationalization…"],
            ),
        columns("kept 21", SEVEN, 30).framed(648.0, 140.0).read(
            [74.02, 47.1, 673.0, 116.87],
            -45.0,
            1,
            &["The first long…"],
        ),
        columns("kept 23", SEVEN, 40).framed(648.0, 140.0).read(
            [61.92, 47.1, 673.0, 129.7],
            -90.0,
            1,
            &["The first…"],
        ),
        columns("kept 25", SEVEN, 60).framed(648.0, 140.0).read(
            [79.33, 47.1, 669.69, 116.87],
            -45.0,
            2,
            &["The first long…"],
        ),
    ]);
}

#[test]
fn names_too_high_or_cut_too_short_are_set_level_over_one_another() {
    let seven = "Sentence Sentence Sentence Sentence Sentence Sentence Sentence";
    const SIXTEEN: &str = "Sentence Sentence Sentence Sentence Sentence Sentence Sentence Sentence \
                           Sentence Sentence Sentence Sentence Sentence Sentence Sentence Sentence";
    let read = columns("low 37", SIXTEEN, 10);
    let (plot, names) = read.laid_out();
    assert_eq!(names.lines[0], [seven, seven, "Sentence Sentence"]);
    let want = [153.52, 47.1, 566.48, 319.54];
    assert!(
        plot.iter().zip(want).all(|(g, w)| (g - w).abs() <= WITHIN),
        "{plot:.2?}, PowerPoint {want:.2?}"
    );
    check(&[
        columns("low 29", SEVEN, 20).framed(648.0, 160.0).read(
            [98.06, 47.1, 619.4, 170.95],
            0.0,
            1,
            &["The first long name of category 1"],
        ),
        columns("low 26", SEVEN, 20).framed(648.0, 100.0).read(
            [98.06, 47.1, 619.4, 110.95],
            0.0,
            1,
            &["The first long name of category 1"],
        ),
    ]);
}
