//! Schema-bound types of the `alf` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, am3d, aoe, ask, asl,
    asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp, m,
    oac, pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "alf:CT_LiveFeedProperties")]
pub struct LiveFeedProperties {
    #[ooxml(child = "alf:backgroundProps")]
    pub background_props: Option<Box<LiveFeedBackgroundProperties>>,
    #[ooxml(child = "alf:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "alf:CT_LiveFeedBackgroundProperties")]
pub struct LiveFeedBackgroundProperties {
    #[ooxml(choice)]
    pub choice: Option<LiveFeedBackgroundPropertiesChoiceChoice>,
    #[ooxml(child = "alf:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "alf:CT_BackgroundNormalProperties")]
pub struct BackgroundNormalProperties {
    #[ooxml(child = "alf:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "alf:CT_BackgroundRemovedProperties")]
pub struct BackgroundRemovedProperties {
    #[ooxml(child = "alf:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "alf:CT_BackgroundBlurProperties")]
pub struct BackgroundBlurProperties {
    #[ooxml(child = "alf:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "alf:CT_BackgroundCustomProperties")]
pub struct BackgroundCustomProperties {
    #[ooxml(child = "alf:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum LiveFeedBackgroundPropertiesChoiceChoice {
    #[ooxml(child = "alf:Normal")]
    Normal(Box<BackgroundNormalProperties>),
    #[ooxml(child = "alf:Removed")]
    Removed(Box<BackgroundRemovedProperties>),
    #[ooxml(child = "alf:Blur")]
    Blur(Box<BackgroundBlurProperties>),
    #[ooxml(child = "alf:Custom")]
    Custom(Box<BackgroundCustomProperties>),
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        LiveFeedProperties::binding(),
        LiveFeedBackgroundProperties::binding(),
        BackgroundNormalProperties::binding(),
        BackgroundRemovedProperties::binding(),
        BackgroundBlurProperties::binding(),
        BackgroundCustomProperties::binding(),
    ]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<slideglance_ooxml::TokenBinding> {
    vec![]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<slideglance_ooxml::UnionBinding> {
    vec![]
}
