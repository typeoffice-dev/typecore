use super::test_sizes::{laid_out_size, level_sizes};
use super::*;

/// The bundled face's bytes, which every test here sets with.
macro_rules! face_or_return {
    () => {
        MathFontSource::bundled().data.as_ref().clone()
    };
}

fn set_with(face: &MathFace<'_>, latex: &str) -> Typeset {
    let omml = crate::latex_to_omml(latex).expect("the equation converts");
    typeset_omml_with(&omml, TypesetOptions::default(), face).expect("the equation typesets")
}

fn typeset_mathml(mathml: &str, options: TypesetOptions) -> Result<Typeset, MathError> {
    let source = MathFontSource::bundled();
    let face = source.face()?;
    typeset_mathml_with(mathml, options, &face)
}

/// lecture-en slide 4: a bracketed matrix whose cells hold delimiters
/// is typeset. The matrix's cells are typeset from markup whose
/// delimiters are sized already, which must not size them a second
/// time.
#[test]
fn a_matrix_holding_delimiters_in_several_cells_typesets() {
    let fence = |c: &str| format!("<mo form=\"prefix\" fence=\"true\" stretchy=\"true\">{c}</mo>");
    let cell = |n: &str| {
        format!(
            "<mtd><msup><mi>x</mi><mrow class=\"omml-delimiter\">{}<mn>{n}</mn>{}</mrow></msup></mtd>",
            fence("("),
            fence(")")
        )
    };
    let mathml = format!(
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"block\">\
         <mrow class=\"omml-delimiter\">{}<mtable class=\"omml-matrix\">\
         <mtr>{}</mtr><mtr>{}</mtr></mtable>{}</mrow></math>",
        fence("["),
        cell("1"),
        cell("2"),
        fence("]")
    );
    let t = typeset_mathml(&mathml, TypesetOptions::default()).expect("the matrix typesets");
    assert!(t.width > 0.0, "{t:?}");
}

#[test]
fn a_fraction_has_extent_above_and_below_the_baseline() {
    let bytes = face_or_return!();
    let face = MathFace::new(&bytes, 0).expect("the test face parses");
    let t = set_with(&face, r"\frac{1}{2}");
    assert!(t.width > 0.0, "{t:?}");
    assert!(t.ascent > 0.0 && t.descent > 0.0, "{t:?}");
    assert!(
        t.drawables.iter().any(|d| matches!(d, Drawable::Rule(_))),
        "the fraction bar is a rule: {t:?}"
    );
}

#[test]
fn the_same_equation_typesets_to_the_same_bytes_twice() {
    let bytes = face_or_return!();
    let face = MathFace::new(&bytes, 0).expect("the test face parses");
    let first = set_with(&face, r"x = \frac{-b \pm \sqrt{b^2-4ac}}{2a}");
    let second = set_with(&face, r"x = \frac{-b \pm \sqrt{b^2-4ac}}{2a}");
    assert_eq!(first, second);
}

#[test]
fn a_script_is_set_smaller_than_its_base() {
    let bytes = face_or_return!();
    let face = MathFace::new(&bytes, 0).expect("the test face parses");
    let t = set_with(&face, "x^2");
    let mut sizes: Vec<f64> = t
        .drawables
        .iter()
        .filter_map(|d| match d {
            Drawable::Glyph(g) => Some(g.size),
            Drawable::Rule(_) | Drawable::Line(_) => None,
        })
        .collect();
    sizes.sort_by(f64::total_cmp);
    assert!(
        sizes.first() < sizes.last(),
        "the exponent is smaller than the base: {sizes:?}"
    );
}

#[test]
fn the_same_glyph_has_the_same_path_data() {
    let bytes = face_or_return!();
    let face = MathFace::new(&bytes, 0).expect("the test face parses");
    let t = set_with(&face, "xx");
    let glyphs: Vec<&Glyph> = t
        .drawables
        .iter()
        .filter_map(|d| match d {
            Drawable::Glyph(g) => Some(g),
            Drawable::Rule(_) | Drawable::Line(_) => None,
        })
        .collect();
    assert_eq!(glyphs.len(), 2, "{t:?}");
    assert_eq!(glyphs[0].id, glyphs[1].id);
    assert_eq!(glyphs[0].path_data, glyphs[1].path_data);
    assert!(glyphs[0].x < glyphs[1].x, "the second x is to the right");
}

#[test]
fn size_scales_the_whole_equation() {
    let bytes = face_or_return!();
    let face = MathFace::new(&bytes, 0).expect("the test face parses");
    let omml = crate::latex_to_omml("E = mc^2").expect("converts");
    let small = typeset_omml_with(
        &omml,
        TypesetOptions {
            font_size_pt: 10.0,
            max_width_pt: None,
        },
        &face,
    )
    .expect("sets");
    let large = typeset_omml_with(
        &omml,
        TypesetOptions {
            font_size_pt: 20.0,
            max_width_pt: None,
        },
        &face,
    )
    .expect("sets");
    // Each glyph's advance is rounded to ADVANCE_STEP_PT at either size, so
    // the widths scale by two to within half a step a glyph on each side.
    let glyphs = small
        .drawables
        .iter()
        .filter(|d| matches!(d, Drawable::Glyph(_)))
        .count();
    let slack = 1.5 * ADVANCE_STEP_PT * glyphs as f64;
    assert!(
        (large.width - 2.0 * small.width).abs() <= slack,
        "{} against twice {}",
        large.width,
        small.width
    );
}

/// Every glyph's advance is the face's advance at the size it is laid out
/// at, rounded half away from zero to `ADVANCE_STEP_PT`, as PowerPoint
/// rounds it (testing/powerpoint-probes/math-wrap), and the glyphs of a
/// row stand those advances apart.
#[test]
fn a_glyph_advances_by_its_advance_rounded_to_the_step() {
    let bytes = face_or_return!();
    let face = MathFace::new(&bytes, 0).expect("the test face parses");
    let omml = crate::latex_to_omml("abcdefxyz").expect("converts");
    for size in [14.0, 18.0, 23.0, 24.0, 31.0] {
        let set = typeset_omml_with(
            &omml,
            TypesetOptions {
                font_size_pt: size,
                max_width_pt: None,
            },
            &face,
        )
        .expect("sets");
        let glyphs: Vec<&Glyph> = set
            .drawables
            .iter()
            .filter_map(|d| match d {
                Drawable::Glyph(g) => Some(g),
                Drawable::Rule(_) | Drawable::Line(_) => None,
            })
            .collect();
        assert_eq!(glyphs.len(), 9, "{set:?}");
        for (g, next) in glyphs.iter().zip(glyphs.iter().skip(1)) {
            let rounded = stepped_advance(face.advance_em(g.id) * size);
            assert!(
                (g.advance - rounded).abs() < 1e-4,
                "at {size} pt a glyph advances {} where its rounded advance is {rounded}",
                g.advance
            );
            assert!(
                (next.x - g.x - rounded).abs() < 1e-4,
                "at {size} pt the next glyph stands {} on, not {rounded}",
                next.x - g.x
            );
        }
    }
}

/// Each level is drawn at its whole point and laid out at its exact
/// size: a glyph's advance is the face's advance at the exact size,
/// its drawn size that size rounded half up. At 12.5 pt the base is
/// drawn at 13 and at 10.3 pt at 10, so both halves of the rounding are
/// in the case, and a script's script checks the second level.
#[test]
fn a_glyph_is_drawn_at_its_levels_whole_point_and_laid_out_at_its_exact_size() {
    let bytes = face_or_return!();
    let face = MathFace::new(&bytes, 0).expect("the test face parses");
    let omml = crate::latex_to_omml("b^{x^{2}}").expect("converts");
    for size in [10.3, 12.5, 17.0, 23.0] {
        let set = typeset_omml_with(
            &omml,
            TypesetOptions {
                font_size_pt: size,
                max_width_pt: None,
            },
            &face,
        )
        .expect("sets");
        let glyphs: Vec<&Glyph> = set
            .drawables
            .iter()
            .filter_map(|d| match d {
                Drawable::Glyph(g) => Some(g),
                Drawable::Rule(_) | Drawable::Line(_) => None,
            })
            .collect();
        assert_eq!(glyphs.len(), 3, "{set:?}");
        let levels = level_sizes(&face, size);
        let mut exact_sizes = Vec::new();
        for g in &glyphs {
            let exact = laid_out_size(&face, &levels, g);
            // The sizes are in f32 in the layout, so the exact size carries its error.
            let whole = (exact + 0.5 + 1e-4).floor();
            assert!(
                (g.size - whole).abs() < 1e-3,
                "at {size} pt a glyph laid out at {exact} pt is drawn at {}, not {whole}",
                g.size
            );
            exact_sizes.push(exact);
        }
        assert!(
            (exact_sizes[0] - size).abs() < 1e-3,
            "the base is laid out at {}, not {size}",
            exact_sizes[0]
        );
        assert!(
            exact_sizes[1] < size && exact_sizes[2] < exact_sizes[1],
            "three levels: {exact_sizes:?}"
        );
    }
}

/// The glyphs of `t` grouped by line, each line's glyph count and
/// its right edge, from the top line down.
fn lines_of(t: &Typeset) -> Vec<(usize, f64)> {
    let mut lines: Vec<(f64, usize, f64)> = Vec::new();
    for d in &t.drawables {
        if let Drawable::Glyph(g) = d {
            match lines.iter_mut().find(|l| (l.0 - g.y).abs() < 0.01) {
                Some(l) => {
                    l.1 += 1;
                    l.2 = l.2.max(g.x + g.advance);
                }
                None => lines.push((g.y, 1, g.x + g.advance)),
            }
        }
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines.into_iter().map(|l| (l.1, l.2)).collect()
}

/// PowerPoint 16.113 for Mac breaks an equation wider than its box
/// before its operators (SlideGlance 1's `SlideGlance/slideglance:testing/corpus/probes/math_wrap.py`): a
/// relation opens a part of its own that does not follow a part it
/// cannot share a line with, so `y` stands alone above `= a + b ...`,
/// and a part wider than the box fills each line with as many binary
/// operators as fit.
#[test]
fn a_wide_equation_breaks_before_its_operators_within_the_width() {
    let bytes = face_or_return!();
    let face = MathFace::new(&bytes, 0).expect("the test face parses");
    let omml = crate::latex_to_omml("y=a+b-c+d-e+f-g+h-i+j-k+l-m").expect("converts");
    let options = |max_width_pt| TypesetOptions {
        font_size_pt: 24.0,
        max_width_pt,
    };
    let whole = typeset_omml_with(&omml, options(None), &face).expect("sets");
    assert_eq!(lines_of(&whole).len(), 1);
    let max = whole.width / 3.0;
    let broken = typeset_omml_with(&omml, options(Some(max)), &face).expect("sets");
    let lines = lines_of(&broken);
    assert!(lines.len() >= 4, "{lines:?}");
    assert_eq!(lines[0].0, 1, "y stands alone: {lines:?}");
    for (_, right) in &lines {
        assert!(*right <= max + 1.0, "{lines:?} against {max}");
    }
    let total: usize = lines.iter().map(|l| l.0).sum();
    assert_eq!(total, lines_of(&whole)[0].0, "no glyph is dropped");
    // An equation that fits is not broken.
    let fits = typeset_omml_with(&omml, options(Some(whole.width + 1.0)), &face).expect("sets");
    assert_eq!(lines_of(&fits).len(), 1);
}

/// A row of any length breaks into the lines it needs: PowerPoint 16.114 broke a row of 599
/// members in a narrow box as it broke one of 199 (`testing/powerpoint-probes/text-gaps`,
/// `math-limits`, slides 9 to 12). Each line costs what its own members cost, so a row of
/// thousands of members breaks in a time a slide allows.
#[test]
fn a_row_of_any_length_breaks_into_its_lines() {
    let bytes = face_or_return!();
    let face = MathFace::new(&bytes, 0).expect("the test face parses");
    let options = TypesetOptions {
        font_size_pt: 12.0,
        max_width_pt: Some(60.0),
    };
    // `a+a+...+a`: a member for each letter and each operator.
    let terms = |count: usize| vec!["a"; count].join("+");
    let short = typeset_omml_with(
        &crate::latex_to_omml(&terms(100)).expect("converts"),
        options,
        &face,
    )
    .expect("sets");
    let long = typeset_omml_with(
        &crate::latex_to_omml(&terms(5000)).expect("converts"),
        options,
        &face,
    )
    .expect("sets");
    let (short, long) = (lines_of(&short).len(), lines_of(&long).len());
    assert!(short > 1, "{short}");
    assert!(long > short * 40, "{long} against {short}");
}

/// A displayed equation broken by hand past PowerPoint's bounds draws nothing: more than 100
/// breaks, or 200 operators with any break (`testing/powerpoint-probes/text-gaps`,
/// `math-breaks`, `math-members`, `math-limit`).
#[test]
fn a_hand_broken_equation_past_powerpoints_bounds_is_past_the_limit() {
    let bytes = face_or_return!();
    let face = MathFace::new(&bytes, 0).expect("the test face parses");
    let options = TypesetOptions {
        font_size_pt: 12.0,
        max_width_pt: None,
    };
    // `lines` lines of `terms` terms each, every continued line opening with a broken `+`,
    // and `more` terms after the last.
    let omml = |lines: usize, terms: usize, more: usize| {
        let run = |t: &str| format!("<m:r><m:t>{t}</m:t></m:r>");
        let term = format!("{}{}", run("+"), run("a"));
        let brk = format!("<m:r><m:rPr><m:brk/></m:rPr><m:t>+</m:t></m:r>{}", run("a"));
        let rest = term.repeat(terms - 1);
        let first = format!("{}{rest}", run("a"));
        let body = first + &format!("{brk}{rest}").repeat(lines - 1) + &term.repeat(more);
        format!("<m:oMathPara><m:oMath>{body}</m:oMath></m:oMathPara>")
    };
    let set = |lines: usize, terms: usize, more: usize| {
        typeset_omml_with(&omml(lines, terms, more), options, &face)
    };
    assert!(set(101, 1, 0).is_ok());
    assert!(matches!(set(102, 1, 0), Err(MathError::PastLimit(_))));
    // 199 operators on two lines are drawn, 200 are not.
    assert!(set(2, 100, 0).is_ok());
    assert!(matches!(set(2, 100, 1), Err(MathError::PastLimit(_))));
    // With no break, any length is drawn.
    assert!(set(1, 300, 0).is_ok());
}

#[test]
fn a_root_that_is_not_math_is_refused() {
    let _ = face_or_return!();
    let err = typeset_mathml("<mi>x</mi>", TypesetOptions::default()).unwrap_err();
    assert!(matches!(err, MathError::MathMl(_)), "{err}");
}

#[test]
fn malformed_markup_is_refused() {
    let _ = face_or_return!();
    let err = typeset_mathml("<math><mi>x", TypesetOptions::default()).unwrap_err();
    assert!(matches!(err, MathError::Xml(_)), "{err}");
}

#[test]
fn a_colour_reaches_the_display_list() {
    let _ = face_or_return!();
    let t = typeset_mathml(
        r##"<math><mi mathcolor="#FF0000">x</mi></math>"##,
        TypesetOptions::default(),
    )
    .expect("sets");
    let colored = t.drawables.iter().any(|d| match d {
        Drawable::Glyph(g) => g.color.as_deref() == Some("#FF0000"),
        Drawable::Rule(_) | Drawable::Line(_) => false,
    });
    assert!(colored, "{t:?}");
}

#[test]
fn the_transform_places_the_outline_and_flips_it() {
    let g = Glyph {
        id: 1,
        path_data: "M 0 0".to_string(),
        x: 3.5,
        y: -2.0,
        size: 20.0,
        advance: 10.0,
        mirrored: false,
        color: None,
        opacity: 1.0,
    };
    assert_eq!(g.transform(1000.0), "translate(3.5 -2) scale(0.02 -0.02)");
    let mirrored = Glyph {
        mirrored: true,
        ..g
    };
    assert_eq!(
        mirrored.transform(1000.0),
        "translate(13.5 -2) scale(-0.02 -0.02)"
    );
}

#[test]
fn coordinates_are_formatted_the_same_way_on_every_platform() {
    assert_eq!(coord(0.0), "0");
    assert_eq!(coord(-0.0), "0");
    assert_eq!(coord(1.0), "1");
    assert_eq!(coord(1.5), "1.5");
    assert_eq!(coord(1.0004), "1");
    assert_eq!(coord(-2.25), "-2.25");
}

#[test]
fn a_glyph_is_drawn_at_the_size_it_was_set_at() {
    // Cambria Math has 2048 units to the em: at 20 pt a scale of three
    // decimals would be 0.01 and draw every glyph 2.4 % too large.
    let g = Glyph {
        id: 1,
        path_data: "M 0 0".to_string(),
        x: 0.0,
        y: 0.0,
        size: 20.0,
        advance: 10.0,
        mirrored: false,
        color: None,
        opacity: 1.0,
    };
    let transform = g.transform(2048.0);
    let scale: f64 = transform
        .split("scale(")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .and_then(|v| v.parse().ok())
        .expect("the transform writes a scale");
    assert!(
        (scale * 2048.0 - 20.0).abs() < 1e-3,
        "{transform}: drawn at {} pt",
        scale * 2048.0
    );
}

#[test]
fn every_equation_of_the_suite_typesets() {
    let bytes = face_or_return!();
    let face = MathFace::new(&bytes, 0).expect("the test face parses");
    for latex in crate::typeset::tests::SUITE {
        let omml = crate::latex_to_omml(latex).unwrap_or_else(|e| panic!("{latex}: {e}"));
        let t = typeset_omml_with(&omml, TypesetOptions::default(), &face)
            .unwrap_or_else(|e| panic!("{latex}: {e}"));
        assert!(t.width > 0.0, "{latex}: {t:?}");
        assert!(!t.drawables.is_empty(), "{latex}");
    }
}

/// The equations `tests/equations.rs` converts, set here as well so
/// the drawing path covers the same ground as the conversion path.
const SUITE: &[&str] = &[
    r"x = \frac{-b \pm \sqrt{b^2-4ac}}{2a}",
    r"E = mc^2",
    r"\sum_{i=1}^{n} i = \frac{n(n+1)}{2}",
    r"\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}",
    r"A = \begin{pmatrix}1&2\\3&4\end{pmatrix}",
    r"\lim_{x \to 0} \frac{\sin x}{x} = 1",
    r"\alpha\beta\gamma\delta\epsilon",
    r"\mathbb{R} \subset \mathbb{C}",
    r"f(x) = \begin{cases} x^2 & x > 0 \\ 0 & x \le 0 \end{cases}",
    r"\vec{v} \cdot \vec{w} = \|v\|\|w\|\cos\theta",
    r"\frac{\partial u}{\partial t} = \nabla^2 u",
    r"\binom{n}{k} = \frac{n!}{k!(n-k)!}",
    r"\prod_{p} \frac{1}{1-p^{-s}}",
    r"\log_2 8 = 3",
    r"\overline{z} = a - bi",
];
