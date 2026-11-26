//! Schema types `FuncPr` to `RChoiceChoice`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_FuncPr")]
pub struct FuncPr {
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_GroupChr")]
pub struct GroupChr {
    #[ooxml(child = "m:groupChrPr")]
    pub group_chr_pr: Option<Box<GroupChrPr>>,
    #[ooxml(child = "m:e", required)]
    pub e: Option<Box<OMathArg>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_GroupChrPr")]
pub struct GroupChrPr {
    #[ooxml(child = "m:chr")]
    pub chr: Option<Box<Char>>,
    #[ooxml(child = "m:pos")]
    pub pos: Option<Box<TopBot>>,
    #[ooxml(child = "m:vertJc")]
    pub vert_jc: Option<Box<TopBot>>,
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_LimLow")]
pub struct LimLow {
    #[ooxml(child = "m:limLowPr")]
    pub lim_low_pr: Option<Box<LimLowPr>>,
    #[ooxml(child = "m:e", required)]
    pub e: Option<Box<OMathArg>>,
    #[ooxml(child = "m:lim", required)]
    pub lim: Option<Box<OMathArg>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_LimLowPr")]
pub struct LimLowPr {
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_LimUpp")]
pub struct LimUpp {
    #[ooxml(child = "m:limUppPr")]
    pub lim_upp_pr: Option<Box<LimUppPr>>,
    #[ooxml(child = "m:e", required)]
    pub e: Option<Box<OMathArg>>,
    #[ooxml(child = "m:lim", required)]
    pub lim: Option<Box<OMathArg>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_LimUppPr")]
pub struct LimUppPr {
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_M")]
pub struct M {
    #[ooxml(child = "m:mPr")]
    pub m_pr: Option<Box<MPr>>,
    #[ooxml(child = "m:mr", required)]
    pub mr: Vec<MR>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_MPr")]
pub struct MPr {
    #[ooxml(child = "m:baseJc")]
    pub base_jc: Option<Box<YAlign>>,
    #[ooxml(child = "m:plcHide")]
    pub plc_hide: Option<Box<OnOff>>,
    #[ooxml(child = "m:rSpRule")]
    pub r_sp_rule: Option<Box<SpacingRule>>,
    #[ooxml(child = "m:cGpRule")]
    pub c_gp_rule: Option<Box<SpacingRule>>,
    #[ooxml(child = "m:rSp")]
    pub r_sp: Option<Box<UnSignedInteger>>,
    #[ooxml(child = "m:cSp")]
    pub c_sp: Option<Box<UnSignedInteger>>,
    #[ooxml(child = "m:cGp")]
    pub c_gp: Option<Box<UnSignedInteger>>,
    #[ooxml(child = "m:mcs")]
    pub mcs: Option<Box<MCS>>,
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_MCS")]
pub struct MCS {
    #[ooxml(child = "m:mc", required)]
    pub mc: Vec<MC>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_MC")]
pub struct MC {
    #[ooxml(child = "m:mcPr")]
    pub mc_pr: Option<Box<MCPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_MCPr")]
pub struct MCPr {
    #[ooxml(child = "m:count")]
    pub count: Option<Box<Integer255>>,
    #[ooxml(child = "m:mcJc")]
    pub mc_jc: Option<Box<XAlign>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_XAlign")]
pub struct XAlign {
    #[ooxml(attr = "m:val", required)]
    pub val: Option<XAlign2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(XAlign2, "m:ST_XAlign", { Left => "left", Center => "center", Right => "right" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_MR")]
pub struct MR {
    #[ooxml(child = "m:e", required)]
    pub e: Vec<OMathArg>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_Nary")]
pub struct Nary {
    #[ooxml(child = "m:naryPr")]
    pub nary_pr: Option<Box<NaryPr>>,
    #[ooxml(child = "m:sub", required)]
    pub sub: Option<Box<OMathArg>>,
    #[ooxml(child = "m:sup", required)]
    pub sup: Option<Box<OMathArg>>,
    #[ooxml(child = "m:e", required)]
    pub e: Option<Box<OMathArg>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_NaryPr")]
pub struct NaryPr {
    #[ooxml(child = "m:chr")]
    pub chr: Option<Box<Char>>,
    #[ooxml(child = "m:limLoc")]
    pub lim_loc: Option<Box<LimLoc>>,
    #[ooxml(child = "m:grow")]
    pub grow: Option<Box<OnOff>>,
    #[ooxml(child = "m:subHide")]
    pub sub_hide: Option<Box<OnOff>>,
    #[ooxml(child = "m:supHide")]
    pub sup_hide: Option<Box<OnOff>>,
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_Phant")]
pub struct Phant {
    #[ooxml(child = "m:phantPr")]
    pub phant_pr: Option<Box<PhantPr>>,
    #[ooxml(child = "m:e", required)]
    pub e: Option<Box<OMathArg>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_PhantPr")]
pub struct PhantPr {
    #[ooxml(child = "m:show")]
    pub show: Option<Box<OnOff>>,
    #[ooxml(child = "m:zeroWid")]
    pub zero_wid: Option<Box<OnOff>>,
    #[ooxml(child = "m:zeroAsc")]
    pub zero_asc: Option<Box<OnOff>>,
    #[ooxml(child = "m:zeroDesc")]
    pub zero_desc: Option<Box<OnOff>>,
    #[ooxml(child = "m:transp")]
    pub transp: Option<Box<OnOff>>,
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_Rad")]
pub struct Rad {
    #[ooxml(child = "m:radPr")]
    pub rad_pr: Option<Box<RadPr>>,
    #[ooxml(child = "m:deg", required)]
    pub deg: Option<Box<OMathArg>>,
    #[ooxml(child = "m:e", required)]
    pub e: Option<Box<OMathArg>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_RadPr")]
pub struct RadPr {
    #[ooxml(child = "m:degHide")]
    pub deg_hide: Option<Box<OnOff>>,
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_SPre")]
pub struct SPre {
    #[ooxml(child = "m:sPrePr")]
    pub s_pre_pr: Option<Box<SPrePr>>,
    #[ooxml(child = "m:sub", required)]
    pub sub: Option<Box<OMathArg>>,
    #[ooxml(child = "m:sup", required)]
    pub sup: Option<Box<OMathArg>>,
    #[ooxml(child = "m:e", required)]
    pub e: Option<Box<OMathArg>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_SPrePr")]
pub struct SPrePr {
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_SSub")]
pub struct SSub {
    #[ooxml(child = "m:sSubPr")]
    pub s_sub_pr: Option<Box<SSubPr>>,
    #[ooxml(child = "m:e", required)]
    pub e: Option<Box<OMathArg>>,
    #[ooxml(child = "m:sub", required)]
    pub sub: Option<Box<OMathArg>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_SSubPr")]
pub struct SSubPr {
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_SSubSup")]
pub struct SSubSup {
    #[ooxml(child = "m:sSubSupPr")]
    pub s_sub_sup_pr: Option<Box<SSubSupPr>>,
    #[ooxml(child = "m:e", required)]
    pub e: Option<Box<OMathArg>>,
    #[ooxml(child = "m:sub", required)]
    pub sub: Option<Box<OMathArg>>,
    #[ooxml(child = "m:sup", required)]
    pub sup: Option<Box<OMathArg>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_SSubSupPr")]
pub struct SSubSupPr {
    #[ooxml(child = "m:alnScr")]
    pub aln_scr: Option<Box<OnOff>>,
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_SSup")]
pub struct SSup {
    #[ooxml(child = "m:sSupPr")]
    pub s_sup_pr: Option<Box<SSupPr>>,
    #[ooxml(child = "m:e", required)]
    pub e: Option<Box<OMathArg>>,
    #[ooxml(child = "m:sup", required)]
    pub sup: Option<Box<OMathArg>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_SSupPr")]
pub struct SSupPr {
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_R")]
pub struct R {
    #[ooxml(child = "m:rPr")]
    pub r_pr: Option<Box<RPR>>,
    /// The host's run properties, which the schema leaves to the host document
    /// (`w:EG_RPr` in WordprocessingML); a presentation writes DrawingML ones here.
    #[ooxml(child = "a:rPr")]
    pub a_r_pr: Option<Box<a::TextCharacterProperties>>,
    #[ooxml(choice)]
    pub choice: Vec<RChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_RPR")]
pub struct RPR {
    #[ooxml(child = "m:lit")]
    pub lit: Option<Box<OnOff>>,
    #[ooxml(child = "m:nor")]
    pub nor: Option<Box<OnOff>>,
    #[ooxml(child = "m:scr")]
    pub scr: Option<Box<Script>>,
    #[ooxml(child = "m:sty")]
    pub sty: Option<Box<Style>>,
    #[ooxml(child = "m:brk")]
    pub brk: Option<Box<ManualBreak>>,
    #[ooxml(child = "m:aln")]
    pub aln: Option<Box<OnOff>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_Script")]
pub struct Script {
    #[ooxml(attr = "m:val", required)]
    pub val: Option<Script2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(Script2, "m:ST_Script", { Roman => "roman", Script => "script", Fraktur => "fraktur", DoubleStruck => "double-struck", SansSerif => "sans-serif", Monospace => "monospace" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_Style")]
pub struct Style {
    #[ooxml(attr = "m:val", required)]
    pub val: Option<Style2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(Style2, "m:ST_Style", { P => "p", B => "b", I => "i", Bi => "bi" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_Text")]
pub struct Text {
    #[ooxml(attr = "xml:space")]
    pub xml_space: Option<String>,
    #[ooxml(attr = "?:space")]
    pub space: Option<String>,
    #[ooxml(text)]
    pub text: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum RChoiceChoice {
    #[ooxml(child = "m:t")]
    T(Box<Text>),
}
