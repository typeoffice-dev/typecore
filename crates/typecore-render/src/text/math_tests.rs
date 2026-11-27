//! An equation drawn (SlideGlance 1's `render_math_run` tests): glyph runs
//! in the equation face and filled rules, on the baseline the piece gives,
//! in the run's paint where the markup colours nothing.

use slideglance_color::{ResolvedColor, Rgb};
use std::sync::Arc;

use slideglance_draw::{
    Affine, DisplayList, DrawError, GradientStop, Item, LinearGradient, Paint, Point, Spread, Stops,
};
use slideglance_font::text_model::RunProperties;
use slideglance_math::typeset::{MathFontSource, Rule};
use slideglance_units::Pt;
use typecore_text::drawn::{DrawnPiece, MATH_REFUSED, PieceKind};

use super::faces::Faces;
use super::math::{EquationFont, RunFill, equation, part_fill, rule};
use crate::fill::Notes;

/// px per pt at 96 dpi.
const PX_PER_PT: f64 = 96.0 / 72.0;

/// `a / b`: a fraction, so the drawing carries a rule as well as glyphs.
const FRACTION: &str = concat!(
    r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">"#,
    r#"<m:f><m:num><m:r><m:t>a</m:t></m:r></m:num>"#,
    r#"<m:den><m:r><m:t>b</m:t></m:r></m:den></m:f></m:oMath>"#
);

/// A single letter.
const LETTER: &str = concat!(
    r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">"#,
    r#"<m:r><m:t>x</m:t></m:r></m:oMath>"#
);

/// Sixteen letters.
const WIDE: &str = concat!(
    r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">"#,
    r#"<m:r><m:t>abcdefghijklmnop</m:t></m:r></m:oMath>"#
);

/// Not well-formed, so nothing can be made of it.
const BROKEN: &str = "<m:oMath><<< not markup";

/// The piece of an equation `markup` at `size` pt from `(x, baseline)`.
fn piece(markup: &str, (x, baseline): (f64, f64), size: f64) -> DrawnPiece {
    DrawnPiece {
        run: 0,
        kind: PieceKind::Equation,
        text: String::new(),
        props: RunProperties {
            math: Some(markup.to_owned()),
            font_size: Some(Pt::new(size)),
            ..RunProperties::default()
        },
        x,
        width: 0.0,
        baseline,
        size_pt: size,
        glyphs: Vec::new(),
    }
}

fn solid(r: u8, g: u8, b: u8, alpha: f64) -> RunFill {
    RunFill {
        paint: Paint::Solid(ResolvedColor::new(Rgb::new(r, g, b), alpha)),
        alpha,
    }
}

/// What `piece` draws in `run`, and the notes it left.
fn drawn(piece: &DrawnPiece, run: &RunFill) -> Result<(Vec<Item>, Notes), DrawError> {
    let source = MathFontSource::bundled();
    let font = EquationFont::of(&source).expect("the bundled face parses");
    let mut list = DisplayList::new(960.0, 540.0)?;
    let mut faces = Faces::default();
    let mut notes = Notes::new();
    let items = equation(piece, &font, run, (&mut list, &mut faces, &mut notes))?;
    Ok((items, notes))
}

/// Every fill the drawing paints with, a fade's included.
fn fills(items: &[Item]) -> Vec<Paint> {
    let mut out = Vec::new();
    for item in items {
        match item {
            Item::Glyphs(run) => out.extend(run.fill.as_ref().map(|f| f.paint.clone())),
            Item::Path(path) => out.extend(path.fill.as_ref().map(|f| f.paint.clone())),
            Item::Group(group) => out.extend(fills(&group.items)),
            _ => {}
        }
    }
    out
}

/// Every glyph run's origin and size.
fn glyph_origins(items: &[Item]) -> Vec<(Point, f64)> {
    let mut out = Vec::new();
    for item in items {
        match item {
            Item::Glyphs(run) => out.push((run.origin(), run.size())),
            Item::Group(group) => out.extend(glyph_origins(&group.items)),
            _ => {}
        }
    }
    out
}

/// How far right the drawing's glyph origins reach.
fn reach(items: &[Item]) -> f64 {
    glyph_origins(items)
        .iter()
        .map(|(p, _)| p.x)
        .fold(f64::NEG_INFINITY, f64::max)
}

fn count(items: &[Item], glyphs: bool) -> usize {
    items
        .iter()
        .filter(|i| matches!(i, Item::Glyphs(_)) == glyphs && !matches!(i, Item::Group(_)))
        .count()
}

/// An equation's gradient run paints every glyph and rule naming no colour
/// of its own with the gradient laid over the line.
#[test]
fn an_equation_paints_its_drawables_with_the_line_gradient() -> Result<(), DrawError> {
    let gradient = Paint::Linear(Box::new(LinearGradient {
        start: Point::new(0.0, 0.0),
        end: Point::new(100.0, 0.0),
        stops: Stops::new(vec![
            GradientStop {
                offset: 0.0,
                color: ResolvedColor::opaque(Rgb::new(0xFF, 0, 0)),
            },
            GradientStop {
                offset: 1.0,
                color: ResolvedColor::opaque(Rgb::new(0, 0, 0xFF)),
            },
        ])?,
        spread: Spread::Pad,
        transform: Affine::IDENTITY,
    }));
    let run = RunFill {
        paint: gradient.clone(),
        alpha: 1.0,
    };
    let (items, _) = drawn(&piece(FRACTION, (10.0, 40.0), 18.0), &run)?;
    assert!(items.len() >= 3, "{items:?}");
    assert!(fills(&items).iter().all(|p| *p == gradient));
    assert_eq!(fills(&items).len(), items.len());
    Ok(())
}

#[test]
fn a_run_with_no_markup_is_not_a_math_run() -> Result<(), DrawError> {
    let mut plain = piece(LETTER, (0.0, 0.0), 18.0);
    plain.props.math = None;
    let (items, notes) = drawn(&plain, &solid(0, 0, 0, 1.0))?;
    assert!(items.is_empty() && notes.is_empty());
    Ok(())
}

#[test]
fn blank_markup_is_not_a_math_run() -> Result<(), DrawError> {
    let (items, notes) = drawn(&piece("   \n ", (0.0, 0.0), 18.0), &solid(0, 0, 0, 1.0))?;
    assert!(items.is_empty() && notes.is_empty());
    Ok(())
}

/// Bytes that are no math face set nothing.
#[test]
fn a_math_run_with_no_face_is_refused() {
    let source = MathFontSource {
        data: Arc::new(b"not a font".to_vec()),
        index: 0,
        family: String::new(),
    };
    assert!(EquationFont::of(&source).is_none());
}

/// PowerPoint draws neither the equation nor its fallback text.
#[test]
fn a_fraction_with_no_denominator_draws_nothing_and_takes_no_room() -> Result<(), DrawError> {
    let broken = "<m:oMath><m:f><m:num><m:r><m:t>1</m:t></m:r></m:num></m:f></m:oMath>";
    let (items, notes) = drawn(&piece(broken, (0.0, 0.0), 18.0), &solid(0, 0, 0, 1.0))?;
    assert!(items.is_empty());
    assert!(notes.is_empty(), "{notes:?}");
    Ok(())
}

#[test]
fn markup_that_cannot_be_typeset_is_refused() -> Result<(), DrawError> {
    let (items, notes) = drawn(&piece(BROKEN, (0.0, 0.0), 18.0), &solid(0, 0, 0, 1.0))?;
    assert!(items.is_empty());
    assert_eq!(notes, vec![MATH_REFUSED]);
    Ok(())
}

#[test]
fn a_fraction_draws_outlines_and_its_bar() -> Result<(), DrawError> {
    let (items, _) = drawn(&piece(FRACTION, (0.0, 0.0), 18.0), &solid(0, 0, 0, 1.0))?;
    assert!(count(&items, true) >= 2, "{items:?}");
    assert!(count(&items, false) >= 1, "{items:?}");
    Ok(())
}

#[test]
fn the_same_equation_draws_the_same_bytes() -> Result<(), DrawError> {
    let at = piece(FRACTION, (12.5, 40.25), 18.0);
    let first = drawn(&at, &solid(0, 0, 0, 1.0))?;
    let second = drawn(&at, &solid(0, 0, 0, 1.0))?;
    assert_eq!(first, second);
    Ok(())
}

#[test]
fn the_box_is_the_equations_own_and_not_one_characters() -> Result<(), DrawError> {
    let (one, _) = drawn(&piece(LETTER, (0.0, 0.0), 18.0), &solid(0, 0, 0, 1.0))?;
    let (many, _) = drawn(&piece(WIDE, (0.0, 0.0), 18.0), &solid(0, 0, 0, 1.0))?;
    assert_eq!(glyph_origins(&one).len(), 1);
    assert_eq!(glyph_origins(&many).len(), 16);
    // The sixteenth letter starts fifteen letters along.
    assert!(reach(&many) > 18.0 * PX_PER_PT * 5.0, "{}", reach(&many));
    Ok(())
}

#[test]
fn a_larger_run_sets_a_larger_equation() -> Result<(), DrawError> {
    let (small, _) = drawn(&piece(WIDE, (0.0, 0.0), 12.0), &solid(0, 0, 0, 1.0))?;
    let (large, _) = drawn(&piece(WIDE, (0.0, 0.0), 24.0), &solid(0, 0, 0, 1.0))?;
    assert!(reach(&large) > reach(&small));
    assert!(glyph_origins(&large)[0].1 > glyph_origins(&small)[0].1);
    Ok(())
}

/// A letter at the equation's base level stands on the piece's baseline
/// from the piece's x, at the run's size in px: the typesetter's points
/// are scaled to the list's pixels.
#[test]
fn the_group_sits_on_the_baseline_it_was_given() -> Result<(), DrawError> {
    let (items, _) = drawn(&piece(LETTER, (30.0, 80.0), 18.0), &solid(0, 0, 0, 1.0))?;
    let (origin, size) = glyph_origins(&items)[0];
    assert!((origin.y - 80.0).abs() < 1e-9, "{origin:?}");
    assert!(origin.x >= 30.0 && origin.x < 31.0, "{origin:?}");
    assert!((size - 18.0 * PX_PER_PT).abs() < 1e-9, "{size}");
    Ok(())
}

#[test]
fn the_equation_is_drawn_in_points_scaled_to_pixels() -> Result<(), DrawError> {
    let (at_18, _) = drawn(&piece(WIDE, (0.0, 0.0), 18.0), &solid(0, 0, 0, 1.0))?;
    let (at_36, _) = drawn(&piece(WIDE, (0.0, 0.0), 36.0), &solid(0, 0, 0, 1.0))?;
    assert!((reach(&at_36) - 2.0 * reach(&at_18)).abs() < 1e-6);
    Ok(())
}

/// The markup named no colour of its own, so every glyph and the bar take
/// the run's.
#[test]
fn the_runs_colour_reaches_the_glyphs() -> Result<(), DrawError> {
    let run = solid(0x11, 0x22, 0x33, 1.0);
    let (items, _) = drawn(&piece(FRACTION, (0.0, 0.0), 18.0), &run)?;
    let painted = fills(&items);
    assert_eq!(painted.len(), items.len());
    assert!(painted.iter().all(|p| *p == run.paint), "{painted:?}");
    Ok(())
}

#[test]
fn a_translucent_run_carries_its_alpha() -> Result<(), DrawError> {
    let (items, _) = drawn(&piece(LETTER, (0.0, 0.0), 18.0), &solid(0, 0, 0, 0.25))?;
    let Paint::Solid(color) = &fills(&items)[0] else {
        panic!("a solid fill");
    };
    assert!((color.alpha - 0.25).abs() < 1e-9);
    Ok(())
}

/// A part stating no opacity below 1 keeps the run's; one stating its own
/// takes it in place of the run's, its own colour or not; a gradient run's
/// translucent part is faded as a whole.
#[test]
fn a_parts_own_opacity_stands_in_place_of_the_runs() {
    let run = solid(0, 0, 0, 0.4);
    let (fill, fade) = part_fill(None, 1.0, &run);
    assert_eq!(fill.paint, run.paint);
    assert!((fade - 1.0).abs() < f64::EPSILON);
    let (fill, _) = part_fill(Some("#FF0000"), 1.0, &run);
    assert_eq!(
        fill.paint,
        Paint::Solid(ResolvedColor::new(Rgb::new(0xFF, 0, 0), 0.4))
    );
    let (fill, _) = part_fill(Some("#FF0000"), 0.5, &run);
    assert_eq!(
        fill.paint,
        Paint::Solid(ResolvedColor::new(Rgb::new(0xFF, 0, 0), 0.5))
    );
}

#[test]
fn a_rule_with_no_area_draws_nothing() -> Result<(), DrawError> {
    let flat = Rule {
        x: 0.0,
        y: 0.0,
        w: 0.0,
        h: 1.0,
        color: None,
        opacity: 1.0,
        is_background: false,
    };
    assert!(rule(&flat, Point::new(0.0, 0.0), &solid(0, 0, 0, 1.0))?.is_none());
    Ok(())
}
