//! A `usvg` filter as a display list filter, primitive for primitive.
//!
//! The display list carries one region and one colour space per filter
//! and no subregion per primitive: the filter's region is kept and each
//! primitive's subregion is the region. A drop shadow, which SVG states as
//! one primitive, becomes the blur, offset, flood, composite and merge it
//! is defined as.

use slideglance_draw::{
    BlendMode, ColorMatrix, CompositeOp, Filter, FilterSpace, Input, MorphologyOp, Primitive,
    Transfer,
};
use usvg::filter::{self as f, Kind};

use super::SvgLoss;
use super::node::{Reader, color, rect};
use crate::ImageError;

impl Reader<'_> {
    /// `filter` as a display list filter; `None`, with the loss named,
    /// when one of its primitives has no display list form.
    pub(super) fn filter(&mut self, filter: &f::Filter) -> Result<Option<Filter>, ImageError> {
        let mut out: Vec<Primitive> = Vec::new();
        // The index of the result each primitive's name stands for.
        let mut names: Vec<(&str, usize)> = Vec::new();
        let mut space = None;
        for primitive in filter.primitives() {
            let this = match primitive.color_interpolation() {
                f::ColorInterpolation::SRGB => FilterSpace::Srgb,
                f::ColorInterpolation::LinearRGB => FilterSpace::LinearRgb,
            };
            if space.is_some_and(|s| s != this) {
                self.lose(SvgLoss::Filter("in two colour spaces"));
                return Ok(None);
            }
            space = Some(this);
            let last = out.len().checked_sub(1);
            let input = |i: &f::Input| -> Input {
                match i {
                    f::Input::SourceGraphic => Input::SourceGraphic,
                    f::Input::SourceAlpha => Input::SourceAlpha,
                    // A name no primitive gave reads the result before,
                    // as SVG reads an unknown `in`.
                    f::Input::Reference(name) => names
                        .iter()
                        .rev()
                        .find(|(n, _)| *n == name.as_str())
                        .map(|&(_, i)| Input::Result(i))
                        .or(last.map(Input::Result))
                        .unwrap_or(Input::SourceGraphic),
                }
            };
            let added = match primitive.kind() {
                Kind::GaussianBlur(fe) => vec![Primitive::GaussianBlur {
                    input: input(fe.input()),
                    std_dev_x: f64::from(fe.std_dev_x().get()),
                    std_dev_y: f64::from(fe.std_dev_y().get()),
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
                Kind::Blend(fe) => {
                    let Some(mode) = blend(fe.mode()) else {
                        self.lose(SvgLoss::Filter("feBlend in that mode"));
                        return Ok(None);
                    };
                    vec![Primitive::Blend {
                        input: input(fe.input1()),
                        input2: input(fe.input2()),
                        mode,
                    }]
                }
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
                        items: vec![slideglance_draw::Item::Group(group)],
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
                            std_dev_x: f64::from(fe.std_dev_x().get()),
                            std_dev_y: f64::from(fe.std_dev_y().get()),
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
                Kind::ConvolveMatrix(_) => return self.unsupported("feConvolveMatrix"),
                Kind::DiffuseLighting(_) => return self.unsupported("feDiffuseLighting"),
                Kind::SpecularLighting(_) => return self.unsupported("feSpecularLighting"),
                Kind::DisplacementMap(_) => return self.unsupported("feDisplacementMap"),
                Kind::Tile(_) => return self.unsupported("feTile"),
                Kind::Turbulence(_) => return self.unsupported("feTurbulence"),
            };
            out.extend(added);
            names.push((primitive.result(), out.len() - 1));
        }
        if out.is_empty() {
            return Ok(None);
        }
        let filter = Filter::new(rect(filter.rect()), out)?;
        Ok(Some(filter.with_space(space.unwrap_or_default())))
    }

    fn unsupported(&mut self, what: &'static str) -> Result<Option<Filter>, ImageError> {
        self.lose(SvgLoss::Filter(what));
        Ok(None)
    }
}

fn blend(mode: usvg::BlendMode) -> Option<BlendMode> {
    Some(match mode {
        usvg::BlendMode::Normal => BlendMode::Normal,
        usvg::BlendMode::Multiply => BlendMode::Multiply,
        usvg::BlendMode::Screen => BlendMode::Screen,
        usvg::BlendMode::Darken => BlendMode::Darken,
        usvg::BlendMode::Lighten => BlendMode::Lighten,
        _ => return None,
    })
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
