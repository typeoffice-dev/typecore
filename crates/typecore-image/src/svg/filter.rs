//! A `usvg` filter as a display list filter, primitive for primitive, each
//! with its subregion and its colour space. A drop shadow, which SVG states
//! as one primitive, becomes the blur, offset, flood, composite and merge it
//! is defined as, each taking the drop shadow's subregion and space. A
//! composite and a merge work in sRGB, as PowerPoint draws them, and the filter is
//! marked as an SVG picture's ([`FilterKind::SvgPicture`]).

use std::collections::HashMap;

use typecore_draw::{
    BlendMode, Channel, ColorMatrix, CompositeOp, ConvolveEdge, Filter, FilterKind, FilterSpace,
    Input, Light, MAX_OCTAVES, MorphologyOp, NoiseKind, Primitive, Rect, Transfer,
};
use usvg::filter::{self as f, Kind};

use super::node::{Reader, color, rect};
use crate::ImageError;

impl Reader<'_> {
    /// `filter` as a display list filter; `None` for one with no primitive.
    pub(super) fn filter(&mut self, filter: &f::Filter) -> Result<Option<Filter>, ImageError> {
        let mut out: Vec<Primitive> = Vec::new();
        let mut subregions: Vec<Option<Rect>> = Vec::new();
        let mut spaces: Vec<Option<FilterSpace>> = Vec::new();
        // The index of the result each primitive's name stands for, the last one's of a name
        // given twice.
        let mut names: HashMap<&str, usize> = HashMap::new();
        // A deviation past the filter region's larger side blurs it no further: the
        // document is untrusted, and a deviation stays within what can show.
        let region = filter.rect();
        let reach = f64::from(region.width().max(region.height()));
        let deviation = |d: f32| f64::from(d).min(reach);
        for primitive in filter.primitives() {
            let this = match primitive.color_interpolation() {
                f::ColorInterpolation::SRGB => FilterSpace::Srgb,
                f::ColorInterpolation::LinearRGB => FilterSpace::LinearRgb,
            };
            let last = out.len().checked_sub(1);
            let input = |i: &f::Input| -> Input {
                match i {
                    f::Input::SourceGraphic => Input::SourceGraphic,
                    f::Input::SourceAlpha => Input::SourceAlpha,
                    // A name no primitive gave reads the result before,
                    // as SVG reads an unknown `in`.
                    f::Input::Reference(name) => names
                        .get(name.as_str())
                        .map(|&i| Input::Result(i))
                        .or(last.map(Input::Result))
                        .unwrap_or(Input::SourceGraphic),
                }
            };
            let added = match primitive.kind() {
                Kind::GaussianBlur(fe) => vec![Primitive::GaussianBlur {
                    input: input(fe.input()),
                    std_dev_x: deviation(fe.std_dev_x().get()),
                    std_dev_y: deviation(fe.std_dev_y().get()),
                }],
                Kind::Offset(fe) => vec![Primitive::Offset {
                    input: input(fe.input()),
                    dx: f64::from(fe.dx()),
                    dy: f64::from(fe.dy()),
                }],
                Kind::Flood(fe) => vec![Primitive::Flood {
                    color: color(fe.color(), fe.opacity().get()),
                }],
                Kind::Composite(fe) => vec![Primitive::Composite {
                    input: input(fe.input1()),
                    input2: input(fe.input2()),
                    op: match fe.operator() {
                        f::CompositeOperator::Over => CompositeOp::Over,
                        f::CompositeOperator::In => CompositeOp::In,
                        f::CompositeOperator::Out => CompositeOp::Out,
                        f::CompositeOperator::Atop => CompositeOp::Atop,
                        f::CompositeOperator::Xor => CompositeOp::Xor,
                        f::CompositeOperator::Arithmetic { k1, k2, k3, k4 } => {
                            CompositeOp::Arithmetic {
                                k1: f64::from(k1),
                                k2: f64::from(k2),
                                k3: f64::from(k3),
                                k4: f64::from(k4),
                            }
                        }
                    },
                }],
                Kind::Blend(fe) => vec![Primitive::Blend {
                    input: input(fe.input1()),
                    input2: input(fe.input2()),
                    mode: blend(fe.mode()),
                }],
                Kind::Merge(fe) => vec![Primitive::Merge {
                    inputs: fe.inputs().iter().map(input).collect(),
                }],
                Kind::ColorMatrix(fe) => vec![Primitive::ColorMatrix {
                    input: input(fe.input()),
                    matrix: match fe.kind() {
                        f::ColorMatrixKind::Matrix(values) => {
                            let mut m = [0.0; 20];
                            for (to, from) in m.iter_mut().zip(values) {
                                *to = f64::from(*from);
                            }
                            ColorMatrix::Matrix(Box::new(m))
                        }
                        f::ColorMatrixKind::Saturate(v) => {
                            ColorMatrix::Saturate(f64::from(v.get()))
                        }
                        f::ColorMatrixKind::HueRotate(v) => ColorMatrix::HueRotate(f64::from(*v)),
                        f::ColorMatrixKind::LuminanceToAlpha => ColorMatrix::LuminanceToAlpha,
                    },
                }],
                Kind::ComponentTransfer(fe) => vec![Primitive::ComponentTransfer {
                    input: input(fe.input()),
                    r: transfer(fe.func_r()),
                    g: transfer(fe.func_g()),
                    b: transfer(fe.func_b()),
                    a: transfer(fe.func_a()),
                }],
                Kind::Morphology(fe) => vec![Primitive::Morphology {
                    input: input(fe.input()),
                    op: match fe.operator() {
                        f::MorphologyOperator::Erode => MorphologyOp::Erode,
                        f::MorphologyOperator::Dilate => MorphologyOp::Dilate,
                    },
                    radius_x: f64::from(fe.radius_x().get()),
                    radius_y: f64::from(fe.radius_y().get()),
                }],
                Kind::Image(fe) => {
                    let group = self.group(fe.root())?;
                    vec![Primitive::Image {
                        items: vec![typecore_draw::Item::Group(group)],
                    }]
                }
                Kind::DropShadow(fe) => {
                    // SVG's definition: blur the alpha, move it, flood the
                    // colour into it, and merge the input over it.
                    let at = out.len();
                    let source = input(fe.input());
                    let alpha = match source {
                        Input::SourceGraphic => Input::SourceAlpha,
                        other => other,
                    };
                    vec![
                        Primitive::GaussianBlur {
                            input: alpha,
                            std_dev_x: deviation(fe.std_dev_x().get()),
                            std_dev_y: deviation(fe.std_dev_y().get()),
                        },
                        Primitive::Offset {
                            input: Input::Result(at),
                            dx: f64::from(fe.dx()),
                            dy: f64::from(fe.dy()),
                        },
                        Primitive::Flood {
                            color: color(fe.color(), fe.opacity().get()),
                        },
                        Primitive::Composite {
                            input: Input::Result(at + 2),
                            input2: Input::Result(at + 1),
                            op: CompositeOp::In,
                        },
                        Primitive::Merge {
                            inputs: vec![Input::Result(at + 3), source],
                        },
                    ]
                }
                Kind::ConvolveMatrix(fe) => {
                    let m = fe.matrix();
                    vec![Primitive::ConvolveMatrix {
                        input: input(fe.input()),
                        order_x: m.columns(),
                        order_y: m.rows(),
                        kernel: m.data().iter().map(|&k| f64::from(k)).collect(),
                        divisor: f64::from(fe.divisor().get()),
                        bias: f64::from(fe.bias()),
                        target_x: m.target_x(),
                        target_y: m.target_y(),
                        edge: match fe.edge_mode() {
                            f::EdgeMode::None => ConvolveEdge::None,
                            f::EdgeMode::Duplicate => ConvolveEdge::Duplicate,
                            f::EdgeMode::Wrap => ConvolveEdge::Wrap,
                        },
                        preserve_alpha: fe.preserve_alpha(),
                    }]
                }
                Kind::DiffuseLighting(fe) => vec![Primitive::DiffuseLighting {
                    input: input(fe.input()),
                    surface_scale: f64::from(fe.surface_scale()),
                    diffuse_constant: f64::from(fe.diffuse_constant()),
                    color: color(fe.lighting_color(), 1.0),
                    light: light(fe.light_source()),
                }],
                Kind::SpecularLighting(fe) => vec![Primitive::SpecularLighting {
                    input: input(fe.input()),
                    surface_scale: f64::from(fe.surface_scale()),
                    specular_constant: f64::from(fe.specular_constant()),
                    specular_exponent: f64::from(fe.specular_exponent()),
                    color: color(fe.lighting_color(), 1.0),
                    light: light(fe.light_source()),
                }],
                Kind::DisplacementMap(fe) => vec![Primitive::DisplacementMap {
                    input: input(fe.input1()),
                    input2: input(fe.input2()),
                    scale: f64::from(fe.scale()),
                    x_channel: channel(fe.x_channel_selector()),
                    y_channel: channel(fe.y_channel_selector()),
                }],
                Kind::Tile(fe) => vec![Primitive::Tile {
                    input: input(fe.input()),
                }],
                Kind::Turbulence(fe) => vec![Primitive::Turbulence {
                    kind: match fe.kind() {
                        f::TurbulenceKind::FractalNoise => NoiseKind::FractalNoise,
                        f::TurbulenceKind::Turbulence => NoiseKind::Turbulence,
                    },
                    base_frequency_x: f64::from(fe.base_frequency_x().get()),
                    base_frequency_y: f64::from(fe.base_frequency_y().get()),
                    // Those past the bound change no level of the picture.
                    octaves: fe.num_octaves().min(MAX_OCTAVES),
                    seed: fe.seed(),
                    stitch_tiles: fe.stitch_tiles(),
                }],
            };
            let subregion = Some(rect(primitive.rect()));
            subregions.extend(std::iter::repeat_n(subregion, added.len()));
            // PowerPoint 16.114 composites and merges in sRGB whatever the primitive's
            // `color-interpolation-filters`: a specular highlight merged over its picture in
            // linearRGB drew within 2.7 levels of the sRGB blend and 11.6 of the linear one
            // (`testing/powerpoint-probes/frames-and-pictures`, deck `svg`).
            spaces.extend(added.iter().map(|p| {
                Some(match p {
                    Primitive::Composite { .. } | Primitive::Merge { .. } => FilterSpace::Srgb,
                    _ => this,
                })
            }));
            out.extend(added);
            names.insert(primitive.result(), out.len() - 1);
        }
        if out.is_empty() {
            return Ok(None);
        }
        // The filter's own space is its first primitive's; each primitive states its own.
        let space = spaces.first().copied().flatten().unwrap_or_default();
        let filter = Filter::new(rect(filter.rect()), out)?
            .with_space(space)
            .with_kind(FilterKind::SvgPicture)
            .with_subregions(subregions)?
            .with_primitive_spaces(spaces)?;
        Ok(Some(filter))
    }
}

fn blend(mode: usvg::BlendMode) -> BlendMode {
    match mode {
        usvg::BlendMode::Normal => BlendMode::Normal,
        usvg::BlendMode::Multiply => BlendMode::Multiply,
        usvg::BlendMode::Screen => BlendMode::Screen,
        usvg::BlendMode::Darken => BlendMode::Darken,
        usvg::BlendMode::Lighten => BlendMode::Lighten,
        usvg::BlendMode::Overlay => BlendMode::Overlay,
        usvg::BlendMode::ColorDodge => BlendMode::ColorDodge,
        usvg::BlendMode::ColorBurn => BlendMode::ColorBurn,
        usvg::BlendMode::HardLight => BlendMode::HardLight,
        usvg::BlendMode::SoftLight => BlendMode::SoftLight,
        usvg::BlendMode::Difference => BlendMode::Difference,
        usvg::BlendMode::Exclusion => BlendMode::Exclusion,
        usvg::BlendMode::Hue => BlendMode::Hue,
        usvg::BlendMode::Saturation => BlendMode::Saturation,
        usvg::BlendMode::Color => BlendMode::Color,
        usvg::BlendMode::Luminosity => BlendMode::Luminosity,
    }
}

fn channel(c: f::ColorChannel) -> Channel {
    match c {
        f::ColorChannel::R => Channel::R,
        f::ColorChannel::G => Channel::G,
        f::ColorChannel::B => Channel::B,
        f::ColorChannel::A => Channel::A,
    }
}

fn light(source: f::LightSource) -> Light {
    match source {
        f::LightSource::DistantLight(l) => Light::Distant {
            azimuth: f64::from(l.azimuth),
            elevation: f64::from(l.elevation),
        },
        f::LightSource::PointLight(l) => Light::Point {
            x: f64::from(l.x),
            y: f64::from(l.y),
            z: f64::from(l.z),
        },
        f::LightSource::SpotLight(l) => Light::Spot {
            x: f64::from(l.x),
            y: f64::from(l.y),
            z: f64::from(l.z),
            points_at_x: f64::from(l.points_at_x),
            points_at_y: f64::from(l.points_at_y),
            points_at_z: f64::from(l.points_at_z),
            specular_exponent: f64::from(l.specular_exponent.get()),
            limiting_cone_angle: l.limiting_cone_angle.map(f64::from),
        },
    }
}

fn transfer(f: &f::TransferFunction) -> Transfer {
    let values = |v: &[f32]| v.iter().map(|&x| f64::from(x)).collect();
    match f {
        f::TransferFunction::Identity => Transfer::Identity,
        f::TransferFunction::Table(v) if v.is_empty() => Transfer::Identity,
        f::TransferFunction::Discrete(v) if v.is_empty() => Transfer::Identity,
        f::TransferFunction::Table(v) => Transfer::Table(values(v)),
        f::TransferFunction::Discrete(v) => Transfer::Discrete(values(v)),
        f::TransferFunction::Linear { slope, intercept } => Transfer::Linear {
            slope: f64::from(*slope),
            intercept: f64::from(*intercept),
        },
        f::TransferFunction::Gamma {
            amplitude,
            exponent,
            offset,
        } => Transfer::Gamma {
            amplitude: f64::from(*amplitude),
            exponent: f64::from(*exponent),
            offset: f64::from(*offset),
        },
    }
}
