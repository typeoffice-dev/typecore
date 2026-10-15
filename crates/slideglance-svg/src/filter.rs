//! Filters: a display list filter written as an SVG `<filter>`, primitive
//! for primitive.
//!
//! The region and every primitive's numbers are in user space
//! (`filterUnits` and `primitiveUnits` `userSpaceOnUse`), and the colour
//! space is written on every filter, since the display list states it per
//! filter and SVG's default is linear light. Primitive `i`'s result is
//! named `r{i}`; the last primitive's result is what the group draws, as in
//! SVG.

use std::fmt::Write as _;

use slideglance_draw::{
    BlendMode, ColorMatrix, CompositeOp, Filter, FilterSpace, Input, MorphologyOp, Primitive,
    Transfer,
};

use crate::error::SvgError;
use crate::fmt::Num;
use crate::writer::Writer;

impl Writer<'_> {
    /// Writes `filter` into the definitions and returns its id.
    pub(crate) fn filter(&mut self, filter: &Filter) -> Result<String, SvgError> {
        let id = self.mint("f");
        let region = filter.region();
        let space = match filter.space() {
            FilterSpace::LinearRgb => "linearRGB",
            FilterSpace::Srgb => "sRGB",
        };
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
            self.primitive(&mut def, index, primitive)?;
        }
        def.push_str("</filter>");
        self.defs.push_str(&def);
        Ok(id)
    }

    fn primitive(
        &mut self,
        out: &mut String,
        index: usize,
        primitive: &Primitive,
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
                let mode = match mode {
                    BlendMode::Normal => "normal",
                    BlendMode::Multiply => "multiply",
                    BlendMode::Screen => "screen",
                    BlendMode::Darken => "darken",
                    BlendMode::Lighten => "lighten",
                };
                let _ = write!(
                    out,
                    "<feBlend in=\"{}\" in2=\"{}\" mode=\"{mode}\"",
                    input_name(*input),
                    input_name(*input2)
                );
            }
            Primitive::Merge { inputs } => {
                let _ = write!(out, "<feMerge result=\"r{index}\">");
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
                    "<feComponentTransfer in=\"{}\" result=\"r{index}\">",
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
        }
        let _ = write!(out, " result=\"r{index}\"/>");
        Ok(())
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
