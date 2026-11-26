//! Schema types `View3DProps` to `StyleReferenceModifierEnum`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cs:CT_View3DProps")]
pub struct View3DProps {
    #[ooxml(attr = "rotX")]
    pub rot_x: Option<i64>,
    #[ooxml(attr = "rotY")]
    pub rot_y: Option<i64>,
    #[ooxml(attr = "rAngAx")]
    pub r_ang_ax: Option<Boolean>,
    #[ooxml(attr = "perspective")]
    pub perspective: Option<i64>,
    #[ooxml(attr = "heightPercent")]
    pub height_percent: Option<i64>,
    #[ooxml(attr = "depthPercent")]
    pub depth_percent: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cs:CT_TitleProps")]
pub struct TitleProps {
    #[ooxml(attr = "position")]
    pub position: Option<TitlePosition>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(TitlePosition, "cs:ST_TitlePosition", { Above => "above", Overlay => "overlay", Off => "off", Ninch => "ninch" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cs:CT_TrendlineProps")]
pub struct TrendlineProps {
    #[ooxml(attr = "add")]
    pub add: Option<Boolean>,
    #[ooxml(attr = "equation")]
    pub equation: Option<Boolean>,
    #[ooxml(attr = "rsquared")]
    pub rsquared: Option<Boolean>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(StyleEntryModifierEnum, "cs:ST_StyleEntryModifierEnum", { AllowNoFillOverride => "allowNoFillOverride", AllowNoLineOverride => "allowNoLineOverride" });

slideglance_ooxml::token_enum!(StyleReferenceModifierEnum, "cs:ST_StyleReferenceModifierEnum", { IgnoreCSTransforms => "ignoreCSTransforms" });
