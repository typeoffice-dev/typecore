//! Schema types `BoundRect` to `Scale2D`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_BoundRect")]
pub struct BoundRect {
    #[ooxml(attr = "l", required)]
    pub l: Option<i64>,
    #[ooxml(attr = "t", required)]
    pub t: Option<i64>,
    #[ooxml(attr = "r", required)]
    pub r: Option<i64>,
    #[ooxml(attr = "b", required)]
    pub b: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Ratio")]
pub struct Ratio {
    #[ooxml(attr = "n", required)]
    pub n: Option<i64>,
    #[ooxml(attr = "d", required)]
    pub d: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AudioCD")]
pub struct AudioCD {
    #[ooxml(child = "a:st", required)]
    pub st: Option<Box<AudioCDTime>>,
    #[ooxml(child = "a:end", required)]
    pub end: Option<Box<AudioCDTime>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AudioCDTime")]
pub struct AudioCDTime {
    #[ooxml(attr = "track", required)]
    pub track: Option<i64>,
    #[ooxml(attr = "time")]
    pub time: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AudioFile")]
pub struct AudioFile {
    #[ooxml(attr = "r:link", required)]
    pub r_link: Option<String>,
    #[ooxml(attr = "contentType")]
    pub content_type: Option<String>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_VideoFile")]
pub struct VideoFile {
    #[ooxml(attr = "r:link", required)]
    pub r_link: Option<String>,
    #[ooxml(attr = "contentType")]
    pub content_type: Option<String>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_QuickTimeFile")]
pub struct QuickTimeFile {
    #[ooxml(attr = "r:link", required)]
    pub r_link: Option<String>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ColorMRU")]
pub struct ColorMRU {
    #[ooxml(choice)]
    pub choice: Vec<ColorMRUChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ColorMRUChoiceChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<SystemColor>),
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<SchemeColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<PresetColor>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ColorMappingOverride")]
pub struct ColorMappingOverride {
    #[ooxml(choice, required)]
    pub choice: Option<ColorMappingOverrideChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ColorMappingOverrideChoiceChoice {
    #[ooxml(child = "a:masterClrMapping")]
    MasterClrMapping(Box<EmptyElement>),
    #[ooxml(child = "a:overrideClrMapping")]
    OverrideClrMapping(Box<ColorMapping>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AnimationElementChoice")]
pub struct AnimationElementChoice {
    #[ooxml(choice, required)]
    pub choice: Option<AnimationElementChoiceChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AnimationDgmElement")]
pub struct AnimationDgmElement {
    #[ooxml(attr = "id")]
    pub id: Option<String>,
    #[ooxml(attr = "bldStep")]
    pub bld_step: Option<DgmBuildStep>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(DgmBuildStep, "a:ST_DgmBuildStep", { Sp => "sp", Bg => "bg" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AnimationChartElement")]
pub struct AnimationChartElement {
    #[ooxml(attr = "seriesIdx")]
    pub series_idx: Option<i64>,
    #[ooxml(attr = "categoryIdx")]
    pub category_idx: Option<i64>,
    #[ooxml(attr = "bldStep", required)]
    pub bld_step: Option<ChartBuildStep>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(ChartBuildStep, "a:ST_ChartBuildStep", { Category => "category", PtInCategory => "ptInCategory", Series => "series", PtInSeries => "ptInSeries", AllPts => "allPts", GridLegend => "gridLegend" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum AnimationElementChoiceChoiceChoice {
    #[ooxml(child = "a:dgm")]
    Dgm(Box<AnimationDgmElement>),
    #[ooxml(child = "a:chart")]
    Chart(Box<AnimationChartElement>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Color3")]
pub struct Color3 {
    #[ooxml(choice, required)]
    pub choice: Option<Color3ChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum Color3ChoiceChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<SystemColor>),
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<SchemeColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<PresetColor>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AnimationGraphicalObjectBuildProperties")]
pub struct AnimationGraphicalObjectBuildProperties {
    #[ooxml(choice, required)]
    pub choice: Option<AnimationGraphicalObjectBuildPropertiesChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AnimationDgmBuildProperties")]
pub struct AnimationDgmBuildProperties {
    #[ooxml(attr = "bld")]
    pub bld: Option<AnimationDgmBuildType>,
    #[ooxml(attr = "rev")]
    pub rev: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(AnimationBuildType, "a:ST_AnimationBuildType", { AllAtOnce => "allAtOnce" });

slideglance_ooxml::token_enum!(AnimationDgmOnlyBuildType, "a:ST_AnimationDgmOnlyBuildType", { One => "one", LvlOne => "lvlOne", LvlAtOnce => "lvlAtOnce" });

slideglance_ooxml::union_value!(AnimationDgmBuildType, "a:ST_AnimationDgmBuildType", { token AnimationBuildType(AnimationBuildType), token AnimationDgmOnlyBuildType(AnimationDgmOnlyBuildType) });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AnimationChartBuildProperties")]
pub struct AnimationChartBuildProperties {
    #[ooxml(attr = "bld")]
    pub bld: Option<AnimationChartBuildType>,
    #[ooxml(attr = "animBg")]
    pub anim_bg: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(AnimationChartOnlyBuildType, "a:ST_AnimationChartOnlyBuildType", { Series => "series", Category => "category", SeriesEl => "seriesEl", CategoryEl => "categoryEl" });

slideglance_ooxml::union_value!(AnimationChartBuildType, "a:ST_AnimationChartBuildType", { token AnimationBuildType(AnimationBuildType), token AnimationChartOnlyBuildType(AnimationChartOnlyBuildType) });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum AnimationGraphicalObjectBuildPropertiesChoiceChoice {
    #[ooxml(child = "a:bldDgm")]
    BldDgm(Box<AnimationDgmBuildProperties>),
    #[ooxml(child = "a:bldChart")]
    BldChart(Box<AnimationChartBuildProperties>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Scale2D")]
pub struct Scale2D {
    #[ooxml(child = "a:sx", required)]
    pub sx: Option<Box<Ratio>>,
    #[ooxml(child = "a:sy", required)]
    pub sy: Option<Box<Ratio>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
