//! The schema type `GraphicalObjectDataContentChoice`.

use super::*;
use slideglance_ooxml::ProductElement;

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice, extension_point = "a:graphicData")]
pub enum GraphicalObjectDataContentChoice {
    #[ooxml(child = "a:graphic")]
    Graphic(Box<GraphicalObject>),
    #[ooxml(child = "a:blip")]
    Blip(Box<Blip>),
    #[ooxml(child = "a:theme")]
    Theme(Box<OfficeStyleSheet>),
    #[ooxml(child = "a:themeOverride")]
    ThemeOverride(Box<BaseStylesOverride>),
    #[ooxml(child = "a:themeManager")]
    ThemeManager(Box<EmptyElement>),
    #[ooxml(child = "a:tbl")]
    Tbl(Box<Table>),
    #[ooxml(child = "a:tblStyleLst")]
    TblStyleLst(Box<TableStyleList>),
    #[ooxml(child = "aoe:oembedShared")]
    OembedShared(Box<aoe::OEmbedShared>),
    #[ooxml(child = "aif:imageFormula")]
    ImageFormula(Box<aif::ImageFormula>),
    #[ooxml(child = "alf:liveFeedProps")]
    LiveFeedProps(Box<alf::LiveFeedProperties>),
    #[ooxml(child = "asl:scriptLink")]
    ScriptLink(Box<asl::ScriptLink>),
    #[ooxml(child = "aclsh:classification")]
    Classification(Box<aclsh::ClassificationOutcome>),
    #[ooxml(child = "ask:lineSketchStyleProps")]
    LineSketchStyleProps(Box<ask::LineSketchStyleProperties>),
    #[ooxml(child = "a1611:picAttrSrcUrl")]
    PicAttrSrcUrl(Box<a1611::PictureAttributionSourceURL>),
    #[ooxml(child = "asvg:svgBlip")]
    SvgBlip(Box<asvg::SVGBlip>),
    #[ooxml(child = "adec:decorative")]
    Decorative(Box<adec::Decorative>),
    #[ooxml(child = "a16:creationId")]
    CreationId(Box<a16::CreationId>),
    #[ooxml(child = "a16:predDERef")]
    PredDERef(Box<a16::PredecessorDrawingElementReference>),
    #[ooxml(child = "a16:cxnDERefs")]
    CxnDERefs(Box<a16::ConnectableReferences>),
    #[ooxml(child = "a16:rowId")]
    RowId(Box<a16::Identifier>),
    #[ooxml(child = "a16:colId")]
    ColId(Box<a16::Identifier>),
    #[ooxml(child = "ahyp:hlinkClr")]
    HlinkClr(Box<ahyp::HyperlinkColor>),
    #[ooxml(child = "thm15:themeFamily")]
    ThemeFamily(Box<thm15::ThemeFamily>),
    #[ooxml(child = "a15:backgroundPr")]
    BackgroundPr(Box<a15::BackgroundPr>),
    #[ooxml(child = "a15:nonVisualGroupProps")]
    NonVisualGroupProps(Box<a15::NonVisualGroupProps>),
    #[ooxml(child = "a15:objectPr")]
    ObjectPr(Box<a15::ObjectPr>),
    #[ooxml(child = "a15:signatureLine")]
    SignatureLine(Box<a15::SignatureLine>),
    #[ooxml(child = "a14:cameraTool")]
    CameraTool(Box<a14::CameraTool>),
    #[ooxml(child = "a14:compatExt")]
    CompatExt(Box<a14::CompatExt>),
    #[ooxml(child = "a14:isCanvas")]
    IsCanvas(Box<a14::IsGvmlCanvas>),
    #[ooxml(child = "a14:contentPart")]
    ContentPart(Box<a14::GvmlContentPart>),
    #[ooxml(child = "a14:shadowObscured")]
    ShadowObscured(Box<a14::ShadowObscured>),
    #[ooxml(child = "a14:hiddenFill")]
    HiddenFill(Box<FillProperties>),
    #[ooxml(child = "a14:hiddenLine")]
    HiddenLine(Box<LineProperties>),
    #[ooxml(child = "a14:hiddenEffects")]
    HiddenEffects(Box<EffectProperties>),
    #[ooxml(child = "a14:hiddenScene3d")]
    HiddenScene3d(Box<Scene3D>),
    #[ooxml(child = "a14:hiddenSp3d")]
    HiddenSp3d(Box<Shape3D>),
    #[ooxml(child = "a14:imgProps")]
    ImgProps(Box<a14::Photo>),
    #[ooxml(child = "a14:useLocalDpi")]
    UseLocalDpi(Box<a14::UseLocalDpi>),
    #[ooxml(child = "a14:m")]
    M(Box<a14::TextMath>),
    #[ooxml(child = "dgm14:cNvPr")]
    CNvPr(Box<NonVisualDrawingProps>),
    #[ooxml(child = "dgm14:recolorImg")]
    RecolorImg(Box<dgm14::Boolean>),
    #[ooxml(child = "dsp:drawing")]
    Drawing(Box<dsp::Drawing>),
    #[ooxml(child = "dsp:dataModelExt")]
    DataModelExt(Box<dsp::DataModelExtBlock>),
    #[ooxml(child = "dgm:colorsDef")]
    ColorsDef(Box<dgm::ColorTransform>),
    #[ooxml(child = "dgm:colorsDefHdr")]
    ColorsDefHdr(Box<dgm::ColorTransformHeader>),
    #[ooxml(child = "dgm:colorsDefHdrLst")]
    ColorsDefHdrLst(Box<dgm::ColorTransformHeaderLst>),
    #[ooxml(child = "dgm:dataModel")]
    DataModel(Box<dgm::DataModelRoot>),
    #[ooxml(child = "dgm:layoutDef")]
    LayoutDef(Box<dgm::DiagramDefinition>),
    #[ooxml(child = "dgm:layoutDefHdr")]
    LayoutDefHdr(Box<dgm::DiagramDefinitionHeader>),
    #[ooxml(child = "dgm:layoutDefHdrLst")]
    LayoutDefHdrLst(Box<dgm::DiagramDefinitionHeaderLst>),
    #[ooxml(child = "dgm:relIds")]
    RelIds(Box<dgm::RelIds>),
    #[ooxml(child = "dgm:styleDef")]
    StyleDef(Box<dgm::StyleDefinition>),
    #[ooxml(child = "dgm:styleDefHdr")]
    StyleDefHdr(Box<dgm::StyleDefinitionHeader>),
    #[ooxml(child = "dgm:styleDefHdrLst")]
    StyleDefHdrLst(Box<dgm::StyleDefinitionHeaderLst>),
    #[ooxml(child = "dgm1612:spPr")]
    SpPr(Box<ShapeProperties>),
    #[ooxml(child = "dgm1612:lstStyle")]
    LstStyle(Box<TextListStyle>),
    #[ooxml(child = "dgm1611:autoBuNodeInfoLst")]
    AutoBuNodeInfoLst(Box<dgm1611::NumberDiagramInfoList>),
    #[ooxml(child = "c:chartSpace")]
    ChartSpace(Box<c::ChartSpace>),
    #[ooxml(child = "c:userShapes")]
    UserShapes(Box<cdr::Drawing>),
    #[ooxml(child = "c:chart")]
    Chart(Box<c::RelId>),
    /// The reference to an extended chart part (MS-ODRAWXML 2.24.1.1 `cx:chart`,
    /// `CT_RelId`), which the Open XML SDK does not list among graphic data's children.
    #[ooxml(child = "cx:chart")]
    ChartEx(Box<cx::RelId>),
    /// A 3D model (MS-ODRAWXML `am3d:model3d`), which the Open XML SDK does not list
    /// among graphic data's children.
    #[ooxml(child = "am3d:model3d")]
    Model3D(Box<am3d::Model3D>),
    /// A shape kept for an earlier version (MS-ODRAWXML `com14:compatSp`), which the
    /// Open XML SDK does not list among graphic data's children.
    #[ooxml(child = "com14:compatSp")]
    CompatSp(Box<com14::CompatShape>),
    #[ooxml(child = "c16r3:dataDisplayOptions16")]
    DataDisplayOptions16(Box<c16r3::DataDisplayOptions16>),
    #[ooxml(child = "c16:spPr")]
    SpPr2(Box<ShapeProperties>),
    #[ooxml(child = "c16:explosion")]
    Explosion(Box<c::UnsignedInt>),
    #[ooxml(child = "c16:invertIfNegative")]
    InvertIfNegative(Box<c::Boolean>),
    #[ooxml(child = "c16:bubble3D")]
    Bubble3D(Box<c::Boolean>),
    #[ooxml(child = "c16:marker")]
    Marker(Box<c::Marker>),
    #[ooxml(child = "c16:dLbl")]
    DLbl(Box<c::DLbl>),
    #[ooxml(child = "c16:categoryFilterExceptions")]
    CategoryFilterExceptions(Box<c16::CategoryFilterExceptions>),
    #[ooxml(child = "c16:pivotOptions16")]
    PivotOptions16(Box<c16::PivotOptions16>),
    #[ooxml(child = "c16:datapointuniqueidmap")]
    Datapointuniqueidmap(Box<c16::ChartDataPointUniqueIDMap>),
    #[ooxml(child = "c16:uniqueId")]
    UniqueId(Box<c16::ChartUniqueID>),
    #[ooxml(child = "c15:pivotSource")]
    PivotSource(Box<c::PivotSource>),
    #[ooxml(child = "c15:numFmt")]
    NumFmt(Box<c::NumFmt>),
    #[ooxml(child = "c15:spPr")]
    SpPr3(Box<ShapeProperties>),
    #[ooxml(child = "c15:layout")]
    Layout(Box<c::Layout>),
    #[ooxml(child = "c15:fullRef")]
    FullRef(Box<c15::FullRef>),
    #[ooxml(child = "c15:levelRef")]
    LevelRef(Box<c15::LevelRef>),
    #[ooxml(child = "c15:formulaRef")]
    FormulaRef(Box<c15::FormulaRef>),
    #[ooxml(child = "c15:filteredSeriesTitle")]
    FilteredSeriesTitle(Box<c15::FilteredSeriesTitle>),
    #[ooxml(child = "c15:filteredCategoryTitle")]
    FilteredCategoryTitle(Box<c15::FilteredCategoryTitle>),
    #[ooxml(child = "c15:filteredAreaSeries")]
    FilteredAreaSeries(Box<c15::FilteredAreaSer>),
    #[ooxml(child = "c15:filteredBarSeries")]
    FilteredBarSeries(Box<c15::FilteredBarSer>),
    #[ooxml(child = "c15:filteredBubbleSeries")]
    FilteredBubbleSeries(Box<c15::FilteredBubbleSer>),
    #[ooxml(child = "c15:filteredLineSeries")]
    FilteredLineSeries(Box<c15::FilteredLineSer>),
    #[ooxml(child = "c15:filteredPieSeries")]
    FilteredPieSeries(Box<c15::FilteredPieSer>),
    #[ooxml(child = "c15:filteredRadarSeries")]
    FilteredRadarSeries(Box<c15::FilteredRadarSer>),
    #[ooxml(child = "c15:filteredScatterSeries")]
    FilteredScatterSeries(Box<c15::FilteredScatterSer>),
    #[ooxml(child = "c15:filteredSurfaceSeries")]
    FilteredSurfaceSeries(Box<c15::FilteredSurfaceSer>),
    #[ooxml(child = "c15:datalabelsRange")]
    DatalabelsRange(Box<c15::SeriesDataLabelsRange>),
    #[ooxml(child = "c15:categoryFilterExceptions")]
    CategoryFilterExceptions2(Box<c15::CategoryFilterExceptions>),
    #[ooxml(child = "c15:dlblFieldTable")]
    DlblFieldTable(Box<c15::DataLabelFieldTable>),
    #[ooxml(child = "c15:xForSave")]
    XForSave(Box<c::Boolean>),
    #[ooxml(child = "c15:showDataLabelsRange")]
    ShowDataLabelsRange(Box<c::Boolean>),
    #[ooxml(child = "c15:tx")]
    Tx(Box<c::Tx>),
    #[ooxml(child = "c15:showLeaderLines")]
    ShowLeaderLines(Box<c::Boolean>),
    #[ooxml(child = "c15:leaderLines")]
    LeaderLines(Box<c::ChartLines>),
    #[ooxml(child = "c15:autoCat")]
    AutoCat(Box<c::Boolean>),
    #[ooxml(child = "c14:pivotOptions")]
    PivotOptions(Box<c14::PivotOptions>),
    #[ooxml(child = "c14:sketchOptions")]
    SketchOptions(Box<c14::SketchOptions>),
    #[ooxml(child = "c14:invertSolidFillFmt")]
    InvertSolidFillFmt(Box<c14::InvertSolidFillFmt>),
    #[ooxml(child = "c14:style")]
    Style(Box<c14::Style>),
    #[ooxml(child = "cdr14:contentPart")]
    ContentPart2(Box<cdr14::ContentPart>),
    #[ooxml(child = "comp:legacyDrawing")]
    LegacyDrawing(Box<comp::Compat>),
    #[ooxml(child = "lc:lockedCanvas")]
    LockedCanvas(Box<GvmlGroupShape>),
    #[ooxml(child = "pic:pic")]
    Pic(Box<pic::Picture>),
    #[ooxml(child = "pic14:style")]
    Style2(Box<ShapeStyle>),
    #[ooxml(child = "pic14:extLst")]
    ExtLst(Box<OfficeArtExtensionList>),
    #[ooxml(child = "pc:cmAuthorMkLst", extension)]
    CmAuthorMkLst(ProductElement),
    #[ooxml(child = "pc:cmMkLst", extension)]
    CmMkLst(ProductElement),
    #[ooxml(child = "pc:tagMkLst", extension)]
    TagMkLst(ProductElement),
    #[ooxml(child = "pc:custShowMkLst", extension)]
    CustShowMkLst(ProductElement),
    #[ooxml(child = "pc:docMkLst", extension)]
    DocMkLst(ProductElement),
    #[ooxml(child = "pc:sectionMkLst", extension)]
    SectionMkLst(ProductElement),
    #[ooxml(child = "pc:sldBaseMkLst", extension)]
    SldBaseMkLst(ProductElement),
    #[ooxml(child = "pc:sldLayoutMkLst", extension)]
    SldLayoutMkLst(ProductElement),
    #[ooxml(child = "pc:sldMasterMkLst", extension)]
    SldMasterMkLst(ProductElement),
    #[ooxml(child = "pc:sldMkLst", extension)]
    SldMkLst(ProductElement),
    #[ooxml(child = "pc:sldPosMkLst", extension)]
    SldPosMkLst(ProductElement),
    #[ooxml(child = "pc:notesMkLst", extension)]
    NotesMkLst(ProductElement),
    #[ooxml(child = "pc:notesTxtMkLst", extension)]
    NotesTxtMkLst(ProductElement),
    #[ooxml(child = "pc:notesMasterMkLst", extension)]
    NotesMasterMkLst(ProductElement),
    #[ooxml(child = "pc:handoutMkLst", extension)]
    HandoutMkLst(ProductElement),
    #[ooxml(child = "pc:animEffectMkLst", extension)]
    AnimEffectMkLst(ProductElement),
    #[ooxml(child = "pc:animEffectParentMkLst", extension)]
    AnimEffectParentMkLst(ProductElement),
    #[ooxml(child = "pc:tkAppMkLst", extension)]
    TkAppMkLst(ProductElement),
    #[ooxml(child = "pc:tocMkLst", extension)]
    TocMkLst(ProductElement),
    #[ooxml(child = "pc:sectionLnkObjMkLst", extension)]
    SectionLnkObjMkLst(ProductElement),
    #[ooxml(child = "pc:designTagMkLst", extension)]
    DesignTagMkLst(ProductElement),
    #[ooxml(child = "pc:cXmlMkLst", extension)]
    CXmlMkLst(ProductElement),
    #[ooxml(child = "p:cmAuthorLst", extension)]
    CmAuthorLst(ProductElement),
    #[ooxml(child = "p:cmLst", extension)]
    CmLst(ProductElement),
    #[ooxml(child = "p:oleObj", extension)]
    OleObj(ProductElement),
    #[ooxml(child = "p:presentation", extension)]
    Presentation(ProductElement),
    #[ooxml(child = "p:presentationPr", extension)]
    PresentationPr(ProductElement),
    #[ooxml(child = "p:sld", extension)]
    Sld(ProductElement),
    #[ooxml(child = "p:sldLayout", extension)]
    SldLayout(ProductElement),
    #[ooxml(child = "p:sldMaster", extension)]
    SldMaster(ProductElement),
    #[ooxml(child = "p:handoutMaster", extension)]
    HandoutMaster(ProductElement),
    #[ooxml(child = "p:notesMaster", extension)]
    NotesMaster(ProductElement),
    #[ooxml(child = "p:notes", extension)]
    Notes(ProductElement),
    #[ooxml(child = "p:sldSyncPr", extension)]
    SldSyncPr(ProductElement),
    #[ooxml(child = "p:tagLst", extension)]
    TagLst(ProductElement),
    #[ooxml(child = "p:viewPr", extension)]
    ViewPr(ProductElement),
    #[ooxml(child = "p:contentPart", extension)]
    ContentPart3(ProductElement),
    #[ooxml(child = "p232:phTypeExt", extension)]
    PhTypeExt(ProductElement),
    #[ooxml(child = "p188:authorLst", extension)]
    AuthorLst(ProductElement),
    #[ooxml(child = "p188:cmLst", extension)]
    CmLst2(ProductElement),
    #[ooxml(child = "p188:commentRel", extension)]
    CommentRel(ProductElement),
    #[ooxml(child = "p223:reactions", extension)]
    Reactions(ProductElement),
    #[ooxml(child = "p228:taskDetails", extension)]
    TaskDetails(ProductElement),
    #[ooxml(child = "p1912:taskHistoryDetails", extension)]
    TaskHistoryDetails(ProductElement),
    #[ooxml(child = "oac:txBodyPkg")]
    TxBodyPkg(Box<oac::TextBodyPackage>),
    #[ooxml(child = "oac:grpCmd")]
    GrpCmd(Box<oac::GroupCommand>),
    #[ooxml(child = "oac:imgData", simple)]
    ImgData(String),
    #[ooxml(child = "oac:origImgData", simple)]
    OrigImgData(String),
    #[ooxml(child = "oac:imgLink")]
    ImgLink(Box<oac::ImgLink>),
    #[ooxml(child = "oac:dgMkLst")]
    DgMkLst(Box<oac::DrawingMonikerList>),
    #[ooxml(child = "oac:dcMkLst")]
    DcMkLst(Box<oac::DocumentContextMonikerList>),
    #[ooxml(child = "oac:graphicParentMkLst")]
    GraphicParentMkLst(Box<oac::GraphicParentMonikerList>),
    #[ooxml(child = "oac:deMkLst")]
    DeMkLst(Box<oac::DrawingElementMonikerList>),
    #[ooxml(child = "oac:deMasterMkLst")]
    DeMasterMkLst(Box<oac::DrawingElementMonikerList>),
    #[ooxml(child = "oac:spMkLst")]
    SpMkLst(Box<oac::ShapeMonikerList>),
    #[ooxml(child = "oac:grpSpMkLst")]
    GrpSpMkLst(Box<oac::GroupShapeMonikerList>),
    #[ooxml(child = "oac:graphicFrameMkLst")]
    GraphicFrameMkLst(Box<oac::GraphicFrameMonikerList>),
    #[ooxml(child = "oac:cxnSpMkLst")]
    CxnSpMkLst(Box<oac::ConnectorMonikerList>),
    #[ooxml(child = "oac:picMkLst")]
    PicMkLst(Box<oac::PictureMonikerList>),
    #[ooxml(child = "oac:inkMkLst")]
    InkMkLst(Box<oac::InkMonikerList>),
    #[ooxml(child = "oac:txBodyMkLst")]
    TxBodyMkLst(Box<oac::TextBodyMonikerList>),
    #[ooxml(child = "oac:txMkLst")]
    TxMkLst(Box<oac::TextCharRangeMonikerList>),
    #[ooxml(child = "oac:hlinkMkLst")]
    HlinkMkLst(Box<oac::HyperlinkMonikerList>),
    #[ooxml(child = "oac:model3DMkLst")]
    Model3DMkLst(Box<oac::Model3DMonikerList>),
    #[ooxml(child = "oac:viewSelLst")]
    ViewSelLst(Box<oac::ViewSelectionStgList>),
    #[ooxml(child = "oac:editorSelLst")]
    EditorSelLst(Box<oac::EditorSelectionStgList>),
    #[ooxml(child = "oac:drSelLst")]
    DrSelLst(Box<oac::DrawingSelectionStgList>),
    #[ooxml(child = "oac:tblMkLst")]
    TblMkLst(Box<oac::TableMonikerList>),
    #[ooxml(child = "oac:tcMkLst")]
    TcMkLst(Box<oac::TableCellMonikerList>),
    #[ooxml(child = "oac:trMkLst")]
    TrMkLst(Box<oac::TableRowMonikerList>),
    #[ooxml(child = "oac:gridColMkLst")]
    GridColMkLst(Box<oac::TableColumnMonikerList>),
    #[ooxml(child = "p15:prstTrans", extension)]
    PrstTrans(ProductElement),
    #[ooxml(child = "p15:presenceInfo", extension)]
    PresenceInfo(ProductElement),
    #[ooxml(child = "p15:threadingInfo", extension)]
    ThreadingInfo(ProductElement),
    #[ooxml(child = "p15:sldGuideLst", extension)]
    SldGuideLst(ProductElement),
    #[ooxml(child = "p15:notesGuideLst", extension)]
    NotesGuideLst(ProductElement),
    #[ooxml(child = "p15:chartTrackingRefBased", extension)]
    ChartTrackingRefBased(ProductElement),
    #[ooxml(child = "p14:nvContentPartPr", extension)]
    NvContentPartPr(ProductElement),
    #[ooxml(child = "p14:xfrm")]
    Xfrm(Box<Transform2D>),
    #[ooxml(child = "p14:extLst", extension)]
    ExtLst2(ProductElement),
    #[ooxml(child = "p14:media", extension)]
    Media(ProductElement),
    #[ooxml(child = "p14:vortex", extension)]
    Vortex(ProductElement),
    #[ooxml(child = "p14:switch", extension)]
    Switch(ProductElement),
    #[ooxml(child = "p14:flip", extension)]
    Flip(ProductElement),
    #[ooxml(child = "p14:ripple", extension)]
    Ripple(ProductElement),
    #[ooxml(child = "p14:honeycomb", extension)]
    Honeycomb(ProductElement),
    #[ooxml(child = "p14:prism", extension)]
    Prism(ProductElement),
    #[ooxml(child = "p14:doors", extension)]
    Doors(ProductElement),
    #[ooxml(child = "p14:window", extension)]
    Window(ProductElement),
    #[ooxml(child = "p14:ferris", extension)]
    Ferris(ProductElement),
    #[ooxml(child = "p14:gallery", extension)]
    Gallery(ProductElement),
    #[ooxml(child = "p14:conveyor", extension)]
    Conveyor(ProductElement),
    #[ooxml(child = "p14:pan", extension)]
    Pan(ProductElement),
    #[ooxml(child = "p14:glitter", extension)]
    Glitter(ProductElement),
    #[ooxml(child = "p14:warp", extension)]
    Warp(ProductElement),
    #[ooxml(child = "p14:flythrough", extension)]
    Flythrough(ProductElement),
    #[ooxml(child = "p14:flash", extension)]
    Flash(ProductElement),
    #[ooxml(child = "p14:shred", extension)]
    Shred(ProductElement),
    #[ooxml(child = "p14:reveal", extension)]
    Reveal(ProductElement),
    #[ooxml(child = "p14:wheelReverse", extension)]
    WheelReverse(ProductElement),
    #[ooxml(child = "p14:bmkTgt", extension)]
    BmkTgt(ProductElement),
    #[ooxml(child = "p14:sectionPr", extension)]
    SectionPr(ProductElement),
    #[ooxml(child = "p14:sectionLst", extension)]
    SectionLst(ProductElement),
    #[ooxml(child = "p14:browseMode", extension)]
    BrowseMode(ProductElement),
    #[ooxml(child = "p14:laserClr")]
    LaserClr(Box<Color>),
    #[ooxml(child = "p14:defaultImageDpi", extension)]
    DefaultImageDpi(ProductElement),
    #[ooxml(child = "p14:discardImageEditData", extension)]
    DiscardImageEditData(ProductElement),
    #[ooxml(child = "p14:showMediaCtrls", extension)]
    ShowMediaCtrls(ProductElement),
    #[ooxml(child = "p14:laserTraceLst", extension)]
    LaserTraceLst(ProductElement),
    #[ooxml(child = "p14:creationId", extension)]
    CreationId2(ProductElement),
    #[ooxml(child = "p14:modId", extension)]
    ModId(ProductElement),
    #[ooxml(child = "p14:showEvtLst", extension)]
    ShowEvtLst(ProductElement),
    #[ooxml(child = "m:mathPr")]
    MathPr(Box<m::MathPr>),
    #[ooxml(child = "m:oMathPara")]
    OMathPara(Box<m::OMathPara>),
    #[ooxml(child = "m:oMath")]
    OMath(Box<m::OMath>),
    #[ooxml(child = "sle:slicer")]
    Slicer(Box<sle::Slicer>),
    #[ooxml(child = "cs:colorStyle")]
    ColorStyle(Box<cs::ColorStyle>),
    #[ooxml(child = "cs:chartStyle")]
    ChartStyle(Box<cs::ChartStyle>),
    #[ooxml(child = "tsle:timeslicer")]
    Timeslicer(Box<tsle::Timeline>),
}
