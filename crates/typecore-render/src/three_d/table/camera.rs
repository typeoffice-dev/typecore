//! How each camera preset maps the shape's own space onto the slide.

use typecore_model::schema::a::PresetCameraType;

/// How a camera maps the shape's own space onto the slide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum CameraView {
    /// The shape turned in space and seen straight on: the first two
    /// rows of its rotation, `x` to the right, `y` down and `z` toward
    /// the viewer. The third row follows from these two.
    Turned([[f64; 3]; 2]),
    /// The face drawn as it is and its depth sheared onto the slide: a
    /// point `d` behind the face moves by `d` times this vector.
    Oblique(f64, f64),
    /// The shape turned by `<a:rot>`-style angles in degrees (`lat`,
    /// `lon`, `rev`, as [`super::super::camera::rotation`] applies them) and
    /// seen through a lens of this field of view in degrees, `0` for an
    /// orthographic view.
    Rotated {
        /// About the horizontal axis.
        lat: f64,
        /// About the vertical axis.
        lon: f64,
        /// About the view axis.
        rev: f64,
        /// The field of view, `0` for none.
        fov: f64,
    },
    /// The face drawn as it is and its depth drawn toward an eye standing
    /// [`LEGACY_EYE_DISTANCE`] in front of the face, past the shape's edge
    /// by [`LEGACY_EYE_OFFSET`] on each side named here (`-1` left or top,
    /// `1` right or bottom, `0` neither): a legacy perspective camera.
    Vanishing(f64, f64),
}

/// The field of view every perspective preset but the two extreme heroic
/// ones has, in degrees: `perspectiveLeft` drew the same with no `@fov`
/// as with `fov="2700000"`.
pub(crate) const PERSPECTIVE_FOV: f64 = 45.0;

/// How far from the shape's centre a perspective camera stands, in
/// points, times the tangent of half its field of view. Measured on
/// `perspectiveLeft` at 20, 45 and 90 degrees, on 1.5, 3 and 8 inch
/// shapes and on 4:3, 16:9 and square slides: the distance followed
/// the field of view alone, 1108 pt at 45 degrees and 463 pt at 90.
pub(crate) const PERSPECTIVE_REACH: f64 = 460.0;

/// How far in front of the face a legacy perspective camera's eye stands,
/// in EMU (10 in): a 3 in wide face's extrusion narrowed to 0.909 of the
/// face's width 1 in behind it and to 0.952 at 0.5 in, which puts the eye
/// 2989 to 3002 px in front at 300 ppi, on 2 and 3 in wide shapes alike.
pub(crate) const LEGACY_EYE_DISTANCE: f64 = 9_144_000.0;

/// How far past the shape's edge a legacy perspective camera's eye stands
/// on each side it names, in EMU (34.72 mm): the extrusion reached
/// 37 px past the face's top edge 1 in behind it and 19.4 px at 0.5 in,
/// 405 to 411 px past the edge at 300 ppi whatever the shape's size.
pub(crate) const LEGACY_EYE_OFFSET: f64 = 1_250_000.0;

/// How far a legacy oblique camera shears depth onto the slide along an
/// axis, per unit of depth: a 0.25, 0.5 or 1 in extrusion moved 38, 75
/// or 150 px at 300 ppi.
const LEGACY_OBLIQUE_AXIS: f64 = 0.5;
/// The same along a diagonal, per axis: half the axis's along 45 degrees.
const LEGACY_OBLIQUE_DIAGONAL: f64 = 0.353_553_390_593_273_8;

/// How far an oblique camera shears depth onto the slide along an axis,
/// per unit of depth: a 36 pt extrusion moved 11 pt left, right, up or
/// down.
const OBLIQUE_AXIS: f64 = 0.305;
/// The same along a diagonal, per axis: 7.75 pt of a 36 pt extrusion.
const OBLIQUE_DIAGONAL: f64 = 0.2157;

/// What a camera preset does.
///
/// The perspective and back-showing isometric rows are angles fitted to
/// the corners of a right triangle's face as PowerPoint drew it (within
/// 0.4 pt), mirrored pairs made symmetric.
#[must_use]
#[allow(clippy::too_many_lines)]
pub(crate) fn camera(preset: &PresetCameraType) -> CameraView {
    use PresetCameraType as C;
    const FRONT: CameraView = CameraView::Turned([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    const A: f64 = OBLIQUE_AXIS;
    const D: f64 = OBLIQUE_DIAGONAL;
    const LA: f64 = LEGACY_OBLIQUE_AXIS;
    const LD: f64 = LEGACY_OBLIQUE_DIAGONAL;
    const F: f64 = PERSPECTIVE_FOV;
    const fn t(r0: [f64; 3], r1: [f64; 3]) -> CameraView {
        CameraView::Turned([r0, r1])
    }
    const fn rotated(lat: f64, lon: f64, rev: f64, fov: f64) -> CameraView {
        CameraView::Rotated { lat, lon, rev, fov }
    }
    match preset {
        C::OrthographicFront | C::Unknown(_) => FRONT,
        C::ObliqueTopLeft => CameraView::Oblique(-D, -D),
        C::ObliqueTop => CameraView::Oblique(0.0, -A),
        C::ObliqueTopRight => CameraView::Oblique(D, -D),
        C::ObliqueLeft => CameraView::Oblique(-A, 0.0),
        C::ObliqueRight => CameraView::Oblique(A, 0.0),
        C::ObliqueBottomLeft => CameraView::Oblique(-D, D),
        C::ObliqueBottom => CameraView::Oblique(0.0, A),
        C::ObliqueBottomRight => CameraView::Oblique(D, D),
        C::LegacyObliqueTopLeft => CameraView::Oblique(-LD, -LD),
        C::LegacyObliqueTop => CameraView::Oblique(0.0, -LA),
        C::LegacyObliqueTopRight => CameraView::Oblique(LD, -LD),
        C::LegacyObliqueLeft => CameraView::Oblique(-LA, 0.0),
        C::LegacyObliqueFront => FRONT,
        C::LegacyObliqueRight => CameraView::Oblique(LA, 0.0),
        C::LegacyObliqueBottomLeft => CameraView::Oblique(-LD, LD),
        C::LegacyObliqueBottom => CameraView::Oblique(0.0, LA),
        C::LegacyObliqueBottomRight => CameraView::Oblique(LD, LD),
        C::IsometricTopUp => t([0.7084, 0.7077, 0.0004], [-0.4086, 0.4095, -0.8157]),
        C::IsometricTopDown => t([0.7086, -0.7112, -0.0011], [0.4082, 0.4080, -0.8167]),
        C::IsometricBottomDown => t([0.7087, -0.7111, 0.0012], [0.4082, 0.4082, 0.8166]),
        C::IsometricLeftUp => t([0.7104, -0.0016, -0.7038], [-0.4071, 0.8226, -0.4128]),
        C::IsometricRightUp => t([0.7103, -0.0020, 0.7039], [-0.4071, 0.8227, 0.4132]),
        C::IsometricRightDown => t([0.7103, -0.0010, 0.7039], [0.4068, 0.8213, -0.4093]),
        C::IsometricOffAxis1Right | C::IsometricOffAxis4Left => {
            let right = matches!(preset, C::IsometricOffAxis1Right);
            let z = if right { 1.0 } else { -1.0 };
            t([0.9013, -0.0018, 0.4333 * z], [-0.1364, 0.9563, 0.2877 * z])
        }
        C::IsometricOffAxis1Top => t([0.8949, 0.4321, -0.0011], [-0.1367, 0.2806, -0.9500]),
        C::IsometricOffAxis2Left => t([0.9013, -0.0011, -0.4332], [0.1360, 0.9562, 0.2805]),
        C::IsometricOffAxis2Right => t([0.4403, -0.0006, 0.8979], [-0.2789, 0.9545, 0.1374]),
        C::IsometricOffAxis2Top => t([0.8953, -0.4426, -0.0019], [0.1360, 0.2792, -0.9505]),
        C::IsometricOffAxis3Left => t([0.4402, -0.0007, -0.8979], [-0.2789, 0.9545, -0.1374]),
        C::IsometricOffAxis3Right => t([0.9013, -0.0013, 0.4332], [0.1362, 0.9558, -0.2804]),
        C::IsometricOffAxis3Bottom => t([0.8964, -0.4427, 0.0016], [0.1362, 0.2794, 0.9505]),
        C::IsometricOffAxis4Right => t([0.4401, -0.0008, 0.8980], [0.2782, 0.9543, -0.1355]),
        C::IsometricBottomUp => rotated(35.26, 45.0, 60.0, 0.0),
        C::IsometricLeftDown => rotated(35.26, 45.0, 0.0, 0.0),
        C::IsometricOffAxis1Left => rotated(17.9, 64.2, 0.0, 0.0),
        C::IsometricOffAxis4Bottom => rotated(59.2, 52.6, 56.9, 0.0),
        C::PerspectiveFront => rotated(0.0, 0.0, 0.0, F),
        C::PerspectiveLeft => rotated(0.0, 20.0, 0.0, F),
        C::PerspectiveRight => rotated(0.0, -20.0, 0.0, F),
        C::PerspectiveAbove => rotated(-20.0, 0.0, 0.0, F),
        C::PerspectiveBelow => rotated(20.0, 0.0, 0.0, F),
        C::PerspectiveAboveLeftFacing => rotated(39.6, 14.1, -19.0, F),
        C::PerspectiveAboveRightFacing => rotated(39.6, -14.1, 19.0, F),
        C::PerspectiveContrastingLeftFacing => rotated(10.5, 44.2, -3.5, F),
        C::PerspectiveContrastingRightFacing => rotated(10.5, -44.2, 3.5, F),
        C::PerspectiveHeroicLeftFacing => rotated(-9.7, 14.9, 2.7, F),
        C::PerspectiveHeroicRightFacing => rotated(-9.7, -14.9, -2.7, F),
        C::PerspectiveHeroicExtremeLeftFacing => rotated(8.5, 34.9, -2.7, 80.0),
        C::PerspectiveHeroicExtremeRightFacing => rotated(8.5, -34.9, 2.7, 80.0),
        C::PerspectiveRelaxed => rotated(-50.6, 0.0, 0.0, F),
        C::PerspectiveRelaxedModerately => rotated(-35.0, 0.0, 0.0, F),
        C::LegacyPerspectiveFront => CameraView::Vanishing(0.0, 0.0),
        C::LegacyPerspectiveLeft => CameraView::Vanishing(-1.0, 0.0),
        C::LegacyPerspectiveRight => CameraView::Vanishing(1.0, 0.0),
        C::LegacyPerspectiveTop => CameraView::Vanishing(0.0, -1.0),
        C::LegacyPerspectiveBottom => CameraView::Vanishing(0.0, 1.0),
        C::LegacyPerspectiveTopLeft => CameraView::Vanishing(-1.0, -1.0),
        C::LegacyPerspectiveTopRight => CameraView::Vanishing(1.0, -1.0),
        C::LegacyPerspectiveBottomLeft => CameraView::Vanishing(-1.0, 1.0),
        C::LegacyPerspectiveBottomRight => CameraView::Vanishing(1.0, 1.0),
    }
}
