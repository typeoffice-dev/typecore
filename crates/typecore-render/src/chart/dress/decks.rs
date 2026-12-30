//! The charts of the decks of `testing/powerpoint-probes/chart-styles` against what PowerPoint 16.114 for Mac
//! painted of them.
//!
//! Left out are the slides that hold what is compared as a picture or not drawn as measured yet: solid
//! charts, data tables, pies with labels led out of them, slices pulled out of theirs, lines of two, blurred
//! and inner shadows, and bevels.

use crate::chart::rig::painted::every_slide;

const ADVANCES: &str =
    include_str!("../../../../../testing/powerpoint-probes/chart-styles/advances.json");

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
    every_slide(readings!("further"), ADVANCES, |slide| {
        slide <= 32 && !matches!(slide, 5 | 8 | 16 | 31)
    });
}

/// A shape states its fill, its border and its effects each by itself; what it leaves out is the style's.
#[test]
fn a_shape_leaves_the_rest_to_its_style() {
    every_slide(readings!("parts-1"), ADVANCES, |_| true);
}

/// The lines and the markers of a series, the areas, the up and down bars and the bars below nought that
/// state a part of their look.
#[test]
fn a_line_and_a_marker_leave_the_rest_to_their_style() {
    every_slide(readings!("parts-2"), ADVANCES, |_| true);
}

/// A border that states a part of a line, and one of a gradient or of two lines.
#[test]
fn a_border_is_drawn_as_it_is_stated() {
    every_slide(readings!("lined"), ADVANCES, |_| true);
}

/// Points beside others that state something of their own.
#[test]
fn points_are_painted_in_the_order_their_looks_give() {
    every_slide(readings!("beside"), ADVANCES, |slide| {
        !matches!(slide, 10 | 16 | 20 | 23 | 26)
    });
}

/// Shapes, markers and up bars that state no fill.
#[test]
fn what_states_no_fill_keeps_its_border() {
    every_slide(readings!("unfilled"), ADVANCES, |_| true);
}

/// The markers of a line, a scatter and a radar whose symbol is a picture.
#[test]
fn a_picture_marker_is_its_picture() {
    every_slide(readings!("symbols"), ADVANCES, |_| true);
}

/// Columns and lines, plain, varied and stacked, in no style and in three of each row of them.
#[test]
fn columns_and_lines_are_painted_by_their_style() {
    every_slide(readings!("told-1"), ADVANCES, |_| true);
}

/// Pies, doughnuts and pies of pies.
#[test]
fn slices_are_painted_by_their_style() {
    every_slide(readings!("told-2"), ADVANCES, |slide| {
        !matches!(slide, 20..=38)
    });
}

/// Areas, radars and bubbles.
#[test]
fn areas_radars_and_bubbles_are_painted_by_their_style() {
    every_slide(readings!("told-3"), ADVANCES, |_| true);
}

/// Scatters with error bars and trendlines, stocks with up and down bars and bars of pies.
#[test]
fn scatters_and_stocks_are_painted_by_their_style() {
    every_slide(readings!("told-4"), ADVANCES, |slide| {
        !matches!(slide, 39..=57)
    });
}

/// Rows 5 and 6 draw in the theme's `dk1` and `lt1` where the slide's colour map makes the text light.
#[test]
fn a_dark_ground_changes_what_follows_its_text_alone() {
    every_slide(readings!("dark"), ADVANCES, |slide| slide <= 33);
    every_slide(readings!("turned-dark"), ADVANCES, |_| true);
}

/// The effect style of each row casts the shadow of its shapes and of no line and no key.
#[test]
fn a_style_casts_the_shadows_of_its_effect_style() {
    every_slide(readings!("shadows-1"), ADVANCES, |_| true);
    every_slide(readings!("shadows-2"), ADVANCES, |slide| slide <= 30);
}

/// The gradients of the Office 2007 theme.
#[test]
fn a_style_fills_by_the_office_2007_theme() {
    for readings in [readings!("older-1"), readings!("older-2")] {
        every_slide(readings, ADVANCES, |slide| matches!(slide % 5, 1 | 2 | 4));
    }
}

/// A tile and a picture among the fill styles of the theme.
#[test]
fn a_style_fills_with_the_pictures_of_its_theme() {
    every_slide(readings!("pictured"), ADVANCES, |slide| {
        slide <= 30 || matches!(slide, 46..=49)
    });
}

/// The shadows, the glows and the shapes of series over each other.
#[test]
fn effects_are_painted_in_their_order() {
    every_slide(readings!("lit"), ADVANCES, |slide| {
        !matches!(slide, 17 | 20 | 23 | 26)
    });
}

/// A gradient in a line runs over what is stroked at once: one of the theme's first line style, which states
/// no width, and one that the axes, the gridlines, the error bars, the trendlines and the other lines of a
/// chart state.
#[test]
fn a_gradient_runs_over_what_is_stroked_at_once() {
    every_slide(readings!("graded"), ADVANCES, |slide| {
        slide <= 30 && !matches!(slide, 7..=9 | 16..=18)
    });
    every_slide(readings!("ruled"), ADVANCES, |slide| {
        slide <= 13 && !matches!(slide, 7 | 11)
    });
}

/// Minor marks and gridlines, the border of the plot area and the second pies of 5, 7 and 8 points.
#[test]
fn marks_borders_and_second_pies_are_painted_as_measured() {
    every_slide(readings!("left"), ADVANCES, |slide| {
        !matches!(slide, 11 | 12)
    });
}

/// Lines under a first line style that states `a:noFill` or a pattern, and lines that state a width of 0 or
/// none.
#[test]
fn a_line_the_theme_leaves_out_is_not_drawn() {
    for readings in [readings!("bare"), readings!("hatched")] {
        every_slide(
            readings,
            ADVANCES,
            |slide| !matches!(slide, 7..=9 | 16..=18),
        );
    }
    every_slide(readings!("bare-widths"), ADVANCES, |slide| slide <= 12);
}
