//! Schema-bound types of the `c16` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp, m,
    oac, pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c16:CT_ChartUniqueID")]
pub struct ChartUniqueID {
    #[ooxml(attr = "val", required)]
    pub val: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c16:CT_CategoryFilterExceptions")]
pub struct CategoryFilterExceptions {
    #[ooxml(child = "c16:categoryFilterException", required)]
    pub category_filter_exception: Vec<CategoryFilterException>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c16:CT_CategoryFilterException")]
pub struct CategoryFilterException {
    #[ooxml(child = "c16:uniqueId", required)]
    pub unique_id: Option<Box<ChartUniqueID>>,
    #[ooxml(child = "c16:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "c16:explosion")]
    pub explosion: Option<Box<c::UnsignedInt>>,
    #[ooxml(child = "c16:invertIfNegative")]
    pub invert_if_negative: Option<Box<c::Boolean>>,
    #[ooxml(child = "c16:bubble3D")]
    pub bubble3_d: Option<Box<c::Boolean>>,
    #[ooxml(child = "c16:marker")]
    pub marker: Option<Box<c::Marker>>,
    #[ooxml(child = "c16:dLbl")]
    pub d_lbl: Option<Box<c::DLbl>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c16:CT_ChartDataPointUniqueIDMap")]
pub struct ChartDataPointUniqueIDMap {
    #[ooxml(child = "c16:ptentry")]
    pub ptentry: Vec<ChartDataPointUniqueIDMapEntry>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c16:CT_ChartDataPointUniqueIDMapEntry")]
pub struct ChartDataPointUniqueIDMapEntry {
    #[ooxml(child = "c16:ptidx", simple, required)]
    pub ptidx: Option<i64>,
    #[ooxml(child = "c16:uniqueID", required)]
    pub unique_id: Option<Box<ChartUniqueID>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c16:CT_PivotOptions16")]
pub struct PivotOptions16 {
    #[ooxml(child = "c16:showExpandCollapseFieldButtons")]
    pub show_expand_collapse_field_buttons: Option<Box<BooleanFalse>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c16:CT_BooleanFalse")]
pub struct BooleanFalse {
    #[ooxml(attr = "val")]
    pub val: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c16:CT_LiteralDataChart")]
pub struct LiteralDataChart {
    #[ooxml(attr = "val", required)]
    pub val: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c16:CT_MultiLvlStrFilteredLiteralCache")]
pub struct MultiLvlStrFilteredLiteralCache {
    #[ooxml(child = "c16:multiLvlStrCache", required)]
    pub multi_lvl_str_cache: Option<Box<c::MultiLvlStrData>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c16:CT_NumFilteredLiteralCache")]
pub struct NumFilteredLiteralCache {
    #[ooxml(child = "c16:numCache", required)]
    pub num_cache: Option<Box<c::NumData>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c16:CT_StrFilteredLiteralCache")]
pub struct StrFilteredLiteralCache {
    #[ooxml(child = "c16:strCache", required)]
    pub str_cache: Option<Box<c::StrData>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        ChartUniqueID::binding(),
        CategoryFilterExceptions::binding(),
        CategoryFilterException::binding(),
        ChartDataPointUniqueIDMap::binding(),
        ChartDataPointUniqueIDMapEntry::binding(),
        PivotOptions16::binding(),
        BooleanFalse::binding(),
        LiteralDataChart::binding(),
        MultiLvlStrFilteredLiteralCache::binding(),
        NumFilteredLiteralCache::binding(),
        StrFilteredLiteralCache::binding(),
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
