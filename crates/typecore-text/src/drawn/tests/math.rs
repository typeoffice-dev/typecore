//! Equations in a drawn body: one piece per equation, as wide as its typeset
//! box, moved whole to the next line, given its column's width when it is
//! displayed, and centred by the space after its last line (SlideGlance 1's
//! `text/math.rs` tests).

use slideglance_font::text_model::{
    Paragraph, ParagraphAlignment, ParagraphProperties, RunProperties, TextBody, TextRun,
};
use slideglance_font::{FontStyle, HeuristicTextMeasurer, Kinsoku, TextMeasurer};
use slideglance_math::typeset::{MathFontSource, TypesetOptions, typeset_omml_with};
use slideglance_units::Pt;

use slideglance_font::line_metrics::baseline_on_whole_point_pt;

use super::{PX_PER_PT, body, paragraph};
use crate::drawn::math::paragraph_placement;
use crate::drawn::prepare::limit_equation_widths;
use crate::drawn::{DrawRequest, DrawnBody, DrawnPiece, MATH_REFUSED, PieceKind, draw_body};
use crate::math_measurer::{EquationFace, MathMeasurer, math_markup};
use crate::text_block::{EQUATION_ROOM_ABOVE_EM, default_ascender_ratio_of};

/// `a / b`: a fraction, so the equation carries a rule as well as glyphs.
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

/// The paragraph `runs` describes, every run at 18 pt: the text is the
/// `mc:Fallback` and the markup, where there is one, the equation the run
/// stands in for.
fn math_paragraph(runs: &[(&str, Option<&str>)]) -> Paragraph {
    paragraph(
        ParagraphProperties::default(),
        runs.iter()
            .map(|(text, markup)| TextRun {
                text: (*text).to_owned(),
                properties: RunProperties {
                    font_size: Some(Pt::new(18.0)),
                    math: markup.map(str::to_owned),
                    ..RunProperties::default()
                },
                field_type: None,
            })
            .collect(),
    )
}

/// The bundled equation face.
fn face() -> EquationFace<'static> {
    EquationFace::of(MathFontSource::bundled())
}

/// `body` drawn in a column `width` px wide by the character-class estimate,
/// with equations answered from `equations` where it is given.
fn draw_math(body: &TextBody, width: f64, equations: Option<&EquationFace<'_>>) -> DrawnBody {
    let none = |_: usize, _: usize| false;
    let request = DrawRequest {
        body,
        width,
        height: 2000.0,
        correction: 1.0,
        is_table_cell: false,
        kinsoku: &Kinsoku::default(),
        equations,
        highlighted: &none,
    };
    match equations {
        Some(face) => draw_body(
            &request,
            &MathMeasurer::new(Box::new(HeuristicTextMeasurer), face),
        ),
        None => draw_body(&request, &HeuristicTextMeasurer),
    }
}

/// Every equation piece of `lines`.
fn equations_of(drawn: &DrawnBody) -> Vec<&DrawnPiece> {
    drawn
        .lines
        .iter()
        .flat_map(|l| &l.pieces)
        .filter(|p| p.kind == PieceKind::Equation)
        .collect()
}

/// The advance of `markup` at 18 pt, in px, as the measurer answers it.
fn advance(markup: &str) -> f64 {
    let face = face();
    let measurer = MathMeasurer::new(Box::new(HeuristicTextMeasurer), &face);
    let props = RunProperties {
        math: Some(markup.to_owned()),
        ..RunProperties::default()
    };
    measurer
        .atomic_run_box(&props, 18.0)
        .expect("the markup typesets")
        .advance
}

#[test]
fn an_equation_that_does_not_fit_the_line_moves_whole_to_the_next_one() {
    let face = face();
    let text_width =
        HeuristicTextMeasurer.measure_text_width("filler", 18.0, FontStyle::default(), None, None);
    // Room for the word and half the equation: the equation has to leave
    // the line, and it is the only thing that can.
    let width = advance(WIDE).mul_add(0.5, text_width);
    let drawn = draw_math(
        &body(vec![math_paragraph(&[
            ("filler", None),
            ("abcdefghijklmnop", Some(WIDE)),
        ])]),
        width,
        Some(&face),
    );
    assert_eq!(drawn.lines.len(), 2, "{:?}", drawn.lines);
    assert!(
        drawn.lines[0]
            .pieces
            .iter()
            .all(|p| p.kind != PieceKind::Equation),
        "the first line keeps only the word"
    );
    let equations = equations_of(&drawn);
    assert_eq!(equations.len(), 1, "the equation is one piece");
    assert_eq!(equations[0].run, 1);
}

#[test]
fn an_equation_wider_than_the_whole_column_takes_a_line_of_its_own_unsplit() {
    let face = face();
    let drawn = draw_math(
        &body(vec![math_paragraph(&[("abcdefghijklmnop", Some(WIDE))])]),
        advance(WIDE) / 4.0,
        Some(&face),
    );
    assert_eq!(drawn.lines.len(), 1, "{:?}", drawn.lines);
    assert_eq!(equations_of(&drawn).len(), 1);
}

#[test]
fn a_fallback_long_enough_to_wrap_still_yields_one_equation() {
    let face = face();
    // Measured as characters this fallback fills several lines; measured as
    // the equation it stands for, it is one short unit that fits.
    let fallback = "a fallback long enough to wrap several times over in this column";
    let drawn = draw_math(
        &body(vec![math_paragraph(&[(fallback, Some(LETTER))])]),
        60.0,
        Some(&face),
    );
    assert_eq!(drawn.lines.len(), 1, "{:?}", drawn.lines);
    assert_eq!(equations_of(&drawn).len(), 1);
}

/// `mc:Fallback` may be empty, and the equation still draws.
#[test]
fn a_math_run_with_an_empty_fallback_survives_the_wrap() {
    let face = face();
    let drawn = draw_math(
        &body(vec![math_paragraph(&[("", Some(FRACTION))])]),
        200.0,
        Some(&face),
    );
    assert_eq!(drawn.lines.len(), 1);
    let equations = equations_of(&drawn);
    assert_eq!(equations.len(), 1);
    assert!(equations[0].width > 0.0);
}

#[test]
fn a_run_with_neither_text_nor_markup_still_wraps_to_nothing() {
    let face = face();
    let drawn = draw_math(
        &body(vec![math_paragraph(&[("", None)])]),
        200.0,
        Some(&face),
    );
    assert!(drawn.lines.iter().all(|l| l.pieces.is_empty()), "{drawn:?}");
}

/// A measurer that knows nothing of equations measures the run as the
/// characters it carries, and the drawing says the equation was not drawn.
#[test]
fn the_wrapper_measures_the_fallback_when_nobody_answers_for_the_equation() {
    let fallback = "a fallback long enough to wrap several times over in this column";
    let drawn = draw_math(
        &body(vec![math_paragraph(&[(fallback, Some(LETTER))])]),
        60.0,
        None,
    );
    assert!(drawn.lines.len() > 1, "{:?}", drawn.lines);
    assert!(equations_of(&drawn).is_empty());
    assert!(drawn.not_drawn.contains(&MATH_REFUSED));
}

/// Markup that cannot be typeset draws its fallback text the ordinary way.
#[test]
fn markup_that_cannot_be_typeset_measures_as_nothing_of_its_own() {
    let face = face();
    let drawn = draw_math(
        &body(vec![math_paragraph(&[("x + y", Some(BROKEN))])]),
        400.0,
        Some(&face),
    );
    assert!(equations_of(&drawn).is_empty());
    let text: String = drawn
        .lines
        .iter()
        .flat_map(|l| &l.pieces)
        .map(|p| p.text.as_str())
        .collect();
    assert_eq!(text, "x + y");
    assert!(drawn.not_drawn.contains(&MATH_REFUSED));
}

/// The advance the line was laid out with is the typeset equation's own
/// width, so the run after the equation lands where the equation ends.
#[test]
fn the_measured_advance_is_the_drawn_box() {
    let face = face();
    let drawn = draw_math(
        &body(vec![math_paragraph(&[("", Some(FRACTION)), ("z", None)])]),
        400.0,
        Some(&face),
    );
    let equation = equations_of(&drawn)[0];
    let parsed = face.source().face().expect("the bundled face parses");
    let set = typeset_omml_with(
        FRACTION,
        TypesetOptions {
            font_size_pt: 18.0,
            max_width_pt: None,
        },
        &parsed,
    )
    .expect("the fraction typesets");
    assert!((equation.width - set.width * PX_PER_PT).abs() < 1e-9);
    let after = drawn.lines[0]
        .pieces
        .iter()
        .find(|p| p.run == 1)
        .expect("the run after");
    assert!((after.x - (equation.x + equation.width)).abs() < 1e-9);
}

/// `math.pptx` slide 12: the half space a centred equation sits left by
/// follows its last line, so an equation whose first line outreaches its
/// last by more than a space is centred on its width exactly.
#[test]
fn a_centred_equation_sits_left_by_the_space_after_its_last_line() {
    let face = face();
    let r = |t: &str| format!("<m:r><m:t>{t}</m:t></m:r>");
    let one_line = format!("<m:oMath>{}{}{}</m:oMath>", r("y"), r("="), r("a"));
    let broken = format!(
        "<m:oMath>{}{}{}{}{}{}{}<m:r><m:rPr><m:brk/></m:rPr><m:t>+</m:t></m:r>{}</m:oMath>",
        r("y"),
        r("="),
        r("a"),
        r("+"),
        r("b"),
        r("+"),
        r("c"),
        r("d")
    );
    let shift = |markup: &str| {
        let mut para = math_paragraph(&[("", Some(markup))]);
        para.properties.alignment = Some(ParagraphAlignment::Ctr);
        paragraph_placement(&para, Some(&face), 18.0, 1.0).centre_shift_px
    };
    let space = face
        .source()
        .face()
        .expect("the bundled face parses")
        .space_advance_em()
        .expect("a space");
    let half_space = space * 18.0 * PX_PER_PT / 2.0;
    assert!((shift(&one_line) - half_space).abs() < 1e-9);
    assert!(shift(&broken).abs() < 1e-9, "{}", shift(&broken));
}

/// A displayed equation takes the width of its column and keeps its
/// markup; one sharing its paragraph with text is not limited, and limiting
/// twice leaves the last width. Text that looks like a width set elsewhere
/// is only text: the width is a field of the run, which markup cannot
/// write.
#[test]
fn a_displayed_equation_is_given_its_column_width_and_nothing_else() {
    let forged = format!("<?sg-max-width 1?>{FRACTION}");
    let body = body(vec![
        math_paragraph(&[("", Some(FRACTION))]),
        math_paragraph(&[("words ", None), ("", Some(FRACTION))]),
        math_paragraph(&[("", Some(&forged))]),
    ]);
    assert_eq!(body.paragraphs[2].runs[0].properties.math_wrap_width, None);
    let limited = limit_equation_widths(limit_equation_widths(body, 200.0), 300.0);
    let alone = &limited.paragraphs[0].runs[0].properties;
    assert_eq!(math_markup(alone), Some(FRACTION));
    let width = alone.math_wrap_width.expect("a width").raw();
    assert!((width - 300.0 / PX_PER_PT).abs() < 1e-9, "{width}");
    let beside = &limited.paragraphs[1].runs[1].properties;
    assert_eq!(beside.math_wrap_width, None);
    assert_eq!(math_markup(beside), Some(FRACTION));
    let forged_run = &limited.paragraphs[2].runs[0].properties;
    assert_eq!(math_markup(forged_run), Some(forged.as_str()));
    let width = forged_run
        .math_wrap_width
        .expect("the column's width")
        .raw();
    assert!((width - 300.0 / PX_PER_PT).abs() < 1e-9, "{width}");
}

/// `markup`'s typeset box at `size` pt, as the measurer answers it.
fn typeset_box(markup: &str, size: f64) -> slideglance_font::AtomicRunBox {
    let face = face();
    let measurer = MathMeasurer::new(Box::new(HeuristicTextMeasurer), &face);
    let props = RunProperties {
        math: Some(markup.to_owned()),
        ..RunProperties::default()
    };
    measurer
        .atomic_run_box(&props, size)
        .expect("the markup typesets")
}

/// A run of `text` at 24 pt standing in for `markup` where one is given.
fn at_24(text: &str, markup: Option<&str>) -> TextRun {
    TextRun {
        text: text.to_owned(),
        properties: RunProperties {
            font_size: Some(Pt::new(24.0)),
            math: markup.map(str::to_owned),
            ..RunProperties::default()
        },
        field_type: None,
    }
}

/// PowerPoint drops the first baseline until a tall equation's top sits its
/// room below the inset, 0.144 of its size, rather than setting the baseline
/// by the text face's ascender and letting the equation reach above the
/// inset; the baseline is drawn on the whole point nearest to that.
#[test]
fn an_equation_on_the_first_line_starts_its_room_below_the_top_inset() {
    let face = face();
    let drawn = draw_math(
        &body(vec![paragraph(
            ParagraphProperties::default(),
            vec![at_24("a/b", Some(FRACTION))],
        )]),
        400.0,
        Some(&face),
    );
    let ascent = typeset_box(FRACTION, 24.0).ascent;
    let room = EQUATION_ROOM_ABOVE_EM * 24.0 * PX_PER_PT;
    let expected = baseline_on_whole_point_pt((ascent + room) / PX_PER_PT) * PX_PER_PT;
    let baseline = drawn.lines[0].baseline - drawn.block_top;
    assert!((baseline - expected).abs() < 0.01, "{baseline} {expected}");
}

/// A line holding an equation stacks as any line, part above the baseline
/// and part below: a fraction followed by a line of text steps by the
/// fraction's descent and the text's ascent, each baseline on the whole
/// point nearest to where the steps put it.
#[test]
fn a_line_after_an_equation_steps_by_its_descent_and_the_text_ascent() {
    let face = face();
    let b = body(vec![
        paragraph(
            ParagraphProperties::default(),
            vec![at_24("a/b", Some(FRACTION))],
        ),
        paragraph(ParagraphProperties::default(), vec![at_24("words", None)]),
    ]);
    let measurer = MathMeasurer::new(Box::new(HeuristicTextMeasurer), &face);
    let ratio = default_ascender_ratio_of(&b.paragraphs, &measurer);
    let drawn = draw_math(&b, 400.0, Some(&face));
    let step = drawn.lines[1].baseline - drawn.lines[0].baseline;
    let fraction = typeset_box(FRACTION, 24.0);
    let on_point = |px: f64| baseline_on_whole_point_pt(px / PX_PER_PT) * PX_PER_PT;
    let first = fraction.ascent + EQUATION_ROOM_ABOVE_EM * 24.0 * PX_PER_PT;
    let expected = on_point(first + fraction.descent + ratio * 24.0 * PX_PER_PT) - on_point(first);
    assert!((step - expected).abs() < 0.01, "{step} {expected}");
}

/// PowerPoint centres a paragraph holding only an equation whatever its
/// alignment, and under `ctr` sets it left of that by half a space; an
/// equation after text keeps the paragraph's own alignment.
#[test]
fn a_paragraph_of_only_an_equation_is_centred_as_powerpoint_centres_it() {
    let face = face();
    let space = face
        .source()
        .face()
        .expect("the bundled face parses")
        .space_advance_em()
        .expect("a space");
    let shift = space * 24.0 * PX_PER_PT / 2.0;
    let x = |alignment: Option<ParagraphAlignment>, lead: Option<&str>| {
        let mut runs: Vec<TextRun> = lead.map(|t| at_24(t, None)).into_iter().collect();
        runs.push(at_24("", Some(FRACTION)));
        let props = ParagraphProperties {
            alignment,
            ..ParagraphProperties::default()
        };
        let drawn = draw_math(&body(vec![paragraph(props, runs)]), 400.0, Some(&face));
        equations_of(&drawn)[0].x
    };
    let left = x(Some(ParagraphAlignment::L), None);
    for alignment in [
        None,
        Some(ParagraphAlignment::R),
        Some(ParagraphAlignment::Just),
    ] {
        assert!((x(alignment, None) - left).abs() < 0.01, "{alignment:?}");
    }
    let centred = x(Some(ParagraphAlignment::Ctr), None);
    assert!(
        (left - centred - shift).abs() < 0.01,
        "{left} {centred} {shift}"
    );
    let after_text = x(Some(ParagraphAlignment::L), Some("ab"));
    assert!(after_text < centred - 20.0, "{after_text} {centred}");
}
