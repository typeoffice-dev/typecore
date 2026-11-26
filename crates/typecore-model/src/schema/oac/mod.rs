//! Schema-bound types of the `oac` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp,
    m, pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

mod compress_picture_props;
mod table_cell_moniker_list;

pub use compress_picture_props::*;
pub use table_cell_moniker_list::*;

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        CompressPictureProps::binding(),
        ConnectorMoniker::binding(),
        ConnectorMonikerList::binding(),
        DocumentContextMonikerList::binding(),
        DrawingElementMonikerList::binding(),
        DrawingElementPackage::binding(),
        DrawingMonikerList::binding(),
        DrawingSelectionStgList::binding(),
        EditorSelectionStgList::binding(),
        Empty::binding(),
        GraphicFrameMoniker::binding(),
        GraphicFrameMonikerList::binding(),
        GraphicParentMonikerList::binding(),
        GroupCommand::binding(),
        ShapeMoniker::binding(),
        GroupShapeMoniker::binding(),
        PictureMoniker::binding(),
        InkMoniker::binding(),
        GroupShapeMonikerList::binding(),
        HyperlinkMonikerList::binding(),
        ImgLink::binding(),
        InkMonikerList::binding(),
        Model3DMonikerList::binding(),
        ModifyHyperlinkProps::binding(),
        HyperlinkProps::binding(),
        ModifyNonVisualConnectorProps::binding(),
        ModifyNonVisualDrawingShapeProps::binding(),
        ModifyNonVisualGraphicFrameProps::binding(),
        ModifyNonVisualInkProps::binding(),
        ModifyNonVisualPictureProps::binding(),
        ModifyShapeStyleProps::binding(),
        PictureMonikerList::binding(),
        RelativeRectProps::binding(),
        ResourceUrl::binding(),
        SVGBlipMonikerList::binding(),
        ShapeMonikerList::binding(),
        TableCellMonikerList::binding(),
        TableColumnMonikerList::binding(),
        TableMonikerList::binding(),
        TableRowMonikerList::binding(),
        TextBodyMonikerList::binding(),
        TextBodyPackage::binding(),
        TextCharRangeContext::binding(),
        TextCharRangeMonikerList::binding(),
        ViewSelectionStgList::binding(),
        ImgData::binding(),
        ModifyNonVisualDrawingProps::binding(),
        ModifyNonVisualGroupDrawingShapeProps::binding(),
        ModifyTransformProps::binding(),
        ResetBlipFillProperties::binding(),
        ResetGroupShapeProperties::binding(),
        ResetHyperlinkProps::binding(),
        ResetNonVisualConnectorProps::binding(),
        ResetNonVisualPictureProps::binding(),
        ResetShapeProperties::binding(),
        ShapePropsMonikerList::binding(),
    ]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<slideglance_ooxml::TokenBinding> {
    vec![CTResourceLinkage::BINDING, DetachConnection::BINDING]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<slideglance_ooxml::UnionBinding> {
    vec![]
}
