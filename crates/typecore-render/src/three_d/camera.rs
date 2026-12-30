//! Where a point of the shape's space lands on the page.

use typecore_draw::{Corner, Point};

use super::light::{Vec3, dot};
use super::spec::{Rotation, SceneSpec};
use super::table::{self, CameraView};
use crate::units::px;

/// EMU in one point.
const EMU_PER_PT: f64 = 12_700.0;

/// A camera's lens resolved to arithmetic: the shape's centre stays put,
/// and every other point of its space moves by [`Lens::project`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Lens {
    /// The shape turned in space by this rotation, rows `x`, `y`, `z`.
    Turned([Vec3; 3]),
    /// The shape turned by this rotation and seen from this far in front
    /// of its centre, in pixels: nearer parts drawn larger.
    Perspective([Vec3; 3], f64),
    /// The face as it is, with a point `d` behind it moved by `d` times
    /// this vector, and seen along it: the eye looks down the shear.
    Oblique(f64, f64),
    /// The face as it is, with every other point drawn toward the eye at
    /// this point of the shape's space, in pixels (`z` in front of the
    /// face): nearer the eye's foot the farther behind the face it lies.
    Vanishing(Vec3),
}

/// `<a:rot>` as a rotation: `rev` about the view axis applied last,
/// `lat` about the horizontal axis, `lon` about the vertical axis first.
/// Measured in PowerPoint: `lat` 20 shows the top of an extrusion and
/// `lon` 30 its right side, and `(20, 30, 15)` projects a face exactly as
/// the product in this order predicts.
#[must_use]
pub(crate) fn rotation(rot: &Rotation) -> [Vec3; 3] {
    let (a, o, r) = (
        rot.lat.to_radians(),
        rot.lon.to_radians(),
        rot.rev.to_radians(),
    );
    let ry = [
        [libm::cos(o), 0.0, -libm::sin(o)],
        [0.0, 1.0, 0.0],
        [libm::sin(o), 0.0, libm::cos(o)],
    ];
    let rx = [
        [1.0, 0.0, 0.0],
        [0.0, libm::cos(a), libm::sin(a)],
        [0.0, -libm::sin(a), libm::cos(a)],
    ];
    let rz = [
        [libm::cos(r), libm::sin(r), 0.0],
        [-libm::sin(r), libm::cos(r), 0.0],
        [0.0, 0.0, 1.0],
    ];
    mul(rz, mul(rx, ry))
}

fn mul(a: [Vec3; 3], b: [Vec3; 3]) -> [Vec3; 3] {
    let mut out = [[0.0; 3]; 3];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    out
}

fn normalise(v: Vec3) -> Vec3 {
    let len = dot(v, v).sqrt();
    if len <= f64::EPSILON {
        v
    } else {
        [v[0] / len, v[1] / len, v[2] / len]
    }
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Two measured rows made into a rotation: each made unit, the second
/// made square to the first, the third their product.
fn complete(rows: [Vec3; 2]) -> [Vec3; 3] {
    let x = normalise(rows[0]);
    let along = dot(rows[1], x);
    let y = normalise([
        rows[1][0] - along * x[0],
        rows[1][1] - along * x[1],
        rows[1][2] - along * x[2],
    ]);
    [x, y, cross(x, y)]
}

impl Lens {
    /// The lens a scene's camera gives a shape `w` by `h`. An
    /// `<a:rot>` replaces the preset's own turn: `isometricTopUp` with a
    /// `rot` drew exactly as `orthographicFront` with the same `rot`.
    #[must_use]
    pub(crate) fn of(scene: &SceneSpec, w: f64, h: f64) -> Self {
        let view = table::camera(&scene.camera);
        // A preset's field of view, which `@fov` replaces; an orthographic
        // preset stays orthographic whatever `@fov` says (orthographicFront
        // with a 45 degree `fov` drew no foreshortening).
        let preset_fov = match view {
            CameraView::Rotated { fov, .. } => fov,
            _ => 0.0,
        };
        let fov = if preset_fov > 0.0 {
            scene.fov.unwrap_or(preset_fov)
        } else {
            0.0
        };
        let rows = match (&scene.rotation, view) {
            (Some(rot), _) => rotation(rot),
            (None, CameraView::Turned(rows)) => complete(rows),
            (None, CameraView::Rotated { lat, lon, rev, .. }) => {
                rotation(&Rotation { lat, lon, rev })
            }
            (None, CameraView::Oblique(dx, dy)) => return Self::Oblique(dx, dy),
            (None, CameraView::Vanishing(sx, sy)) => {
                let offset = px(table::LEGACY_EYE_OFFSET.round() as i64);
                return Self::Vanishing([
                    sx * (w / 2.0 + offset),
                    sy * (h / 2.0 + offset),
                    px(table::LEGACY_EYE_DISTANCE.round() as i64),
                ]);
            }
        };
        if fov > 0.0 && fov < 180.0 {
            let reach = px((table::PERSPECTIVE_REACH * EMU_PER_PT).round() as i64);
            let distance = reach / libm::tan((fov / 2.0).to_radians());
            return Self::Perspective(rows, distance);
        }
        Self::Turned(rows)
    }

    /// Where a point of the shape's space, relative to its centre, lands
    /// on the page relative to the same centre.
    #[must_use]
    pub(crate) fn project(&self, p: Vec3) -> (f64, f64) {
        match self {
            Self::Turned(r) => (dot(r[0], p), dot(r[1], p)),
            Self::Perspective(r, d) => {
                // A point level with the eye or behind it has no picture;
                // clamping keeps the arithmetic finite for a degenerate
                // shape as deep as the camera is far.
                let scale = d / (d - dot(r[2], p)).max(d * 1e-3);
                (dot(r[0], p) * scale, dot(r[1], p) * scale)
            }
            Self::Oblique(dx, dy) => (p[0] - dx * p[2], p[1] - dy * p[2]),
            Self::Vanishing(eye) => {
                let scale = eye[2] / (eye[2] - p[2]).max(eye[2] * 1e-3);
                (
                    eye[0] + (p[0] - eye[0]) * scale,
                    eye[1] + (p[1] - eye[1]) * scale,
                )
            }
        }
    }

    /// A surface direction as the lights see it. An oblique or legacy
    /// perspective camera does not turn the shape, so its surfaces keep
    /// their own directions.
    #[must_use]
    pub(crate) fn turn(&self, n: Vec3) -> Vec3 {
        match self {
            Self::Turned(r) | Self::Perspective(r, _) => [dot(r[0], n), dot(r[1], n), dot(r[2], n)],
            Self::Oblique(..) | Self::Vanishing(_) => n,
        }
    }

    /// Whether a surface facing `n` in the shape's space faces the
    /// viewer.
    #[must_use]
    pub(crate) fn faces_viewer(&self, n: Vec3) -> bool {
        match self {
            Self::Turned(_) | Self::Perspective(..) => self.turn(n)[2] > 1e-6,
            // The depth runs away along (dx, dy); the sides facing that
            // way are the ones the shear uncovers.
            Self::Oblique(dx, dy) => n[0] * dx + n[1] * dy > 1e-6,
            Self::Vanishing(eye) => dot(n, *eye) > 1e-6,
        }
    }

    /// Whether a surface facing `n` through the point `p` of the shape's
    /// space faces the viewer. Under perspective that depends on where
    /// the surface is: the eye sees the inner side of a near edge.
    #[must_use]
    pub(crate) fn faces_viewer_at(&self, n: Vec3, p: Vec3) -> bool {
        match self {
            Self::Perspective(_, d) => {
                let (turned, at) = (self.turn(n), self.turn(p));
                dot(turned, [-at[0], -at[1], d - at[2]]) > 1e-6
            }
            Self::Vanishing(eye) => dot(n, [eye[0] - p[0], eye[1] - p[1], eye[2] - p[2]]) > 1e-6,
            _ => self.faces_viewer(n),
        }
    }

    /// The direction from the point `p` of the shape's space toward the
    /// eye, in the shape's space: the camera's axis turned back into the
    /// shape, or under perspective the line to the eye, which differs
    /// from point to point. An oblique camera looks down its shear: an
    /// `obliqueTop` face drew as the face seen from (0, -0.305, 1) does,
    /// (135, 135, 135) for #808080 under `threePt` where straight on draws
    /// (138, 138, 138), and a `legacyObliqueBottom` face (180, 180, 180).
    #[must_use]
    pub(crate) fn view_at(&self, p: Vec3) -> Vec3 {
        match self {
            Self::Turned(r) => r[2],
            Self::Perspective(r, d) => {
                normalise([r[2][0] * d - p[0], r[2][1] * d - p[1], r[2][2] * d - p[2]])
            }
            Self::Oblique(dx, dy) => normalise([*dx, *dy, 1.0]),
            Self::Vanishing(eye) => normalise([eye[0] - p[0], eye[1] - p[1], eye[2] - p[2]]),
        }
    }

    /// Whether depth moves a point on the page, so a bevel is drawn where
    /// it lies in depth: every camera but the one looking straight at the
    /// face. An oblique camera shears depth and a legacy perspective one
    /// draws it toward its eye; both drew a bevel in depth (probe document
    /// `tbevcams`).
    #[must_use]
    pub(crate) fn turns_depth(&self) -> bool {
        match self {
            Self::Perspective(..) => true,
            Self::Turned(r) => {
                r[2][0].abs() > 1e-9
                    || r[2][1].abs() > 1e-9
                    || r[0][2].abs() > 1e-9
                    || r[1][2].abs() > 1e-9
            }
            Self::Oblique(..) | Self::Vanishing(_) => true,
        }
    }

    /// Whether this is a perspective camera.
    #[must_use]
    pub(crate) const fn is_perspective(&self) -> bool {
        matches!(self, Self::Perspective(..))
    }

    /// Whether the eye's direction changes from point to point, so a face
    /// of one colour is drawn in several.
    #[must_use]
    pub(crate) const fn view_varies(&self) -> bool {
        matches!(self, Self::Perspective(..) | Self::Vanishing(_))
    }

    /// How far toward the viewer a point of the shape's space sits, for
    /// painting the far parts first.
    #[must_use]
    pub(crate) fn nearness(&self, p: Vec3) -> f64 {
        match self {
            Self::Turned(r) | Self::Perspective(r, _) => dot(r[2], p),
            Self::Oblique(dx, dy) => p[2] - (p[0] * dx + p[1] * dy),
            Self::Vanishing(eye) => {
                let d = [eye[0] - p[0], eye[1] - p[1], eye[2] - p[2]];
                -dot(d, d).sqrt()
            }
        }
    }

    /// How far from the eye the point `p` lies, the measure this lens divides its place on the
    /// page by (the same all over for a camera without perspective), and how near the viewer
    /// among the points shown in its place, in a measure that changes evenly across the page of
    /// a plane.
    fn reach(&self, p: Vec3) -> (f64, f64) {
        let through_eye = |toward: f64, distance: f64| {
            let away = (1.0 - toward / distance).max(1e-3);
            (away, 1.0 / away)
        };
        match self {
            Self::Turned(r) => (1.0, dot(r[2], p)),
            Self::Perspective(r, d) => through_eye(dot(r[2], p), *d),
            Self::Oblique(..) => (1.0, p[2]),
            Self::Vanishing(eye) => through_eye(p[2], eye[2]),
        }
    }

    /// The matrix (`a b c d e f`, as SVG orders it) that draws the face of a shape `w` by `h`
    /// as this projection shows it, or `None` when the face is drawn as
    /// it is.
    #[must_use]
    // The matrix entries keep the names SVG gives them.
    #[allow(clippy::many_single_char_names)]
    pub(crate) fn face_matrix(&self, w: f64, h: f64) -> Option<[f64; 6]> {
        match self {
            Self::Oblique(..) | Self::Vanishing(_) => None,
            Self::Perspective(..) => Some(self.plane_matrix(w, h, 0.0)),
            Self::Turned(r) => {
                let (a, c, b, d) = (r[0][0], r[0][1], r[1][0], r[1][1]);
                if (a - 1.0).abs() < 1e-9
                    && (d - 1.0).abs() < 1e-9
                    && b.abs() < 1e-9
                    && c.abs() < 1e-9
                {
                    return None;
                }
                let (cx, cy) = (w / 2.0, h / 2.0);
                Some([a, b, c, d, cx - a * cx - c * cy, cy - b * cx - d * cy])
            }
        }
    }
}

/// Where a shape's own space stands in its scene before the camera sees
/// it: `xy` maps a point of the shape's box, relative to its centre, into
/// the scene's plane relative to the scene's centre (a flip of the shape,
/// or for a shape in a group's scene the group's map and the shape's place
/// in it), and `lift` moves it toward the viewer (`a:sp3d@z`, in px).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Placing {
    /// `a b c d e f` as SVG orders them.
    pub xy: [f64; 6],
    pub lift: f64,
}

impl Default for Placing {
    fn default() -> Self {
        Self {
            xy: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            lift: 0.0,
        }
    }
}

impl Placing {
    fn is_identity(&self) -> bool {
        *self == Self::default()
    }

    fn point(&self, p: Vec3) -> Vec3 {
        let m = self.xy;
        [
            m[0] * p[0] + m[2] * p[1] + m[4],
            m[1] * p[0] + m[3] * p[1] + m[5],
            p[2] + self.lift,
        ]
    }

    /// A surface direction of the shape's space in the scene: the inverse
    /// transpose of the map, so a flipped side faces the other way.
    fn normal(&self, n: Vec3) -> Vec3 {
        let m = self.xy;
        let det = m[0] * m[3] - m[1] * m[2];
        if det.abs() <= f64::EPSILON {
            return n;
        }
        normalise([
            (m[3] * n[0] - m[1] * n[1]) / det,
            (-m[2] * n[0] + m[0] * n[1]) / det,
            n[2],
        ])
    }

    /// A direction of the scene back in the shape's space (the transpose
    /// of the map), which [`Placing::normal`] undoes.
    fn back(&self, v: Vec3) -> Vec3 {
        let m = self.xy;
        normalise([m[0] * v[0] + m[1] * v[1], m[2] * v[0] + m[3] * v[1], v[2]])
    }

    /// A point of the scene's picture, relative to the scene's centre,
    /// back in the shape's own space relative to its centre: the picture
    /// moved by the shape's place in the scene and mapped by the inverse
    /// of the map, which the shape's own frame then applies again.
    fn unplace(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let m = self.xy;
        let (x, y) = (x - m[4], y - m[5]);
        let det = m[0] * m[3] - m[1] * m[2];
        if det.abs() <= f64::EPSILON {
            return (x, y);
        }
        ((m[3] * x - m[2] * y) / det, (-m[1] * x + m[0] * y) / det)
    }
}

/// A shape seen through its scene's camera: the lens, the shape placed in
/// the scene before the lens sees it ([`Placing`]: flipped, lifted toward
/// the viewer by `a:sp3d@z`, set where a group's scene holds it), and the
/// picture scaled about the scene's centre by `a:camera@zoom`. Measured in
/// PowerPoint 16.114 (`testing/powerpoint-probes/three-d-placement`): a
/// `@z` of 72 pt left an `orthographicFront` rectangle where it was, drew
/// it larger under `perspectiveFront` and moved it 78.4 px up under
/// `isometricTopUp` (the lens's `y` row times 96 px); a zoom of 50 or 200 %
/// drew every camera's picture half or twice as large about the shape's
/// centre; a flipped shape showed under `isometricTopUp` and
/// `obliqueTopRight` the sides of the unflipped one, its face flipped
/// before the camera, while a turned shape's picture is turned after it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Projection {
    pub lens: Lens,
    pub placing: Placing,
    /// `a:camera@zoom` as a factor.
    pub zoom: f64,
}

impl Projection {
    /// The projection `scene`'s camera gives a shape `w` by `h` placed by
    /// `placing`.
    #[must_use]
    pub(crate) fn of(scene: &SceneSpec, placing: Placing, w: f64, h: f64) -> Self {
        Self {
            lens: Lens::of(scene, w, h),
            placing,
            zoom: scene.zoom,
        }
    }

    /// Where a point of the shape's space, relative to its centre, lands
    /// on the page relative to the same centre.
    #[must_use]
    pub(crate) fn project(&self, p: Vec3) -> (f64, f64) {
        let (x, y) = self.lens.project(self.placing.point(p));
        self.placing.unplace((x * self.zoom, y * self.zoom))
    }

    /// The point `p` of the shape's space, relative to its centre, as a page that holds the centre
    /// at `centre` shows it. What stands over it is the point of the flat shape at the same place
    /// of its box.
    #[must_use]
    pub(crate) fn corner(&self, p: Vec3, centre: (f64, f64)) -> Corner {
        let (x, y) = self.project(p);
        let (distance, near) = self.lens.reach(self.placing.point(p));
        Corner {
            page: Point::new(x + centre.0, y + centre.1),
            distance,
            near,
            source: Point::new(p[0] + centre.0, p[1] + centre.1),
        }
    }

    /// Whether a surface facing `n` through the point `p` faces the viewer.
    #[must_use]
    pub(crate) fn faces_viewer_at(&self, n: Vec3, p: Vec3) -> bool {
        self.lens
            .faces_viewer_at(self.placing.normal(n), self.placing.point(p))
    }

    /// The direction from the point `p` toward the eye, in the shape's space.
    #[must_use]
    pub(crate) fn view_at(&self, p: Vec3) -> Vec3 {
        self.placing.back(self.lens.view_at(self.placing.point(p)))
    }

    /// Whether the camera shows the shape's front face.
    #[must_use]
    pub(crate) fn shows_front(&self) -> bool {
        matches!(self.lens, Lens::Oblique(..) | Lens::Vanishing(_))
            || self.lens.faces_viewer_at(
                self.placing.normal([0.0, 0.0, 1.0]),
                self.placing.point([0.0, 0.0, 0.0]),
            )
    }

    /// Whether depth moves a point on the page (see [`Lens::turns_depth`]).
    #[must_use]
    pub(crate) fn turns_depth(&self) -> bool {
        self.lens.turns_depth()
    }

    /// Whether what the camera shows depends on the point of the scene's plane it looks at: it
    /// turns the scene there, narrows it toward it or scales it about it. The eye of a legacy
    /// perspective camera stands by the box of the shape.
    #[must_use]
    pub(crate) fn has_pivot(&self) -> bool {
        let scaled = (self.zoom - 1.0).abs() > 1e-12;
        match self.lens {
            Lens::Turned(_) => scaled || self.lens.face_matrix(1.0, 1.0).is_some(),
            Lens::Perspective(..) => true,
            Lens::Oblique(..) => scaled,
            Lens::Vanishing(_) => false,
        }
    }

    /// Whether this is a perspective camera.
    #[must_use]
    pub(crate) const fn is_perspective(&self) -> bool {
        self.lens.is_perspective()
    }

    /// Whether the eye's direction changes from point to point.
    #[must_use]
    pub(crate) const fn view_varies(&self) -> bool {
        self.lens.view_varies()
    }

    /// Whether this is a legacy perspective camera's lens.
    #[must_use]
    pub(crate) const fn is_vanishing(&self) -> bool {
        matches!(self.lens, Lens::Vanishing(_))
    }

    /// How far toward the viewer a point of the shape's space sits.
    #[must_use]
    pub(crate) fn nearness(&self, p: Vec3) -> f64 {
        self.lens.nearness(self.placing.point(p))
    }

    /// The matrix (`a b c d e f`) that draws the face of a shape `w` by
    /// `h` as this projection shows it, or `None` when the face is drawn
    /// as it is. A placing or a zoom draws an orthographic, oblique or
    /// legacy perspective face by an affine map too: moved, flipped, and
    /// scaled toward the eye or about the centre.
    #[must_use]
    pub(crate) fn face_matrix(&self, w: f64, h: f64) -> Option<[f64; 6]> {
        if self.placing.is_identity() && (self.zoom - 1.0).abs() < 1e-12 {
            return self.lens.face_matrix(w, h);
        }
        Some(self.plane_matrix(w, h, 0.0))
    }

    /// The matrix nearest to how this projection draws the plane `z`
    /// of a shape `w` by `h`: exact for an orthographic or oblique camera,
    /// a least-squares fit to the four projected corners under perspective,
    /// where no affine matrix is exact. It carries what a path cannot:
    /// the face's text, picture and bevel.
    #[must_use]
    // The matrix entries keep the names SVG gives them.
    #[allow(clippy::many_single_char_names)]
    pub(crate) fn plane_matrix(&self, w: f64, h: f64, z: f64) -> [f64; 6] {
        plane_fit(|p| self.project(p), w, h, z)
    }
}

impl Lens {
    /// [`Projection::plane_matrix`] for the lens alone.
    fn plane_matrix(&self, w: f64, h: f64, z: f64) -> [f64; 6] {
        plane_fit(|p| self.project(p), w, h, z)
    }
}

/// The affine matrix nearest to how `project` draws the plane `z` of a
/// shape `w` by `h`.
// The matrix entries keep the names SVG gives them.
#[allow(clippy::many_single_char_names)]
fn plane_fit(project: impl Fn(Vec3) -> (f64, f64), w: f64, h: f64, z: f64) -> [f64; 6] {
    let (cx, cy) = (w / 2.0, h / 2.0);
    // A level or an upright line has a box of no height or no width, and turns with the plane
    // all the same.
    let half = |span: f64| if span <= f64::EPSILON { 0.5 } else { span };
    let (sx, sy) = (half(cx), half(cy));
    let corners = [(-sx, -sy), (sx, -sy), (sx, sy), (-sx, sy)];
    let projected = corners.map(|(u, v)| project([u, v, z]));
    // The corners are centred and square to each other, so the
    // least-squares fit separates by axis.
    let fit = |pick: fn((f64, f64)) -> f64| {
        let mean = projected.iter().map(|&p| pick(p)).sum::<f64>() / 4.0;
        let along = |k: fn((f64, f64)) -> f64, span: f64| {
            corners
                .iter()
                .zip(projected)
                .map(|(&c, p)| k(c) * pick(p))
                .sum::<f64>()
                / (4.0 * span * span)
        };
        (along(|c| c.0, sx), along(|c| c.1, sy), mean)
    };
    let (a, c, ex) = fit(|p| p.0);
    let (b, d, ey) = fit(|p| p.1);
    [
        a,
        b,
        c,
        d,
        ex + cx - a * cx - c * cy,
        ey + cy - b * cx - d * cy,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn a_rot_projects_a_face_as_powerpoint_drew_it() {
        // lat 20, lon 30, rev 15 drew the face's x axis to (0.8805,
        // -0.0596) and its y axis to (0.2410, 0.9151).
        let r = rotation(&Rotation {
            lat: 20.0,
            lon: 30.0,
            rev: 15.0,
        });
        assert!(close(r[0][0], 0.8805) && close(r[1][0], -0.0596), "{r:?}");
        assert!(
            close(r[0][1], 0.2410) && (r[1][1] - 0.9151).abs() < 0.02,
            "{r:?}"
        );
    }

    #[test]
    fn a_positive_lat_shows_the_top_and_a_positive_lon_the_right() {
        let p = Lens::Turned(rotation(&Rotation {
            lat: 20.0,
            lon: 0.0,
            rev: 0.0,
        }));
        let (_, y) = p.project([0.0, 0.0, -10.0]);
        assert!(y < 0.0, "the back of the shape lands above its face");
        let p = Lens::Turned(rotation(&Rotation {
            lat: 0.0,
            lon: 30.0,
            rev: 0.0,
        }));
        let (x, _) = p.project([0.0, 0.0, -10.0]);
        assert!(x > 0.0, "the back of the shape lands right of its face");
        assert!(p.faces_viewer([1.0, 0.0, 0.0]) && !p.faces_viewer([-1.0, 0.0, 0.0]));
    }

    #[test]
    fn an_oblique_camera_uncovers_the_sides_its_depth_runs_toward() {
        let p = Lens::Oblique(-0.2, -0.2);
        let (x, y) = p.project([0.0, 0.0, -10.0]);
        assert!(x < 0.0 && y < 0.0);
        assert!(p.faces_viewer([-1.0, 0.0, 0.0]) && p.faces_viewer([0.0, -1.0, 0.0]));
        assert!(!p.faces_viewer([1.0, 0.0, 0.0]));
        assert_eq!(p.face_matrix(100.0, 50.0), None);
    }

    #[test]
    fn a_turned_face_keeps_its_centre() {
        let p = Lens::Turned(rotation(&Rotation {
            lat: 10.0,
            lon: 40.0,
            rev: 5.0,
        }));
        let m = p.face_matrix(100.0, 50.0).expect("a turn");
        let (x, y) = (
            m[0] * 50.0 + m[2] * 25.0 + m[4],
            m[1] * 50.0 + m[3] * 25.0 + m[5],
        );
        assert!(close(x, 50.0) && close(y, 25.0));
    }
}
