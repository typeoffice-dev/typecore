//! Schema-bound types of the `c15` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp, m,
    oac, pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_FilteredLineSer")]
pub struct FilteredLineSer {
    #[ooxml(child = "c15:ser", required)]
    pub ser: Option<Box<c::LineSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_FullRef")]
pub struct FullRef {
    #[ooxml(child = "c15:sqref", simple, required)]
    pub sqref: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_LevelRef")]
pub struct LevelRef {
    #[ooxml(child = "c15:sqref", simple, required)]
    pub sqref: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_FormulaRef")]
pub struct FormulaRef {
    #[ooxml(child = "c15:sqref", simple, required)]
    pub sqref: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_FilteredPieSer")]
pub struct FilteredPieSer {
    #[ooxml(child = "c15:ser", required)]
    pub ser: Option<Box<c::PieSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_DataLabelFieldTable")]
pub struct DataLabelFieldTable {
    #[ooxml(child = "c15:dlblFTEntry")]
    pub dlbl_ft_entry: Vec<DataLabelFieldTableEntry>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_DataLabelFieldTableEntry")]
pub struct DataLabelFieldTableEntry {
    #[ooxml(child = "c15:txfldGUID", simple, required)]
    pub txfld_guid: Option<String>,
    #[ooxml(child = "c15:f", simple, required)]
    pub f: Option<String>,
    #[ooxml(child = "c15:dlblFieldTableCache")]
    pub dlbl_field_table_cache: Option<Box<c::StrData>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_FilteredSeriesTitle")]
pub struct FilteredSeriesTitle {
    #[ooxml(child = "c15:tx", required)]
    pub tx: Option<Box<c::Tx>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_FilteredCategoryTitle")]
pub struct FilteredCategoryTitle {
    #[ooxml(child = "c15:cat", required)]
    pub cat: Option<Box<c::AxDataSource>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_SeriesDataLabelsRange")]
pub struct SeriesDataLabelsRange {
    #[ooxml(child = "c15:f", simple, required)]
    pub f: Option<String>,
    #[ooxml(child = "c15:dlblRangeCache")]
    pub dlbl_range_cache: Option<Box<c::StrData>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_CategoryFilterExceptions")]
pub struct CategoryFilterExceptions {
    #[ooxml(child = "c15:categoryFilterException", required)]
    pub category_filter_exception: Vec<CategoryFilterException>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_CategoryFilterException")]
pub struct CategoryFilterException {
    #[ooxml(child = "c15:sqref", simple, required)]
    pub sqref: Option<String>,
    #[ooxml(child = "c15:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "c15:explosion")]
    pub explosion: Option<Box<c::UnsignedInt>>,
    #[ooxml(child = "c15:invertIfNegative")]
    pub invert_if_negative: Option<Box<c::Boolean>>,
    #[ooxml(child = "c15:bubble3D")]
    pub bubble3_d: Option<Box<c::Boolean>>,
    #[ooxml(child = "c15:marker")]
    pub marker: Option<Box<c::Marker>>,
    #[ooxml(child = "c15:dLbl")]
    pub d_lbl: Option<Box<c::DLbl>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_FilteredScatterSer")]
pub struct FilteredScatterSer {
    #[ooxml(child = "c15:ser", required)]
    pub ser: Option<Box<c::ScatterSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_FilteredRadarSer")]
pub struct FilteredRadarSer {
    #[ooxml(child = "c15:ser", required)]
    pub ser: Option<Box<c::RadarSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_FilteredBarSer")]
pub struct FilteredBarSer {
    #[ooxml(child = "c15:ser", required)]
    pub ser: Option<Box<c::BarSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_FilteredAreaSer")]
pub struct FilteredAreaSer {
    #[ooxml(child = "c15:ser", required)]
    pub ser: Option<Box<c::AreaSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_FilteredBubbleSer")]
pub struct FilteredBubbleSer {
    #[ooxml(child = "c15:ser", required)]
    pub ser: Option<Box<c::BubbleSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c15:CT_FilteredSurfaceSer")]
pub struct FilteredSurfaceSer {
    #[ooxml(child = "c15:ser", required)]
    pub ser: Option<Box<c::SurfaceSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        FilteredLineSer::binding(),
        FullRef::binding(),
        LevelRef::binding(),
        FormulaRef::binding(),
        FilteredPieSer::binding(),
        DataLabelFieldTable::binding(),
        DataLabelFieldTableEntry::binding(),
        FilteredSeriesTitle::binding(),
        FilteredCategoryTitle::binding(),
        SeriesDataLabelsRange::binding(),
        CategoryFilterExceptions::binding(),
        CategoryFilterException::binding(),
        FilteredScatterSer::binding(),
        FilteredRadarSer::binding(),
        FilteredBarSer::binding(),
        FilteredAreaSer::binding(),
        FilteredBubbleSer::binding(),
        FilteredSurfaceSer::binding(),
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
