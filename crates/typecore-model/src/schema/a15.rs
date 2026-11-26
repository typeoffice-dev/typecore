//! Schema-bound types of the `a15` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask, asl,
    asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp, m,
    oac, pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a15:CT_NonVisualGroupProps")]
pub struct NonVisualGroupProps {
    #[ooxml(attr = "isLegacyGroup")]
    pub is_legacy_group: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a15:CT_BackgroundPr")]
pub struct BackgroundPr {
    #[ooxml(attr = "bwMode")]
    pub bw_mode: Option<a::BlackWhiteMode>,
    #[ooxml(attr = "bwPure")]
    pub bw_pure: Option<a::BlackWhiteMode>,
    #[ooxml(attr = "bwNormal")]
    pub bw_normal: Option<a::BlackWhiteMode>,
    #[ooxml(attr = "targetScreenSize")]
    pub target_screen_size: Option<TargetScreenSz>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(TargetScreenSz, "a15:ST_TargetScreenSz", { V544x376 => "544x376", V640x480 => "640x480", V720x512 => "720x512", V800x600 => "800x600", V1024x768 => "1024x768", V1152x882 => "1152x882", V1152x900 => "1152x900", V1280x1024 => "1280x1024", V1600x1200 => "1600x1200", V1800x1440 => "1800x1440", V1920x1200 => "1920x1200" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a15:CT_ObjectPr")]
pub struct ObjectPr {
    #[ooxml(attr = "objectId")]
    pub object_id: Option<String>,
    #[ooxml(attr = "isActiveX")]
    pub is_active_x: Option<bool>,
    #[ooxml(attr = "linkType")]
    pub link_type: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a15:CT_SignatureLine")]
pub struct SignatureLine {
    #[ooxml(attr = "isSignatureLine")]
    pub is_signature_line: Option<bool>,
    #[ooxml(attr = "id")]
    pub id: Option<String>,
    #[ooxml(attr = "provId")]
    pub prov_id: Option<String>,
    #[ooxml(attr = "signingInstructionsSet")]
    pub signing_instructions_set: Option<bool>,
    #[ooxml(attr = "allowComments")]
    pub allow_comments: Option<bool>,
    #[ooxml(attr = "showSignDate")]
    pub show_sign_date: Option<bool>,
    #[ooxml(attr = "suggestedSigner")]
    pub suggested_signer: Option<String>,
    #[ooxml(attr = "suggestedSigner2")]
    pub suggested_signer2: Option<String>,
    #[ooxml(attr = "suggestedSignerEmail")]
    pub suggested_signer_email: Option<String>,
    #[ooxml(attr = "signingInstructions")]
    pub signing_instructions: Option<String>,
    #[ooxml(attr = "addlXml")]
    pub addl_xml: Option<String>,
    #[ooxml(attr = "sigProvUrl")]
    pub sig_prov_url: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        NonVisualGroupProps::binding(),
        BackgroundPr::binding(),
        ObjectPr::binding(),
        SignatureLine::binding(),
    ]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<slideglance_ooxml::TokenBinding> {
    vec![TargetScreenSz::BINDING]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<slideglance_ooxml::UnionBinding> {
    vec![]
}
