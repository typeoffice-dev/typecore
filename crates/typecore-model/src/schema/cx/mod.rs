//! Schema-bound types of the `cx` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, dgm, dgm14, dgm1611, dsp, m,
    oac, pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

mod address;
mod data_labels;
mod extension_content_choice;
mod geo_parent_entities_query_results;
mod rel_id;

pub use address::*;
pub use data_labels::*;
pub use extension_content_choice::*;
pub use geo_parent_entities_query_results::*;
pub use rel_id::*;

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        Address::binding(),
        Aggregation::binding(),
        Axis::binding(),
        CategoryAxisScaling::binding(),
        ValueAxisScaling::binding(),
        AxisTitle::binding(),
        Text::binding(),
        TextData::binding(),
        Formula::binding(),
        Offset::binding(),
        ExtensionList::binding(),
        Extension::binding(),
        AxisUnits::binding(),
        AxisUnitsLabel::binding(),
        Binning::binding(),
        Chart::binding(),
        ChartTitle::binding(),
        PlotArea::binding(),
        PlotAreaRegion::binding(),
        PlotSurface::binding(),
        Series::binding(),
        ValueColors::binding(),
        ValueColorPositions::binding(),
        ValueColorEndPosition::binding(),
        ExtremeValueColorPosition::binding(),
        NumberColorPosition::binding(),
        PercentageColorPosition::binding(),
        ValueColorMiddlePosition::binding(),
        DataPoint::binding(),
        DataLabels::binding(),
        NumberFormat::binding(),
        DataLabelVisibilities::binding(),
        DataLabel::binding(),
        DataLabelHidden::binding(),
        DataId::binding(),
        SeriesLayoutProperties::binding(),
        ParentLabelLayout::binding(),
        RegionLabelLayout::binding(),
        SeriesElementVisibilities::binding(),
        Geography::binding(),
        GeoCache::binding(),
        Clear::binding(),
        GeoLocationQueryResults::binding(),
        GeoLocationQueryResult::binding(),
        GeoLocationQuery::binding(),
        GeoLocations::binding(),
        GeoLocation::binding(),
        GeoDataEntityQueryResults::binding(),
        GeoDataEntityQueryResult::binding(),
        GeoDataEntityQuery::binding(),
        GeoData::binding(),
        GeoPolygons::binding(),
        GeoPolygon::binding(),
        Copyrights::binding(),
        GeoDataPointToEntityQueryResults::binding(),
        GeoDataPointToEntityQueryResult::binding(),
        GeoDataPointQuery::binding(),
        GeoDataPointToEntityQuery::binding(),
        GeoChildEntitiesQueryResults::binding(),
        GeoChildEntitiesQueryResult::binding(),
        GeoChildEntitiesQuery::binding(),
        GeoChildTypes::binding(),
        GeoChildEntities::binding(),
        GeoHierarchyEntity::binding(),
        GeoParentEntitiesQueryResults::binding(),
        GeoParentEntitiesQueryResult::binding(),
        GeoParentEntitiesQuery::binding(),
        GeoEntity::binding(),
        GeoParentEntity::binding(),
        Statistics::binding(),
        Subtotals::binding(),
        Legend::binding(),
        ChartData::binding(),
        ExternalData::binding(),
        Data::binding(),
        NumericDimension::binding(),
        NumericLevel::binding(),
        NumericValue::binding(),
        StringDimension::binding(),
        StringLevel::binding(),
        StringValue::binding(),
        ChartSpace::binding(),
        FormatOverrides::binding(),
        FormatOverride::binding(),
        PrintSettings::binding(),
        HeaderFooter::binding(),
        PageMargins::binding(),
        PageSetup::binding(),
        Gridlines::binding(),
        TickLabels::binding(),
        TickMarks::binding(),
        RelId::binding(),
    ]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<slideglance_ooxml::TokenBinding> {
    vec![
        FormulaDirection::BINDING,
        AxisUnit::BINDING,
        IntervalClosedSide::BINDING,
        SidePos::BINDING,
        PosAlign::BINDING,
        SeriesLayout::BINDING,
        DataLabelPos::BINDING,
        ParentLabelLayout2::BINDING,
        RegionLabelLayout2::BINDING,
        GeoProjectionType::BINDING,
        GeoMappingLevel::BINDING,
        EntityType::BINDING,
        QuartileMethod::BINDING,
        NumericDimensionType::BINDING,
        StringDimensionType::BINDING,
        PageOrientation::BINDING,
        TickMarksType::BINDING,
        ExtensionDropMode::BINDING,
    ]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<slideglance_ooxml::UnionBinding> {
    vec![]
}
