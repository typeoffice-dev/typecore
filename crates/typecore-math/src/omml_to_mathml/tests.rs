use super::test_support::{ROUND_TRIP, mathml, matrix};
use super::*;

#[test]
fn an_empty_cell_keeps_its_placeholder_room_unless_hidden() {
    let with = |pr: &str| {
        mathml(&format!(
            "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><m:m><m:mPr>{pr}</m:mPr>\
             <m:mr><m:e><m:r><m:t>1</m:t></m:r></m:e><m:e/></m:mr></m:m></m:oMath>"
        ))
    };
    assert_eq!(
        with("")
            .matches("<mphantom><mi>\u{2B1A}</mi></mphantom>")
            .count(),
        1
    );
    assert!(!with("<m:plcHide m:val=\"1\"/>").contains("mphantom"));
}

#[test]
fn a_matrix_that_hides_its_placeholders_says_so_and_no_other_does() {
    let hidden = matrix("<m:plcHide m:val=\"1\"/>");
    assert!(hidden.contains("omml-hide-placeholders"), "{hidden}");
    assert!(hidden.contains(crate::typeset::MATRIX_CLASS), "{hidden}");
    for pr in ["", "<m:plcHide m:val=\"0\"/>"] {
        let shown = matrix(pr);
        assert!(!shown.contains("omml-hide-placeholders"), "{pr}: {shown}");
        assert!(
            shown.contains(crate::typeset::MATRIX_CLASS),
            "{pr}: {shown}"
        );
    }
}

#[test]
fn a_run_becomes_token_elements() {
    let out = mathml(
        "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><m:r><m:t>x</m:t></m:r></m:oMath>",
    );
    assert!(
        out.starts_with("<math xmlns=\"http://www.w3.org/1998/Math/MathML\""),
        "{out}"
    );
    assert!(out.contains("<mi>x</mi>"), "{out}");
}

#[test]
fn an_undeclared_prefix_still_parses() {
    // PowerPoint puts `<a:rPr>` in every math run and declares only the
    // math namespace on the paragraph.
    let out = mathml(
        "<m:oMathPara xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><m:oMath><m:r><a:rPr/><m:t>y</m:t></m:r></m:oMath></m:oMathPara>",
    );
    assert!(out.contains("<mi>y</mi>"), "{out}");
    assert!(!out.contains("rPr"), "{out}");
}

#[test]
fn an_unprefixed_fragment_converts() {
    let out = mathml("<oMath><r><t>z</t></r></oMath>");
    assert!(out.contains("<mi>z</mi>"), "{out}");
}

#[test]
fn a_paragraph_is_display_maths() {
    let out = mathml(
        "<oMathPara><oMathParaPr><jc val=\"left\"/></oMathParaPr><oMath><r><t>x</t></r></oMath></oMathPara>",
    );
    assert!(out.contains("display=\"block\""), "{out}");
    assert!(out.contains("text-align:left"), "{out}");
}

#[test]
fn a_fraction_becomes_mfrac() {
    let out = mathml("<oMath><f><num><r><t>1</t></r></num><den><r><t>2</t></r></den></f></oMath>");
    assert!(out.contains("<mfrac><mn>1</mn><mn>2</mn></mfrac>"), "{out}");
}

#[test]
fn a_linear_fraction_becomes_a_solidus() {
    let out = mathml(
        "<oMath><f><fPr><type val=\"lin\"/></fPr><num><r><t>1</t></r></num><den><r><t>2</t></r></den></f></oMath>",
    );
    assert!(
        out.contains("<mo lspace=\"0\" rspace=\"0\">\u{2044}</mo>"),
        "{out}"
    );
    assert!(!out.contains("<mfrac"), "{out}");
}

#[test]
fn a_delimiter_becomes_fence_operators() {
    let out = mathml(
        "<oMath><d><dPr><begChr val=\"[\"/><endChr val=\"]\"/></dPr><e><r><t>x</t></r></e></d></oMath>",
    );
    assert!(out.contains("fence=\"true\""), "{out}");
    assert!(out.contains(">[</mo>"), "{out}");
    assert!(out.contains(">]</mo>"), "{out}");
}

#[test]
fn a_matrix_column_spec_becomes_columnalign() {
    let out = mathml(concat!(
        "<oMath><m><mPr><mcs>",
        "<mc><mcPr><count val=\"2\"/><mcJc val=\"left\"/></mcPr></mc>",
        "<mc><mcPr><count val=\"1\"/><mcJc val=\"right\"/></mcPr></mc>",
        "</mcs></mPr>",
        "<mr><e><r><t>1</t></r></e><e><r><t>2</t></r></e><e><r><t>3</t></r></e></mr>",
        "</m></oMath>",
    ));
    assert!(out.contains("columnalign=\"left left right\""), "{out}");
    assert_eq!(out.matches("<mtd>").count(), 3, "{out}");
}

#[test]
fn a_matrix_of_more_cells_than_any_is_refused() {
    let refused = |inner: &str| {
        let omml = format!(
            "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">\
             <m:m>{inner}</m:m></m:oMath>"
        );
        matches!(convert(&omml), Err(MathError::Unsupported(_)))
    };
    // One wide row, and many rows of one cell that it makes as wide.
    let rows = |wide: usize, rows: usize| {
        let short = "<m:mr><m:e/></m:mr>".repeat(rows);
        format!("<m:mr>{}</m:mr>{short}", "<m:e/>".repeat(wide))
    };
    assert!(!refused(&rows(64, 63)));
    assert!(refused(&rows(2_000, 2_000)));
    let columns = |groups: usize| {
        let group = "<m:mc><m:mcPr><m:count m:val=\"255\"/></m:mcPr></m:mc>".repeat(groups);
        format!("<m:mPr><m:mcs>{group}</m:mcs></m:mPr><m:mr><m:e/></m:mr>")
    };
    assert!(!refused(&columns(64)));
    assert!(refused(&columns(2_000)));
}

#[test]
fn a_short_matrix_row_is_padded_to_the_column_count() {
    let out = mathml(concat!(
        "<oMath><m><mPr><mcs>",
        "<mc><mcPr><count val=\"3\"/><mcJc val=\"center\"/></mcPr></mc>",
        "</mcs></mPr>",
        "<mr><e><r><t>1</t></r></e></mr>",
        "</m></oMath>",
    ));
    assert!(
        out.contains("columnalign=\"center center center\""),
        "{out}"
    );
    assert_eq!(out.matches("<mtd/>").count(), 2, "{out}");
}

#[test]
fn a_group_character_reads_its_vertical_justification() {
    let over = mathml(
        "<oMath><groupChr><groupChrPr><chr val=\"\u{23DE}\"/><pos val=\"top\"/></groupChrPr><e><r><t>x</t></r></e></groupChr></oMath>",
    );
    assert!(over.contains("<mover>"), "{over}");
    let flipped = mathml(
        "<oMath><groupChr><groupChrPr><chr val=\"\u{23DE}\"/><pos val=\"top\"/><vertJc val=\"top\"/></groupChrPr><e><r><t>x</t></r></e></groupChr></oMath>",
    );
    assert!(flipped.contains("<munder>"), "{flipped}");
}

#[test]
fn document_defaults_land_on_the_math_element() {
    let out = mathml(concat!(
        "<omml><mathPr><mathFont val=\"Cambria Math\"/><dispDef/>",
        "<lMargin val=\"240\"/><defJc val=\"centerGroup\"/><intraSp val=\"120\"/>",
        "<wrapIndent val=\"360\"/></mathPr>",
        "<oMath><r><t>x</t></r></oMath></omml>",
    ));
    assert!(out.contains("font-family:Cambria Math"), "{out}");
    assert!(out.contains("margin-left:12pt"), "{out}");
    assert!(out.contains("line-height:6pt"), "{out}");
    assert!(out.contains("padding-left:18pt;text-indent:-18pt"), "{out}");
    assert!(out.contains("text-align:center"), "{out}");
}

#[test]
fn an_integral_takes_its_limit_location_from_the_defaults() {
    let out = mathml(concat!(
        "<omml><mathPr><intLim val=\"undOvr\"/></mathPr>",
        "<oMath><nary><naryPr><chr val=\"\u{222B}\"/></naryPr>",
        "<sub><r><t>0</t></r></sub><sup><r><t>1</t></r></sup><e><r><t>x</t></r></e>",
        "</nary></oMath></omml>",
    ));
    assert!(out.contains("<munderover>"), "{out}");
    assert!(out.contains("movablelimits=\"true\""), "{out}");
}

/// A sum stating no `m:limLoc` in an equation stating no `m:naryLim`
/// sets its limits above and below in display style; an integral sets
/// them beside it.
#[test]
fn a_sum_stating_no_limit_location_sets_its_limits_above_and_below() {
    let nary = |chr: char| {
        mathml(&format!(
            "<oMath><nary><naryPr><chr val=\"{chr}\"/></naryPr><sub><r><t>i</t></r></sub><sup><r><t>n</t></r></sup><e><r><t>x</t></r></e></nary></oMath>"
        ))
    };
    let sum = nary('\u{2211}');
    assert!(sum.contains("<munderover>"), "{sum}");
    let integral = nary('\u{222B}');
    assert!(!integral.contains("<munderover>"), "{integral}");
    assert!(integral.contains("<msubsup"), "{integral}");
}

/// PowerPoint 16.113 for Mac set a sum's lower limit `i=1` with no
/// space around the `=`, and the operand's operators keep theirs.
#[test]
fn a_limit_sets_its_operators_with_no_space() {
    let out = mathml(concat!(
        "<oMath><nary><naryPr><chr val=\"\u{2211}\"/><limLoc val=\"undOvr\"/></naryPr>",
        "<sub><r><t>i=1</t></r></sub><sup><r><t>n</t></r></sup>",
        "<e><r><t>a+b</t></r></e></nary></oMath>",
    ));
    assert!(
        out.contains("stretchy=\"false\" lspace=\"0\" rspace=\"0\">=</mo>"),
        "{out}"
    );
    assert!(out.contains("stretchy=\"false\">+</mo>"), "{out}");
}

/// PowerPoint 16.113 for Mac set both halves of a fraction in a bare
/// `m:oMath` at the text's size: an equation that states no `dispDef`
/// takes the display defaults.
#[test]
fn an_equation_that_states_no_display_default_is_display_math() {
    let out = mathml("<oMath><f><num><r><t>a</t></r></num><den><r><t>2</t></r></den></f></oMath>");
    assert!(out.contains("display=\"block\""), "{out}");
    let inline = mathml(concat!(
        "<omml><mathPr><dispDef val=\"0\"/></mathPr>",
        "<oMath><r><t>a</t></r></oMath></omml>",
    ));
    assert!(inline.contains("display=\"inline\""), "{inline}");
}

#[test]
fn a_phantom_zeroes_the_measurements_it_is_told_to() {
    let out = mathml(
        "<oMath><phant><phantPr><show val=\"0\"/><zeroWid/><zeroDesc/></phantPr><e><r><t>x</t></r></e></phant></oMath>",
    );
    assert!(out.contains("<mpadded width=\"0\" depth=\"0\">"), "{out}");
    assert!(out.contains("<mphantom>"), "{out}");
}

#[test]
fn a_border_box_names_the_edges_it_keeps() {
    let plain = mathml("<oMath><borderBox><e><r><t>x</t></r></e></borderBox></oMath>");
    assert!(plain.contains("notation=\"box\""), "{plain}");
    let struck = mathml(
        "<oMath><borderBox><borderBoxPr><hideTop/><strikeH/></borderBoxPr><e><r><t>x</t></r></e></borderBox></oMath>",
    );
    assert!(
        struck.contains("notation=\"bottom left right horizontalstrike\""),
        "{struck}"
    );
}

#[test]
fn a_run_break_becomes_a_new_line() {
    let out = mathml("<oMath><r><rPr><brk alnAt=\"2\"/><aln/></rPr><t>x</t></r></oMath>");
    assert!(
        out.contains("<mspace linebreak=\"newline\" data-alnat=\"2\"/>"),
        "{out}"
    );
    assert_eq!(out.matches("<malignmark/>").count(), 1, "{out}");
    let plain = mathml("<oMath><r><rPr><brk/></rPr><t>x</t></r></oMath>");
    assert!(plain.contains("<mspace linebreak=\"newline\"/>"), "{plain}");
}

#[test]
fn a_run_break_inside_a_box_is_not_a_line_break() {
    let out =
        mathml("<oMath><box><e><r><rPr><brk/></rPr><t>+</t></r><r><t>a</t></r></e></box></oMath>");
    assert!(!out.contains("linebreak"), "{out}");
}

/// A break whose alignment point lies outside the schema's 1 to 255 breaks the line with no
/// alignment, as PowerPoint 16.114 draws it (`testing/powerpoint-probes/text-gaps`,
/// `math-limits`, slides 7 and 8).
#[test]
fn a_break_alignment_point_outside_the_schema_breaks_with_no_alignment() {
    for point in ["0", "300", "x"] {
        let out = mathml(&format!(
            "<oMath><r><rPr><brk alnAt=\"{point}\"/></rPr><t>x</t></r></oMath>"
        ));
        assert!(
            out.contains("<mspace linebreak=\"newline\"/>"),
            "{point}: {out}"
        );
    }
}

/// An n-ary whose operator is empty draws the default integral, its limits beside it
/// (`testing/powerpoint-probes/text-gaps`, `math-limits`, slide 13).
#[test]
fn an_empty_nary_operator_is_the_integral() {
    let out = mathml(concat!(
        "<oMath><nary><naryPr><chr val=\"\"/></naryPr><sub><r><t>i</t></r></sub>",
        "<sup><r><t>n</t></r></sup><e><r><t>x</t></r></e></nary></oMath>"
    ));
    assert!(out.contains("\u{222B}"), "{out}");
    assert!(out.contains("<msubsup"), "{out}");
}

#[test]
fn a_misplaced_qualifier_is_a_structure_error() {
    let err = convert("<oMath><mcJc val=\"left\"/></oMath>").unwrap_err();
    assert!(matches!(err, MathError::MathMl(_)), "{err}");
}

#[test]
fn an_unknown_math_element_is_unsupported() {
    let err = convert("<oMath><nosuch/></oMath>").unwrap_err();
    assert!(matches!(err, MathError::Unsupported(_)), "{err}");
}

#[test]
fn malformed_xml_is_an_xml_error() {
    let err = convert("<oMath><r><t>x</r></oMath>").unwrap_err();
    assert!(matches!(err, MathError::Xml(_)), "{err}");
}

#[test]
fn a_missing_argument_is_a_structure_error() {
    let err = convert("<oMath><f><num><r><t>1</t></r></num></f></oMath>").unwrap_err();
    assert!(matches!(err, MathError::MathMl(_)), "{err}");
}

#[test]
fn the_same_input_converts_to_the_same_bytes() {
    let input = "<oMath><sSubSup><e><r><t>x</t></r></e><sub><r><t>1</t></r></sub><sup><r><t>2</t></r></sup></sSubSup></oMath>";
    assert_eq!(convert(input).unwrap(), convert(input).unwrap());
}

#[test]
fn staggered_scripts_nest_instead_of_aligning() {
    let out = mathml(concat!(
        "<oMath><sSubSup><sSubSupPr><alnScr val=\"0\"/></sSubSupPr>",
        "<e><r><t>x</t></r></e><sub><r><t>1</t></r></sub><sup><r><t>2</t></r></sup>",
        "</sSubSup></oMath>",
    ));
    assert!(out.contains("<msup><msub>"), "{out}");
}

#[test]
fn a_literal_run_stays_one_piece_of_text() {
    let out = mathml("<oMath><r><rPr><lit/></rPr><t>x+1</t></r></oMath>");
    assert!(out.contains("<mtext>x+1</mtext>"), "{out}");
}

/// PowerPoint 16.113 for Mac set `xa`, `sin` and `max`, each one plain
/// run, as italic letters.
#[test]
fn a_plain_run_sets_each_letter_as_its_own_identifier() {
    for word in ["xa", "sin", "max"] {
        let out = mathml(&format!("<oMath><r><t>{word}</t></r></oMath>"));
        let letters = word.chars().fold(String::new(), |mut s, c| {
            s.push_str("<mi>");
            s.push(c);
            s.push_str("</mi>");
            s
        });
        assert!(out.contains(&letters), "{word}: {out}");
    }
    let out = mathml("<oMath><r><t>2xa</t></r></oMath>");
    assert!(out.contains("<mn>2</mn><mi>x</mi><mi>a</mi>"), "{out}");
}

/// A run that states its style, a run of ordinary text and a function
/// name stay one upright identifier.
#[test]
fn a_styled_run_or_a_function_name_stays_one_identifier() {
    let styled = mathml("<oMath><r><rPr><sty val=\"p\"/></rPr><t>xa</t></r></oMath>");
    assert!(styled.contains(">xa</mi>"), "{styled}");
    let normal = mathml("<oMath><r><rPr><nor/></rPr><t>xa</t></r></oMath>");
    assert!(normal.contains(">xa<"), "{normal}");
    let function = mathml(
        "<oMath><func><fName><r><t>sin</t></r></fName><e><r><t>x</t></r></e></func></oMath>",
    );
    assert!(function.contains("<mi>sin</mi>"), "{function}");
}

/// In text style the limits of a sum stand beside it, as PowerPoint
/// set a sum beside text.
#[test]
fn a_text_style_sum_takes_its_limits_beside_it() {
    let sum = "<oMath><nary><naryPr><chr val=\"\u{2211}\"/><limLoc val=\"undOvr\"/></naryPr><sub><r><t>i</t></r></sub><sup><r><t>n</t></r></sup><e><r><t>x</t></r></e></nary></oMath>";
    let display = mathml(sum);
    assert!(display.contains("<munderover"), "{display}");
    let text = convert(&crate::inline_omml(
        "<m:oMath><m:nary><m:naryPr><m:chr m:val=\"\u{2211}\"/><m:limLoc m:val=\"undOvr\"/></m:naryPr><m:sub><m:r><m:t>i</m:t></m:r></m:sub><m:sup><m:r><m:t>n</m:t></m:r></m:sup><m:e><m:r><m:t>x</m:t></m:r></m:e></m:nary></m:oMath>",
    ))
    .expect("converts");
    assert!(text.contains("display=\"inline\""), "{text}");
    assert!(text.contains("<msubsup"), "{text}");
}

#[test]
fn a_run_style_becomes_a_mathvariant() {
    let out =
        mathml("<oMath><r><rPr><scr val=\"fraktur\"/><sty val=\"b\"/></rPr><t>H</t></r></oMath>");
    assert!(out.contains("mathvariant=\"bold-fraktur\""), "{out}");
}

#[test]
fn an_argument_size_becomes_a_script_level() {
    let out = mathml(
        "<oMath><f><num><argPr><argSz val=\"-1\"/></argPr><r><t>1</t></r></num><den><r><t>2</t></r></den></f></oMath>",
    );
    assert!(out.contains("<mstyle scriptlevel=\"+1\">"), "{out}");
}

#[test]
fn several_equations_in_a_paragraph_become_table_rows() {
    let out = mathml(concat!(
        "<omml><mathPr><interSp val=\"240\"/></mathPr>",
        "<oMathPara><oMath><r><t>x</t></r></oMath><oMath><r><t>y</t></r></oMath></oMathPara></omml>",
    ));
    assert!(out.contains("rowspacing=\"12pt\""), "{out}");
    assert_eq!(out.matches("<mtr>").count(), 2, "{out}");
}

#[test]
fn a_box_carries_the_hints_mathml_has_no_attribute_for() {
    let out = mathml(
        "<oMath><box><boxPr><opEmu/><noBreak/><diff/></boxPr><e><r><t>x</t></r></e></box></oMath>",
    );
    assert!(
        out.contains("class=\"omml-operator-emulator omml-no-break omml-differential\""),
        "{out}"
    );
    // A box that emulates no operator is spliced into its row.
    let spliced = mathml(
        "<oMath><r><t>a</t></r><box><boxPr><noBreak/></boxPr><e><r><t>+</t></r><r><t>b</t></r></e></box></oMath>",
    );
    assert!(!spliced.contains("<mrow"), "{spliced}");
}

#[test]
fn several_equations_align_as_a_group_unless_centred_or_right() {
    let two = |pr: &str| {
        mathml(&format!(
            "<oMathPara>{pr}<oMath><r><t>x</t></r></oMath><oMath><r><t>y</t></r></oMath></oMathPara>"
        ))
    };
    assert!(two("").contains("columnalign=\"left\""), "{}", two(""));
    assert!(
        two("<oMathParaPr><jc val=\"centerGroup\"/></oMathParaPr>")
            .contains("columnalign=\"left\"")
    );
    assert!(
        two("<oMathParaPr><jc val=\"center\"/></oMathParaPr>").contains("columnalign=\"center\"")
    );
    assert!(
        two("<oMathParaPr><jc val=\"right\"/></oMathParaPr>").contains("columnalign=\"right\"")
    );
}

#[test]
fn an_equation_array_becomes_a_one_column_table() {
    let out = mathml(concat!(
        "<oMath><eqArr><eqArrPr><baseJc val=\"center\"/><maxDist/><rSpRule val=\"3\"/><rSp val=\"120\"/></eqArrPr>",
        "<e><r><t>x</t></r></e><e><r><t>y</t></r></e></eqArr></oMath>",
    ));
    assert!(out.contains("align=\"center\""), "{out}");
    assert!(out.contains("data-stack=\"lines\""), "{out}");
    // PowerPoint draws the spacing rules and `m:maxDist` no differently
    // from their absence.
    assert!(!out.contains("rowspacing"), "{out}");
    assert!(!out.contains("width="), "{out}");
    assert_eq!(out.matches("<mtr>").count(), 2, "{out}");
}

#[test]
fn a_radical_with_a_degree_becomes_mroot() {
    let out = mathml("<oMath><rad><deg><r><t>3</t></r></deg><e><r><t>x</t></r></e></rad></oMath>");
    assert!(out.contains("<mroot><mi>x</mi><mn>3</mn></mroot>"), "{out}");
    let hidden = mathml(
        "<oMath><rad><radPr><degHide/></radPr><deg><r><t>3</t></r></deg><e><r><t>x</t></r></e></rad></oMath>",
    );
    assert!(hidden.contains("<msqrt>"), "{hidden}");
}

#[test]
fn omml_survives_the_round_trip_through_mathml() {
    assert_eq!(ROUND_TRIP.len(), 49);
    for latex in ROUND_TRIP {
        let first = crate::latex_to_omml(latex).unwrap_or_else(|err| panic!("{latex}: {err}"));
        let mathml = convert(&first).unwrap_or_else(|err| panic!("{latex}: {err}"));
        let second = crate::mathml_to_omml(&mathml).unwrap_or_else(|err| panic!("{latex}: {err}"));
        assert_eq!(first, second, "{latex} through {mathml}");
    }
}

#[test]
fn the_round_trip_is_byte_stable_over_repeated_calls() {
    for latex in ROUND_TRIP {
        let omml = crate::latex_to_omml(latex).unwrap();
        assert_eq!(convert(&omml).unwrap(), convert(&omml).unwrap(), "{latex}");
    }
}

#[test]
fn prescripts_become_mmultiscripts() {
    let out = mathml(
        "<oMath><sPre><sub><r><t>1</t></r></sub><sup><r><t>2</t></r></sup><e><r><t>x</t></r></e></sPre></oMath>",
    );
    assert!(
        out.contains("<mmultiscripts><mi>x</mi><mprescripts/>"),
        "{out}"
    );
}
