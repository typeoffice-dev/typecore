//! Schema-bound types of the `cs` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cx, dgm, dgm14, dgm1611, dsp, m,
    oac, pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

mod axis_props;
mod view3_d_props;

pub use axis_props::*;
pub use view3_d_props::*;

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        AxisProps::binding(),
        ChartStyle::binding(),
        StyleEntry::binding(),
        StyleReference::binding(),
        StyleColor::binding(),
        FontReference::binding(),
        MarkerLayout::binding(),
        ColorStyle::binding(),
        ColorStyleVariation::binding(),
        DataLabelsProps::binding(),
        DataSeriesProps::binding(),
        DataTableProps::binding(),
        LegendProps::binding(),
        View3DProps::binding(),
        TitleProps::binding(),
        TrendlineProps::binding(),
    ]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<slideglance_ooxml::TokenBinding> {
    vec![
        Boolean::BINDING,
        TickMark::BINDING,
        TickLabelPosition::BINDING,
        StyleColorEnum::BINDING,
        MarkerStyle::BINDING,
        ColorStyleMethodEnum::BINDING,
        DataLabelsPosition::BINDING,
        LegendPosition::BINDING,
        TitlePosition::BINDING,
        StyleEntryModifierEnum::BINDING,
        StyleReferenceModifierEnum::BINDING,
    ]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<slideglance_ooxml::UnionBinding> {
    vec![
        StyleEntryMods::BINDING,
        StyleReferenceMods::BINDING,
        StyleColorVal::BINDING,
        FontReferenceMods::BINDING,
        ColorStyleMeth::BINDING,
    ]
}
