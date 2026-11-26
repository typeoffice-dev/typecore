//! Schema types `DataLabels` to `GeoHierarchyEntity`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_DataLabels")]
pub struct DataLabels {
    #[ooxml(attr = "pos")]
    pub pos: Option<DataLabelPos>,
    #[ooxml(child = "cx:numFmt")]
    pub num_fmt: Option<Box<NumberFormat>>,
    #[ooxml(child = "cx:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "cx:txPr")]
    pub tx_pr: Option<Box<a::TextBody>>,
    #[ooxml(child = "cx:visibility")]
    pub visibility: Option<Box<DataLabelVisibilities>>,
    #[ooxml(child = "cx:separator", simple)]
    pub separator: Option<String>,
    #[ooxml(child = "cx:dataLabel")]
    pub data_label: Vec<DataLabel>,
    #[ooxml(child = "cx:dataLabelHidden")]
    pub data_label_hidden: Vec<DataLabelHidden>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(DataLabelPos, "cx:ST_DataLabelPos", { BestFit => "bestFit", B => "b", Ctr => "ctr", InBase => "inBase", InEnd => "inEnd", L => "l", OutEnd => "outEnd", R => "r", T => "t" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_NumberFormat")]
pub struct NumberFormat {
    #[ooxml(attr = "formatCode", required)]
    pub format_code: Option<String>,
    #[ooxml(attr = "sourceLinked")]
    pub source_linked: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_DataLabelVisibilities")]
pub struct DataLabelVisibilities {
    #[ooxml(attr = "seriesName")]
    pub series_name: Option<bool>,
    #[ooxml(attr = "categoryName")]
    pub category_name: Option<bool>,
    #[ooxml(attr = "value")]
    pub value: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_DataLabel")]
pub struct DataLabel {
    #[ooxml(attr = "idx", required)]
    pub idx: Option<i64>,
    #[ooxml(attr = "pos")]
    pub pos: Option<DataLabelPos>,
    #[ooxml(child = "cx:numFmt")]
    pub num_fmt: Option<Box<NumberFormat>>,
    #[ooxml(child = "cx:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "cx:txPr")]
    pub tx_pr: Option<Box<a::TextBody>>,
    #[ooxml(child = "cx:visibility")]
    pub visibility: Option<Box<DataLabelVisibilities>>,
    #[ooxml(child = "cx:separator", simple)]
    pub separator: Option<String>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_DataLabelHidden")]
pub struct DataLabelHidden {
    #[ooxml(attr = "idx", required)]
    pub idx: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_DataId")]
pub struct DataId {
    #[ooxml(attr = "val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_SeriesLayoutProperties")]
pub struct SeriesLayoutProperties {
    #[ooxml(child = "cx:parentLabelLayout")]
    pub parent_label_layout: Option<Box<ParentLabelLayout>>,
    #[ooxml(child = "cx:regionLabelLayout")]
    pub region_label_layout: Option<Box<RegionLabelLayout>>,
    #[ooxml(child = "cx:visibility")]
    pub visibility: Option<Box<SeriesElementVisibilities>>,
    #[ooxml(choice)]
    pub choice: Option<SeriesLayoutPropertiesChoiceChoice>,
    #[ooxml(child = "cx:geography")]
    pub geography: Option<Box<Geography>>,
    #[ooxml(child = "cx:statistics")]
    pub statistics: Option<Box<Statistics>>,
    #[ooxml(child = "cx:subtotals")]
    pub subtotals: Option<Box<Subtotals>>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_ParentLabelLayout")]
pub struct ParentLabelLayout {
    #[ooxml(attr = "val", required)]
    pub val: Option<ParentLabelLayout2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(ParentLabelLayout2, "cx:ST_ParentLabelLayout", { None => "none", Banner => "banner", Overlapping => "overlapping" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_RegionLabelLayout")]
pub struct RegionLabelLayout {
    #[ooxml(attr = "val", required)]
    pub val: Option<RegionLabelLayout2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(RegionLabelLayout2, "cx:ST_RegionLabelLayout", { None => "none", BestFitOnly => "bestFitOnly", ShowAll => "showAll" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_SeriesElementVisibilities")]
pub struct SeriesElementVisibilities {
    #[ooxml(attr = "connectorLines")]
    pub connector_lines: Option<bool>,
    #[ooxml(attr = "meanLine")]
    pub mean_line: Option<bool>,
    #[ooxml(attr = "meanMarker")]
    pub mean_marker: Option<bool>,
    #[ooxml(attr = "nonoutliers")]
    pub nonoutliers: Option<bool>,
    #[ooxml(attr = "outliers")]
    pub outliers: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum SeriesLayoutPropertiesChoiceChoice {
    #[ooxml(child = "cx:aggregation")]
    Aggregation(Box<Aggregation>),
    #[ooxml(child = "cx:binning")]
    Binning(Box<Binning>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Geography")]
pub struct Geography {
    #[ooxml(attr = "projectionType")]
    pub projection_type: Option<GeoProjectionType>,
    #[ooxml(attr = "viewedRegionType")]
    pub viewed_region_type: Option<GeoMappingLevel>,
    #[ooxml(attr = "cultureLanguage", required)]
    pub culture_language: Option<String>,
    #[ooxml(attr = "cultureRegion", required)]
    pub culture_region: Option<String>,
    #[ooxml(attr = "attribution", required)]
    pub attribution: Option<String>,
    #[ooxml(child = "cx:geoCache")]
    pub geo_cache: Option<Box<GeoCache>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(GeoProjectionType, "cx:ST_GeoProjectionType", { Mercator => "mercator", Miller => "miller", Robinson => "robinson", Albers => "albers" });

slideglance_ooxml::token_enum!(GeoMappingLevel, "cx:ST_GeoMappingLevel", { DataOnly => "dataOnly", PostalCode => "postalCode", County => "county", State => "state", CountryRegion => "countryRegion", CountryRegionList => "countryRegionList", World => "world" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoCache")]
pub struct GeoCache {
    #[ooxml(attr = "provider", required)]
    pub provider: Option<String>,
    #[ooxml(choice, required)]
    pub choice: Vec<GeoCacheChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Clear")]
pub struct Clear {
    #[ooxml(child = "cx:geoLocationQueryResults")]
    pub geo_location_query_results: Option<Box<GeoLocationQueryResults>>,
    #[ooxml(child = "cx:geoDataEntityQueryResults")]
    pub geo_data_entity_query_results: Option<Box<GeoDataEntityQueryResults>>,
    #[ooxml(child = "cx:geoDataPointToEntityQueryResults")]
    pub geo_data_point_to_entity_query_results: Option<Box<GeoDataPointToEntityQueryResults>>,
    #[ooxml(child = "cx:geoChildEntitiesQueryResults")]
    pub geo_child_entities_query_results: Option<Box<GeoChildEntitiesQueryResults>>,
    #[ooxml(child = "cx:geoParentEntitiesQueryResults")]
    pub geo_parent_entities_query_results: Option<Box<GeoParentEntitiesQueryResults>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoLocationQueryResults")]
pub struct GeoLocationQueryResults {
    #[ooxml(child = "cx:geoLocationQueryResult")]
    pub geo_location_query_result: Vec<GeoLocationQueryResult>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoLocationQueryResult")]
pub struct GeoLocationQueryResult {
    #[ooxml(child = "cx:geoLocationQuery")]
    pub geo_location_query: Option<Box<GeoLocationQuery>>,
    #[ooxml(child = "cx:geoLocations")]
    pub geo_locations: Option<Box<GeoLocations>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoLocationQuery")]
pub struct GeoLocationQuery {
    #[ooxml(attr = "countryRegion")]
    pub country_region: Option<String>,
    #[ooxml(attr = "adminDistrict1")]
    pub admin_district1: Option<String>,
    #[ooxml(attr = "adminDistrict2")]
    pub admin_district2: Option<String>,
    #[ooxml(attr = "postalCode")]
    pub postal_code: Option<String>,
    #[ooxml(attr = "entityType", required)]
    pub entity_type: Option<EntityType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(EntityType, "cx:ST_EntityType", { Address => "Address", AdminDistrict => "AdminDistrict", AdminDistrict2 => "AdminDistrict2", AdminDistrict3 => "AdminDistrict3", Continent => "Continent", CountryRegion => "CountryRegion", Locality => "Locality", Ocean => "Ocean", Planet => "Planet", PostalCode => "PostalCode", Region => "Region", Unsupported => "Unsupported" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoLocations")]
pub struct GeoLocations {
    #[ooxml(child = "cx:geoLocation")]
    pub geo_location: Option<Box<GeoLocation>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoLocation")]
pub struct GeoLocation {
    #[ooxml(attr = "latitude")]
    pub latitude: Option<units::XsdDouble>,
    #[ooxml(attr = "longitude")]
    pub longitude: Option<units::XsdDouble>,
    #[ooxml(attr = "entityName", required)]
    pub entity_name: Option<String>,
    #[ooxml(attr = "entityType", required)]
    pub entity_type: Option<EntityType>,
    #[ooxml(child = "cx:address")]
    pub address: Option<Box<Address>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoDataEntityQueryResults")]
pub struct GeoDataEntityQueryResults {
    #[ooxml(child = "cx:geoDataEntityQueryResult")]
    pub geo_data_entity_query_result: Vec<GeoDataEntityQueryResult>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoDataEntityQueryResult")]
pub struct GeoDataEntityQueryResult {
    #[ooxml(child = "cx:geoDataEntityQuery")]
    pub geo_data_entity_query: Option<Box<GeoDataEntityQuery>>,
    #[ooxml(child = "cx:geoData")]
    pub geo_data: Option<Box<GeoData>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoDataEntityQuery")]
pub struct GeoDataEntityQuery {
    #[ooxml(attr = "entityType", required)]
    pub entity_type: Option<EntityType>,
    #[ooxml(attr = "entityId", required)]
    pub entity_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoData")]
pub struct GeoData {
    #[ooxml(attr = "entityName", required)]
    pub entity_name: Option<String>,
    #[ooxml(attr = "entityId", required)]
    pub entity_id: Option<String>,
    #[ooxml(attr = "east", required)]
    pub east: Option<units::XsdDouble>,
    #[ooxml(attr = "west", required)]
    pub west: Option<units::XsdDouble>,
    #[ooxml(attr = "north", required)]
    pub north: Option<units::XsdDouble>,
    #[ooxml(attr = "south", required)]
    pub south: Option<units::XsdDouble>,
    #[ooxml(child = "cx:geoPolygons")]
    pub geo_polygons: Option<Box<GeoPolygons>>,
    #[ooxml(child = "cx:copyrights")]
    pub copyrights: Option<Box<Copyrights>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoPolygons")]
pub struct GeoPolygons {
    #[ooxml(child = "cx:geoPolygon")]
    pub geo_polygon: Vec<GeoPolygon>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoPolygon")]
pub struct GeoPolygon {
    #[ooxml(attr = "polygonId", required)]
    pub polygon_id: Option<String>,
    #[ooxml(attr = "numPoints", required)]
    pub num_points: Option<i64>,
    #[ooxml(attr = "pcaRings", required)]
    pub pca_rings: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Copyrights")]
pub struct Copyrights {
    #[ooxml(child = "cx:copyright", simple)]
    pub copyright: Vec<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoDataPointToEntityQueryResults")]
pub struct GeoDataPointToEntityQueryResults {
    #[ooxml(child = "cx:geoDataPointToEntityQueryResult")]
    pub geo_data_point_to_entity_query_result: Vec<GeoDataPointToEntityQueryResult>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoDataPointToEntityQueryResult")]
pub struct GeoDataPointToEntityQueryResult {
    #[ooxml(child = "cx:geoDataPointQuery")]
    pub geo_data_point_query: Option<Box<GeoDataPointQuery>>,
    #[ooxml(child = "cx:geoDataPointToEntityQuery")]
    pub geo_data_point_to_entity_query: Option<Box<GeoDataPointToEntityQuery>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoDataPointQuery")]
pub struct GeoDataPointQuery {
    #[ooxml(attr = "entityType", required)]
    pub entity_type: Option<EntityType>,
    #[ooxml(attr = "latitude", required)]
    pub latitude: Option<units::XsdDouble>,
    #[ooxml(attr = "longitude", required)]
    pub longitude: Option<units::XsdDouble>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoDataPointToEntityQuery")]
pub struct GeoDataPointToEntityQuery {
    #[ooxml(attr = "entityType", required)]
    pub entity_type: Option<EntityType>,
    #[ooxml(attr = "entityId", required)]
    pub entity_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoChildEntitiesQueryResults")]
pub struct GeoChildEntitiesQueryResults {
    #[ooxml(child = "cx:geoChildEntitiesQueryResult")]
    pub geo_child_entities_query_result: Vec<GeoChildEntitiesQueryResult>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoChildEntitiesQueryResult")]
pub struct GeoChildEntitiesQueryResult {
    #[ooxml(child = "cx:geoChildEntitiesQuery")]
    pub geo_child_entities_query: Option<Box<GeoChildEntitiesQuery>>,
    #[ooxml(child = "cx:geoChildEntities")]
    pub geo_child_entities: Option<Box<GeoChildEntities>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoChildEntitiesQuery")]
pub struct GeoChildEntitiesQuery {
    #[ooxml(attr = "entityId", required)]
    pub entity_id: Option<String>,
    #[ooxml(child = "cx:geoChildTypes")]
    pub geo_child_types: Option<Box<GeoChildTypes>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoChildTypes")]
pub struct GeoChildTypes {
    #[ooxml(child = "cx:entityType", simple)]
    pub entity_type: Vec<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoChildEntities")]
pub struct GeoChildEntities {
    #[ooxml(child = "cx:geoHierarchyEntity")]
    pub geo_hierarchy_entity: Vec<GeoHierarchyEntity>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoHierarchyEntity")]
pub struct GeoHierarchyEntity {
    #[ooxml(attr = "entityName", required)]
    pub entity_name: Option<String>,
    #[ooxml(attr = "entityId", required)]
    pub entity_id: Option<String>,
    #[ooxml(attr = "entityType", required)]
    pub entity_type: Option<EntityType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
