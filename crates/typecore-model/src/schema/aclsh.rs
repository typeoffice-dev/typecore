//! Schema-bound types of the `aclsh` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, adec, ahyp, aif, aink, alf, am3d, aoe, ask, asl, asvg,
    c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp, m, oac,
    pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "aclsh:CT_ClassificationOutcome")]
pub struct ClassificationOutcome {
    #[ooxml(attr = "classificationOutcomeType")]
    pub classification_outcome_type: Option<ClassificationOutcomeType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(ClassificationOutcomeType, "aclsh:ST_ClassificationOutcomeType", { None => "none", Hdr => "hdr", Ftr => "ftr", Watermark => "watermark" });

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![ClassificationOutcome::binding()]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<slideglance_ooxml::TokenBinding> {
    vec![ClassificationOutcomeType::BINDING]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<slideglance_ooxml::UnionBinding> {
    vec![]
}
