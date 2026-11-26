//! Schema-bound types of the `m` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp,
    oac, pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

mod func_pr;
mod math_pr;
mod o_math_arg_choice_choice;

pub use func_pr::*;
pub use math_pr::*;
pub use o_math_arg_choice_choice::*;

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        MathPr::binding(),
        BreakBin::binding(),
        BreakBinSub::binding(),
        OnOff::binding(),
        TwipsMeasure::binding(),
        OMathJc::binding(),
        LimLoc::binding(),
        OMathPara::binding(),
        OMathParaPr::binding(),
        OMath::binding(),
        Acc::binding(),
        AccPr::binding(),
        Char::binding(),
        CtrlPr::binding(),
        OMathArg::binding(),
        OMathArgPr::binding(),
        Integer2::binding(),
        Bar::binding(),
        BarPr::binding(),
        TopBot::binding(),
        BoxElement::binding(),
        BoxPr::binding(),
        ManualBreak::binding(),
        BorderBox::binding(),
        BorderBoxPr::binding(),
        D::binding(),
        DPr::binding(),
        Shp::binding(),
        EqArr::binding(),
        EqArrPr::binding(),
        YAlign::binding(),
        SpacingRule::binding(),
        F::binding(),
        FPr::binding(),
        FType::binding(),
        Func::binding(),
        FuncPr::binding(),
        GroupChr::binding(),
        GroupChrPr::binding(),
        LimLow::binding(),
        LimLowPr::binding(),
        LimUpp::binding(),
        LimUppPr::binding(),
        M::binding(),
        MPr::binding(),
        MCS::binding(),
        MC::binding(),
        MCPr::binding(),
        XAlign::binding(),
        MR::binding(),
        Nary::binding(),
        NaryPr::binding(),
        Phant::binding(),
        PhantPr::binding(),
        Rad::binding(),
        RadPr::binding(),
        SPre::binding(),
        SPrePr::binding(),
        SSub::binding(),
        SSubPr::binding(),
        SSubSup::binding(),
        SSubSupPr::binding(),
        SSup::binding(),
        SSupPr::binding(),
        R::binding(),
        RPR::binding(),
        Script::binding(),
        Style::binding(),
        Text::binding(),
        Integer255::binding(),
        StringElement::binding(),
        UnSignedInteger::binding(),
    ]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<slideglance_ooxml::TokenBinding> {
    vec![
        BreakBin2::BINDING,
        BreakBinSub2::BINDING,
        OnOff2::BINDING,
        Jc::BINDING,
        LimLoc2::BINDING,
        TopBot2::BINDING,
        Shp2::BINDING,
        YAlign2::BINDING,
        FType2::BINDING,
        XAlign2::BINDING,
        Script2::BINDING,
        Style2::BINDING,
    ]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<slideglance_ooxml::UnionBinding> {
    vec![]
}
