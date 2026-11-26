//! Schema types `TableCellMonikerList` to `DetachConnection`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_TableCellMonikerList")]
pub struct TableCellMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_TableColumnMonikerList")]
pub struct TableColumnMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_TableMonikerList")]
pub struct TableMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_TableRowMonikerList")]
pub struct TableRowMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_TextBodyMonikerList")]
pub struct TextBodyMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_TextBodyPackage")]
pub struct TextBodyPackage {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_TextCharRangeContext")]
pub struct TextCharRangeContext {
    #[ooxml(attr = "len")]
    pub len: Option<i64>,
    #[ooxml(attr = "hash", required)]
    pub hash: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_TextCharRangeMonikerList")]
pub struct TextCharRangeMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ViewSelectionStgList")]
pub struct ViewSelectionStgList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ImgData")]
pub struct ImgData {
    #[ooxml(text)]
    pub text: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ModifyNonVisualDrawingProps")]
pub struct ModifyNonVisualDrawingProps {
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(attr = "descr")]
    pub descr: Option<String>,
    #[ooxml(attr = "hidden")]
    pub hidden: Option<bool>,
    #[ooxml(attr = "title")]
    pub title: Option<String>,
    #[ooxml(attr = "decor")]
    pub decor: Option<bool>,
    #[ooxml(attr = "scriptLink")]
    pub script_link: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ModifyNonVisualGroupDrawingShapeProps")]
pub struct ModifyNonVisualGroupDrawingShapeProps {
    #[ooxml(attr = "noGrp")]
    pub no_grp: Option<bool>,
    #[ooxml(attr = "noUngrp")]
    pub no_ungrp: Option<bool>,
    #[ooxml(attr = "noSelect")]
    pub no_select: Option<bool>,
    #[ooxml(attr = "noRot")]
    pub no_rot: Option<bool>,
    #[ooxml(attr = "noChangeAspect")]
    pub no_change_aspect: Option<bool>,
    #[ooxml(attr = "noMove")]
    pub no_move: Option<bool>,
    #[ooxml(attr = "noResize")]
    pub no_resize: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ModifyTransformProps")]
pub struct ModifyTransformProps {
    #[ooxml(attr = "x")]
    pub x: Option<i64>,
    #[ooxml(attr = "y")]
    pub y: Option<i64>,
    #[ooxml(attr = "cx")]
    pub cx: Option<i64>,
    #[ooxml(attr = "cy")]
    pub cy: Option<i64>,
    #[ooxml(attr = "rot")]
    pub rot: Option<i64>,
    #[ooxml(attr = "flipH")]
    pub flip_h: Option<bool>,
    #[ooxml(attr = "flipV")]
    pub flip_v: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ResetBlipFillProperties")]
pub struct ResetBlipFillProperties {
    #[ooxml(child = "oac:srcRect")]
    pub src_rect: Option<Box<Empty>>,
    #[ooxml(child = "oac:fillMode")]
    pub fill_mode: Option<Box<Empty>>,
    #[ooxml(child = "oac:dpi")]
    pub dpi: Option<Box<Empty>>,
    #[ooxml(child = "oac:rotWithShape")]
    pub rot_with_shape: Option<Box<Empty>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ResetGroupShapeProperties")]
pub struct ResetGroupShapeProperties {
    #[ooxml(child = "oac:xfrm")]
    pub xfrm: Option<Box<Empty>>,
    #[ooxml(child = "oac:fill")]
    pub fill: Option<Box<Empty>>,
    #[ooxml(child = "oac:effect")]
    pub effect: Option<Box<Empty>>,
    #[ooxml(child = "oac:scene3d")]
    pub scene3d: Option<Box<Empty>>,
    #[ooxml(child = "oac:extLst")]
    pub ext_lst: Option<Box<Empty>>,
    #[ooxml(child = "oac:bwMode")]
    pub bw_mode: Option<Box<Empty>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ResetHyperlinkProps")]
pub struct ResetHyperlinkProps {
    #[ooxml(child = "oac:hlinkClick")]
    pub hlink_click: Option<Box<Empty>>,
    #[ooxml(child = "oac:hlinkHover")]
    pub hlink_hover: Option<Box<Empty>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ResetNonVisualConnectorProps")]
pub struct ResetNonVisualConnectorProps {
    #[ooxml(child = "oac:stCxn")]
    pub st_cxn: Option<Box<Empty>>,
    #[ooxml(child = "oac:endCxn")]
    pub end_cxn: Option<Box<Empty>>,
    #[ooxml(child = "oac:noGrp")]
    pub no_grp: Option<Box<Empty>>,
    #[ooxml(child = "oac:noSelect")]
    pub no_select: Option<Box<Empty>>,
    #[ooxml(child = "oac:noRot")]
    pub no_rot: Option<Box<Empty>>,
    #[ooxml(child = "oac:noChangeAspect")]
    pub no_change_aspect: Option<Box<Empty>>,
    #[ooxml(child = "oac:noMove")]
    pub no_move: Option<Box<Empty>>,
    #[ooxml(child = "oac:noResize")]
    pub no_resize: Option<Box<Empty>>,
    #[ooxml(child = "oac:noEditPoints")]
    pub no_edit_points: Option<Box<Empty>>,
    #[ooxml(child = "oac:noAdjustHandles")]
    pub no_adjust_handles: Option<Box<Empty>>,
    #[ooxml(child = "oac:noChangeArrowheads")]
    pub no_change_arrowheads: Option<Box<Empty>>,
    #[ooxml(child = "oac:noChangeShapeType")]
    pub no_change_shape_type: Option<Box<Empty>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ResetNonVisualPictureProps")]
pub struct ResetNonVisualPictureProps {
    #[ooxml(child = "oac:lfPr")]
    pub lf_pr: Option<Box<Empty>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ResetShapeProperties")]
pub struct ResetShapeProperties {
    #[ooxml(child = "oac:xfrm")]
    pub xfrm: Option<Box<Empty>>,
    #[ooxml(child = "oac:geom")]
    pub geom: Option<Box<Empty>>,
    #[ooxml(child = "oac:fill")]
    pub fill: Option<Box<Empty>>,
    #[ooxml(child = "oac:ln")]
    pub ln: Option<Box<Empty>>,
    #[ooxml(child = "oac:effect")]
    pub effect: Option<Box<Empty>>,
    #[ooxml(child = "oac:scene3d")]
    pub scene3d: Option<Box<Empty>>,
    #[ooxml(child = "oac:sp3d")]
    pub sp3d: Option<Box<Empty>>,
    #[ooxml(child = "oac:extLst")]
    pub ext_lst: Option<Box<Empty>>,
    #[ooxml(child = "oac:bwMode")]
    pub bw_mode: Option<Box<Empty>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ShapePropsMonikerList")]
pub struct ShapePropsMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(DetachConnection, "oac:ST_DetachConnection", { Start => "start", End => "end", Both => "both" });
