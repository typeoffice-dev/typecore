//! Schema types `AxisProps` to `LegendPosition`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cs:CT_AxisProps")]
pub struct AxisProps {
    #[ooxml(attr = "visible")]
    pub visible: Option<Boolean>,
    #[ooxml(attr = "majorTick")]
    pub major_tick: Option<TickMark>,
    #[ooxml(attr = "minorTick")]
    pub minor_tick: Option<TickMark>,
    #[ooxml(attr = "labelPosition")]
    pub label_position: Option<TickLabelPosition>,
    #[ooxml(attr = "majorGridlines")]
    pub major_gridlines: Option<Boolean>,
    #[ooxml(attr = "minorGridlines")]
    pub minor_gridlines: Option<Boolean>,
    #[ooxml(attr = "title")]
    pub title: Option<Boolean>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(Boolean, "cs:ST_Boolean", { False => "false", True => "true", Ninch => "ninch" });

slideglance_ooxml::token_enum!(TickMark, "cs:ST_TickMark", { Cross => "cross", Inside => "inside", None => "none", Outside => "outside", Ninch => "ninch" });

slideglance_ooxml::token_enum!(TickLabelPosition, "cs:ST_TickLabelPosition", { High => "high", Low => "low", NextToAxis => "nextToAxis", None => "none", Ninch => "ninch" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cs:CT_ChartStyle")]
pub struct ChartStyle {
    #[ooxml(attr = "id")]
    pub id: Option<i64>,
    #[ooxml(child = "cs:axisTitle", required)]
    pub axis_title: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:categoryAxis", required)]
    pub category_axis: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:chartArea", required)]
    pub chart_area: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:dataLabel", required)]
    pub data_label: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:dataLabelCallout")]
    pub data_label_callout: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:dataPoint", required)]
    pub data_point: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:dataPoint3D", required)]
    pub data_point3_d: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:dataPointLine", required)]
    pub data_point_line: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:dataPointMarker", required)]
    pub data_point_marker: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:dataPointMarkerLayout")]
    pub data_point_marker_layout: Option<Box<MarkerLayout>>,
    #[ooxml(child = "cs:dataPointWireframe", required)]
    pub data_point_wireframe: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:dataTable", required)]
    pub data_table: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:downBar", required)]
    pub down_bar: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:dropLine", required)]
    pub drop_line: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:errorBar", required)]
    pub error_bar: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:floor", required)]
    pub floor: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:gridlineMajor", required)]
    pub gridline_major: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:gridlineMinor", required)]
    pub gridline_minor: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:hiLoLine", required)]
    pub hi_lo_line: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:leaderLine", required)]
    pub leader_line: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:legend", required)]
    pub legend: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:plotArea", required)]
    pub plot_area: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:plotArea3D", required)]
    pub plot_area3_d: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:seriesAxis", required)]
    pub series_axis: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:seriesLine", required)]
    pub series_line: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:title", required)]
    pub title: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:trendline", required)]
    pub trendline: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:trendlineLabel", required)]
    pub trendline_label: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:upBar", required)]
    pub up_bar: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:valueAxis", required)]
    pub value_axis: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:wall", required)]
    pub wall: Option<Box<StyleEntry>>,
    #[ooxml(child = "cs:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cs:CT_StyleEntry")]
pub struct StyleEntry {
    #[ooxml(attr = "mods")]
    pub mods: Option<StyleEntryMods>,
    #[ooxml(child = "cs:lnRef", required)]
    pub ln_ref: Option<Box<StyleReference>>,
    #[ooxml(child = "cs:lineWidthScale", simple)]
    pub line_width_scale: Option<units::XsdDouble>,
    #[ooxml(child = "cs:fillRef", required)]
    pub fill_ref: Option<Box<StyleReference>>,
    #[ooxml(child = "cs:effectRef", required)]
    pub effect_ref: Option<Box<StyleReference>>,
    #[ooxml(child = "cs:fontRef", required)]
    pub font_ref: Option<Box<FontReference>>,
    #[ooxml(child = "cs:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "cs:defRPr")]
    pub def_r_pr: Option<Box<a::TextCharacterProperties>>,
    #[ooxml(child = "cs:bodyPr")]
    pub body_pr: Option<Box<a::TextBodyProperties>>,
    #[ooxml(child = "cs:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cs:CT_StyleReference")]
pub struct StyleReference {
    #[ooxml(attr = "idx", required)]
    pub idx: Option<i64>,
    #[ooxml(attr = "mods")]
    pub mods: Option<StyleReferenceMods>,
    #[ooxml(choice)]
    pub choice: Option<StyleReferenceChoiceChoice>,
    #[ooxml(child = "cs:styleClr")]
    pub style_clr: Option<Box<StyleColor>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum StyleReferenceChoiceChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<a::ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<a::SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<a::HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<a::SystemColor>),
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<a::SchemeColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<a::PresetColor>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cs:CT_StyleColor")]
pub struct StyleColor {
    #[ooxml(attr = "val")]
    pub val: Option<StyleColorVal>,
    #[ooxml(choice)]
    pub choice: Vec<StyleColorChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(StyleColorEnum, "cs:ST_StyleColorEnum", { Auto => "auto" });

slideglance_ooxml::union_value!(StyleColorVal, "cs:CT_StyleColor@val", { value Integer(i64), token StyleColorEnum(StyleColorEnum), value String(String) });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum StyleColorChoiceChoice {
    #[ooxml(child = "a:tint")]
    Tint(Box<a::PositiveFixedPercentage>),
    #[ooxml(child = "a:shade")]
    Shade(Box<a::PositiveFixedPercentage>),
    #[ooxml(child = "a:comp")]
    Comp(Box<a::ComplementTransform>),
    #[ooxml(child = "a:inv")]
    Inv(Box<a::InverseTransform>),
    #[ooxml(child = "a:gray")]
    Gray(Box<a::GrayscaleTransform>),
    #[ooxml(child = "a:alpha")]
    Alpha(Box<a::PositiveFixedPercentage>),
    #[ooxml(child = "a:alphaOff")]
    AlphaOff(Box<a::FixedPercentage>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<a::PositivePercentage>),
    #[ooxml(child = "a:hue")]
    Hue(Box<a::PositiveFixedAngle>),
    #[ooxml(child = "a:hueOff")]
    HueOff(Box<a::Angle>),
    #[ooxml(child = "a:hueMod")]
    HueMod(Box<a::PositivePercentage>),
    #[ooxml(child = "a:sat")]
    Sat(Box<a::Percentage>),
    #[ooxml(child = "a:satOff")]
    SatOff(Box<a::Percentage>),
    #[ooxml(child = "a:satMod")]
    SatMod(Box<a::Percentage>),
    #[ooxml(child = "a:lum")]
    Lum(Box<a::Percentage>),
    #[ooxml(child = "a:lumOff")]
    LumOff(Box<a::Percentage>),
    #[ooxml(child = "a:lumMod")]
    LumMod(Box<a::Percentage>),
    #[ooxml(child = "a:red")]
    Red(Box<a::Percentage>),
    #[ooxml(child = "a:redOff")]
    RedOff(Box<a::Percentage>),
    #[ooxml(child = "a:redMod")]
    RedMod(Box<a::Percentage>),
    #[ooxml(child = "a:green")]
    Green(Box<a::Percentage>),
    #[ooxml(child = "a:greenOff")]
    GreenOff(Box<a::Percentage>),
    #[ooxml(child = "a:greenMod")]
    GreenMod(Box<a::Percentage>),
    #[ooxml(child = "a:blue")]
    Blue(Box<a::Percentage>),
    #[ooxml(child = "a:blueOff")]
    BlueOff(Box<a::Percentage>),
    #[ooxml(child = "a:blueMod")]
    BlueMod(Box<a::Percentage>),
    #[ooxml(child = "a:gamma")]
    Gamma(Box<a::GammaTransform>),
    #[ooxml(child = "a:invGamma")]
    InvGamma(Box<a::InverseGammaTransform>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cs:CT_FontReference")]
pub struct FontReference {
    #[ooxml(attr = "idx", required)]
    pub idx: Option<a::FontCollectionIndex>,
    #[ooxml(attr = "mods")]
    pub mods: Option<FontReferenceMods>,
    #[ooxml(choice)]
    pub choice: Option<FontReferenceChoiceChoice>,
    #[ooxml(child = "cs:styleClr")]
    pub style_clr: Option<Box<StyleColor>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum FontReferenceChoiceChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<a::ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<a::SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<a::HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<a::SystemColor>),
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<a::SchemeColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<a::PresetColor>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cs:CT_MarkerLayout")]
pub struct MarkerLayout {
    #[ooxml(attr = "symbol")]
    pub symbol: Option<MarkerStyle>,
    #[ooxml(attr = "size")]
    pub size: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(MarkerStyle, "cs:ST_MarkerStyle", { Circle => "circle", Dash => "dash", Diamond => "diamond", Dot => "dot", Plus => "plus", Square => "square", Star => "star", Triangle => "triangle", X => "x" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cs:CT_ColorStyle")]
pub struct ColorStyle {
    #[ooxml(attr = "meth", required)]
    pub meth: Option<ColorStyleMeth>,
    #[ooxml(attr = "id")]
    pub id: Option<i64>,
    #[ooxml(choice, required)]
    pub choice: Vec<ColorStyleChoiceChoice>,
    #[ooxml(child = "cs:variation")]
    pub variation: Vec<ColorStyleVariation>,
    #[ooxml(child = "cs:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(ColorStyleMethodEnum, "cs:ST_ColorStyleMethodEnum", { Cycle => "cycle", WithinLinear => "withinLinear", AcrossLinear => "acrossLinear", WithinLinearReversed => "withinLinearReversed", AcrossLinearReversed => "acrossLinearReversed" });

slideglance_ooxml::union_value!(ColorStyleMeth, "cs:CT_ColorStyle@meth", { token ColorStyleMethodEnum(ColorStyleMethodEnum), value String(String) });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ColorStyleChoiceChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<a::ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<a::SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<a::HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<a::SystemColor>),
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<a::SchemeColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<a::PresetColor>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cs:CT_ColorStyleVariation")]
pub struct ColorStyleVariation {
    #[ooxml(choice)]
    pub choice: Vec<ColorStyleVariationChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ColorStyleVariationChoiceChoice {
    #[ooxml(child = "a:tint")]
    Tint(Box<a::PositiveFixedPercentage>),
    #[ooxml(child = "a:shade")]
    Shade(Box<a::PositiveFixedPercentage>),
    #[ooxml(child = "a:comp")]
    Comp(Box<a::ComplementTransform>),
    #[ooxml(child = "a:inv")]
    Inv(Box<a::InverseTransform>),
    #[ooxml(child = "a:gray")]
    Gray(Box<a::GrayscaleTransform>),
    #[ooxml(child = "a:alpha")]
    Alpha(Box<a::PositiveFixedPercentage>),
    #[ooxml(child = "a:alphaOff")]
    AlphaOff(Box<a::FixedPercentage>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<a::PositivePercentage>),
    #[ooxml(child = "a:hue")]
    Hue(Box<a::PositiveFixedAngle>),
    #[ooxml(child = "a:hueOff")]
    HueOff(Box<a::Angle>),
    #[ooxml(child = "a:hueMod")]
    HueMod(Box<a::PositivePercentage>),
    #[ooxml(child = "a:sat")]
    Sat(Box<a::Percentage>),
    #[ooxml(child = "a:satOff")]
    SatOff(Box<a::Percentage>),
    #[ooxml(child = "a:satMod")]
    SatMod(Box<a::Percentage>),
    #[ooxml(child = "a:lum")]
    Lum(Box<a::Percentage>),
    #[ooxml(child = "a:lumOff")]
    LumOff(Box<a::Percentage>),
    #[ooxml(child = "a:lumMod")]
    LumMod(Box<a::Percentage>),
    #[ooxml(child = "a:red")]
    Red(Box<a::Percentage>),
    #[ooxml(child = "a:redOff")]
    RedOff(Box<a::Percentage>),
    #[ooxml(child = "a:redMod")]
    RedMod(Box<a::Percentage>),
    #[ooxml(child = "a:green")]
    Green(Box<a::Percentage>),
    #[ooxml(child = "a:greenOff")]
    GreenOff(Box<a::Percentage>),
    #[ooxml(child = "a:greenMod")]
    GreenMod(Box<a::Percentage>),
    #[ooxml(child = "a:blue")]
    Blue(Box<a::Percentage>),
    #[ooxml(child = "a:blueOff")]
    BlueOff(Box<a::Percentage>),
    #[ooxml(child = "a:blueMod")]
    BlueMod(Box<a::Percentage>),
    #[ooxml(child = "a:gamma")]
    Gamma(Box<a::GammaTransform>),
    #[ooxml(child = "a:invGamma")]
    InvGamma(Box<a::InverseGammaTransform>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cs:CT_DataLabelsProps")]
pub struct DataLabelsProps {
    #[ooxml(attr = "position")]
    pub position: Option<DataLabelsPosition>,
    #[ooxml(attr = "value")]
    pub value: Option<Boolean>,
    #[ooxml(attr = "seriesName")]
    pub series_name: Option<Boolean>,
    #[ooxml(attr = "categoryName")]
    pub category_name: Option<Boolean>,
    #[ooxml(attr = "legendKey")]
    pub legend_key: Option<Boolean>,
    #[ooxml(attr = "percentage")]
    pub percentage: Option<Boolean>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(DataLabelsPosition, "cs:ST_DataLabelsPosition", { Center => "center", InsideEnd => "insideEnd", InsideBase => "insideBase", OutsideEnd => "outsideEnd", Ninch => "ninch" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cs:CT_DataSeriesProps")]
pub struct DataSeriesProps {
    #[ooxml(attr = "overlap")]
    pub overlap: Option<i64>,
    #[ooxml(attr = "gapWidth")]
    pub gap_width: Option<i64>,
    #[ooxml(attr = "gapDepth")]
    pub gap_depth: Option<i64>,
    #[ooxml(attr = "doughnutHoleSize")]
    pub doughnut_hole_size: Option<i64>,
    #[ooxml(attr = "markerVisible")]
    pub marker_visible: Option<Boolean>,
    #[ooxml(attr = "hiloLines")]
    pub hilo_lines: Option<Boolean>,
    #[ooxml(attr = "dropLines")]
    pub drop_lines: Option<Boolean>,
    #[ooxml(attr = "seriesLines")]
    pub series_lines: Option<Boolean>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cs:CT_DataTableProps")]
pub struct DataTableProps {
    #[ooxml(attr = "legendKeys")]
    pub legend_keys: Option<Boolean>,
    #[ooxml(attr = "horizontalBorder")]
    pub horizontal_border: Option<Boolean>,
    #[ooxml(attr = "verticalBorder")]
    pub vertical_border: Option<Boolean>,
    #[ooxml(attr = "outlineBorder")]
    pub outline_border: Option<Boolean>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cs:CT_LegendProps")]
pub struct LegendProps {
    #[ooxml(attr = "visible")]
    pub visible: Option<Boolean>,
    #[ooxml(attr = "includeInLayout")]
    pub include_in_layout: Option<Boolean>,
    #[ooxml(attr = "position")]
    pub position: Option<LegendPosition>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(LegendPosition, "cs:ST_LegendPosition", { Right => "right", Top => "top", Left => "left", Bottom => "bottom", Ninch => "ninch" });

slideglance_ooxml::token_list!(
    StyleEntryMods,
    "cs:CT_StyleEntry@mods",
    StyleEntryModifierEnum
);

slideglance_ooxml::token_list!(
    StyleReferenceMods,
    "cs:CT_StyleReference@mods",
    StyleReferenceModifierEnum
);

slideglance_ooxml::token_list!(
    FontReferenceMods,
    "cs:CT_FontReference@mods",
    StyleReferenceModifierEnum
);
