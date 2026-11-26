//! Schema-bound types of the `a16` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask, asl,
    asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp, m,
    oac, pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a16:CT_CreationId")]
pub struct CreationId {
    #[ooxml(attr = "id")]
    pub id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a16:CT_PredecessorDrawingElementReference")]
pub struct PredecessorDrawingElementReference {
    #[ooxml(attr = "pred")]
    pub pred: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a16:CT_ConnectableReferences")]
pub struct ConnectableReferences {
    #[ooxml(attr = "st")]
    pub st: Option<String>,
    #[ooxml(attr = "end")]
    pub end: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a16:CT_Identifier")]
pub struct Identifier {
    #[ooxml(attr = "val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        CreationId::binding(),
        PredecessorDrawingElementReference::binding(),
        ConnectableReferences::binding(),
        Identifier::binding(),
    ]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<slideglance_ooxml::TokenBinding> {
    vec![]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<slideglance_ooxml::UnionBinding> {
    vec![]
}
