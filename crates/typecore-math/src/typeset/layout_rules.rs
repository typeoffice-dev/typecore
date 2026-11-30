//! The layout rules read off PowerPoint's own export of the probe decks
//! (SlideGlance 1's `SlideGlance/slideglance:testing/corpus/probes/math.py`), each held on the typeset result.

use super::*;

fn set(omml: &str) -> Typeset {
    let source = MathFontSource::bundled();
    let face = source.face().expect("the bundled face parses");
    typeset_omml_with(omml, TypesetOptions::default(), &face).expect("the equation typesets")
}

fn glyphs(t: &Typeset) -> Vec<&Glyph> {
    t.drawables
        .iter()
        .filter_map(|d| match d {
            Drawable::Glyph(g) => Some(g),
            Drawable::Rule(_) | Drawable::Line(_) => None,
        })
        .collect()
}

/// The distinct baselines the glyphs stand on, top to bottom.
fn baselines(t: &Typeset) -> Vec<f64> {
    let mut ys: Vec<f64> = glyphs(t).iter().map(|g| g.y).collect();
    ys.sort_by(f64::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    ys
}

fn run(text: &str) -> String {
    format!("<m:r><m:t>{text}</m:t></m:r>")
}

/// math.pptx slide 14 and math-settings.pptx slide 4: the equations of
/// one paragraph start at one x unless `m:jc` centres each.
#[test]
fn the_equations_of_a_paragraph_align_at_their_left_edges() {
    let para = |pr: &str| {
        set(&format!(
            "<m:oMathPara>{pr}<m:oMath>{}</m:oMath><m:oMath>{}</m:oMath></m:oMathPara>",
            run("x"),
            run("yyyy")
        ))
    };
    let starts = |t: &Typeset| {
        let g = glyphs(t);
        let first_row = g.iter().map(|g| g.y).fold(f64::INFINITY, f64::min);
        let x_of = |top: bool| {
            g.iter()
                .filter(|g| ((g.y - first_row).abs() < 1e-3) == top)
                .map(|g| g.x)
                .fold(f64::INFINITY, f64::min)
        };
        (x_of(true), x_of(false))
    };
    let (a, b) = starts(&para(""));
    assert!((a - b).abs() < 1e-3, "{a} against {b}");
    let (a, b) = starts(&para(
        "<m:oMathParaPr><m:jc m:val=\"center\"/></m:oMathParaPr>",
    ));
    assert!(a > b + 1.0, "centred: {a} against {b}");
}

/// math.pptx slide 7: `m:baseJc` top puts the first row on the
/// equation's baseline and `bot` the last.
#[test]
fn an_equation_array_aligned_at_the_top_sits_on_its_first_row() {
    let array = |jc: &str| {
        set(&format!(
            "<m:oMath><m:eqArr><m:eqArrPr><m:baseJc m:val=\"{jc}\"/></m:eqArrPr>\
             <m:e>{}</m:e><m:e>{}</m:e><m:e>{}</m:e></m:eqArr></m:oMath>",
            run("x"),
            run("y"),
            run("z")
        ))
    };
    let top = baselines(&array("top"));
    assert!(top[0].abs() < 1e-3, "{top:?}");
    let bottom = baselines(&array("bot"));
    assert!(bottom[2].abs() < 1e-3, "{bottom:?}");
    // `bottom`, the schema's spelling, and `inline` centre the array as
    // `center` does.
    let centre = baselines(&array("center"));
    assert!(centre[0] < -1.0 && centre[2] > 1.0, "{centre:?}");
    assert_eq!(baselines(&array("bottom")), centre);
    assert_eq!(baselines(&array("inline")), centre);
}

/// math.pptx slides 8 and 12: the rows of an equation array and the
/// lines of a broken equation stand one line pitch apart, a row with a
/// descender included, and a taller row stands clear of the one above.
#[test]
fn rows_and_broken_lines_stand_one_line_pitch_apart() {
    let tall =
        "<m:f><m:num><m:r><m:t>a</m:t></m:r></m:num><m:den><m:r><m:t>b</m:t></m:r></m:den></m:f>";
    let array = set(&format!(
        "<m:oMath><m:eqArr><m:e>{}</m:e><m:e>{}</m:e><m:e>{}</m:e></m:eqArr></m:oMath>",
        run("x"),
        run("y"),
        run("z")
    ));
    let rows = baselines(&array);
    assert_eq!(rows.len(), 3, "{rows:?}");
    let pitch = rows[1] - rows[0];
    assert!((rows[2] - rows[1] - pitch).abs() < 1e-3, "{rows:?}");
    let broken = set(&format!(
        "<m:oMath>{}<m:r><m:rPr><m:brk/></m:rPr><m:t>+</m:t></m:r>{}</m:oMath>",
        run("x"),
        run("y")
    ));
    let lines = baselines(&broken);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        (lines[1] - lines[0] - pitch).abs() < 1e-3,
        "{lines:?} against {pitch}"
    );
    // A fraction reaches above the line pitch and pushes its row down.
    let with_fraction = set(&format!(
        "<m:oMath><m:eqArr><m:e>{}</m:e><m:e>{tall}</m:e></m:eqArr></m:oMath>",
        run("x")
    ));
    let ys: Vec<f64> = glyphs(&with_fraction).iter().map(|g| g.y).collect();
    let lowest = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert!(
        lowest - ys[0] > pitch,
        "the denominator sits below the second line's baseline: {ys:?} against {pitch}"
    );
}

/// math.pptx slide 12: a line broken at `m:alnAt` 2 starts under the
/// second operator of the first line, and one without it at the first
/// line's start; the operator opening the line takes no space before it.
#[test]
fn a_broken_line_starts_under_the_operator_it_names() {
    let broken = |brk: &str| {
        set(&format!(
            "<m:oMath>{}{}{}{}{}<m:r><m:rPr>{brk}</m:rPr><m:t>+</m:t></m:r>{}</m:oMath>",
            run("y"),
            run("="),
            run("a"),
            run("+"),
            run("b"),
            run("c")
        ))
    };
    let first_on = |t: &Typeset, row: usize| {
        let lines = baselines(t);
        glyphs(t)
            .iter()
            .filter(|g| (g.y - lines[row]).abs() < 1e-3)
            .map(|g| g.x)
            .fold(f64::INFINITY, f64::min)
    };
    let plain = broken("<m:brk/>");
    assert!((first_on(&plain, 1) - first_on(&plain, 0)).abs() < 1e-3);
    let aligned = broken("<m:brk m:alnAt=\"2\"/>");
    let plus = glyphs(&aligned)
        .iter()
        .filter(|g| g.y.abs() < 1e-3)
        .map(|g| g.x)
        .collect::<Vec<_>>();
    // y, =, a, +, b: the second operator is the fourth glyph.
    assert!((first_on(&aligned, 1) - plus[3]).abs() < 1e-3, "{plus:?}");
}

/// math.pptx slide 9: `&` in the rows of an equation array draws nothing
/// and stands at one x in every row, so the operators after it align.
#[test]
fn the_rows_of_an_equation_array_align_at_their_ampersands() {
    let array = set(&format!(
        "<m:oMath><m:eqArr><m:e>{}{}{}{}</m:e><m:e>{}{}{}{}</m:e></m:eqArr></m:oMath>",
        run("x"),
        run("&amp;"),
        run("="),
        run("1"),
        run("yyy"),
        run("&amp;"),
        run("="),
        run("22"),
    ));
    let rows = baselines(&array);
    let source = MathFontSource::bundled();
    let face = source.face().expect("the bundled face parses");
    let equals = face.characters_of(&glyphs(&array).iter().map(|g| g.id).collect());
    let eq_x: Vec<f64> = glyphs(&array)
        .iter()
        .filter(|g| equals.get(&g.id) == Some(&'='))
        .map(|g| g.x)
        .collect();
    assert_eq!(eq_x.len(), 2, "{rows:?}");
    assert!((eq_x[0] - eq_x[1]).abs() < 1e-3, "{eq_x:?}");
    assert!(
        !equals.values().any(|c| *c == '&'),
        "the alignment point draws no glyph"
    );
}

/// math.pptx slide 15: a lower limit hangs by the face's limit constant
/// below a base that is no operator, `lim`.
#[test]
fn a_lower_limit_drops_by_the_limit_constant() {
    let source = MathFontSource::bundled();
    let face = source.face().expect("the bundled face parses");
    let drop = face
        .nary_constants()
        .expect("the face has limit constants")
        .lower_limit_baseline_drop_min
        * TypesetOptions::default().font_size_pt;
    let t = set(
        "<m:oMath><m:limLow><m:e><m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>lim</m:t></m:r></m:e>\
         <m:lim><m:r><m:t>n</m:t></m:r></m:lim></m:limLow></m:oMath>",
    );
    let rows = baselines(&t);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows[1] - rows[0] >= drop - 1e-6, "{rows:?} against {drop}");
}

/// math.pptx slide 16: a function's name is followed by a sixth of an em,
/// and the invisible function application between them adds no height.
#[test]
fn a_function_is_as_tall_as_its_name_and_argument() {
    let func = set(
        "<m:oMath><m:func><m:fName><m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>sin</m:t></m:r></m:fName>\
         <m:e><m:r><m:t>x</m:t></m:r></m:e></m:func></m:oMath>",
    );
    let plain = set(
        "<m:oMath><m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>sin</m:t></m:r><m:r><m:t>x</m:t></m:r></m:oMath>",
    );
    assert!(
        (func.ascent - plain.ascent).abs() < 1e-6,
        "{} against {}",
        func.ascent,
        plain.ascent
    );
    assert!((func.descent - plain.descent).abs() < 1e-6);
    let sixth = TypesetOptions::default().font_size_pt / 6.0;
    assert!(
        (func.width - plain.width - sixth).abs() < 0.01,
        "{} against {}",
        func.width,
        plain.width
    );
}
