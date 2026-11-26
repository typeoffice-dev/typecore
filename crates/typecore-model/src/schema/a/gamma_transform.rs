//! Schema types `GammaTransform` to `SolidColorFillPropertiesChoiceChoice`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GammaTransform")]
pub struct GammaTransform {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_InverseGammaTransform")]
pub struct InverseGammaTransform {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ScRgbColorChoiceChoice {
    #[ooxml(child = "a:tint")]
    Tint(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:shade")]
    Shade(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:comp")]
    Comp(Box<ComplementTransform>),
    #[ooxml(child = "a:inv")]
    Inv(Box<InverseTransform>),
    #[ooxml(child = "a:gray")]
    Gray(Box<GrayscaleTransform>),
    #[ooxml(child = "a:alpha")]
    Alpha(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:alphaOff")]
    AlphaOff(Box<FixedPercentage>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<PositivePercentage>),
    #[ooxml(child = "a:hue")]
    Hue(Box<PositiveFixedAngle>),
    #[ooxml(child = "a:hueOff")]
    HueOff(Box<Angle>),
    #[ooxml(child = "a:hueMod")]
    HueMod(Box<PositivePercentage>),
    #[ooxml(child = "a:sat")]
    Sat(Box<Percentage>),
    #[ooxml(child = "a:satOff")]
    SatOff(Box<Percentage>),
    #[ooxml(child = "a:satMod")]
    SatMod(Box<Percentage>),
    #[ooxml(child = "a:lum")]
    Lum(Box<Percentage>),
    #[ooxml(child = "a:lumOff")]
    LumOff(Box<Percentage>),
    #[ooxml(child = "a:lumMod")]
    LumMod(Box<Percentage>),
    #[ooxml(child = "a:red")]
    Red(Box<Percentage>),
    #[ooxml(child = "a:redOff")]
    RedOff(Box<Percentage>),
    #[ooxml(child = "a:redMod")]
    RedMod(Box<Percentage>),
    #[ooxml(child = "a:green")]
    Green(Box<Percentage>),
    #[ooxml(child = "a:greenOff")]
    GreenOff(Box<Percentage>),
    #[ooxml(child = "a:greenMod")]
    GreenMod(Box<Percentage>),
    #[ooxml(child = "a:blue")]
    Blue(Box<Percentage>),
    #[ooxml(child = "a:blueOff")]
    BlueOff(Box<Percentage>),
    #[ooxml(child = "a:blueMod")]
    BlueMod(Box<Percentage>),
    #[ooxml(child = "a:gamma")]
    Gamma(Box<GammaTransform>),
    #[ooxml(child = "a:invGamma")]
    InvGamma(Box<InverseGammaTransform>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_SRgbColor")]
pub struct SRgbColor {
    #[ooxml(attr = "val", required)]
    pub val: Option<String>,
    #[ooxml(attr = "a14:legacySpreadsheetColorIndex")]
    pub legacy_spreadsheet_color_index: Option<i64>,
    #[ooxml(choice)]
    pub choice: Vec<SRgbColorChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum SRgbColorChoiceChoice {
    #[ooxml(child = "a:tint")]
    Tint(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:shade")]
    Shade(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:comp")]
    Comp(Box<ComplementTransform>),
    #[ooxml(child = "a:inv")]
    Inv(Box<InverseTransform>),
    #[ooxml(child = "a:gray")]
    Gray(Box<GrayscaleTransform>),
    #[ooxml(child = "a:alpha")]
    Alpha(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:alphaOff")]
    AlphaOff(Box<FixedPercentage>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<PositivePercentage>),
    #[ooxml(child = "a:hue")]
    Hue(Box<PositiveFixedAngle>),
    #[ooxml(child = "a:hueOff")]
    HueOff(Box<Angle>),
    #[ooxml(child = "a:hueMod")]
    HueMod(Box<PositivePercentage>),
    #[ooxml(child = "a:sat")]
    Sat(Box<Percentage>),
    #[ooxml(child = "a:satOff")]
    SatOff(Box<Percentage>),
    #[ooxml(child = "a:satMod")]
    SatMod(Box<Percentage>),
    #[ooxml(child = "a:lum")]
    Lum(Box<Percentage>),
    #[ooxml(child = "a:lumOff")]
    LumOff(Box<Percentage>),
    #[ooxml(child = "a:lumMod")]
    LumMod(Box<Percentage>),
    #[ooxml(child = "a:red")]
    Red(Box<Percentage>),
    #[ooxml(child = "a:redOff")]
    RedOff(Box<Percentage>),
    #[ooxml(child = "a:redMod")]
    RedMod(Box<Percentage>),
    #[ooxml(child = "a:green")]
    Green(Box<Percentage>),
    #[ooxml(child = "a:greenOff")]
    GreenOff(Box<Percentage>),
    #[ooxml(child = "a:greenMod")]
    GreenMod(Box<Percentage>),
    #[ooxml(child = "a:blue")]
    Blue(Box<Percentage>),
    #[ooxml(child = "a:blueOff")]
    BlueOff(Box<Percentage>),
    #[ooxml(child = "a:blueMod")]
    BlueMod(Box<Percentage>),
    #[ooxml(child = "a:gamma")]
    Gamma(Box<GammaTransform>),
    #[ooxml(child = "a:invGamma")]
    InvGamma(Box<InverseGammaTransform>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_HslColor")]
pub struct HslColor {
    #[ooxml(attr = "hue", required)]
    pub hue: Option<units::Angle>,
    #[ooxml(attr = "sat", required)]
    pub sat: Option<units::Percent>,
    #[ooxml(attr = "lum", required)]
    pub lum: Option<units::Percent>,
    #[ooxml(choice)]
    pub choice: Vec<HslColorChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum HslColorChoiceChoice {
    #[ooxml(child = "a:tint")]
    Tint(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:shade")]
    Shade(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:comp")]
    Comp(Box<ComplementTransform>),
    #[ooxml(child = "a:inv")]
    Inv(Box<InverseTransform>),
    #[ooxml(child = "a:gray")]
    Gray(Box<GrayscaleTransform>),
    #[ooxml(child = "a:alpha")]
    Alpha(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:alphaOff")]
    AlphaOff(Box<FixedPercentage>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<PositivePercentage>),
    #[ooxml(child = "a:hue")]
    Hue(Box<PositiveFixedAngle>),
    #[ooxml(child = "a:hueOff")]
    HueOff(Box<Angle>),
    #[ooxml(child = "a:hueMod")]
    HueMod(Box<PositivePercentage>),
    #[ooxml(child = "a:sat")]
    Sat(Box<Percentage>),
    #[ooxml(child = "a:satOff")]
    SatOff(Box<Percentage>),
    #[ooxml(child = "a:satMod")]
    SatMod(Box<Percentage>),
    #[ooxml(child = "a:lum")]
    Lum(Box<Percentage>),
    #[ooxml(child = "a:lumOff")]
    LumOff(Box<Percentage>),
    #[ooxml(child = "a:lumMod")]
    LumMod(Box<Percentage>),
    #[ooxml(child = "a:red")]
    Red(Box<Percentage>),
    #[ooxml(child = "a:redOff")]
    RedOff(Box<Percentage>),
    #[ooxml(child = "a:redMod")]
    RedMod(Box<Percentage>),
    #[ooxml(child = "a:green")]
    Green(Box<Percentage>),
    #[ooxml(child = "a:greenOff")]
    GreenOff(Box<Percentage>),
    #[ooxml(child = "a:greenMod")]
    GreenMod(Box<Percentage>),
    #[ooxml(child = "a:blue")]
    Blue(Box<Percentage>),
    #[ooxml(child = "a:blueOff")]
    BlueOff(Box<Percentage>),
    #[ooxml(child = "a:blueMod")]
    BlueMod(Box<Percentage>),
    #[ooxml(child = "a:gamma")]
    Gamma(Box<GammaTransform>),
    #[ooxml(child = "a:invGamma")]
    InvGamma(Box<InverseGammaTransform>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_SystemColor")]
pub struct SystemColor {
    #[ooxml(attr = "val", required)]
    pub val: Option<SystemColorVal>,
    #[ooxml(attr = "lastClr")]
    pub last_clr: Option<String>,
    #[ooxml(choice)]
    pub choice: Vec<SystemColorChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(SystemColorVal, "a:ST_SystemColorVal", { ScrollBar => "scrollBar", Background => "background", ActiveCaption => "activeCaption", InactiveCaption => "inactiveCaption", Menu => "menu", Window => "window", WindowFrame => "windowFrame", MenuText => "menuText", WindowText => "windowText", CaptionText => "captionText", ActiveBorder => "activeBorder", InactiveBorder => "inactiveBorder", AppWorkspace => "appWorkspace", Highlight => "highlight", HighlightText => "highlightText", BtnFace => "btnFace", BtnShadow => "btnShadow", GrayText => "grayText", BtnText => "btnText", InactiveCaptionText => "inactiveCaptionText", BtnHighlight => "btnHighlight", V3dDkShadow => "3dDkShadow", V3dLight => "3dLight", InfoText => "infoText", InfoBk => "infoBk", HotLight => "hotLight", GradientActiveCaption => "gradientActiveCaption", GradientInactiveCaption => "gradientInactiveCaption", MenuHighlight => "menuHighlight", MenuBar => "menuBar" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum SystemColorChoiceChoice {
    #[ooxml(child = "a:tint")]
    Tint(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:shade")]
    Shade(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:comp")]
    Comp(Box<ComplementTransform>),
    #[ooxml(child = "a:inv")]
    Inv(Box<InverseTransform>),
    #[ooxml(child = "a:gray")]
    Gray(Box<GrayscaleTransform>),
    #[ooxml(child = "a:alpha")]
    Alpha(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:alphaOff")]
    AlphaOff(Box<FixedPercentage>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<PositivePercentage>),
    #[ooxml(child = "a:hue")]
    Hue(Box<PositiveFixedAngle>),
    #[ooxml(child = "a:hueOff")]
    HueOff(Box<Angle>),
    #[ooxml(child = "a:hueMod")]
    HueMod(Box<PositivePercentage>),
    #[ooxml(child = "a:sat")]
    Sat(Box<Percentage>),
    #[ooxml(child = "a:satOff")]
    SatOff(Box<Percentage>),
    #[ooxml(child = "a:satMod")]
    SatMod(Box<Percentage>),
    #[ooxml(child = "a:lum")]
    Lum(Box<Percentage>),
    #[ooxml(child = "a:lumOff")]
    LumOff(Box<Percentage>),
    #[ooxml(child = "a:lumMod")]
    LumMod(Box<Percentage>),
    #[ooxml(child = "a:red")]
    Red(Box<Percentage>),
    #[ooxml(child = "a:redOff")]
    RedOff(Box<Percentage>),
    #[ooxml(child = "a:redMod")]
    RedMod(Box<Percentage>),
    #[ooxml(child = "a:green")]
    Green(Box<Percentage>),
    #[ooxml(child = "a:greenOff")]
    GreenOff(Box<Percentage>),
    #[ooxml(child = "a:greenMod")]
    GreenMod(Box<Percentage>),
    #[ooxml(child = "a:blue")]
    Blue(Box<Percentage>),
    #[ooxml(child = "a:blueOff")]
    BlueOff(Box<Percentage>),
    #[ooxml(child = "a:blueMod")]
    BlueMod(Box<Percentage>),
    #[ooxml(child = "a:gamma")]
    Gamma(Box<GammaTransform>),
    #[ooxml(child = "a:invGamma")]
    InvGamma(Box<InverseGammaTransform>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_SchemeColor")]
pub struct SchemeColor {
    #[ooxml(attr = "val", required)]
    pub val: Option<SchemeColorVal>,
    #[ooxml(choice)]
    pub choice: Vec<SchemeColorChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(SchemeColorVal, "a:ST_SchemeColorVal", { Bg1 => "bg1", Tx1 => "tx1", Bg2 => "bg2", Tx2 => "tx2", Accent1 => "accent1", Accent2 => "accent2", Accent3 => "accent3", Accent4 => "accent4", Accent5 => "accent5", Accent6 => "accent6", Hlink => "hlink", FolHlink => "folHlink", PhClr => "phClr", Dk1 => "dk1", Lt1 => "lt1", Dk2 => "dk2", Lt2 => "lt2" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum SchemeColorChoiceChoice {
    #[ooxml(child = "a:tint")]
    Tint(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:shade")]
    Shade(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:comp")]
    Comp(Box<ComplementTransform>),
    #[ooxml(child = "a:inv")]
    Inv(Box<InverseTransform>),
    #[ooxml(child = "a:gray")]
    Gray(Box<GrayscaleTransform>),
    #[ooxml(child = "a:alpha")]
    Alpha(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:alphaOff")]
    AlphaOff(Box<FixedPercentage>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<PositivePercentage>),
    #[ooxml(child = "a:hue")]
    Hue(Box<PositiveFixedAngle>),
    #[ooxml(child = "a:hueOff")]
    HueOff(Box<Angle>),
    #[ooxml(child = "a:hueMod")]
    HueMod(Box<PositivePercentage>),
    #[ooxml(child = "a:sat")]
    Sat(Box<Percentage>),
    #[ooxml(child = "a:satOff")]
    SatOff(Box<Percentage>),
    #[ooxml(child = "a:satMod")]
    SatMod(Box<Percentage>),
    #[ooxml(child = "a:lum")]
    Lum(Box<Percentage>),
    #[ooxml(child = "a:lumOff")]
    LumOff(Box<Percentage>),
    #[ooxml(child = "a:lumMod")]
    LumMod(Box<Percentage>),
    #[ooxml(child = "a:red")]
    Red(Box<Percentage>),
    #[ooxml(child = "a:redOff")]
    RedOff(Box<Percentage>),
    #[ooxml(child = "a:redMod")]
    RedMod(Box<Percentage>),
    #[ooxml(child = "a:green")]
    Green(Box<Percentage>),
    #[ooxml(child = "a:greenOff")]
    GreenOff(Box<Percentage>),
    #[ooxml(child = "a:greenMod")]
    GreenMod(Box<Percentage>),
    #[ooxml(child = "a:blue")]
    Blue(Box<Percentage>),
    #[ooxml(child = "a:blueOff")]
    BlueOff(Box<Percentage>),
    #[ooxml(child = "a:blueMod")]
    BlueMod(Box<Percentage>),
    #[ooxml(child = "a:gamma")]
    Gamma(Box<GammaTransform>),
    #[ooxml(child = "a:invGamma")]
    InvGamma(Box<InverseGammaTransform>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PresetColor")]
pub struct PresetColor {
    #[ooxml(attr = "val", required)]
    pub val: Option<PresetColorVal>,
    #[ooxml(choice)]
    pub choice: Vec<PresetColorChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(PresetColorVal, "a:ST_PresetColorVal", { AliceBlue => "aliceBlue", AntiqueWhite => "antiqueWhite", Aqua => "aqua", Aquamarine => "aquamarine", Azure => "azure", Beige => "beige", Bisque => "bisque", Black => "black", BlanchedAlmond => "blanchedAlmond", Blue => "blue", BlueViolet => "blueViolet", Brown => "brown", BurlyWood => "burlyWood", CadetBlue => "cadetBlue", Chartreuse => "chartreuse", Chocolate => "chocolate", Coral => "coral", CornflowerBlue => "cornflowerBlue", Cornsilk => "cornsilk", Crimson => "crimson", Cyan => "cyan", DarkBlue => "darkBlue", DarkCyan => "darkCyan", DarkGoldenrod => "darkGoldenrod", DarkGray => "darkGray", DarkGrey => "darkGrey", DarkGreen => "darkGreen", DarkKhaki => "darkKhaki", DarkMagenta => "darkMagenta", DarkOliveGreen => "darkOliveGreen", DarkOrange => "darkOrange", DarkOrchid => "darkOrchid", DarkRed => "darkRed", DarkSalmon => "darkSalmon", DarkSeaGreen => "darkSeaGreen", DarkSlateBlue => "darkSlateBlue", DarkSlateGray => "darkSlateGray", DarkSlateGrey => "darkSlateGrey", DarkTurquoise => "darkTurquoise", DarkViolet => "darkViolet", DkBlue => "dkBlue", DkCyan => "dkCyan", DkGoldenrod => "dkGoldenrod", DkGray => "dkGray", DkGrey => "dkGrey", DkGreen => "dkGreen", DkKhaki => "dkKhaki", DkMagenta => "dkMagenta", DkOliveGreen => "dkOliveGreen", DkOrange => "dkOrange", DkOrchid => "dkOrchid", DkRed => "dkRed", DkSalmon => "dkSalmon", DkSeaGreen => "dkSeaGreen", DkSlateBlue => "dkSlateBlue", DkSlateGray => "dkSlateGray", DkSlateGrey => "dkSlateGrey", DkTurquoise => "dkTurquoise", DkViolet => "dkViolet", DeepPink => "deepPink", DeepSkyBlue => "deepSkyBlue", DimGray => "dimGray", DimGrey => "dimGrey", DodgerBlue => "dodgerBlue", Firebrick => "firebrick", FloralWhite => "floralWhite", ForestGreen => "forestGreen", Fuchsia => "fuchsia", Gainsboro => "gainsboro", GhostWhite => "ghostWhite", Gold => "gold", Goldenrod => "goldenrod", Gray => "gray", Grey => "grey", Green => "green", GreenYellow => "greenYellow", Honeydew => "honeydew", HotPink => "hotPink", IndianRed => "indianRed", Indigo => "indigo", Ivory => "ivory", Khaki => "khaki", Lavender => "lavender", LavenderBlush => "lavenderBlush", LawnGreen => "lawnGreen", LemonChiffon => "lemonChiffon", LightBlue => "lightBlue", LightCoral => "lightCoral", LightCyan => "lightCyan", LightGoldenrodYellow => "lightGoldenrodYellow", LightGray => "lightGray", LightGrey => "lightGrey", LightGreen => "lightGreen", LightPink => "lightPink", LightSalmon => "lightSalmon", LightSeaGreen => "lightSeaGreen", LightSkyBlue => "lightSkyBlue", LightSlateGray => "lightSlateGray", LightSlateGrey => "lightSlateGrey", LightSteelBlue => "lightSteelBlue", LightYellow => "lightYellow", LtBlue => "ltBlue", LtCoral => "ltCoral", LtCyan => "ltCyan", LtGoldenrodYellow => "ltGoldenrodYellow", LtGray => "ltGray", LtGrey => "ltGrey", LtGreen => "ltGreen", LtPink => "ltPink", LtSalmon => "ltSalmon", LtSeaGreen => "ltSeaGreen", LtSkyBlue => "ltSkyBlue", LtSlateGray => "ltSlateGray", LtSlateGrey => "ltSlateGrey", LtSteelBlue => "ltSteelBlue", LtYellow => "ltYellow", Lime => "lime", LimeGreen => "limeGreen", Linen => "linen", Magenta => "magenta", Maroon => "maroon", MedAquamarine => "medAquamarine", MedBlue => "medBlue", MedOrchid => "medOrchid", MedPurple => "medPurple", MedSeaGreen => "medSeaGreen", MedSlateBlue => "medSlateBlue", MedSpringGreen => "medSpringGreen", MedTurquoise => "medTurquoise", MedVioletRed => "medVioletRed", MediumAquamarine => "mediumAquamarine", MediumBlue => "mediumBlue", MediumOrchid => "mediumOrchid", MediumPurple => "mediumPurple", MediumSeaGreen => "mediumSeaGreen", MediumSlateBlue => "mediumSlateBlue", MediumSpringGreen => "mediumSpringGreen", MediumTurquoise => "mediumTurquoise", MediumVioletRed => "mediumVioletRed", MidnightBlue => "midnightBlue", MintCream => "mintCream", MistyRose => "mistyRose", Moccasin => "moccasin", NavajoWhite => "navajoWhite", Navy => "navy", OldLace => "oldLace", Olive => "olive", OliveDrab => "oliveDrab", Orange => "orange", OrangeRed => "orangeRed", Orchid => "orchid", PaleGoldenrod => "paleGoldenrod", PaleGreen => "paleGreen", PaleTurquoise => "paleTurquoise", PaleVioletRed => "paleVioletRed", PapayaWhip => "papayaWhip", PeachPuff => "peachPuff", Peru => "peru", Pink => "pink", Plum => "plum", PowderBlue => "powderBlue", Purple => "purple", Red => "red", RosyBrown => "rosyBrown", RoyalBlue => "royalBlue", SaddleBrown => "saddleBrown", Salmon => "salmon", SandyBrown => "sandyBrown", SeaGreen => "seaGreen", SeaShell => "seaShell", Sienna => "sienna", Silver => "silver", SkyBlue => "skyBlue", SlateBlue => "slateBlue", SlateGray => "slateGray", SlateGrey => "slateGrey", Snow => "snow", SpringGreen => "springGreen", SteelBlue => "steelBlue", Tan => "tan", Teal => "teal", Thistle => "thistle", Tomato => "tomato", Turquoise => "turquoise", Violet => "violet", Wheat => "wheat", White => "white", WhiteSmoke => "whiteSmoke", Yellow => "yellow", YellowGreen => "yellowGreen" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum PresetColorChoiceChoice {
    #[ooxml(child = "a:tint")]
    Tint(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:shade")]
    Shade(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:comp")]
    Comp(Box<ComplementTransform>),
    #[ooxml(child = "a:inv")]
    Inv(Box<InverseTransform>),
    #[ooxml(child = "a:gray")]
    Gray(Box<GrayscaleTransform>),
    #[ooxml(child = "a:alpha")]
    Alpha(Box<PositiveFixedPercentage>),
    #[ooxml(child = "a:alphaOff")]
    AlphaOff(Box<FixedPercentage>),
    #[ooxml(child = "a:alphaMod")]
    AlphaMod(Box<PositivePercentage>),
    #[ooxml(child = "a:hue")]
    Hue(Box<PositiveFixedAngle>),
    #[ooxml(child = "a:hueOff")]
    HueOff(Box<Angle>),
    #[ooxml(child = "a:hueMod")]
    HueMod(Box<PositivePercentage>),
    #[ooxml(child = "a:sat")]
    Sat(Box<Percentage>),
    #[ooxml(child = "a:satOff")]
    SatOff(Box<Percentage>),
    #[ooxml(child = "a:satMod")]
    SatMod(Box<Percentage>),
    #[ooxml(child = "a:lum")]
    Lum(Box<Percentage>),
    #[ooxml(child = "a:lumOff")]
    LumOff(Box<Percentage>),
    #[ooxml(child = "a:lumMod")]
    LumMod(Box<Percentage>),
    #[ooxml(child = "a:red")]
    Red(Box<Percentage>),
    #[ooxml(child = "a:redOff")]
    RedOff(Box<Percentage>),
    #[ooxml(child = "a:redMod")]
    RedMod(Box<Percentage>),
    #[ooxml(child = "a:green")]
    Green(Box<Percentage>),
    #[ooxml(child = "a:greenOff")]
    GreenOff(Box<Percentage>),
    #[ooxml(child = "a:greenMod")]
    GreenMod(Box<Percentage>),
    #[ooxml(child = "a:blue")]
    Blue(Box<Percentage>),
    #[ooxml(child = "a:blueOff")]
    BlueOff(Box<Percentage>),
    #[ooxml(child = "a:blueMod")]
    BlueMod(Box<Percentage>),
    #[ooxml(child = "a:gamma")]
    Gamma(Box<GammaTransform>),
    #[ooxml(child = "a:invGamma")]
    InvGamma(Box<InverseGammaTransform>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum SolidColorFillPropertiesChoiceChoice {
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
