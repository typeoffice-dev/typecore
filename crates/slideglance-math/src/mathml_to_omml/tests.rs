// Derived from deckmint (https://github.com/rebo/deckmint, commit
// 12fb82b3a1ff35d92f4b82e3aa3f4643ef360160), Copyright (c) 2026 deckmint
// contributors, MIT License. See LICENSE-deckmint.

use super::*;

#[test]
fn test_simple_identifier() {
    let omml = convert("<math><mi>x</mi></math>").unwrap();
    assert!(omml.contains("<m:oMath>"), "missing oMath wrapper");
    assert!(omml.contains("<m:t>x</m:t>"), "missing text");
}

#[test]
fn test_fraction() {
    let omml = convert("<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>").unwrap();
    assert!(omml.contains("<m:f>"), "missing f element");
    assert!(omml.contains("<m:num>"), "missing num");
    assert!(omml.contains("<m:den>"), "missing den");
}

#[test]
fn test_sqrt() {
    let omml = convert("<math><msqrt><mi>x</mi></msqrt></math>").unwrap();
    assert!(omml.contains("<m:rad>"), "missing rad element");
}

#[test]
fn test_subscript() {
    let omml = convert("<math><msub><mi>x</mi><mn>2</mn></msub></math>").unwrap();
    assert!(omml.contains("<m:sSub>"), "missing sSub");
    assert!(omml.contains("<m:sub>"), "missing sub");
}

#[test]
fn test_superscript() {
    let omml = convert("<math><msup><mi>x</mi><mn>2</mn></msup></math>").unwrap();
    assert!(omml.contains("<m:sSup>"), "missing sSup");
    assert!(omml.contains("<m:sup>"), "missing sup");
}

#[test]
fn test_subsup() {
    let omml = convert("<math><msubsup><mi>x</mi><mn>1</mn><mn>2</mn></msubsup></math>").unwrap();
    assert!(omml.contains("<m:sSubSup>"), "missing sSubSup");
}

#[test]
fn test_fenced() {
    let omml = convert("<math><mfenced><mi>x</mi></mfenced></math>").unwrap();
    assert!(omml.contains("<m:d>"), "missing d element");
    assert!(omml.contains("<m:begChr"), "missing begChr");
    assert!(omml.contains("<m:endChr"), "missing endChr");
}

#[test]
fn test_invisible_chars_stripped() {
    let omml = convert("<math><mo>\u{2062}</mo></math>").unwrap();
    assert!(omml.contains("<m:t></m:t>"), "invisible char not stripped");
}

#[test]
fn test_entity_pi() {
    let omml = convert("<math><mi>&pi;</mi></math>").unwrap();
    assert!(omml.contains("\u{03C0}"), "pi entity not resolved");
}

#[test]
fn test_numeric_character_references() {
    let omml = convert("<math><mi>&#x3C0;</mi><mi>&#960;</mi></math>").unwrap();
    assert_eq!(omml.matches("<m:t>\u{03C0}</m:t>").count(), 2);
}

#[test]
fn test_unknown_entity_is_unsupported() {
    let err = convert("<math><mi>&nosuch;</mi></math>").unwrap_err();
    assert!(matches!(err, MathError::Unsupported(_)), "{err}");
}

#[test]
fn test_mrow_passthrough() {
    let omml = convert("<math><mrow><mn>1</mn><mo>+</mo><mn>2</mn></mrow></math>").unwrap();
    assert!(omml.contains("<m:oMath>"));
}

#[test]
fn test_matrix() {
    let omml = convert(
        "<math><mtable><mtr><mtd><mn>1</mn></mtd><mtd><mn>2</mn></mtd></mtr></mtable></math>",
    )
    .unwrap();
    assert!(omml.contains("<m:m>"), "missing m element");
    assert!(omml.contains("<m:mr>"), "missing mr element");
}

#[test]
fn test_root() {
    let omml = convert("<math><mroot><mi>x</mi><mn>3</mn></mroot></math>").unwrap();
    assert!(omml.contains("<m:rad>"), "missing rad");
    assert!(omml.contains("<m:deg>"), "missing deg");
}

#[test]
fn test_phantom() {
    let omml = convert("<math><mphantom><mi>x</mi></mphantom></math>").unwrap();
    assert!(omml.contains("<m:phant>"), "missing phant");
    assert!(omml.contains("<m:show m:val=\"0\"/>"), "missing show=0");
}

#[test]
fn test_xml_escaping() {
    let omml = convert("<math><mo>&lt;</mo></math>").unwrap();
    assert!(omml.contains("&lt;"), "< not escaped");
}

#[test]
fn test_under() {
    let omml = convert("<math><munder><mi>x</mi><mo>_</mo></munder></math>").unwrap();
    assert!(omml.contains("<m:limLow>"), "missing limLow");
}

#[test]
fn test_over() {
    let omml = convert("<math><mover><mi>x</mi><mn>2</mn></mover></math>").unwrap();
    assert!(omml.contains("<m:limUpp>"), "missing limUpp");
}

#[test]
fn test_over_accent_becomes_acc() {
    // A LaTeX front end writes `\hat{x}` as a non-stretchy `<mi>^</mi>`
    // overscript; OMML carries it as an accent with the combining mark.
    let omml = convert("<math><mover><mi>x</mi><mi>^</mi></mover></math>").unwrap();
    assert!(omml.contains("<m:acc>"), "missing acc: {omml}");
    assert!(omml.contains("<m:chr m:val=\"\u{0302}\"/>"), "{omml}");
    assert!(!omml.contains("<m:limUpp>"));
}

#[test]
fn test_over_flagged_accent_becomes_acc() {
    let omml =
        convert("<math><mover accent=\"true\"><mi>x</mi><mo>\u{0307}</mo></mover></math>").unwrap();
    assert!(omml.contains("<m:acc>"), "{omml}");
    assert!(omml.contains("<m:chr m:val=\"\u{0307}\"/>"), "{omml}");
}

#[test]
fn test_over_wide_accent_becomes_acc() {
    // `\widehat{xy}`: the accent stretches over the base, but it is
    // still an accent, and PowerPoint stretches `<m:acc>` itself.
    let omml = convert(
        "<math><mover><mrow><mi>x</mi><mi>y</mi></mrow><mo stretchy=\"true\">^</mo></mover></math>",
    )
    .unwrap();
    assert!(omml.contains("<m:acc>"), "{omml}");
    assert!(omml.contains("<m:chr m:val=\"\u{0302}\"/>"), "{omml}");
}

#[test]
fn test_over_brace_becomes_group_chr() {
    // `\overbrace{a+b}`: a stretchy dictionary accent that is not a
    // combining mark is a group character.
    let omml = convert(
        "<math><mover><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow><mo stretchy=\"true\">\u{23DE}</mo></mover></math>",
    )
    .unwrap();
    assert!(omml.contains("<m:groupChr>"), "{omml}");
    assert!(
        omml.contains("<m:pos m:val=\"top\"/></m:groupChrPr>"),
        "{omml}"
    );
}

#[test]
fn test_under_brace_becomes_group_chr() {
    let omml = convert(
        "<math><munder><mrow><mi>c</mi><mo>+</mo><mi>d</mi></mrow><mo stretchy=\"true\">\u{23DF}</mo></munder></math>",
    )
    .unwrap();
    assert!(omml.contains("<m:groupChr>"), "{omml}");
    assert!(omml.contains("<m:pos m:val=\"bot\"/>"), "{omml}");
}

#[test]
fn test_single_omath_root() {
    let omml = convert("<math><mi>x</mi></math>").unwrap();
    assert_eq!(omml.matches("<m:oMath>").count(), 1, "{omml}");
    assert!(omml.starts_with("<m:oMath><m:r>"), "{omml}");
}

#[test]
fn test_underover() {
    let omml =
        convert("<math><munderover><mi>x</mi><mn>0</mn><mn>1</mn></munderover></math>").unwrap();
    assert!(omml.contains("<m:limLow>"), "missing limLow");
    assert!(omml.contains("<m:limUpp>"), "missing limUpp");
}

#[test]
fn test_nary_promotion() {
    let omml = convert(
        "<math><mrow><munderover><mo>\u{2211}</mo><mn>0</mn><mn>1</mn></munderover><mi>k</mi></mrow></math>",
    )
    .unwrap();
    assert!(omml.contains("<m:nary>"), "{omml}");
    assert!(omml.contains("<m:chr m:val=\"\u{2211}\"/>"), "{omml}");
    assert!(omml.contains("<m:limLoc m:val=\"undOvr\"/>"), "{omml}");
}

#[test]
fn test_fence_pair_merges_into_delimiter() {
    let omml =
        convert("<math><mrow><mo>(</mo><mi>x</mi><mo>+</mo><mi>y</mi><mo>)</mo></mrow></math>")
            .unwrap();
    assert!(omml.contains("<m:d>"), "{omml}");
    assert!(omml.contains("<m:begChr m:val=\"(\"/>"), "{omml}");
    assert!(omml.contains("<m:endChr m:val=\")\"/>"), "{omml}");
}

#[test]
fn test_mstyle_passthrough() {
    let omml = convert("<math><mstyle><mi>x</mi></mstyle></math>").unwrap();
    assert!(omml.contains("<m:t>x</m:t>"));
}

#[test]
fn test_semantics_passthrough() {
    let omml = convert(
        "<math><semantics><mi>x</mi><annotation encoding=\"TeX\">x</annotation></semantics></math>",
    )
    .unwrap();
    assert!(omml.contains("<m:t>x</m:t>"));
    assert!(!omml.contains("TeX"));
}

#[test]
fn test_ms_quotes() {
    let omml = convert("<math><ms>hello</ms></math>").unwrap();
    assert!(omml.contains("&quot;hello&quot;"), "ms quotes not rendered");
}

#[test]
fn test_enclose() {
    let omml = convert("<math><menclose><mi>x</mi></menclose></math>").unwrap();
    assert!(omml.contains("<m:borderBox>"), "missing borderBox");
}

#[test]
fn test_nobar_frac() {
    let omml =
        convert("<math><mfrac linethickness=\"0px\"><mn>1</mn><mn>2</mn></mfrac></math>").unwrap();
    assert!(omml.contains("noBar"), "missing noBar for zero thickness");
}

#[test]
fn test_namespaced_input() {
    let omml =
        convert("<m:math xmlns:m=\"http://www.w3.org/1998/Math/MathML\"><m:mi>x</m:mi></m:math>")
            .unwrap();
    assert!(omml.contains("<m:t>x</m:t>"), "{omml}");
}

#[test]
fn test_malformed_xml_is_an_xml_error() {
    let err = convert("<math><mi>x</mfrac></math>").unwrap_err();
    assert!(matches!(err, MathError::Xml(_)), "{err}");
}

#[test]
fn test_wrong_child_count_is_a_structure_error() {
    let err = convert("<math><mfrac><mn>1</mn></mfrac></math>").unwrap_err();
    assert!(matches!(err, MathError::MathMl(_)), "{err}");
}
