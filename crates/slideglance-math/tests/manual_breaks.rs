//! A hand-written line break in LaTeX: how it reaches OMML, what the
//! typesetter draws of it, and what is refused.

use slideglance_math::typeset::{
    Drawable, Glyph, MathFontSource, Typeset, TypesetOptions, typeset_omml_with,
};
use slideglance_math::{MathError, latex_to_omml, mathml_to_omml, omml_to_mathml};

fn omml(latex: &str) -> String {
    latex_to_omml(latex).unwrap_or_else(|e| panic!("{latex}: {e}"))
}

fn set(omml: &str) -> Typeset {
    let source = MathFontSource::bundled();
    let face = source.face().expect("the bundled face parses");
    typeset_omml_with(omml, TypesetOptions::default(), &face).expect("the equation typesets")
}

fn glyphs(set: &Typeset) -> Vec<&Glyph> {
    set.drawables
        .iter()
        .filter_map(|d| match d {
            Drawable::Glyph(g) => Some(g),
            Drawable::Rule(_) | Drawable::Line(_) => None,
        })
        .collect()
}

/// The distinct baselines the glyphs stand on, top to bottom.
fn baselines(set: &Typeset) -> Vec<f64> {
    let mut ys: Vec<f64> = glyphs(set).iter().map(|g| g.y).collect();
    ys.sort_by(f64::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    ys
}

/// The glyphs standing on baseline `row`, left to right.
fn row(set: &Typeset, row: usize) -> Vec<&Glyph> {
    let y = baselines(set)[row];
    let mut out: Vec<&Glyph> = glyphs(set)
        .into_iter()
        .filter(|g| (g.y - y).abs() < 1e-3)
        .collect();
    out.sort_by(|a, b| a.x.total_cmp(&b.x));
    out
}

/// The run of `omml` that carries the `m:brk` at `at`, as markup.
fn run_with_break(omml: &str, at: usize) -> &str {
    let start = omml[..at].rfind("<m:r>").expect("a run opens before it");
    let end = at + omml[at..].find("</m:r>").expect("the run closes");
    &omml[start..end]
}

#[test]
fn a_break_is_written_on_the_run_that_opens_the_next_line() {
    let out = omml(r"x + y \\ + z");
    assert_eq!(out.matches("<m:brk/>").count(), 1, "{out}");
    let run = run_with_break(&out, out.find("<m:brk/>").expect("one break"));
    assert!(run.contains("<m:t>+</m:t>"), "{run}");
    // The `+` that opens the line is the binary operator of the formula,
    // upright, not an italic identifier the parser reads a leading sign
    // as.
    assert!(run.contains("<m:sty m:val=\"p\"/>"), "{run}");
    assert!(!run.contains("<m:sty m:val=\"i\"/>"), "{run}");
}

#[test]
fn the_second_line_stands_one_line_below_the_first() {
    let broken = set(&omml(r"x + y \\ + z"));
    let lines = baselines(&broken);
    assert_eq!(lines.len(), 2, "{lines:?}");
    // x + y on the first line, + z on the second.
    assert_eq!(row(&broken, 0).len(), 3);
    assert_eq!(row(&broken, 1).len(), 2);
    let whole = set(&omml("x + y + z"));
    assert_eq!(baselines(&whole).len(), 1);
}

#[test]
fn a_break_before_a_letter_or_a_structure_is_refused_as_powerpoint_ignores_it() {
    // PowerPoint 16.113 draws such an equation on one line
    // (`math_wrap.py`, slide 9), so the converter says where a break can
    // stand instead of writing one that does nothing.
    for source in [r"a \\ \frac{b}{c}", r"a + b \\ c", r"a \\ 2"] {
        let err = latex_to_omml(source).expect_err(source);
        assert!(
            matches!(&err, MathError::Latex(why) if why.contains("operator")),
            "{source}: {err}"
        );
    }
}

#[test]
fn a_break_the_typesetter_is_handed_before_a_letter_leaves_the_line_whole() {
    // OMML written elsewhere may carry the break on a letter run.
    let run = |text: &str| format!("<m:r><m:t>{text}</m:t></m:r>");
    let brk = |text: &str| format!("<m:r><m:rPr><m:brk/></m:rPr><m:t>{text}</m:t></m:r>");
    let on_letter = format!("<m:oMath>{}{}{}</m:oMath>", run("x"), run("+"), brk("y"));
    assert_eq!(baselines(&set(&on_letter)).len(), 1);
    let on_operator = format!("<m:oMath>{}{}</m:oMath>", run("x"), brk("+"));
    assert_eq!(baselines(&set(&on_operator)).len(), 2);
}

#[test]
fn a_continued_line_names_the_operator_it_starts_under() {
    let out = omml(r"y &= a + b \\ &= c + d");
    assert!(out.contains("<m:brk m:alnAt=\"1\"/>"), "{out}");
    let laid = set(&out);
    let first = row(&laid, 0);
    let second = row(&laid, 1);
    // y = a + b, then = c + d: the second line's `=` stands under the
    // first line's `=`, the second glyph.
    assert!(
        (second[0].x - first[1].x).abs() < 1e-3,
        "{first:?} {second:?}"
    );
}

#[test]
fn the_alignment_point_counts_the_operators_of_the_first_line() {
    let out = omml(r"y = a &+ b \\ &+ c");
    assert!(out.contains("<m:brk m:alnAt=\"2\"/>"), "{out}");
    let laid = set(&out);
    let first = row(&laid, 0);
    let second = row(&laid, 1);
    // y = a + b: the `+` is the fourth glyph.
    assert!(
        (second[0].x - first[3].x).abs() < 1e-3,
        "{first:?} {second:?}"
    );
}

#[test]
fn an_operator_inside_a_group_is_not_counted() {
    // `{a + b}` is a box in OMML, and the line's own operators are what
    // the break counts, so the `=` is the first.
    let out = omml(r"{a + b} &= c \\ &= d");
    assert!(out.contains("<m:brk m:alnAt=\"1\"/>"), "{out}");
}

#[test]
fn a_line_without_an_ampersand_starts_at_the_left_edge() {
    let out = omml(r"y &= a + b \\ + c");
    assert!(out.contains("<m:brk/>"), "{out}");
    let laid = set(&out);
    assert!((row(&laid, 1)[0].x - row(&laid, 0)[0].x).abs() < 1e-3);
}

#[test]
fn a_break_survives_the_trip_through_mathml() {
    let out = omml(r"y &= a + b \\ &= c + d");
    let mathml = omml_to_mathml(&out).expect("reads back");
    assert!(
        mathml.contains("<mspace linebreak=\"newline\" data-alnat=\"1\"/>"),
        "{mathml}"
    );
    let again = mathml_to_omml(&mathml).expect("writes again");
    assert!(again.contains("<m:brk m:alnAt=\"1\"/>"), "{again}");
    // And it draws the same two lines.
    assert_eq!(baselines(&set(&again)).len(), 2);
}

#[test]
fn a_break_inside_a_group_or_an_environment_is_the_parsers() {
    let aligned = omml(r"\begin{aligned} a &= b \\ c &= d \end{aligned}");
    assert!(!aligned.contains("<m:brk"), "{aligned}");
    // A group is not the top of the formula, so a `\\` in one is refused
    // by the LaTeX parser as it always was.
    assert!(matches!(
        latex_to_omml(r"{a \\ b}"),
        Err(MathError::Latex(_))
    ));
}

#[test]
fn an_escaped_ampersand_is_a_character() {
    let out = omml(r"a \& b");
    assert!(!out.contains("<m:brk"), "{out}");
    assert_eq!(baselines(&set(&out)).len(), 1);
}

#[test]
fn a_spacing_length_after_a_break_is_dropped() {
    let plain = omml(r"a \\ + b");
    assert_eq!(omml(r"a \\[6pt] + b"), plain);
}

#[test]
fn a_source_that_breaks_nowhere_converts_as_it_did() {
    // No top-level break or alignment point: the one-line path.
    let out = omml(r"\frac{a}{b} + c^2");
    assert!(!out.contains("<m:brk"), "{out}");
}

#[test]
fn a_misplaced_break_or_alignment_point_is_refused_with_the_reason() {
    for source in [
        r"a \\ \\ b",
        r"\\ a",
        r"a &= b \\ c &= d",
        r"a & = & b",
        r"a = b \\ &= c",
        r"a & b \\ &c",
    ] {
        let err = latex_to_omml(source).expect_err(source);
        assert!(matches!(err, MathError::Latex(_)), "{source}: {err}");
    }
}

/// PowerPoint draws a hand-broken equation of 101 lines and nothing for one of 102
/// (`testing/powerpoint-probes/text-gaps`, `math-breaks`), so the source is refused past it;
/// past 256 lines it is refused before it is converted.
#[test]
fn the_number_of_hand_broken_lines_is_bounded() {
    let lines = |n: usize| vec!["a"; n].join(r" \\ + ");
    let at_limit = omml(&lines(101));
    assert_eq!(at_limit.matches("<m:brk/>").count(), 100);
    let past = latex_to_omml(&lines(102)).expect_err("past PowerPoint's limit");
    assert!(matches!(past, MathError::PastLimit(_)), "{past}");
    let far = latex_to_omml(&lines(257)).expect_err("past the limit");
    assert!(matches!(far, MathError::Unsupported(_)), "{far}");
}

#[test]
fn an_equation_of_many_lines_past_powerpoints_limit_draws_nothing() {
    // 300 breaks straight in OMML, which has no limit of its own: PowerPoint
    // 16.114 draws nothing for a displayed equation of more than 100 breaks
    // (`testing/powerpoint-probes/text-gaps`, `math-breaks`).
    let run = |text: &str| format!("<m:r><m:t>{text}</m:t></m:r>");
    let brk = |text: &str| format!("<m:r><m:rPr><m:brk/></m:rPr><m:t>{text}</m:t></m:r>");
    let mut body = run("x");
    for _ in 0..300 {
        body.push_str(&brk("+"));
        body.push_str(&run("y"));
    }
    let omml = format!("<m:oMath>{body}</m:oMath>");
    let source = MathFontSource::bundled();
    let face = source.face().expect("the bundled face parses");
    let past = typeset_omml_with(&omml, TypesetOptions::default(), &face);
    assert!(matches!(past, Err(MathError::PastLimit(_))), "{past:?}");
}
