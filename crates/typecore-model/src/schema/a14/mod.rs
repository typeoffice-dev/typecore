//! Schema-bound types of the `a14` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask, asl,
    asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp, m,
    oac, pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

mod camera_tool;
mod use_local_dpi;

pub use camera_tool::*;
pub use use_local_dpi::*;

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        CameraTool::binding(),
        CompatExt::binding(),
        ContentPartLocking::binding(),
        Photo::binding(),
        PictureLayer::binding(),
        PictureEffect::binding(),
        PictureEffectBlur::binding(),
        PictureEffectCement::binding(),
        PictureEffectChalkSketch::binding(),
        PictureEffectCrisscrossEtching::binding(),
        PictureEffectCutout::binding(),
        PictureEffectFilmGrain::binding(),
        PictureEffectGlass::binding(),
        PictureEffectGlowDiffused::binding(),
        PictureEffectGlowEdges::binding(),
        PictureEffectLightScreen::binding(),
        PictureEffectLineDrawing::binding(),
        PictureEffectMarker::binding(),
        PictureEffectMosiaicBubbles::binding(),
        PictureEffectPaintStrokes::binding(),
        PictureEffectPaintBrush::binding(),
        PictureEffectPastelsSmooth::binding(),
        PictureEffectPencilGrayscale::binding(),
        PictureEffectPencilSketch::binding(),
        PictureEffectPhotocopy::binding(),
        PictureEffectPlasticWrap::binding(),
        PictureEffectTexturizer::binding(),
        PictureEffectWatercolorSponge::binding(),
        PictureEffectBackgroundRemoval::binding(),
        PictureEffectBackgroundRemovalForegroundMark::binding(),
        PictureEffectBackgroundRemovalBackgroundMark::binding(),
        PictureEffectBrightnessContrast::binding(),
        PictureEffectColorTemperature::binding(),
        PictureEffectSaturation::binding(),
        PictureEffectSharpenSoften::binding(),
        UseLocalDpi::binding(),
        TextMath::binding(),
        ShadowObscured::binding(),
        IsGvmlCanvas::binding(),
        GvmlContentPart::binding(),
        GvmlContentPartNonVisual::binding(),
        NonVisualInkContentPartProperties::binding(),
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
