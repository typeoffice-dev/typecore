//! A fill read from the model: its colours resolved against the palette,
//! its picture's bytes found through the part's relationships.

use typecore_color::{ResolvedColor, Rgb};
use typecore_model::resolve::{Fill, GradientStop, Palette, SchemaColor};
use typecore_model::schema::a;
use typecore_ooxml::Value;
use typecore_ooxml::value::Percent;

use super::Paints;
use crate::effects::blip::BlipEffects;
use crate::error::RenderError;
use crate::picture_data::PictureData;
use crate::units::{degrees, emu_px, fraction};

/// What a fill paints, with its colours resolved.
#[derive(Clone, Debug, PartialEq)]
pub enum FillSpec {
    None,
    Solid(ResolvedColor),
    Gradient(GradientSpec),
    Picture(Box<PictureSpec>),
    Pattern(PatternSpec),
}

/// The kind of a gradient's run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GradientKind {
    /// Along a line at the gradient's angle.
    Linear,
    /// Circles out from the focus (`path="circle"`, and a path naming no
    /// kind, which PowerPoint draws as a circle).
    Circle,
    /// Rectangles out from the focus (`path="rect"`).
    Rectangle,
    /// The shape's own outline shrunk towards the focus (`path="shape"`).
    Shape,
}

impl GradientKind {
    /// True for the three kinds that run out from a focus.
    pub fn is_path(self) -> bool {
        self != Self::Linear
    }
}

/// One stop of a gradient.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    /// From 0 to 1, as stated (not sorted).
    pub position: f64,
    pub color: ResolvedColor,
}

/// A rectangle stated as insets from each side, each a fraction of the
/// box (`a:CT_RelativeRect`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RelRect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl RelRect {
    pub fn of(rect: &a::RelativeRect) -> Self {
        Self {
            left: fraction(rect.l, 0.0),
            top: fraction(rect.t, 0.0),
            right: fraction(rect.r, 0.0),
            bottom: fraction(rect.b, 0.0),
        }
    }

    /// Whether the insets of each axis leave a part of the box between them, or a point or a line
    /// where they meet.
    fn leaves_a_part(&self) -> bool {
        self.left + self.right <= 1.0 && self.top + self.bottom <= 1.0
    }

    pub fn is_zero(&self) -> bool {
        self.left == 0.0 && self.top == 0.0 && self.right == 0.0 && self.bottom == 0.0
    }
}

/// Which copies of a tile are mirrored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mirror {
    pub x: bool,
    pub y: bool,
}

impl Mirror {
    /// The mirror a flip states; an unknown token reads as the schema's
    /// `none`, as SlideGlance 1's parser read it.
    fn of(flip: Option<&a::TileFlipMode>) -> Self {
        match flip {
            Some(a::TileFlipMode::X) => Self { x: true, y: false },
            Some(a::TileFlipMode::Y) => Self { x: false, y: true },
            Some(a::TileFlipMode::Xy) => Self { x: true, y: true },
            Some(a::TileFlipMode::None | a::TileFlipMode::Unknown(_)) | None => Self::default(),
        }
    }
}

/// A gradient fill.
#[derive(Clone, Debug, PartialEq)]
pub struct GradientSpec {
    pub stops: Vec<Stop>,
    /// A linear gradient's direction, in degrees clockwise.
    pub angle: f64,
    /// `a:lin @scaled`: the angle is laid in the box's unit square.
    pub scaled: bool,
    pub kind: GradientKind,
    /// A path gradient's start, as fractions of the box; `None` for a
    /// linear gradient.
    pub center: Option<(f64, f64)>,
    /// The part of the box a path gradient's `a:fillToRect` leaves, which holds the first stop of a
    /// path that is no circle, and of a circle in letters; `None` where it leaves none and for a
    /// gradient that starts at its centre.
    pub start: Option<Box<RelRect>>,
    /// Whether an `a:fillOverlay` paints it, which runs a circle and takes stops at one place
    /// otherwise than a fill.
    pub overlays: bool,
    pub tile_rect: Option<Box<RelRect>>,
    pub flip: Mirror,
    pub rotate_with_shape: bool,
}

/// A preset pattern fill.
#[derive(Clone, Debug, PartialEq)]
pub struct PatternSpec {
    /// The preset's token (`ltDnDiag` where the fill names none).
    pub preset: String,
    pub foreground: ResolvedColor,
    pub background: ResolvedColor,
}

impl PatternSpec {
    /// The pattern `fill` names in `foreground` and `background`, black and
    /// white standing for a colour it does not state.
    pub fn of(
        foreground: Option<ResolvedColor>,
        background: Option<ResolvedColor>,
        fill: &a::PatternFillProperties,
    ) -> Self {
        let opaque = |r, g, b| ResolvedColor::new(Rgb::new(r, g, b), 1.0);
        Self {
            preset: fill
                .prst
                .as_ref()
                .map_or_else(|| "ltDnDiag".to_owned(), Value::format),
            foreground: foreground.unwrap_or_else(|| opaque(0, 0, 0)),
            background: background.unwrap_or_else(|| opaque(0xFF, 0xFF, 0xFF)),
        }
    }
}

/// How a picture fill is tiled (`a:tile`).
#[derive(Clone, Debug, PartialEq)]
pub struct TileSpec {
    /// The offset, in px.
    pub tx: f64,
    pub ty: f64,
    /// The scale of the picture's own size.
    pub sx: f64,
    pub sy: f64,
    pub flip: Mirror,
    /// Where the first tile is aligned, as fractions of the box: `tl` is
    /// `(0, 0)`, `br` `(1, 1)`.
    pub align: (f64, f64),
}

/// A picture fill.
#[derive(Clone, Debug, PartialEq)]
pub struct PictureSpec {
    pub data: PictureData,
    pub tile: Option<TileSpec>,
    pub src_rect: Option<RelRect>,
    /// `a:stretch`'s fill rectangle, all zero for `a:fillRect` with none.
    pub stretch: Option<RelRect>,
    /// `a:alphaModFix @amt`, from 0 to 1.
    pub alpha: f64,
    pub rotate_with_shape: bool,
    /// The blip's colour effects, but a colour change already keyed on the
    /// picture's pixels; `None` for none.
    pub effects: Option<Box<BlipEffects>>,
}

/// Why a picture fill paints nothing: its file is a metafile that neither plays
/// nor wraps a bitmap, or a format whose header the renderer does not read.
pub const UNREAD_PICTURE: &str =
    "a picture whose file is an unreadable metafile or an unknown format";

/// Where a tile's first copy is aligned, as fractions of the box; an
/// unknown token reads as `tl`.
fn tile_align(algn: Option<&a::RectAlignment>) -> (f64, f64) {
    match algn {
        Some(a::RectAlignment::T) => (0.5, 0.0),
        Some(a::RectAlignment::Tr) => (1.0, 0.0),
        Some(a::RectAlignment::L) => (0.0, 0.5),
        Some(a::RectAlignment::Ctr) => (0.5, 0.5),
        Some(a::RectAlignment::R) => (1.0, 0.5),
        Some(a::RectAlignment::Bl) => (0.0, 1.0),
        Some(a::RectAlignment::B) => (0.5, 1.0),
        Some(a::RectAlignment::Br) => (1.0, 1.0),
        Some(a::RectAlignment::Tl | a::RectAlignment::Unknown(_)) | None => (0.0, 0.0),
    }
}

impl Paints<'_> {
    /// `fill` with its colours resolved, `placeholder` standing for a
    /// theme format's `phClr`. A picture fill whose bytes the document does not
    /// hold, or whose format the renderer cannot place, paints nothing.
    pub fn fill(
        &self,
        fill: Fill<'_>,
        placeholder: Option<SchemaColor<'_>>,
    ) -> Result<FillSpec, RenderError> {
        let palette = self.palette;
        Ok(match fill {
            Fill::None | Fill::Group => FillSpec::None,
            Fill::Solid(s) => FillSpec::Solid(palette.solid(s, placeholder)?),
            Fill::Gradient(g) => FillSpec::Gradient(gradient(palette, g, placeholder)?),
            Fill::Pattern(p) => FillSpec::Pattern(pattern(palette, p, placeholder)?),
            Fill::Picture(b) => self.picture(b, placeholder)?,
        })
    }

    /// A picture fill whose bytes the part's relationships reach; none
    /// where they reach no file, which draws nothing.
    ///
    /// The picture is the blip's SVG original (`asvg:svgBlip`) where it has one, which draws
    /// crisp at any scale: PowerPoint 16.114 draws nothing in its place, not the raster beside
    /// it, where the original does not read ([`PictureData::svg`]). Else it is the blip's file: a
    /// raster, or an EMF or WMF played to SVG ([`PictureData::metafile`]). A file no reader
    /// recognises (a metafile that neither plays nor wraps a bitmap, a format whose header the
    /// renderer does not read) is still the picture's: it is drawn as a box marked as a picture
    /// that cannot be shown.
    /// A colour change that is the first colour stage of the blip's chain is
    /// keyed on the picture's own pixels here, where they decode. `placeholder` stands for
    /// `phClr` in the blip's effects, as a theme format's duotone names it.
    pub fn picture(
        &self,
        fill: &a::BlipFillProperties,
        placeholder: Option<SchemaColor<'_>>,
    ) -> Result<FillSpec, RenderError> {
        let Some(blip) = fill.blip.as_deref() else {
            return Ok(FillSpec::None);
        };
        if self.broken_link(blip).is_some() {
            return Ok(FillSpec::None);
        }
        let read = self.pictures;
        let data = if let Some(svg) = self.svg_original(blip).and_then(Result::ok) {
            read.svg(&svg)
        } else if let Some(file) = self.blip_file(blip).and_then(Result::ok) {
            let data = read.raster(&file).or_else(|| read.metafile(&file));
            Some(data.unwrap_or_else(|| PictureData::unread(&file)))
        } else {
            None
        };
        let Some(mut data) = data else {
            return Ok(FillSpec::None);
        };
        let (mut effects, alpha) = self.blip_effects(blip, placeholder)?;
        if let Some(change) = effects.source_keyed_change()
            && let Some(keyed) = read.changed(&data.image, &change)
        {
            data.image = keyed;
            effects.clr_change = None;
        }
        let (tile, stretch) = match &fill.choice {
            Some(a::BlipFillPropertiesChoiceChoice::Tile(t)) => (
                Some(TileSpec {
                    tx: emu_px(t.tx),
                    ty: emu_px(t.ty),
                    sx: fraction(t.sx, 1.0),
                    sy: fraction(t.sy, 1.0),
                    flip: Mirror::of(t.flip.as_ref()),
                    align: tile_align(t.algn.as_ref()),
                }),
                None,
            ),
            Some(a::BlipFillPropertiesChoiceChoice::Stretch(s)) => (
                None,
                Some(s.fill_rect.as_deref().map(RelRect::of).unwrap_or_default()),
            ),
            None => (None, None),
        };
        Ok(FillSpec::Picture(Box::new(PictureSpec {
            data,
            tile,
            src_rect: fill.src_rect.as_deref().map(RelRect::of),
            stretch,
            alpha,
            rotate_with_shape: fill.rot_with_shape.unwrap_or(true),
            effects: (!effects.is_empty()).then(|| Box::new(effects)),
        })))
    }
}

/// A gradient fill's stops, run and tile.
pub fn gradient(
    palette: &Palette,
    fill: &a::GradientFillProperties,
    placeholder: Option<SchemaColor<'_>>,
) -> Result<GradientSpec, RenderError> {
    Ok(gradient_of(
        &palette.gradient_stops(fill, placeholder)?,
        fill,
    ))
}

/// A gradient fill's run and tile, its stops already resolved.
pub fn gradient_of(resolved: &[GradientStop], fill: &a::GradientFillProperties) -> GradientSpec {
    let stops = resolved
        .iter()
        .map(|s| Stop {
            position: s.position,
            color: s.color,
        })
        .collect();
    let (kind, angle, scaled, center, start) = match &fill.choice {
        Some(a::GradientFillPropertiesChoiceChoice::Path(path)) => {
            let kind = match &path.path {
                Some(a::PathShadeType::Rect) => GradientKind::Rectangle,
                Some(a::PathShadeType::Shape) => GradientKind::Shape,
                Some(a::PathShadeType::Circle | a::PathShadeType::Unknown(_)) | None => {
                    GradientKind::Circle
                }
            };
            let stated = path.fill_to_rect.as_deref();
            let start = stated
                .map(RelRect::of)
                .filter(RelRect::leaves_a_part)
                .map(Box::new);
            (kind, 0.0, false, Some(path_center(stated)), start)
        }
        Some(a::GradientFillPropertiesChoiceChoice::Lin(lin)) => (
            GradientKind::Linear,
            degrees(lin.ang),
            // An absent `@scaled` holds the angle on the page, which is
            // what PowerPoint 16.113 for Mac draws.
            lin.scaled.unwrap_or(false),
            None,
            None,
        ),
        None => (GradientKind::Linear, 0.0, false, None, None),
    };
    GradientSpec {
        stops,
        angle,
        scaled,
        kind,
        center,
        start,
        overlays: false,
        tile_rect: fill.tile_rect.as_deref().map(|r| Box::new(RelRect::of(r))),
        flip: Mirror::of(fill.flip.as_ref()),
        rotate_with_shape: fill.rot_with_shape.unwrap_or(true),
    }
}

/// Where a path gradient starts, from its `a:fillToRect`: along each axis
/// the near inset's share of the two. Measured in PowerPoint (the PDF it
/// saves states the shading's start point): insets `l=20% r=60%` start the
/// gradient at 25% of the width, not at the 30% midpoint of the rectangle
/// they leave, and `t=-80% b=180%` start it 80% above the box. Two insets of
/// nothing start it at the near side, and a path that states no `a:fillToRect`
/// starts at the middle (PowerPoint 16.114,
/// `testing/powerpoint-probes/overlay-blends`).
fn path_center(rect: Option<&a::RelativeRect>) -> (f64, f64) {
    let Some(rect) = rect else {
        return (0.5, 0.5);
    };
    let share = |near: Option<Percent>, far: Option<Percent>| {
        let (near, far) = (
            near.map_or(0.0, |p| p.0 as f64),
            far.map_or(0.0, |p| p.0 as f64),
        );
        let sum = near + far;
        if sum == 0.0 { 0.0 } else { near / sum }
    };
    (share(rect.l, rect.r), share(rect.t, rect.b))
}

/// A pattern fill. A colour it does not state is PowerPoint's: a missing
/// foreground draws black and a missing background white, on a shape and on
/// text alike (PowerPoint 16.113.4 for Mac,
/// `testing/powerpoint-probes/fills-and-shadows`, `shape-pattern-bare`,
/// `shape-pattern-bg-only`, `text-pattern-colourless`), and on a page's
/// background, a table's cells, a table's own fill and an outline (PowerPoint
/// 16.114 for Mac, `testing/powerpoint-probes/not-drawn`, `pattern`).
pub fn pattern(
    palette: &Palette,
    fill: &a::PatternFillProperties,
    placeholder: Option<SchemaColor<'_>>,
) -> Result<PatternSpec, RenderError> {
    let colour = |c: Option<&a::Color>| -> Result<Option<ResolvedColor>, RenderError> {
        match c.and_then(SchemaColor::of) {
            Some(color) => Ok(Some(palette.resolve_with(color, placeholder)?)),
            None => Ok(None),
        }
    };
    Ok(PatternSpec::of(
        colour(fill.fg_clr.as_deref())?,
        colour(fill.bg_clr.as_deref())?,
        fill,
    ))
}

/// Whether a pattern fill states both its colours: a fill overlay stating
/// one or none paints nothing (`overlay-pattern-bare`, `overlay-pattern-bg-only`).
pub fn states_both_colours(fill: &a::PatternFillProperties) -> bool {
    let stated = |c: Option<&a::Color>| c.and_then(SchemaColor::of).is_some();
    stated(fill.fg_clr.as_deref()) && stated(fill.bg_clr.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PowerPoint 16.114 on a box under circles (`testing/powerpoint-probes/overlay-blends`,
    /// `make_run_deck.py`): insets of nothing on every side start at the top left corner, a path
    /// without an `a:fillToRect` in the middle.
    #[test]
    fn a_path_without_insets_starts_in_the_middle_and_insets_of_nothing_at_the_corner() {
        let rect = |l, t, r, b| a::RelativeRect {
            l: Some(Percent(l)),
            t: Some(Percent(t)),
            r: Some(Percent(r)),
            b: Some(Percent(b)),
            ..a::RelativeRect::default()
        };
        assert_eq!(path_center(None), (0.5, 0.5));
        assert_eq!(path_center(Some(&rect(0, 0, 0, 0))), (0.0, 0.0));
        let part = path_center(Some(&rect(20_000, 50_000, 60_000, 50_000)));
        assert_eq!(part, (0.25, 0.5));
    }
}
