//! The arrow keys read through a body's writing.

use crate::editing::{Arrow, ArrowModifier, Heading, Unit};
use crate::writing::{Direction, Writing};
use slideglance_font::text_model::TextVerticalType;

#[test]
fn the_arrows_move_along_and_across_lines_as_each_writing_runs() {
    use Arrow::{Down, Left, Right, Up};
    use ArrowModifier::{Edge, None, Word};
    let horizontal = Writing::of(TextVerticalType::Horz, Direction::LeftToRight);
    assert_eq!(
        horizontal.arrow(Right, None),
        (Unit::Grapheme, Heading::Right)
    );
    assert_eq!(horizontal.arrow(Left, Word), (Unit::Word, Heading::Left));
    assert_eq!(
        horizontal.arrow(Left, Edge),
        (Unit::LineStart, Heading::Left)
    );
    assert_eq!(horizontal.arrow(Down, None), (Unit::Line, Heading::Forward));
    assert_eq!(
        horizontal.arrow(Up, Word),
        (Unit::Paragraph, Heading::Backward)
    );
    assert_eq!(
        horizontal.arrow(Down, Edge),
        (Unit::BodyEnd, Heading::Forward)
    );
    let rtl = Writing::of(TextVerticalType::Horz, Direction::RightToLeft);
    assert_eq!(rtl.arrow(Left, Edge), (Unit::LineEnd, Heading::Left));
    assert_eq!(rtl.arrow(Right, Edge), (Unit::LineStart, Heading::Right));
    for vert in [TextVerticalType::Vert, TextVerticalType::EaVert] {
        let w = Writing::of(vert, Direction::LeftToRight);
        assert_eq!(
            w.arrow(Down, None),
            (Unit::Grapheme, Heading::Forward),
            "{vert:?}"
        );
        assert_eq!(w.arrow(Up, Word), (Unit::Word, Heading::Backward));
        assert_eq!(w.arrow(Down, Edge), (Unit::LineEnd, Heading::Forward));
        // Columns follow one another right to left.
        assert_eq!(w.arrow(Left, None), (Unit::Line, Heading::Forward));
        assert_eq!(w.arrow(Right, None), (Unit::Line, Heading::Backward));
        assert_eq!(w.arrow(Left, Edge), (Unit::BodyEnd, Heading::Forward));
    }
    let up = Writing::of(TextVerticalType::Vert270, Direction::LeftToRight);
    assert_eq!(up.arrow(Up, None), (Unit::Grapheme, Heading::Forward));
    assert_eq!(up.arrow(Down, None), (Unit::Grapheme, Heading::Backward));
    assert_eq!(up.arrow(Right, None), (Unit::Line, Heading::Forward));
    assert_eq!(up.arrow(Left, Word), (Unit::Paragraph, Heading::Backward));
}
