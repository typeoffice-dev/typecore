//! Schema types `OfficeArtExtensionList` to `Percentage`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_OfficeArtExtensionList")]
pub struct OfficeArtExtensionList {
    #[ooxml(child = "a:ext")]
    pub ext: Vec<OfficeArtExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_OfficeArtExtension")]
pub struct OfficeArtExtension {
    #[ooxml(attr = "uri")]
    pub uri: Option<String>,
    #[ooxml(choice)]
    pub content: Vec<OfficeArtExtensionContentChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ChartShapeProperties")]
pub struct ChartShapeProperties {
    #[ooxml(attr = "bwMode")]
    pub bw_mode: Option<BlackWhiteMode>,
    #[ooxml(child = "a:xfrm")]
    pub xfrm: Option<Box<Transform2D>>,
    #[ooxml(choice)]
    pub choice: Option<ChartShapePropertiesChoiceChoice>,
    #[ooxml(choice)]
    pub choice_2: Option<ChartShapePropertiesChoice2Choice>,
    #[ooxml(child = "a:ln")]
    pub ln: Option<Box<LineProperties>>,
    #[ooxml(choice)]
    pub choice_3: Option<ChartShapePropertiesChoice3Choice>,
    #[ooxml(child = "a:scene3d")]
    pub scene3d: Option<Box<Scene3D>>,
    #[ooxml(child = "a:sp3d")]
    pub sp3d: Option<Box<Shape3D>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(BlackWhiteMode, "a:ST_BlackWhiteMode", { Clr => "clr", Auto => "auto", Gray => "gray", LtGray => "ltGray", InvGray => "invGray", GrayWhite => "grayWhite", BlackGray => "blackGray", BlackWhite => "blackWhite", Black => "black", White => "white", Hidden => "hidden" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Transform2D")]
pub struct Transform2D {
    #[ooxml(attr = "rot")]
    pub rot: Option<units::Angle>,
    #[ooxml(attr = "flipH")]
    pub flip_h: Option<bool>,
    #[ooxml(attr = "flipV")]
    pub flip_v: Option<bool>,
    #[ooxml(child = "a:off")]
    pub off: Option<Box<Point2D>>,
    #[ooxml(child = "a:ext")]
    pub ext: Option<Box<PositiveSize2D>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Point2D")]
pub struct Point2D {
    #[ooxml(attr = "x", required)]
    pub x: Option<units::Emu>,
    #[ooxml(attr = "y", required)]
    pub y: Option<units::Emu>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PositiveSize2D")]
pub struct PositiveSize2D {
    #[ooxml(attr = "cx", required)]
    pub cx: Option<units::Emu>,
    #[ooxml(attr = "cy", required)]
    pub cy: Option<units::Emu>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_CustomGeometry2D")]
pub struct CustomGeometry2D {
    #[ooxml(child = "a:avLst")]
    pub av_lst: Option<Box<GeomGuideList>>,
    #[ooxml(child = "a:gdLst")]
    pub gd_lst: Option<Box<GeomGuideList>>,
    #[ooxml(child = "a:ahLst")]
    pub ah_lst: Option<Box<AdjustHandleList>>,
    #[ooxml(child = "a:cxnLst")]
    pub cxn_lst: Option<Box<ConnectionSiteList>>,
    #[ooxml(child = "a:rect")]
    pub rect: Option<Box<GeomRect>>,
    #[ooxml(child = "a:pathLst", required)]
    pub path_lst: Option<Box<Path2DList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GeomGuideList")]
pub struct GeomGuideList {
    #[ooxml(child = "a:gd")]
    pub gd: Vec<GeomGuide>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GeomGuide")]
pub struct GeomGuide {
    #[ooxml(attr = "name", required)]
    pub name: Option<String>,
    #[ooxml(attr = "fmla", required)]
    pub fmla: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AdjustHandleList")]
pub struct AdjustHandleList {
    #[ooxml(choice)]
    pub choice: Vec<AdjustHandleListChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_XYAdjustHandle")]
pub struct XYAdjustHandle {
    #[ooxml(attr = "gdRefX")]
    pub gd_ref_x: Option<String>,
    #[ooxml(attr = "minX")]
    pub min_x: Option<units::AdjCoordinate>,
    #[ooxml(attr = "maxX")]
    pub max_x: Option<units::AdjCoordinate>,
    #[ooxml(attr = "gdRefY")]
    pub gd_ref_y: Option<String>,
    #[ooxml(attr = "minY")]
    pub min_y: Option<units::AdjCoordinate>,
    #[ooxml(attr = "maxY")]
    pub max_y: Option<units::AdjCoordinate>,
    #[ooxml(child = "a:pos", required)]
    pub pos: Option<Box<AdjPoint2D>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_AdjPoint2D")]
pub struct AdjPoint2D {
    #[ooxml(attr = "x", required)]
    pub x: Option<units::AdjCoordinate>,
    #[ooxml(attr = "y", required)]
    pub y: Option<units::AdjCoordinate>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PolarAdjustHandle")]
pub struct PolarAdjustHandle {
    #[ooxml(attr = "gdRefR")]
    pub gd_ref_r: Option<String>,
    #[ooxml(attr = "minR")]
    pub min_r: Option<units::AdjCoordinate>,
    #[ooxml(attr = "maxR")]
    pub max_r: Option<units::AdjCoordinate>,
    #[ooxml(attr = "gdRefAng")]
    pub gd_ref_ang: Option<String>,
    #[ooxml(attr = "minAng")]
    pub min_ang: Option<String>,
    #[ooxml(attr = "maxAng")]
    pub max_ang: Option<String>,
    #[ooxml(child = "a:pos", required)]
    pub pos: Option<Box<AdjPoint2D>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum AdjustHandleListChoiceChoice {
    #[ooxml(child = "a:ahXY")]
    AhXY(Box<XYAdjustHandle>),
    #[ooxml(child = "a:ahPolar")]
    AhPolar(Box<PolarAdjustHandle>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ConnectionSiteList")]
pub struct ConnectionSiteList {
    #[ooxml(child = "a:cxn")]
    pub cxn: Vec<ConnectionSite>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ConnectionSite")]
pub struct ConnectionSite {
    #[ooxml(attr = "ang", required)]
    pub ang: Option<String>,
    #[ooxml(child = "a:pos", required)]
    pub pos: Option<Box<AdjPoint2D>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GeomRect")]
pub struct GeomRect {
    #[ooxml(attr = "l", required)]
    pub l: Option<units::AdjCoordinate>,
    #[ooxml(attr = "t", required)]
    pub t: Option<units::AdjCoordinate>,
    #[ooxml(attr = "r", required)]
    pub r: Option<units::AdjCoordinate>,
    #[ooxml(attr = "b", required)]
    pub b: Option<units::AdjCoordinate>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Path2DList")]
pub struct Path2DList {
    #[ooxml(child = "a:path")]
    pub path: Vec<Path2D>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Path2D")]
pub struct Path2D {
    #[ooxml(attr = "w")]
    pub w: Option<units::Emu>,
    #[ooxml(attr = "h")]
    pub h: Option<units::Emu>,
    #[ooxml(attr = "fill")]
    pub fill: Option<PathFillMode>,
    #[ooxml(attr = "stroke")]
    pub stroke: Option<bool>,
    #[ooxml(attr = "extrusionOk")]
    pub extrusion_ok: Option<bool>,
    #[ooxml(choice)]
    pub choice: Vec<Path2DChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(PathFillMode, "a:ST_PathFillMode", { None => "none", Norm => "norm", Lighten => "lighten", LightenLess => "lightenLess", Darken => "darken", DarkenLess => "darkenLess" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Path2DClose")]
pub struct Path2DClose {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Path2DMoveTo")]
pub struct Path2DMoveTo {
    #[ooxml(child = "a:pt", required)]
    pub pt: Option<Box<AdjPoint2D>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Path2DLineTo")]
pub struct Path2DLineTo {
    #[ooxml(child = "a:pt", required)]
    pub pt: Option<Box<AdjPoint2D>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Path2DArcTo")]
pub struct Path2DArcTo {
    #[ooxml(attr = "wR", required)]
    pub w_r: Option<units::AdjCoordinate>,
    #[ooxml(attr = "hR", required)]
    pub h_r: Option<units::AdjCoordinate>,
    #[ooxml(attr = "stAng", required)]
    pub st_ang: Option<String>,
    #[ooxml(attr = "swAng", required)]
    pub sw_ang: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Path2DQuadBezierTo")]
pub struct Path2DQuadBezierTo {
    #[ooxml(child = "a:pt", required)]
    pub pt: Vec<AdjPoint2D>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Path2DCubicBezierTo")]
pub struct Path2DCubicBezierTo {
    #[ooxml(child = "a:pt", required)]
    pub pt: Vec<AdjPoint2D>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum Path2DChoiceChoice {
    #[ooxml(child = "a:close")]
    Close(Box<Path2DClose>),
    #[ooxml(child = "a:moveTo")]
    MoveTo(Box<Path2DMoveTo>),
    #[ooxml(child = "a:lnTo")]
    LnTo(Box<Path2DLineTo>),
    #[ooxml(child = "a:arcTo")]
    ArcTo(Box<Path2DArcTo>),
    #[ooxml(child = "a:quadBezTo")]
    QuadBezTo(Box<Path2DQuadBezierTo>),
    #[ooxml(child = "a:cubicBezTo")]
    CubicBezTo(Box<Path2DCubicBezierTo>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PresetGeometry2D")]
pub struct PresetGeometry2D {
    #[ooxml(attr = "prst", required)]
    pub prst: Option<ShapeType>,
    #[ooxml(child = "a:avLst")]
    pub av_lst: Option<Box<GeomGuideList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(ShapeType, "a:ST_ShapeType", { Line => "line", LineInv => "lineInv", Triangle => "triangle", RtTriangle => "rtTriangle", Rect => "rect", Diamond => "diamond", Parallelogram => "parallelogram", Trapezoid => "trapezoid", NonIsoscelesTrapezoid => "nonIsoscelesTrapezoid", Pentagon => "pentagon", Hexagon => "hexagon", Heptagon => "heptagon", Octagon => "octagon", Decagon => "decagon", Dodecagon => "dodecagon", Star4 => "star4", Star5 => "star5", Star6 => "star6", Star7 => "star7", Star8 => "star8", Star10 => "star10", Star12 => "star12", Star16 => "star16", Star24 => "star24", Star32 => "star32", RoundRect => "roundRect", Round1Rect => "round1Rect", Round2SameRect => "round2SameRect", Round2DiagRect => "round2DiagRect", SnipRoundRect => "snipRoundRect", Snip1Rect => "snip1Rect", Snip2SameRect => "snip2SameRect", Snip2DiagRect => "snip2DiagRect", Plaque => "plaque", Ellipse => "ellipse", Teardrop => "teardrop", HomePlate => "homePlate", Chevron => "chevron", PieWedge => "pieWedge", Pie => "pie", BlockArc => "blockArc", Donut => "donut", NoSmoking => "noSmoking", RightArrow => "rightArrow", LeftArrow => "leftArrow", UpArrow => "upArrow", DownArrow => "downArrow", StripedRightArrow => "stripedRightArrow", NotchedRightArrow => "notchedRightArrow", BentUpArrow => "bentUpArrow", LeftRightArrow => "leftRightArrow", UpDownArrow => "upDownArrow", LeftUpArrow => "leftUpArrow", LeftRightUpArrow => "leftRightUpArrow", QuadArrow => "quadArrow", LeftArrowCallout => "leftArrowCallout", RightArrowCallout => "rightArrowCallout", UpArrowCallout => "upArrowCallout", DownArrowCallout => "downArrowCallout", LeftRightArrowCallout => "leftRightArrowCallout", UpDownArrowCallout => "upDownArrowCallout", QuadArrowCallout => "quadArrowCallout", BentArrow => "bentArrow", UturnArrow => "uturnArrow", CircularArrow => "circularArrow", LeftCircularArrow => "leftCircularArrow", LeftRightCircularArrow => "leftRightCircularArrow", CurvedRightArrow => "curvedRightArrow", CurvedLeftArrow => "curvedLeftArrow", CurvedUpArrow => "curvedUpArrow", CurvedDownArrow => "curvedDownArrow", SwooshArrow => "swooshArrow", Cube => "cube", Can => "can", LightningBolt => "lightningBolt", Heart => "heart", Sun => "sun", Moon => "moon", SmileyFace => "smileyFace", IrregularSeal1 => "irregularSeal1", IrregularSeal2 => "irregularSeal2", FoldedCorner => "foldedCorner", Bevel => "bevel", Frame => "frame", HalfFrame => "halfFrame", Corner => "corner", DiagStripe => "diagStripe", Chord => "chord", Arc => "arc", LeftBracket => "leftBracket", RightBracket => "rightBracket", LeftBrace => "leftBrace", RightBrace => "rightBrace", BracketPair => "bracketPair", BracePair => "bracePair", StraightConnector1 => "straightConnector1", BentConnector2 => "bentConnector2", BentConnector3 => "bentConnector3", BentConnector4 => "bentConnector4", BentConnector5 => "bentConnector5", CurvedConnector2 => "curvedConnector2", CurvedConnector3 => "curvedConnector3", CurvedConnector4 => "curvedConnector4", CurvedConnector5 => "curvedConnector5", Callout1 => "callout1", Callout2 => "callout2", Callout3 => "callout3", AccentCallout1 => "accentCallout1", AccentCallout2 => "accentCallout2", AccentCallout3 => "accentCallout3", BorderCallout1 => "borderCallout1", BorderCallout2 => "borderCallout2", BorderCallout3 => "borderCallout3", AccentBorderCallout1 => "accentBorderCallout1", AccentBorderCallout2 => "accentBorderCallout2", AccentBorderCallout3 => "accentBorderCallout3", WedgeRectCallout => "wedgeRectCallout", WedgeRoundRectCallout => "wedgeRoundRectCallout", WedgeEllipseCallout => "wedgeEllipseCallout", CloudCallout => "cloudCallout", Cloud => "cloud", Ribbon => "ribbon", Ribbon2 => "ribbon2", EllipseRibbon => "ellipseRibbon", EllipseRibbon2 => "ellipseRibbon2", LeftRightRibbon => "leftRightRibbon", VerticalScroll => "verticalScroll", HorizontalScroll => "horizontalScroll", Wave => "wave", DoubleWave => "doubleWave", Plus => "plus", FlowChartProcess => "flowChartProcess", FlowChartDecision => "flowChartDecision", FlowChartInputOutput => "flowChartInputOutput", FlowChartPredefinedProcess => "flowChartPredefinedProcess", FlowChartInternalStorage => "flowChartInternalStorage", FlowChartDocument => "flowChartDocument", FlowChartMultidocument => "flowChartMultidocument", FlowChartTerminator => "flowChartTerminator", FlowChartPreparation => "flowChartPreparation", FlowChartManualInput => "flowChartManualInput", FlowChartManualOperation => "flowChartManualOperation", FlowChartConnector => "flowChartConnector", FlowChartPunchedCard => "flowChartPunchedCard", FlowChartPunchedTape => "flowChartPunchedTape", FlowChartSummingJunction => "flowChartSummingJunction", FlowChartOr => "flowChartOr", FlowChartCollate => "flowChartCollate", FlowChartSort => "flowChartSort", FlowChartExtract => "flowChartExtract", FlowChartMerge => "flowChartMerge", FlowChartOfflineStorage => "flowChartOfflineStorage", FlowChartOnlineStorage => "flowChartOnlineStorage", FlowChartMagneticTape => "flowChartMagneticTape", FlowChartMagneticDisk => "flowChartMagneticDisk", FlowChartMagneticDrum => "flowChartMagneticDrum", FlowChartDisplay => "flowChartDisplay", FlowChartDelay => "flowChartDelay", FlowChartAlternateProcess => "flowChartAlternateProcess", FlowChartOffpageConnector => "flowChartOffpageConnector", ActionButtonBlank => "actionButtonBlank", ActionButtonHome => "actionButtonHome", ActionButtonHelp => "actionButtonHelp", ActionButtonInformation => "actionButtonInformation", ActionButtonForwardNext => "actionButtonForwardNext", ActionButtonBackPrevious => "actionButtonBackPrevious", ActionButtonEnd => "actionButtonEnd", ActionButtonBeginning => "actionButtonBeginning", ActionButtonReturn => "actionButtonReturn", ActionButtonDocument => "actionButtonDocument", ActionButtonSound => "actionButtonSound", ActionButtonMovie => "actionButtonMovie", Gear6 => "gear6", Gear9 => "gear9", Funnel => "funnel", MathPlus => "mathPlus", MathMinus => "mathMinus", MathMultiply => "mathMultiply", MathDivide => "mathDivide", MathEqual => "mathEqual", MathNotEqual => "mathNotEqual", CornerTabs => "cornerTabs", SquareTabs => "squareTabs", PlaqueTabs => "plaqueTabs", ChartX => "chartX", ChartStar => "chartStar", ChartPlus => "chartPlus" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ChartShapePropertiesChoiceChoice {
    #[ooxml(child = "a:custGeom")]
    CustGeom(Box<CustomGeometry2D>),
    #[ooxml(child = "a:prstGeom")]
    PrstGeom(Box<PresetGeometry2D>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_NoFillProperties")]
pub struct NoFillProperties {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_SolidColorFillProperties")]
pub struct SolidColorFillProperties {
    #[ooxml(choice)]
    pub choice: Option<SolidColorFillPropertiesChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ScRgbColor")]
pub struct ScRgbColor {
    #[ooxml(attr = "r", required)]
    pub r: Option<units::Percent>,
    #[ooxml(attr = "g", required)]
    pub g: Option<units::Percent>,
    #[ooxml(attr = "b", required)]
    pub b: Option<units::Percent>,
    #[ooxml(choice)]
    pub choice: Vec<ScRgbColorChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PositiveFixedPercentage")]
pub struct PositiveFixedPercentage {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ComplementTransform")]
pub struct ComplementTransform {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_InverseTransform")]
pub struct InverseTransform {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GrayscaleTransform")]
pub struct GrayscaleTransform {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_FixedPercentage")]
pub struct FixedPercentage {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PositivePercentage")]
pub struct PositivePercentage {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PositiveFixedAngle")]
pub struct PositiveFixedAngle {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::Angle>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Angle")]
pub struct Angle {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::Angle>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Percentage")]
pub struct Percentage {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::Percent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
