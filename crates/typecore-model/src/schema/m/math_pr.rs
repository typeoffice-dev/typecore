//! Schema types `MathPr` to `Func`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_MathPr")]
pub struct MathPr {
    #[ooxml(child = "m:mathFont")]
    pub math_font: Option<Box<StringElement>>,
    #[ooxml(child = "m:brkBin")]
    pub brk_bin: Option<Box<BreakBin>>,
    #[ooxml(child = "m:brkBinSub")]
    pub brk_bin_sub: Option<Box<BreakBinSub>>,
    #[ooxml(child = "m:smallFrac")]
    pub small_frac: Option<Box<OnOff>>,
    #[ooxml(child = "m:dispDef")]
    pub disp_def: Option<Box<OnOff>>,
    #[ooxml(child = "m:lMargin")]
    pub l_margin: Option<Box<TwipsMeasure>>,
    #[ooxml(child = "m:rMargin")]
    pub r_margin: Option<Box<TwipsMeasure>>,
    #[ooxml(child = "m:defJc")]
    pub def_jc: Option<Box<OMathJc>>,
    #[ooxml(child = "m:preSp")]
    pub pre_sp: Option<Box<TwipsMeasure>>,
    #[ooxml(child = "m:postSp")]
    pub post_sp: Option<Box<TwipsMeasure>>,
    #[ooxml(child = "m:interSp")]
    pub inter_sp: Option<Box<TwipsMeasure>>,
    #[ooxml(child = "m:intraSp")]
    pub intra_sp: Option<Box<TwipsMeasure>>,
    #[ooxml(choice)]
    pub choice: Option<MathPrChoiceChoice>,
    #[ooxml(child = "m:intLim")]
    pub int_lim: Option<Box<LimLoc>>,
    #[ooxml(child = "m:naryLim")]
    pub nary_lim: Option<Box<LimLoc>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_BreakBin")]
pub struct BreakBin {
    #[ooxml(attr = "m:val")]
    pub val: Option<BreakBin2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(BreakBin2, "m:ST_BreakBin", { Before => "before", After => "after", Repeat => "repeat" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_BreakBinSub")]
pub struct BreakBinSub {
    #[ooxml(attr = "m:val", required)]
    pub val: Option<BreakBinSub2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(BreakBinSub2, "m:ST_BreakBinSub", { V => "--", V2 => "-+", V3 => "+-" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_OnOff")]
pub struct OnOff {
    #[ooxml(attr = "m:val")]
    pub val: Option<units::OnOff>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(OnOff2, "m:ST_OnOff", { True => "true", False => "false", On => "on", Off => "off", V0 => "0", V1 => "1" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_TwipsMeasure")]
pub struct TwipsMeasure {
    #[ooxml(attr = "m:val", required)]
    pub val: Option<units::Twips>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_OMathJc")]
pub struct OMathJc {
    #[ooxml(attr = "m:val", required)]
    pub val: Option<Jc>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(Jc, "m:ST_Jc", { Left => "left", Right => "right", Center => "center", CenterGroup => "centerGroup" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum MathPrChoiceChoice {
    #[ooxml(child = "m:wrapIndent")]
    WrapIndent(Box<TwipsMeasure>),
    #[ooxml(child = "m:wrapRight")]
    WrapRight(Box<OnOff>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_LimLoc")]
pub struct LimLoc {
    #[ooxml(attr = "m:val", required)]
    pub val: Option<LimLoc2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(LimLoc2, "m:ST_LimLoc", { UndOvr => "undOvr", SubSup => "subSup" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_OMathPara")]
pub struct OMathPara {
    #[ooxml(child = "m:oMathParaPr")]
    pub o_math_para_pr: Option<Box<OMathParaPr>>,
    #[ooxml(choice, required)]
    pub choice: Vec<OMathParaChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_OMathParaPr")]
pub struct OMathParaPr {
    #[ooxml(child = "m:jc")]
    pub jc: Option<Box<OMathJc>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_OMath")]
pub struct OMath {
    #[ooxml(choice)]
    pub choice: Vec<OMathChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_Acc")]
pub struct Acc {
    #[ooxml(child = "m:accPr")]
    pub acc_pr: Option<Box<AccPr>>,
    #[ooxml(child = "m:e", required)]
    pub e: Option<Box<OMathArg>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_AccPr")]
pub struct AccPr {
    #[ooxml(child = "m:chr")]
    pub chr: Option<Box<Char>>,
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_Char")]
pub struct Char {
    #[ooxml(attr = "m:val", required)]
    pub val: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_CtrlPr")]
pub struct CtrlPr {
    /// The host's run properties for the control character, which the schema
    /// leaves to the host document (`w:EG_RPrMath`); a presentation writes DrawingML
    /// ones here.
    #[ooxml(child = "a:rPr")]
    pub a_r_pr: Option<Box<a::TextCharacterProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_OMathArg")]
pub struct OMathArg {
    #[ooxml(child = "m:argPr")]
    pub arg_pr: Option<Box<OMathArgPr>>,
    #[ooxml(choice)]
    pub choice: Vec<OMathArgChoiceChoice>,
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_OMathArgPr")]
pub struct OMathArgPr {
    #[ooxml(child = "m:argSz")]
    pub arg_sz: Option<Box<Integer2>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_Integer2")]
pub struct Integer2 {
    #[ooxml(attr = "m:val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_Bar")]
pub struct Bar {
    #[ooxml(child = "m:barPr")]
    pub bar_pr: Option<Box<BarPr>>,
    #[ooxml(child = "m:e", required)]
    pub e: Option<Box<OMathArg>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_BarPr")]
pub struct BarPr {
    #[ooxml(child = "m:pos")]
    pub pos: Option<Box<TopBot>>,
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_TopBot")]
pub struct TopBot {
    #[ooxml(attr = "m:val", required)]
    pub val: Option<TopBot2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(TopBot2, "m:ST_TopBot", { Top => "top", Bot => "bot" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_Box")]
pub struct BoxElement {
    #[ooxml(child = "m:boxPr")]
    pub box_pr: Option<Box<BoxPr>>,
    #[ooxml(child = "m:e", required)]
    pub e: Option<Box<OMathArg>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_BoxPr")]
pub struct BoxPr {
    #[ooxml(child = "m:opEmu")]
    pub op_emu: Option<Box<OnOff>>,
    #[ooxml(child = "m:noBreak")]
    pub no_break: Option<Box<OnOff>>,
    #[ooxml(child = "m:diff")]
    pub diff: Option<Box<OnOff>>,
    #[ooxml(child = "m:brk")]
    pub brk: Option<Box<ManualBreak>>,
    #[ooxml(child = "m:aln")]
    pub aln: Option<Box<OnOff>>,
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_ManualBreak")]
pub struct ManualBreak {
    #[ooxml(attr = "m:alnAt")]
    pub aln_at: Option<i64>,
    #[ooxml(attr = "m:val")]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_BorderBox")]
pub struct BorderBox {
    #[ooxml(child = "m:borderBoxPr")]
    pub border_box_pr: Option<Box<BorderBoxPr>>,
    #[ooxml(child = "m:e", required)]
    pub e: Option<Box<OMathArg>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_BorderBoxPr")]
pub struct BorderBoxPr {
    #[ooxml(child = "m:hideTop")]
    pub hide_top: Option<Box<OnOff>>,
    #[ooxml(child = "m:hideBot")]
    pub hide_bot: Option<Box<OnOff>>,
    #[ooxml(child = "m:hideLeft")]
    pub hide_left: Option<Box<OnOff>>,
    #[ooxml(child = "m:hideRight")]
    pub hide_right: Option<Box<OnOff>>,
    #[ooxml(child = "m:strikeH")]
    pub strike_h: Option<Box<OnOff>>,
    #[ooxml(child = "m:strikeV")]
    pub strike_v: Option<Box<OnOff>>,
    #[ooxml(child = "m:strikeBLTR")]
    pub strike_bltr: Option<Box<OnOff>>,
    #[ooxml(child = "m:strikeTLBR")]
    pub strike_tlbr: Option<Box<OnOff>>,
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_D")]
pub struct D {
    #[ooxml(child = "m:dPr")]
    pub d_pr: Option<Box<DPr>>,
    #[ooxml(child = "m:e", required)]
    pub e: Vec<OMathArg>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_DPr")]
pub struct DPr {
    #[ooxml(child = "m:begChr")]
    pub beg_chr: Option<Box<Char>>,
    #[ooxml(child = "m:sepChr")]
    pub sep_chr: Option<Box<Char>>,
    #[ooxml(child = "m:endChr")]
    pub end_chr: Option<Box<Char>>,
    #[ooxml(child = "m:grow")]
    pub grow: Option<Box<OnOff>>,
    #[ooxml(child = "m:shp")]
    pub shp: Option<Box<Shp>>,
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_Shp")]
pub struct Shp {
    #[ooxml(attr = "m:val", required)]
    pub val: Option<Shp2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(Shp2, "m:ST_Shp", { Centered => "centered", Match => "match" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_EqArr")]
pub struct EqArr {
    #[ooxml(child = "m:eqArrPr")]
    pub eq_arr_pr: Option<Box<EqArrPr>>,
    #[ooxml(child = "m:e", required)]
    pub e: Vec<OMathArg>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_EqArrPr")]
pub struct EqArrPr {
    #[ooxml(child = "m:baseJc")]
    pub base_jc: Option<Box<YAlign>>,
    #[ooxml(child = "m:maxDist")]
    pub max_dist: Option<Box<OnOff>>,
    #[ooxml(child = "m:objDist")]
    pub obj_dist: Option<Box<OnOff>>,
    #[ooxml(child = "m:rSpRule")]
    pub r_sp_rule: Option<Box<SpacingRule>>,
    #[ooxml(child = "m:rSp")]
    pub r_sp: Option<Box<UnSignedInteger>>,
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_YAlign")]
pub struct YAlign {
    #[ooxml(attr = "m:val", required)]
    pub val: Option<YAlign2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(YAlign2, "m:ST_YAlign", { Top => "top", Center => "center", Bottom => "bottom", Bot => "bot" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_SpacingRule")]
pub struct SpacingRule {
    #[ooxml(attr = "m:val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_F")]
pub struct F {
    #[ooxml(child = "m:fPr")]
    pub f_pr: Option<Box<FPr>>,
    #[ooxml(child = "m:num", required)]
    pub num: Option<Box<OMathArg>>,
    #[ooxml(child = "m:den", required)]
    pub den: Option<Box<OMathArg>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_FPr")]
pub struct FPr {
    #[ooxml(child = "m:type")]
    pub type_: Option<Box<FType>>,
    #[ooxml(child = "m:ctrlPr")]
    pub ctrl_pr: Option<Box<CtrlPr>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_FType")]
pub struct FType {
    #[ooxml(attr = "m:val", required)]
    pub val: Option<FType2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(FType2, "m:ST_FType", { Bar => "bar", Skw => "skw", Lin => "lin", NoBar => "noBar" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "m:CT_Func")]
pub struct Func {
    #[ooxml(child = "m:funcPr")]
    pub func_pr: Option<Box<FuncPr>>,
    #[ooxml(child = "m:fName", required)]
    pub f_name: Option<Box<OMathArg>>,
    #[ooxml(child = "m:e", required)]
    pub e: Option<Box<OMathArg>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
