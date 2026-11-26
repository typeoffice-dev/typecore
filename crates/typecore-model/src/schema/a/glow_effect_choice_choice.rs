//! Schema types `GlowEffectChoiceChoice` to `PenAlignment`.

use super::*;

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum GlowEffectChoiceChoice {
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
#[ooxml(ct = "a:CT_GrayscaleEffect")]
pub struct GrayscaleEffect {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_HSLEffect")]
pub struct HSLEffect {
    #[ooxml(attr = "hue")]
    pub hue: Option<units::Angle>,
    #[ooxml(attr = "sat")]
    pub sat: Option<units::Percent>,
    #[ooxml(attr = "lum")]
    pub lum: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_InnerShadowEffect")]
pub struct InnerShadowEffect {
    #[ooxml(attr = "blurRad")]
    pub blur_rad: Option<units::Emu>,
    #[ooxml(attr = "dist")]
    pub dist: Option<units::Emu>,
    #[ooxml(attr = "dir")]
    pub dir: Option<units::Angle>,
    #[ooxml(choice, required)]
    pub choice: Option<InnerShadowEffectChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum InnerShadowEffectChoiceChoice {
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
#[ooxml(ct = "a:CT_LuminanceEffect")]
pub struct LuminanceEffect {
    #[ooxml(attr = "bright")]
    pub bright: Option<units::Percent>,
    #[ooxml(attr = "contrast")]
    pub contrast: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_OuterShadowEffect")]
pub struct OuterShadowEffect {
    #[ooxml(attr = "blurRad")]
    pub blur_rad: Option<units::Emu>,
    #[ooxml(attr = "dist")]
    pub dist: Option<units::Emu>,
    #[ooxml(attr = "dir")]
    pub dir: Option<units::Angle>,
    #[ooxml(attr = "sx")]
    pub sx: Option<units::Percent>,
    #[ooxml(attr = "sy")]
    pub sy: Option<units::Percent>,
    #[ooxml(attr = "kx")]
    pub kx: Option<units::Angle>,
    #[ooxml(attr = "ky")]
    pub ky: Option<units::Angle>,
    #[ooxml(attr = "algn")]
    pub algn: Option<RectAlignment>,
    #[ooxml(attr = "rotWithShape")]
    pub rot_with_shape: Option<bool>,
    #[ooxml(choice, required)]
    pub choice: Option<OuterShadowEffectChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(RectAlignment, "a:ST_RectAlignment", { Tl => "tl", T => "t", Tr => "tr", L => "l", Ctr => "ctr", R => "r", Bl => "bl", B => "b", Br => "br" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum OuterShadowEffectChoiceChoice {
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
#[ooxml(ct = "a:CT_PresetShadowEffect")]
pub struct PresetShadowEffect {
    #[ooxml(attr = "prst", required)]
    pub prst: Option<PresetShadowVal>,
    #[ooxml(attr = "dist")]
    pub dist: Option<units::Emu>,
    #[ooxml(attr = "dir")]
    pub dir: Option<units::Angle>,
    #[ooxml(choice, required)]
    pub choice: Option<PresetShadowEffectChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(PresetShadowVal, "a:ST_PresetShadowVal", { Shdw1 => "shdw1", Shdw2 => "shdw2", Shdw3 => "shdw3", Shdw4 => "shdw4", Shdw5 => "shdw5", Shdw6 => "shdw6", Shdw7 => "shdw7", Shdw8 => "shdw8", Shdw9 => "shdw9", Shdw10 => "shdw10", Shdw11 => "shdw11", Shdw12 => "shdw12", Shdw13 => "shdw13", Shdw14 => "shdw14", Shdw15 => "shdw15", Shdw16 => "shdw16", Shdw17 => "shdw17", Shdw18 => "shdw18", Shdw19 => "shdw19", Shdw20 => "shdw20" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum PresetShadowEffectChoiceChoice {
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
#[ooxml(ct = "a:CT_ReflectionEffect")]
pub struct ReflectionEffect {
    #[ooxml(attr = "blurRad")]
    pub blur_rad: Option<units::Emu>,
    #[ooxml(attr = "stA")]
    pub st_a: Option<units::Percent>,
    #[ooxml(attr = "stPos")]
    pub st_pos: Option<units::Percent>,
    #[ooxml(attr = "endA")]
    pub end_a: Option<units::Percent>,
    #[ooxml(attr = "endPos")]
    pub end_pos: Option<units::Percent>,
    #[ooxml(attr = "dist")]
    pub dist: Option<units::Emu>,
    #[ooxml(attr = "dir")]
    pub dir: Option<units::Angle>,
    #[ooxml(attr = "fadeDir")]
    pub fade_dir: Option<units::Angle>,
    #[ooxml(attr = "sx")]
    pub sx: Option<units::Percent>,
    #[ooxml(attr = "sy")]
    pub sy: Option<units::Percent>,
    #[ooxml(attr = "kx")]
    pub kx: Option<units::Angle>,
    #[ooxml(attr = "ky")]
    pub ky: Option<units::Angle>,
    #[ooxml(attr = "algn")]
    pub algn: Option<RectAlignment>,
    #[ooxml(attr = "rotWithShape")]
    pub rot_with_shape: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_RelativeOffsetEffect")]
pub struct RelativeOffsetEffect {
    #[ooxml(attr = "tx")]
    pub tx: Option<units::Percent>,
    #[ooxml(attr = "ty")]
    pub ty: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_SoftEdgesEffect")]
pub struct SoftEdgesEffect {
    #[ooxml(attr = "rad", required)]
    pub rad: Option<units::Emu>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TintEffect")]
pub struct TintEffect {
    #[ooxml(attr = "hue")]
    pub hue: Option<units::Angle>,
    #[ooxml(attr = "amt")]
    pub amt: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TransformEffect")]
pub struct TransformEffect {
    #[ooxml(attr = "sx")]
    pub sx: Option<units::Percent>,
    #[ooxml(attr = "sy")]
    pub sy: Option<units::Percent>,
    #[ooxml(attr = "kx")]
    pub kx: Option<units::Angle>,
    #[ooxml(attr = "ky")]
    pub ky: Option<units::Angle>,
    #[ooxml(attr = "tx")]
    pub tx: Option<units::Emu>,
    #[ooxml(attr = "ty")]
    pub ty: Option<units::Emu>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum EffectContainerChoiceChoice {
    #[ooxml(child = "a:cont")]
    Cont(Box<EffectContainer>),
    #[ooxml(child = "a:effect")]
    Effect(Box<EffectReference>),
    #[ooxml(child = "a:alphaBiLevel")]
    AlphaBiLevel(Box<AlphaBiLevelEffect>),
    #[ooxml(child = "a:alphaCeiling")]
    AlphaCeiling(Box<AlphaCeilingEffect>),
    #[ooxml(child = "a:alphaFloor")]
    AlphaFloor(Box<AlphaFloorEffect>),
    #[ooxml(child = "a:alphaInv")]
    AlphaInv(Box<AlphaInverseEffect>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<AlphaModulateEffect>),
    #[ooxml(child = "a:alphaModFix")]
    AlphaModFix(Box<AlphaModulateFixedEffect>),
    #[ooxml(child = "a:alphaOutset")]
    AlphaOutset(Box<AlphaOutsetEffect>),
    #[ooxml(child = "a:alphaRepl")]
    AlphaRepl(Box<AlphaReplaceEffect>),
    #[ooxml(child = "a:biLevel")]
    BiLevel(Box<BiLevelEffect>),
    #[ooxml(child = "a:blend")]
    Blend(Box<BlendEffect>),
    #[ooxml(child = "a:blur")]
    Blur(Box<BlurEffect>),
    #[ooxml(child = "a:clrChange")]
    ClrChange(Box<ColorChangeEffect>),
    #[ooxml(child = "a:clrRepl")]
    ClrRepl(Box<ColorReplaceEffect>),
    #[ooxml(child = "a:duotone")]
    Duotone(Box<DuotoneEffect>),
    #[ooxml(child = "a:fill")]
    Fill(Box<FillEffect>),
    #[ooxml(child = "a:fillOverlay")]
    FillOverlay(Box<FillOverlayEffect>),
    #[ooxml(child = "a:glow")]
    Glow(Box<GlowEffect>),
    #[ooxml(child = "a:grayscl")]
    Grayscl(Box<GrayscaleEffect>),
    #[ooxml(child = "a:hsl")]
    Hsl(Box<HSLEffect>),
    #[ooxml(child = "a:innerShdw")]
    InnerShdw(Box<InnerShadowEffect>),
    #[ooxml(child = "a:lum")]
    Lum(Box<LuminanceEffect>),
    #[ooxml(child = "a:outerShdw")]
    OuterShdw(Box<OuterShadowEffect>),
    #[ooxml(child = "a:prstShdw")]
    PrstShdw(Box<PresetShadowEffect>),
    #[ooxml(child = "a:reflection")]
    Reflection(Box<ReflectionEffect>),
    #[ooxml(child = "a:relOff")]
    RelOff(Box<RelativeOffsetEffect>),
    #[ooxml(child = "a:softEdge")]
    SoftEdge(Box<SoftEdgesEffect>),
    #[ooxml(child = "a:tint")]
    Tint(Box<TintEffect>),
    #[ooxml(child = "a:xfrm")]
    Xfrm(Box<TransformEffect>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum BlipChoiceChoice {
    #[ooxml(child = "a:alphaBiLevel")]
    AlphaBiLevel(Box<AlphaBiLevelEffect>),
    #[ooxml(child = "a:alphaCeiling")]
    AlphaCeiling(Box<AlphaCeilingEffect>),
    #[ooxml(child = "a:alphaFloor")]
    AlphaFloor(Box<AlphaFloorEffect>),
    #[ooxml(child = "a:alphaInv")]
    AlphaInv(Box<AlphaInverseEffect>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<AlphaModulateEffect>),
    #[ooxml(child = "a:alphaModFix")]
    AlphaModFix(Box<AlphaModulateFixedEffect>),
    #[ooxml(child = "a:alphaRepl")]
    AlphaRepl(Box<AlphaReplaceEffect>),
    #[ooxml(child = "a:biLevel")]
    BiLevel(Box<BiLevelEffect>),
    #[ooxml(child = "a:blur")]
    Blur(Box<BlurEffect>),
    #[ooxml(child = "a:clrChange")]
    ClrChange(Box<ColorChangeEffect>),
    #[ooxml(child = "a:clrRepl")]
    ClrRepl(Box<ColorReplaceEffect>),
    #[ooxml(child = "a:duotone")]
    Duotone(Box<DuotoneEffect>),
    #[ooxml(child = "a:fillOverlay")]
    FillOverlay(Box<FillOverlayEffect>),
    #[ooxml(child = "a:grayscl")]
    Grayscl(Box<GrayscaleEffect>),
    #[ooxml(child = "a:hsl")]
    Hsl(Box<HSLEffect>),
    #[ooxml(child = "a:lum")]
    Lum(Box<LuminanceEffect>),
    #[ooxml(child = "a:tint")]
    Tint(Box<TintEffect>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_BlipExtensionList")]
pub struct BlipExtensionList {
    #[ooxml(child = "a:ext")]
    pub ext: Vec<BlipExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_BlipExtension")]
pub struct BlipExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "a14:imgProps")]
    pub img_props: Option<Box<a14::Photo>>,
    #[ooxml(child = "a14:useLocalDpi")]
    pub use_local_dpi: Option<Box<a14::UseLocalDpi>>,
    #[ooxml(child = "asvg:svgBlip")]
    pub svg_blip: Option<Box<asvg::SVGBlip>>,
    #[ooxml(child = "a1611:picAttrSrcUrl")]
    pub pic_attr_src_url: Option<Box<a1611::PictureAttributionSourceURL>>,
    #[ooxml(child = "aoe:oembedShared")]
    pub oembed_shared: Option<Box<aoe::OEmbedShared>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TileInfoProperties")]
pub struct TileInfoProperties {
    #[ooxml(attr = "tx")]
    pub tx: Option<units::Emu>,
    #[ooxml(attr = "ty")]
    pub ty: Option<units::Emu>,
    #[ooxml(attr = "sx")]
    pub sx: Option<units::Percent>,
    #[ooxml(attr = "sy")]
    pub sy: Option<units::Percent>,
    #[ooxml(attr = "flip")]
    pub flip: Option<TileFlipMode>,
    #[ooxml(attr = "algn")]
    pub algn: Option<RectAlignment>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_StretchInfoProperties")]
pub struct StretchInfoProperties {
    #[ooxml(child = "a:fillRect")]
    pub fill_rect: Option<Box<RelativeRect>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum BlipFillPropertiesChoiceChoice {
    #[ooxml(child = "a:tile")]
    Tile(Box<TileInfoProperties>),
    #[ooxml(child = "a:stretch")]
    Stretch(Box<StretchInfoProperties>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ChartShapePropertiesChoice2Choice {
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
    /// A chart's `c:spPr` is `a:CT_ShapeProperties` in the XSD, whose fill choice
    /// holds `a:grpFill`; the Open XML SDK leaves it out.
    #[ooxml(child = "a:grpFill")]
    GrpFill(Box<GroupFillProperties>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_LineProperties")]
pub struct LineProperties {
    #[ooxml(attr = "w")]
    pub w: Option<units::Emu>,
    #[ooxml(attr = "cap")]
    pub cap: Option<LineCap>,
    #[ooxml(attr = "cmpd")]
    pub cmpd: Option<CompoundLine>,
    #[ooxml(attr = "algn")]
    pub algn: Option<PenAlignment>,
    #[ooxml(choice)]
    pub choice: Option<LinePropertiesChoiceChoice>,
    #[ooxml(choice)]
    pub choice_2: Option<LinePropertiesChoice2Choice>,
    #[ooxml(choice)]
    pub choice_3: Option<LinePropertiesChoice3Choice>,
    #[ooxml(child = "a:headEnd")]
    pub head_end: Option<Box<LineEndProperties>>,
    #[ooxml(child = "a:tailEnd")]
    pub tail_end: Option<Box<LineEndProperties>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<LinePropertiesExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(LineCap, "a:ST_LineCap", { Rnd => "rnd", Sq => "sq", Flat => "flat" });

slideglance_ooxml::token_enum!(CompoundLine, "a:ST_CompoundLine", { Sng => "sng", Dbl => "dbl", ThickThin => "thickThin", ThinThick => "thinThick", Tri => "tri" });

slideglance_ooxml::token_enum!(PenAlignment, "a:ST_PenAlignment", { Ctr => "ctr", In => "in" });
