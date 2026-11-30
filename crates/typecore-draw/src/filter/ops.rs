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

/// How a top image's colours mix with the image below it (Compositing 1's blend modes).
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
    /// Multiply or screen, chosen by the bottom colour.
    Overlay,
    /// The bottom colour brightened by the top one.
    ColorDodge,
    /// The bottom colour darkened by the top one.
    ColorBurn,
    /// Multiply or screen, chosen by the top colour.
    HardLight,
    /// A softer hard light.
    SoftLight,
    /// The difference of the two, per channel.
    Difference,
    /// A difference of lower contrast.
    Exclusion,
    /// The top colour's hue with the bottom's saturation and luminosity.
    Hue,
    /// The top colour's saturation with the bottom's hue and luminosity.
    Saturation,
    /// The top colour's hue and saturation with the bottom's luminosity.
    Color,
    /// The top colour's luminosity with the bottom's hue and saturation.
    Luminosity,
}

/// Whether a noise primitive sums its octaves' absolute values or their signed ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoiseKind {
    /// SVG's `turbulence`: absolute values, values from 0.
    Turbulence,
    /// SVG's `fractalNoise`: signed values, centred on a half.
    FractalNoise,
}

/// A light shining on a lit surface, its positions in the filtered group's user space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Light {
    /// A light infinitely far away, in a direction stated in degrees.
    Distant {
        /// The direction in the plane, clockwise from the x axis.
        azimuth: f64,
        /// The direction above the plane.
        elevation: f64,
    },
    /// A light at a point, shining every way.
    Point {
        /// Where it stands.
        x: f64,
        /// Where it stands.
        y: f64,
        /// Its height above the plane.
        z: f64,
    },
    /// A light at a point, shining towards another.
    Spot {
        /// Where it stands.
        x: f64,
        /// Where it stands.
        y: f64,
        /// Its height above the plane.
        z: f64,
        /// Where it points.
        points_at_x: f64,
        /// Where it points.
        points_at_y: f64,
        /// Where it points.
        points_at_z: f64,
        /// How fast the light falls off away from its axis.
        specular_exponent: f64,
        /// The cone outside which nothing is lit, in degrees; `None` for no cone.
        limiting_cone_angle: Option<f64>,
    },
}

/// A channel a displacement map reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// Red.
    R,
    /// Green.
    G,
    /// Blue.
    B,
    /// Alpha.
    A,
}

/// What a convolution reads past the edge of its input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConvolveEdge {
    /// The nearest edge pixel.
    Duplicate,
    /// The pixel at the other edge, as if the input were tiled.
    Wrap,
    /// Transparent black.
    None,
}

pub(super) fn check_light(light: &Light) -> Result<(), DrawError> {
    match *light {
        Light::Distant { azimuth, elevation } => {
            finite(azimuth, "a light's azimuth")?;
            finite(elevation, "a light's elevation")?;
        }
        Light::Point { x, y, z } => {
            for v in [x, y, z] {
                finite(v, "a light's position")?;
            }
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
            for v in [x, y, z, points_at_x, points_at_y, points_at_z] {
                finite(v, "a light's position")?;
            }
            finite(specular_exponent, "a spot light's exponent")?;
            if let Some(angle) = limiting_cone_angle {
                finite(angle, "a spot light's cone")?;
            }
        }
    }
    Ok(())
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
