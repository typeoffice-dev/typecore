//! Schema types `Boolean` to `NonVisualContentPartProperties`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Boolean")]
pub struct Boolean {
    #[ooxml(attr = "val")]
    pub val: Option<units::OnOff>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ClipboardStyleSheet")]
pub struct ClipboardStyleSheet {
    #[ooxml(child = "a:themeElements", required)]
    pub theme_elements: Option<Box<BaseStyles>>,
    #[ooxml(child = "a:clrMap", required)]
    pub clr_map: Option<Box<ColorMapping>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ContentPartLocking")]
pub struct ContentPartLocking {
    #[ooxml(attr = "noGrp")]
    pub no_grp: Option<bool>,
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
    #[ooxml(attr = "noEditPoints")]
    pub no_edit_points: Option<bool>,
    #[ooxml(attr = "noAdjustHandles")]
    pub no_adjust_handles: Option<bool>,
    #[ooxml(attr = "noChangeArrowheads")]
    pub no_change_arrowheads: Option<bool>,
    #[ooxml(attr = "noChangeShapeType")]
    pub no_change_shape_type: Option<bool>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_NonVisualContentPartProperties")]
pub struct NonVisualContentPartProperties {
    #[ooxml(attr = "isComment")]
    pub is_comment: Option<bool>,
    #[ooxml(child = "a:cpLocks")]
    pub cp_locks: Option<Box<ContentPartLocking>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
