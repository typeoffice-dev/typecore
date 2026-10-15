use super::*;

#[test]
fn splits_a_run_into_token_elements() {
    let tokens = split_tokens("x+1");
    assert_eq!(
        tokens,
        vec![
            (TokenKind::Identifier, "x".to_string()),
            (TokenKind::Operator, "+".to_string()),
            (TokenKind::Number, "1".to_string()),
        ]
    );
}

#[test]
fn keeps_a_decimal_number_in_one_token() {
    let tokens = split_tokens("3.14");
    assert_eq!(tokens, vec![(TokenKind::Number, "3.14".to_string())]);
}

#[test]
fn a_trailing_full_stop_is_not_part_of_the_number() {
    let tokens = split_tokens("3.");
    assert_eq!(
        tokens,
        vec![
            (TokenKind::Number, "3".to_string()),
            (TokenKind::Operator, ".".to_string()),
        ]
    );
}

#[test]
fn structures_are_found_by_local_name() {
    assert_eq!(structure_of("sSubSup"), Some(Structure::SubSuperscript));
    assert_eq!(structure_of("oMath"), None);
    assert!(is_qualifier("mcJc"));
    assert!(!is_qualifier("nary"));
}

#[test]
fn math_variant_joins_the_alphabet_with_the_style() {
    assert_eq!(
        math_variant(Some("script"), Some("b")).as_deref(),
        Some("bold-script")
    );
    assert_eq!(math_variant(None, Some("i")).as_deref(), Some("italic"));
    assert_eq!(math_variant(None, None), None);
    assert_eq!(math_variant(None, Some("p")).as_deref(), Some("normal"));
}

#[test]
fn an_element_serialises_its_attributes_in_order() {
    let node = MathElement::new("mo")
        .attr("form", "prefix")
        .attr("stretchy", "true")
        .text("<")
        .node();
    assert_eq!(
        serialise(&node),
        "<mo form=\"prefix\" stretchy=\"true\">&lt;</mo>"
    );
}

#[test]
fn an_element_without_children_closes_itself() {
    let node = MathElement::new("mspace")
        .attr("linebreak", "newline")
        .node();
    assert_eq!(serialise(&node), "<mspace linebreak=\"newline\"/>");
}
