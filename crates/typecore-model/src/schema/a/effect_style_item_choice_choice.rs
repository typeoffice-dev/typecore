//! Schema types `EffectStyleItemChoiceChoice` to `TableStyleTextStyleChoice2Choice`.

use super::*;

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum EffectStyleItemChoiceChoice {
    #[ooxml(child = "a:effectLst")]
    EffectLst(Box<EffectList>),
    #[ooxml(child = "a:effectDag")]
    EffectDag(Box<EffectContainer>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_BackgroundFillStyleList")]
pub struct BackgroundFillStyleList {
    #[ooxml(choice, required)]
    pub choice: Vec<BackgroundFillStyleListChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum BackgroundFillStyleListChoiceChoice {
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
#[ooxml(ct = "a:CT_ObjectStyleDefaults")]
pub struct ObjectStyleDefaults {
    #[ooxml(child = "a:spDef")]
    pub sp_def: Option<Box<DefaultShapeDefinition>>,
    #[ooxml(child = "a:lnDef")]
    pub ln_def: Option<Box<DefaultShapeDefinition>>,
    #[ooxml(child = "a:txDef")]
    pub tx_def: Option<Box<DefaultShapeDefinition>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_DefaultShapeDefinition")]
pub struct DefaultShapeDefinition {
    #[ooxml(child = "a:spPr", required)]
    pub sp_pr: Option<Box<ShapeProperties>>,
    #[ooxml(child = "a:bodyPr", required)]
    pub body_pr: Option<Box<TextBodyProperties>>,
    #[ooxml(child = "a:lstStyle", required)]
    pub lst_style: Option<Box<TextListStyle>>,
    #[ooxml(child = "a:style")]
    pub style: Option<Box<ShapeStyle>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ShapeStyle")]
pub struct ShapeStyle {
    #[ooxml(child = "a:lnRef", required)]
    pub ln_ref: Option<Box<StyleMatrixReference>>,
    #[ooxml(child = "a:fillRef", required)]
    pub fill_ref: Option<Box<StyleMatrixReference>>,
    #[ooxml(child = "a:effectRef", required)]
    pub effect_ref: Option<Box<StyleMatrixReference>>,
    #[ooxml(child = "a:fontRef", required)]
    pub font_ref: Option<Box<FontReference>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_StyleMatrixReference")]
pub struct StyleMatrixReference {
    #[ooxml(attr = "idx", required)]
    pub idx: Option<i64>,
    #[ooxml(choice)]
    pub choice: Option<StyleMatrixReferenceChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum StyleMatrixReferenceChoiceChoice {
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
#[ooxml(ct = "a:CT_FontReference")]
pub struct FontReference {
    #[ooxml(attr = "idx", required)]
    pub idx: Option<FontCollectionIndex>,
    #[ooxml(choice)]
    pub choice: Option<FontReferenceChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(FontCollectionIndex, "a:ST_FontCollectionIndex", { Major => "major", Minor => "minor", None => "none" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum FontReferenceChoiceChoice {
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
#[ooxml(ct = "a:CT_ColorSchemeList")]
pub struct ColorSchemeList {
    #[ooxml(child = "a:extraClrScheme")]
    pub extra_clr_scheme: Vec<ColorSchemeAndMapping>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ColorSchemeAndMapping")]
pub struct ColorSchemeAndMapping {
    #[ooxml(child = "a:clrScheme", required)]
    pub clr_scheme: Option<Box<ColorScheme>>,
    #[ooxml(child = "a:clrMap")]
    pub clr_map: Option<Box<ColorMapping>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ColorMapping")]
pub struct ColorMapping {
    #[ooxml(attr = "bg1", required)]
    pub bg1: Option<ColorSchemeIndex>,
    #[ooxml(attr = "tx1", required)]
    pub tx1: Option<ColorSchemeIndex>,
    #[ooxml(attr = "bg2", required)]
    pub bg2: Option<ColorSchemeIndex>,
    #[ooxml(attr = "tx2", required)]
    pub tx2: Option<ColorSchemeIndex>,
    #[ooxml(attr = "accent1", required)]
    pub accent1: Option<ColorSchemeIndex>,
    #[ooxml(attr = "accent2", required)]
    pub accent2: Option<ColorSchemeIndex>,
    #[ooxml(attr = "accent3", required)]
    pub accent3: Option<ColorSchemeIndex>,
    #[ooxml(attr = "accent4", required)]
    pub accent4: Option<ColorSchemeIndex>,
    #[ooxml(attr = "accent5", required)]
    pub accent5: Option<ColorSchemeIndex>,
    #[ooxml(attr = "accent6", required)]
    pub accent6: Option<ColorSchemeIndex>,
    #[ooxml(attr = "hlink", required)]
    pub hlink: Option<ColorSchemeIndex>,
    #[ooxml(attr = "folHlink", required)]
    pub fol_hlink: Option<ColorSchemeIndex>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(ColorSchemeIndex, "a:ST_ColorSchemeIndex", { Dk1 => "dk1", Lt1 => "lt1", Dk2 => "dk2", Lt2 => "lt2", Accent1 => "accent1", Accent2 => "accent2", Accent3 => "accent3", Accent4 => "accent4", Accent5 => "accent5", Accent6 => "accent6", Hlink => "hlink", FolHlink => "folHlink" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_CustomColorList")]
pub struct CustomColorList {
    #[ooxml(child = "a:custClr")]
    pub cust_clr: Vec<CustomColor>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_CustomColor")]
pub struct CustomColor {
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(choice, required)]
    pub choice: Option<CustomColorChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum CustomColorChoiceChoice {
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
#[ooxml(ct = "a:CT_OfficeStyleSheetExtensionList")]
pub struct OfficeStyleSheetExtensionList {
    #[ooxml(child = "a:ext")]
    pub ext: Vec<OfficeStyleSheetExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_OfficeStyleSheetExtension")]
pub struct OfficeStyleSheetExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "thm15:themeFamily")]
    pub theme_family: Option<Box<thm15::ThemeFamily>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_BaseStylesOverride")]
pub struct BaseStylesOverride {
    #[ooxml(child = "a:clrScheme")]
    pub clr_scheme: Option<Box<ColorScheme>>,
    #[ooxml(child = "a:fontScheme")]
    pub font_scheme: Option<Box<FontScheme>>,
    #[ooxml(child = "a:fmtScheme")]
    pub fmt_scheme: Option<Box<StyleMatrix>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_EmptyElement")]
pub struct EmptyElement {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Table")]
pub struct Table {
    #[ooxml(child = "a:tblPr")]
    pub tbl_pr: Option<Box<TableProperties>>,
    #[ooxml(child = "a:tblGrid", required)]
    pub tbl_grid: Option<Box<TableGrid>>,
    #[ooxml(child = "a:tr", required)]
    pub tr: Vec<TableRow>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TableProperties")]
pub struct TableProperties {
    #[ooxml(attr = "rtl")]
    pub rtl: Option<bool>,
    #[ooxml(attr = "firstRow")]
    pub first_row: Option<bool>,
    #[ooxml(attr = "firstCol")]
    pub first_col: Option<bool>,
    #[ooxml(attr = "lastRow")]
    pub last_row: Option<bool>,
    #[ooxml(attr = "lastCol")]
    pub last_col: Option<bool>,
    #[ooxml(attr = "bandRow")]
    pub band_row: Option<bool>,
    #[ooxml(attr = "bandCol")]
    pub band_col: Option<bool>,
    #[ooxml(choice)]
    pub choice: Option<TablePropertiesChoiceChoice>,
    #[ooxml(choice)]
    pub choice_2: Option<TablePropertiesChoice2Choice>,
    #[ooxml(choice)]
    pub choice_3: Option<TablePropertiesChoice3Choice>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TablePropertiesChoiceChoice {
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
pub enum TablePropertiesChoice2Choice {
    #[ooxml(child = "a:effectLst")]
    EffectLst(Box<EffectList>),
    #[ooxml(child = "a:effectDag")]
    EffectDag(Box<EffectContainer>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TableStyle")]
pub struct TableStyle {
    #[ooxml(attr = "styleId", required)]
    pub style_id: Option<String>,
    #[ooxml(attr = "styleName", required)]
    pub style_name: Option<String>,
    #[ooxml(child = "a:tblBg")]
    pub tbl_bg: Option<Box<TableBackgroundStyle>>,
    #[ooxml(child = "a:wholeTbl")]
    pub whole_tbl: Option<Box<TablePartStyle>>,
    #[ooxml(child = "a:band1H")]
    pub band1_h: Option<Box<TablePartStyle>>,
    #[ooxml(child = "a:band2H")]
    pub band2_h: Option<Box<TablePartStyle>>,
    #[ooxml(child = "a:band1V")]
    pub band1_v: Option<Box<TablePartStyle>>,
    #[ooxml(child = "a:band2V")]
    pub band2_v: Option<Box<TablePartStyle>>,
    #[ooxml(child = "a:lastCol")]
    pub last_col: Option<Box<TablePartStyle>>,
    #[ooxml(child = "a:firstCol")]
    pub first_col: Option<Box<TablePartStyle>>,
    #[ooxml(child = "a:lastRow")]
    pub last_row: Option<Box<TablePartStyle>>,
    #[ooxml(child = "a:seCell")]
    pub se_cell: Option<Box<TablePartStyle>>,
    #[ooxml(child = "a:swCell")]
    pub sw_cell: Option<Box<TablePartStyle>>,
    #[ooxml(child = "a:firstRow")]
    pub first_row: Option<Box<TablePartStyle>>,
    #[ooxml(child = "a:neCell")]
    pub ne_cell: Option<Box<TablePartStyle>>,
    #[ooxml(child = "a:nwCell")]
    pub nw_cell: Option<Box<TablePartStyle>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TableBackgroundStyle")]
pub struct TableBackgroundStyle {
    #[ooxml(choice)]
    pub choice: Option<TableBackgroundStyleChoiceChoice>,
    #[ooxml(choice)]
    pub choice_2: Option<TableBackgroundStyleChoice2Choice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TableBackgroundStyleChoiceChoice {
    #[ooxml(child = "a:fill")]
    Fill(Box<FillProperties>),
    #[ooxml(child = "a:fillRef")]
    FillRef(Box<StyleMatrixReference>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TableBackgroundStyleChoice2Choice {
    #[ooxml(child = "a:effect")]
    Effect(Box<EffectProperties>),
    #[ooxml(child = "a:effectRef")]
    EffectRef(Box<StyleMatrixReference>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TablePartStyle")]
pub struct TablePartStyle {
    #[ooxml(child = "a:tcTxStyle")]
    pub tc_tx_style: Option<Box<TableStyleTextStyle>>,
    #[ooxml(child = "a:tcStyle")]
    pub tc_style: Option<Box<TableStyleCellStyle>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TableStyleTextStyle")]
pub struct TableStyleTextStyle {
    #[ooxml(attr = "b")]
    pub b: Option<OnOffStyleType>,
    #[ooxml(attr = "i")]
    pub i: Option<OnOffStyleType>,
    #[ooxml(choice)]
    pub choice: Option<TableStyleTextStyleChoiceChoice>,
    #[ooxml(choice)]
    pub choice_2: Option<TableStyleTextStyleChoice2Choice>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(OnOffStyleType, "a:ST_OnOffStyleType", { On => "on", Off => "off", Def => "def" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TableStyleTextStyleChoiceChoice {
    #[ooxml(child = "a:font")]
    Font(Box<FontCollection>),
    #[ooxml(child = "a:fontRef")]
    FontRef(Box<FontReference>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TableStyleTextStyleChoice2Choice {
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
