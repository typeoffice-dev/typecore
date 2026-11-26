//! Schema types `GradientFillProperties` to `GlowEffect`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GradientFillProperties")]
pub struct GradientFillProperties {
    #[ooxml(attr = "flip")]
    pub flip: Option<TileFlipMode>,
    #[ooxml(attr = "rotWithShape")]
    pub rot_with_shape: Option<bool>,
    #[ooxml(child = "a:gsLst")]
    pub gs_lst: Option<Box<GradientStopList>>,
    #[ooxml(choice)]
    pub choice: Option<GradientFillPropertiesChoiceChoice>,
    #[ooxml(child = "a:tileRect")]
    pub tile_rect: Option<Box<RelativeRect>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(TileFlipMode, "a:ST_TileFlipMode", { None => "none", X => "x", Y => "y", Xy => "xy" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GradientStopList")]
pub struct GradientStopList {
    #[ooxml(child = "a:gs", required)]
    pub gs: Vec<GradientStop>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GradientStop")]
pub struct GradientStop {
    #[ooxml(attr = "pos", required)]
    pub pos: Option<units::Percent>,
    #[ooxml(choice, required)]
    pub choice: Option<GradientStopChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum GradientStopChoiceChoice {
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
#[ooxml(ct = "a:CT_LinearShadeProperties")]
pub struct LinearShadeProperties {
    #[ooxml(attr = "ang")]
    pub ang: Option<units::Angle>,
    #[ooxml(attr = "scaled")]
    pub scaled: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PathShadeProperties")]
pub struct PathShadeProperties {
    #[ooxml(attr = "path")]
    pub path: Option<PathShadeType>,
    #[ooxml(child = "a:fillToRect")]
    pub fill_to_rect: Option<Box<RelativeRect>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(PathShadeType, "a:ST_PathShadeType", { Shape => "shape", Circle => "circle", Rect => "rect" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_RelativeRect")]
pub struct RelativeRect {
    #[ooxml(attr = "l")]
    pub l: Option<units::Percent>,
    #[ooxml(attr = "t")]
    pub t: Option<units::Percent>,
    #[ooxml(attr = "r")]
    pub r: Option<units::Percent>,
    #[ooxml(attr = "b")]
    pub b: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum GradientFillPropertiesChoiceChoice {
    #[ooxml(child = "a:lin")]
    Lin(Box<LinearShadeProperties>),
    #[ooxml(child = "a:path")]
    Path(Box<PathShadeProperties>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_BlipFillProperties")]
pub struct BlipFillProperties {
    #[ooxml(attr = "dpi")]
    pub dpi: Option<i64>,
    #[ooxml(attr = "rotWithShape")]
    pub rot_with_shape: Option<bool>,
    #[ooxml(child = "a:blip")]
    pub blip: Option<Box<Blip>>,
    #[ooxml(child = "a:srcRect")]
    pub src_rect: Option<Box<RelativeRect>>,
    #[ooxml(choice)]
    pub choice: Option<BlipFillPropertiesChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Blip")]
pub struct Blip {
    #[ooxml(attr = "r:embed")]
    pub r_embed: Option<String>,
    #[ooxml(attr = "r:link")]
    pub r_link: Option<String>,
    #[ooxml(attr = "cstate")]
    pub cstate: Option<BlipCompression>,
    #[ooxml(choice)]
    pub choice: Vec<BlipChoiceChoice>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<BlipExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(BlipCompression, "a:ST_BlipCompression", { Email => "email", Screen => "screen", Print => "print", Hqprint => "hqprint", None => "none" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AlphaBiLevelEffect")]
pub struct AlphaBiLevelEffect {
    #[ooxml(attr = "thresh", required)]
    pub thresh: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AlphaCeilingEffect")]
pub struct AlphaCeilingEffect {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AlphaFloorEffect")]
pub struct AlphaFloorEffect {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AlphaInverseEffect")]
pub struct AlphaInverseEffect {
    #[ooxml(choice)]
    pub choice: Option<AlphaInverseEffectChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum AlphaInverseEffectChoiceChoice {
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
#[ooxml(ct = "a:CT_AlphaModulateEffect")]
pub struct AlphaModulateEffect {
    #[ooxml(child = "a:cont", required)]
    pub cont: Option<Box<EffectContainer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_EffectContainer")]
pub struct EffectContainer {
    #[ooxml(attr = "type")]
    pub type_: Option<EffectContainerType>,
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(choice)]
    pub choice: Vec<EffectContainerChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(EffectContainerType, "a:ST_EffectContainerType", { Sib => "sib", Tree => "tree" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_EffectReference")]
pub struct EffectReference {
    #[ooxml(attr = "ref")]
    pub ref_: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AlphaModulateFixedEffect")]
pub struct AlphaModulateFixedEffect {
    #[ooxml(attr = "amt")]
    pub amt: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AlphaOutsetEffect")]
pub struct AlphaOutsetEffect {
    #[ooxml(attr = "rad")]
    pub rad: Option<units::Emu>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AlphaReplaceEffect")]
pub struct AlphaReplaceEffect {
    #[ooxml(attr = "a", required)]
    pub a: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_BiLevelEffect")]
pub struct BiLevelEffect {
    #[ooxml(attr = "thresh", required)]
    pub thresh: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_BlendEffect")]
pub struct BlendEffect {
    #[ooxml(attr = "blend", required)]
    pub blend: Option<BlendMode>,
    #[ooxml(child = "a:cont", required)]
    pub cont: Option<Box<EffectContainer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(BlendMode, "a:ST_BlendMode", { Over => "over", Mult => "mult", Screen => "screen", Darken => "darken", Lighten => "lighten" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_BlurEffect")]
pub struct BlurEffect {
    #[ooxml(attr = "rad")]
    pub rad: Option<units::Emu>,
    #[ooxml(attr = "grow")]
    pub grow: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ColorChangeEffect")]
pub struct ColorChangeEffect {
    #[ooxml(attr = "useA")]
    pub use_a: Option<bool>,
    #[ooxml(child = "a:clrFrom", required)]
    pub clr_from: Option<Box<Color>>,
    #[ooxml(child = "a:clrTo", required)]
    pub clr_to: Option<Box<Color>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Color")]
pub struct Color {
    #[ooxml(choice, required)]
    pub choice: Option<ColorChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ColorChoiceChoice {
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
#[ooxml(ct = "a:CT_ColorReplaceEffect")]
pub struct ColorReplaceEffect {
    #[ooxml(choice, required)]
    pub choice: Option<ColorReplaceEffectChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ColorReplaceEffectChoiceChoice {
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
#[ooxml(ct = "a:CT_DuotoneEffect")]
pub struct DuotoneEffect {
    #[ooxml(choice, required)]
    pub choice: Vec<DuotoneEffectChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum DuotoneEffectChoiceChoice {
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
#[ooxml(ct = "a:CT_FillEffect")]
pub struct FillEffect {
    #[ooxml(choice, required)]
    pub choice: Option<FillEffectChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PatternFillProperties")]
pub struct PatternFillProperties {
    #[ooxml(attr = "prst")]
    pub prst: Option<PresetPatternVal>,
    #[ooxml(child = "a:fgClr")]
    pub fg_clr: Option<Box<Color>>,
    #[ooxml(child = "a:bgClr")]
    pub bg_clr: Option<Box<Color>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(PresetPatternVal, "a:ST_PresetPatternVal", { Pct5 => "pct5", Pct10 => "pct10", Pct20 => "pct20", Pct25 => "pct25", Pct30 => "pct30", Pct40 => "pct40", Pct50 => "pct50", Pct60 => "pct60", Pct70 => "pct70", Pct75 => "pct75", Pct80 => "pct80", Pct90 => "pct90", Horz => "horz", Vert => "vert", LtHorz => "ltHorz", LtVert => "ltVert", DkHorz => "dkHorz", DkVert => "dkVert", NarHorz => "narHorz", NarVert => "narVert", DashHorz => "dashHorz", DashVert => "dashVert", Cross => "cross", DnDiag => "dnDiag", UpDiag => "upDiag", LtDnDiag => "ltDnDiag", LtUpDiag => "ltUpDiag", DkDnDiag => "dkDnDiag", DkUpDiag => "dkUpDiag", WdDnDiag => "wdDnDiag", WdUpDiag => "wdUpDiag", DashDnDiag => "dashDnDiag", DashUpDiag => "dashUpDiag", DiagCross => "diagCross", SmCheck => "smCheck", LgCheck => "lgCheck", SmGrid => "smGrid", LgGrid => "lgGrid", DotGrid => "dotGrid", SmConfetti => "smConfetti", LgConfetti => "lgConfetti", HorzBrick => "horzBrick", DiagBrick => "diagBrick", SolidDmnd => "solidDmnd", OpenDmnd => "openDmnd", DotDmnd => "dotDmnd", Plaid => "plaid", Sphere => "sphere", Weave => "weave", Divot => "divot", Shingle => "shingle", Wave => "wave", Trellis => "trellis", ZigZag => "zigZag" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GroupFillProperties")]
pub struct GroupFillProperties {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum FillEffectChoiceChoice {
    #[ooxml(child = "a:noFill")]
    NoFill(Box<NoFillProperties>),
    #[ooxml(child = "a:solidFill")]
    SolidFill(Box<SolidColorFillProperties>),
    #[ooxml(child = "a:gradFill")]
    GradFill(Box<GradientFillProperties>),
    #[ooxml(child = "a:blipFill")]
    BlipFill(Box<BlipFillProperties>),
    #[ooxml(child = "a:pattFill")]
    PattFill(Box<PatternFillProperties>),
    #[ooxml(child = "a:grpFill")]
    GrpFill(Box<GroupFillProperties>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_FillOverlayEffect")]
pub struct FillOverlayEffect {
    #[ooxml(attr = "blend", required)]
    pub blend: Option<BlendMode>,
    #[ooxml(choice, required)]
    pub choice: Option<FillOverlayEffectChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum FillOverlayEffectChoiceChoice {
    #[ooxml(child = "a:noFill")]
    NoFill(Box<NoFillProperties>),
    #[ooxml(child = "a:solidFill")]
    SolidFill(Box<SolidColorFillProperties>),
    #[ooxml(child = "a:gradFill")]
    GradFill(Box<GradientFillProperties>),
    #[ooxml(child = "a:blipFill")]
    BlipFill(Box<BlipFillProperties>),
    #[ooxml(child = "a:pattFill")]
    PattFill(Box<PatternFillProperties>),
    #[ooxml(child = "a:grpFill")]
    GrpFill(Box<GroupFillProperties>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GlowEffect")]
pub struct GlowEffect {
    #[ooxml(attr = "rad")]
    pub rad: Option<units::Emu>,
    #[ooxml(choice, required)]
    pub choice: Option<GlowEffectChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
