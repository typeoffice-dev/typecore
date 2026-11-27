//! The back glance rows. Generated from SlideGlance 1's `three_d_table.rs` at
//! 9acafe0 and diffed against it field by field.

use typecore_model::schema::{a::LightRigType as L, a::PresetMaterialType as M};

use super::{GlanceRow, g, glance_row};

/// The glance rows for back surfaces, each
/// fitted on the centre of the same face seen from behind from 42 views
/// (`lat` -45 to 45, `lon` 135 to 225), its normal and view mirrored
/// through the face's plane. `flat` / `warmMatte` drew (68, 114, 196)
/// straight from behind and (106, 160, 248) from `lat` 30 `lon` 225; its
/// row brings the 42 views from 8.8 per channel off on average to 3.0.
/// `flat` / `translucentPowder` is refitted on PowerPoint 16.114 over 81
/// views (`lat` -60 to 60, `lon` 120 to 240) on a #4472C4 and a #808080
/// face (probe document `tbackflat`), a channel PowerPoint clipped at 255
/// counting only where the row falls short: 7.2 levels off on average
/// where the row fitted on fewer views drew 11.1. What is left is a
/// darker band at `lat` -15 to 0, `lon` 150 to 165 between two highlights,
/// which lobes that only add light cannot draw, and freeing the back
/// row's own lobes to reach it took its disc from 9.6 to 34 levels off.
#[rustfmt::skip]
pub(crate) static BACK_GLANCES: &[GlanceRow] = &[
    glance_row(L::Flat, M::Clear, false, [g(151.168, 90.000, -285.194, 1.000, 1.058, 1.1593), g(0.033, 27.303, 6000.000, 46.890, 1.800, 5.0000)]),
    glance_row(L::Flat, M::DkEdge, false, [g(2.514, 89.000, -7.572, 1.000, 2.202, -1.2665), g(0.087, 33.164, 4034.173, 53.158, 2.372, 3.0000)]),
    glance_row(L::Flat, M::Flat, false, [g(360.000, 32.351, 4997.437, 77.822, 2.840, 0.000), g(359.992, 89.000, -2999.997, 11.948, 6.264, 0.000)]),
    glance_row(L::Flat, M::Metal, false, [g(0.009, 33.801, 4995.210, 27.868, 1.473, 0.000), g(142.954, -12.243, 3409.761, 1.000, 5.897, 0.000)]),
    glance_row(L::Flat, M::Plastic, false, [g(0.055, 40.617, 988.150, 26.464, 1.198, 0.000), g(132.071, -26.102, 2946.809, 1.000, 6.485, 0.000)]),
    glance_row(L::Flat, M::Powder, true, [g(338.473, 45.774, 124.973, 23.376, 0.500, 0.000), g(141.200, 17.560, 4999.997, 86.886, 0.613, 0.000)]),
    glance_row(L::Flat, M::SoftEdge, false, [g(0.045, 33.139, 4998.767, 54.858, 2.500, 0.000), g(180.936, 85.511, 46.290, 1.000, 2.223, 0.000)]),
    glance_row(L::Flat, M::Softmetal, false, [g(134.010, 25.637, 626.699, 31.682, 3.483, 3.0000), g(0.106, 35.579, 884.920, 18.952, 0.908, 3.0000)]),
    glance_row(L::Flat, M::TranslucentPowder, false, [g(-140.207, 90.000, 892.289, 5.324, 2.687, -5.0000), g(0.004, 39.885, 1285.360, 37.795, 0.620, 5.0000)]),
    glance_row(L::Flat, M::WarmMatte, false, [g(136.136, 36.163, 1513.806, 41.507, 5.178, 0.000), g(0.114, 43.802, 434.969, 21.117, 0.941, 0.000)]),
    glance_row(L::ThreePt, M::Clear, false, [g(197.573, 90.000, -283.370, 1.000, 1.106, 0.8501), g(117.912, 59.698, 1971.461, 88.122, 1.198, 0.1802)]),
    glance_row(L::ThreePt, M::DkEdge, true, [g(139.687, 83.064, -2498.521, 11.205, 4.085, 0.000), g(122.262, 57.676, 3411.939, 300.000, 2.111, 0.000)]),
    glance_row(L::ThreePt, M::Flat, false, [g(116.490, 58.901, 5000.000, 159.183, 1.892, 0.5729), g(139.836, 67.470, -134.305, 1.000, 5.955, -3.0000)]),
    glance_row(L::ThreePt, M::Metal, true, [g(93.506, 46.576, 117.104, 28.408, 0.625, 0.000), g(144.212, -36.367, 5000.000, 2.589, 2.149, 0.000)]),
    glance_row(L::ThreePt, M::Plastic, true, [g(147.019, 48.286, 67.979, 94.017, 0.500, 0.000), g(84.758, 52.028, 63.593, 84.041, 0.500, 0.000)]),
    glance_row(L::ThreePt, M::Powder, true, [g(70.233, 48.580, -2040.125, 1.608, 0.506, 1.3950), g(63.528, 35.507, 2048.809, 1.000, 0.500, -1.4995)]),
    glance_row(L::ThreePt, M::SoftEdge, false, [g(146.676, 48.115, 105.300, 1.000, 2.787, 0.000), g(116.145, 58.569, 2773.587, 124.473, 1.346, 0.000)]),
    glance_row(L::ThreePt, M::Softmetal, true, [g(116.779, 53.625, -1141.806, 49.909, 0.813, -0.4240), g(116.244, 57.886, 1477.171, 43.465, 1.060, 3.0000)]),
    glance_row(L::ThreePt, M::TranslucentPowder, false, [g(130.690, 9.930, 1393.157, 1.285, 3.012, -5.0000), g(110.559, 65.524, 317.045, 44.738, 1.012, 1.3775)]),
    glance_row(L::ThreePt, M::TranslucentPowder, false, [g(114.756, 59.838, 254.713, 27.561, 0.983, 0.6640), g(116.034, 44.579, 698.255, 1.143, 2.868, -3.0000)]),
    glance_row(L::ThreePt, M::WarmMatte, true, [g(265.337, 81.063, -4.546, 19.134, 0.500, -0.0402), g(163.766, -40.639, 10.589, 1.000, 0.516, -0.0049)]),
];
