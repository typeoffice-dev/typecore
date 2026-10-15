//! Every equation deckmint ships, converted through `latex_to_omml`, plus
//! one test per construct asserting the OMML element it must produce.

use slideglance_math::{MathError, latex_to_omml, mathml_to_omml, wrap_a14};

/// Every distinct LaTeX equation in deckmint at commit
/// 12fb82b3a1ff35d92f4b82e3aa3f4643ef360160: `deckmint/examples/11_equations.rs`,
/// the two READMEs, and the doc comments of `deckmint/src/lib.rs`,
/// `deckmint/src/slide.rs` and `deckmint/src/objects/text.rs`.
const EQUATIONS: &[&str] = &[
    // examples/11_equations.rs, slide 1: standalone equations
    r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}",
    r"e^{i\pi} + 1 = 0",
    r"\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6}",
    // examples/11_equations.rs, slide 2: inline math inside text
    r"A = \pi r^2",
    r"r",
    r"E = mc^2",
    r"a = 5",
    r"b = 3",
    r"a^2 + b^2 = 34",
    // examples/11_equations.rs, slide 3: equation runs and a matrix
    r"\int_0^1 x^2 \, dx = \frac{1}{3}",
    r"A = \begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}",
    // README.md and deckmint-math/README.md
    r"\int_{0}^{\infty} e^{-x^2} \, dx = \frac{\sqrt{\pi}}{2}",
    // src/slide.rs doc comment
    r"a^2 = 25",
    // src/objects/text.rs doc comments and the deckmint-math unit test
    r"x^2 + 3x - 7",
    r"\frac{a}{b}",
];

#[test]
fn every_deckmint_equation_converts_and_is_byte_stable() {
    assert_eq!(EQUATIONS.len(), 15);
    for latex in EQUATIONS {
        let first = latex_to_omml(latex).unwrap_or_else(|e| panic!("{latex}: {e}"));
        assert!(
            first.contains("<m:oMathPara"),
            "{latex}: missing oMathPara in {first}"
        );
        assert!(first.starts_with("<m:oMathPara"), "{latex}: {first}");
        assert!(first.ends_with("</m:oMathPara>"), "{latex}: {first}");
        assert!(!first.contains("a14:m"), "{latex}: {first}");
        assert_eq!(
            first.matches("<m:oMath>").count() + first.matches("<m:oMath ").count(),
            1,
            "{latex}: one oMath element in {first}"
        );
        let second = latex_to_omml(latex).unwrap_or_else(|e| panic!("{latex}: {e}"));
        assert_eq!(first, second, "{latex}: output differs between two calls");
    }
}

#[test]
fn every_run_carries_cambria_math_without_losing_its_math_style() {
    const FONT: &str = "<a:rPr><a:latin typeface=\"Cambria Math\"";
    for latex in EQUATIONS {
        let omml = latex_to_omml(latex).unwrap();
        let runs = omml.matches("<m:r>").count();
        // The font block stands either directly inside the run or right
        // after the run's math properties, which is the order `CT_R` sets.
        let fonts = omml.matches(&format!("<m:r>{FONT}")).count()
            + omml.matches(&format!("</m:rPr>{FONT}")).count();
        assert_eq!(runs, fonts, "{latex}: every run needs the font: {omml}");
        // A run's math properties survive the font injection: none of them
        // is left orphaned, and none is overwritten by the font block.
        assert_eq!(
            omml.matches("<m:rPr>").count(),
            omml.matches("</m:rPr>").count(),
            "{latex}: unbalanced m:rPr: {omml}"
        );
    }

    // A run whose markup asked for a script or a style keeps its `m:rPr`
    // alongside the font block.
    let blackboard = mathml_to_omml(r#"<math><mi mathvariant="double-struck">R</mi></math>"#)
        .expect("double-struck converts");
    assert!(
        blackboard.contains(&format!(
            "<m:r><m:rPr><m:scr m:val=\"double-struck\"/><m:sty m:val=\"i\"/></m:rPr>{FONT}"
        )),
        "{blackboard}"
    );

    let prose = mathml_to_omml("<math><mtext>hi</mtext></math>").expect("mtext converts");
    assert!(
        prose.contains(&format!("<m:r><m:rPr><m:nor/></m:rPr>{FONT}")),
        "{prose}"
    );
}

fn convert(latex: &str) -> String {
    latex_to_omml(latex).unwrap_or_else(|e| panic!("{latex}: {e}"))
}

#[test]
fn fraction_is_m_f() {
    let omml = convert(r"\frac{a}{b}");
    assert!(omml.contains("<m:f>"), "{omml}");
    assert!(omml.contains("<m:num>"), "{omml}");
    assert!(omml.contains("<m:den>"), "{omml}");
}

#[test]
fn square_root_is_m_rad() {
    let omml = convert(r"\sqrt{b^2 - 4ac}");
    assert!(omml.contains("<m:rad>"), "{omml}");
    assert!(!omml.contains("<m:deg>"), "{omml}");
}

#[test]
fn nth_root_is_m_rad_with_degree() {
    let omml = convert(r"\sqrt[3]{x}");
    assert!(omml.contains("<m:rad><m:deg>"), "{omml}");
}

#[test]
fn sum_with_limits_is_m_nary() {
    let omml = convert(r"\sum_{n=1}^{\infty} \frac{1}{n^2}");
    assert!(omml.contains("<m:nary>"), "{omml}");
    assert!(omml.contains("<m:chr m:val=\"\u{2211}\"/>"), "{omml}");
    assert!(omml.contains("<m:sub>"), "{omml}");
    assert!(omml.contains("<m:sup>"), "{omml}");
}

#[test]
fn integral_with_bounds_is_m_nary() {
    let omml = convert(r"\int_0^1 x^2 \, dx");
    assert!(omml.contains("<m:nary>"), "{omml}");
    assert!(omml.contains("<m:chr m:val=\"\u{222B}\"/>"), "{omml}");
}

#[test]
fn matrix_is_m_m_inside_delimiters() {
    let omml = convert(r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}");
    assert!(omml.contains("<m:m>"), "{omml}");
    assert_eq!(omml.matches("<m:mr>").count(), 2, "{omml}");
    assert!(omml.contains("<m:d>"), "{omml}");
    assert!(omml.contains("<m:begChr m:val=\"(\"/>"), "{omml}");
    assert!(omml.contains("<m:endChr m:val=\")\"/>"), "{omml}");
}

#[test]
fn greek_letters_are_unicode_runs() {
    let omml = convert(r"\alpha \beta \Gamma \pi \infty");
    for ch in ['\u{03B1}', '\u{03B2}', '\u{0393}', '\u{03C0}', '\u{221E}'] {
        assert!(omml.contains(&format!("<m:t>{ch}</m:t>")), "{ch}: {omml}");
    }
}

#[test]
fn subscript_is_m_ssub() {
    let omml = convert(r"x_i");
    assert!(omml.contains("<m:sSub>"), "{omml}");
    assert!(omml.contains("<m:sub>"), "{omml}");
}

#[test]
fn superscript_is_m_ssup() {
    let omml = convert(r"x^2");
    assert!(omml.contains("<m:sSup>"), "{omml}");
    assert!(omml.contains("<m:sup>"), "{omml}");
}

#[test]
fn subscript_and_superscript_is_m_ssubsup() {
    let omml = convert(r"x_i^2");
    assert!(omml.contains("<m:sSubSup>"), "{omml}");
}

#[test]
fn accents_are_m_acc_with_combining_marks() {
    let cases = [
        (r"\hat{x}", '\u{0302}'),
        (r"\bar{y}", '\u{0305}'),
        (r"\vec{v}", '\u{20D7}'),
        (r"\dot{z}", '\u{0307}'),
        (r"\ddot{z}", '\u{0308}'),
        (r"\tilde{q}", '\u{0303}'),
        (r"\widehat{xy}", '\u{0302}'),
    ];
    for (latex, mark) in cases {
        let omml = convert(latex);
        assert!(omml.contains("<m:acc>"), "{latex}: {omml}");
        assert!(
            omml.contains(&format!("<m:chr m:val=\"{mark}\"/>")),
            "{latex}: {omml}"
        );
        assert!(!omml.contains("<m:limUpp>"), "{latex}: {omml}");
    }
}

#[test]
fn braces_are_m_group_chr() {
    let over = convert(r"\overbrace{a+b}");
    assert!(over.contains("<m:groupChr>"), "{over}");
    assert!(over.contains("<m:pos m:val=\"top\"/>"), "{over}");
    let under = convert(r"\underbrace{c+d}");
    assert!(under.contains("<m:groupChr>"), "{under}");
    assert!(under.contains("<m:pos m:val=\"bot\"/>"), "{under}");
}

#[test]
fn operators_are_plain_runs() {
    let omml = convert(r"a \leq b \neq c \times d \cdot e \pm f");
    for ch in ['\u{2264}', '\u{2260}', '\u{00D7}', '\u{22C5}', '\u{00B1}'] {
        assert!(omml.contains(&format!("<m:t>{ch}</m:t>")), "{ch}: {omml}");
    }
}

#[test]
fn sized_parentheses_become_delimiters() {
    // `\left( ... \right)` is a stretchy fence pair and merges into `m:d`;
    // bare parentheses are non-stretchy in MathML Core and stay runs.
    let omml = convert(r"\left( x + y \right)");
    assert!(omml.contains("<m:d>"), "{omml}");
    assert!(omml.contains("<m:begChr m:val=\"(\"/>"), "{omml}");
    let plain = convert(r"(x + y)");
    assert!(!plain.contains("<m:d>"), "{plain}");
    assert!(plain.contains("<m:t>(</m:t>"), "{plain}");
}

#[test]
fn structural_properties_carry_ctrl_pr() {
    let omml = convert(r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}");
    assert!(
        omml.contains("<m:dPr><m:begChr m:val=\"(\"/><m:endChr m:val=\")\"/><m:ctrlPr>"),
        "{omml}"
    );
    let nary = convert(r"\sum_{n=1}^{\infty} n");
    assert!(
        nary.contains("<m:limLoc m:val=\"subSup\"/><m:ctrlPr>"),
        "{nary}"
    );
}

#[test]
fn mathml_input_takes_the_same_path() {
    let omml = mathml_to_omml("<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>").unwrap();
    assert!(omml.starts_with("<m:oMathPara"), "{omml}");
    assert!(omml.contains("<m:f>"), "{omml}");
    assert_eq!(omml, convert(r"\frac{a}{b}"));
}

#[test]
fn latex_errors_are_reported_not_rendered() {
    let err = latex_to_omml(r"\frac{1}").unwrap_err();
    assert!(matches!(err, MathError::Latex(_)), "{err}");
    let err = latex_to_omml(r"\begin{pmatrix} 1 & 2").unwrap_err();
    assert!(matches!(err, MathError::Latex(_)), "{err}");
}

#[test]
fn wrap_a14_puts_the_paragraph_in_the_element_a_text_paragraph_holds() {
    let omml = latex_to_omml("x").unwrap();
    let wrapped = wrap_a14(&omml);
    assert_eq!(wrapped, format!("<a14:m>{omml}</a14:m>"));
    assert!(wrapped.starts_with("<a14:m><m:oMathPara"));
}
