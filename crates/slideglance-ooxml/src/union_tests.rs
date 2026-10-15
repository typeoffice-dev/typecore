use crate::Value;
use crate::value::XsdBoolean;

crate::token_enum!(Side, "t:ST_Side", { L => "l", Ctr => "ctr" });
crate::token_enum!(Vertical, "t:ST_Vertical", { T => "t", Ctr => "ctr" });
crate::union_value!(Param, "t:ST_Param", {
    token Side(Side),
    token Vertical(Vertical),
    value Integer(i64),
    value Boolean(XsdBoolean),
    value String(String),
});
crate::union_value!(Tokens, "t:ST_Tokens", { token Side(Side), token Vertical(Vertical) });
crate::token_list!(Sides, "t:ST_Sides", Side);

#[test]
fn a_union_reads_the_first_member_that_accepts_the_text() {
    assert_eq!(Param::parse("ctr"), Ok(Param::Side(Side::Ctr)));
    assert_eq!(Param::parse("t"), Ok(Param::Vertical(Vertical::T)));
    assert_eq!(Param::parse("12"), Ok(Param::Integer(12)));
    assert_eq!(Param::parse("1"), Ok(Param::Integer(1)));
    assert_eq!(Param::parse("x"), Ok(Param::String("x".into())));
    assert_eq!(Tokens::parse("x"), Ok(Tokens::Unknown("x".into())));
}

#[test]
fn a_union_writes_back_every_lexical_form_it_read() {
    for text in ["ctr", "t", "l", "12", "true", "false", "x"] {
        assert_eq!(Param::parse(text).map(|v| v.format()), Ok(text.to_string()));
    }
    assert_eq!(
        Tokens::parse("zz").map(|v| v.format()),
        Ok("zz".to_string())
    );
}

#[test]
fn a_union_names_the_token_enums_among_its_members() {
    let members: Vec<String> = Param::BINDING
        .members
        .iter()
        .map(|m| match m {
            crate::UnionMember::Token(t) => t.st.to_string(),
            crate::UnionMember::Value(v) => v.to_string(),
        })
        .collect();
    assert_eq!(
        members,
        ["t:ST_Side", "t:ST_Vertical", "i64", "XsdBoolean", "String"]
    );
    const { assert!(!Param::BINDING.list) };
    assert_eq!(Tokens::BINDING.members.len(), 2);
}

#[test]
fn a_twips_measure_reads_a_universal_measure_as_twentieths_of_a_point() {
    use crate::value::Twips;
    assert_eq!(Twips::parse("1in"), Ok(Twips(1440)));
    assert_eq!(Twips::parse("1pt"), Ok(Twips(20)));
    assert_eq!(Twips::parse("2.54cm"), Ok(Twips(1440)));
    assert_eq!(
        Twips::parse("720").map(|t| t.format()),
        Ok("720".to_string())
    );
}

#[test]
fn a_token_list_reads_and_writes_each_item() {
    let v = Sides::parse(" l  ctr ").unwrap();
    assert_eq!(v, Sides(vec![Side::L, Side::Ctr]));
    assert_eq!(v.format(), "l ctr");
    const { assert!(Sides::BINDING.list) };
}
