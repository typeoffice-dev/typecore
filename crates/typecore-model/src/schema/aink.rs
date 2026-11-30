//! Schema-bound types of the `aink` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, alf, am3d, aoe, ask, asl,
    asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp, m,
    oac, pic, sle, thm15, tsle,
};
#[allow(unused_imports)]
use typecore_ooxml::value as units;

typecore_ooxml::token_enum!(ExtendedBrushPropertyName, "aink:ST_ExtendedBrushPropertyName", { InkEffects => "inkEffects", AnchorX => "anchorX", AnchorY => "anchorY", ScaleFactor => "scaleFactor" });

typecore_ooxml::token_enum!(InkEffectsType, "aink:ST_InkEffectsType", { None => "none", Pencil => "pencil", Rainbow => "rainbow", Galaxy => "galaxy", Gold => "gold", Silver => "silver", Lava => "lava", Ocean => "ocean", Rosegold => "rosegold", Bronze => "bronze" });

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<typecore_ooxml::TypeBinding> {
    vec![]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<typecore_ooxml::TokenBinding> {
    vec![ExtendedBrushPropertyName::BINDING, InkEffectsType::BINDING]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<typecore_ooxml::UnionBinding> {
    vec![]
}
