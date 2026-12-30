//! The charts of the decks of `testing/powerpoint-probes/chart-styles` against what PowerPoint 16.114 for Mac
//! painted of them.

use crate::chart::rig::painted::every_slide;

const ADVANCES: &str =
    include_str!("../../../../../testing/powerpoint-probes/chart-drawing/advances.json");

/// The readings of the deck `$deck`.
macro_rules! readings {
    ($deck:literal) => {
        include_str!(concat!(
            "../../../../../testing/powerpoint-probes/chart-styles/",
            $deck,
            ".json"
        ))
    };
}

/// A shape and its key are filled as their series or their point states: in a gradient laid over their own
/// box, in a pattern, in a picture stretched over it or in copies of one from its corner.
#[test]
fn an_own_fill_is_laid_over_each_shape_and_key() {
    every_slide(readings!("own"), ADVANCES, |slide| {
        !matches!(slide, 42 | 48..=50)
    });
}

/// A shape states its fill, its border and its effects each by itself; what it leaves out is the style's.
#[test]
fn a_shape_leaves_the_rest_to_its_style() {
    every_slide(readings!("parts-1"), ADVANCES, |slide| slide <= 48);
}

/// A border that states a part of a line, and one of a gradient or of two lines.
#[test]
fn a_border_is_drawn_as_it_is_stated() {
    every_slide(readings!("lined"), ADVANCES, |slide| slide <= 12);
}

/// Points beside others that state something of their own.
#[test]
fn points_are_painted_in_the_order_their_looks_give() {
    every_slide(readings!("beside"), ADVANCES, |slide| {
        matches!(slide, 1 | 9 | 11 | 12 | 17..=19 | 21 | 22)
    });
}

/// Shapes, markers and up bars that state no fill.
#[test]
fn what_states_no_fill_keeps_its_border() {
    every_slide(
        readings!("unfilled"),
        ADVANCES,
        |slide| matches!(slide, 1..=12 | 25..=47 | 49..=52 | 54),
    );
}

/// The markers of a line, a scatter and a radar whose symbol is a picture.
#[test]
fn a_picture_marker_is_its_picture() {
    every_slide(readings!("symbols"), ADVANCES, |slide| slide != 38);
}

/// The columns of the 48 styles.
#[test]
fn columns_are_painted_by_their_style() {
    every_slide(readings!("told-1"), ADVANCES, |slide| slide <= 53);
}
