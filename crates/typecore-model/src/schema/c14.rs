//! Schema-bound types of the `c14` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp, m,
    oac, pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c14:CT_InvertSolidFillFmt")]
pub struct InvertSolidFillFmt {
    #[ooxml(child = "c14:spPr", required)]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c14:CT_PivotOptions")]
pub struct PivotOptions {
    #[ooxml(child = "c14:dropZoneFilter")]
    pub drop_zone_filter: Option<Box<BooleanFalse>>,
    #[ooxml(child = "c14:dropZoneCategories")]
    pub drop_zone_categories: Option<Box<BooleanFalse>>,
    #[ooxml(child = "c14:dropZoneData")]
    pub drop_zone_data: Option<Box<BooleanFalse>>,
    #[ooxml(child = "c14:dropZoneSeries")]
    pub drop_zone_series: Option<Box<BooleanFalse>>,
    #[ooxml(child = "c14:dropZonesVisible")]
    pub drop_zones_visible: Option<Box<BooleanFalse>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c14:CT_BooleanFalse")]
pub struct BooleanFalse {
    #[ooxml(attr = "val")]
    pub val: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c14:CT_SketchOptions")]
pub struct SketchOptions {
    #[ooxml(child = "c14:inSketchMode")]
    pub in_sketch_mode: Option<Box<BooleanFalse>>,
    #[ooxml(child = "c14:showSketchBtn")]
    pub show_sketch_btn: Option<Box<BooleanTrue>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c14:CT_BooleanTrue")]
pub struct BooleanTrue {
    #[ooxml(attr = "val")]
    pub val: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c14:CT_Style")]
pub struct Style {
    #[ooxml(attr = "val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        InvertSolidFillFmt::binding(),
        PivotOptions::binding(),
        BooleanFalse::binding(),
        SketchOptions::binding(),
        BooleanTrue::binding(),
        Style::binding(),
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
