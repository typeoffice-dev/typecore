//! The operators of filter primitives: compositing, blending, colour
//! matrices, channel transfers and morphology.

use crate::error::{DrawError, finite};

/// How two images combine, by Porter-Duff operator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CompositeOp {
    /// The first over the second.
    Over,
    /// The first where the second is.
    In,
    /// The first where the second is not.
    Out,
    /// The first where the second is, over the second.
    Atop,
    /// Each where the other is not.
    Xor,
    /// `k1 * a * b + k2 * a + k3 * b + k4`, per channel.
    Arithmetic {
        /// The product's factor.
        k1: f64,
        /// The first input's factor.
        k2: f64,
        /// The second input's factor.
        k3: f64,
        /// The constant.
        k4: f64,
    },
}

/// How a top image's colours mix with the image below it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlendMode {
    /// The top image over the bottom one.
    #[default]
    Normal,
    /// The colours multiplied.
    Multiply,
    /// The colours' complements multiplied.
    Screen,
    /// The darker of the two, per channel.
    Darken,
    /// The lighter of the two, per channel.
    Lighten,
}

/// A colour matrix, as SVG's `feColorMatrix` states one.
#[derive(Clone, Debug, PartialEq)]
pub enum ColorMatrix {
    /// A 4 by 5 matrix in row order: R, G, B and A rows, each multiplying
    /// R, G, B, A and adding a constant.
    Matrix(Box<[f64; 20]>),
    /// Saturation scaled by the factor; 0 is grey.
    Saturate(f64),
    /// Hue turned by the angle, in degrees.
    HueRotate(f64),
    /// Luminance moved into alpha, colour cleared.
    LuminanceToAlpha,
}

/// A function mapping one channel's values, as SVG's `feFuncX` states one.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Transfer {
    /// The value unchanged.
    #[default]
    Identity,
    /// Linear interpolation between the table's entries.
    Table(Vec<f64>),
    /// Steps: the value picks one of the table's entries.
    Discrete(Vec<f64>),
    /// `slope * value + intercept`.
    Linear {
        /// The factor.
        slope: f64,
        /// The constant.
        intercept: f64,
    },
    /// `amplitude * value ^ exponent + offset`.
    Gamma {
        /// The factor.
        amplitude: f64,
        /// The power.
        exponent: f64,
        /// The constant.
        offset: f64,
    },
}

/// Whether a morphology grows or shrinks shapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MorphologyOp {
    /// Shapes shrink by the radius.
    Erode,
    /// Shapes grow by the radius.
    Dilate,
}

pub(super) fn check_transfer(f: &Transfer) -> Result<(), DrawError> {
    match f {
        Transfer::Identity => Ok(()),
        Transfer::Table(values) | Transfer::Discrete(values) => {
            if values.is_empty() {
                return Err(DrawError::EmptyList("a transfer table"));
            }
            for v in values {
                finite(*v, "a transfer table entry")?;
            }
            Ok(())
        }
        Transfer::Linear { slope, intercept } => {
            finite(*slope, "a transfer slope")?;
            finite(*intercept, "a transfer intercept").map(|_| ())
        }
        Transfer::Gamma {
            amplitude,
            exponent,
            offset,
        } => {
            finite(*amplitude, "a gamma amplitude")?;
            finite(*exponent, "a gamma exponent")?;
            finite(*offset, "a gamma offset").map(|_| ())
        }
    }
}
