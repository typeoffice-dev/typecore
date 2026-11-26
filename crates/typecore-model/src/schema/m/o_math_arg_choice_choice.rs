//! Schema types `OMathArgChoiceChoice` to `UnSignedInteger`.

use super::*;

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum OMathArgChoiceChoice {
    #[ooxml(child = "m:acc")]
    Acc(Box<Acc>),
    #[ooxml(child = "m:bar")]
    Bar(Box<Bar>),
    #[ooxml(child = "m:box")]
    Box(Box<BoxElement>),
    #[ooxml(child = "m:borderBox")]
    BorderBox(Box<BorderBox>),
    #[ooxml(child = "m:d")]
    D(Box<D>),
    #[ooxml(child = "m:eqArr")]
    EqArr(Box<EqArr>),
    #[ooxml(child = "m:f")]
    F(Box<F>),
    #[ooxml(child = "m:func")]
    Func(Box<Func>),
    #[ooxml(child = "m:groupChr")]
    GroupChr(Box<GroupChr>),
    #[ooxml(child = "m:limLow")]
    LimLow(Box<LimLow>),
    #[ooxml(child = "m:limUpp")]
    LimUpp(Box<LimUpp>),
    #[ooxml(child = "m:m")]
    M(Box<M>),
    #[ooxml(child = "m:nary")]
    Nary(Box<Nary>),
    #[ooxml(child = "m:phant")]
    Phant(Box<Phant>),
    #[ooxml(child = "m:rad")]
    Rad(Box<Rad>),
    #[ooxml(child = "m:sPre")]
    SPre(Box<SPre>),
    #[ooxml(child = "m:sSub")]
    SSub(Box<SSub>),
    #[ooxml(child = "m:sSubSup")]
    SSubSup(Box<SSubSup>),
    #[ooxml(child = "m:sSup")]
    SSup(Box<SSup>),
    #[ooxml(child = "m:r")]
    R(Box<R>),
    #[ooxml(child = "m:oMathPara")]
    OMathPara(Box<OMathPara>),
    #[ooxml(child = "m:oMath")]
    OMath(Box<OMath>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum OMathChoiceChoice {
    #[ooxml(child = "m:acc")]
    Acc(Box<Acc>),
    #[ooxml(child = "m:bar")]
    Bar(Box<Bar>),
    #[ooxml(child = "m:box")]
    Box(Box<BoxElement>),
    #[ooxml(child = "m:borderBox")]
    BorderBox(Box<BorderBox>),
    #[ooxml(child = "m:d")]
    D(Box<D>),
    #[ooxml(child = "m:eqArr")]
    EqArr(Box<EqArr>),
    #[ooxml(child = "m:f")]
    F(Box<F>),
    #[ooxml(child = "m:func")]
    Func(Box<Func>),
    #[ooxml(child = "m:groupChr")]
    GroupChr(Box<GroupChr>),
    #[ooxml(child = "m:limLow")]
    LimLow(Box<LimLow>),
    #[ooxml(child = "m:limUpp")]
    LimUpp(Box<LimUpp>),
    #[ooxml(child = "m:m")]
    M(Box<M>),
    #[ooxml(child = "m:nary")]
    Nary(Box<Nary>),
    #[ooxml(child = "m:phant")]
    Phant(Box<Phant>),
    #[ooxml(child = "m:rad")]
    Rad(Box<Rad>),
    #[ooxml(child = "m:sPre")]
    SPre(Box<SPre>),
    #[ooxml(child = "m:sSub")]
    SSub(Box<SSub>),
    #[ooxml(child = "m:sSubSup")]
    SSubSup(Box<SSubSup>),
    #[ooxml(child = "m:sSup")]
    SSup(Box<SSup>),
    #[ooxml(child = "m:r")]
    R(Box<R>),
    #[ooxml(child = "m:oMathPara")]
    OMathPara(Box<OMathPara>),
    #[ooxml(child = "m:oMath")]
    OMath(Box<OMath>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum OMathParaChoiceChoice {
    #[ooxml(child = "m:oMath")]
    OMath(Box<OMath>),
    #[ooxml(child = "m:r")]
    R(Box<R>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_Integer255")]
pub struct Integer255 {
    #[ooxml(attr = "m:val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_String")]
pub struct StringElement {
    #[ooxml(attr = "m:val")]
    pub val: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_UnSignedInteger")]
pub struct UnSignedInteger {
    #[ooxml(attr = "m:val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
