//! The numbers each filter primitive takes, checked.

use super::ops::{check_light, check_transfer};
use super::{ColorMatrix, CompositeOp};
use super::{MAX_KERNEL, MAX_OCTAVES, Primitive};
use crate::error::{DrawError, finite, non_negative};

impl Primitive {
    /// `Ok` when the primitive's own numbers hold.
    pub(super) fn check(&self) -> Result<(), DrawError> {
        match self {
            Self::GaussianBlur {
                std_dev_x,
                std_dev_y,
                ..
            } => {
                non_negative(*std_dev_x, "a blur's deviation")?;
                non_negative(*std_dev_y, "a blur's deviation")?;
            }
            Self::Offset { dx, dy, .. } => {
                finite(*dx, "an offset")?;
                finite(*dy, "an offset")?;
            }
            Self::Flood { color } => {
                if !(0.0..=1.0).contains(&color.alpha) {
                    return Err(DrawError::OpacityOutOfRange(color.alpha));
                }
            }
            Self::Composite {
                op: CompositeOp::Arithmetic { k1, k2, k3, k4 },
                ..
            } => {
                for k in [k1, k2, k3, k4] {
                    finite(*k, "an arithmetic factor")?;
                }
            }
            Self::Merge { inputs } if inputs.is_empty() => {
                return Err(DrawError::EmptyList("a merge"));
            }
            Self::ColorMatrix { matrix, .. } => match matrix {
                ColorMatrix::Matrix(values) => {
                    for v in values.iter() {
                        finite(*v, "a colour matrix entry")?;
                    }
                }
                ColorMatrix::Saturate(v) | ColorMatrix::HueRotate(v) => {
                    finite(*v, "a colour matrix factor")?;
                }
                ColorMatrix::LuminanceToAlpha => {}
            },
            Self::ComponentTransfer { r, g, b, a, .. } => {
                for f in [r, g, b, a] {
                    check_transfer(f)?;
                }
            }
            Self::Morphology {
                radius_x, radius_y, ..
            } => {
                non_negative(*radius_x, "a morphology radius")?;
                non_negative(*radius_y, "a morphology radius")?;
            }
            Self::Turbulence {
                base_frequency_x,
                base_frequency_y,
                octaves,
                ..
            } => {
                if *octaves > MAX_OCTAVES {
                    return Err(DrawError::PastBound {
                        what: "octaves of a noise",
                        most: MAX_OCTAVES as usize,
                        found: *octaves as usize,
                    });
                }
                non_negative(*base_frequency_x, "a noise frequency")?;
                non_negative(*base_frequency_y, "a noise frequency")?;
            }
            Self::DiffuseLighting {
                surface_scale,
                diffuse_constant,
                light,
                ..
            } => {
                finite(*surface_scale, "a surface scale")?;
                non_negative(*diffuse_constant, "a diffuse constant")?;
                check_light(light)?;
            }
            Self::SpecularLighting {
                surface_scale,
                specular_constant,
                specular_exponent,
                light,
                ..
            } => {
                finite(*surface_scale, "a surface scale")?;
                non_negative(*specular_constant, "a specular constant")?;
                finite(*specular_exponent, "a specular exponent")?;
                check_light(light)?;
            }
            Self::DisplacementMap { scale, .. } => {
                finite(*scale, "a displacement scale")?;
            }
            Self::ConvolveMatrix {
                order_x,
                order_y,
                kernel,
                divisor,
                bias,
                target_x,
                target_y,
                ..
            } => {
                if *order_x == 0 || *order_y == 0 {
                    return Err(DrawError::NotPositive("a convolution order"));
                }
                let entries = (*order_x as usize).saturating_mul(*order_y as usize);
                if kernel.len() != entries {
                    return Err(DrawError::CountMismatch {
                        what: "a convolution kernel",
                        expected: entries,
                        found: kernel.len(),
                    });
                }
                if entries > MAX_KERNEL {
                    return Err(DrawError::PastBound {
                        what: "entries of a convolution kernel",
                        most: MAX_KERNEL,
                        found: entries,
                    });
                }
                for k in kernel {
                    finite(*k, "a convolution kernel entry")?;
                }
                if finite(*divisor, "a convolution divisor")? == 0.0 {
                    return Err(DrawError::NotPositive("a convolution divisor"));
                }
                finite(*bias, "a convolution bias")?;
                if target_x >= order_x || target_y >= order_y {
                    return Err(DrawError::Negative("a convolution target past the kernel"));
                }
            }
            Self::Composite { .. }
            | Self::Blend { .. }
            | Self::Merge { .. }
            | Self::Image { .. }
            | Self::Tile { .. } => {}
        }
        Ok(())
    }
}
