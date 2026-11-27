//! Each bevel preset's profile across its width.

use typecore_model::schema::a::BevelPresetType;

/// How many slope samples a bevel profile has, evenly across its width.
pub(crate) const BEVEL_SAMPLES: usize = 20;

/// The slope of each bevel preset's surface at `(k + 0.5) / 20` of its
/// width from the shape's edge, for a bevel as high as it is wide.
/// Positive rises away from the edge. A slope of `3.732` (75 degrees)
/// stands for a face steeper than the lighting could tell apart. `circle`
/// is a quarter circle and `angle` a straight 45 degree face, which the
/// measurement matched to within three degrees.
#[must_use]
pub(crate) fn bevel_slopes(preset: &BevelPresetType) -> &'static [f64; BEVEL_SAMPLES] {
    match preset {
        BevelPresetType::RelaxedInset => &[
            3.732, 3.732, 3.732, 1.664, 1.280, 1.111, 0.869, 0.675, 0.601, 0.810, -1.327, -1.327,
            -1.280, -1.072, -0.839, -0.675, -0.488, -0.287, -0.141, -0.017,
        ],
        BevelPresetType::Circle | BevelPresetType::Unknown(_) => &[
            4.388, 2.434, 1.807, 1.460, 1.226, 1.053, 0.915, 0.801, 0.703, 0.617, 0.540, 0.470,
            0.405, 0.344, 0.286, 0.231, 0.178, 0.126, 0.075, 0.025,
        ],
        BevelPresetType::Slope => &[
            3.732, 3.732, 3.732, 1.192, 0.675, 0.158, 0.052, 0.000, 0.000, 0.000, -0.070, -0.158,
            -0.700, -1.804, -3.732, -3.732, -3.732, -3.732, -0.625, -0.070,
        ],
        BevelPresetType::Cross => &[
            0.727, 0.070, 0.000, 0.000, 0.000, 0.000, 0.000, 0.052, 0.601, 3.732, 0.727, 0.087,
            0.000, 0.000, 0.000, 0.000, 0.000, 0.000, 0.000, 0.000,
        ],
        BevelPresetType::Angle => &[1.0; BEVEL_SAMPLES],
        BevelPresetType::SoftRound => &[
            4.976, 4.976, 1.904, -1.005, -1.769, -1.977, -1.835, -1.534, -1.243, -0.969, -0.899,
            -0.770, -0.594, -0.594, -0.357, -0.308, -0.259, -0.187, -0.093, -0.023,
        ],
        BevelPresetType::Convex => &[
            0.781, 0.087, 0.087, 0.176, 0.325, 0.445, 0.554, 0.625, 0.675, 0.839, 0.966, 1.072,
            1.235, 1.376, 1.600, 1.732, 3.732, 3.732, 0.966, 0.035,
        ],
        BevelPresetType::CoolSlant => &[
            3.732, 3.732, 3.732, 3.732, 3.732, 1.664, 1.150, 0.700, 0.466, 0.176, 0.087, 0.000,
            0.000, 0.000, 0.000, 0.000, 0.000, 0.000, 0.000, 0.000,
        ],
        BevelPresetType::Divot => &[
            3.732, 3.732, 3.732, 1.664, 1.235, 0.933, 0.675, 0.554, 0.445, 0.287, 0.700, 0.000,
            0.000, 0.000, 0.000, 0.000, 0.017, 0.577, 0.176, 0.000,
        ],
        BevelPresetType::Riblet => &[
            3.732, 3.732, 1.664, 1.600, 1.376, 1.235, 1.150, 1.000, 0.900, 0.675, 0.510, 0.231,
            0.141, 0.052, 0.000, 0.000, 0.000, 0.158, 0.675, 0.070,
        ],
        BevelPresetType::HardEdge => &[
            3.732, 3.732, 3.732, 0.577, 0.123, 0.000, 0.000, 0.000, 0.000, 0.000, 0.000, 0.000,
            -0.649, -1.072, -0.675, -0.488, -0.249, -0.213, -0.123, -0.017,
        ],
        BevelPresetType::ArtDeco => &[
            3.732, 1.000, 0.675, 0.445, 0.194, 0.070, 3.732, 3.732, 1.600, 1.235, 0.966, 0.727,
            0.601, 0.488, 0.404, 0.287, 0.213, 0.158, 0.070, 0.000,
        ],
    }
}
