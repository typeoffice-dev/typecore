//! Schema-bound types of the `dgm1611` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dsp, m, oac,
    pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm1611:CT_NumberDiagramInfoList")]
pub struct NumberDiagramInfoList {
    #[ooxml(child = "dgm1611:autoBuNodeInfo")]
    pub auto_bu_node_info: Vec<NumberDiagramInfo>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm1611:CT_NumberDiagramInfo")]
pub struct NumberDiagramInfo {
    #[ooxml(attr = "lvl", required)]
    pub lvl: Option<i64>,
    #[ooxml(attr = "ptType", required)]
    pub pt_type: Option<STorageType>,
    #[ooxml(child = "dgm1611:buPr", required)]
    pub bu_pr: Option<Box<DiagramAutoBullet>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(STorageType, "dgm1611:ST_STorageType", { SibTrans => "sibTrans", ParTrans => "parTrans" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm1611:CT_DiagramAutoBullet")]
pub struct DiagramAutoBullet {
    #[ooxml(attr = "prefix")]
    pub prefix: Option<String>,
    #[ooxml(attr = "leadZeros")]
    pub lead_zeros: Option<bool>,
    #[ooxml(choice, required)]
    pub choice: Option<DiagramAutoBulletChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum DiagramAutoBulletChoiceChoice {
    #[ooxml(child = "a:buNone")]
    BuNone(Box<a::TextNoBullet>),
    #[ooxml(child = "a:buAutoNum")]
    BuAutoNum(Box<a::TextAutonumberBullet>),
    #[ooxml(child = "a:buChar")]
    BuChar(Box<a::TextCharBullet>),
    #[ooxml(child = "a:buBlip")]
    BuBlip(Box<a::TextBlipBullet>),
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        NumberDiagramInfoList::binding(),
        NumberDiagramInfo::binding(),
        DiagramAutoBullet::binding(),
    ]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<slideglance_ooxml::TokenBinding> {
    vec![STorageType::BINDING]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<slideglance_ooxml::UnionBinding> {
    vec![]
}
