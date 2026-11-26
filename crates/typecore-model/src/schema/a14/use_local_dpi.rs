//! Schema types `UseLocalDpi` to `NonVisualInkContentPartProperties`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_UseLocalDpi")]
pub struct UseLocalDpi {
    #[ooxml(attr = "val")]
    pub val: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_TextMath")]
pub struct TextMath {
    #[ooxml(choice)]
    pub math: Vec<TextMathChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// The equation an `a14:m` run holds, or the math settings of the presentation properties.
/// The Open XML SDK gives `a14:CT_TextMath` no content model; PowerPoint writes one Office
/// Math paragraph or equation here.
#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextMathChoice {
    /// The document-level math properties: [MS-ODRAWXML] 2.3.1.11 makes `a14:m` their
    /// container in the presentation properties, and 2.2.5 requires `m:mathPr` as its direct
    /// child there. Inside a paragraph 2.2.5 allows only `m:oMath` and `m:oMathPara`, and
    /// PowerPoint 16.113 for Mac draws nothing for an equation stating one
    /// (`slideglance_math::drawn_by_powerpoint`, math-settings.pptx).
    #[ooxml(child = "m:mathPr")]
    MathPr(Box<m::MathPr>),
    #[ooxml(child = "m:oMathPara")]
    OMathPara(Box<m::OMathPara>),
    #[ooxml(child = "m:oMath")]
    OMath(Box<m::OMath>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_ShadowObscured")]
pub struct ShadowObscured {
    #[ooxml(attr = "val")]
    pub val: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_IsGvmlCanvas")]
pub struct IsGvmlCanvas {
    #[ooxml(attr = "val", required)]
    pub val: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_GvmlContentPart")]
pub struct GvmlContentPart {
    #[ooxml(attr = "bwMode")]
    pub bw_mode: Option<a::BlackWhiteMode>,
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(child = "a14:nvContentPartPr")]
    pub nv_content_part_pr: Option<Box<GvmlContentPartNonVisual>>,
    #[ooxml(child = "a14:xfrm")]
    pub xfrm: Option<Box<a::Transform2D>>,
    #[ooxml(child = "a14:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_GvmlContentPartNonVisual")]
pub struct GvmlContentPartNonVisual {
    #[ooxml(child = "a14:cNvPr", required)]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "a14:cNvContentPartPr")]
    pub c_nv_content_part_pr: Option<Box<NonVisualInkContentPartProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_NonVisualInkContentPartProperties")]
pub struct NonVisualInkContentPartProperties {
    #[ooxml(attr = "isComment")]
    pub is_comment: Option<bool>,
    #[ooxml(child = "a14:cpLocks")]
    pub cp_locks: Option<Box<ContentPartLocking>>,
    #[ooxml(child = "a14:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
