//! Schema types `EmbeddedWAVAudioFile` to `EffectStyleItem`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_EmbeddedWAVAudioFile")]
pub struct EmbeddedWAVAudioFile {
    #[ooxml(attr = "r:embed", required)]
    pub r_embed: Option<String>,
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(attr = "builtIn")]
    pub built_in: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_HyperlinkExtensionList")]
pub struct HyperlinkExtensionList {
    #[ooxml(child = "a:ext")]
    pub ext: Vec<HyperlinkExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_HyperlinkExtension")]
pub struct HyperlinkExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "ahyp:hlinkClr")]
    pub hlink_clr: Option<Box<ahyp::HyperlinkColor>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextParagraph")]
pub struct TextParagraph {
    #[ooxml(child = "a:pPr")]
    pub p_pr: Option<Box<TextParagraphProperties>>,
    #[ooxml(choice)]
    pub choice: Vec<TextParagraphChoiceChoice>,
    #[ooxml(child = "a:endParaRPr")]
    pub end_para_r_pr: Option<Box<TextCharacterProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_RegularTextRun")]
pub struct RegularTextRun {
    #[ooxml(child = "a:rPr")]
    pub r_pr: Option<Box<TextCharacterProperties>>,
    #[ooxml(child = "a:t", simple, required)]
    pub t: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextLineBreak")]
pub struct TextLineBreak {
    #[ooxml(child = "a:rPr")]
    pub r_pr: Option<Box<TextCharacterProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextField")]
pub struct TextField {
    #[ooxml(attr = "id", required)]
    pub id: Option<String>,
    #[ooxml(attr = "type")]
    pub type_: Option<String>,
    #[ooxml(child = "a:rPr")]
    pub r_pr: Option<Box<TextCharacterProperties>>,
    #[ooxml(child = "a:pPr")]
    pub p_pr: Option<Box<TextParagraphProperties>>,
    #[ooxml(child = "a:t", simple)]
    pub t: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextParagraphChoiceChoice {
    #[ooxml(child = "a:r")]
    R(Box<RegularTextRun>),
    #[ooxml(child = "a:br")]
    Br(Box<TextLineBreak>),
    #[ooxml(child = "a:fld")]
    Fld(Box<TextField>),
    #[ooxml(child = "a14:m")]
    M(Box<a14::TextMath>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ShapeProperties")]
pub struct ShapeProperties {
    #[ooxml(attr = "bwMode")]
    pub bw_mode: Option<BlackWhiteMode>,
    #[ooxml(child = "a:xfrm")]
    pub xfrm: Option<Box<Transform2D>>,
    #[ooxml(choice)]
    pub choice: Option<ShapePropertiesChoiceChoice>,
    #[ooxml(choice)]
    pub choice_2: Option<ShapePropertiesChoice2Choice>,
    #[ooxml(child = "a:ln")]
    pub ln: Option<Box<LineProperties>>,
    #[ooxml(choice)]
    pub choice_3: Option<ShapePropertiesChoice3Choice>,
    #[ooxml(child = "a:scene3d")]
    pub scene3d: Option<Box<Scene3D>>,
    #[ooxml(child = "a:sp3d")]
    pub sp3d: Option<Box<Shape3D>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<ShapePropertiesExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ShapePropertiesChoiceChoice {
    #[ooxml(child = "a:custGeom")]
    CustGeom(Box<CustomGeometry2D>),
    #[ooxml(child = "a:prstGeom")]
    PrstGeom(Box<PresetGeometry2D>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ShapePropertiesChoice2Choice {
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

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ShapePropertiesChoice3Choice {
    #[ooxml(child = "a:effectLst")]
    EffectLst(Box<EffectList>),
    #[ooxml(child = "a:effectDag")]
    EffectDag(Box<EffectContainer>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ShapePropertiesExtensionList")]
pub struct ShapePropertiesExtensionList {
    #[ooxml(child = "a:ext")]
    pub ext: Vec<ShapePropertiesExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ShapePropertiesExtension")]
pub struct ShapePropertiesExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "a14:hiddenFill")]
    pub hidden_fill: Option<Box<FillProperties>>,
    #[ooxml(child = "a14:hiddenLine")]
    pub hidden_line: Option<Box<LineProperties>>,
    #[ooxml(child = "a14:hiddenEffects")]
    pub hidden_effects: Option<Box<EffectProperties>>,
    #[ooxml(child = "a14:hiddenScene3d")]
    pub hidden_scene3d: Option<Box<Scene3D>>,
    #[ooxml(child = "a14:hiddenSp3d")]
    pub hidden_sp3d: Option<Box<Shape3D>>,
    #[ooxml(child = "a14:shadowObscured")]
    pub shadow_obscured: Option<Box<a14::ShadowObscured>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_FillProperties")]
pub struct FillProperties {
    #[ooxml(choice, required)]
    pub choice: Option<FillPropertiesChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum FillPropertiesChoiceChoice {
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
#[ooxml(ct = "a:CT_EffectProperties")]
pub struct EffectProperties {
    #[ooxml(choice, required)]
    pub choice: Option<EffectPropertiesChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum EffectPropertiesChoiceChoice {
    #[ooxml(child = "a:effectLst")]
    EffectLst(Box<EffectList>),
    #[ooxml(child = "a:effectDag")]
    EffectDag(Box<EffectContainer>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GraphicalObject")]
pub struct GraphicalObject {
    #[ooxml(child = "a:graphicData", required)]
    pub graphic_data: Option<Box<GraphicalObjectData>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GraphicalObjectData")]
pub struct GraphicalObjectData {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(choice)]
    pub content: Vec<GraphicalObjectDataContentChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_OfficeStyleSheet")]
pub struct OfficeStyleSheet {
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(attr = "thm15:id")]
    pub id: Option<String>,
    #[ooxml(child = "a:themeElements", required)]
    pub theme_elements: Option<Box<BaseStyles>>,
    #[ooxml(child = "a:objectDefaults")]
    pub object_defaults: Option<Box<ObjectStyleDefaults>>,
    #[ooxml(child = "a:extraClrSchemeLst")]
    pub extra_clr_scheme_lst: Option<Box<ColorSchemeList>>,
    #[ooxml(child = "a:custClrLst")]
    pub cust_clr_lst: Option<Box<CustomColorList>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeStyleSheetExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_BaseStyles")]
pub struct BaseStyles {
    #[ooxml(child = "a:clrScheme", required)]
    pub clr_scheme: Option<Box<ColorScheme>>,
    #[ooxml(child = "a:fontScheme", required)]
    pub font_scheme: Option<Box<FontScheme>>,
    #[ooxml(child = "a:fmtScheme", required)]
    pub fmt_scheme: Option<Box<StyleMatrix>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ColorScheme")]
pub struct ColorScheme {
    #[ooxml(attr = "name", required)]
    pub name: Option<String>,
    #[ooxml(child = "a:dk1", required)]
    pub dk1: Option<Box<Color2>>,
    #[ooxml(child = "a:lt1", required)]
    pub lt1: Option<Box<Color2>>,
    #[ooxml(child = "a:dk2", required)]
    pub dk2: Option<Box<Color2>>,
    #[ooxml(child = "a:lt2", required)]
    pub lt2: Option<Box<Color2>>,
    #[ooxml(child = "a:accent1", required)]
    pub accent1: Option<Box<Color2>>,
    #[ooxml(child = "a:accent2", required)]
    pub accent2: Option<Box<Color2>>,
    #[ooxml(child = "a:accent3", required)]
    pub accent3: Option<Box<Color2>>,
    #[ooxml(child = "a:accent4", required)]
    pub accent4: Option<Box<Color2>>,
    #[ooxml(child = "a:accent5", required)]
    pub accent5: Option<Box<Color2>>,
    #[ooxml(child = "a:accent6", required)]
    pub accent6: Option<Box<Color2>>,
    #[ooxml(child = "a:hlink", required)]
    pub hlink: Option<Box<Color2>>,
    #[ooxml(child = "a:folHlink", required)]
    pub fol_hlink: Option<Box<Color2>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Color2")]
pub struct Color2 {
    #[ooxml(choice, required)]
    pub choice: Option<Color2ChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum Color2ChoiceChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<SystemColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<PresetColor>),
    /// The XSD gives a scheme color (`a:CT_Color`) every choice of
    /// `EG_ColorChoice`; the Open XML SDK leaves `a:schemeClr` out.
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<SchemeColor>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_FontScheme")]
pub struct FontScheme {
    #[ooxml(attr = "name", required)]
    pub name: Option<String>,
    #[ooxml(child = "a:majorFont", required)]
    pub major_font: Option<Box<FontCollection>>,
    #[ooxml(child = "a:minorFont", required)]
    pub minor_font: Option<Box<FontCollection>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_FontCollection")]
pub struct FontCollection {
    #[ooxml(child = "a:latin", required)]
    pub latin: Option<Box<TextFont>>,
    #[ooxml(child = "a:ea", required)]
    pub ea: Option<Box<TextFont>>,
    #[ooxml(child = "a:cs", required)]
    pub cs: Option<Box<TextFont>>,
    #[ooxml(child = "a:font")]
    pub font: Vec<SupplementalFont>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_SupplementalFont")]
pub struct SupplementalFont {
    #[ooxml(attr = "script", required)]
    pub script: Option<String>,
    #[ooxml(attr = "typeface", required)]
    pub typeface: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_StyleMatrix")]
pub struct StyleMatrix {
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(child = "a:fillStyleLst", required)]
    pub fill_style_lst: Option<Box<FillStyleList>>,
    #[ooxml(child = "a:lnStyleLst", required)]
    pub ln_style_lst: Option<Box<LineStyleList>>,
    #[ooxml(child = "a:effectStyleLst", required)]
    pub effect_style_lst: Option<Box<EffectStyleList>>,
    #[ooxml(child = "a:bgFillStyleLst", required)]
    pub bg_fill_style_lst: Option<Box<BackgroundFillStyleList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_FillStyleList")]
pub struct FillStyleList {
    #[ooxml(choice, required)]
    pub choice: Vec<FillStyleListChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum FillStyleListChoiceChoice {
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
#[ooxml(ct = "a:CT_LineStyleList")]
pub struct LineStyleList {
    #[ooxml(child = "a:ln", required)]
    pub ln: Vec<LineProperties>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_EffectStyleList")]
pub struct EffectStyleList {
    #[ooxml(child = "a:effectStyle", required)]
    pub effect_style: Vec<EffectStyleItem>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_EffectStyleItem")]
pub struct EffectStyleItem {
    #[ooxml(choice, required)]
    pub choice: Option<EffectStyleItemChoiceChoice>,
    #[ooxml(child = "a:scene3d")]
    pub scene3d: Option<Box<Scene3D>>,
    #[ooxml(child = "a:sp3d")]
    pub sp3d: Option<Box<Shape3D>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
