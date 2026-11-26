//! Schema types `LinePropertiesChoiceChoice` to `TextBodyPropertiesChoice2Choice`.

use super::*;

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum LinePropertiesChoiceChoice {
    #[ooxml(child = "a:noFill")]
    NoFill(Box<NoFillProperties>),
    #[ooxml(child = "a:solidFill")]
    SolidFill(Box<SolidColorFillProperties>),
    #[ooxml(child = "a:gradFill")]
    GradFill(Box<GradientFillProperties>),
    #[ooxml(child = "a:pattFill")]
    PattFill(Box<PatternFillProperties>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PresetLineDashProperties")]
pub struct PresetLineDashProperties {
    #[ooxml(attr = "val")]
    pub val: Option<PresetLineDashVal>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(PresetLineDashVal, "a:ST_PresetLineDashVal", { Solid => "solid", Dot => "dot", Dash => "dash", LgDash => "lgDash", DashDot => "dashDot", LgDashDot => "lgDashDot", LgDashDotDot => "lgDashDotDot", SysDash => "sysDash", SysDot => "sysDot", SysDashDot => "sysDashDot", SysDashDotDot => "sysDashDotDot" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_DashStopList")]
pub struct DashStopList {
    #[ooxml(child = "a:ds")]
    pub ds: Vec<DashStop>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_DashStop")]
pub struct DashStop {
    #[ooxml(attr = "d", required)]
    pub d: Option<units::Percent>,
    #[ooxml(attr = "sp", required)]
    pub sp: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum LinePropertiesChoice2Choice {
    #[ooxml(child = "a:prstDash")]
    PrstDash(Box<PresetLineDashProperties>),
    #[ooxml(child = "a:custDash")]
    CustDash(Box<DashStopList>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_LineJoinRound")]
pub struct LineJoinRound {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_LineJoinBevel")]
pub struct LineJoinBevel {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_LineJoinMiterProperties")]
pub struct LineJoinMiterProperties {
    #[ooxml(attr = "lim")]
    pub lim: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum LinePropertiesChoice3Choice {
    #[ooxml(child = "a:round")]
    Round(Box<LineJoinRound>),
    #[ooxml(child = "a:bevel")]
    Bevel(Box<LineJoinBevel>),
    #[ooxml(child = "a:miter")]
    Miter(Box<LineJoinMiterProperties>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_LineEndProperties")]
pub struct LineEndProperties {
    #[ooxml(attr = "type")]
    pub type_: Option<LineEndType>,
    #[ooxml(attr = "w")]
    pub w: Option<LineEndWidth>,
    #[ooxml(attr = "len")]
    pub len: Option<LineEndLength>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(LineEndType, "a:ST_LineEndType", { None => "none", Triangle => "triangle", Stealth => "stealth", Diamond => "diamond", Oval => "oval", Arrow => "arrow" });

slideglance_ooxml::token_enum!(LineEndWidth, "a:ST_LineEndWidth", { Sm => "sm", Med => "med", Lg => "lg" });

slideglance_ooxml::token_enum!(LineEndLength, "a:ST_LineEndLength", { Sm => "sm", Med => "med", Lg => "lg" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_LinePropertiesExtensionList")]
pub struct LinePropertiesExtensionList {
    #[ooxml(child = "a:ext")]
    pub ext: Vec<LinePropertiesExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_LinePropertiesExtension")]
pub struct LinePropertiesExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "ask:lineSketchStyleProps")]
    pub line_sketch_style_props: Option<Box<ask::LineSketchStyleProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_EffectList")]
pub struct EffectList {
    #[ooxml(child = "a:blur")]
    pub blur: Option<Box<BlurEffect>>,
    #[ooxml(child = "a:fillOverlay")]
    pub fill_overlay: Option<Box<FillOverlayEffect>>,
    #[ooxml(child = "a:glow")]
    pub glow: Option<Box<GlowEffect>>,
    #[ooxml(child = "a:innerShdw")]
    pub inner_shdw: Option<Box<InnerShadowEffect>>,
    #[ooxml(child = "a:outerShdw")]
    pub outer_shdw: Option<Box<OuterShadowEffect>>,
    #[ooxml(child = "a:prstShdw")]
    pub prst_shdw: Option<Box<PresetShadowEffect>>,
    #[ooxml(child = "a:reflection")]
    pub reflection: Option<Box<ReflectionEffect>>,
    #[ooxml(child = "a:softEdge")]
    pub soft_edge: Option<Box<SoftEdgesEffect>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ChartShapePropertiesChoice3Choice {
    #[ooxml(child = "a:effectLst")]
    EffectLst(Box<EffectList>),
    #[ooxml(child = "a:effectDag")]
    EffectDag(Box<EffectContainer>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Scene3D")]
pub struct Scene3D {
    #[ooxml(child = "a:camera", required)]
    pub camera: Option<Box<Camera>>,
    #[ooxml(child = "a:lightRig", required)]
    pub light_rig: Option<Box<LightRig>>,
    #[ooxml(child = "a:backdrop")]
    pub backdrop: Option<Box<Backdrop>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Camera")]
pub struct Camera {
    #[ooxml(attr = "prst", required)]
    pub prst: Option<PresetCameraType>,
    #[ooxml(attr = "fov")]
    pub fov: Option<units::Angle>,
    #[ooxml(attr = "zoom")]
    pub zoom: Option<units::Percent>,
    #[ooxml(child = "a:rot")]
    pub rot: Option<Box<SphereCoords>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(PresetCameraType, "a:ST_PresetCameraType", { LegacyObliqueTopLeft => "legacyObliqueTopLeft", LegacyObliqueTop => "legacyObliqueTop", LegacyObliqueTopRight => "legacyObliqueTopRight", LegacyObliqueLeft => "legacyObliqueLeft", LegacyObliqueFront => "legacyObliqueFront", LegacyObliqueRight => "legacyObliqueRight", LegacyObliqueBottomLeft => "legacyObliqueBottomLeft", LegacyObliqueBottom => "legacyObliqueBottom", LegacyObliqueBottomRight => "legacyObliqueBottomRight", LegacyPerspectiveTopLeft => "legacyPerspectiveTopLeft", LegacyPerspectiveTop => "legacyPerspectiveTop", LegacyPerspectiveTopRight => "legacyPerspectiveTopRight", LegacyPerspectiveLeft => "legacyPerspectiveLeft", LegacyPerspectiveFront => "legacyPerspectiveFront", LegacyPerspectiveRight => "legacyPerspectiveRight", LegacyPerspectiveBottomLeft => "legacyPerspectiveBottomLeft", LegacyPerspectiveBottom => "legacyPerspectiveBottom", LegacyPerspectiveBottomRight => "legacyPerspectiveBottomRight", OrthographicFront => "orthographicFront", IsometricTopUp => "isometricTopUp", IsometricTopDown => "isometricTopDown", IsometricBottomUp => "isometricBottomUp", IsometricBottomDown => "isometricBottomDown", IsometricLeftUp => "isometricLeftUp", IsometricLeftDown => "isometricLeftDown", IsometricRightUp => "isometricRightUp", IsometricRightDown => "isometricRightDown", IsometricOffAxis1Left => "isometricOffAxis1Left", IsometricOffAxis1Right => "isometricOffAxis1Right", IsometricOffAxis1Top => "isometricOffAxis1Top", IsometricOffAxis2Left => "isometricOffAxis2Left", IsometricOffAxis2Right => "isometricOffAxis2Right", IsometricOffAxis2Top => "isometricOffAxis2Top", IsometricOffAxis3Left => "isometricOffAxis3Left", IsometricOffAxis3Right => "isometricOffAxis3Right", IsometricOffAxis3Bottom => "isometricOffAxis3Bottom", IsometricOffAxis4Left => "isometricOffAxis4Left", IsometricOffAxis4Right => "isometricOffAxis4Right", IsometricOffAxis4Bottom => "isometricOffAxis4Bottom", ObliqueTopLeft => "obliqueTopLeft", ObliqueTop => "obliqueTop", ObliqueTopRight => "obliqueTopRight", ObliqueLeft => "obliqueLeft", ObliqueRight => "obliqueRight", ObliqueBottomLeft => "obliqueBottomLeft", ObliqueBottom => "obliqueBottom", ObliqueBottomRight => "obliqueBottomRight", PerspectiveFront => "perspectiveFront", PerspectiveLeft => "perspectiveLeft", PerspectiveRight => "perspectiveRight", PerspectiveAbove => "perspectiveAbove", PerspectiveBelow => "perspectiveBelow", PerspectiveAboveLeftFacing => "perspectiveAboveLeftFacing", PerspectiveAboveRightFacing => "perspectiveAboveRightFacing", PerspectiveContrastingLeftFacing => "perspectiveContrastingLeftFacing", PerspectiveContrastingRightFacing => "perspectiveContrastingRightFacing", PerspectiveHeroicLeftFacing => "perspectiveHeroicLeftFacing", PerspectiveHeroicRightFacing => "perspectiveHeroicRightFacing", PerspectiveHeroicExtremeLeftFacing => "perspectiveHeroicExtremeLeftFacing", PerspectiveHeroicExtremeRightFacing => "perspectiveHeroicExtremeRightFacing", PerspectiveRelaxed => "perspectiveRelaxed", PerspectiveRelaxedModerately => "perspectiveRelaxedModerately" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_SphereCoords")]
pub struct SphereCoords {
    #[ooxml(attr = "lat", required)]
    pub lat: Option<units::Angle>,
    #[ooxml(attr = "lon", required)]
    pub lon: Option<units::Angle>,
    #[ooxml(attr = "rev", required)]
    pub rev: Option<units::Angle>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_LightRig")]
pub struct LightRig {
    #[ooxml(attr = "rig", required)]
    pub rig: Option<LightRigType>,
    #[ooxml(attr = "dir", required)]
    pub dir: Option<LightRigDirection>,
    #[ooxml(child = "a:rot")]
    pub rot: Option<Box<SphereCoords>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(LightRigType, "a:ST_LightRigType", { LegacyFlat1 => "legacyFlat1", LegacyFlat2 => "legacyFlat2", LegacyFlat3 => "legacyFlat3", LegacyFlat4 => "legacyFlat4", LegacyNormal1 => "legacyNormal1", LegacyNormal2 => "legacyNormal2", LegacyNormal3 => "legacyNormal3", LegacyNormal4 => "legacyNormal4", LegacyHarsh1 => "legacyHarsh1", LegacyHarsh2 => "legacyHarsh2", LegacyHarsh3 => "legacyHarsh3", LegacyHarsh4 => "legacyHarsh4", ThreePt => "threePt", Balanced => "balanced", Soft => "soft", Harsh => "harsh", Flood => "flood", Contrasting => "contrasting", Morning => "morning", Sunrise => "sunrise", Sunset => "sunset", Chilly => "chilly", Freezing => "freezing", Flat => "flat", TwoPt => "twoPt", Glow => "glow", BrightRoom => "brightRoom" });

slideglance_ooxml::token_enum!(LightRigDirection, "a:ST_LightRigDirection", { Tl => "tl", T => "t", Tr => "tr", L => "l", R => "r", Bl => "bl", B => "b", Br => "br" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Backdrop")]
pub struct Backdrop {
    #[ooxml(child = "a:anchor", required)]
    pub anchor: Option<Box<Point3D>>,
    #[ooxml(child = "a:norm", required)]
    pub norm: Option<Box<Vector3D>>,
    #[ooxml(child = "a:up", required)]
    pub up: Option<Box<Vector3D>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Point3D")]
pub struct Point3D {
    #[ooxml(attr = "x", required)]
    pub x: Option<units::Emu>,
    #[ooxml(attr = "y", required)]
    pub y: Option<units::Emu>,
    #[ooxml(attr = "z", required)]
    pub z: Option<units::Emu>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Vector3D")]
pub struct Vector3D {
    #[ooxml(attr = "dx", required)]
    pub dx: Option<units::Emu>,
    #[ooxml(attr = "dy", required)]
    pub dy: Option<units::Emu>,
    #[ooxml(attr = "dz", required)]
    pub dz: Option<units::Emu>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Shape3D")]
pub struct Shape3D {
    #[ooxml(attr = "z")]
    pub z: Option<units::Emu>,
    #[ooxml(attr = "extrusionH")]
    pub extrusion_h: Option<units::Emu>,
    #[ooxml(attr = "contourW")]
    pub contour_w: Option<units::Emu>,
    #[ooxml(attr = "prstMaterial")]
    pub prst_material: Option<PresetMaterialType>,
    #[ooxml(child = "a:bevelT")]
    pub bevel_t: Option<Box<Bevel>>,
    #[ooxml(child = "a:bevelB")]
    pub bevel_b: Option<Box<Bevel>>,
    #[ooxml(child = "a:extrusionClr")]
    pub extrusion_clr: Option<Box<Color>>,
    #[ooxml(child = "a:contourClr")]
    pub contour_clr: Option<Box<Color>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(PresetMaterialType, "a:ST_PresetMaterialType", { LegacyMatte => "legacyMatte", LegacyPlastic => "legacyPlastic", LegacyMetal => "legacyMetal", LegacyWireframe => "legacyWireframe", Matte => "matte", Plastic => "plastic", Metal => "metal", WarmMatte => "warmMatte", TranslucentPowder => "translucentPowder", Powder => "powder", DkEdge => "dkEdge", SoftEdge => "softEdge", Clear => "clear", Flat => "flat", Softmetal => "softmetal" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Bevel")]
pub struct Bevel {
    #[ooxml(attr = "w")]
    pub w: Option<units::Emu>,
    #[ooxml(attr = "h")]
    pub h: Option<units::Emu>,
    #[ooxml(attr = "prst")]
    pub prst: Option<BevelPresetType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(BevelPresetType, "a:ST_BevelPresetType", { RelaxedInset => "relaxedInset", Circle => "circle", Slope => "slope", Cross => "cross", Angle => "angle", SoftRound => "softRound", Convex => "convex", CoolSlant => "coolSlant", Divot => "divot", Riblet => "riblet", HardEdge => "hardEdge", ArtDeco => "artDeco" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextBody")]
pub struct TextBody {
    #[ooxml(child = "a:bodyPr", required)]
    pub body_pr: Option<Box<TextBodyProperties>>,
    #[ooxml(child = "a:lstStyle")]
    pub lst_style: Option<Box<TextListStyle>>,
    #[ooxml(child = "a:p", required)]
    pub p: Vec<TextParagraph>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextBodyProperties")]
pub struct TextBodyProperties {
    #[ooxml(attr = "rot")]
    pub rot: Option<units::Angle>,
    #[ooxml(attr = "spcFirstLastPara")]
    pub spc_first_last_para: Option<bool>,
    #[ooxml(attr = "vertOverflow")]
    pub vert_overflow: Option<TextVertOverflowType>,
    #[ooxml(attr = "horzOverflow")]
    pub horz_overflow: Option<TextHorzOverflowType>,
    #[ooxml(attr = "vert")]
    pub vert: Option<TextVerticalType>,
    #[ooxml(attr = "wrap")]
    pub wrap: Option<TextWrappingType>,
    #[ooxml(attr = "lIns")]
    pub l_ins: Option<units::Emu>,
    #[ooxml(attr = "tIns")]
    pub t_ins: Option<units::Emu>,
    #[ooxml(attr = "rIns")]
    pub r_ins: Option<units::Emu>,
    #[ooxml(attr = "bIns")]
    pub b_ins: Option<units::Emu>,
    #[ooxml(attr = "numCol")]
    pub num_col: Option<i64>,
    #[ooxml(attr = "spcCol")]
    pub spc_col: Option<units::Emu>,
    #[ooxml(attr = "rtlCol")]
    pub rtl_col: Option<bool>,
    #[ooxml(attr = "fromWordArt")]
    pub from_word_art: Option<bool>,
    #[ooxml(attr = "anchor")]
    pub anchor: Option<TextAnchoringType>,
    #[ooxml(attr = "anchorCtr")]
    pub anchor_ctr: Option<bool>,
    #[ooxml(attr = "forceAA")]
    pub force_aa: Option<bool>,
    #[ooxml(attr = "upright")]
    pub upright: Option<bool>,
    #[ooxml(attr = "compatLnSpc")]
    pub compat_ln_spc: Option<bool>,
    #[ooxml(child = "a:prstTxWarp")]
    pub prst_tx_warp: Option<Box<PresetTextShape>>,
    #[ooxml(choice)]
    pub choice: Option<TextBodyPropertiesChoiceChoice>,
    #[ooxml(child = "a:scene3d")]
    pub scene3d: Option<Box<Scene3D>>,
    #[ooxml(choice)]
    pub choice_2: Option<TextBodyPropertiesChoice2Choice>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(TextVertOverflowType, "a:ST_TextVertOverflowType", { Overflow => "overflow", Ellipsis => "ellipsis", Clip => "clip" });

slideglance_ooxml::token_enum!(TextHorzOverflowType, "a:ST_TextHorzOverflowType", { Overflow => "overflow", Clip => "clip" });

slideglance_ooxml::token_enum!(TextVerticalType, "a:ST_TextVerticalType", { Horz => "horz", Vert => "vert", Vert270 => "vert270", WordArtVert => "wordArtVert", EaVert => "eaVert", MongolianVert => "mongolianVert", WordArtVertRtl => "wordArtVertRtl" });

slideglance_ooxml::token_enum!(TextWrappingType, "a:ST_TextWrappingType", { None => "none", Square => "square" });

slideglance_ooxml::token_enum!(TextAnchoringType, "a:ST_TextAnchoringType", { T => "t", Ctr => "ctr", B => "b", Just => "just", Dist => "dist" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PresetTextShape")]
pub struct PresetTextShape {
    #[ooxml(attr = "prst", required)]
    pub prst: Option<TextShapeType>,
    #[ooxml(child = "a:avLst")]
    pub av_lst: Option<Box<GeomGuideList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(TextShapeType, "a:ST_TextShapeType", { TextNoShape => "textNoShape", TextPlain => "textPlain", TextStop => "textStop", TextTriangle => "textTriangle", TextTriangleInverted => "textTriangleInverted", TextChevron => "textChevron", TextChevronInverted => "textChevronInverted", TextRingInside => "textRingInside", TextRingOutside => "textRingOutside", TextArchUp => "textArchUp", TextArchDown => "textArchDown", TextCircle => "textCircle", TextButton => "textButton", TextArchUpPour => "textArchUpPour", TextArchDownPour => "textArchDownPour", TextCirclePour => "textCirclePour", TextButtonPour => "textButtonPour", TextCurveUp => "textCurveUp", TextCurveDown => "textCurveDown", TextCanUp => "textCanUp", TextCanDown => "textCanDown", TextWave1 => "textWave1", TextWave2 => "textWave2", TextDoubleWave1 => "textDoubleWave1", TextWave4 => "textWave4", TextInflate => "textInflate", TextDeflate => "textDeflate", TextInflateBottom => "textInflateBottom", TextDeflateBottom => "textDeflateBottom", TextInflateTop => "textInflateTop", TextDeflateTop => "textDeflateTop", TextDeflateInflate => "textDeflateInflate", TextDeflateInflateDeflate => "textDeflateInflateDeflate", TextFadeRight => "textFadeRight", TextFadeLeft => "textFadeLeft", TextFadeUp => "textFadeUp", TextFadeDown => "textFadeDown", TextSlantUp => "textSlantUp", TextSlantDown => "textSlantDown", TextCascadeUp => "textCascadeUp", TextCascadeDown => "textCascadeDown" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextNoAutofit")]
pub struct TextNoAutofit {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextNormalAutofit")]
pub struct TextNormalAutofit {
    #[ooxml(attr = "fontScale")]
    pub font_scale: Option<units::Percent>,
    #[ooxml(attr = "lnSpcReduction")]
    pub ln_spc_reduction: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextShapeAutofit")]
pub struct TextShapeAutofit {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextBodyPropertiesChoiceChoice {
    #[ooxml(child = "a:noAutofit")]
    NoAutofit(Box<TextNoAutofit>),
    #[ooxml(child = "a:normAutofit")]
    NormAutofit(Box<TextNormalAutofit>),
    #[ooxml(child = "a:spAutoFit")]
    SpAutoFit(Box<TextShapeAutofit>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_FlatText")]
pub struct FlatText {
    #[ooxml(attr = "z")]
    pub z: Option<units::Emu>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextBodyPropertiesChoice2Choice {
    #[ooxml(child = "a:sp3d")]
    Sp3d(Box<Shape3D>),
    #[ooxml(child = "a:flatTx")]
    FlatTx(Box<FlatText>),
}
