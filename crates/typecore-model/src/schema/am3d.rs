//! Schema-bound types of the `am3d` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, aoe, ask, asl,
    asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp, m,
    oac, pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_AmbientLight")]
pub struct AmbientLight {
    #[ooxml(attr = "enabled")]
    pub enabled: Option<bool>,
    #[ooxml(child = "am3d:clr", required)]
    pub clr: Option<Box<a::Color>>,
    #[ooxml(child = "am3d:illuminance", required)]
    pub illuminance: Option<Box<PositiveRatio>>,
    #[ooxml(child = "am3d:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_PositiveRatio")]
pub struct PositiveRatio {
    #[ooxml(attr = "n", required)]
    pub n: Option<u64>,
    #[ooxml(attr = "d", required)]
    pub d: Option<u64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_DirectionalLight")]
pub struct DirectionalLight {
    #[ooxml(attr = "enabled")]
    pub enabled: Option<bool>,
    #[ooxml(attr = "angularRad", required)]
    pub angular_rad: Option<i64>,
    #[ooxml(child = "am3d:clr", required)]
    pub clr: Option<Box<a::Color>>,
    #[ooxml(child = "am3d:illuminance", required)]
    pub illuminance: Option<Box<PositiveRatio>>,
    #[ooxml(child = "am3d:pos", required)]
    pub pos: Option<Box<a::Point3D>>,
    #[ooxml(child = "am3d:lookAt", required)]
    pub look_at: Option<Box<a::Point3D>>,
    #[ooxml(child = "am3d:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_Model3D")]
pub struct Model3D {
    #[ooxml(attr = "r:embed")]
    pub r_embed: Option<String>,
    #[ooxml(attr = "r:link")]
    pub r_link: Option<String>,
    #[ooxml(child = "am3d:spPr", required)]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "am3d:camera", required)]
    pub camera: Option<Box<Model3DCamera>>,
    #[ooxml(child = "am3d:trans", required)]
    pub trans: Option<Box<Model3DTransform>>,
    #[ooxml(child = "am3d:attrSrcUrl")]
    pub attr_src_url: Option<Box<a1611::PictureAttributionSourceURL>>,
    #[ooxml(child = "am3d:raster")]
    pub raster: Option<Box<Model3DRaster>>,
    /// MS-ODRAWXML types it `a:CT_OfficeArtExtensionList`: PowerPoint writes `a:ext`
    /// children here, not the `am3d:ext` the Open XML SDK lists (`sdk-corrections.json`).
    #[ooxml(child = "am3d:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(choice, required)]
    pub choice: Option<Model3DChoiceChoice>,
    #[ooxml(child = "am3d:ambientLight")]
    pub ambient_light: Option<Box<AmbientLight>>,
    #[ooxml(choice)]
    pub choice_2: Vec<Model3DChoice2Choice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_Model3DCamera")]
pub struct Model3DCamera {
    #[ooxml(child = "am3d:pos", required)]
    pub pos: Option<Box<a::Point3D>>,
    #[ooxml(child = "am3d:up", required)]
    pub up: Option<Box<a::Vector3D>>,
    #[ooxml(child = "am3d:lookAt", required)]
    pub look_at: Option<Box<a::Point3D>>,
    #[ooxml(choice, required)]
    pub choice: Option<Model3DCameraChoiceChoice>,
    #[ooxml(child = "am3d:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_OrthographicProjection")]
pub struct OrthographicProjection {
    #[ooxml(child = "am3d:sz", required)]
    pub sz: Option<Box<PositiveRatio>>,
    #[ooxml(child = "am3d:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_PerspectiveProjection")]
pub struct PerspectiveProjection {
    #[ooxml(attr = "fov", required)]
    pub fov: Option<i64>,
    #[ooxml(child = "am3d:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum Model3DCameraChoiceChoice {
    #[ooxml(child = "am3d:orthographic")]
    Orthographic(Box<OrthographicProjection>),
    #[ooxml(child = "am3d:perspective")]
    Perspective(Box<PerspectiveProjection>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_Model3DTransform")]
pub struct Model3DTransform {
    #[ooxml(child = "am3d:meterPerModelUnit")]
    pub meter_per_model_unit: Option<Box<PositiveRatio>>,
    #[ooxml(child = "am3d:preTrans")]
    pub pre_trans: Option<Box<a::Vector3D>>,
    #[ooxml(child = "am3d:scale")]
    pub scale: Option<Box<Scale3D>>,
    #[ooxml(child = "am3d:rot")]
    pub rot: Option<Box<Rotate3D>>,
    #[ooxml(child = "am3d:postTrans")]
    pub post_trans: Option<Box<a::Vector3D>>,
    #[ooxml(child = "am3d:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_Scale3D")]
pub struct Scale3D {
    #[ooxml(child = "am3d:sx", required)]
    pub sx: Option<Box<a::Ratio>>,
    #[ooxml(child = "am3d:sy", required)]
    pub sy: Option<Box<a::Ratio>>,
    #[ooxml(child = "am3d:sz", required)]
    pub sz: Option<Box<a::Ratio>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_Rotate3D")]
pub struct Rotate3D {
    #[ooxml(attr = "ax")]
    pub ax: Option<i64>,
    #[ooxml(attr = "ay")]
    pub ay: Option<i64>,
    #[ooxml(attr = "az")]
    pub az: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_Model3DRaster")]
pub struct Model3DRaster {
    #[ooxml(attr = "rName", required)]
    pub r_name: Option<String>,
    #[ooxml(attr = "rVer", required)]
    pub r_ver: Option<String>,
    #[ooxml(child = "am3d:blip")]
    pub blip: Option<Box<a::Blip>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_Model3DExtensionList")]
pub struct Model3DExtensionList {
    #[ooxml(child = "am3d:ext")]
    pub ext: Vec<Model3DExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_Model3DExtension")]
pub struct Model3DExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "a3danim:embedAnim")]
    pub embed_anim: Option<Box<a3danim::EmbeddedAnimation>>,
    #[ooxml(child = "a3danim:posterFrame")]
    pub poster_frame: Option<Box<a3danim::PosterFrame>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_ObjectViewport")]
pub struct ObjectViewport {
    #[ooxml(attr = "viewportSz", required)]
    pub viewport_sz: Option<i64>,
    #[ooxml(child = "am3d:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_WindowViewport")]
pub struct WindowViewport {
    #[ooxml(child = "am3d:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum Model3DChoiceChoice {
    #[ooxml(child = "am3d:objViewport")]
    ObjViewport(Box<ObjectViewport>),
    #[ooxml(child = "am3d:winViewport")]
    WinViewport(Box<WindowViewport>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_PointLight")]
pub struct PointLight {
    #[ooxml(attr = "enabled")]
    pub enabled: Option<bool>,
    #[ooxml(attr = "rad", required)]
    pub rad: Option<i64>,
    #[ooxml(child = "am3d:clr", required)]
    pub clr: Option<Box<a::Color>>,
    #[ooxml(child = "am3d:intensity", required)]
    pub intensity: Option<Box<PositiveRatio>>,
    #[ooxml(child = "am3d:pos", required)]
    pub pos: Option<Box<a::Point3D>>,
    #[ooxml(child = "am3d:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_SpotLight")]
pub struct SpotLight {
    #[ooxml(attr = "enabled")]
    pub enabled: Option<bool>,
    #[ooxml(attr = "rad", required)]
    pub rad: Option<i64>,
    #[ooxml(attr = "spotAng", required)]
    pub spot_ang: Option<i64>,
    #[ooxml(child = "am3d:clr", required)]
    pub clr: Option<Box<a::Color>>,
    #[ooxml(child = "am3d:intensity", required)]
    pub intensity: Option<Box<PositiveRatio>>,
    #[ooxml(child = "am3d:pos", required)]
    pub pos: Option<Box<a::Point3D>>,
    #[ooxml(child = "am3d:lookAt", required)]
    pub look_at: Option<Box<a::Point3D>>,
    #[ooxml(child = "am3d:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "am3d:CT_UnknownLight")]
pub struct UnknownLight {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum Model3DChoice2Choice {
    #[ooxml(child = "am3d:ptLight")]
    PtLight(Box<PointLight>),
    #[ooxml(child = "am3d:spotLight")]
    SpotLight(Box<SpotLight>),
    #[ooxml(child = "am3d:dirLight")]
    DirLight(Box<DirectionalLight>),
    #[ooxml(child = "am3d:unkLight")]
    UnkLight(Box<UnknownLight>),
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        AmbientLight::binding(),
        PositiveRatio::binding(),
        DirectionalLight::binding(),
        Model3D::binding(),
        Model3DCamera::binding(),
        OrthographicProjection::binding(),
        PerspectiveProjection::binding(),
        Model3DTransform::binding(),
        Scale3D::binding(),
        Rotate3D::binding(),
        Model3DRaster::binding(),
        Model3DExtensionList::binding(),
        Model3DExtension::binding(),
        ObjectViewport::binding(),
        WindowViewport::binding(),
        PointLight::binding(),
        SpotLight::binding(),
        UnknownLight::binding(),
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
