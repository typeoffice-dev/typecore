//! Schema types `CameraTool` to `PictureEffectChoiceChoice`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_CameraTool")]
pub struct CameraTool {
    #[ooxml(attr = "cellRange")]
    pub cell_range: Option<String>,
    #[ooxml(attr = "spid")]
    pub spid: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_CompatExt")]
pub struct CompatExt {
    #[ooxml(attr = "spid")]
    pub spid: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_ContentPartLocking")]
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
    #[ooxml(child = "a14:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_Photo")]
pub struct Photo {
    #[ooxml(child = "a14:imgLayer", required)]
    pub img_layer: Option<Box<PictureLayer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureLayer")]
pub struct PictureLayer {
    #[ooxml(attr = "r:embed")]
    pub r_embed: Option<String>,
    #[ooxml(child = "a14:imgEffect")]
    pub img_effect: Vec<PictureEffect>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffect")]
pub struct PictureEffect {
    #[ooxml(attr = "visible")]
    pub visible: Option<bool>,
    #[ooxml(choice, required)]
    pub choice: Option<PictureEffectChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectBlur")]
pub struct PictureEffectBlur {
    #[ooxml(attr = "radius")]
    pub radius: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectCement")]
pub struct PictureEffectCement {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "crackSpacing")]
    pub crack_spacing: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectChalkSketch")]
pub struct PictureEffectChalkSketch {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "pressure")]
    pub pressure: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectCrisscrossEtching")]
pub struct PictureEffectCrisscrossEtching {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "pressure")]
    pub pressure: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectCutout")]
pub struct PictureEffectCutout {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "numberOfShades")]
    pub number_of_shades: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectFilmGrain")]
pub struct PictureEffectFilmGrain {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "grainSize")]
    pub grain_size: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectGlass")]
pub struct PictureEffectGlass {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "scaling")]
    pub scaling: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectGlowDiffused")]
pub struct PictureEffectGlowDiffused {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "intensity")]
    pub intensity: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectGlowEdges")]
pub struct PictureEffectGlowEdges {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "smoothness")]
    pub smoothness: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectLightScreen")]
pub struct PictureEffectLightScreen {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "gridSize")]
    pub grid_size: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectLineDrawing")]
pub struct PictureEffectLineDrawing {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "pencilSize")]
    pub pencil_size: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectMarker")]
pub struct PictureEffectMarker {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "size")]
    pub size: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectMosiaicBubbles")]
pub struct PictureEffectMosiaicBubbles {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "pressure")]
    pub pressure: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectPaintStrokes")]
pub struct PictureEffectPaintStrokes {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "intensity")]
    pub intensity: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectPaintBrush")]
pub struct PictureEffectPaintBrush {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "brushSize")]
    pub brush_size: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectPastelsSmooth")]
pub struct PictureEffectPastelsSmooth {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "scaling")]
    pub scaling: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectPencilGrayscale")]
pub struct PictureEffectPencilGrayscale {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "pencilSize")]
    pub pencil_size: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectPencilSketch")]
pub struct PictureEffectPencilSketch {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "pressure")]
    pub pressure: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectPhotocopy")]
pub struct PictureEffectPhotocopy {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "detail")]
    pub detail: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectPlasticWrap")]
pub struct PictureEffectPlasticWrap {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "smoothness")]
    pub smoothness: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectTexturizer")]
pub struct PictureEffectTexturizer {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "scaling")]
    pub scaling: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectWatercolorSponge")]
pub struct PictureEffectWatercolorSponge {
    #[ooxml(attr = "trans")]
    pub trans: Option<i64>,
    #[ooxml(attr = "brushSize")]
    pub brush_size: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectBackgroundRemoval")]
pub struct PictureEffectBackgroundRemoval {
    #[ooxml(attr = "t", required)]
    pub t: Option<i64>,
    #[ooxml(attr = "b", required)]
    pub b: Option<i64>,
    #[ooxml(attr = "l", required)]
    pub l: Option<i64>,
    #[ooxml(attr = "r", required)]
    pub r: Option<i64>,
    #[ooxml(child = "a14:foregroundMark")]
    pub foreground_mark: Vec<PictureEffectBackgroundRemovalForegroundMark>,
    #[ooxml(child = "a14:backgroundMark")]
    pub background_mark: Vec<PictureEffectBackgroundRemovalBackgroundMark>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectBackgroundRemovalForegroundMark")]
pub struct PictureEffectBackgroundRemovalForegroundMark {
    #[ooxml(attr = "x1", required)]
    pub x1: Option<i64>,
    #[ooxml(attr = "y1", required)]
    pub y1: Option<i64>,
    #[ooxml(attr = "x2", required)]
    pub x2: Option<i64>,
    #[ooxml(attr = "y2", required)]
    pub y2: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectBackgroundRemovalBackgroundMark")]
pub struct PictureEffectBackgroundRemovalBackgroundMark {
    #[ooxml(attr = "x1", required)]
    pub x1: Option<i64>,
    #[ooxml(attr = "y1", required)]
    pub y1: Option<i64>,
    #[ooxml(attr = "x2", required)]
    pub x2: Option<i64>,
    #[ooxml(attr = "y2", required)]
    pub y2: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectBrightnessContrast")]
pub struct PictureEffectBrightnessContrast {
    #[ooxml(attr = "bright")]
    pub bright: Option<i64>,
    #[ooxml(attr = "contrast")]
    pub contrast: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectColorTemperature")]
pub struct PictureEffectColorTemperature {
    #[ooxml(attr = "colorTemp")]
    pub color_temp: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectSaturation")]
pub struct PictureEffectSaturation {
    #[ooxml(attr = "sat")]
    pub sat: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a14:CT_PictureEffectSharpenSoften")]
pub struct PictureEffectSharpenSoften {
    #[ooxml(attr = "amount")]
    pub amount: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum PictureEffectChoiceChoice {
    #[ooxml(child = "a14:artisticBlur")]
    ArtisticBlur(Box<PictureEffectBlur>),
    #[ooxml(child = "a14:artisticCement")]
    ArtisticCement(Box<PictureEffectCement>),
    #[ooxml(child = "a14:artisticChalkSketch")]
    ArtisticChalkSketch(Box<PictureEffectChalkSketch>),
    #[ooxml(child = "a14:artisticCrisscrossEtching")]
    ArtisticCrisscrossEtching(Box<PictureEffectCrisscrossEtching>),
    #[ooxml(child = "a14:artisticCutout")]
    ArtisticCutout(Box<PictureEffectCutout>),
    #[ooxml(child = "a14:artisticFilmGrain")]
    ArtisticFilmGrain(Box<PictureEffectFilmGrain>),
    #[ooxml(child = "a14:artisticGlass")]
    ArtisticGlass(Box<PictureEffectGlass>),
    #[ooxml(child = "a14:artisticGlowDiffused")]
    ArtisticGlowDiffused(Box<PictureEffectGlowDiffused>),
    #[ooxml(child = "a14:artisticGlowEdges")]
    ArtisticGlowEdges(Box<PictureEffectGlowEdges>),
    #[ooxml(child = "a14:artisticLightScreen")]
    ArtisticLightScreen(Box<PictureEffectLightScreen>),
    #[ooxml(child = "a14:artisticLineDrawing")]
    ArtisticLineDrawing(Box<PictureEffectLineDrawing>),
    #[ooxml(child = "a14:artisticMarker")]
    ArtisticMarker(Box<PictureEffectMarker>),
    #[ooxml(child = "a14:artisticMosiaicBubbles")]
    ArtisticMosiaicBubbles(Box<PictureEffectMosiaicBubbles>),
    #[ooxml(child = "a14:artisticPaintStrokes")]
    ArtisticPaintStrokes(Box<PictureEffectPaintStrokes>),
    #[ooxml(child = "a14:artisticPaintBrush")]
    ArtisticPaintBrush(Box<PictureEffectPaintBrush>),
    #[ooxml(child = "a14:artisticPastelsSmooth")]
    ArtisticPastelsSmooth(Box<PictureEffectPastelsSmooth>),
    #[ooxml(child = "a14:artisticPencilGrayscale")]
    ArtisticPencilGrayscale(Box<PictureEffectPencilGrayscale>),
    #[ooxml(child = "a14:artisticPencilSketch")]
    ArtisticPencilSketch(Box<PictureEffectPencilSketch>),
    #[ooxml(child = "a14:artisticPhotocopy")]
    ArtisticPhotocopy(Box<PictureEffectPhotocopy>),
    #[ooxml(child = "a14:artisticPlasticWrap")]
    ArtisticPlasticWrap(Box<PictureEffectPlasticWrap>),
    #[ooxml(child = "a14:artisticTexturizer")]
    ArtisticTexturizer(Box<PictureEffectTexturizer>),
    #[ooxml(child = "a14:artisticWatercolorSponge")]
    ArtisticWatercolorSponge(Box<PictureEffectWatercolorSponge>),
    #[ooxml(child = "a14:backgroundRemoval")]
    BackgroundRemoval(Box<PictureEffectBackgroundRemoval>),
    #[ooxml(child = "a14:brightnessContrast")]
    BrightnessContrast(Box<PictureEffectBrightnessContrast>),
    #[ooxml(child = "a14:colorTemperature")]
    ColorTemperature(Box<PictureEffectColorTemperature>),
    #[ooxml(child = "a14:saturation")]
    Saturation(Box<PictureEffectSaturation>),
    #[ooxml(child = "a14:sharpenSoften")]
    SharpenSoften(Box<PictureEffectSharpenSoften>),
}
