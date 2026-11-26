//! Schema-bound types of the `dgm` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm14, dgm1611, dsp, m,
    oac, pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

mod color_transform;
mod description;
mod for_each_choice_choice;

pub use color_transform::*;
pub use description::*;
pub use for_each_choice_choice::*;

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        ColorTransform::binding(),
        CTName::binding(),
        CTDescription::binding(),
        CTCategories::binding(),
        CTCategory::binding(),
        CTStyleLabel::binding(),
        Colors::binding(),
        ColorTransformHeader::binding(),
        ColorTransformHeaderLst::binding(),
        DataModelRoot::binding(),
        PtList::binding(),
        Pt::binding(),
        ElemPropSet::binding(),
        LayoutVariablePropertySet::binding(),
        OrgChart::binding(),
        ChildMax::binding(),
        ChildPref::binding(),
        BulletEnabled::binding(),
        Direction::binding(),
        HierBranchStyle::binding(),
        AnimOne::binding(),
        AnimLvl::binding(),
        ResizeHandles::binding(),
        CxnList::binding(),
        Cxn::binding(),
        DiagramDefinition::binding(),
        Name::binding(),
        Description::binding(),
        Categories::binding(),
        Category::binding(),
        SampleData::binding(),
        DataModel::binding(),
        LayoutNode::binding(),
        Algorithm::binding(),
        Parameter::binding(),
        Shape::binding(),
        AdjLst::binding(),
        Adj::binding(),
        PresentationOf::binding(),
        Constraints::binding(),
        Constraint::binding(),
        Rules::binding(),
        NumericRule::binding(),
        ForEach::binding(),
        Choose::binding(),
        When::binding(),
        Otherwise::binding(),
        DiagramDefinitionExtensionList::binding(),
        DiagramDefinitionExtension::binding(),
        DiagramDefinitionHeader::binding(),
        DiagramDefinitionHeaderLst::binding(),
        RelIds::binding(),
        StyleDefinition::binding(),
        SDName::binding(),
        SDDescription::binding(),
        SDCategories::binding(),
        SDCategory::binding(),
        StyleLabel::binding(),
        TextProps::binding(),
        StyleDefinitionHeader::binding(),
        StyleDefinitionHeaderLst::binding(),
    ]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<slideglance_ooxml::TokenBinding> {
    vec![
        ClrAppMethod::BINDING,
        HueDir::BINDING,
        PtType::BINDING,
        Direction2::BINDING,
        HierBranchStyle2::BINDING,
        AnimOneStr::BINDING,
        AnimLvlStr::BINDING,
        ResizeHandlesStr::BINDING,
        CxnType::BINDING,
        ChildOrderType::BINDING,
        AlgorithmType::BINDING,
        ParameterId::BINDING,
        DiagramHorizontalAlignment::BINDING,
        VerticalAlignment::BINDING,
        ChildDirection::BINDING,
        ChildAlignment::BINDING,
        SecondaryChildAlignment::BINDING,
        LinearDirection::BINDING,
        SecondaryLinearDirection::BINDING,
        StartingElement::BINDING,
        BendPoint::BINDING,
        ConnectorRouting::BINDING,
        ArrowheadStyle::BINDING,
        ConnectorDimension::BINDING,
        RotationPath::BINDING,
        CenterShapeMapping::BINDING,
        NodeHorizontalAlignment::BINDING,
        NodeVerticalAlignment::BINDING,
        FallbackDimension::BINDING,
        TextDirection::BINDING,
        PyramidAccentPosition::BINDING,
        PyramidAccentTextMargin::BINDING,
        TextBlockDirection::BINDING,
        TextAnchorHorizontal::BINDING,
        TextAnchorVertical::BINDING,
        DiagramTextAlignment::BINDING,
        AutoTextRotation::BINDING,
        GrowDirection::BINDING,
        FlowDirection::BINDING,
        ContinueDirection::BINDING,
        Breakpoint::BINDING,
        Offset::BINDING,
        HierarchyAlignment::BINDING,
        ConnectorPoint::BINDING,
        OutputShapeType::BINDING,
        AxisType::BINDING,
        ElementType::BINDING,
        ConstraintType::BINDING,
        ConstraintRelationship::BINDING,
        BoolOperator::BINDING,
        FunctionType::BINDING,
        VariableType::BINDING,
        FunctionOperator::BINDING,
        HorizontalAlignment::BINDING,
        TextAlignment::BINDING,
    ]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<slideglance_ooxml::UnionBinding> {
    vec![
        ParameterVal::BINDING,
        LayoutShapeType::BINDING,
        AxisTypes::BINDING,
        ElementTypes::BINDING,
        FunctionArgument::BINDING,
        FunctionValue::BINDING,
    ]
}
