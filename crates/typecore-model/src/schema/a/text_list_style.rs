//! Schema types `TextListStyle` to `Hyperlink`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextListStyle")]
pub struct TextListStyle {
    #[ooxml(child = "a:defPPr")]
    pub def_p_pr: Option<Box<TextParagraphProperties>>,
    #[ooxml(child = "a:lvl1pPr")]
    pub lvl1p_pr: Option<Box<TextParagraphProperties>>,
    #[ooxml(child = "a:lvl2pPr")]
    pub lvl2p_pr: Option<Box<TextParagraphProperties>>,
    #[ooxml(child = "a:lvl3pPr")]
    pub lvl3p_pr: Option<Box<TextParagraphProperties>>,
    #[ooxml(child = "a:lvl4pPr")]
    pub lvl4p_pr: Option<Box<TextParagraphProperties>>,
    #[ooxml(child = "a:lvl5pPr")]
    pub lvl5p_pr: Option<Box<TextParagraphProperties>>,
    #[ooxml(child = "a:lvl6pPr")]
    pub lvl6p_pr: Option<Box<TextParagraphProperties>>,
    #[ooxml(child = "a:lvl7pPr")]
    pub lvl7p_pr: Option<Box<TextParagraphProperties>>,
    #[ooxml(child = "a:lvl8pPr")]
    pub lvl8p_pr: Option<Box<TextParagraphProperties>>,
    #[ooxml(child = "a:lvl9pPr")]
    pub lvl9p_pr: Option<Box<TextParagraphProperties>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextParagraphProperties")]
pub struct TextParagraphProperties {
    #[ooxml(attr = "marL")]
    pub mar_l: Option<units::Emu>,
    #[ooxml(attr = "marR")]
    pub mar_r: Option<units::Emu>,
    #[ooxml(attr = "lvl")]
    pub lvl: Option<i64>,
    #[ooxml(attr = "indent")]
    pub indent: Option<units::Emu>,
    #[ooxml(attr = "algn")]
    pub algn: Option<TextAlignType>,
    #[ooxml(attr = "defTabSz")]
    pub def_tab_sz: Option<units::Emu>,
    #[ooxml(attr = "rtl")]
    pub rtl: Option<bool>,
    #[ooxml(attr = "eaLnBrk")]
    pub ea_ln_brk: Option<bool>,
    #[ooxml(attr = "fontAlgn")]
    pub font_algn: Option<TextFontAlignType>,
    #[ooxml(attr = "latinLnBrk")]
    pub latin_ln_brk: Option<bool>,
    #[ooxml(attr = "hangingPunct")]
    pub hanging_punct: Option<bool>,
    #[ooxml(child = "a:lnSpc")]
    pub ln_spc: Option<Box<TextSpacing>>,
    #[ooxml(child = "a:spcBef")]
    pub spc_bef: Option<Box<TextSpacing>>,
    #[ooxml(child = "a:spcAft")]
    pub spc_aft: Option<Box<TextSpacing>>,
    #[ooxml(choice)]
    pub choice: Option<TextParagraphPropertiesChoiceChoice>,
    #[ooxml(choice)]
    pub choice_2: Option<TextParagraphPropertiesChoice2Choice>,
    #[ooxml(choice)]
    pub choice_3: Option<TextParagraphPropertiesChoice3Choice>,
    #[ooxml(choice)]
    pub choice_4: Option<TextParagraphPropertiesChoice4Choice>,
    #[ooxml(child = "a:tabLst")]
    pub tab_lst: Option<Box<TextTabStopList>>,
    #[ooxml(child = "a:defRPr")]
    pub def_r_pr: Option<Box<TextCharacterProperties>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(TextAlignType, "a:ST_TextAlignType", { L => "l", Ctr => "ctr", R => "r", Just => "just", JustLow => "justLow", Dist => "dist", ThaiDist => "thaiDist" });

slideglance_ooxml::token_enum!(TextFontAlignType, "a:ST_TextFontAlignType", { Auto => "auto", T => "t", Ctr => "ctr", Base => "base", B => "b" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextSpacing")]
pub struct TextSpacing {
    #[ooxml(choice, required)]
    pub choice: Option<TextSpacingChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextSpacingPercent")]
pub struct TextSpacingPercent {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextSpacingPoint")]
pub struct TextSpacingPoint {
    #[ooxml(attr = "val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextSpacingChoiceChoice {
    #[ooxml(child = "a:spcPct")]
    SpcPct(Box<TextSpacingPercent>),
    #[ooxml(child = "a:spcPts")]
    SpcPts(Box<TextSpacingPoint>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextBulletColorFollowText")]
pub struct TextBulletColorFollowText {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextParagraphPropertiesChoiceChoice {
    #[ooxml(child = "a:buClrTx")]
    BuClrTx(Box<TextBulletColorFollowText>),
    #[ooxml(child = "a:buClr")]
    BuClr(Box<Color>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextBulletSizeFollowText")]
pub struct TextBulletSizeFollowText {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextBulletSizePercent")]
pub struct TextBulletSizePercent {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextBulletSizePoint")]
pub struct TextBulletSizePoint {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::FontSize>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextParagraphPropertiesChoice2Choice {
    #[ooxml(child = "a:buSzTx")]
    BuSzTx(Box<TextBulletSizeFollowText>),
    #[ooxml(child = "a:buSzPct")]
    BuSzPct(Box<TextBulletSizePercent>),
    #[ooxml(child = "a:buSzPts")]
    BuSzPts(Box<TextBulletSizePoint>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextBulletTypefaceFollowText")]
pub struct TextBulletTypefaceFollowText {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextFont")]
pub struct TextFont {
    #[ooxml(attr = "typeface")]
    pub typeface: Option<String>,
    #[ooxml(attr = "panose")]
    pub panose: Option<String>,
    #[ooxml(attr = "pitchFamily")]
    pub pitch_family: Option<PitchFamily>,
    #[ooxml(attr = "charset")]
    pub charset: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(PitchFamily, "a:ST_PitchFamily", { V00 => "00", V01 => "01", V02 => "02", V16 => "16", V17 => "17", V18 => "18", V32 => "32", V33 => "33", V34 => "34", V48 => "48", V49 => "49", V50 => "50", V64 => "64", V65 => "65", V66 => "66", V80 => "80", V81 => "81", V82 => "82" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextParagraphPropertiesChoice3Choice {
    #[ooxml(child = "a:buFontTx")]
    BuFontTx(Box<TextBulletTypefaceFollowText>),
    #[ooxml(child = "a:buFont")]
    BuFont(Box<TextFont>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextNoBullet")]
pub struct TextNoBullet {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextAutonumberBullet")]
pub struct TextAutonumberBullet {
    #[ooxml(attr = "type", required)]
    pub type_: Option<TextAutonumberScheme>,
    #[ooxml(attr = "startAt")]
    pub start_at: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(TextAutonumberScheme, "a:ST_TextAutonumberScheme", { AlphaLcParenBoth => "alphaLcParenBoth", AlphaUcParenBoth => "alphaUcParenBoth", AlphaLcParenR => "alphaLcParenR", AlphaUcParenR => "alphaUcParenR", AlphaLcPeriod => "alphaLcPeriod", AlphaUcPeriod => "alphaUcPeriod", ArabicParenBoth => "arabicParenBoth", ArabicParenR => "arabicParenR", ArabicPeriod => "arabicPeriod", ArabicPlain => "arabicPlain", RomanLcParenBoth => "romanLcParenBoth", RomanUcParenBoth => "romanUcParenBoth", RomanLcParenR => "romanLcParenR", RomanUcParenR => "romanUcParenR", RomanLcPeriod => "romanLcPeriod", RomanUcPeriod => "romanUcPeriod", CircleNumDbPlain => "circleNumDbPlain", CircleNumWdBlackPlain => "circleNumWdBlackPlain", CircleNumWdWhitePlain => "circleNumWdWhitePlain", ArabicDbPeriod => "arabicDbPeriod", ArabicDbPlain => "arabicDbPlain", Ea1ChsPeriod => "ea1ChsPeriod", Ea1ChsPlain => "ea1ChsPlain", Ea1ChtPeriod => "ea1ChtPeriod", Ea1ChtPlain => "ea1ChtPlain", Ea1JpnChsDbPeriod => "ea1JpnChsDbPeriod", Ea1JpnKorPlain => "ea1JpnKorPlain", Ea1JpnKorPeriod => "ea1JpnKorPeriod", Arabic1Minus => "arabic1Minus", Arabic2Minus => "arabic2Minus", Hebrew2Minus => "hebrew2Minus", ThaiAlphaPeriod => "thaiAlphaPeriod", ThaiAlphaParenR => "thaiAlphaParenR", ThaiAlphaParenBoth => "thaiAlphaParenBoth", ThaiNumPeriod => "thaiNumPeriod", ThaiNumParenR => "thaiNumParenR", ThaiNumParenBoth => "thaiNumParenBoth", HindiAlphaPeriod => "hindiAlphaPeriod", HindiNumPeriod => "hindiNumPeriod", HindiNumParenR => "hindiNumParenR", HindiAlpha1Period => "hindiAlpha1Period" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextCharBullet")]
pub struct TextCharBullet {
    #[ooxml(attr = "char", required)]
    pub char: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextBlipBullet")]
pub struct TextBlipBullet {
    #[ooxml(child = "a:blip", required)]
    pub blip: Option<Box<Blip>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextParagraphPropertiesChoice4Choice {
    #[ooxml(child = "a:buNone")]
    BuNone(Box<TextNoBullet>),
    #[ooxml(child = "a:buAutoNum")]
    BuAutoNum(Box<TextAutonumberBullet>),
    #[ooxml(child = "a:buChar")]
    BuChar(Box<TextCharBullet>),
    #[ooxml(child = "a:buBlip")]
    BuBlip(Box<TextBlipBullet>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextTabStopList")]
pub struct TextTabStopList {
    #[ooxml(child = "a:tab")]
    pub tab: Vec<TextTabStop>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextTabStop")]
pub struct TextTabStop {
    #[ooxml(attr = "pos")]
    pub pos: Option<units::Emu>,
    #[ooxml(attr = "algn")]
    pub algn: Option<TextTabAlignType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(TextTabAlignType, "a:ST_TextTabAlignType", { L => "l", Ctr => "ctr", R => "r", Dec => "dec" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextCharacterProperties")]
pub struct TextCharacterProperties {
    #[ooxml(attr = "kumimoji")]
    pub kumimoji: Option<bool>,
    #[ooxml(attr = "lang")]
    pub lang: Option<String>,
    #[ooxml(attr = "altLang")]
    pub alt_lang: Option<String>,
    #[ooxml(attr = "sz")]
    pub sz: Option<units::FontSize>,
    #[ooxml(attr = "b")]
    pub b: Option<bool>,
    #[ooxml(attr = "i")]
    pub i: Option<bool>,
    #[ooxml(attr = "u")]
    pub u: Option<TextUnderlineType>,
    #[ooxml(attr = "strike")]
    pub strike: Option<TextStrikeType>,
    #[ooxml(attr = "kern")]
    pub kern: Option<i64>,
    #[ooxml(attr = "cap")]
    pub cap: Option<TextCapsType>,
    #[ooxml(attr = "spc")]
    pub spc: Option<units::TextPoint>,
    #[ooxml(attr = "normalizeH")]
    pub normalize_h: Option<bool>,
    #[ooxml(attr = "baseline")]
    pub baseline: Option<units::Percent>,
    #[ooxml(attr = "noProof")]
    pub no_proof: Option<bool>,
    #[ooxml(attr = "dirty")]
    pub dirty: Option<bool>,
    #[ooxml(attr = "err")]
    pub err: Option<bool>,
    #[ooxml(attr = "smtClean")]
    pub smt_clean: Option<bool>,
    #[ooxml(attr = "smtId")]
    pub smt_id: Option<i64>,
    #[ooxml(attr = "bmk")]
    pub bmk: Option<String>,
    #[ooxml(child = "a:ln")]
    pub ln: Option<Box<LineProperties>>,
    #[ooxml(choice)]
    pub choice: Option<TextCharacterPropertiesChoiceChoice>,
    #[ooxml(choice)]
    pub choice_2: Option<TextCharacterPropertiesChoice2Choice>,
    #[ooxml(child = "a:highlight")]
    pub highlight: Option<Box<Color>>,
    #[ooxml(choice)]
    pub choice_3: Option<TextCharacterPropertiesChoice3Choice>,
    #[ooxml(choice)]
    pub choice_4: Option<TextCharacterPropertiesChoice4Choice>,
    #[ooxml(child = "a:latin")]
    pub latin: Option<Box<TextFont>>,
    #[ooxml(child = "a:ea")]
    pub ea: Option<Box<TextFont>>,
    #[ooxml(child = "a:cs")]
    pub cs: Option<Box<TextFont>>,
    #[ooxml(child = "a:sym")]
    pub sym: Option<Box<TextFont>>,
    #[ooxml(child = "a:hlinkClick")]
    pub hlink_click: Option<Box<Hyperlink>>,
    #[ooxml(child = "a:hlinkMouseOver")]
    pub hlink_mouse_over: Option<Box<Hyperlink>>,
    /// `a:CT_Boolean` as the XSD declares it; the Open XML SDK names the type `a:CT_Bool`.
    #[ooxml(child = "a:rtl")]
    pub rtl: Option<Box<Boolean>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(TextUnderlineType, "a:ST_TextUnderlineType", { None => "none", Words => "words", Sng => "sng", Dbl => "dbl", Heavy => "heavy", Dotted => "dotted", DottedHeavy => "dottedHeavy", Dash => "dash", DashHeavy => "dashHeavy", DashLong => "dashLong", DashLongHeavy => "dashLongHeavy", DotDash => "dotDash", DotDashHeavy => "dotDashHeavy", DotDotDash => "dotDotDash", DotDotDashHeavy => "dotDotDashHeavy", Wavy => "wavy", WavyHeavy => "wavyHeavy", WavyDbl => "wavyDbl" });

slideglance_ooxml::token_enum!(TextStrikeType, "a:ST_TextStrikeType", { NoStrike => "noStrike", SngStrike => "sngStrike", DblStrike => "dblStrike" });

slideglance_ooxml::token_enum!(TextCapsType, "a:ST_TextCapsType", { None => "none", Small => "small", All => "all" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextCharacterPropertiesChoiceChoice {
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
pub enum TextCharacterPropertiesChoice2Choice {
    #[ooxml(child = "a:effectLst")]
    EffectLst(Box<EffectList>),
    #[ooxml(child = "a:effectDag")]
    EffectDag(Box<EffectContainer>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextUnderlineLineFollowText")]
pub struct TextUnderlineLineFollowText {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextCharacterPropertiesChoice3Choice {
    #[ooxml(child = "a:uLnTx")]
    ULnTx(Box<TextUnderlineLineFollowText>),
    #[ooxml(child = "a:uLn")]
    ULn(Box<LineProperties>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextUnderlineFillFollowText")]
pub struct TextUnderlineFillFollowText {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TextUnderlineFillGroupWrapper")]
pub struct TextUnderlineFillGroupWrapper {
    #[ooxml(choice, required)]
    pub choice: Option<TextUnderlineFillGroupWrapperChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextUnderlineFillGroupWrapperChoiceChoice {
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
pub enum TextCharacterPropertiesChoice4Choice {
    #[ooxml(child = "a:uFillTx")]
    UFillTx(Box<TextUnderlineFillFollowText>),
    #[ooxml(child = "a:uFill")]
    UFill(Box<TextUnderlineFillGroupWrapper>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Hyperlink")]
pub struct Hyperlink {
    #[ooxml(attr = "r:id")]
    pub r_id: Option<String>,
    #[ooxml(attr = "invalidUrl")]
    pub invalid_url: Option<String>,
    #[ooxml(attr = "action")]
    pub action: Option<String>,
    #[ooxml(attr = "tgtFrame")]
    pub tgt_frame: Option<String>,
    #[ooxml(attr = "tooltip")]
    pub tooltip: Option<String>,
    #[ooxml(attr = "history")]
    pub history: Option<bool>,
    #[ooxml(attr = "highlightClick")]
    pub highlight_click: Option<bool>,
    #[ooxml(attr = "endSnd")]
    pub end_snd: Option<bool>,
    #[ooxml(child = "a:snd")]
    pub snd: Option<Box<EmbeddedWAVAudioFile>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<HyperlinkExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
