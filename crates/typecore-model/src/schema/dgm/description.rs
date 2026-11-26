//! Schema types `Description` to `OtherwiseChoiceChoice`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Description")]
pub struct Description {
    #[ooxml(attr = "lang")]
    pub lang: Option<String>,
    #[ooxml(attr = "val", required)]
    pub val: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Categories")]
pub struct Categories {
    #[ooxml(child = "dgm:cat")]
    pub cat: Vec<Category>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Category")]
pub struct Category {
    #[ooxml(attr = "type", required)]
    pub type_: Option<String>,
    #[ooxml(attr = "pri", required)]
    pub pri: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_SampleData")]
pub struct SampleData {
    #[ooxml(attr = "useDef")]
    pub use_def: Option<bool>,
    #[ooxml(child = "dgm:dataModel")]
    pub data_model: Option<Box<DataModel>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_DataModel")]
pub struct DataModel {
    #[ooxml(child = "dgm:ptLst", required)]
    pub pt_lst: Option<Box<PtList>>,
    #[ooxml(child = "dgm:cxnLst")]
    pub cxn_lst: Option<Box<CxnList>>,
    #[ooxml(child = "dgm:bg")]
    pub bg: Option<Box<a::BackgroundFormatting>>,
    #[ooxml(child = "dgm:whole")]
    pub whole: Option<Box<a::WholeE2oFormatting>>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<a::DataModelExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_LayoutNode")]
pub struct LayoutNode {
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(attr = "styleLbl")]
    pub style_lbl: Option<String>,
    #[ooxml(attr = "chOrder")]
    pub ch_order: Option<ChildOrderType>,
    #[ooxml(attr = "moveWith")]
    pub move_with: Option<String>,
    #[ooxml(choice)]
    pub choice: Vec<LayoutNodeChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(ChildOrderType, "dgm:ST_ChildOrderType", { B => "b", T => "t" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Algorithm")]
pub struct Algorithm {
    #[ooxml(attr = "type", required)]
    pub type_: Option<AlgorithmType>,
    #[ooxml(attr = "rev")]
    pub rev: Option<i64>,
    #[ooxml(child = "dgm:param")]
    pub param: Vec<Parameter>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(AlgorithmType, "dgm:ST_AlgorithmType", { Composite => "composite", Conn => "conn", Cycle => "cycle", HierChild => "hierChild", HierRoot => "hierRoot", Pyra => "pyra", Lin => "lin", Sp => "sp", Tx => "tx", Snake => "snake" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Parameter")]
pub struct Parameter {
    #[ooxml(attr = "type", required)]
    pub type_: Option<ParameterId>,
    #[ooxml(attr = "val")]
    pub val: Option<ParameterVal>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(ParameterId, "dgm:ST_ParameterId", { HorzAlign => "horzAlign", VertAlign => "vertAlign", ChDir => "chDir", ChAlign => "chAlign", SecChAlign => "secChAlign", LinDir => "linDir", SecLinDir => "secLinDir", StElem => "stElem", BendPt => "bendPt", ConnRout => "connRout", BegSty => "begSty", EndSty => "endSty", Dim => "dim", RotPath => "rotPath", CtrShpMap => "ctrShpMap", NodeHorzAlign => "nodeHorzAlign", NodeVertAlign => "nodeVertAlign", Fallback => "fallback", TxDir => "txDir", PyraAcctPos => "pyraAcctPos", PyraAcctTxMar => "pyraAcctTxMar", TxBlDir => "txBlDir", TxAnchorHorz => "txAnchorHorz", TxAnchorVert => "txAnchorVert", TxAnchorHorzCh => "txAnchorHorzCh", TxAnchorVertCh => "txAnchorVertCh", ParTxLTRAlign => "parTxLTRAlign", ParTxRTLAlign => "parTxRTLAlign", ShpTxLTRAlignCh => "shpTxLTRAlignCh", ShpTxRTLAlignCh => "shpTxRTLAlignCh", AutoTxRot => "autoTxRot", GrDir => "grDir", FlowDir => "flowDir", ContDir => "contDir", Bkpt => "bkpt", Off => "off", HierAlign => "hierAlign", BkPtFixedVal => "bkPtFixedVal", StBulletLvl => "stBulletLvl", StAng => "stAng", SpanAng => "spanAng", Ar => "ar", LnSpPar => "lnSpPar", LnSpAfParP => "lnSpAfParP", LnSpCh => "lnSpCh", LnSpAfChP => "lnSpAfChP", RtShortDist => "rtShortDist", AlignTx => "alignTx", PyraLvlNode => "pyraLvlNode", PyraAcctBkgdNode => "pyraAcctBkgdNode", PyraAcctTxNode => "pyraAcctTxNode", SrcNode => "srcNode", DstNode => "dstNode", BegPts => "begPts", EndPts => "endPts" });

slideglance_ooxml::token_enum!(DiagramHorizontalAlignment, "dgm:ST_DiagramHorizontalAlignment", { L => "l", Ctr => "ctr", R => "r", None => "none" });

slideglance_ooxml::token_enum!(VerticalAlignment, "dgm:ST_VerticalAlignment", { T => "t", Mid => "mid", B => "b", None => "none" });

slideglance_ooxml::token_enum!(ChildDirection, "dgm:ST_ChildDirection", { Horz => "horz", Vert => "vert" });

slideglance_ooxml::token_enum!(ChildAlignment, "dgm:ST_ChildAlignment", { T => "t", B => "b", L => "l", R => "r" });

slideglance_ooxml::token_enum!(SecondaryChildAlignment, "dgm:ST_SecondaryChildAlignment", { None => "none", T => "t", B => "b", L => "l", R => "r" });

slideglance_ooxml::token_enum!(LinearDirection, "dgm:ST_LinearDirection", { FromL => "fromL", FromR => "fromR", FromT => "fromT", FromB => "fromB" });

slideglance_ooxml::token_enum!(SecondaryLinearDirection, "dgm:ST_SecondaryLinearDirection", { None => "none", FromL => "fromL", FromR => "fromR", FromT => "fromT", FromB => "fromB" });

slideglance_ooxml::token_enum!(StartingElement, "dgm:ST_StartingElement", { Node => "node", Trans => "trans" });

slideglance_ooxml::token_enum!(BendPoint, "dgm:ST_BendPoint", { Beg => "beg", Def => "def", End => "end" });

slideglance_ooxml::token_enum!(ConnectorRouting, "dgm:ST_ConnectorRouting", { Stra => "stra", Bend => "bend", Curve => "curve", LongCurve => "longCurve" });

slideglance_ooxml::token_enum!(ArrowheadStyle, "dgm:ST_ArrowheadStyle", { Auto => "auto", Arr => "arr", NoArr => "noArr" });

slideglance_ooxml::token_enum!(ConnectorDimension, "dgm:ST_ConnectorDimension", { V1D => "1D", V2D => "2D", Cust => "cust" });

slideglance_ooxml::token_enum!(RotationPath, "dgm:ST_RotationPath", { None => "none", AlongPath => "alongPath" });

slideglance_ooxml::token_enum!(CenterShapeMapping, "dgm:ST_CenterShapeMapping", { None => "none", FNode => "fNode" });

slideglance_ooxml::token_enum!(NodeHorizontalAlignment, "dgm:ST_NodeHorizontalAlignment", { L => "l", Ctr => "ctr", R => "r" });

slideglance_ooxml::token_enum!(NodeVerticalAlignment, "dgm:ST_NodeVerticalAlignment", { T => "t", Mid => "mid", B => "b" });

slideglance_ooxml::token_enum!(FallbackDimension, "dgm:ST_FallbackDimension", { V1D => "1D", V2D => "2D" });

slideglance_ooxml::token_enum!(TextDirection, "dgm:ST_TextDirection", { FromT => "fromT", FromB => "fromB" });

slideglance_ooxml::token_enum!(PyramidAccentPosition, "dgm:ST_PyramidAccentPosition", { Bef => "bef", Aft => "aft" });

slideglance_ooxml::token_enum!(PyramidAccentTextMargin, "dgm:ST_PyramidAccentTextMargin", { Step => "step", Stack => "stack" });

slideglance_ooxml::token_enum!(TextBlockDirection, "dgm:ST_TextBlockDirection", { Horz => "horz", Vert => "vert" });

slideglance_ooxml::token_enum!(TextAnchorHorizontal, "dgm:ST_TextAnchorHorizontal", { None => "none", Ctr => "ctr" });

slideglance_ooxml::token_enum!(TextAnchorVertical, "dgm:ST_TextAnchorVertical", { T => "t", Mid => "mid", B => "b" });

slideglance_ooxml::token_enum!(DiagramTextAlignment, "dgm:ST_DiagramTextAlignment", { L => "l", Ctr => "ctr", R => "r" });

slideglance_ooxml::token_enum!(AutoTextRotation, "dgm:ST_AutoTextRotation", { None => "none", Upr => "upr", Grav => "grav" });

slideglance_ooxml::token_enum!(GrowDirection, "dgm:ST_GrowDirection", { TL => "tL", TR => "tR", BL => "bL", BR => "bR" });

slideglance_ooxml::token_enum!(FlowDirection, "dgm:ST_FlowDirection", { Row => "row", Col => "col" });

slideglance_ooxml::token_enum!(ContinueDirection, "dgm:ST_ContinueDirection", { RevDir => "revDir", SameDir => "sameDir" });

slideglance_ooxml::token_enum!(Breakpoint, "dgm:ST_Breakpoint", { EndCnv => "endCnv", Bal => "bal", Fixed => "fixed" });

slideglance_ooxml::token_enum!(Offset, "dgm:ST_Offset", { Ctr => "ctr", Off => "off" });

slideglance_ooxml::token_enum!(HierarchyAlignment, "dgm:ST_HierarchyAlignment", { TL => "tL", TR => "tR", TCtrCh => "tCtrCh", TCtrDes => "tCtrDes", BL => "bL", BR => "bR", BCtrCh => "bCtrCh", BCtrDes => "bCtrDes", LT => "lT", LB => "lB", LCtrCh => "lCtrCh", LCtrDes => "lCtrDes", RT => "rT", RB => "rB", RCtrCh => "rCtrCh", RCtrDes => "rCtrDes" });

slideglance_ooxml::token_enum!(ConnectorPoint, "dgm:ST_ConnectorPoint", { Auto => "auto", BCtr => "bCtr", Ctr => "ctr", MidL => "midL", MidR => "midR", TCtr => "tCtr", BL => "bL", BR => "bR", TL => "tL", TR => "tR", Radial => "radial" });

slideglance_ooxml::union_value!(ParameterVal, "dgm:ST_ParameterVal", { token DiagramHorizontalAlignment(DiagramHorizontalAlignment), token VerticalAlignment(VerticalAlignment), token ChildDirection(ChildDirection), token ChildAlignment(ChildAlignment), token SecondaryChildAlignment(SecondaryChildAlignment), token LinearDirection(LinearDirection), token SecondaryLinearDirection(SecondaryLinearDirection), token StartingElement(StartingElement), token BendPoint(BendPoint), token ConnectorRouting(ConnectorRouting), token ArrowheadStyle(ArrowheadStyle), token ConnectorDimension(ConnectorDimension), token RotationPath(RotationPath), token CenterShapeMapping(CenterShapeMapping), token NodeHorizontalAlignment(NodeHorizontalAlignment), token NodeVerticalAlignment(NodeVerticalAlignment), token FallbackDimension(FallbackDimension), token TextDirection(TextDirection), token PyramidAccentPosition(PyramidAccentPosition), token PyramidAccentTextMargin(PyramidAccentTextMargin), token TextBlockDirection(TextBlockDirection), token TextAnchorHorizontal(TextAnchorHorizontal), token TextAnchorVertical(TextAnchorVertical), token DiagramTextAlignment(DiagramTextAlignment), token AutoTextRotation(AutoTextRotation), token GrowDirection(GrowDirection), token FlowDirection(FlowDirection), token ContinueDirection(ContinueDirection), token Breakpoint(Breakpoint), token Offset(Offset), token HierarchyAlignment(HierarchyAlignment), value Integer(i64), value Double(units::XsdDouble), value Boolean(units::XsdBoolean), value String(String), token ConnectorPoint(ConnectorPoint) });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Shape")]
pub struct Shape {
    #[ooxml(attr = "rot")]
    pub rot: Option<units::XsdDouble>,
    #[ooxml(attr = "type")]
    pub type_: Option<LayoutShapeType>,
    #[ooxml(attr = "r:blip")]
    pub r_blip: Option<String>,
    #[ooxml(attr = "zOrderOff")]
    pub z_order_off: Option<i64>,
    #[ooxml(attr = "hideGeom")]
    pub hide_geom: Option<bool>,
    #[ooxml(attr = "lkTxEntry")]
    pub lk_tx_entry: Option<bool>,
    #[ooxml(attr = "blipPhldr")]
    pub blip_phldr: Option<bool>,
    #[ooxml(child = "dgm:adjLst")]
    pub adj_lst: Option<Box<AdjLst>>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(OutputShapeType, "dgm:ST_OutputShapeType", { None => "none", Conn => "conn" });

slideglance_ooxml::union_value!(LayoutShapeType, "dgm:ST_LayoutShapeType", { token ShapeType(a::ShapeType), token OutputShapeType(OutputShapeType) });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_AdjLst")]
pub struct AdjLst {
    #[ooxml(child = "dgm:adj")]
    pub adj: Vec<Adj>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Adj")]
pub struct Adj {
    #[ooxml(attr = "idx", required)]
    pub idx: Option<i64>,
    #[ooxml(attr = "val", required)]
    pub val: Option<units::XsdDouble>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_PresentationOf")]
pub struct PresentationOf {
    #[ooxml(attr = "axis")]
    pub axis: Option<AxisTypes>,
    #[ooxml(attr = "ptType")]
    pub pt_type: Option<ElementTypes>,
    #[ooxml(attr = "hideLastTrans")]
    pub hide_last_trans: Option<String>,
    #[ooxml(attr = "st")]
    pub st: Option<String>,
    #[ooxml(attr = "cnt")]
    pub cnt: Option<String>,
    #[ooxml(attr = "step")]
    pub step: Option<String>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(AxisType, "dgm:ST_AxisType", { SelfValue => "self", Ch => "ch", Des => "des", DesOrSelf => "desOrSelf", Par => "par", Ancst => "ancst", AncstOrSelf => "ancstOrSelf", FollowSib => "followSib", PrecedSib => "precedSib", Follow => "follow", Preced => "preced", Root => "root", None => "none" });

slideglance_ooxml::token_list!(AxisTypes, "dgm:ST_AxisTypes", AxisType);

slideglance_ooxml::token_enum!(ElementType, "dgm:ST_ElementType", { All => "all", Doc => "doc", Node => "node", Norm => "norm", NonNorm => "nonNorm", Asst => "asst", NonAsst => "nonAsst", ParTrans => "parTrans", Pres => "pres", SibTrans => "sibTrans" });

slideglance_ooxml::token_list!(ElementTypes, "dgm:ST_ElementTypes", ElementType);

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Constraints")]
pub struct Constraints {
    #[ooxml(child = "dgm:constr")]
    pub constr: Vec<Constraint>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Constraint")]
pub struct Constraint {
    #[ooxml(attr = "type", required)]
    pub type_: Option<ConstraintType>,
    #[ooxml(attr = "for")]
    pub for_: Option<ConstraintRelationship>,
    #[ooxml(attr = "forName")]
    pub for_name: Option<String>,
    #[ooxml(attr = "ptType")]
    pub pt_type: Option<ElementType>,
    #[ooxml(attr = "refType")]
    pub ref_type: Option<ConstraintType>,
    #[ooxml(attr = "refFor")]
    pub ref_for: Option<ConstraintRelationship>,
    #[ooxml(attr = "refForName")]
    pub ref_for_name: Option<String>,
    #[ooxml(attr = "refPtType")]
    pub ref_pt_type: Option<ElementType>,
    #[ooxml(attr = "op")]
    pub op: Option<BoolOperator>,
    #[ooxml(attr = "val")]
    pub val: Option<units::XsdDouble>,
    #[ooxml(attr = "fact")]
    pub fact: Option<units::XsdDouble>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(ConstraintType, "dgm:ST_ConstraintType", { None => "none", AlignOff => "alignOff", BegMarg => "begMarg", BendDist => "bendDist", BegPad => "begPad", B => "b", BMarg => "bMarg", BOff => "bOff", CtrX => "ctrX", CtrXOff => "ctrXOff", CtrY => "ctrY", CtrYOff => "ctrYOff", ConnDist => "connDist", Diam => "diam", EndMarg => "endMarg", EndPad => "endPad", H => "h", HArH => "hArH", HOff => "hOff", L => "l", LMarg => "lMarg", LOff => "lOff", R => "r", RMarg => "rMarg", ROff => "rOff", PrimFontSz => "primFontSz", PyraAcctRatio => "pyraAcctRatio", SecFontSz => "secFontSz", SibSp => "sibSp", SecSibSp => "secSibSp", Sp => "sp", StemThick => "stemThick", T => "t", TMarg => "tMarg", TOff => "tOff", UserA => "userA", UserB => "userB", UserC => "userC", UserD => "userD", UserE => "userE", UserF => "userF", UserG => "userG", UserH => "userH", UserI => "userI", UserJ => "userJ", UserK => "userK", UserL => "userL", UserM => "userM", UserN => "userN", UserO => "userO", UserP => "userP", UserQ => "userQ", UserR => "userR", UserS => "userS", UserT => "userT", UserU => "userU", UserV => "userV", UserW => "userW", UserX => "userX", UserY => "userY", UserZ => "userZ", W => "w", WArH => "wArH", WOff => "wOff" });

slideglance_ooxml::token_enum!(ConstraintRelationship, "dgm:ST_ConstraintRelationship", { SelfValue => "self", Ch => "ch", Des => "des" });

slideglance_ooxml::token_enum!(BoolOperator, "dgm:ST_BoolOperator", { None => "none", Equ => "equ", Gte => "gte", Lte => "lte" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Rules")]
pub struct Rules {
    #[ooxml(child = "dgm:rule")]
    pub rule: Vec<NumericRule>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_NumericRule")]
pub struct NumericRule {
    #[ooxml(attr = "type", required)]
    pub type_: Option<ConstraintType>,
    #[ooxml(attr = "for")]
    pub for_: Option<ConstraintRelationship>,
    #[ooxml(attr = "forName")]
    pub for_name: Option<String>,
    #[ooxml(attr = "ptType")]
    pub pt_type: Option<ElementType>,
    #[ooxml(attr = "val")]
    pub val: Option<units::XsdDouble>,
    #[ooxml(attr = "fact")]
    pub fact: Option<units::XsdDouble>,
    #[ooxml(attr = "max")]
    pub max: Option<units::XsdDouble>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_ForEach")]
pub struct ForEach {
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(attr = "ref")]
    pub ref_: Option<String>,
    #[ooxml(attr = "axis")]
    pub axis: Option<AxisTypes>,
    #[ooxml(attr = "ptType")]
    pub pt_type: Option<ElementTypes>,
    #[ooxml(attr = "hideLastTrans")]
    pub hide_last_trans: Option<String>,
    #[ooxml(attr = "st")]
    pub st: Option<String>,
    #[ooxml(attr = "cnt")]
    pub cnt: Option<String>,
    #[ooxml(attr = "step")]
    pub step: Option<String>,
    #[ooxml(choice)]
    pub choice: Vec<ForEachChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Choose")]
pub struct Choose {
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(child = "dgm:if", required)]
    pub if_: Vec<When>,
    #[ooxml(child = "dgm:else")]
    pub else_: Option<Box<Otherwise>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_When")]
pub struct When {
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(attr = "axis")]
    pub axis: Option<AxisTypes>,
    #[ooxml(attr = "ptType")]
    pub pt_type: Option<ElementTypes>,
    #[ooxml(attr = "hideLastTrans")]
    pub hide_last_trans: Option<String>,
    #[ooxml(attr = "st")]
    pub st: Option<String>,
    #[ooxml(attr = "cnt")]
    pub cnt: Option<String>,
    #[ooxml(attr = "step")]
    pub step: Option<String>,
    #[ooxml(attr = "func", required)]
    pub func: Option<FunctionType>,
    #[ooxml(attr = "arg")]
    pub arg: Option<FunctionArgument>,
    #[ooxml(attr = "op", required)]
    pub op: Option<FunctionOperator>,
    #[ooxml(attr = "val", required)]
    pub val: Option<FunctionValue>,
    #[ooxml(choice)]
    pub choice: Vec<WhenChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(FunctionType, "dgm:ST_FunctionType", { Cnt => "cnt", Pos => "pos", RevPos => "revPos", PosEven => "posEven", PosOdd => "posOdd", Var => "var", Depth => "depth", MaxDepth => "maxDepth" });

slideglance_ooxml::token_enum!(VariableType, "dgm:ST_VariableType", { None => "none", OrgChart => "orgChart", ChMax => "chMax", ChPref => "chPref", BulEnabled => "bulEnabled", Dir => "dir", HierBranch => "hierBranch", AnimOne => "animOne", AnimLvl => "animLvl", ResizeHandles => "resizeHandles" });

slideglance_ooxml::union_value!(FunctionArgument, "dgm:ST_FunctionArgument", { token VariableType(VariableType) });

slideglance_ooxml::token_enum!(FunctionOperator, "dgm:ST_FunctionOperator", { Equ => "equ", Neq => "neq", Gt => "gt", Lt => "lt", Gte => "gte", Lte => "lte" });

slideglance_ooxml::union_value!(FunctionValue, "dgm:ST_FunctionValue", { value Integer(i64), value Boolean(units::XsdBoolean), token Direction2(Direction2), token HierBranchStyle2(HierBranchStyle2), token AnimOneStr(AnimOneStr), token AnimLvlStr(AnimLvlStr), token ResizeHandlesStr(ResizeHandlesStr) });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum WhenChoiceChoice {
    #[ooxml(child = "dgm:alg")]
    Alg(Box<Algorithm>),
    #[ooxml(child = "dgm:shape")]
    Shape(Box<Shape>),
    #[ooxml(child = "dgm:presOf")]
    PresOf(Box<PresentationOf>),
    #[ooxml(child = "dgm:constrLst")]
    ConstrLst(Box<Constraints>),
    #[ooxml(child = "dgm:ruleLst")]
    RuleLst(Box<Rules>),
    #[ooxml(child = "dgm:forEach")]
    ForEach(Box<ForEach>),
    #[ooxml(child = "dgm:layoutNode")]
    LayoutNode(Box<LayoutNode>),
    #[ooxml(child = "dgm:choose")]
    Choose(Box<Choose>),
    #[ooxml(child = "dgm:extLst")]
    ExtLst(Box<a::OfficeArtExtensionList>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Otherwise")]
pub struct Otherwise {
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(choice)]
    pub choice: Vec<OtherwiseChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum OtherwiseChoiceChoice {
    #[ooxml(child = "dgm:alg")]
    Alg(Box<Algorithm>),
    #[ooxml(child = "dgm:shape")]
    Shape(Box<Shape>),
    #[ooxml(child = "dgm:presOf")]
    PresOf(Box<PresentationOf>),
    #[ooxml(child = "dgm:constrLst")]
    ConstrLst(Box<Constraints>),
    #[ooxml(child = "dgm:ruleLst")]
    RuleLst(Box<Rules>),
    #[ooxml(child = "dgm:forEach")]
    ForEach(Box<ForEach>),
    #[ooxml(child = "dgm:layoutNode")]
    LayoutNode(Box<LayoutNode>),
    #[ooxml(child = "dgm:choose")]
    Choose(Box<Choose>),
    #[ooxml(child = "dgm:extLst")]
    ExtLst(Box<a::OfficeArtExtensionList>),
}
