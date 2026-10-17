//! Filters: a display list filter written as an SVG `<filter>`, primitive
//! for primitive.
//!
//! The region and every primitive's numbers are in user space
//! (`filterUnits` and `primitiveUnits` `userSpaceOnUse`), and the colour
//! space is written on every filter, since the display list states it per
//! filter and SVG's default is linear light; a primitive computing in
//! another space, or bounded by a subregion of its own, states it on its
//! element. Primitive `i`'s result is named `r{i}`; the last primitive's
//! result is what the group draws, as in SVG.

use std::fmt::Write as _;

use slideglance_draw::{
    BlendMode, Channel, ColorMatrix, CompositeOp, ConvolveEdge, Filter, FilterSpace, Input, Light,
    MorphologyOp, NoiseKind, Primitive, Transfer,
};

use crate::error::SvgError;
use crate::fmt::Num;
use crate::writer::Writer;

impl Writer<'_> {
    /// Writes `filter` into the definitions and returns its id.
    pub(crate) fn filter(&mut self, filter: &Filter) -> Result<String, SvgError> {
        let id = self.mint("f");
        let region = filter.region();
        let space = space_name(filter.space());
        let mut def = String::new();
        let _ = write!(
            def,
            "<filter id=\"{id}\" filterUnits=\"userSpaceOnUse\" primitiveUnits=\"userSpaceOnUse\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" color-interpolation-filters=\"{space}\">",
            Num(region.x),
            Num(region.y),
            Num(region.width),
            Num(region.height)
        );
        for (index, primitive) in filter.primitives().iter().enumerate() {
            let mut attrs = String::new();
            if let Some(r) = filter.subregion(index) {
                let _ = write!(
                    attrs,
                    " x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"",
                    Num(r.x),
                    Num(r.y),
                    Num(r.width),
                    Num(r.height)
                );
            }
            if filter.space_of(index) != filter.space() {
                let _ = write!(
                    attrs,
                    " color-interpolation-filters=\"{}\"",
                    space_name(filter.space_of(index))
                );
            }
            self.primitive(&mut def, index, primitive, &attrs)?;
        }
        def.push_str("</filter>");
        self.defs.push_str(&def);
        Ok(id)
    }

    /// Writes `primitive`, its element carrying `attrs` (its subregion and colour space).
    fn primitive(
        &mut self,
        out: &mut String,
        index: usize,
        primitive: &Primitive,
        attrs: &str,
    ) -> Result<(), SvgError> {
        match primitive {
            Primitive::GaussianBlur {
                input,
                std_dev_x,
                std_dev_y,
            } => {
                let _ = write!(
                    out,
                    "<feGaussianBlur in=\"{}\" stdDeviation=\"{} {}\"",
                    input_name(*input),
                    Num(*std_dev_x),
                    Num(*std_dev_y)
                );
            }
            Primitive::Offset { input, dx, dy } => {
                let _ = write!(
                    out,
                    "<feOffset in=\"{}\" dx=\"{}\" dy=\"{}\"",
                    input_name(*input),
                    Num(*dx),
                    Num(*dy)
                );
            }
            Primitive::Flood { color } => {
                let _ = write!(
                    out,
                    "<feFlood flood-color=\"{}\" flood-opacity=\"{}\"",
                    color.rgb.to_hex_upper(),
                    Num(color.alpha)
                );
            }
            Primitive::Composite { input, input2, op } => {
                let _ = write!(
                    out,
                    "<feComposite in=\"{}\" in2=\"{}\"",
                    input_name(*input),
                    input_name(*input2)
                );
                let name = match op {
                    CompositeOp::Over => "over",
                    CompositeOp::In => "in",
                    CompositeOp::Out => "out",
                    CompositeOp::Atop => "atop",
                    CompositeOp::Xor => "xor",
                    CompositeOp::Arithmetic { k1, k2, k3, k4 } => {
                        let _ = write!(
                            out,
                            " k1=\"{}\" k2=\"{}\" k3=\"{}\" k4=\"{}\"",
                            Num(*k1),
                            Num(*k2),
                            Num(*k3),
                            Num(*k4)
                        );
                        "arithmetic"
                    }
                };
                let _ = write!(out, " operator=\"{name}\"");
            }
            Primitive::Blend {
                input,
                input2,
                mode,
            } => {
                let mode = blend_name(*mode);
                let _ = write!(
                    out,
                    "<feBlend in=\"{}\" in2=\"{}\" mode=\"{mode}\"",
                    input_name(*input),
                    input_name(*input2)
                );
            }
            Primitive::Merge { inputs } => {
                let _ = write!(out, "<feMerge{attrs} result=\"r{index}\">");
                for input in inputs {
                    let _ = write!(out, "<feMergeNode in=\"{}\"/>", input_name(*input));
                }
                out.push_str("</feMerge>");
                return Ok(());
            }
            Primitive::ColorMatrix { input, matrix } => {
                let _ = write!(out, "<feColorMatrix in=\"{}\"", input_name(*input));
                match matrix {
                    ColorMatrix::Matrix(values) => {
                        out.push_str(" type=\"matrix\" values=\"");
                        for (i, v) in values.iter().enumerate() {
                            if i > 0 {
                                out.push(' ');
                            }
                            let _ = write!(out, "{}", Num(*v));
                        }
                        out.push('"');
                    }
                    ColorMatrix::Saturate(v) => {
                        let _ = write!(out, " type=\"saturate\" values=\"{}\"", Num(*v));
                    }
                    ColorMatrix::HueRotate(v) => {
                        let _ = write!(out, " type=\"hueRotate\" values=\"{}\"", Num(*v));
                    }
                    ColorMatrix::LuminanceToAlpha => out.push_str(" type=\"luminanceToAlpha\""),
                }
            }
            Primitive::ComponentTransfer { input, r, g, b, a } => {
                let _ = write!(
                    out,
                    "<feComponentTransfer in=\"{}\"{attrs} result=\"r{index}\">",
                    input_name(*input)
                );
                for (name, f) in [("R", r), ("G", g), ("B", b), ("A", a)] {
                    transfer(out, name, f);
                }
                out.push_str("</feComponentTransfer>");
                return Ok(());
            }
            Primitive::Morphology {
                input,
                op,
                radius_x,
                radius_y,
            } => {
                let op = match op {
                    MorphologyOp::Erode => "erode",
                    MorphologyOp::Dilate => "dilate",
                };
                let _ = write!(
                    out,
                    "<feMorphology in=\"{}\" operator=\"{op}\" radius=\"{} {}\"",
                    input_name(*input),
                    Num(*radius_x),
                    Num(*radius_y)
                );
            }
            Primitive::Image { items } => {
                let element = self.mint("e");
                let mut def = format!("<g id=\"{element}\">");
                self.items(&mut def, items)?;
                def.push_str("</g>");
                self.defs.push_str(&def);
                let _ = write!(out, "<feImage href=\"#{element}\"");
            }
            Primitive::Turbulence {
                kind,
                base_frequency_x,
                base_frequency_y,
                octaves,
                seed,
                stitch_tiles,
            } => {
                let kind = match kind {
                    NoiseKind::Turbulence => "turbulence",
                    NoiseKind::FractalNoise => "fractalNoise",
                };
                let stitch = if *stitch_tiles { "stitch" } else { "noStitch" };
                let _ = write!(
                    out,
                    "<feTurbulence type=\"{kind}\" baseFrequency=\"{} {}\" numOctaves=\"{octaves}\" seed=\"{seed}\" stitchTiles=\"{stitch}\"",
                    Num(*base_frequency_x),
                    Num(*base_frequency_y)
                );
            }
            Primitive::DiffuseLighting {
                input,
                surface_scale,
                diffuse_constant,
                color,
                light,
            } => {
                let _ = write!(
                    out,
                    "<feDiffuseLighting in=\"{}\" surfaceScale=\"{}\" diffuseConstant=\"{}\" lighting-color=\"{}\"{attrs} result=\"r{index}\">",
                    input_name(*input),
                    Num(*surface_scale),
                    Num(*diffuse_constant),
                    color.rgb.to_hex_upper()
                );
                light_source(out, light);
                out.push_str("</feDiffuseLighting>");
                return Ok(());
            }
            Primitive::SpecularLighting {
                input,
                surface_scale,
                specular_constant,
                specular_exponent,
                color,
                light,
            } => {
                let _ = write!(
                    out,
                    "<feSpecularLighting in=\"{}\" surfaceScale=\"{}\" specularConstant=\"{}\" specularExponent=\"{}\" lighting-color=\"{}\"{attrs} result=\"r{index}\">",
                    input_name(*input),
                    Num(*surface_scale),
                    Num(*specular_constant),
                    Num(*specular_exponent),
                    color.rgb.to_hex_upper()
                );
                light_source(out, light);
                out.push_str("</feSpecularLighting>");
                return Ok(());
            }
            Primitive::DisplacementMap {
                input,
                input2,
                scale,
                x_channel,
                y_channel,
            } => {
                let _ = write!(
                    out,
                    "<feDisplacementMap in=\"{}\" in2=\"{}\" scale=\"{}\" xChannelSelector=\"{}\" yChannelSelector=\"{}\"",
                    input_name(*input),
                    input_name(*input2),
                    Num(*scale),
                    channel_name(*x_channel),
                    channel_name(*y_channel)
                );
            }
            Primitive::ConvolveMatrix {
                input,
                order_x,
                order_y,
                kernel,
                divisor,
                bias,
                target_x,
                target_y,
                edge,
                preserve_alpha,
            } => {
                let _ = write!(
                    out,
                    "<feConvolveMatrix in=\"{}\" order=\"{order_x} {order_y}\" kernelMatrix=\"",
                    input_name(*input)
                );
                for (i, k) in kernel.iter().enumerate() {
                    if i > 0 {
                        out.push(' ');
                    }
                    let _ = write!(out, "{}", Num(*k));
                }
                let edge = match edge {
                    ConvolveEdge::Duplicate => "duplicate",
                    ConvolveEdge::Wrap => "wrap",
                    ConvolveEdge::None => "none",
                };
                let _ = write!(
                    out,
                    "\" divisor=\"{}\" bias=\"{}\" targetX=\"{target_x}\" targetY=\"{target_y}\" edgeMode=\"{edge}\" preserveAlpha=\"{preserve_alpha}\"",
                    Num(*divisor),
                    Num(*bias)
                );
            }
            Primitive::Tile { input } => {
                let _ = write!(out, "<feTile in=\"{}\"", input_name(*input));
            }
        }
        let _ = write!(out, "{attrs} result=\"r{index}\"/>");
        Ok(())
    }
}

fn space_name(space: FilterSpace) -> &'static str {
    match space {
        FilterSpace::LinearRgb => "linearRGB",
        FilterSpace::Srgb => "sRGB",
    }
}

fn blend_name(mode: BlendMode) -> &'static str {
    match mode {
        BlendMode::Normal => "normal",
        BlendMode::Multiply => "multiply",
        BlendMode::Screen => "screen",
        BlendMode::Darken => "darken",
        BlendMode::Lighten => "lighten",
        BlendMode::Overlay => "overlay",
        BlendMode::ColorDodge => "color-dodge",
        BlendMode::ColorBurn => "color-burn",
        BlendMode::HardLight => "hard-light",
        BlendMode::SoftLight => "soft-light",
        BlendMode::Difference => "difference",
        BlendMode::Exclusion => "exclusion",
        BlendMode::Hue => "hue",
        BlendMode::Saturation => "saturation",
        BlendMode::Color => "color",
        BlendMode::Luminosity => "luminosity",
    }
}

fn channel_name(channel: Channel) -> &'static str {
    match channel {
        Channel::R => "R",
        Channel::G => "G",
        Channel::B => "B",
        Channel::A => "A",
    }
}

/// The light element of a lighting primitive.
fn light_source(out: &mut String, light: &Light) {
    match *light {
        Light::Distant { azimuth, elevation } => {
            let _ = write!(
                out,
                "<feDistantLight azimuth=\"{}\" elevation=\"{}\"/>",
                Num(azimuth),
                Num(elevation)
            );
        }
        Light::Point { x, y, z } => {
            let _ = write!(
                out,
                "<fePointLight x=\"{}\" y=\"{}\" z=\"{}\"/>",
                Num(x),
                Num(y),
                Num(z)
            );
        }
        Light::Spot {
            x,
            y,
            z,
            points_at_x,
            points_at_y,
            points_at_z,
            specular_exponent,
            limiting_cone_angle,
        } => {
            let _ = write!(
                out,
                "<feSpotLight x=\"{}\" y=\"{}\" z=\"{}\" pointsAtX=\"{}\" pointsAtY=\"{}\" pointsAtZ=\"{}\" specularExponent=\"{}\"",
                Num(x),
                Num(y),
                Num(z),
                Num(points_at_x),
                Num(points_at_y),
                Num(points_at_z),
                Num(specular_exponent)
            );
            if let Some(angle) = limiting_cone_angle {
                let _ = write!(out, " limitingConeAngle=\"{}\"", Num(angle));
            }
            out.push_str("/>");
        }
    }
}

fn input_name(input: Input) -> String {
    match input {
        Input::SourceGraphic => "SourceGraphic".to_owned(),
        Input::SourceAlpha => "SourceAlpha".to_owned(),
        Input::Result(i) => format!("r{i}"),
    }
}

/// The `<feFuncX>` of channel `name`; nothing for the identity, SVG's
/// default.
fn transfer(out: &mut String, name: &str, f: &Transfer) {
    let table = |out: &mut String, kind: &str, values: &[f64]| {
        let _ = write!(out, "<feFunc{name} type=\"{kind}\" tableValues=\"");
        for (i, v) in values.iter().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            let _ = write!(out, "{}", Num(*v));
        }
        out.push_str("\"/>");
    };
    match f {
        Transfer::Identity => {}
        Transfer::Table(values) => table(out, "table", values),
        Transfer::Discrete(values) => table(out, "discrete", values),
        Transfer::Linear { slope, intercept } => {
            let _ = write!(
                out,
                "<feFunc{name} type=\"linear\" slope=\"{}\" intercept=\"{}\"/>",
                Num(*slope),
                Num(*intercept)
            );
        }
        Transfer::Gamma {
            amplitude,
            exponent,
            offset,
        } => {
            let _ = write!(
                out,
                "<feFunc{name} type=\"gamma\" amplitude=\"{}\" exponent=\"{}\" offset=\"{}\"/>",
                Num(*amplitude),
                Num(*exponent),
                Num(*offset)
            );
        }
    }
}
