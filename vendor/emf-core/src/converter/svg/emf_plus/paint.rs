//! Brushes and pens of the EMF+ SVG player (MS-EMFPLUS 2.2.1.1 and
//! 2.2.1.7) turned into SVG fill and stroke attributes and the gradient
//! and pattern definitions they reference.

use super::{
    StoredBitmap,
    geometry::{Matrix, Point, num},
};
use crate::{
    converter::{PlayError, emf_plus::bitmap::DecodedBitmap, svg::node::Node},
    imports::*,
    parser::emf_plus::{
        BrushDataFlags, DashedLineCapType, HatchStyle, LineCapType,
        LineJoinType, LineStyle, PenAlignment, PenDataFlags, UnitType,
        WrapMode,
        objects::{
            EmfPlusARGB, EmfPlusBoundaryData, EmfPlusBrush, EmfPlusBrushData,
            EmfPlusImageData, EmfPlusLinearGradientBrushData,
            EmfPlusObjectData, EmfPlusPathGradientBrushData, EmfPlusPen,
            EmfPlusPenData,
        },
    },
};

/// Adds `node` to the document's definitions under the next free id,
/// the id scheme of the SVG player's own definitions, and returns that
/// id.
pub(super) fn push_definition(defs: &mut Vec<Node>, node: Node) -> String {
    let id = format!("defs{}", defs.len());
    defs.push(node.set("id", id.clone()));

    id
}

/// The `#RRGGBB` value of an ARGB colour.
pub(super) fn rgb(c: &EmfPlusARGB) -> String {
    format!("#{:02X}{:02X}{:02X}", c.red, c.green, c.blue)
}

/// The opacity of an ARGB colour.
pub(super) fn opacity(c: &EmfPlusARGB) -> f64 {
    f64::from(c.alpha) / 255.0
}

/// A paint server: a colour, or a reference to a definition.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Paint {
    pub value: String,
    pub opacity: Option<f64>,
}

impl Paint {
    pub fn color(c: &EmfPlusARGB) -> Self {
        Self { value: rgb(c), opacity: Some(opacity(c)) }
    }

    fn url(id: &str) -> Self {
        Self { value: format!("url(#{id})"), opacity: None }
    }

    /// Sets `property` (`fill` or `stroke`) and its opacity on `node`.
    pub fn apply(&self, node: Node, property: &str) -> Node {
        let node = node.set(property, &self.value);

        match self.opacity {
            Some(o) if o < 1.0 => {
                node.set(format!("{property}-opacity"), num(o))
            }
            _ => node,
        }
    }
}

/// A brush as the player keeps it in its object table.
#[derive(Clone, Debug)]
pub(super) enum Brush {
    Solid(EmfPlusARGB),
    Hatch { style: HatchStyle, fore: EmfPlusARGB, back: EmfPlusARGB },
    Linear(Box<EmfPlusLinearGradientBrushData>),
    PathGradient(Box<EmfPlusPathGradientBrushData>),
    Texture { image: Option<StoredBitmap>, transform: Matrix },
}

impl Brush {
    pub fn from_object(brush: EmfPlusBrush) -> Result<Self, PlayError> {
        Ok(match brush.brush_data {
            EmfPlusBrushData::SolidColor(d) => Self::Solid(d.solid_color),
            EmfPlusBrushData::HatchFill(d) => Self::Hatch {
                style: d.hatch_style,
                fore: d.fore_color,
                back: d.back_color,
            },
            EmfPlusBrushData::LinearGradient(d) => Self::Linear(Box::new(d)),
            EmfPlusBrushData::PathGradient(d) => {
                Self::PathGradient(Box::new(d))
            }
            EmfPlusBrushData::TextureFill(d) => {
                let transform = d
                    .transform_matrix
                    .as_ref()
                    .map_or(Matrix::IDENTITY, Matrix::from);
                let image = match d.image_object {
                    Some(image) => {
                        if matches!(
                            image.image_data,
                            EmfPlusImageData::Metafile(_)
                        ) {
                            info!(
                                "EMF+ texture brush with a metafile image is not drawn"
                            );
                        }
                        DecodedBitmap::from_object(EmfPlusObjectData::Image(
                            image,
                        ))?
                        .map(StoredBitmap::from)
                    }
                    None => None,
                };

                Self::Texture { image, transform }
            }
        })
    }

    /// The paint this brush lays on an outline drawn through `device`
    /// (the world-to-device matrix), adding the definitions it needs.
    pub fn paint(
        &self,
        device: &Matrix,
        defs: &mut Vec<Node>,
    ) -> Option<Paint> {
        match self {
            Self::Solid(c) => Some(Paint::color(c)),
            Self::Hatch { style, fore, back } => {
                Some(Paint::url(&hatch_pattern(*style, fore, back, defs)))
            }
            Self::Linear(d) => {
                linear_gradient(d, device, defs).map(|id| Paint::url(&id))
            }
            Self::PathGradient(d) => {
                path_gradient(d, device, defs).map(|id| Paint::url(&id))
            }
            Self::Texture { image, transform } => {
                let Some(image) = image else {
                    info!("EMF+ texture brush has no drawable image");

                    return None;
                };
                let pattern = Node::new("pattern")
                    .set("patternUnits", "userSpaceOnUse")
                    .set("width", image.width)
                    .set("height", image.height)
                    .set("patternTransform", transform.then(device).to_svg())
                    .add(
                        Node::new("image")
                            .set("width", image.width)
                            .set("height", image.height)
                            .set("href", &image.href),
                    );

                Some(Paint::url(&push_definition(defs, pattern)))
            }
        }
    }
}

/// The SVG `spreadMethod` of a gradient's wrap mode.
fn spread_method(wrap: WrapMode) -> &'static str {
    match wrap {
        WrapMode::WrapModeTile => "repeat",
        WrapMode::WrapModeTileFlipX
        | WrapMode::WrapModeTileFlipY
        | WrapMode::WrapModeTileFlipXY => "reflect",
        WrapMode::WrapModeClamp => "pad",
    }
}

fn lerp_color(a: &EmfPlusARGB, b: &EmfPlusARGB, t: f64) -> EmfPlusARGB {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| {
        (f64::from(x) + (f64::from(y) - f64::from(x)) * t).round() as u8
    };

    EmfPlusARGB {
        blue: mix(a.blue, b.blue),
        green: mix(a.green, b.green),
        red: mix(a.red, b.red),
        alpha: mix(a.alpha, b.alpha),
    }
}

/// The `<stop>` elements of `(offset, colour)` pairs, offsets clamped to
/// [0, 1] and sorted; pairs with a non-finite offset are dropped.
fn stops(mut pairs: Vec<(f64, EmfPlusARGB)>) -> Vec<Node> {
    pairs.retain(|(offset, _)| offset.is_finite());
    for pair in &mut pairs {
        pair.0 = pair.0.clamp(0.0, 1.0);
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));

    pairs
        .into_iter()
        .map(|(offset, c)| {
            Node::new("stop")
                .set("offset", num(offset))
                .set("stop-color", rgb(&c))
                .set("stop-opacity", num(opacity(&c)))
        })
        .collect()
}

/// A linear gradient brush (MS-EMFPLUS 2.2.2.24): the colour runs from
/// the start colour on the left edge of the brush rectangle to the end
/// colour on its right edge, mapped through the brush transform. Preset
/// colours give the stops directly; horizontal blend factors give the
/// fraction of the end colour at each position. Vertical blend factors
/// describe a second, vertical blend that a single SVG gradient cannot
/// carry; they are left out and logged.
fn linear_gradient(
    d: &EmfPlusLinearGradientBrushData,
    device: &Matrix,
    defs: &mut Vec<Node>,
) -> Option<String> {
    let flags = d.brush_data_flags;
    let transform =
        d.transform_matrix.as_ref().map_or(Matrix::IDENTITY, Matrix::from);
    let rect = &d.rect;
    let y = f64::from(rect.y) + f64::from(rect.height) / 2.0;

    let pairs: Vec<(f64, EmfPlusARGB)> =
        match (&d.blend_pattern_preset_colors, &d.blend_pattern_factors_h) {
            (Some(preset), _)
                if flags.contains(BrushDataFlags::PRESET_COLORS) =>
            {
                preset
                    .blend_positions
                    .iter()
                    .zip(&preset.blend_colors)
                    .map(|(p, c)| (f64::from(*p), c.clone()))
                    .collect()
            }
            (_, Some(factors)) => factors
                .blend_positions
                .iter()
                .zip(&factors.blend_factors)
                .map(|(p, f)| {
                    (
                        f64::from(*p),
                        lerp_color(&d.start_color, &d.end_color, f64::from(*f)),
                    )
                })
                .collect(),
            _ => vec![(0.0, d.start_color.clone()), (1.0, d.end_color.clone())],
        };
    if d.blend_pattern_factors_v.is_some() {
        info!("EMF+ linear gradient vertical blend factors are not drawn");
    }

    let mut gradient = Node::new("linearGradient")
        .set("gradientUnits", "userSpaceOnUse")
        .set("x1", num(f64::from(rect.x)))
        .set("y1", num(y))
        .set("x2", num(f64::from(rect.x) + f64::from(rect.width)))
        .set("y2", num(y))
        .set("spreadMethod", spread_method(d.wrap_mode))
        .set("gradientTransform", transform.then(device).to_svg());
    for stop in stops(pairs) {
        gradient = gradient.add(stop);
    }

    Some(push_definition(defs, gradient))
}

/// A path gradient brush (MS-EMFPLUS 2.2.2.29), drawn as a radial
/// gradient from the centre colour at the centre point to the first
/// surrounding colour at the boundary point farthest from it. GDI+
/// shapes the colour along the boundary itself and blends a different
/// colour per boundary point; SVG has no such gradient, so the boundary
/// is approximated by that circle and one surrounding colour, the area
/// outside the boundary takes the surrounding colour rather than none,
/// and focus scales are not applied. Blend factors and preset colours
/// run from the boundary (position 0) to the centre (position 1).
fn path_gradient(
    d: &EmfPlusPathGradientBrushData,
    device: &Matrix,
    defs: &mut Vec<Node>,
) -> Option<String> {
    let transform =
        d.transform_matrix.as_ref().map_or(Matrix::IDENTITY, Matrix::from);
    let centre = Point::from(&d.center_point);
    let boundary: Vec<Point> = match &d.boundary_data {
        EmfPlusBoundaryData::Path(path) => {
            path.path_points.as_points_f().iter().map(Point::from).collect()
        }
        EmfPlusBoundaryData::Points(points) => {
            points.iter().map(Point::from).collect()
        }
    };
    let radius = boundary
        .iter()
        .map(|p| ((p.x - centre.x).powi(2) + (p.y - centre.y).powi(2)).sqrt())
        .filter(|r| r.is_finite())
        .fold(0.0_f64, f64::max);
    if radius <= 0.0 {
        info!("EMF+ path gradient has no extent");

        return None;
    }
    let surround = d
        .surrounding_colors
        .first()
        .cloned()
        .unwrap_or_else(|| d.center_color.clone());
    if d.surrounding_colors.iter().any(|c| *c != surround) {
        info!("EMF+ path gradient draws its first surrounding colour only");
    }
    if d.focus_scale_data.is_some() {
        info!("EMF+ path gradient focus scales are not drawn");
    }

    // Radial offset 0 is the centre, so a blend position p sits at 1 - p.
    let pairs: Vec<(f64, EmfPlusARGB)> =
        match (&d.blend_pattern_preset_colors, &d.blend_pattern_factors) {
            (Some(preset), _) => preset
                .blend_positions
                .iter()
                .zip(&preset.blend_colors)
                .map(|(p, c)| (1.0 - f64::from(*p), c.clone()))
                .collect(),
            (_, Some(factors)) => factors
                .blend_positions
                .iter()
                .zip(&factors.blend_factors)
                .map(|(p, f)| {
                    (
                        1.0 - f64::from(*p),
                        lerp_color(&surround, &d.center_color, f64::from(*f)),
                    )
                })
                .collect(),
            _ => vec![(0.0, d.center_color.clone()), (1.0, surround)],
        };

    let mut gradient = Node::new("radialGradient")
        .set("gradientUnits", "userSpaceOnUse")
        .set("cx", num(centre.x))
        .set("cy", num(centre.y))
        .set("r", num(radius))
        .set("spreadMethod", "pad")
        .set("gradientTransform", transform.then(device).to_svg());
    for stop in stops(pairs) {
        gradient = gradient.add(stop);
    }

    Some(push_definition(defs, gradient))
}

/// The ordered-dither threshold matrix that spreads a coverage evenly
/// over an 8 x 8 cell.
const BAYER: [[u8; 8]; 8] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

/// An 8 x 8 cell with `percent` of its pixels set, spread by ordered
/// dither.
fn percent(percent: u32) -> [u8; 8] {
    let on = (percent * 64 + 50) / 100;
    let mut rows = [0_u8; 8];
    for (y, row) in rows.iter_mut().enumerate() {
        for x in 0..8 {
            if u32::from(BAYER[y][x]) < on {
                *row |= 0x80 >> x;
            }
        }
    }

    rows
}

/// A cell of diagonal lines `width` pixels wide repeating every
/// `period` pixels, running from upper left to lower right (`down`) or
/// from lower left to upper right.
fn diagonal(down: bool, width: usize, period: usize) -> [u8; 8] {
    let mut rows = [0_u8; 8];
    for (y, row) in rows.iter_mut().enumerate() {
        for x in 0..8 {
            let along =
                if down { (x + 8 - y) % period } else { (x + y) % period };
            if along < width {
                *row |= 0x80 >> x;
            }
        }
    }

    rows
}

/// The 8 x 8 foreground cell of a hatch style, one byte per row with the
/// leftmost pixel in the high bit. Each cell is drawn from the style's
/// description in MS-EMFPLUS 2.1.1.13 at GDI+'s 8-pixel hatch period;
/// the percentage styles spread their coverage by ordered dither, so a
/// cell can differ from GDI+'s own bitmap in which pixels are set while
/// covering the same fraction.
fn hatch_rows(style: HatchStyle) -> [u8; 8] {
    use HatchStyle::*;

    match style {
        HatchStyleHorizontal => [0xFF, 0, 0, 0, 0, 0, 0, 0],
        HatchStyleVertical => [0x80; 8],
        HatchStyleForwardDiagonal => diagonal(true, 1, 8),
        HatchStyleBackwardDiagonal => diagonal(false, 1, 8),
        HatchStyleLargeGrid => [0xFF, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80],
        HatchStyleDiagonalCross => {
            let (a, b) = (diagonal(true, 1, 8), diagonal(false, 1, 8));
            core::array::from_fn(|i| a[i] | b[i])
        }
        HatchStyle05Percent => percent(5),
        HatchStyle10Percent => percent(10),
        HatchStyle20Percent => percent(20),
        HatchStyle25Percent => percent(25),
        HatchStyle30Percent => percent(30),
        HatchStyle40Percent => percent(40),
        HatchStyle50Percent => percent(50),
        HatchStyle60Percent => percent(60),
        HatchStyle70Percent => percent(70),
        HatchStyle75Percent => percent(75),
        HatchStyle80Percent => percent(80),
        HatchStyle90Percent => percent(90),
        HatchStyleLightDownwardDiagonal => diagonal(true, 1, 4),
        HatchStyleLightUpwardDiagonal => diagonal(false, 1, 4),
        HatchStyleDarkDownwardDiagonal => diagonal(true, 2, 4),
        HatchStyleDarkUpwardDiagonal => diagonal(false, 2, 4),
        HatchStyleWideDownwardDiagonal => diagonal(true, 3, 8),
        HatchStyleWideUpwardDiagonal => diagonal(false, 3, 8),
        HatchStyleLightVertical => [0x88; 8],
        HatchStyleLightHorizontal => [0xFF, 0, 0, 0, 0xFF, 0, 0, 0],
        HatchStyleNarrowVertical => [0xAA; 8],
        HatchStyleNarrowHorizontal => [0xFF, 0, 0xFF, 0, 0xFF, 0, 0xFF, 0],
        HatchStyleDarkVertical => [0xCC; 8],
        HatchStyleDarkHorizontal => [0xFF, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0],
        HatchStyleDashedDownwardDiagonal => {
            let d = diagonal(true, 1, 4);
            [d[0], d[1], d[2], d[3], 0, 0, 0, 0]
        }
        HatchStyleDashedUpwardDiagonal => {
            let d = diagonal(false, 1, 4);
            [d[0], d[1], d[2], d[3], 0, 0, 0, 0]
        }
        HatchStyleDashedHorizontal => [0xF0, 0, 0, 0, 0x0F, 0, 0, 0],
        HatchStyleDashedVertical => {
            [0x80, 0x80, 0x80, 0x80, 0x08, 0x08, 0x08, 0x08]
        }
        HatchStyleSmallConfetti => {
            [0x80, 0x10, 0x02, 0x40, 0x04, 0x20, 0x01, 0x08]
        }
        HatchStyleLargeConfetti => {
            [0xB1, 0x30, 0x03, 0x1B, 0xD8, 0xC0, 0x0C, 0x8D]
        }
        HatchStyleZigZag => [0x81, 0x42, 0x24, 0x18, 0x81, 0x42, 0x24, 0x18],
        HatchStyleWave => [0x00, 0x18, 0xA4, 0x03, 0x00, 0x18, 0xA4, 0x03],
        HatchStyleDiagonalBrick => {
            [0x01, 0x02, 0x04, 0x08, 0x18, 0x24, 0x42, 0x81]
        }
        HatchStyleHorizontalBrick => {
            [0xFF, 0x80, 0x80, 0x80, 0xFF, 0x08, 0x08, 0x08]
        }
        HatchStyleWeave => [0x88, 0x54, 0x22, 0x45, 0x88, 0x14, 0x22, 0x51],
        HatchStylePlaid => [0xAA, 0x55, 0xAA, 0x55, 0xF0, 0xF0, 0xF0, 0xF0],
        HatchStyleDivot => [0x00, 0x10, 0x08, 0x10, 0x00, 0x01, 0x80, 0x01],
        HatchStyleDottedGrid => {
            [0xAA, 0x00, 0x80, 0x00, 0x80, 0x00, 0x80, 0x00]
        }
        HatchStyleDottedDiamond => {
            [0x80, 0x00, 0x22, 0x00, 0x08, 0x00, 0x22, 0x00]
        }
        HatchStyleShingle => [0x03, 0x0C, 0x10, 0x20, 0x20, 0x10, 0x0C, 0x03],
        HatchStyleTrellis => [0xFF, 0x66, 0xFF, 0x99, 0xFF, 0x66, 0xFF, 0x99],
        HatchStyleSphere => [0x3C, 0x42, 0x81, 0x99, 0x99, 0x81, 0x42, 0x3C],
        HatchStyleSmallGrid => [0xFF, 0x88, 0x88, 0x88, 0xFF, 0x88, 0x88, 0x88],
        HatchStyleSmallCheckerBoard => {
            [0x99, 0x66, 0x66, 0x99, 0x99, 0x66, 0x66, 0x99]
        }
        HatchStyleLargeCheckerBoard => {
            [0xF0, 0xF0, 0xF0, 0xF0, 0x0F, 0x0F, 0x0F, 0x0F]
        }
        HatchStyleOutlinedDiamond => {
            [0x82, 0x44, 0x28, 0x10, 0x28, 0x44, 0x82, 0x01]
        }
        HatchStyleSolidDiamond => {
            [0x10, 0x38, 0x7C, 0xFE, 0x7C, 0x38, 0x10, 0x00]
        }
    }
}

/// A hatch brush (MS-EMFPLUS 2.2.2.20) as an 8 x 8 device-pixel pattern:
/// the background colour under the style's foreground cell. The pattern
/// is not transformed, since GDI+ aligns hatches to device pixels.
fn hatch_pattern(
    style: HatchStyle,
    fore: &EmfPlusARGB,
    back: &EmfPlusARGB,
    defs: &mut Vec<Node>,
) -> String {
    let mut data = String::new();
    for (y, row) in hatch_rows(style).iter().enumerate() {
        for x in 0..8 {
            if row & (0x80 >> x) != 0 {
                data.push_str(&format!("M{x} {y}h1v1h-1Z"));
            }
        }
    }

    let background = Paint::color(back)
        .apply(Node::new("rect").set("width", 8).set("height", 8), "fill");
    let mut pattern = Node::new("pattern")
        .set("patternUnits", "userSpaceOnUse")
        .set("width", 8)
        .set("height", 8)
        .add(background);
    if !data.is_empty() {
        pattern = pattern.add(
            Paint::color(fore).apply(Node::new("path").set("d", data), "fill"),
        );
    }

    push_definition(defs, pattern)
}

/// A pen as the player keeps it in its object table.
#[derive(Clone, Debug)]
pub(super) struct Pen {
    data: Box<EmfPlusPenData>,
    brush: Brush,
}

impl Pen {
    pub fn from_object(pen: EmfPlusPen) -> Result<Self, PlayError> {
        let brush = Brush::from_object(pen.brush_object)?;
        let data = pen.pen_data;
        if data.pen_data_flags.contains(PenDataFlags::COMPOUND_LINE) {
            info!("EMF+ compound pens are drawn as a single line");
        }
        if data.custom_start_cap.is_some() || data.custom_end_cap.is_some() {
            info!("EMF+ custom line caps are drawn as the base line cap");
        }

        Ok(Self { data: Box::new(data), brush })
    }

    /// The unit of the pen's width.
    pub fn unit(&self) -> UnitType {
        self.data.pen_unit
    }

    /// Whether the pen strokes inside a closed figure's edge rather than
    /// centred on it (MS-EMFPLUS 2.1.1.25). GDI+ honours only the
    /// centre and inset alignments; the others stroke centred.
    pub fn is_inset(&self) -> bool {
        self.data.pen_alignment == Some(PenAlignment::PenAlignmentInset)
    }

    /// The stroke width in device pixels: a width in world units goes
    /// through the world-to-device matrix, a width in any other unit is
    /// converted to device pixels by `unit_scale`, and the pen's own
    /// transform scales it in both cases. A width of zero is GDI+'s
    /// one-pixel pen.
    pub fn device_width(&self, device: &Matrix, unit_scale: f64) -> f64 {
        let d = &self.data;
        let mut width = f64::from(d.pen_width);
        if d.pen_unit == UnitType::UnitTypeWorld {
            width *= device.length_scale();
        } else {
            width *= unit_scale;
        }
        if let Some(m) = &d.transform_matrix {
            width *= Matrix::from(m).length_scale();
        }
        if !width.is_finite() || width <= 0.0 { 1.0 } else { width }
    }

    /// Sets the stroke attributes of this pen on `node`, or returns
    /// `None` when its brush cannot be drawn.
    pub fn stroke(
        &self,
        node: Node,
        device: &Matrix,
        unit_scale: f64,
        defs: &mut Vec<Node>,
    ) -> Option<Node> {
        let d = &self.data;
        let width = self.device_width(device, unit_scale);
        let paint = self.brush.paint(device, defs)?;
        let mut node = paint
            .apply(node, "stroke")
            .set("fill", "none")
            .set("stroke-width", num(width));

        // SVG has one cap for both ends; the start cap stands for both
        // when they differ.
        let cap =
            d.start_cap.or(d.end_cap).unwrap_or(LineCapType::LineCapTypeFlat);
        let dashed =
            d.line_style.is_some_and(|s| s != LineStyle::LineStyleSolid)
                || d.dashed_line_data.is_some();
        let linecap = if dashed {
            // Dashes take the dash cap, which is round or flat in SVG
            // (a triangle dash cap is drawn round).
            match d.dashed_line_cap_type {
                Some(
                    DashedLineCapType::DashedLineCapTypeRound
                    | DashedLineCapType::DashedLineCapTypeTriangle,
                ) => "round",
                _ => "butt",
            }
        } else {
            line_cap(cap)
        };
        node = node.set("stroke-linecap", linecap);

        let join = match d.join.unwrap_or(LineJoinType::LineJoinTypeMiter) {
            LineJoinType::LineJoinTypeMiter => "miter",
            LineJoinType::LineJoinTypeBevel => "bevel",
            LineJoinType::LineJoinTypeRound => "round",
            LineJoinType::LineJoinTypeMiterClipped => "miter-clip",
        };
        node = node.set("stroke-linejoin", join);
        if let Some(limit) =
            d.miter_limit.filter(|l| l.is_finite() && *l >= 1.0)
        {
            node = node.set("stroke-miterlimit", num(f64::from(limit)));
        }

        if let Some(pattern) = dash_pattern(d) {
            let dashes: Vec<String> =
                pattern.iter().map(|v| num(v * width)).collect();
            node = node.set("stroke-dasharray", dashes.join(" "));
            if let Some(offset) = d.dash_offset.filter(|o| o.is_finite()) {
                node = node
                    .set("stroke-dashoffset", num(f64::from(offset) * width));
            }
        }

        Some(node)
    }
}

/// The SVG line cap nearest a GDI+ line cap. Triangle caps and the
/// anchor caps (larger shapes GDI+ draws at the line's end) have no SVG
/// cap: a triangle and the round anchor draw round, the square and
/// diamond anchors square, the arrow and no anchors flat.
fn line_cap(cap: LineCapType) -> &'static str {
    match cap {
        LineCapType::LineCapTypeSquare
        | LineCapType::LineCapTypeSquareAnchor
        | LineCapType::LineCapTypeDiamondAnchor => "square",
        LineCapType::LineCapTypeRound
        | LineCapType::LineCapTypeTriangle
        | LineCapType::LineCapTypeRoundAnchor => "round",
        _ => "butt",
    }
}

/// The dash pattern of a pen in multiples of its width (MS-EMFPLUS
/// 2.1.1.18): the custom dash data when given, else the line style's
/// fixed pattern. Non-finite or negative lengths void the pattern.
fn dash_pattern(d: &EmfPlusPenData) -> Option<Vec<f64>> {
    let pattern: Vec<f64> = match (&d.dashed_line_data, d.line_style) {
        (Some(data), _) => data.iter().map(|v| f64::from(*v)).collect(),
        (None, Some(LineStyle::LineStyleDash)) => vec![3.0, 1.0],
        (None, Some(LineStyle::LineStyleDot)) => vec![1.0, 1.0],
        (None, Some(LineStyle::LineStyleDashDot)) => vec![3.0, 1.0, 1.0, 1.0],
        (None, Some(LineStyle::LineStyleDashDotDot)) => {
            vec![3.0, 1.0, 1.0, 1.0, 1.0, 1.0]
        }
        _ => return None,
    };
    if pattern.is_empty()
        || pattern.iter().any(|v| !v.is_finite() || *v < 0.0)
        || pattern.iter().all(|v| *v == 0.0)
    {
        return None;
    }

    Some(pattern)
}
