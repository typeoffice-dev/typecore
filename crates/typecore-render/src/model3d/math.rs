//! The vectors, quaternions and matrices a 3D model is placed and lit with, in `f64` so that
//! every target computes the same picture.

use std::ops::{Add, Mul, Neg, Sub};

/// A point or a direction in a model's 3D space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl V3 {
    pub(crate) const ZERO: Self = Self::new(0.0, 0.0, 0.0);

    pub(crate) const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub(crate) fn of(v: [f32; 3]) -> Self {
        Self::new(f64::from(v[0]), f64::from(v[1]), f64::from(v[2]))
    }

    pub(crate) fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub(crate) fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    pub(crate) fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    /// The direction of `self`; `None` for a vector of no length.
    pub(crate) fn normalized(self) -> Option<Self> {
        let len = self.length();
        (len > 1e-12 && len.is_finite()).then(|| self * (1.0 / len))
    }

    /// Component by component.
    pub(crate) fn scaled(self, o: Self) -> Self {
        Self::new(self.x * o.x, self.y * o.y, self.z * o.z)
    }

    pub(crate) fn lerp(self, o: Self, t: f64) -> Self {
        self + (o - self) * t
    }
}

impl Add for V3 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for V3 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f64> for V3 {
    type Output = Self;
    fn mul(self, k: f64) -> Self {
        Self::new(self.x * k, self.y * k, self.z * k)
    }
}

impl Neg for V3 {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

/// A rotation as a unit quaternion `(x, y, z, w)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Quat {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}

impl Quat {
    pub(crate) const IDENTITY: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
    };

    pub(crate) fn of(q: [f32; 4]) -> Self {
        Self {
            x: f64::from(q[0]),
            y: f64::from(q[1]),
            z: f64::from(q[2]),
            w: f64::from(q[3]),
        }
        .normalized()
    }

    /// A turn of `angle` radians about the unit axis `axis`.
    pub(crate) fn about(axis: V3, angle: f64) -> Self {
        let (s, c) = (libm::sin(angle / 2.0), libm::cos(angle / 2.0));
        Self {
            x: axis.x * s,
            y: axis.y * s,
            z: axis.z * s,
            w: c,
        }
    }

    pub(crate) fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z + self.w * o.w
    }

    pub(crate) fn normalized(self) -> Self {
        let len = self.dot(self).sqrt();
        if len > 1e-12 && len.is_finite() {
            Self {
                x: self.x / len,
                y: self.y / len,
                z: self.z / len,
                w: self.w / len,
            }
        } else {
            Self::IDENTITY
        }
    }

    /// `self` then `o`, as matrices `self * o` applied to a column vector.
    pub(crate) fn then(self, o: Self) -> Self {
        Self {
            w: self.w * o.w - self.x * o.x - self.y * o.y - self.z * o.z,
            x: self.w * o.x + self.x * o.w + self.y * o.z - self.z * o.y,
            y: self.w * o.y - self.x * o.z + self.y * o.w + self.z * o.x,
            z: self.w * o.z + self.x * o.y - self.y * o.x + self.z * o.w,
        }
    }

    /// The shorter spherical interpolation from `self` to `o`.
    pub(crate) fn slerp(self, o: Self, t: f64) -> Self {
        let mut d = self.dot(o);
        let o = if d < 0.0 {
            d = -d;
            Self {
                x: -o.x,
                y: -o.y,
                z: -o.z,
                w: -o.w,
            }
        } else {
            o
        };
        let (a, b) = if d > 0.9995 {
            (1.0 - t, t)
        } else {
            let th = libm::acos(d);
            let s = libm::sin(th);
            (libm::sin((1.0 - t) * th) / s, libm::sin(t * th) / s)
        };
        Self {
            x: self.x * a + o.x * b,
            y: self.y * a + o.y * b,
            z: self.z * a + o.z * b,
            w: self.w * a + o.w * b,
        }
        .normalized()
    }
}

/// A 4 by 4 matrix, rows first, applied to column vectors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct M4(pub [[f64; 4]; 4]);

impl M4 {
    pub(crate) const IDENTITY: Self = Self([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]);

    /// glTF's column-major matrix.
    pub(crate) fn of_columns(m: [[f32; 4]; 4]) -> Self {
        let mut out = [[0.0; 4]; 4];
        for (c, column) in m.iter().enumerate() {
            for (r, v) in column.iter().enumerate() {
                out[r][c] = f64::from(*v);
            }
        }
        Self(out)
    }

    pub(crate) fn translate(t: V3) -> Self {
        let mut m = Self::IDENTITY;
        m.0[0][3] = t.x;
        m.0[1][3] = t.y;
        m.0[2][3] = t.z;
        m
    }

    pub(crate) fn scale(s: V3) -> Self {
        let mut m = Self::IDENTITY;
        m.0[0][0] = s.x;
        m.0[1][1] = s.y;
        m.0[2][2] = s.z;
        m
    }

    pub(crate) fn rotate(q: Quat) -> Self {
        let Quat { x, y, z, w } = q;
        Self([
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - z * w),
                2.0 * (x * z + y * w),
                0.0,
            ],
            [
                2.0 * (x * y + z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - x * w),
                0.0,
            ],
            [
                2.0 * (x * z - y * w),
                2.0 * (y * z + x * w),
                1.0 - 2.0 * (x * x + y * y),
                0.0,
            ],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }

    /// Translation, rotation and scale, applied scale first.
    pub(crate) fn trs(t: V3, r: Quat, s: V3) -> Self {
        Self::translate(t)
            .then(Self::rotate(r))
            .then(Self::scale(s))
    }

    /// `self * o`: `o` applied first.
    pub(crate) fn then(self, o: Self) -> Self {
        let mut out = [[0.0; 4]; 4];
        for (r, row) in out.iter_mut().enumerate() {
            for (c, v) in row.iter_mut().enumerate() {
                *v = (0..4).map(|k| self.0[r][k] * o.0[k][c]).sum();
            }
        }
        Self(out)
    }

    pub(crate) fn point(&self, p: V3) -> V3 {
        let m = &self.0;
        V3::new(
            m[0][0] * p.x + m[0][1] * p.y + m[0][2] * p.z + m[0][3],
            m[1][0] * p.x + m[1][1] * p.y + m[1][2] * p.z + m[1][3],
            m[2][0] * p.x + m[2][1] * p.y + m[2][2] * p.z + m[2][3],
        )
    }

    #[cfg(test)]
    pub(crate) fn vector(&self, v: V3) -> V3 {
        let m = &self.0;
        V3::new(
            m[0][0] * v.x + m[0][1] * v.y + m[0][2] * v.z,
            m[1][0] * v.x + m[1][1] * v.y + m[1][2] * v.z,
            m[2][0] * v.x + m[2][1] * v.y + m[2][2] * v.z,
        )
    }

    /// Weighted sum of matrices (skinning).
    pub(crate) fn add_scaled(&mut self, o: &Self, k: f64) {
        for (row, orow) in self.0.iter_mut().zip(&o.0) {
            for (v, ov) in row.iter_mut().zip(orow) {
                *v += ov * k;
            }
        }
    }

    pub(crate) const ZERO: Self = Self([[0.0; 4]; 4]);

    /// The matrix normals go through: the inverse transpose of the upper 3 by 3; `None` for
    /// one that flattens space.
    pub(crate) fn normal_matrix(&self) -> Option<[[f64; 3]; 3]> {
        let m = &self.0;
        let a = [
            [m[0][0], m[0][1], m[0][2]],
            [m[1][0], m[1][1], m[1][2]],
            [m[2][0], m[2][1], m[2][2]],
        ];
        let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
            - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
        if det.abs() < 1e-18 || !det.is_finite() {
            return None;
        }
        let inv = 1.0 / det;
        // The cofactor matrix over the determinant is the inverse transpose.
        Some([
            [
                (a[1][1] * a[2][2] - a[1][2] * a[2][1]) * inv,
                (a[1][2] * a[2][0] - a[1][0] * a[2][2]) * inv,
                (a[1][0] * a[2][1] - a[1][1] * a[2][0]) * inv,
            ],
            [
                (a[0][2] * a[2][1] - a[0][1] * a[2][2]) * inv,
                (a[0][0] * a[2][2] - a[0][2] * a[2][0]) * inv,
                (a[0][1] * a[2][0] - a[0][0] * a[2][1]) * inv,
            ],
            [
                (a[0][1] * a[1][2] - a[0][2] * a[1][1]) * inv,
                (a[0][2] * a[1][0] - a[0][0] * a[1][2]) * inv,
                (a[0][0] * a[1][1] - a[0][1] * a[1][0]) * inv,
            ],
        ])
    }

    /// Whether the matrix mirrors space, turning a triangle's winding over.
    pub(crate) fn mirrors(&self) -> bool {
        let m = &self.0;
        let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
        det < 0.0
    }
}

/// `n` through a normal matrix.
pub(crate) fn turn_normal(m: &[[f64; 3]; 3], n: V3) -> V3 {
    V3::new(
        m[0][0] * n.x + m[0][1] * n.y + m[0][2] * n.z,
        m[1][0] * n.x + m[1][1] * n.y + m[1][2] * n.z,
        m[2][0] * n.x + m[2][1] * n.y + m[2][2] * n.z,
    )
}

#[cfg(test)]
mod tests {
    use std::f64::consts::FRAC_PI_2;

    use super::*;

    fn close(a: V3, b: V3) -> bool {
        (a - b).length() < 1e-9
    }

    #[test]
    fn a_quarter_turn_about_y_takes_x_to_minus_z() {
        let q = Quat::about(V3::new(0.0, 1.0, 0.0), FRAC_PI_2);
        let p = M4::rotate(q).point(V3::new(1.0, 0.0, 0.0));
        assert!(close(p, V3::new(0.0, 0.0, -1.0)), "{p:?}");
    }

    #[test]
    fn matrices_compose_right_to_left() {
        let m = M4::translate(V3::new(1.0, 0.0, 0.0)).then(M4::scale(V3::new(2.0, 2.0, 2.0)));
        assert!(close(
            m.point(V3::new(1.0, 1.0, 0.0)),
            V3::new(3.0, 2.0, 0.0)
        ));
    }

    #[test]
    fn a_normal_matrix_keeps_normals_perpendicular_under_a_stretch() {
        let m = M4::scale(V3::new(2.0, 1.0, 1.0));
        let n = turn_normal(
            &m.normal_matrix().expect("invertible"),
            V3::new(1.0, 1.0, 0.0),
        );
        let tangent = m.vector(V3::new(1.0, -1.0, 0.0));
        assert!(n.dot(tangent).abs() < 1e-12);
    }

    #[test]
    fn slerp_halves_a_turn() {
        let a = Quat::IDENTITY;
        let b = Quat::about(V3::new(0.0, 0.0, 1.0), 1.0);
        let h = a.slerp(b, 0.5);
        let expect = Quat::about(V3::new(0.0, 0.0, 1.0), 0.5);
        assert!((h.dot(expect) - 1.0).abs() < 1e-12);
    }
}
